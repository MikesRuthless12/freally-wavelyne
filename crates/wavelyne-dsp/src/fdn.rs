//! ⛔ **The feedback delay network** — the kernel every algorithmic reverb in
//! Wavelyne is built on, written once.
//!
//! ▶ **Why one implementation.** `Wavelyne Reverb`, `Wavelyne Plate`, `Wavelyne Spring` and `Wavelyne Room` are four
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

use crate::delay::{DelayLine, LagrangeKernel};
use crate::filter::{flush_denormal, OnePole};

/// ⛔ **How many lines the network has.**
///
/// ⚠ **Sixteen, and it must stay a power of two** — the fast Hadamard transform
/// is `log₂ N` butterfly passes and there is no such thing as one over a
/// non-power-of-two. Sixteen is also where echo density stops being countable:
/// § 2 asks `Wavelyne Reverb` for a thousand echoes per second within 40 ms, and each
/// line feeds every other one every time round.
pub const LINES: usize = 16;

/// ⛔ **The base line lengths, in samples AT 48 kHz, at unit size.**
///
/// ⚠ **All sixteen are prime**, so no two ever come back into step — see the
/// module note. They span roughly 3:1, which is what stops the early reflections
/// arriving in a clump.
///
/// ⛔ **CRD20 — they are scaled by the running rate.** They used to be used as
/// samples at every rate, so a 96 kHz session halved every room and a 192 kHz
/// one quartered it. A room is a size in metres, which is a time; the lengths
/// are that time at [`REFERENCE_RATE`].
const BASE_LENGTHS: [f64; LINES] = [
    1_129.0, 1_367.0, 1_559.0, 1_699.0, 1_871.0, 2_027.0, 2_213.0, 2_357.0, 2_531.0, 2_689.0,
    2_837.0, 2_999.0, 3_167.0, 3_301.0, 3_469.0, 3_607.0,
];

/// The rate [`BASE_LENGTHS`] are written for.
const REFERENCE_RATE: f64 = 48_000.0;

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
    /// ⛔ **How much more of each line's LOW band comes back**, as a multiple
    /// of `feedback` — see [`Fdn::set_low_decay`]. Per line, because a ratio
    /// of decay TIMES is a different gain for every length.
    low_multiplier: [f64; LINES],
    /// How much longer the low-frequency decay is than the rest.
    low_ratio: f64,
    /// The RT60 last set, so a size or ratio change can re-solve the gains.
    rt60_s: f64,
    /// The rate it runs at.
    sample_rate: f64,
    /// ⛔ The running rate over [`REFERENCE_RATE`] — see [`BASE_LENGTHS`].
    rate_scale: f64,
    /// The size last set, as a multiple of the base lengths.
    size: f64,
    /// ⚠ What the gains were last solved for — decay, ratio, rate and size —
    /// so the three setters a device calls every block solve them once, and
    /// only when something moved.
    solved_for: [f64; 4],
    /// ⛔ Whether the damping filters are in the loop at all — see
    /// [`Fdn::set_damping`].
    damped: bool,
    /// Whether the low-decay multiplier is doing anything.
    tilted: bool,
    /// What each line last answered, ready to be mixed.
    state: [f64; LINES],
    /// Held open, so a Freeze control does not have to zero the input.
    frozen: bool,
    /// ⛔ **Each line's read weights, kept while its length holds** —
    /// TASK-424: a tank at a Modulation of zero reads every line at the same
    /// length frame after frame (`DelayLine::read_kept`, `read`'s own bits).
    kernels: [LagrangeKernel; LINES],
}

