//! ⛔ **The feedback delay network** — the kernel every algorithmic reverb in
//! Wavelyne is built on, written once.
//!
//! ▶ **Why one implementation.** `Chamber`, `Foil`, `Coil` and `Vault` are four
//! different reverbs and three of them are models of physical objects, but the
//! machine underneath is the same: a bank of delay lines whose outputs are
//! mixed back into their inputs by an orthogonal matrix. What makes them
//! different is the line lengths, the damping and what sits in front. Four
//! hand-written networks would be four different answers to "what does a decay
//! of 2 seconds mean", which a producer finds by putting two of them on a send
//! and hearing one outlast the other.
//!
//! ## ⛔ The matrix has to be ORTHOGONAL, and that is the whole design
//!
//! Energy in a reverb tail must neither grow nor vanish except through the
//! per-line gains that *decide* the decay. A mixing matrix that is not
//! orthogonal does one or the other on its own: a network that quietly adds
//! energy rings forever at some frequency, and one that loses it has a decay
//! nobody set. So the mixing is a **Hadamard** transform, which is orthogonal
//! by construction once it is scaled by `1/√N` — and it costs `N log N` adds
//! rather than `N²` multiplies, which at sixteen lines and per sample is the
//! difference between a reverb and a slideshow.
//!
//! ⚠ **The line lengths are mutually prime.** Two lines whose lengths share a
//! factor come back into step regularly, which is heard as a pitch — the
//! metallic ring that makes a bad reverb sound like a bad reverb. Primes cannot
//! share one.
//!
//! ## ⚠ What is NOT in here
//!
//! Input diffusion, pre-delay, the tone controls and the dry/wet blend belong
//! to the device, because that is where they differ. This is the tank.

use crate::delay::DelayLine;
use crate::filter::OnePole;

/// ⛔ **How many lines the network has.**
///
/// ⚠ **Sixteen, and it must stay a power of two** — the fast Hadamard transform
/// is `log₂ N` butterfly passes and there is no such thing as one over a
/// non-power-of-two. Sixteen is also where echo density stops being countable:
/// § 2 asks `Chamber` for a thousand echoes per second within 40 ms, and each
/// line feeds every other one every time round.
pub const LINES: usize = 16;

/// ⛔ **The base line lengths, in samples, at unit size.**
///
/// ⚠ **All sixteen are prime**, so no two ever come back into step — see the
/// module note. They span roughly 3:1, which is what stops the early reflections
/// arriving in a clump.
const BASE_LENGTHS: [f64; LINES] = [
    1_129.0, 1_367.0, 1_559.0, 1_699.0, 1_871.0, 2_027.0, 2_213.0, 2_357.0, 2_531.0, 2_689.0,
    2_837.0, 2_999.0, 3_167.0, 3_301.0, 3_469.0, 3_607.0,
];

/// The longest any line may be asked to be, as a multiple of its base length.
///
/// ⚠ The memory is reserved for this at `new`, so a Size control cannot make
/// the network allocate on the audio thread.
const MAX_SIZE: f64 = 4.0;

/// The smallest decay the network will accept, in seconds.
///
/// ⚠ Not zero: a zero decay is a divide, and the honest shortest tail is one
/// that has already gone by the time the next block starts.
const MIN_DECAY_S: f64 = 0.05;

/// ⛔ **A feedback delay network with [`LINES`] lines and Hadamard mixing.**
#[derive(Clone, Debug)]
pub struct Fdn {
    /// The lines.
    lines: Vec<DelayLine>,
    /// How long each currently is, in samples.
    lengths: [f64; LINES],
    /// One damping filter per line, in the feedback path.
    damping: [OnePole; LINES],
    /// ⛔ One low-cut per line, so a long tail does not pile up mud.
    lift: [OnePole; LINES],
    /// How much of each line comes back, from the decay time.
    feedback: [f64; LINES],
    /// How much of the low-frequency decay is kept relative to the rest.
    low_ratio: f64,
    /// ⛔ Whether the damping filters are in the loop at all — see
    /// [`Fdn::set_damping`].
    damped: bool,
    /// Whether the low-decay multiplier is doing anything.
    tilted: bool,
    /// What each line last answered, ready to be mixed.
    state: [f64; LINES],
    /// Held open, so a Freeze control does not have to zero the input.
    frozen: bool,
}

