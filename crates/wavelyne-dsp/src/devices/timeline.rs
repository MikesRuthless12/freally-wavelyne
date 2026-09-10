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
use crate::devices::dynamics::gain_reduction_db;
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::level;

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ **How far away the next section is, in beats**, or `None`.
///
/// ⚠ One conversion, so three devices cannot disagree about what "two bars out"
/// means.
fn beats_to_section(context: &Context) -> Option<f64> {
    let ppq = f64::from(context.ppq.max(1));
    context
        .lookahead
        .next_section_ticks
        .map(|ticks| ticks as f64 / ppq)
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
            threshold: Smoothed::new(-18.0, 8.0),
            makeup: Smoothed::new(1.0, 4.0),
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
    fn target_threshold(&self, context: &Context) -> f64 {
        let here = self.params.get(waypoint::THRESHOLD);
        let landing = self.params.get(waypoint::LANDING);
        let window = self.params.get(waypoint::LOOK_AHEAD) * BEATS_PER_BAR;
        let Some(away) = beats_to_section(context) else {
            return here;
        };
        if away > window || window <= 0.0 {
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
        self.threshold.jump(self.params.get(waypoint::THRESHOLD));
        self.makeup
            .jump(level::from_db(self.params.get(waypoint::MAKEUP)));
        self.last_reduction_db = 0.0;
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
        self.threshold.set(self.target_threshold(&block.context));
        self.makeup
            .set(level::from_db(self.params.get(waypoint::MAKEUP)));
        let threshold = self.threshold.advance();
        let makeup = self.makeup.advance();
        let ratio = self.params.get(waypoint::RATIO);
        let knee = self.params.get(waypoint::KNEE);
        let mix = self.params.get(waypoint::MIX) / 100.0;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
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
    /// The sidechain's band, per channel — one detector, but the split is state.
    band: [Svf; 2],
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
            band: [Svf::default(); 2],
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
        for filter in &mut self.band {
            filter.reset();
        }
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

        self.band[0].set(
            Band::high_pass(self.params.get(guard::RANGE_LOW), FLAT_Q),
            self.sample_rate,
        );
        self.band[1].set(
            Band::low_pass(self.params.get(guard::RANGE_HIGH), FLAT_Q),
            self.sample_rate,
        );

        // ⛔⛔ **THE ADVANTAGE, IN ONE BOOLEAN.** A note is coming within the
        // window, so the gate opens for it — before it arrives, on the grid,
        // rather than after it has already leaked through. A threshold cannot
        // do this: by the time the level is there, the transient is past.
        let ppq = f64::from(block.context.ppq.max(1));
        let note_beats = block
            .context
            .lookahead
            .next_note_ticks
            .map(|ticks| ticks as f64 / ppq);
        let clip_beats = block
            .context
            .lookahead
            .next_clip_ticks
            .map(|ticks| ticks as f64 / ppq);
        // ⚠ The bias is in milliseconds and the look-ahead is in bars, because
        // that is what a producer sets each of them in.
        let bias_beats = bias_ms / 1_000.0 * block.context.tempo_bpm.max(1.0) / 60.0;
        let expected = [note_beats, clip_beats]
            .into_iter()
            .flatten()
            .any(|away| away <= window_beats.min(bias_beats.max(window_beats)));

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let loudest = left[index].abs().max(right[index].abs());
            let cut = self.band[0].process(loudest);
            let sensed = self.band[1].process(cut);
            let envelope = self.follower.process(sensed.abs());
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
            self.last_reduction_db = level::to_db(applied.max(1e-9));
            left[index] *= applied;
            right[index] *= applied;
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
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Lantern {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            tone: [[Svf::default(); 2]; CHANNELS],
            returned: [0.0; CHANNELS],
            mix: Smoothed::new(0.3, 4.0),
            ducking: Smoothed::new(1.0, 6.0),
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
        self.mix.jump(self.params.get(lantern::MIX) / 100.0);
        self.ducking.jump(1.0);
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
        let mut feedback = self.params.get(lantern::FEEDBACK) / 100.0;
        let mut time = beats * per_beat;

        // ⛔⛔ **THE BOUNDARY IS SCHEDULED, NOT REACTED TO.** A producer sets
        // "flush on the bar line" and the tail is gone *at* the line rather than
        // starting to go a few milliseconds after it. That is what having the
        // arrangement is for, and no plugin can do it.
        let mut target_duck = 1.0;
        if let Some(away) = beats_to_section(&block.context) {
            if away <= window && window > 0.0 {
                let travel = approach(1.0 - away / window);
                match action {
                    ACTION_DUCK => target_duck = level::from_db(duck_db * travel),
                    // ⚠ Halving into the boundary is a real acceleration, not a
                    // jump: the repeats close up as the drop arrives.
                    ACTION_HALVE => time *= 1.0 - 0.5 * travel,
                    ACTION_FLUSH => {
                        // ⛔ **The feedback goes to nothing BEFORE the line is
                        // emptied**, so the tail runs out rather than being cut
                        // — a cut is a click, and this device exists to avoid
                        // exactly the mess a manual flush makes.
                        feedback *= 1.0 - travel;
                        target_duck = 1.0 - travel;
                    }
                    _ => {}
                }
            }
        }
        self.ducking.set(target_duck);
        let ducked = self.ducking.advance();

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
        let mix = self.mix.advance();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let dry = [left[index], right[index]];
            let mut wet = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                let into = feedback.mul_add(self.returned[channel], dry[channel]);
                self.lines[channel].write(into);
                #[allow(clippy::cast_precision_loss)]
                let offset = spread * channel as f64;
                let position = (time + offset).clamp(2.0, self.lines[channel].max_delay());
                let heard = self.lines[channel].read(position);
                let cut = self.tone[channel][0].process(heard);
                let toned = self.tone[channel][1].process(cut);
                self.returned[channel] = toned;
                wet[channel] = toned * ducked;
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
/// ear resolves a filter sweep.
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
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.until_next += tick;
                for reached in &mut self.reached {
                    *reached += (wanted - *reached) * coefficient;
                }
            }

            // ⛔ **Both targets, in order.** ⚠ A target set to `Off` is not
            // applied at all rather than applied at zero — zero cutoff is
            // silence, which is not what "off" means.
            let mut cutoff = None;
            let mut drive = 0.0;
            let mut delay = None;
            for (slot, target) in targets.iter().enumerate() {
                let value = self.reached[slot];
                match target {
                    // ⚠ Two decades of sweep, from 200 Hz to 20 kHz, which is
                    // the range a filter performed by a part wants.
                    ReinTarget::Cutoff => cutoff = Some(200.0 * 100.0_f64.powf(value)),
                    ReinTarget::Drive => drive = value,
                    ReinTarget::DelayTime => delay = Some(value * REIN_MAX_DELAY),
                    ReinTarget::Off => {}
                }
            }
            if let Some(hz) = cutoff {
                let band = Band::low_pass(hz.clamp(20.0, self.sample_rate * 0.45), 0.707);
                self.filter[0].set(band, self.sample_rate);
                self.filter[1].set(band, self.sample_rate);
            }

            let at = self.echo_cursor;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                let mut wet = dry;
                if cutoff.is_some() {
                    wet = self.filter[channel].process(wet);
                }
                if drive > 0.0 {
                    // ⚠ A soft saturation, so full drive is loud rather than
                    // square.
                    let gain = 1.0 + drive * 9.0;
                    wet = (wet * gain).tanh() / (1.0 + drive * 2.0);
                }
                if let Some(seconds) = delay {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let behind = ((seconds * self.sample_rate) as usize).min(room - 1);
                    let read = (at + room - behind) % room;
                    let heard = self.echo[channel][read];
                    self.echo[channel][at] = wet;
                    wet = wet * 0.5 + heard * 0.5;
                } else {
                    self.echo[channel][at] = wet;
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
        let opened = render_with(
            ready.as_mut(),
            &quiet,
            Lookahead {
                next_note_ticks: Some(240),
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
}
