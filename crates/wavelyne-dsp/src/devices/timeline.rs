//! `Waypoint`, `Guard` and `Lantern` — the three devices that know what is
//! coming.
//!
//! ⛔⛔ **THIS IS THE ADVANTAGE, AND IT IS NOT A LONGER BUFFER.**
//!
//! ▶ § 2.1a is explicit about the difference and the gate suite measures it:
//! reading two bars of *audio* ahead is **latency**, and every producer pays for
//! it. Reading the arrangement's *structure* two bars ahead costs **nothing**,
//! because the structure is already known — the chorus is at bar 33 whether or
//! not anybody has played it yet. A plugin cannot do this: no plugin format
//! exposes the host's arrangement, which is why these three devices can only
//! exist inside a DAW that also wrote them.
//!
//! ⚠ So all three declare **zero latency**, and their gate is that changing the
//! *structure* without changing a sample of audio changes what they do. See
//! [`crate::device::Lookahead`], which the engine fills in from the project.
//!
//! ## ⚠ The honest limit
//!
//! [`crate::device::Lookahead`] carries four numbers: how far to the next
//! section, the next note, the next clip, and how loud the next section is. That
//! is what these three read. § 2 also asks `Guard` for a Key Source and
//! `Waypoint` for the *shape* of the section it is approaching; neither is
//! there, and neither is pretended.