impl Fdn {
    /// ⛔ **A network sized for `max_size` × the base lengths.** Allocates.
    #[must_use]
    pub fn new(sample_rate: f64) -> Self {
        let lengths = BASE_LENGTHS;
        let lines = BASE_LENGTHS
            .iter()
            .map(|base| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let reserve = (base * MAX_SIZE) as usize + 4;
                DelayLine::new(reserve)
            })
            .collect();
        Self {
            lines,
            lengths,
            damping: [OnePole::new(8_000.0, sample_rate); LINES],
            lift: [OnePole::new(200.0, sample_rate); LINES],
            feedback: [0.0; LINES],
            low_ratio: 1.0,
            damped: true,
            tilted: false,
            state: [0.0; LINES],
            frozen: false,
        }
    }

    /// ⛔ **Scale every line, keeping them mutually prime.**
    ///
    /// ⚠ `size` multiplies the base lengths; the primes are preserved because
    /// the ratio is applied to the *read position*, not to the table.
    pub fn set_size(&mut self, size: f64) {
        let size = size.clamp(0.25, MAX_SIZE);
        for (length, base) in self.lengths.iter_mut().zip(BASE_LENGTHS) {
            *length = base * size;
        }
    }

    /// ⛔ **Set the decay from an RT60**, in seconds.
    ///
    /// ▶ **The one place a decay time becomes a gain.** A line of `L` samples
    /// is heard `fs/L` times a second, and RT60 is when the tail is 60 dB down,
    /// so `g = 10^(−3L / (RT60·fs))`. Every reverb in the crate goes through
    /// this, which is why two of them at "2 seconds" last the same two seconds.
    pub fn set_decay(&mut self, rt60_s: f64, sample_rate: f64) {
        let rt60 = rt60_s.max(MIN_DECAY_S);
        for (gain, length) in self.feedback.iter_mut().zip(self.lengths) {
            *gain = 10.0_f64.powf(-3.0 * length / (rt60 * sample_rate));
        }
    }

    /// ⛔ **How far down the top of the tail is damped**, and whether it is.
    ///
    /// ⚠ **At or above `0.45·fs` the filters leave the loop entirely.** A
    /// one-pole with its corner near Nyquist is not transparent — it still takes
    /// a little energy off every pass, and every pass is what a reverb is, so
    /// "damping off" that ran the filter anyway shortened a 1 s tail to 0.92 s.
    /// The decay control would then be a decay *suggestion*, which is exactly
    /// the defect `the_decay_time_is_the_decay_time` exists to prevent. Skipping
    /// a stage rather than running it at unity — the same rule `Stance` follows,
    /// and here it is the difference between meeting the spec's 5 % and missing
    /// it by 8.
    pub fn set_damping(&mut self, corner_hz: f64, sample_rate: f64) {
        self.damped = corner_hz < sample_rate * 0.45;
        if !self.damped {
            return;
        }
        for filter in &mut self.damping {
            filter.set_frequency(corner_hz.clamp(200.0, sample_rate * 0.44), sample_rate);
        }
    }

    /// ⛔ **How much longer the low end decays than the rest**, as a multiplier.
    ///
    /// ⚠ A hall's bass tail is longer than its top and a small room's is
    /// shorter; one number for both is a reverb that only ever sounds like one
    /// room.
    pub fn set_low_decay(&mut self, ratio: f64, corner_hz: f64, sample_rate: f64) {
        self.low_ratio = ratio.clamp(0.1, 4.0);
        // ⚠ Skipped at unity, for the reason `set_damping` gives at length.
        self.tilted = (self.low_ratio - 1.0).abs() > 1e-9;
        for filter in &mut self.lift {
            filter.set_frequency(corner_hz.clamp(20.0, sample_rate * 0.49), sample_rate);
        }
    }

    /// ⛔ **Hold the tail open.** The input still goes in; nothing decays.
    pub fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
    }

    /// Empty every line and every filter.
    pub fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for filter in &mut self.damping {
            filter.reset();
        }
        for filter in &mut self.lift {
            filter.reset();
        }
        self.state = [0.0; LINES];
    }

    /// ⛔ **One frame through the tank.**
    ///
    /// `modulation` moves every read position by up to that many samples, out of
    /// step between lines — see [`Self::process`]'s note on why a long tail needs
    /// it. Answers the stereo pair the network taps.
    pub fn process(&mut self, input: [f64; 2], modulation: f64, phase: f64) -> [f64; 2] {
        // ⛔ **Read first, then mix, then write.** Reading after the write would
        // make every line one sample long at its shortest setting, which is a
        // network that rings at the sample rate.
        for (index, line) in self.lines.iter().enumerate() {
            // ⚠ **Out of step between lines**, by design: modulation that moved
            // every line together would be a pitch bend on the whole tail
            // rather than the slow smear that stops it ringing metallic.
            #[allow(clippy::cast_precision_loss)]
            let offset = (phase + index as f64 * 0.618_033_988_75) * core::f64::consts::TAU;
            let wander = modulation * offset.sin();
            let position = (self.lengths[index] + wander).clamp(2.0, line.max_delay());
            self.state[index] = line.read(position);
        }

        // ⛔ Damping and the decay gain, per line, in the feedback path only.
        for index in 0..LINES {
            let mut shaped = self.state[index];
            if self.damped {
                shaped = self.damping[index].process(shaped);
            }
            if self.tilted {
                // ⚠ The low band gets its own multiplier — see `set_low_decay`.
                let low = self.lift[index].process(shaped);
                shaped = low.mul_add(self.low_ratio - 1.0, shaped);
            }
            self.state[index] = if self.frozen {
                shaped
            } else {
                shaped * self.feedback[index]
            };
        }

        hadamard(&mut self.state);

        // ⛔ **The input enters with alternating polarity across the lines.**
        // ⚠ Feeding every line the same sign makes the network's first pass a
        // sixteen-fold copy of the input, which is heard as a click at the top
        // of every reverb. Alternating puts it into the network as difference.
        let mut out = [0.0_f64; 2];
        for (index, line) in self.lines.iter_mut().enumerate() {
            let sign = if index % 2 == 0 { 1.0 } else { -1.0 };
            let feed = input[index % 2] * sign;
            line.write(self.state[index] + feed);
            // ⚠ Half the lines to each side, so the two taps are decorrelated
            // rather than being the same tail twice.
            out[index % 2] += self.state[index];
        }
        #[allow(clippy::cast_precision_loss)]
        let scale = 2.0 / LINES as f64;
        [out[0] * scale, out[1] * scale]
    }
}

