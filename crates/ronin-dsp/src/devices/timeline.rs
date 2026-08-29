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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Lookahead;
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
}
