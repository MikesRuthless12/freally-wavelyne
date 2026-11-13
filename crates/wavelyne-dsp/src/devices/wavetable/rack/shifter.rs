//! ⛔ **The rack's frequency shifter** (TASK-671): `crate::freqshift` (the one shifter) with a
//! direction, a spread between the sides, a feedback delay free or synced, a retrigger at each
//! note, and a mix.
//!
//! ▶ **The feedback goes round the shift**: `wet = shift(x + feedback · delayed(wet))`, so with no
//! feedback the shift is immediate, and with it every echo climbs (or falls) by the shift again —
//! the endless-rise echo of the analogue shifters. ⛔ What goes back is bounded
//! (`devices::bound_feedback`): a loop past unity sings at a level, never runs away.
//!
//! **Spread** turns the right side the other way: at 0 % both sides move in *Direction*, at 50 %
//! the right side is both sidebands at once (a ring modulator's), at 100 % it moves opposite.
//! **Retrigger** starts the oscillator at phase zero on every note the synth is played, so a
//! slow shift's swirl starts the same way each time.

use crate::device::Context;
use crate::devices::{bound_feedback, DIVISIONS};
use crate::freqshift::Shifter;

use super::units::{shifter, SHIFTER_PARAMS};
use super::{control, Build, Moment, RackUnit};
use wavelyne_wavetable::state::rack::Module;

/// The longest feedback delay, in seconds (a synced one is held to it).
const MAX_TIME_S: f64 = 4.0;

/// ⛔ A frequency shifter in a rack.
pub(crate) struct ShifterUnit {
    /// One shifter a side.
    shifters: [Shifter; 2],
    /// The feedback delay's ring, each side.
    ring: [Vec<f64>; 2],
    /// Where the next sample goes.
    cursor: usize,
    /// The shift, in hertz.
    shift: f64,
    /// `1` up, `-1` down.
    direction: f64,
    /// `0 ..= 1`.
    spread: f64,
    /// `0 ..= 0.95`.
    feedback: f64,
    /// The free delay, in milliseconds.
    time_ms: f64,
    /// The sync division.
    sync: usize,
    /// Whether a note restarts the oscillator.
    retrigger: bool,
    /// The mix now.
    mix: f64,
    /// The mix asked for.
    mix_target: f64,
    /// The rate.
    rate: f64,
}

impl ShifterUnit {
    /// ⛔ Built from its module. Off the audio thread.
    pub(crate) fn new(module: &Module, build: &Build<'_>) -> Self {
        let params = SHIFTER_PARAMS;
        let value = |index| control(module, params, index);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ring = ((MAX_TIME_S * build.rate) as usize + 1).next_power_of_two();
        let mix = value(shifter::MIX) / 100.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let sync = value(shifter::SYNC) as usize;
        let mut unit = Self {
            shifters: [Shifter::new(), Shifter::new()],
            ring: [vec![0.0; ring], vec![0.0; ring]],
            cursor: 0,
            shift: value(shifter::SHIFT),
            direction: if value(shifter::DIRECTION) >= 0.5 {
                -1.0
            } else {
                1.0
            },
            spread: value(shifter::SPREAD) / 100.0,
            feedback: value(shifter::FEEDBACK) / 100.0,
            time_ms: value(shifter::TIME),
            sync,
            retrigger: value(shifter::RETRIGGER) >= 0.5,
            mix,
            mix_target: mix,
            rate: build.rate,
        };
        unit.tune();
        unit
    }

    /// Both shifters set to the shift.
    fn tune(&mut self) {
        for shifter in &mut self.shifters {
            shifter.set_shift(self.shift, self.rate);
        }
    }

    /// The feedback delay in samples, at `tempo_bpm`.
    fn delay(&self, tempo_bpm: f64) -> usize {
        let seconds = match DIVISIONS.get(self.sync).copied() {
            Some(division) if division > 0.0 => 60.0 / tempo_bpm.clamp(20.0, 400.0) * division,
            _ => self.time_ms / 1_000.0,
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (seconds.clamp(0.0, MAX_TIME_S) * self.rate).round() as usize;
        samples.clamp(1, self.ring[0].len() - 1)
    }
}

impl RackUnit for ShifterUnit {
    fn latency(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        for shifter in &mut self.shifters {
            shifter.reset();
        }
        for side in &mut self.ring {
            side.fill(0.0);
        }
        self.cursor = 0;
        self.mix = self.mix_target;
    }

    fn is_live(&self, index: usize) -> bool {
        matches!(
            index,
            shifter::SHIFT | shifter::SPREAD | shifter::FEEDBACK | shifter::TIME | shifter::MIX
        )
    }

    fn set_control(&mut self, index: usize, value: f64) {
        match index {
            shifter::SHIFT => {
                self.shift = value;
                self.tune();
            }
            shifter::SPREAD => self.spread = (value / 100.0).clamp(0.0, 1.0),
            shifter::FEEDBACK => self.feedback = (value / 100.0).clamp(0.0, 0.95),
            shifter::TIME => self.time_ms = value,
            shifter::MIX => self.mix_target = (value / 100.0).clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn process(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        moment: &Moment,
        context: &Context<'_>,
    ) {
        let delay = self.delay(context.tempo_bpm);
        let mask = self.ring[0].len() - 1;
        let steer = [self.direction, self.direction * (1.0 - 2.0 * self.spread)];
        let notes = moment.note_ons();
        let mut next_note = 0;
        let frames = left.len().min(right.len());
        #[allow(clippy::cast_precision_loss)]
        let step = (self.mix_target - self.mix) / frames.max(1) as f64;
        for i in 0..frames {
            if self.retrigger {
                while next_note < notes.len() && notes[next_note] as usize <= i {
                    if notes[next_note] as usize == i {
                        for shifter in &mut self.shifters {
                            shifter.retrigger();
                        }
                    }
                    next_note += 1;
                }
            }
            let read = (self.cursor + self.ring[0].len() - delay) & mask;
            self.mix += step;
            let mix = self.mix;
            for (side, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[i];
                let fed = dry + self.feedback * self.ring[side][read];
                let wet = self.shifters[side].process(fed).steered(steer[side]);
                self.ring[side][self.cursor] = bound_feedback(wet);
                lane[i] = dry * (1.0 - mix) + wet * mix;
            }
            self.cursor = (self.cursor + 1) & mask;
        }
        self.mix = self.mix_target;
    }
}
