// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Stutter
// ─────────────────────────────────────────────────────────────────────────────

use super::{stutter, FLAT_Q};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Svf};
use crate::rng;

// `Wavelyne Stutter`'s control indices, in panel order.
/// How often it fires.
pub(super) const DENSITY: usize = 0;
/// How long a slice is.
pub(super) const SLICE: usize = 1;
/// How many play backwards.
pub(super) const REVERSE: usize = 2;
/// How far they may jump in pitch.
pub(super) const PITCH: usize = 3;
/// How much of a slice is heard.
pub(super) const GATE: usize = 4;
/// How many times one repeats.
pub(super) const REPEAT: usize = 5;
/// A filter on the stutter.
pub(super) const FILTER: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// How many bars `Wavelyne Stutter`'s ring holds. ⚠ § 2 asks for four.
const STUTTER_BARS: f64 = 4.0;

/// The slice lengths it offers, in beats.
///
/// ⛔⛔ **THE LAST TWO WERE WRONG BY A FACTOR OF TWO** until 2026-09-17.
///
/// ▶ `registry.rs` labels these `["1/4", "1/8", "1/16", "1/32", "1/8T",
/// "1/16T"]` — byte for byte the same list `Wavelyne Groove Extract` uses — and this table said
/// `1/6` and `1/12` where `GROOVE_EXTRACT_GRIDS` says `1/3` and `1/6`. An eighth triplet
/// is three to a quarter, so a third of a beat; Wavelyne Stutter stuttered at a SIXTEENTH
/// triplet and called it an eighth.
///
/// ⚠ Silent: the panel agreed with itself, the sound agreed with nothing, and
/// a producer setting Wavelyne Stutter and Wavelyne Groove Extract to the same labelled division got two
/// different rhythms. `the_division_labels_name_the_beats_the_dsp_uses` in
/// `note.rs` held the right answer all along and could not see this table.
const STUTTER_SLICES: [f64; 6] = [1.0, 0.5, 0.25, 0.125, 1.0 / 3.0, 1.0 / 6.0];