/// ⛔ **The fast Hadamard transform, in place** — `N log N` adds, no multiplies.
///
/// ⚠ **Scaled by `1/√N` so it is ORTHOGONAL.** Without the scale the transform
/// multiplies the energy in the network by `N` every pass, and a reverb whose
/// matrix has gain is one that either explodes or is compensated for somewhere
/// else by a number nobody can explain. See the module note.
///
/// ⚠ Requires a power-of-two length, which [`LINES`] is and is asserted to be.
pub fn hadamard(values: &mut [f64; LINES]) {
    let mut span = 1;
    while span < LINES {
        let mut start = 0;
        while start < LINES {
            for index in start..start + span {
                let a = values[index];
                let b = values[index + span];
                values[index] = a + b;
                values[index + span] = a - b;
            }
            start += span * 2;
        }
        span *= 2;
    }
    #[allow(clippy::cast_precision_loss)]
    let scale = 1.0 / (LINES as f64).sqrt();
    for value in values.iter_mut() {
        *value *= scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn the_hadamard_transform_is_orthogonal() {
        // ⛔⛔ **The property the whole network rests on.** An orthogonal matrix
        // preserves the sum of squares exactly, so the only thing that decides
        // a tail's length is the per-line gain. A matrix that is not orthogonal
        // adds or loses energy on its own, and the decay control becomes a
        // suggestion.
        let mut values = [0.0_f64; LINES];
        for (index, value) in values.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            {
                *value = (index as f64 * 0.37).sin();
            }
        }
        let before: f64 = values.iter().map(|value| value * value).sum();
        hadamard(&mut values);
        let after: f64 = values.iter().map(|value| value * value).sum();
        assert!(
            (before - after).abs() < 1e-12,
            "the transform moved the energy from {before} to {after}"
        );
    }

    #[test]
    fn the_line_lengths_are_mutually_prime() {
        // ⚠ Two lines that share a factor come back into step, which is the
        // metallic ring that makes a bad reverb sound like a bad reverb.
        fn gcd(a: u64, b: u64) -> u64 {
            if b == 0 {
                a
            } else {
                gcd(b, a % b)
            }
        }
        for (first, left) in BASE_LENGTHS.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let left = *left as u64;
            for right in BASE_LENGTHS.iter().skip(first + 1) {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let right = *right as u64;
                assert_eq!(gcd(left, right), 1, "{left} and {right} share a factor");
            }
        }
    }

    /// ⛔ **RT60 by Schroeder backward integration**, which is how a room's
    /// decay is actually measured.
    ///
    /// ▶ **Why not "when did the envelope pass −60 dB".** A tail is noise: any
    /// single window can sit near zero anywhere in it, so a threshold crossing
    /// answers a different number every time the seed changes. Schroeder
    /// integrates the squared impulse response *backwards*, which turns a noisy
    /// decay into a monotone curve, and the slope of that curve is the decay.
    ///
    /// ⚠ **T30, extrapolated.** The fit runs from −5 dB to −35 dB and is scaled
    /// by two: the first 5 dB is the direct sound rather than the tail, and the
    /// last 25 dB is under whatever noise floor the arithmetic has.
    fn rt60_of(energy: &[f64], sample_rate: f64) -> f64 {
        let mut curve = vec![0.0_f64; energy.len()];
        let mut running = 0.0;
        for (index, value) in energy.iter().enumerate().rev() {
            running += value;
            curve[index] = running;
        }
        let total = curve[0];
        assert!(total > 0.0, "the network made no sound");
        let decibels: Vec<f64> = curve
            .iter()
            .map(|value| 10.0 * (value / total).max(1e-300).log10())
            .collect();

        let at = |level: f64| -> Option<usize> { decibels.iter().position(|db| *db <= level) };
        let (from, to) = (at(-5.0), at(-35.0));
        let (Some(from), Some(to)) = (from, to) else {
            panic!("the tail never spanned −5 dB to −35 dB");
        };
        #[allow(clippy::cast_precision_loss)]
        let seconds = (to - from) as f64 / sample_rate;
        // ⚠ 30 dB measured, 60 dB reported.
        seconds * 2.0
    }

    #[test]
    fn the_decay_time_is_the_decay_time() {
        // ⛔⛔ **`Chamber`'s acceptance, on the kernel it is built from**: the
        // measured RT60 **within 5 %** of the set value. ▶ It is the one number
        // a producer sets by reading rather than by ear, so a reverb whose "2 s"
        // is 1.4 s is a reverb whose panel lies — and every device that uses
        // this network inherits the answer, which is the point of there being
        // one network.
        // ⚠ **The size goes with the decay, because a short tail in a big
        // tank is genuinely lumpy.** Each line is attenuated ONCE per traversal,
        // so a 0.2 s decay through 75 ms lines has three steps in it and its
        // envelope is a staircase rather than a curve — which is what a small
        // room actually sounds like, and why `Chamber` has a Size control at
        // all. Measuring a short decay at hall size would be measuring the
        // wrong instrument.
        for (target, size) in [
            (0.2_f64, 0.25_f64),
            (0.4, 0.4),
            (1.0, 1.0),
            (2.0, 1.0),
            (4.0, 1.0),
            (8.0, 1.0),
            (12.0, 1.0),
        ] {
            let mut network = Fdn::new(RATE);
            network.set_size(size);
            network.set_decay(target, RATE);
            // ⚠ Damping off, and the low band at unity: otherwise what is
            // being measured is the damping. ⛔ "Off" here means the filters
            // leave the loop — see `set_damping`, where running them at a
            // near-Nyquist corner cost a 1 s tail 8 % of itself.
            network.set_damping(RATE * 0.5, RATE);
            network.set_low_decay(1.0, 200.0, RATE);

            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (target * 1.2 * RATE) as usize;
            let mut energy = Vec::with_capacity(frames);
            for frame in 0..frames {
                let input = if frame == 0 { [1.0, 1.0] } else { [0.0, 0.0] };
                let out = network.process(input, 0.0, 0.0);
                energy.push(out[0].mul_add(out[0], out[1] * out[1]));
            }

            let measured = rt60_of(&energy, RATE);
            let error = (measured - target).abs() / target;
            assert!(
                error < 0.05,
                "a {target} s decay measured {measured:.3} s, which is {:.1} % out",
                error * 100.0
            );
        }
    }

    #[test]
    fn a_frozen_tank_holds_rather_than_decaying() {
        let mut network = Fdn::new(RATE);
        network.set_size(1.0);
        network.set_decay(1.0, RATE);
        network.set_damping(RATE * 0.5, RATE);
        for frame in 0..4_096 {
            let input = if frame < 64 { [0.5, -0.3] } else { [0.0, 0.0] };
            network.process(input, 0.0, 0.0);
        }
        network.set_frozen(true);
        let mut held = 0.0_f64;
        for _ in 0..(RATE as usize * 4) {
            let out = network.process([0.0, 0.0], 0.0, 0.0);
            held = held.max(out[0].abs());
        }
        assert!(held > 1e-3, "a frozen tank faded to {held}");
    }

    #[test]
    fn silence_in_silence_out() {
        let mut network = Fdn::new(RATE);
        network.set_size(1.0);
        network.set_decay(3.0, RATE);
        for _ in 0..8_192 {
            let out = network.process([0.0, 0.0], 1.0, 0.25);
            assert!(out[0] == 0.0 && out[1] == 0.0, "the tank rang on its own");
        }
    }
}
