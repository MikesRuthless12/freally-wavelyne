//! ⛔ **What the two compressors listen with, beyond [`crate::envelope::Follower`]** — TASK-622
//! and TASK-623: a peak hold, a programme-dependent release of our own, the optical cell's
//! two-stage memory and a pulse locked to the tempo.
//!
//! ⚠ **None of these is a second follower.** Each sits before the one follower (the hold), sets
//! its release time (the programme release), or shapes the gain the one gain computer answered
//! (the optical cell). The ballistics a producer sets on a panel are still `Follower`'s.

use crate::device::Context;
use crate::filter::{flush_denormal, OnePole};

/// How near the held peak a new one re-arms the hold.
const HOLD_NEAR: f64 = 0.99;

/// ⛔ **A hold ahead of the follower** — TASK-622's Hold (up to 500 ms).
///
/// ▶ The detector is handed the loudest magnitude seen, kept for `hold` samples after it was
/// last met or beaten, so the envelope it feeds stays up through the hold and only then begins
/// its release. ⚠ At a hold of zero it hands on `|x|`, which every detection law of
/// [`crate::envelope::Detection`] reads exactly as it reads `x` (`|x|·|x|` is `x·x` to the bit).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PeakHold {
    /// What it is holding.
    value: f64,
    /// Samples of hold left.
    left: usize,
}

impl PeakHold {
    /// One sample through, held for `hold` samples.
    ///
    /// ⚠ A peak within 1 % of the one held re-arms the hold without replacing it: a tone's
    /// peaks a filter has left a hair under the first must not let the hold run out under a
    /// note that is still sounding.
    pub(super) fn process(&mut self, input: f64, hold: usize) -> f64 {
        let magnitude = input.abs();
        if hold == 0 || magnitude >= self.value {
            self.value = magnitude;
            self.left = hold;
        } else if magnitude >= HOLD_NEAR * self.value {
            self.left = hold;
        } else if self.left > 0 {
            self.left -= 1;
        } else {
            self.value = magnitude;
        }
        self.value
    }

    /// Let go of it.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The crest factor of dense programme (a sine is 3 dB), where the release is slowest.
pub(super) const CREST_DENSE_DB: f64 = 3.0;
/// The crest factor of transient programme (a drum loop), where the release is fastest.
pub(super) const CREST_TRANSIENT_DB: f64 = 15.0;
/// How long a stretch of compression counts as a long one, in seconds.
pub(super) const LONG_PASSAGE_S: f64 = 2.0;
/// The window the crest factor's peak and mean square are taken over, in seconds.
const CREST_WINDOW_S: f64 = 0.3;
/// How near its held peak the programme must be for the weight to be read.
const PEAK_READ: f64 = 0.9;

/// ⛔⛔ **A PROGRAMME-DEPENDENT RELEASE OF OUR OWN** — TASK-623's auto release and TASK-622's.
///
/// ▶ **The design-around** (the brief: a maker's auto release is patented, so ours is our own).
/// Two time constants, a fast one and a slow one, and the release blended between them
/// geometrically by a **weight** made of two plain measurements of the programme while it is
/// being compressed:
/// - **its crest factor** — the peak against the RMS over 300 ms: transient material (15 dB and
///   up) weighs toward the fast constant, dense material (3 dB, a sine) toward the slow one;
/// - **how long the compression has lasted** — a burst weighs fast, a passage held over the
///   threshold for two seconds or more weighs slow (the console bus compressor's release
///   following the duration of the programme's peaks).
///
/// The weight is the mean of the two, and it is **frozen while nothing is compressed**, so a
/// release that has begun runs on one time constant to its end and can be measured
/// (`the_programme_release_runs_on_its_own_curve`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ProgramRelease {
    /// The peak, held with an instant attack and a 300 ms fall.
    peak: f64,
    /// The peak's fall per sample.
    peak_fall: f64,
    /// The mean square over 300 ms.
    mean_square: OnePole,
    /// Samples the compression has lasted.
    over: usize,
    /// Samples a long passage is.
    long: f64,
    /// `0.0` fast, `1.0` slow.
    weight: f64,
}