use crate::delay::DelayLine;
use crate::device::{Block, Context, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::dynamics::{gain_reduction_db, Sidechain};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::level;

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔⛔ **How far away something `ticks` off at the block's first frame is at
/// frame `index` of it, in beats**, or `None`.
///
/// ▶ **Per sample, and counted down in TICKS.** The context says where the next
/// section, note or clip is when the block starts; every frame after it is
/// that much closer. The ticks are counted down first and only then turned into
/// beats, so frame `index` of a block reads the very bits frame 0 of a block
/// starting there would — which is what makes a device that reads it the same
/// at every host period, rather than a staircase with a step at every block.
///
/// ⚠ One conversion, so the four devices that look ahead cannot disagree about
/// what "two bars out" means.
fn beats_away(
    ticks: Option<u64>,
    index: usize,
    context: &Context,
    sample_rate: f64,
) -> Option<f64> {
    let ppq = f64::from(context.ppq.max(1));
    let ticks_per_sample = ppq * context.tempo_bpm.max(1.0) / 60.0 / sample_rate.max(1.0);
    #[allow(clippy::cast_precision_loss)]
    ticks.map(|ticks| (index as f64).mul_add(-ticks_per_sample, ticks as f64) / ppq)
}

/// ⛔ **A raised cosine from 0 to 1.**
///
/// ⚠ **Not a ramp.** A linear approach arrives at the boundary with its full
/// slope still on, which is heard as a corner; a raised cosine leaves and
/// arrives flat, which is why every approach in this module uses one.
fn approach(travel: f64) -> f64 {
    let travel = travel.clamp(0.0, 1.0);
    0.5 * (1.0 - (core::f64::consts::PI * travel).cos())
}

// ─────────────────────────────────────────────────────────────────────────────
// Waypoint
// ─────────────────────────────────────────────────────────────────────────────

/// `Waypoint`'s control indices, in panel order.
mod waypoint {
    /// Where it starts working now.
    pub(super) const THRESHOLD: usize = 0;
    /// How hard it holds now.
    pub(super) const RATIO: usize = 1;
    /// How fast it grabs.
    pub(super) const ATTACK: usize = 2;
    /// How fast it lets go.
    pub(super) const RELEASE: usize = 3;
    /// How far ahead it looks, in bars.
    pub(super) const LOOK_AHEAD: usize = 4;
    /// How much of the move is done before the boundary.
    pub(super) const APPROACH: usize = 5;
    /// Where the threshold lands at the boundary.
    pub(super) const LANDING: usize = 6;
    /// How soft the corner is.
    pub(super) const KNEE: usize = 7;
    /// Make-up.
    pub(super) const MAKEUP: usize = 8;
    /// Dry/wet.
    pub(super) const MIX: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// How many beats are in a bar. ⚠ Four, because `Lookahead` counts ticks and the
/// project's meter does not reach a device — said plainly rather than assumed
/// silently.
const BEATS_PER_BAR: f64 = 4.0;

/// ⛔ How long `Waypoint`'s threshold takes to slide to where the approach
/// has put it, in seconds — per SAMPLE (CRD16), so the slide is the same at
/// every period. ⚠ What eight blocks of 480 frames used to be.
const WAYPOINT_THRESHOLD_GLIDE_S: f64 = 0.08;

/// `Waypoint` — the compressor that moves before the section does.
pub(crate) struct Waypoint {
    /// Its controls.
    params: Params,
    /// ⛔ One detector, both channels — the rule every dynamics device follows.
    follower: Follower,
    /// The threshold, smoothed so the approach is a slide and not a staircase.
    threshold: Smoothed,
    /// Make-up, smoothed.
    makeup: Smoothed,
    /// What it last took off, for the meter.
    last_reduction_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Waypoint {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            follower: Follower::new(Detection::Rms, 0.01, 0.15, 48_000.0),
            threshold: Smoothed::seconds(-18.0, WAYPOINT_THRESHOLD_GLIDE_S),
            makeup: Smoothed::glide(1.0),
            last_reduction_db: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **Where the threshold should be right now.**
    ///
    /// ▶ **The whole device.** With no section in range it is where the panel
    /// says. Inside the window it slides toward the landing along a raised
    /// cosine, so by the time the chorus arrives the compressor is already
    /// holding it — rather than reacting to it a few milliseconds late, which
    /// is what every other compressor in the world does.
    ///
    /// ⚠ `away` is the section's distance in beats at THIS sample — see
    /// `Waypoint::process`.
    fn target_threshold(&self, away: Option<f64>) -> f64 {
        let here = self.params.get(waypoint::THRESHOLD);
        let landing = self.params.get(waypoint::LANDING);
        let window = self.params.get(waypoint::LOOK_AHEAD) * BEATS_PER_BAR;
        let Some(away) = away else {
            return here;
        };
        // ⚠ A boundary already passed inside the block is the next block's
        // business — its context names the section after it — so it reads as
        // nothing in range, as the engine will say it is.
        if away < 0.0 || away > window || window <= 0.0 {
            return here;
        }
        // ⚠ `0` is the far edge of the window and `1` is the boundary.
        let travel = 1.0 - away / window;
        let shaped = approach(travel) * (self.params.get(waypoint::APPROACH) / 100.0);
        here + (landing - here) * shaped
    }
}

impl StockDevice for Waypoint {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.follower = Follower::new(
            Detection::Rms,
            self.params.get(waypoint::ATTACK) / 1_000.0,
            self.params.get(waypoint::RELEASE) / 1_000.0,
            sample_rate,
        );
        self.threshold.prepare(sample_rate);
        self.makeup.prepare(sample_rate);
        self.settle();
        self.last_reduction_db = 0.0;
    }

    fn settle(&mut self) {
        self.threshold.jump(self.params.get(waypoint::THRESHOLD));
        self.makeup
            .jump(level::from_db(self.params.get(waypoint::MAKEUP)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔⛔ **ZERO, and that is the entire point.** Reading the arrangement
        // ahead of the playhead costs nothing; reading the audio ahead would
        // cost every producer in the session. See the module header.
        0
    }

    fn reset(&mut self) {
        self.follower.reset();
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.follower.set_times(
            self.params.get(waypoint::ATTACK) / 1_000.0,
            self.params.get(waypoint::RELEASE) / 1_000.0,
            self.sample_rate,
        );
        // ⛔⛔ **The target moves per SAMPLE.** It was solved once a block from
        // the block's first frame, so the approach was a staircase under the
        // glide — a different staircase at every host period. The context
        // says how far the section is at the block's start; every frame after
        // it is that much closer.
        let section_ticks = block.context.lookahead.next_section_ticks;
        let context = block.context;
        self.makeup
            .set(level::from_db(self.params.get(waypoint::MAKEUP)));
        let ratio = self.params.get(waypoint::RATIO);
        let knee = self.params.get(waypoint::KNEE);
        let mix = self.params.get(waypoint::MIX) / 100.0;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let away = beats_away(section_ticks, index, &context, self.sample_rate);
            self.threshold.set(self.target_threshold(away));
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let threshold = self.threshold.advance();
            let makeup = self.makeup.advance();
            let dry = [left[index], right[index]];
            // ⛔ One detector, fed by the louder side — `dynamics.rs`'s rule.
            let loudest = dry[0].abs().max(dry[1].abs());
            let envelope = self.follower.process(loudest);
            let reduction = gain_reduction_db(level::to_db(envelope), threshold, ratio, knee);
            self.last_reduction_db = reduction;
            let gain = level::from_db(reduction) * makeup;
            left[index] = mix.mul_add(dry[0] * gain - dry[0], dry[0]);
            right[index] = mix.mul_add(dry[1] * gain - dry[1], dry[1]);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Guard
// ─────────────────────────────────────────────────────────────────────────────

/// `Guard`'s control indices, in panel order.
mod guard {
    /// Where it opens on level alone.
    pub(super) const THRESHOLD: usize = 0;
    /// How far before a note it opens anyway.
    pub(super) const GRID_BIAS: usize = 1;
    /// How long it stays open after.
    pub(super) const HOLD: usize = 2;
    /// How fast it opens.
    pub(super) const ATTACK: usize = 3;
    /// How fast it closes.
    pub(super) const RELEASE: usize = 4;
    /// How far ahead it reads.
    pub(super) const LOOK_AHEAD: usize = 5;
    /// How far down closed is.
    pub(super) const FLOOR: usize = 6;
    /// Where it listens.
    pub(super) const RANGE_LOW: usize = 7;
    /// And to.
    pub(super) const RANGE_HIGH: usize = 8;
    /// How far it has to fall to close again.
    pub(super) const HYSTERESIS: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = HYSTERESIS + 1;
}

/// `Guard` — the gate that knows when a sound should exist.
pub(crate) struct Guard {
    /// Its controls.
    params: Params,
    /// ⛔ The sidechain's band — each channel filtered, THEN rectified, and
    /// only then linked (CRD9; see `dynamics::Sidechain`).
    sidechain: Sidechain,
    /// The level detector. ⛔ Shared, like every gate's.
    follower: Follower,
    /// Where the gain currently is, `0.0 ..= 1.0`.
    gain: f64,
    /// How many samples the hold has left.
    holding: f64,
    /// What it last took off.
    last_reduction_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Guard {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            follower: Follower::new(Detection::Peak, 0.001, 0.05, 48_000.0),
            gain: 0.0,
            holding: 0.0,
            last_reduction_db: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Guard {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.follower = Follower::new(Detection::Peak, 0.001, 0.05, sample_rate);
        self.gain = 0.0;
        self.holding = 0.0;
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
        self.sidechain.reset();
        self.follower.reset();
        self.gain = 0.0;
        self.holding = 0.0;
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let threshold = self.params.get(guard::THRESHOLD);
        let hysteresis = self.params.get(guard::HYSTERESIS);
        let floor = level::from_db(self.params.get(guard::FLOOR));
        let attack = (self.params.get(guard::ATTACK) / 1_000.0 * self.sample_rate).max(1.0);
        let release = (self.params.get(guard::RELEASE) / 1_000.0 * self.sample_rate).max(1.0);
        let hold = self.params.get(guard::HOLD) / 1_000.0 * self.sample_rate;
        let bias_ms = self.params.get(guard::GRID_BIAS);
        let window_beats = self.params.get(guard::LOOK_AHEAD) * BEATS_PER_BAR;

        self.sidechain.set(
            self.params.get(guard::RANGE_LOW),
            Some(self.params.get(guard::RANGE_HIGH)),
            self.sample_rate,
        );

        // ⛔⛔ **THE ADVANTAGE, IN ONE BOOLEAN.** A note is coming within the
        // window, so the gate opens for it — before it arrives, on the grid,
        // rather than after it has already leaked through. A threshold cannot
        // do this: by the time the level is there, the transient is past.
        let note_ticks = block.context.lookahead.next_note_ticks;
        let clip_ticks = block.context.lookahead.next_clip_ticks;
        let context = block.context;
        // ⚠ The bias is in milliseconds and the look-ahead is in bars, because
        // that is what a producer sets each of them in.
        let bias_beats = bias_ms / 1_000.0 * block.context.tempo_bpm.max(1.0) / 60.0;
        // ⛔⛔ **CRD7 — IT WAS `window.min(bias.max(window))`, WHICH IS ALWAYS
        // THE WINDOW.** Grid Bias did nothing: any note anywhere inside the
        // look-ahead — a bar away, four bars away — held the gate open, so on a
        // busy part `Guard` never closed. The bias is how far before a note it
        // opens, and the look-ahead caps how far it can see.
        let reach = bias_beats.min(window_beats);
        // ⛔ **Per SAMPLE, not per block** — see [`beats_away`]. Deciding once
        // a block opened the gate up to a block early: a different moment at
        // every host period, against a reach set in milliseconds.

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        // ⚠ The trace reads the LAST gain of the block, so it is converted to
        // decibels once, after the loop, rather than a `log10` every sample
        // for values nobody reads.
        let mut last_applied = None;
        for index in 0..frames {
            // ⚠ Still AHEAD, or arriving now. One that has passed inside the
            // block is sounding, and the level and the hold keep the gate for
            // it; what comes after it the next block's context will say.
            let expected = [note_ticks, clip_ticks].into_iter().any(|ticks| {
                beats_away(ticks, index, &context, self.sample_rate)
                    .is_some_and(|away| (0.0..=reach).contains(&away))
            });
            // ⛔ Each channel through the band, THEN rectified, then the
            // louder — CRD9. It used to rectify first, and a high-pass on a
            // rectified tone takes away the DC that is most of its level: a
            // tone two decibels over the threshold read four under it.
            let sensed = self.sidechain.sense([left[index], right[index]]);
            let envelope = self.follower.process(sensed);
            let level_db = level::to_db(envelope);

            // ⛔ **Hysteresis: it closes lower than it opens.** Without it a
            // signal sitting on the threshold chatters, which is the one thing
            // everybody has heard a gate do.
            let open = if self.gain > 0.5 {
                level_db > threshold - hysteresis
            } else {
                level_db > threshold
            } || expected;

            if open {
                self.holding = hold;
                self.gain += (1.0 - self.gain) / attack;
            } else if self.holding > 0.0 {
                self.holding -= 1.0;
            } else {
                self.gain += (0.0 - self.gain) / release;
            }
            let applied = floor + (1.0 - floor) * self.gain.clamp(0.0, 1.0);
            last_applied = Some(applied);
            left[index] *= applied;
            right[index] *= applied;
        }
        if let Some(applied) = last_applied {
            self.last_reduction_db = level::to_db(applied.max(1e-9));
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Lantern
// ─────────────────────────────────────────────────────────────────────────────

/// `Lantern`'s control indices, in panel order.
mod lantern {
    /// Which division a repeat waits.
    pub(super) const TIME: usize = 0;
    /// How much comes back.
    pub(super) const FEEDBACK: usize = 1;
    /// What happens at the boundary.
    pub(super) const ACTION: usize = 2;
    /// How far before it starts happening.
    pub(super) const APPROACH: usize = 3;
    /// How far the tail ducks.
    pub(super) const DUCK: usize = 4;
    /// Low cut in the loop.
    pub(super) const FILTER_LOW: usize = 5;
    /// High cut in the loop.
    pub(super) const FILTER_HIGH: usize = 6;
    /// How far apart the two sides are.
    pub(super) const SPREAD: usize = 7;
    /// Dry/wet.
    pub(super) const MIX: usize = 8;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// What `Lantern` does at a boundary.
const ACTION_DUCK: usize = 0;
/// Halve the time into it.
const ACTION_HALVE: usize = 1;
/// Empty the line at it.
const ACTION_FLUSH: usize = 2;

/// The divisions it offers, in beats. ⚠ The same table every delay uses.
const LANTERN_DIVISIONS: [f64; 6] = [0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 1.0, 2.0];

/// The longest it holds, in seconds.
const LANTERN_MAX_S: f64 = 4.0;

/// `Lantern` — the delay that clears itself before the drop.
pub(crate) struct Lantern {
    /// Its controls.
    params: Params,
    /// The lines.
    lines: Vec<DelayLine>,
    /// The loop's tone, per channel.
    tone: [[Svf; 2]; CHANNELS],
    /// What came back last sample.
    returned: [f64; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The boundary's own gain on the tail, smoothed.
    ducking: Smoothed,
    /// ⛔ How far the boundary was at the last sample, in beats — so a
    /// crossing is seen on the sample it happens.
    last_away: Option<f64>,
    /// ⛔ **Samples left of a flush**: the wet is silent and nothing is fed
    /// back until the line holds nothing from before the boundary.
    flushing: f64,
    /// ⚠ **Samples left in which nothing is written at all** — half a tick
    /// after a flush's crossing. The context counts the boundary in whole
    /// ticks, so the crossing can be seen up to half a tick early, and the
    /// build-up played in that half tick would otherwise be the one echo left
    /// on the drop.
    unwritten: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// ⛔ How long the boundary's own gain takes to follow a jump, in seconds —
/// per sample. ⚠ The approach is already a raised cosine; this only rounds
/// off a window opening or an action changing mid-approach.
const LANTERN_DUCK_GLIDE_S: f64 = 0.03;

impl Lantern {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            tone: [[Svf::default(); 2]; CHANNELS],
            returned: [0.0; CHANNELS],
            mix: Smoothed::glide(0.3),
            ducking: Smoothed::seconds(1.0, LANTERN_DUCK_GLIDE_S),
            last_away: None,
            flushing: 0.0,
            unwritten: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Lantern {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (LANTERN_MAX_S * sample_rate) as usize + 8;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.returned = [0.0; CHANNELS];
        self.mix.prepare(sample_rate);
        self.ducking.prepare(sample_rate);
        self.ducking.jump(1.0);
        self.last_away = None;
        self.flushing = 0.0;
        self.unwritten = 0.0;
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(lantern::MIX) / 100.0);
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
        for line in &mut self.lines {
            line.reset();
        }
        for channel in &mut self.tone {
            for filter in channel {
                filter.reset();
            }
        }
        self.returned = [0.0; CHANNELS];
        self.ducking.jump(1.0);
        self.last_away = None;
        self.flushing = 0.0;
        self.unwritten = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let beats = LANTERN_DIVISIONS
            .get(self.params.index_at(lantern::TIME))
            .copied()
            .unwrap_or(0.5);
        let per_beat = self.sample_rate * 60.0 / block.context.tempo_bpm.max(1.0);
        let action = self.params.index_at(lantern::ACTION);
        let window = self.params.get(lantern::APPROACH) * BEATS_PER_BAR;
        let duck_db = self.params.get(lantern::DUCK);
        let spread = self.params.get(lantern::SPREAD) / 1_000.0 * self.sample_rate;
        let feedback_set = self.params.get(lantern::FEEDBACK) / 100.0;
        let time_set = beats * per_beat;
        // ⚠ The furthest back a read reaches, so a flush knows when the line
        // holds nothing from before the boundary.
        let reach = time_set + spread + 8.0;
        // ⚠ Half a tick of the context's own resolution, in samples.
        let half_tick = per_beat / f64::from(block.context.ppq.max(1)) * 0.5;
        let section_ticks = block.context.lookahead.next_section_ticks;
        let context = block.context;

        for channel in 0..CHANNELS {
            self.tone[channel][0].set(
                Band::high_pass(self.params.get(lantern::FILTER_LOW), FLAT_Q),
                self.sample_rate,
            );
            self.tone[channel][1].set(
                Band::low_pass(self.params.get(lantern::FILTER_HIGH), FLAT_Q),
                self.sample_rate,
            );
        }
        self.mix.set(self.params.get(lantern::MIX) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔⛔ **THE BOUNDARY IS SCHEDULED, NOT REACTED TO — AND PER
            // SAMPLE.** A producer sets "flush on the bar line" and the tail is
            // gone *at* the line rather than a few milliseconds after it.
            //
            // ▶ The distance used to be read once per BLOCK, so Halve moved
            // the read head in a staircase — a jump every 480 frames, heard as
            // a click at the period, and a different staircase at every host.
            // The context says where the boundary is at the block's first
            // frame; every frame after it is that much closer.
            let away = beats_away(section_ticks, index, &context, self.sample_rate);
            let crossed = match (self.last_away, away) {
                (Some(before), now) if before > 0.0 && before <= window => match now {
                    Some(now) => now <= 0.0 || now > before + 0.5,
                    None => true,
                },
                _ => false,
            };
            self.last_away = away;

            let mut feedback = feedback_set;
            let mut time = time_set;
            let mut target_duck = 1.0;
            if let Some(away) = away.filter(|away| *away > 0.0) {
                if away <= window && window > 0.0 {
                    let travel = approach(1.0 - away / window);
                    match action {
                        ACTION_DUCK => target_duck = level::from_db(duck_db * travel),
                        // ⚠ Halving into the boundary is a real acceleration,
                        // not a jump: the repeats close up as the drop
                        // arrives.
                        ACTION_HALVE => time *= 1.0 - 0.5 * travel,
                        ACTION_FLUSH => {
                            // ⛔ **The feedback goes to nothing BEFORE the line
                            // is emptied**, so the tail runs out rather than
                            // being cut — a cut is a click, and this device
                            // exists to avoid exactly the mess a manual flush
                            // makes.
                            feedback *= 1.0 - travel;
                            target_duck = 1.0 - travel;
                        }
                        _ => {}
                    }
                }
            }
            if crossed && action == ACTION_FLUSH {
                // ⛔⛔ **AND THEN THE LINE IS EMPTIED.** It used to turn the
                // output back up past the boundary on a line still holding
                // everything written in the last beat before it — the echoes
                // of the build-up landed on the drop, which is what the
                // device exists to stop. Now nothing is heard or fed back
                // until every sample a read can reach was written after the
                // boundary.
                self.flushing = reach;
                self.unwritten = half_tick.ceil();
                for channel in &mut self.tone {
                    for filter in channel {
                        filter.reset();
                    }
                }
                self.returned = [0.0; CHANNELS];
            }
            let flushing = self.flushing > 0.0;
            if flushing {
                self.flushing -= 1.0;
                feedback = 0.0;
                target_duck = 0.0;
                self.ducking.jump(0.0);
            }
            self.ducking.set(target_duck);
            let ducked = self.ducking.advance();
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();

            let dry = [left[index], right[index]];
            let writing = if self.unwritten > 0.0 {
                self.unwritten -= 1.0;
                0.0
            } else {
                1.0
            };
            let mut wet = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                let into = feedback.mul_add(self.returned[channel], dry[channel] * writing);
                self.lines[channel].write(into);
                #[allow(clippy::cast_precision_loss)]
                let offset = spread * channel as f64;
                let position = (time + offset).clamp(2.0, self.lines[channel].max_delay());
                // ⛔ **Nothing is read while a flush runs** — not merely nothing
                // heard. The tone filters used to go on running on the line's
                // pre-boundary content under the mute, and came out of the
                // flush still ringing with it: -75 dB of the build-up on the
                // drop.
                let heard = if flushing {
                    0.0
                } else {
                    self.lines[channel].read(position)
                };
                let cut = self.tone[channel][0].process(heard);
                let toned = self.tone[channel][1].process(cut);
                self.returned[channel] = if flushing { 0.0 } else { toned };
                wet[channel] = if flushing { 0.0 } else { toned * ducked };
            }
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Rein
// ─────────────────────────────────────────────────────────────────────────────

/// `Rein`'s control indices, in panel order.
mod rein {
    /// Which track performs the modulation.
    pub(super) const SOURCE: usize = 0;
    /// How far ahead of the playhead it reads that part.
    pub(super) const LOOKAHEAD: usize = 1;
    /// How much velocity drives the targets.
    pub(super) const VELOCITY: usize = 2;
    /// How much the pitch does.
    pub(super) const PITCH: usize = 3;
    /// How much the note density does.
    pub(super) const DENSITY: usize = 4;
    /// How fast a target may move.
    pub(super) const GLIDE: usize = 5;
    /// How the move is shaped.
    pub(super) const CURVE: usize = 6;
    /// The first thing it drives.
    pub(super) const TARGET_A: usize = 7;
    /// The second.
    pub(super) const TARGET_B: usize = 8;
    /// Dry to wet.
    pub(super) const MIX: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **How often a target is recomputed**, in milliseconds.
///
/// ▶ § 2: *"control rate 1 ms with slew error under 0.5 percent"*. ⚠ A control
/// rate rather than per sample, because a filter's coefficients cost a `tan`
/// and three divides to solve and a millisecond is forty times finer than the
/// ear resolves a filter sweep. ⛔ **And the solve happens on the tick** — once
/// at the start of a block and again whenever a tick moves a target, for both
/// channels at once. It used to run every sample, twice, re-solving a corner
/// that only a tick can move.
const REIN_CONTROL_MS: f64 = 1.0;

/// ⛔ **What one of `Rein`'s two targets is pointed at.**
///
/// ⚠ **An enum rather than an index**, so the two targets and the gate that
/// measures them cannot disagree about what `2` means.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReinTarget {
    /// The filter's corner.
    Cutoff,
    /// How hard the waveshaper is driven.
    Drive,
    /// How long the echo is.
    DelayTime,
    /// Nothing at all.
    Off,
}

impl ReinTarget {
    /// Which target `index` names.
    ///
    /// ⚠ **`Off` is index ZERO, and that is a crate-wide invariant** rather
    /// than a preference: `Params::on` answers `index >= 1`, so a control that
    /// offered `Off` anywhere else would read as *on* to every device that
    /// asked. `every_switch_in_the_crate_reads_off_then_on` caught this one
    /// with `Off` at index 3.
    fn of(index: usize) -> Self {
        match index {
            1 => Self::Cutoff,
            2 => Self::Drive,
            3 => Self::DelayTime,
            _ => Self::Off,
        }
    }
}

/// ⛔ **The longest echo `Delay Time` can reach**, in seconds.
const REIN_MAX_DELAY: f64 = 0.5;

/// `Rein` — an effect performed by a MIDI clip rather than an LFO.
pub(crate) struct Rein {
    /// Its controls.
    params: Params,
    /// The filter, one per channel.
    filter: [Svf; CHANNELS],
    /// The echo, one per channel.
    echo: [Vec<f64>; CHANNELS],
    /// Where each echo is writing.
    echo_cursor: usize,
    /// ⛔ The value each target has reached, `0.0 ..= 1.0`, after the slew.
    reached: [f64; 2],
    /// Frames until the next control tick.
    until_next: f64,
    /// ⛔ **Where the echo's read head is, in samples** — moved a step per
    /// SAMPLE towards what the last tick asked for, never jumped. `None` while
    /// no target drives the echo time.
    echo_now: Option<f64>,
    /// How far it moves each sample until the next tick.
    echo_step: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Rein {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            filter: [
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
            ],
            echo: [vec![0.0; 1], vec![0.0; 1]],
            echo_cursor: 0,
            reached: [0.0; 2],
            until_next: 0.0,
            echo_now: None,
            echo_step: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔⛔ **WHAT THE NOMINATED PART IS ASKING FOR**, `0.0 ..= 1.0`.
    ///
    /// ▶ § 2: *"velocity, pitch … and note density drive cutoff, drive and
    /// delay time"*. Each contributes what its depth control allows and the
    /// three are summed — a part played harder, higher and busier asks for
    /// more of all three at once, which is what a performance does.
    ///
    /// ⚠ **Read AHEAD of the playhead**, which is the whole advantage: an
    /// envelope follower hears the result and lags it, and a device that reads
    /// the score can start the move on the note's rise.
    fn asked_for(&self, context: &Context) -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let source = self.params.get(rein::SOURCE) as usize;
        if source == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let beats = self.params.get(rein::LOOKAHEAD).round() as u32;
        let sounding = context.sounding_within(source, beats);
        let pulse = context.pulse_on(source);

        let velocity = f64::from(pulse.velocity) * self.params.get(rein::VELOCITY) / 100.0;

        // ⛔ **Pitch as a place on the keyboard**, from the highest note
        // sounding. ⚠ The highest rather than the lowest: a part's melody is
        // what a producer hears it *as*, and a held bass note under it should
        // not pin the modulation to the bottom of the range.
        let mut highest = None;
        for note in (0..128_u8).rev() {
            if sounding.contains(note) {
                highest = Some(note);
                break;
            }
        }
        let pitch = highest.map_or(0.0, |note| f64::from(note) / 127.0)
            * self.params.get(rein::PITCH)
            / 100.0;

        // ⛔ **Density against a full bar of sixteenths.** ⚠ Four notes in a
        // beat is busy; sixteen would be a roll, and a scale that only reached
        // its top on a roll would be a control nobody could use.
        const BUSY: f64 = 4.0;
        let density =
            (f64::from(pulse.density) / BUSY).min(1.0) * self.params.get(rein::DENSITY) / 100.0;

        (velocity + pitch + density).clamp(0.0, 1.0)
    }

    /// ⛔⛔ **HOW FAR TOWARDS ITS TARGET A SLEW MOVES IN ONE CONTROL TICK.**
    ///
    /// ▶ § 2: *"modulation reaches 90 percent of target within ±0.5 ms"* — of
    /// the time `Glide` names. ⚠ **A one-pole reaches 90 % at 2.3 time
    /// constants, not at one**, so a device that set the time constant to the
    /// dialled figure arrives at 63 % when the panel says it has arrived. That
    /// is the error every slew limiter ships with once; the 2.303 is what
    /// makes the control mean what it says.
    ///
    /// ⚠ Zero glide is instant, which is a jump rather than a very fast slew.
    fn slew(glide_s: f64) -> f64 {
        if glide_s <= 0.0 {
            return 1.0;
        }
        let constant = glide_s / 2.303;
        1.0 - (-(REIN_CONTROL_MS / 1_000.0) / constant).exp()
    }

    /// ⛔ **Both targets, in order, from where the slew has reached** — the
    /// cutoff, the drive and the echo time. ⚠ Points the filter at the cutoff
    /// too, once for both channels: the design is shared, the state is not.
    fn aim(&mut self, targets: [ReinTarget; 2]) -> (Option<f64>, f64, Option<f64>) {
        // ⛔ A target set to `Off` is not applied at all rather than applied at
        // zero — zero cutoff is silence, which is not what "off" means.
        let mut cutoff = None;
        let mut drive = 0.0;
        let mut delay = None;
        for (slot, target) in targets.iter().enumerate() {
            let value = self.reached[slot];
            match target {
                // ⚠ Two decades of sweep, from 200 Hz to 20 kHz, which is the
                // range a filter performed by a part wants.
                ReinTarget::Cutoff => cutoff = Some(200.0 * 100.0_f64.powf(value)),
                ReinTarget::Drive => drive = value,
                ReinTarget::DelayTime => delay = Some(value * REIN_MAX_DELAY),
                ReinTarget::Off => {}
            }
        }
        if let Some(hz) = cutoff {
            let design = Band::low_pass(hz.clamp(20.0, self.sample_rate * 0.45), 0.707)
                .coefficients(self.sample_rate);
            for filter in &mut self.filter {
                filter.set_coefficients(design);
            }
        }
        (cutoff, drive, delay)
    }

    /// ⛔ **`travel` shaped by `Curve`.**
    ///
    /// ⚠ Fifty per cent is a straight line, below it is concave and above it
    /// convex — so one control covers "opens late" and "opens early" without a
    /// second one to say which.
    fn shaped(&self, travel: f64) -> f64 {
        let curve = self.params.get(rein::CURVE) / 100.0;
        // ⚠ An exponent from 4 (concave) through 1 (linear) to 1/4 (convex).
        let exponent = 4.0_f64.powf(1.0 - curve * 2.0);
        travel.clamp(0.0, 1.0).powf(exponent)
    }
}

impl StockDevice for Rein {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let room = (REIN_MAX_DELAY * sample_rate).ceil() as usize + 2;
        self.echo = [vec![0.0; room], vec![0.0; room]];
        self.echo_cursor = 0;
        self.reached = [0.0; 2];
        self.until_next = 0.0;
        self.echo_now = None;
        self.echo_step = 0.0;
        for filter in &mut self.filter {
            filter.set(Band::low_pass(20_000.0, 0.707), sample_rate);
            filter.reset();
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ **None, and the look-ahead does not change that.** Reading the
        // arrangement's structure ahead of the playhead costs no delay — it is
        // not a buffer. § 2.1a.
        0
    }

    fn reset(&mut self) {
        for lane in &mut self.echo {
            lane.fill(0.0);
        }
        self.echo_cursor = 0;
        for filter in &mut self.filter {
            filter.reset();
        }
        self.echo_now = None;
        self.echo_step = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }

        let wanted = self.shaped(self.asked_for(&block.context));
        let glide_s = self.params.get(rein::GLIDE) / 1_000.0;
        let mix = self.params.get(rein::MIX) / 100.0;
        let targets = [
            ReinTarget::of(self.params.index_at(rein::TARGET_A)),
            ReinTarget::of(self.params.index_at(rein::TARGET_B)),
        ];

        // ⛔ **The slew, at the control rate.** § 2 asks for a millisecond
        // control rate and a slew error under half a per cent; a one-pole
        // reaches 90 % of its target in 2.3 time constants, so the coefficient
        // is scaled to put the *dialled* time at the 90 % point rather than at
        // a third of the way there.
        let tick = REIN_CONTROL_MS * self.sample_rate / 1_000.0;
        let coefficient = Self::slew(glide_s);

        let room = self.echo[0].len();
        // ⚠ What the targets ask for only moves when `reached` does — at the
        // start of the block, and on a tick — so it is solved there.
        let (mut cutoff, mut drive, _) = self.aim(targets);
        // ⚠ The furthest back a two-point read can reach in the ring.
        #[allow(clippy::cast_precision_loss)]
        let deepest = room.saturating_sub(2) as f64;
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.until_next += tick;
                for reached in &mut self.reached {
                    *reached += (wanted - *reached) * coefficient;
                }
                let delay;
                (cutoff, drive, delay) = self.aim(targets);
                // ⛔⛔ **THE ECHO TIME GLIDES BETWEEN TICKS.** The slew is
                // solved every millisecond — which is right — but the delay
                // it gave was then held as a whole number of samples until
                // the next tick: a staircase with a discontinuity every
                // millisecond, heard as a 1 kHz buzz on anything it moved.
                // Now the tick sets where the head is GOING, and it travels
                // there a step a sample, read between samples.
                match (delay, self.echo_now) {
                    (Some(seconds), Some(now)) => {
                        let goal = (seconds * self.sample_rate).clamp(0.0, deepest);
                        self.echo_step = (goal - now) / tick.max(1.0);
                    }
                    (Some(seconds), None) => {
                        self.echo_now = Some((seconds * self.sample_rate).clamp(0.0, deepest));
                        self.echo_step = 0.0;
                    }
                    (None, _) => {
                        self.echo_now = None;
                        self.echo_step = 0.0;
                    }
                }
            }
            let echo_at = match self.echo_now {
                Some(now) => {
                    let moved = (now + self.echo_step).clamp(0.0, deepest);
                    self.echo_now = Some(moved);
                    Some(moved)
                }
                None => None,
            };
            // ⛔ **Drive fades IN with itself.** At a drive of zero the stage
            // used to be skipped and at 0.001 it was a whole `tanh` — the
            // smallest move off zero was a step from clean to seven per cent
            // of saturation. Crossfading by the drive makes zero and nearly
            // zero sound nearly the same, and full drive what it was.
            let shaping = drive.clamp(0.0, 1.0);

            let at = self.echo_cursor;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                let mut wet = dry;
                if cutoff.is_some() {
                    wet = self.filter[channel].process(wet);
                }
                if shaping > 0.0 {
                    // ⚠ A soft saturation, so full drive is loud rather than
                    // square.
                    let gain = 1.0 + shaping * 9.0;
                    let shaped = (wet * gain).tanh() / (1.0 + shaping * 2.0);
                    wet = shaping.mul_add(shaped - wet, wet);
                }
                // ⛔ **Written BEFORE it is read**, so an echo time of zero
                // is the sample that just arrived. The read used to come
                // first, and `behind == 0` then read the OLDEST slot — the one
                // about to be overwritten, half a second old — so a part
                // asking for no echo got a half-second one.
                self.echo[channel][at] = wet;
                if let Some(behind) = echo_at {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let whole = behind.floor() as usize;
                    let fraction = behind - behind.floor();
                    let newer = self.echo[channel][(at + room - whole) % room];
                    let older = self.echo[channel][(at + room - whole - 1) % room];
                    let heard = fraction.mul_add(older - newer, newer);
                    wet = wet * 0.5 + heard * 0.5;
                }
                lane[index] = dry + (wet - dry) * mix;
            }
            self.echo_cursor = (at + 1) % room;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Lookahead, PitchSet};
    use crate::registry;
    use crate::testing::{render, silence_in_silence_out, sine, GATE_RATE};

    /// One of the three, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    /// ⛔ **Run a signal through a device with a chosen look-ahead.**
    ///
    /// ▶ **This helper IS the gate suite's advantage check.** § 4 distinguishes
    /// a timeline device from a look-ahead buffer by *changing the structure
    /// without changing a sample of audio* — which is exactly what varying the
    /// `Lookahead` while holding the signal does.
    fn render_with(device: &mut dyn StockDevice, signal: &[f64], lookahead: Lookahead) -> Vec<f64> {
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            lookahead,
            ..Context::default()
        };
        let block = 128;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let take = block.min(signal.len() - at);
            scratch[..take].copy_from_slice(&signal[at..at + take]);
            scratch[block..block + take].copy_from_slice(&signal[at..at + take]);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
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
            ("waypoint", waypoint::COUNT, "threshold"),
            ("guard", guard::COUNT, "threshold"),
            ("lantern", lantern::COUNT, "time"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn none_of_the_three_declares_latency() {
        // ⛔⛔ **THE ADVANTAGE, STATED AS A NUMBER.** Reading the arrangement
        // ahead of the playhead costs nothing. A device that declared latency
        // here would have turned the advantage into the cost it exists to
        // avoid — § 2.1a's whole distinction.
        for type_id in ["waypoint", "guard", "lantern"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }

    #[test]
    fn a_compressor_moves_before_the_section_does() {
        // ⛔⛔ **THE GATE THAT SEPARATES A TIMELINE DEVICE FROM A PLUGIN.** The
        // *same samples* go in twice; the only difference is that a section
        // boundary is coming. If the output is identical, the device is not
        // reading the arrangement — which is what every other compressor in the
        // world cannot do.
        let signal = sine(220.0, 0.35, 24_000, GATE_RATE);

        let mut far = device("waypoint");
        far.set_param(waypoint::THRESHOLD, -6.0);
        far.set_param(waypoint::LANDING, -40.0);
        far.set_param(waypoint::RATIO, 8.0);
        far.set_param(waypoint::LOOK_AHEAD, 2.0);
        let quiet = render_with(far.as_mut(), &signal, Lookahead::default());

        let mut near = device("waypoint");
        near.set_param(waypoint::THRESHOLD, -6.0);
        near.set_param(waypoint::LANDING, -40.0);
        near.set_param(waypoint::RATIO, 8.0);
        near.set_param(waypoint::LOOK_AHEAD, 2.0);
        let held = render_with(
            near.as_mut(),
            &signal,
            Lookahead {
                // ⚠ Half a bar out, well inside a two-bar window.
                next_section_ticks: Some(1_920),
                ..Lookahead::default()
            },
        );

        let peak = |out: &[f64]| out[12_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()));
        let without = peak(&quiet);
        let with = peak(&held);
        assert!(without > 0.05, "the compressor silenced everything");
        assert!(
            with < without * 0.5,
            "an approaching section changed the level from {without:.4} to {with:.4}"
        );
    }

    #[test]
    fn a_gate_opens_for_a_note_that_has_not_arrived_yet() {
        // ⛔⛔ **A threshold cannot do this.** By the time the level is there,
        // the transient is past. Reading the note grid ahead is what lets the
        // gate be open when the hit lands.
        let quiet = sine(400.0, 0.002, 8_000, GATE_RATE);

        let mut shut = device("guard");
        shut.set_param(guard::THRESHOLD, -20.0);
        shut.set_param(guard::FLOOR, -60.0);
        let closed = render_with(shut.as_mut(), &quiet, Lookahead::default());

        let mut ready = device("guard");
        ready.set_param(guard::THRESHOLD, -20.0);
        ready.set_param(guard::FLOOR, -60.0);
        // ⚠ **Inside the Grid Bias**: a fortieth of a beat is 12.5 ms at
        // 120 bpm, against the 20 ms default. This used to put the note a
        // quarter of a beat — 125 ms — away, and passed only because of
        // CRD7: any note inside the look-ahead held the gate open. See
        // `a_note_further_away_than_the_grid_bias_does_not_hold_the_gate_open`.
        let opened = render_with(
            ready.as_mut(),
            &quiet,
            Lookahead {
                next_note_ticks: Some(u64::from(Context::default().ppq) / 40),
                ..Lookahead::default()
            },
        );

        let peak = |out: &[f64]| out[4_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()));
        assert!(
            peak(&opened) > peak(&closed) * 10.0,
            "the gate passed {:.6} with a note coming and {:.6} without",
            peak(&opened),
            peak(&closed)
        );
    }

    #[test]
    fn a_note_further_away_than_the_grid_bias_does_not_hold_the_gate_open() {
        // ⛔⛔ **CRD7 — `window.min(bias.max(window))` IS ALWAYS `window`.**
        // ▶ Grid Bias did nothing: any note anywhere inside the look-ahead —
        // a bar away, four bars away — held the gate open, so on a busy part
        // `Guard` never closed at all. The bias is how far before a note it
        // opens, capped by how far it can see.
        let quiet = sine(400.0, 0.002, 8_000, GATE_RATE);
        let run = |ticks: u64| -> f64 {
            let mut gate = device("guard");
            gate.set_param(guard::THRESHOLD, -20.0);
            gate.set_param(guard::FLOOR, -60.0);
            gate.set_param(guard::GRID_BIAS, 20.0);
            let out = render_with(
                gate.as_mut(),
                &quiet,
                Lookahead {
                    next_note_ticks: Some(ticks),
                    ..Lookahead::default()
                },
            );
            out[4_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()))
        };
        // ⚠ A beat away at 120 bpm is 500 ms — far outside a 20 ms bias.
        let far = run(u64::from(Context::default().ppq));
        // ⚠ A fortieth of a beat is 12.5 ms — inside it.
        let near = run(u64::from(Context::default().ppq) / 40);
        assert!(
            far < 0.002 * 0.01,
            "a note a beat away held the gate open: it passed {far:.6}"
        );
        assert!(
            near > 0.002 * 0.5,
            "a note inside the bias did not open the gate: {near:.6}"
        );
    }

    #[test]
    fn a_gate_threshold_means_the_level_of_the_signal() {
        // ⛔ **CRD9** for `Guard`: the band filters ran on the RECTIFIED
        // signal, which strips its DC — and the DC is most of what a level
        // is. A peak detector on what is left reads a steady tone about four
        // decibels under its level, so a tone two decibels over the threshold
        // was gated.
        let tone = sine(1_000.0, level::from_db(-30.0), 24_000, GATE_RATE);
        let mut gate = device("guard");
        gate.set_param(guard::THRESHOLD, -32.0);
        gate.set_param(guard::FLOOR, -60.0);
        let out = render_with(gate.as_mut(), &tone, Lookahead::default());
        let passed = crate::testing::magnitude_at(&out[12_000..], 1_000.0, GATE_RATE);
        let went_in = crate::testing::magnitude_at(&tone[12_000..], 1_000.0, GATE_RATE);
        assert!(
            (passed / went_in - 1.0).abs() < 0.05,
            "a tone above the threshold came through at {:.2} dB",
            level::to_db(passed / went_in)
        );
    }

    /// ⛔ Render through `device` with a section boundary at frame `boundary`,
    /// the context counting down to it block by block the way the engine
    /// does, and in blocks of `block`.
    fn render_towards(
        device: &mut dyn StockDevice,
        signal: &[f64],
        boundary: usize,
        block: usize,
        tempo_bpm: f64,
    ) -> Vec<f64> {
        let ppq = f64::from(Context::default().ppq);
        let per_beat = GATE_RATE * 60.0 / tempo_bpm;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let take = block.min(signal.len() - at);
            let next_section_ticks = (at <= boundary).then(|| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let ticks = ((boundary - at) as f64 / per_beat * ppq).round() as u64;
                ticks
            });
            let context = Context {
                sample_rate: GATE_RATE,
                tempo_bpm,
                rolling: true,
                lookahead: Lookahead {
                    next_section_ticks,
                    ..Lookahead::default()
                },
                ..Context::default()
            };
            scratch[..take].copy_from_slice(&signal[at..at + take]);
            scratch[block..block + take].copy_from_slice(&signal[at..at + take]);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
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
    fn halving_into_a_boundary_glides_rather_than_jumping_every_block() {
        // ⛔ **Lantern's Halve recomputed the read head once a BLOCK**, so the
        // "acceleration into the drop" was a staircase — a jump in the read
        // position every 480 frames, heard as a click every 10 ms — and a
        // different staircase at every host period.
        //
        // ⚠ At 3 000 bpm a tick is exactly a sample, so the context the engine
        // would hand each block is exact at every block size and the only
        // thing that can differ is the device.
        let signal = sine(300.0, 0.4, 48_000, GATE_RATE);
        let run = |block: usize| -> Vec<f64> {
            let mut lantern = device("lantern");
            lantern.set_param(lantern::ACTION, 1.0); // halve
            lantern.set_param(lantern::APPROACH, 1.0);
            lantern.set_param(lantern::MIX, 100.0);
            render_towards(lantern.as_mut(), &signal, 40_000, block, 3_000.0)
        };
        let reference = run(1);
        for block in [480_usize, 441] {
            let worst = run(block)
                .iter()
                .zip(&reference)
                .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
            assert!(
                worst < 1e-6,
                "halving in {block}-frame blocks differed from one frame at a time by {worst:.5}"
            );
        }
    }

    #[test]
    fn a_flush_leaves_nothing_from_before_the_boundary_after_it() {
        // ⛔ **Lantern's Flush never emptied the line.** It turned the
        // feedback and the output down INTO the boundary — and then, past it,
        // turned the output back up on a line still holding everything that
        // was written in the last beat before the drop. The echoes of the
        // build-up landed on the drop, which is what the device exists to
        // stop.
        let boundary = 48_000;
        let mut signal = sine(500.0, 0.5, boundary, GATE_RATE);
        signal.extend(vec![0.0; 96_000]);
        let mut lantern = device("lantern");
        lantern.set_param(lantern::ACTION, 2.0); // flush
        lantern.set_param(lantern::APPROACH, 1.0);
        lantern.set_param(lantern::FEEDBACK, 70.0);
        lantern.set_param(lantern::MIX, 100.0);
        let out = render_towards(lantern.as_mut(), &signal, boundary, 480, 120.0);
        let after = out[boundary + 480..]
            .iter()
            .fold(0.0_f64, |w, s| w.max(s.abs()));
        assert!(
            after < 1e-6,
            "past the boundary the flushed delay still played {after:.5}"
        );
    }

    #[test]
    fn a_delay_flushes_itself_into_the_boundary() {
        // ⛔ **The tail runs OUT rather than being cut.** A cut is a click, and
        // this device exists to avoid the mess a manual flush makes.
        let mut burst = vec![0.0_f64; 48_000];
        for (index, slot) in burst.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 500.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }

        let settings = |device: &mut dyn StockDevice| {
            device.set_param(lantern::FEEDBACK, 85.0);
            device.set_param(lantern::MIX, 100.0);
            device.set_param(lantern::ACTION, 2.0); // flush
            device.set_param(lantern::APPROACH, 1.0);
        };

        let mut running = device("lantern");
        settings(running.as_mut());
        let kept = render_with(running.as_mut(), &burst, Lookahead::default());

        let mut clearing = device("lantern");
        settings(clearing.as_mut());
        let flushed = render_with(
            clearing.as_mut(),
            &burst,
            Lookahead {
                next_section_ticks: Some(480),
                ..Lookahead::default()
            },
        );

        let tail = |out: &[f64]| out[36_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()));
        assert!(tail(&kept) > 1e-3, "the delay had no tail to flush");
        assert!(
            tail(&flushed) < tail(&kept) * 0.25,
            "the flush left {:.6} against {:.6}",
            tail(&flushed),
            tail(&kept)
        );
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["waypoint", "guard", "lantern"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn with_nothing_ahead_they_are_ordinary_devices() {
        // ⚠ Most of a song has no section boundary within two bars, and the
        // devices have to be usable there — a compressor that only worked near
        // a marker would be one nobody could put on a track.
        let signal = sine(300.0, 0.3, 8_000, GATE_RATE);
        for type_id in ["waypoint", "guard", "lantern"] {
            let mut device = device(type_id);
            let out = render(device.as_mut(), &signal, 128);
            assert!(
                out.iter().any(|sample| sample.abs() > 1e-4),
                "{type_id} silenced a track with nothing ahead of it"
            );
        }
    }

    /// ⛔ A context whose channel 1 is sounding `notes` at `velocity`.
    fn performing<'a>(
        sounding: &'a [PitchSet],
        pulse: &'a [crate::device::TrackPulse],
    ) -> Context<'a> {
        Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            sounding,
            sounding_soon: sounding,
            sounding_ahead: sounding,
            pulse,
            ..Context::default()
        }
    }

    /// A set holding every pitch in `notes`.
    fn rein_notes(notes: &[u8]) -> PitchSet {
        let mut set = PitchSet::new();
        for note in notes {
            set.insert(*note);
        }
        set
    }

    /// ⛔ Render `signal` through `device` with that performance.
    fn reined(
        device: &mut dyn StockDevice,
        signal: &[f64],
        context: Context<'_>,
        block: usize,
    ) -> Vec<f64> {
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let take = block.min(signal.len() - at);
            scratch.fill(0.0);
            {
                let (head, rest) = scratch.split_at_mut(block);
                head[..take].copy_from_slice(&signal[at..at + take]);
                rest[..take].copy_from_slice(&signal[at..at + take]);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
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
    fn reins_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("rein").expect("in the roster");
        let ids = [
            "source",
            "lookahead",
            "velocity_depth",
            "pitch_track",
            "density_depth",
            "glide",
            "curve",
            "target_a",
            "target_b",
            "mix",
        ];
        assert_eq!(spec.params.len(), rein::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
    }

    #[test]
    fn the_part_drives_the_target_and_a_silent_part_does_not() {
        // ⛔⛔ **THE WHOLE CLAIM**: *"an effect performed by a MIDI clip, not an
        // LFO"*. A device that read nothing would be an ordinary filter, and
        // the only way to tell is to change the part and hear the filter move.
        let render = |velocity: f32| -> f64 {
            let mut device = registry::build("rein", GATE_RATE, 512).expect("built");
            device.set_param(rein::SOURCE, 1.0);
            device.set_param(rein::VELOCITY, 100.0);
            device.set_param(rein::GLIDE, 0.0);
            device.set_param(rein::TARGET_A, 1.0);
            device.set_param(rein::MIX, 100.0);
            let sounding = [PitchSet::new(), rein_notes(&[60])];
            let pulse = [
                crate::device::TrackPulse::default(),
                crate::device::TrackPulse {
                    velocity,
                    density: 1,
                },
            ];
            // ⚠ A tone well above the closed cutoff and well below the open
            // one, so the filter's position is the only thing that can change
            // its level.
            let signal = crate::testing::sine(4_000.0, 0.5, 1 << 15, GATE_RATE);
            let out = reined(device.as_mut(), &signal, performing(&sounding, &pulse), 512);
            crate::testing::magnitude_at(&out[1 << 13..], 4_000.0, GATE_RATE)
        };

        let soft = render(0.0);
        let hard = render(1.0);
        assert!(
            hard > soft * 4.0,
            "a hard part opened the filter to {hard:.4} against {soft:.4} for a soft one"
        );
    }

    #[test]
    fn the_slew_reaches_ninety_per_cent_when_glide_says_it_should() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"modulation reaches 90 percent of
        // target within ±0.5 ms; control rate 1 ms with slew error under 0.5
        // percent"*.
        //
        // ▶ **Measured on the control path, not through the filter.** A tone
        // at the cutoff reaches 90 % of its final level well after the *control*
        // does — the filter's own response near its corner is a curve, and
        // reading the audio measures the two together. § 2's claim is about the
        // modulation, so this iterates exactly what the device iterates.
        for glide_ms in [10.0_f64, 50.0, 100.0, 500.0] {
            let coefficient = Rein::slew(glide_ms / 1_000.0);
            let mut reached = 0.0_f64;
            let mut ticks = 0_usize;
            while reached < 0.9 {
                reached += (1.0 - reached) * coefficient;
                ticks += 1;
                assert!(ticks < 100_000, "the slew never arrived at {glide_ms} ms");
            }
            // ⚠ One tick is one millisecond, so the count IS the time.
            #[allow(clippy::cast_precision_loss)]
            let at_ms = ticks as f64 * REIN_CONTROL_MS;
            assert!(
                (at_ms - glide_ms).abs() <= 0.5 + REIN_CONTROL_MS,
                "Glide at {glide_ms} ms reached 90 % at {at_ms} ms"
            );
        }

        // ⛔ **The presence half.** A coefficient of one would satisfy every
        // assertion above by arriving on the first tick.
        assert!(
            Rein::slew(0.1) < 0.05,
            "a hundred-millisecond glide moves {} of the way in a millisecond",
            Rein::slew(0.1)
        );
        assert!(
            (Rein::slew(0.0) - 1.0).abs() < f64::EPSILON,
            "zero glide should be instant"
        );
    }

    #[test]
    fn the_same_part_renders_the_same_audio_twice() {
        // ⛔ § 2: *"identical MIDI renders byte-identical output"*. A
        // performed effect that drifted between renders would mean a bounce
        // did not match what the producer approved — the same claim `Filings`
        // makes about its seed, for the same reason.
        let render = || -> Vec<u64> {
            let mut device = registry::build("rein", GATE_RATE, 512).expect("built");
            device.set_param(rein::SOURCE, 1.0);
            device.set_param(rein::VELOCITY, 100.0);
            device.set_param(rein::DENSITY, 100.0);
            device.set_param(rein::PITCH, 100.0);
            device.set_param(rein::TARGET_A, 1.0);
            device.set_param(rein::TARGET_B, 3.0);
            device.set_param(rein::MIX, 100.0);
            let sounding = [PitchSet::new(), rein_notes(&[60, 67])];
            let pulse = [
                crate::device::TrackPulse::default(),
                crate::device::TrackPulse {
                    velocity: 0.8,
                    density: 3,
                },
            ];
            let signal = crate::testing::sine(1_000.0, 0.4, 1 << 15, GATE_RATE);
            reined(device.as_mut(), &signal, performing(&sounding, &pulse), 512)
                .iter()
                .map(|x| x.to_bits())
                .collect()
        };
        let once = render();
        let again = render();
        assert_eq!(once, again, "the same part rendered differently");
        let loudest = once
            .iter()
            .map(|bits| f64::from_bits(*bits).abs())
            .fold(0.0_f64, f64::max);
        assert!(loudest > 0.01, "there was nothing to compare");
    }

    /// A `Rein` asking for `velocity` of the part on channel one, driving
    /// `target_a` alone, with every other depth at zero.
    fn rein_on(target_a: f64, velocity_depth: f64, glide_ms: f64) -> Box<dyn StockDevice> {
        let mut device = registry::build("rein", GATE_RATE, 512).expect("built");
        device.set_param(rein::SOURCE, 1.0);
        device.set_param(rein::VELOCITY, velocity_depth);
        device.set_param(rein::PITCH, 0.0);
        device.set_param(rein::DENSITY, 0.0);
        device.set_param(rein::CURVE, 50.0);
        device.set_param(rein::GLIDE, glide_ms);
        device.set_param(rein::TARGET_A, target_a);
        device.set_param(rein::TARGET_B, 0.0);
        device.set_param(rein::MIX, 100.0);
        device
    }

    #[test]
    fn an_echo_time_of_zero_is_the_sample_that_just_arrived() {
        // ⛔ **`behind == 0` read the OLDEST slot in the ring** — the one about
        // to be overwritten, half a second old — because the read came before
        // the write. A part asking for no echo got a half-second echo.
        let mut device = rein_on(3.0, 100.0, 0.0);
        let sounding = [PitchSet::new(), rein_notes(&[60])];
        let pulse = [
            crate::device::TrackPulse::default(),
            crate::device::TrackPulse {
                velocity: 0.0,
                density: 0,
            },
        ];
        let mut rng = crate::rng::stream(5, "test/rein/zero");
        let signal: Vec<f64> = (0..48_000).map(|_| 0.4 * rng.bipolar()).collect();
        let out = reined(device.as_mut(), &signal, performing(&sounding, &pulse), 480);
        let worst = out
            .iter()
            .zip(&signal)
            .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
        assert!(
            worst < 1e-9,
            "an echo time of zero changed the signal by {worst:.4}"
        );
    }

    #[test]
    fn a_moving_echo_time_glides_rather_than_stepping_every_millisecond() {
        // ⛔ **The echo's read head jumped once per control tick.** The slew
        // is computed every millisecond — which is right — but the delay it
        // gives was then read as a whole number of samples until the next
        // tick, so a moving echo time was a staircase: a discontinuity every
        // millisecond, heard as a 1 kHz buzz on anything it moved.
        let mut device = rein_on(3.0, 100.0, 300.0);
        let sounding = [PitchSet::new(), rein_notes(&[60])];
        let pulse = |velocity: f32| {
            [
                crate::device::TrackPulse::default(),
                crate::device::TrackPulse {
                    velocity,
                    density: 0,
                },
            ]
        };
        // ⚠ **Half a second of the part asking for nothing first**, so the
        // line holds the tone as far back as the echo can reach — a read
        // head moving through a line that is still empty hears silence, and
        // the first version of this test measured that silence.
        let signal = sine(50.0, 0.4, 48_000, GATE_RATE);
        let (warm, measured) = signal.split_at(24_480);
        let resting = pulse(0.0);
        let _ = reined(device.as_mut(), warm, performing(&sounding, &resting), 480);
        let playing = pulse(1.0);
        let out = reined(
            device.as_mut(),
            measured,
            performing(&sounding, &playing),
            480,
        );
        let mut high = crate::filter::Cascade::butterworth(
            crate::filter::Shape::HighPass,
            1_000.0,
            4,
            GATE_RATE,
        );
        let total: f64 = out[480..14_400].iter().map(|s| s * s).sum();
        let above: f64 = out[..14_400]
            .iter()
            .enumerate()
            .map(|(index, s)| {
                let filtered = high.process(*s);
                if index >= 480 {
                    filtered * filtered
                } else {
                    0.0
                }
            })
            .sum();
        let db = level::power_to_db(above / total);
        assert!(
            db < -40.0,
            "a gliding echo time put {db:.1} dB of its output above 1 kHz"
        );
    }

    #[test]
    fn drive_leaves_the_signal_alone_as_it_goes_to_zero() {
        // ⛔ **At a drive of zero the stage was skipped; at a drive of 0.001 it
        // was a whole `tanh`** — so the smallest move off zero was a step from
        // clean to seven per cent of saturation. The stage now fades in with
        // the drive, so zero and nearly zero sound nearly the same.
        let mut device = rein_on(2.0, 1.0, 0.0);
        let sounding = [PitchSet::new(), rein_notes(&[60])];
        let pulse = [
            crate::device::TrackPulse::default(),
            crate::device::TrackPulse {
                velocity: 0.1,
                density: 0,
            },
        ];
        let signal = sine(300.0, 0.5, 24_000, GATE_RATE);
        let out = reined(device.as_mut(), &signal, performing(&sounding, &pulse), 480);
        let worst = out[480..]
            .iter()
            .zip(&signal[480..])
            .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
        assert!(
            worst < 0.005,
            "a thousandth of drive moved a 0.5 sine by {worst:.4}"
        );
    }

    #[test]
    fn a_target_set_to_off_is_not_applied_at_zero() {
        // ⛔ **`Off` and "at the bottom of its range" are different things.** A
        // cutoff at zero is silence; a cutoff that is off is a filter that is
        // not there. The first version of a device like this always ships the
        // first one.
        let mut device = registry::build("rein", GATE_RATE, 512).expect("built");
        device.set_param(rein::SOURCE, 0.0);
        device.set_param(rein::TARGET_A, 0.0);
        device.set_param(rein::TARGET_B, 0.0);
        device.set_param(rein::MIX, 100.0);
        let signal = crate::testing::sine(8_000.0, 0.5, 1 << 14, GATE_RATE);
        let out = reined(device.as_mut(), &signal, performing(&[], &[]), 512);
        let before = crate::testing::magnitude_at(&signal[1 << 12..], 8_000.0, GATE_RATE);
        let after = crate::testing::magnitude_at(&out[1 << 12..], 8_000.0, GATE_RATE);
        assert!(
            (after / before - 1.0).abs() < 0.01,
            "both targets off still changed the signal by {:.3}",
            after / before
        );
    }

    /// ⛔ **Render with EVERYTHING coming at frame `at`** — a section, a note
    /// and a clip — the context counting down to it block by block the way
    /// the engine does. ⚠ At 3 000 bpm a tick is exactly a sample, so the
    /// context is exact at every block size and the only thing that can
    /// differ between two block sizes is the device.
    fn render_counting(
        device: &mut dyn StockDevice,
        signal: &[f64],
        at_frame: usize,
        block: usize,
    ) -> Vec<f64> {
        const TEMPO: f64 = 3_000.0;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let take = block.min(signal.len() - at);
            let away = (at <= at_frame).then(|| (at_frame - at) as u64);
            let context = Context {
                sample_rate: GATE_RATE,
                tempo_bpm: TEMPO,
                rolling: true,
                lookahead: Lookahead {
                    next_section_ticks: away,
                    next_note_ticks: away,
                    next_clip_ticks: away,
                    next_section_level_db: away.map(|_| 6.0),
                },
                ..Context::default()
            };
            scratch[..take].copy_from_slice(&signal[at..at + take]);
            scratch[block..block + take].copy_from_slice(&signal[at..at + take]);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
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
    fn what_is_coming_does_not_change_with_the_hosts_block_size() {
        // ⛔⛔ **The block-size gate, with the context NOT empty.** Every other
        // block-size check hands a device a context with nothing coming, so
        // the one path these devices exist for was never held to it. `Guard`
        // read the next note's distance once a block against a reach in
        // milliseconds, so it opened up to a block early — a different
        // moment at every host period; `Waypoint` moved its threshold target
        // once a block, a staircase under its glide.
        assert_eq!(
            Context::default().ppq,
            960,
            "the 3 000 bpm trick needs 960 ppq"
        );
        let quiet = sine(400.0, 0.002, 40_000, GATE_RATE);
        let hot = sine(400.0, 0.4, 40_000, GATE_RATE);
        /// A device, the controls it is moved to, and what it is fed.
        type Case<'a> = (&'a str, &'a [(usize, f64)], &'a [f64]);
        let cases: [Case<'_>; 3] = [
            (
                "guard",
                &[(guard::THRESHOLD, -20.0), (guard::FLOOR, -60.0)],
                &quiet,
            ),
            (
                "waypoint",
                &[(waypoint::THRESHOLD, -6.0), (waypoint::LANDING, -30.0)],
                &hot,
            ),
            (
                "lantern",
                &[(lantern::ACTION, 1.0), (lantern::MIX, 100.0)],
                &hot,
            ),
        ];
        for (type_id, settings, signal) in cases {
            let run = |block: usize| -> Vec<f64> {
                let mut device = device(type_id);
                for (index, value) in settings {
                    device.set_param(*index, *value);
                }
                render_counting(device.as_mut(), signal, 20_000, block)
            };
            let reference = run(1);
            for block in [480_usize, 441] {
                let worst = run(block)
                    .iter()
                    .zip(&reference)
                    .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
                assert!(
                    worst < 1e-9,
                    "{type_id} in {block}-frame blocks differed from one frame at a time by {worst:.3e} with something coming"
                );
            }
        }

        // ⚠ And `Rein`, with a part performing.
        let sounding = [PitchSet::new(), rein_notes(&[60, 67])];
        let pulse = [
            crate::device::TrackPulse::default(),
            crate::device::TrackPulse {
                velocity: 0.8,
                density: 3,
            },
        ];
        for target in [1.0, 2.0, 3.0] {
            let run = |block: usize| -> Vec<f64> {
                let mut device = rein_on(target, 100.0, 40.0);
                reined(device.as_mut(), &hot, performing(&sounding, &pulse), block)
            };
            let reference = run(1);
            for block in [480_usize, 441] {
                let worst = run(block)
                    .iter()
                    .zip(&reference)
                    .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
                assert!(
                    worst < 1e-9,
                    "rein (target {target}) in {block}-frame blocks differed from one frame at a time by {worst:.3e}"
                );
            }
        }
    }
}