/// `Wavelyne Stutter` — the stutter that re-rolls identically.
pub(crate) struct Stutter {
    /// Its controls.
    params: Params,
    /// The ring the slices come from.
    lines: Vec<DelayLine>,
    /// The stutter's own filter, per channel.
    filter: [Svf; CHANNELS],
    /// ⛔ The seeded stream.
    dice: rng::Stream,
    /// How far into the current slice it is.
    into_slice: f64,
    /// How long the slice is, in samples.
    slice_length: f64,
    /// Whether the current slice is firing.
    firing: bool,
    /// How far back it reads.
    offset: f64,
    /// At what rate.
    rate: f64,
    /// How far into the read it is.
    read: f64,
    /// How much of the slice is heard.
    gate: f64,
    /// Which slice the lane is on, so the draw is indexed rather than streamed.
    step: u64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Stutter {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            filter: [Svf::default(); CHANNELS],
            dice: rng::stream(0, "fx/feint"),
            into_slice: 0.0,
            slice_length: 1.0,
            firing: false,
            offset: 0.0,
            rate: 1.0,
            read: 0.0,
            gate: 1.0,
            step: 0,
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Stutter {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ Four bars at the slowest tempo the transport offers.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (STUTTER_BARS * 4.0 * 60.0 / 20.0 * sample_rate) as usize + 8;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.prepare(sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(stutter::MIX) / 100.0);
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
        for filter in &mut self.filter {
            filter.reset();
        }
        // ⛔ **Back to the start.** § 2: *"a render is reproducible and a
        // re-roll is a seed change written as one undoable Operation."*
        self.dice = rng::stream(0, "fx/feint");
        // ⛔ **Every field a fresh device starts with**, not only the counters.
        // `slice_length` used to survive: after a stop the first slice waited
        // out the old slice's length instead of rolling at once, so a render
        // after a stop was the pattern shifted by a slice — not the record a
        // fresh one makes.
        self.into_slice = 0.0;
        self.slice_length = 1.0;
        self.firing = false;
        self.offset = 0.0;
        self.rate = 1.0;
        self.read = 0.0;
        self.gate = 1.0;
        self.step = 0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        // ⛔ **Seeded from the project.** Two sessions with the same seed
        // stutter identically, on any machine.
        let per_beat = self.sample_rate * 60.0 / block.context.tempo_bpm.max(1.0);
        let beats = STUTTER_SLICES
            .get(self.params.index_at(stutter::SLICE))
            .copied()
            .unwrap_or(0.25);
        let length = (beats * per_beat).max(16.0);
        let density = self.params.get(stutter::DENSITY) / 100.0;
        let reverse = self.params.get(stutter::REVERSE) / 100.0;
        let jump = self.params.get(stutter::PITCH);
        let gate = self.params.get(stutter::GATE) / 100.0;
        let repeats = self.params.index_at(stutter::REPEAT) + 1;
        self.mix.set(self.params.get(stutter::MIX) / 100.0);

        for channel in 0..CHANNELS {
            self.filter[channel].set(
                Band::low_pass(self.params.get(stutter::FILTER), FLAT_Q),
                self.sample_rate,
            );
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            self.into_slice += 1.0;
            if self.into_slice >= self.slice_length {
                self.into_slice = 0.0;
                self.slice_length = length;
                self.step += 1;
                // ⛔ **Indexed by the step, not streamed.** A generator drawn
                // from once per slice would give a different pattern the moment
                // the block size changed; re-seeding from the step means the
                // hundredth slice is the hundredth slice however it was
                // reached.
                let mut draw = rng::stream(self.step, "fx/feint/slice");
                self.firing = draw.unit() < density;
                self.gate = gate;
                let backwards = draw.unit() < reverse;
                let semitones = if jump > 0.0 {
                    draw.range(-jump, jump).round()
                } else {
                    0.0
                };
                self.rate = (semitones / 12.0).exp2() * if backwards { -1.0 } else { 1.0 };
                #[allow(clippy::cast_precision_loss)]
                let which = draw.below(repeats as u64) as f64;
                self.offset = length * (which + 1.0);
                self.read = 0.0;
            }

            let heard = self.into_slice < self.slice_length * self.gate;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                self.lines[channel].write(dry);
                if !self.firing {
                    lane[index] = dry;
                    continue;
                }
                if !heard {
                    // ⛔ **A stutter's gate SILENCES.** Passing the dry through
                    // instead is "no effect", which is what the first version
                    // did — the output was the input in every window and the
                    // Gate control could not be heard at all.
                    lane[index] = mix.mul_add(-dry, dry);
                    continue;
                }
                // ⚠ A backwards slice walks toward the head; a transposed one
                // walks at its own rate. Same arithmetic as a grain.
                let position = (self.offset - self.read * (self.rate - 1.0))
                    .clamp(2.0, self.lines[channel].max_delay());
                let slice = self.lines[channel].read(position);
                let filtered = self.filter[channel].process(slice);
                lane[index] = mix.mul_add(filtered - dry, dry);
            }
            if self.firing && heard {
                self.read += 1.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::character::test_util::device;
    use crate::testing::{render, sine, GATE_RATE};

    #[test]
    fn a_stutter_fires_and_leaves_a_gap() {
        // ⚠ At full density with a short gate the output has to be quieter than
        // the input somewhere — a stutter that never gated would be a delay.
        let input = sine(440.0, 0.5, 48_000, GATE_RATE);
        let mut stutter = device("stutter");
        stutter.set_param(stutter::DENSITY, 100.0);
        stutter.set_param(stutter::GATE, 30.0);
        stutter.set_param(stutter::MIX, 100.0);
        let out = render(stutter.as_mut(), &input, 128);
        let window = 512;
        let mut quietest = f64::INFINITY;
        let mut loudest = 0.0_f64;
        let mut at = 24_000;
        while at + window <= out.len() {
            let peak = out[at..at + window]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()));
            quietest = quietest.min(peak);
            loudest = loudest.max(peak);
            at += window;
        }
        assert!(loudest > 0.1, "the stutter played nothing: {loudest}");
        assert!(
            quietest < loudest * 0.2,
            "the gate left {quietest:.4} against a peak of {loudest:.4}"
        );
    }

    /// ⛔⛔ **FEINT'S SLICES ARE THE BEATS ITS LABELS NAME.**
    ///
    /// ▶ `FEINT_SLICES`' last two entries were `1/6` and `1/12` against labels
    /// reading `1/8T` and `1/16T` — half the length they claimed, shipped, with
    /// every layer agreeing with itself. `note.rs` has held the correct mapping
    /// in `the_division_labels_name_the_beats_the_dsp_uses` since the arpeggiator
    /// was written; it simply could not see this table.
    ///
    /// ⚠ **Asserted against the labels `registry.rs` actually publishes**, not
    /// against a list retyped here — a second copy of the labels would drift the
    /// same way the beats did.
    #[test]
    fn feints_slices_are_the_beats_its_labels_name() {
        use crate::registry;

        let spec = registry::find("stutter").expect("feint is in the roster");
        let slice = spec
            .params
            .iter()
            .find(|param| param.id == "slice")
            .expect("feint has a slice control");

        // ⚠ The beats each label names, from the same table `note.rs` pins.
        let named = |label: &str| -> f64 {
            match label {
                "1/4" => 1.0,
                "1/8" => 0.5,
                "1/16" => 0.25,
                "1/32" => 0.125,
                "1/8T" => 1.0 / 3.0,
                "1/16T" => 1.0 / 6.0,
                other => panic!("no beat is written down for the label {other}"),
            }
        };

        assert_eq!(
            slice.choices.len(),
            STUTTER_SLICES.len(),
            "the panel offers {} slices and the DSP has {}",
            slice.choices.len(),
            STUTTER_SLICES.len()
        );

        for (at, label) in slice.choices.iter().enumerate() {
            let want = named(label);
            let have = STUTTER_SLICES[at];
            assert!(
                (have - want).abs() < 1e-9,
                "the panel says {label} and the DSP stutters at {have} beats, not {want}"
            );
        }
    }
}