impl ProgramRelease {
    /// Ready for `sample_rate`. ⚠ Allocates nothing.
    pub(super) fn prepare(&mut self, sample_rate: f64) {
        self.peak_fall = (-1.0 / (CREST_WINDOW_S * sample_rate)).exp();
        self.mean_square = OnePole::from_time(CREST_WINDOW_S, sample_rate);
        self.long = LONG_PASSAGE_S * sample_rate;
        self.reset();
    }

    /// Forget the programme.
    pub(super) fn reset(&mut self) {
        self.peak = 0.0;
        self.mean_square.reset();
        self.over = 0;
        self.weight = 0.0;
    }

    /// The weight now, `0.0` (fast) to `1.0` (slow).
    pub(super) const fn weight(&self) -> f64 {
        self.weight
    }

    /// One sample of what the detector hears; `compressing` while the gain is being reduced.
    /// Answers the weight.
    pub(super) fn process(&mut self, sensed: f64, compressing: bool) -> f64 {
        let magnitude = sensed.abs();
        self.peak = flush_denormal(magnitude.max(self.peak * self.peak_fall));
        let mean_square = self.mean_square.process(magnitude * magnitude);
        if compressing {
            self.over = self.over.saturating_add(1);
            // ⚠ Read at the programme's peaks only: between them, and once the programme has
            // stopped, the weight holds — so a release that has begun keeps its constant.
            if magnitude >= PEAK_READ * self.peak {
                #[allow(clippy::cast_precision_loss)]
                let long = (self.over as f64 / self.long.max(1.0)).min(1.0);
                self.weight = 0.5 * (crest_weight(self.peak, mean_square) + long);
            }
        } else {
            self.over = 0;
        }
        self.weight
    }
}

/// ⛔ **How dense a programme is, from its crest factor**: `1.0` at 3 dB and below, `0.0` at
/// 15 dB and above, a straight line in decibels between.
#[must_use]
pub(super) fn crest_weight(peak: f64, mean_square: f64) -> f64 {
    if mean_square <= 1e-20 || peak <= 0.0 {
        return 0.0;
    }
    let crest_db = 20.0 * (peak / mean_square.sqrt()).log10();
    ((CREST_TRANSIENT_DB - crest_db) / (CREST_TRANSIENT_DB - CREST_DENSE_DB)).clamp(0.0, 1.0)
}

/// ⛔ **The release a weight answers**, geometrically between `fast_s` and `slow_s`.
#[must_use]
pub(super) fn release_between(weight: f64, fast_s: f64, slow_s: f64) -> f64 {
    let fast = fast_s.max(1e-6);
    fast * (slow_s.max(fast) / fast).powf(weight.clamp(0.0, 1.0))
}

/// ⛔ **How an optical cell lets go** — its numbers, in seconds and shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OptoLaw {
    /// How fast the cell takes hold, seconds; zero takes it at once.
    pub(super) attack_s: f64,
    /// The first, fast stage's time constant.
    pub(super) fast_s: f64,
    /// The second stage's time constant with an empty memory; a full one is five times this.
    pub(super) slow_s: f64,
    /// The share of the reduction the slow stage holds with an empty memory.
    pub(super) share: f64,
    /// How much more of it a full memory hands the slow stage.
    pub(super) share_memory: f64,
    /// How long heavy compression takes to fill the memory.
    pub(super) charge_s: f64,
    /// How long a released cell takes to forget.
    pub(super) forget_s: f64,
}

impl OptoLaw {
    /// ⛔ The slow stage's time constant at `memory` (`0.0 ..= 1.0`).
    #[must_use]
    pub(super) fn slow_at(&self, memory: f64) -> f64 {
        self.slow_s * 4.0f64.mul_add(memory.clamp(0.0, 1.0), 1.0)
    }

