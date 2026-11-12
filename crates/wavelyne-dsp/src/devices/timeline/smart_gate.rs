// ─────────────────────────────────────────────────────────────────────────────
// Guard
// ─────────────────────────────────────────────────────────────────────────────

use super::{beats_away, smart_gate, BEATS_PER_BAR};
use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::dynamics::Sidechain;
use crate::devices::Params;
use crate::envelope::{Detection, Follower};
use crate::level;

// `Wavelyne Smart Gate`'s control indices, in panel order.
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

/// `Wavelyne Smart Gate` — the gate that knows when a sound should exist.
pub(crate) struct SmartGate {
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

impl SmartGate {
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

impl StockDevice for SmartGate {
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
        let threshold = self.params.get(smart_gate::THRESHOLD);
        let hysteresis = self.params.get(smart_gate::HYSTERESIS);
        let floor = level::from_db(self.params.get(smart_gate::FLOOR));
        let attack = (self.params.get(smart_gate::ATTACK) / 1_000.0 * self.sample_rate).max(1.0);
        let release = (self.params.get(smart_gate::RELEASE) / 1_000.0 * self.sample_rate).max(1.0);
        let hold = self.params.get(smart_gate::HOLD) / 1_000.0 * self.sample_rate;
        let bias_ms = self.params.get(smart_gate::GRID_BIAS);
        let window_beats = self.params.get(smart_gate::LOOK_AHEAD) * BEATS_PER_BAR;

        self.sidechain.set(
            self.params.get(smart_gate::RANGE_LOW),
            Some(self.params.get(smart_gate::RANGE_HIGH)),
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
        // busy part `Wavelyne Smart Gate` never closed. The bias is how far before a note it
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, Lookahead};
    use crate::devices::timeline::test_util::{device, render_with};
    use crate::testing::{sine, GATE_RATE};

    #[test]
    fn a_gate_opens_for_a_note_that_has_not_arrived_yet() {
        // ⛔⛔ **A threshold cannot do this.** By the time the level is there,
        // the transient is past. Reading the note grid ahead is what lets the
        // gate be open when the hit lands.
        let quiet = sine(400.0, 0.002, 8_000, GATE_RATE);

        let mut shut = device("smart_gate");
        shut.set_param(smart_gate::THRESHOLD, -20.0);
        shut.set_param(smart_gate::FLOOR, -60.0);
        let closed = render_with(shut.as_mut(), &quiet, Lookahead::default());

        let mut ready = device("smart_gate");
        ready.set_param(smart_gate::THRESHOLD, -20.0);
        ready.set_param(smart_gate::FLOOR, -60.0);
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
        // `Wavelyne Smart Gate` never closed at all. The bias is how far before a note it
        // opens, capped by how far it can see.
        let quiet = sine(400.0, 0.002, 8_000, GATE_RATE);
        let run = |ticks: u64| -> f64 {
            let mut gate = device("smart_gate");
            gate.set_param(smart_gate::THRESHOLD, -20.0);
            gate.set_param(smart_gate::FLOOR, -60.0);
            gate.set_param(smart_gate::GRID_BIAS, 20.0);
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
        // ⛔ **CRD9** for `Wavelyne Smart Gate`: the band filters ran on the RECTIFIED
        // signal, which strips its DC — and the DC is most of what a level
        // is. A peak detector on what is left reads a steady tone about four
        // decibels under its level, so a tone two decibels over the threshold
        // was gated.
        let tone = sine(1_000.0, level::from_db(-30.0), 24_000, GATE_RATE);
        let mut gate = device("smart_gate");
        gate.set_param(smart_gate::THRESHOLD, -32.0);
        gate.set_param(smart_gate::FLOOR, -60.0);
        let out = render_with(gate.as_mut(), &tone, Lookahead::default());
        let passed = crate::testing::magnitude_at(&out[12_000..], 1_000.0, GATE_RATE);
        let went_in = crate::testing::magnitude_at(&tone[12_000..], 1_000.0, GATE_RATE);
        assert!(
            (passed / went_in - 1.0).abs() < 0.05,
            "a tone above the threshold came through at {:.2} dB",
            level::to_db(passed / went_in)
        );
    }
}