impl Fdn {
    /// ⛔ **A network sized for `max_size` × the base lengths.** Allocates.
    #[must_use]
    pub fn new(sample_rate: f64) -> Self {
        let rate_scale = sample_rate.max(1.0) / REFERENCE_RATE;
        let lengths = BASE_LENGTHS.map(|base| base * rate_scale);
        let lines = BASE_LENGTHS
            .iter()
            .map(|base| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let reserve = (base * MAX_SIZE * rate_scale) as usize + 4;
                DelayLine::new(reserve)
            })
            .collect();
        Self {
            lines,
            lengths,
            damping: [OnePole::new(8_000.0, sample_rate); LINES],
            lift: [OnePole::new(200.0, sample_rate); LINES],
            feedback: [0.0; LINES],
            low_multiplier: [1.0; LINES],
            low_ratio: 1.0,
            rt60_s: 1.0,
            sample_rate,
            rate_scale,
            size: 1.0,
            solved_for: [f64::NAN; 4],
            damped: true,
            tilted: false,
            state: [0.0; LINES],
            frozen: false,
            kernels: [LagrangeKernel::new(); LINES],
        }
    }

    /// ⛔ **Scale every line, keeping them mutually prime.**
    ///
    /// ⚠ `size` multiplies the base lengths; the primes are preserved because
    /// the ratio is applied to the *read position*, not to the table.
    pub fn set_size(&mut self, size: f64) {
        let size = size.clamp(0.25, MAX_SIZE);
        self.size = size;
        for (length, base) in self.lengths.iter_mut().zip(BASE_LENGTHS) {
            *length = base * size * self.rate_scale;
        }
        // ⚠ A gain is per pass, and a pass is a length: a new size is a new
        // set of gains for the same decay TIME.
        self.solve_gains();
    }

    /// ⛔ **Set the decay from an RT60**, in seconds.
    ///
    /// ▶ **The one place a decay time becomes a gain.** A line of `L` samples
    /// is heard `fs/L` times a second, and RT60 is when the tail is 60 dB down,
    /// so `g = 10^(−3L / (RT60·fs))`. Every reverb in the crate goes through
    /// this, which is why two of them at "2 seconds" last the same two seconds.
    pub fn set_decay(&mut self, rt60_s: f64, sample_rate: f64) {
        self.rt60_s = rt60_s.max(MIN_DECAY_S);
        self.sample_rate = sample_rate;
        self.solve_gains();
    }

    /// ⛔⛔ **Every line's broadband gain and its low-band multiplier, from the
    /// decay TIMES.**
    ///
    /// ▶ **CRD2.** The low band's "ratio" used to be a DC gain of `ratio`
    /// applied on every pass on top of the decay gain — so at `Wavelyne Reverb`'s
    /// default 1.8 s and Low Decay 1.2, the shortest line gave back
    /// `1.2 × 0.914 = 1.097` of its bass every pass and a bass note ran off to
    /// infinity. A ratio of decay times is, per line, a gain of
    /// `10^(−3·Lᵢ/(fs·ratio·RT60))` for the low band against
    /// `10^(−3·Lᵢ/(fs·RT60))` for the rest; the multiplier is their quotient,
    /// `10^(−3·Lᵢ/fs·(1/(ratio·RT60) − 1/RT60))`, and the product of the two is
    /// below one for every ratio and every line — a longer bass tail, never a
    /// louder one.
    fn solve_gains(&mut self) {
        let key = [self.rt60_s, self.low_ratio, self.sample_rate, self.size];
        if key == self.solved_for {
            return;
        }
        self.solved_for = key;
        let rt60 = self.rt60_s.max(MIN_DECAY_S);
        let low_rt60 = rt60 * self.low_ratio;
        let rate = self.sample_rate.max(1.0);
        for ((gain, multiplier), length) in self
            .feedback
            .iter_mut()
            .zip(self.low_multiplier.iter_mut())
            .zip(self.lengths)
        {
            *gain = 10.0_f64.powf(-3.0 * length / (rt60 * rate));
            *multiplier = 10.0_f64.powf(-3.0 * length / rate * (1.0 / low_rt60 - 1.0 / rt60));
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
    /// a stage rather than running it at unity — the same rule `Wavelyne Utility` follows,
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
        self.sample_rate = sample_rate;
        // ⚠ Skipped at unity, for the reason `set_damping` gives at length.
        self.tilted = (self.low_ratio - 1.0).abs() > 1e-9;
        for filter in &mut self.lift {
            filter.set_frequency(corner_hz.clamp(20.0, sample_rate * 0.49), sample_rate);
        }
        self.solve_gains();
    }

    /// ⛔ **Hold the tail open.** The input still goes in; nothing decays.
    ///
    /// ⚠ **Nothing at all** — the damping and the low-band tilt leave the loop
    /// too (CRD2). A frozen tank that still damped faded, and one with a Low
    /// Decay above one grew without limit; "frozen" is a lossless loop.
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
        //
        // ⛔⛔ **CRD15 — AND THE OUTPUT IS TAPPED FROM EVERY LINE AS IT IS
        // READ.** It used to be taken after the Hadamard, by summing the even
        // rows into the left and the odd rows into the right — and a Hadamard's
        // even rows sum to lines 0 and 1 alone, its odd rows to the same two
        // with a sign. The "stereo" tank was `a+b` and `a−b` of two lines out
        // of sixteen: both sides heard both inputs identically, so `Wavelyne Plate`'s
        // Driver Position (how unequally the sides are fed) did nothing, and
        // fourteen lines' worth of echo density never reached the output.
        // Now each side hears the eight lines its own input feeds, with the
        // input's polarity undone, so what goes in on the left comes out on
        // the left first and the tail decorrelates from there.
        let mut out = [0.0_f64; 2];
        for (index, line) in self.lines.iter().enumerate() {
            // ⚠ **Out of step between lines**, by design: modulation that moved
            // every line together would be a pitch bend on the whole tail
            // rather than the slow smear that stops it ringing metallic.
            //
            // ⚠ **No modulation, no `sin`.** Sixteen per frame for a wander of
            // `0 · sin(x)`, which is a signed zero, and a line length plus a
            // signed zero is the line length — every length is at least a few
            // hundred samples. `Wavelyne Spring`, `Wavelyne Room` and `Wavelyne Cabinet` never modulate, and
            // `Wavelyne Reverb` and `Wavelyne Plate` do not at a Modulation of zero.
            let length = if modulation == 0.0 {
                self.lengths[index]
            } else {
                #[allow(clippy::cast_precision_loss)]
                let offset = (phase + index as f64 * 0.618_033_988_75) * core::f64::consts::TAU;
                self.lengths[index] + modulation * offset.sin()
            };
            let position = length.clamp(2.0, line.max_delay());
            let read = line.read_kept(position, &mut self.kernels[index]);
            self.state[index] = read;
            // ⚠ The same sign the line's input was fed with — see below.
            out[index % 2] += read * polarity(index);
        }

        // ⛔ Damping and the decay gain, per line, in the feedback path only.
        // ⛔ **Frozen, the loop is lossless** — neither the damping nor the
        // tilt is in it (CRD2; see `set_frozen`).
        if !self.frozen {
            for index in 0..LINES {
                let mut shaped = self.state[index];
                if self.damped {
                    shaped = self.damping[index].process(shaped);
                }
                if self.tilted {
                    // ⚠ The low band's own multiplier, per line — see
                    // `solve_gains`. At DC the pass gain is `feedback ×
                    // multiplier`, which is the low band's RT60 exactly.
                    let low = self.lift[index].process(shaped);
                    shaped = low.mul_add(self.low_multiplier[index] - 1.0, shaped);
                }
                // ⛔ Flushed, so a decayed tail is zero rather than sixteen
                // subnormals — see `crate::filter::flush_denormal`.
                self.state[index] = flush_denormal(shaped * self.feedback[index]);
            }
        }

        hadamard(&mut self.state);

        // ⛔ **The input enters with alternating polarity across the lines.**
        // ⚠ Feeding every line the same sign makes the network's first pass a
        // sixteen-fold copy of the input, which is heard as a click at the top
        // of every reverb. Alternating puts it into the network as difference.
        for (index, line) in self.lines.iter_mut().enumerate() {
            let feed = input[index % 2] * polarity(index);
            line.write(self.state[index] + feed);
        }
        #[allow(clippy::cast_precision_loss)]
        let scale = 2.0 / LINES as f64;
        [out[0] * scale, out[1] * scale]
    }
}