    /// ⛔ The slow stage's share at `memory`.
    #[must_use]
    pub(super) fn share_at(&self, memory: f64) -> f64 {
        self.share_memory
            .mul_add(memory.clamp(0.0, 1.0), self.share)
            .clamp(0.0, 1.0)
    }
}

/// The reduction, in decibels, above which the cell counts as working hard.
const OPTO_WORKING_DB: f64 = 1.0;
/// The reduction under which the cell counts as released and starts to forget.
const OPTO_RELEASED_DB: f64 = 0.1;

/// ⛔⛔ **THE OPTICAL CELL'S PROGRAMME-DEPENDENT TWO-STAGE RELEASE** — TASK-622.
///
/// ▶ An optical leveller's light and photocell let go in two stages: most of the reduction
/// in tens of milliseconds, the rest over seconds — and the longer and harder it has been
/// worked, the bigger and slower that tail (its memory). So a passage can sound different on
/// replay, as the manuals of every optical leveller say.
///
/// ⚠ Modelled in the gain domain, after the one gain computer: two parts follow the target
/// reduction up at the cell's attack and let go on their own time constants; their blend is set by the
/// memory, which fills while the cell is working (over 1 dB) and empties only once it has let
/// go (under 0.1 dB) — **so one release runs on one pair of time constants**, which is what lets
/// `the_optical_cell_lets_go_in_two_measured_stages` measure each to 5 %.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct OptoCell {
    /// The fast part, in decibels of reduction.
    fast: f64,
    /// The slow part.
    slow: f64,
    /// How hard and long it has been worked, `0.0 ..= 1.0`.
    memory: f64,
    /// Both parts' rise per sample.
    attack_k: f64,
    /// The fast part's fall per sample.
    fast_k: f64,
    /// The memory's rise per sample.
    charge_k: f64,
    /// The memory's fall per sample.
    forget_k: f64,
    /// The rate.
    rate: f64,
}

impl OptoCell {
    /// Set its law for `sample_rate`. ⚠ No allocation; per block.
    pub(super) fn set(&mut self, law: &OptoLaw, sample_rate: f64) {
        self.rate = sample_rate.max(1.0);
        self.attack_k = if law.attack_s > 0.0 {
            (-1.0 / (law.attack_s * self.rate)).exp()
        } else {
            0.0
        };
        self.fast_k = (-1.0 / (law.fast_s.max(1e-6) * self.rate)).exp();
        self.charge_k = (-1.0 / (law.charge_s.max(1e-6) * self.rate)).exp();
        self.forget_k = (-1.0 / (law.forget_s.max(1e-6) * self.rate)).exp();
    }

    /// Empty it.
    pub(super) fn reset(&mut self) {
        self.fast = 0.0;
        self.slow = 0.0;
        self.memory = 0.0;
    }

    /// How full its memory is.
    #[cfg(test)]
    pub(super) const fn memory(&self) -> f64 {
        self.memory
    }

    /// ⛔ One sample: the reduction the gain computer asks for (decibels, `≥ 0`), the reduction
    /// the cell gives.
    pub(super) fn process(&mut self, target: f64, law: &OptoLaw) -> f64 {
        let target = target.max(0.0);
        let slow_k = (-1.0 / (law.slow_at(self.memory).max(1e-6) * self.rate)).exp();
        let fall = |part: f64, k: f64| {
            let k = if target >= part { self.attack_k } else { k };
            flush_denormal(k.mul_add(part - target, target))
        };
        self.fast = fall(self.fast, self.fast_k);
        self.slow = fall(self.slow, slow_k);
        let share = law.share_at(self.memory);
        let out = share.mul_add(self.slow - self.fast, self.fast);
        if target > OPTO_WORKING_DB {
            self.memory = self.charge_k.mul_add(self.memory - 1.0, 1.0);
        } else if out < OPTO_RELEASED_DB {
            self.memory = flush_denormal(self.memory * self.forget_k);
        }
        out
    }
}