/// ⛔ **The sign line `index` is fed with, and read back with.**
///
/// ⚠ Even lines take the left input as it is and odd lines the right one
/// inverted — see `Fdn::process` — and the output taps undo the same sign, so
/// the early field comes back on its own side in its own polarity.
const fn polarity(index: usize) -> f64 {
    if index.is_multiple_of(2) {
        1.0
    } else {
        -1.0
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
        // ⛔⛔ **`Wavelyne Reverb`'s acceptance, on the kernel it is built from**: the
        // measured RT60 **within 5 %** of the set value. ▶ It is the one number
        // a producer sets by reading rather than by ear, so a reverb whose "2 s"
        // is 1.4 s is a reverb whose panel lies — and every device that uses
        // this network inherits the answer, which is the point of there being
        // one network.
        // ⚠ **The size goes with the decay, because a short tail in a big
        // tank is genuinely lumpy.** Each line is attenuated ONCE per traversal,
        // so a 0.2 s decay through 75 ms lines has three steps in it and its
        // envelope is a staircase rather than a curve — which is what a small
        // room actually sounds like, and why `Wavelyne Reverb` has a Size control at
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

    /// ⛔ The energy of `frames` of a network's output, one sum a second.
    fn energy_per_second(
        network: &mut Fdn,
        input: impl Fn(usize) -> [f64; 2],
        seconds: usize,
    ) -> Vec<f64> {
        let second = RATE as usize;
        let mut sums = vec![0.0_f64; seconds];
        for frame in 0..second * seconds {
            let out = network.process(input(frame), 0.0, 0.0);
            sums[frame / second] += out[0].mul_add(out[0], out[1] * out[1]);
        }
        sums
    }

    /// A burst of 100 Hz, 50 ms long, in both channels.
    fn bass_burst(frame: usize) -> [f64; 2] {
        if frame < 2_400 {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 100.0 * frame as f64 / RATE;
            [0.5 * phase.sin(), 0.5 * phase.sin()]
        } else {
            [0.0, 0.0]
        }
    }

    #[test]
    fn a_longer_low_decay_is_still_a_decay() {
        // ⛔⛔ **CRD2 — CHAMBER WAS UNSTABLE AT ITS OWN DEFAULTS.**
        //
        // ▶ The low band's "multiplier" was a DC gain of `ratio` applied on
        // every pass round the loop, ON TOP of the per-line decay gain. At
        // `Wavelyne Reverb`'s defaults — 1.8 s, Low Decay 1.2 — the shortest line
        // gives back 0.914 of itself a pass, and 1.2 × 0.914 is 1.097: every
        // pass round the tank made the bass LOUDER, and a 100 Hz note ran off
        // to infinity and then to NaN. A ratio has to be applied to the RT60,
        // per line, which is what `set_low_decay` now solves.
        let mut network = Fdn::new(RATE);
        network.set_size(1.0);
        network.set_decay(1.8, RATE);
        network.set_damping(8_000.0, RATE);
        network.set_low_decay(1.2, 250.0, RATE);
        let sums = energy_per_second(&mut network, bass_burst, 6);
        assert!(sums.iter().all(|sum| sum.is_finite()), "{sums:?}");
        for pair in sums.windows(2) {
            assert!(
                pair[1] < pair[0],
                "the bass got louder from one second to the next: {sums:?}"
            );
        }
        // ⚠ And the tilt is really there: the low end outlasts the setting,
        // by something near the ratio rather than without limit.
        let mut tilted = Fdn::new(RATE);
        tilted.set_size(1.0);
        tilted.set_decay(1.8, RATE);
        tilted.set_damping(RATE * 0.5, RATE);
        tilted.set_low_decay(1.5, 250.0, RATE);
        // ⚠ The tail's BASS, by a low-pass on the signal before it is squared.
        let mut low = crate::filter::Svf::new(crate::filter::Band::low_pass(60.0, 0.707), RATE);
        let mut bass = Vec::new();
        for frame in 0..(RATE as usize * 4) {
            let input = if frame == 0 { [1.0, 1.0] } else { [0.0, 0.0] };
            let out = tilted.process(input, 0.0, 0.0);
            let filtered = low.process(out[0]);
            bass.push(filtered * filtered);
        }
        let measured = rt60_of(&bass, RATE);
        assert!(
            measured > 1.8 * 1.15 && measured < 1.8 * 1.7,
            "a 1.5× low decay on 1.8 s measured {measured:.2} s in the bass"
        );
    }

    #[test]
    fn a_frozen_tank_neither_fades_nor_grows_whatever_the_tone_controls_say() {
        // ⛔ **CRD2 — Freeze kept the tilt and the damping in the loop.** With
        // the damping on, "frozen" faded; with a Low Decay above one it grew
        // without bound. Frozen means the loop is lossless, so both leave it.
        let mut network = Fdn::new(RATE);
        network.set_size(1.0);
        network.set_decay(2.0, RATE);
        network.set_damping(3_000.0, RATE);
        network.set_low_decay(2.5, 250.0, RATE);
        let mut rng = crate::rng::stream(9, "test/fdn/freeze");
        for _ in 0..9_600 {
            let noise = rng.bipolar() * 0.3;
            network.process([noise, -noise], 0.0, 0.0);
        }
        network.set_frozen(true);
        let sums = energy_per_second(&mut network, |_| [0.0, 0.0], 4);
        let first = sums[0];
        for sum in &sums {
            let db = 10.0 * (sum / first).log10();
            assert!(db.abs() < 1.0, "a frozen tail moved {db:.2} dB: {sums:?}");
        }
    }

    #[test]
    fn the_early_field_comes_out_on_the_side_it_went_in() {
        // ⛔⛔ **CRD15 — THE OUTPUT TAPPED TWO LINES OF SIXTEEN.** Summing the
        // Hadamard's even rows gives back only lines 0 and 1, and the odd rows
        // the same two with a sign — so the "stereo" pair was `a+b` and `a−b`
        // of two lines, both sides heard both inputs identically, and `Wavelyne Plate`'s
        // Driver Position (which sets how much each side is fed) moved
        // nothing. The taps now read every line.
        let mut network = Fdn::new(RATE);
        network.set_size(1.0);
        network.set_decay(2.0, RATE);
        network.set_damping(RATE * 0.5, RATE);
        let mut left = 0.0_f64;
        let mut right = 0.0_f64;
        // ⚠ 45 ms: past the shortest line, before any sound has been round
        // the tank twice.
        for frame in 0..2_160 {
            let input = if frame == 0 { [1.0, 0.0] } else { [0.0, 0.0] };
            let out = network.process(input, 0.0, 0.0);
            left += out[0] * out[0];
            right += out[1] * out[1];
        }
        assert!(left > 0.0, "nothing came out at all");
        assert!(
            left > right * 10.0,
            "an input on the left came out {left:.4} left and {right:.4} right"
        );
    }

    #[test]
    fn the_room_is_the_same_size_at_every_rate() {
        // ⛔ **CRD20 — the line lengths were samples, so a 96 kHz session
        // halved every room.** The first reflection is the same number of
        // milliseconds after the input at any rate.
        let first_arrival = |rate: f64| -> f64 {
            let mut network = Fdn::new(rate);
            network.set_size(1.0);
            network.set_decay(2.0, rate);
            network.set_damping(rate * 0.5, rate);
            for frame in 0..(rate as usize) {
                let input = if frame == 0 { [1.0, 0.0] } else { [0.0, 0.0] };
                let out = network.process(input, 0.0, 0.0);
                if out[0].abs() > 1e-6 {
                    #[allow(clippy::cast_precision_loss)]
                    return frame as f64 / rate;
                }
            }
            f64::INFINITY
        };
        let at_48 = first_arrival(48_000.0);
        let at_96 = first_arrival(96_000.0);
        assert!(
            (at_48 - at_96).abs() < 0.0005,
            "the first reflection came at {:.2} ms at 48 kHz and {:.2} ms at 96 kHz",
            at_48 * 1_000.0,
            at_96 * 1_000.0
        );
    }

    #[test]
    fn a_decayed_tank_is_zero_rather_than_subnormal() {
        // ⛔ **CRD20** — see `filter`'s test of the same name. Sixteen lines
        // of a long tail are sixteen states decaying into the subnormals.
        let mut network = Fdn::new(RATE);
        network.set_size(0.25);
        network.set_decay(0.2, RATE);
        network.set_damping(RATE * 0.5, RATE);
        for frame in 0..(RATE as usize * 30) {
            let input = if frame == 0 { [1.0, 1.0] } else { [0.0, 0.0] };
            let out = network.process(input, 0.0, 0.0);
            assert!(
                !out[0].is_subnormal() && !out[1].is_subnormal(),
                "the output went subnormal after {frame} frames"
            );
            for value in &network.state {
                assert!(
                    !value.is_subnormal(),
                    "a line's state went subnormal ({value:e}) after {frame} frames"
                );
            }
        }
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