/// ⛔ **The tempo pulse's divisions**, in beats, in the Pulse Rate selector's order.
pub(super) const PULSE_DIVISIONS: [f64; 6] = [4.0, 2.0, 1.0, 0.5, 0.25, 0.125];

/// ⛔⛔ **A TRIGGER LOCKED TO THE HOST'S TEMPO** — TASK-622's tempo trigger (the reference's
/// rate, a 50–200 % feel for dotted and triplet values, and a pulse length).
///
/// ▶ While the transport rolls, the pulse is where the playhead is: its position in beats is
/// the block's tick over the project's ticks a beat, plus the frames into the block. Stopped,
/// it runs free from its own count, so a producer auditioning a pump hears it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pulse {
    /// Frames counted while stopped.
    free: u64,
}

impl Pulse {
    /// Back to the top.
    pub(super) fn reset(&mut self) {
        self.free = 0;
    }

    /// ⛔ **Full scale while the pulse is on, silence while it is off**, at `frame` of the
    /// block. `period_beats` is the division times the feel; `length` the share of it held on.
    pub(super) fn level(
        &mut self,
        context: &Context<'_>,
        frame: usize,
        period_beats: f64,
        length: f64,
    ) -> f64 {
        let rate = context.sample_rate.max(1.0);
        let tempo = if context.tempo_bpm.is_finite() && context.tempo_bpm > 0.0 {
            context.tempo_bpm
        } else {
            120.0
        };
        let frames_per_beat = rate * 60.0 / tempo;
        #[allow(clippy::cast_precision_loss)]
        let beats = if context.rolling && context.ppq > 0 {
            context.playhead_ticks as f64 / f64::from(context.ppq) + frame as f64 / frames_per_beat
        } else {
            self.free as f64 / frames_per_beat
        };
        self.free = self.free.wrapping_add(1);
        let period = period_beats.max(1e-3);
        if (beats / period).rem_euclid(1.0) < length.clamp(0.0, 1.0) {
            1.0
        } else {
            0.0
        }
    }
}

/// ⛔ **Which MIDI notes are held**, for TASK-622's note trigger: a held note is a full-scale
/// trigger. 128 bits, no allocation.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HeldNotes {
    /// One bit a note.
    bits: [u64; 2],
}

impl HeldNotes {
    /// One message in.
    pub(super) fn hear(&mut self, message: crate::device::NoteMessage) {
        use crate::device::NoteMessage;
        match message {
            NoteMessage::On { note, velocity, .. } if note < 128 => {
                let (word, bit) = (usize::from(note / 64), note % 64);
                if velocity > 0.0 {
                    self.bits[word] |= 1 << bit;
                } else {
                    self.bits[word] &= !(1 << bit);
                }
            }
            NoteMessage::Off { note, .. } if note < 128 => {
                let (word, bit) = (usize::from(note / 64), note % 64);
                self.bits[word] &= !(1 << bit);
            }
            NoteMessage::AllOff => self.bits = [0; 2],
            _ => {}
        }
    }

    /// Whether any is held.
    pub(super) const fn any(&self) -> bool {
        self.bits[0] != 0 || self.bits[1] != 0
    }

    /// Let every one go.
    pub(super) fn reset(&mut self) {
        self.bits = [0; 2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn a_hold_of_nothing_is_the_magnitude_and_a_hold_keeps_the_peak() {
        let mut hold = PeakHold::default();
        for x in [0.3, -0.7, 0.1, -0.05] {
            assert_eq!(hold.process(x, 0).to_bits(), f64::abs(x).to_bits());
        }
        let mut hold = PeakHold::default();
        assert!((hold.process(0.9, 3) - 0.9).abs() < 1e-12);
        for _ in 0..3 {
            assert!(
                (hold.process(0.1, 3) - 0.9).abs() < 1e-12,
                "the hold let go early"
            );
        }
        assert!(
            (hold.process(0.1, 3) - 0.1).abs() < 1e-12,
            "the hold never let go"
        );
    }

    #[test]
    fn the_crest_weight_reads_a_sine_as_dense_and_a_click_train_as_transient() {
        // ⚠ A sine's crest is 3.01 dB: just past the dense end. A click every 20 ms is
        // far past the transient end.
        let mut sine = ProgramRelease::default();
        sine.prepare(RATE);
        let mut clicks = ProgramRelease::default();
        clicks.prepare(RATE);
        for n in 0..(RATE as usize) {
            #[allow(clippy::cast_precision_loss)]
            let x = (core::f64::consts::TAU * 100.0 * n as f64 / RATE).sin();
            sine.process(x, true);
            clicks.process(if n.is_multiple_of(960) { 1.0 } else { 0.0 }, true);
        }
        // Both have been compressing for a second: the passage half is 0.5 for each.
        assert!(
            (sine.weight() - 0.75).abs() < 0.01,
            "a sine weighed {}",
            sine.weight()
        );
        assert!(
            (clicks.weight() - 0.25).abs() < 0.01,
            "clicks weighed {}",
            clicks.weight()
        );
    }

    #[test]
    fn the_programme_weight_holds_still_while_nothing_is_compressed() {
        let mut release = ProgramRelease::default();
        release.prepare(RATE);
        for _ in 0..4_800 {
            release.process(0.5, true);
        }
        let held = release.weight();
        for _ in 0..48_000 {
            release.process(0.0, false);
        }
        assert!((release.weight() - held).abs() < 1e-12);
    }

    #[test]
    fn release_between_is_geometric_and_bounded() {
        assert!((release_between(0.0, 0.1, 1.2) - 0.1).abs() < 1e-12);
        assert!((release_between(1.0, 0.1, 1.2) - 1.2).abs() < 1e-12);
        assert!((release_between(0.5, 0.1, 1.6) - 0.4).abs() < 1e-12);
        assert!((release_between(7.0, 0.1, 1.2) - 1.2).abs() < 1e-12);
    }

    #[test]
    fn a_pulse_follows_the_playhead_and_runs_free_when_stopped() {
        let rolling = Context {
            sample_rate: RATE,
            tempo_bpm: 120.0,
            ppq: 960,
            rolling: true,
            playhead_ticks: 960 + 240, // a beat and a quarter in
            ..Context::default()
        };
        let mut pulse = Pulse::default();
        // A quarter-note pulse, 25 % long: a quarter into the beat is just off.
        assert!(pulse.level(&rolling, 0, 1.0, 0.25).abs() < 1e-12);
        // And a beat later (24 000 frames at 120 BPM), the same.
        assert!(pulse.level(&rolling, 24_000 - 6_000, 1.0, 0.25) > 0.5);
        let stopped = Context {
            rolling: false,
            ..rolling
        };
        let mut free = Pulse::default();
        let on: usize = (0..48_000)
            .filter(|_| free.level(&stopped, 0, 1.0, 0.25) > 0.5)
            .count();
        // Two beats in a second at 120 BPM, a quarter of each on.
        assert_eq!(on, 12_000);
    }

    #[test]
    fn a_held_note_is_held_until_it_is_let_go() {
        use crate::device::NoteMessage;
        let mut held = HeldNotes::default();
        assert!(!held.any());
        held.hear(NoteMessage::on(60, 0.8));
        held.hear(NoteMessage::on(100, 0.8));
        held.hear(NoteMessage::off(60));
        assert!(held.any());
        held.hear(NoteMessage::off(100));
        assert!(!held.any());
        held.hear(NoteMessage::on(3, 0.5));
        held.hear(NoteMessage::AllOff);
        assert!(!held.any());
    }
}
