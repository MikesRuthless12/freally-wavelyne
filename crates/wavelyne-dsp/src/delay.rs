//! ⛔ **Delay lines, fractional reads and diffusers** — the primitive under
//! every echo, reverb, chorus, flanger, comb, granular player and sampler head
//! in the crate.
//!
//! ## Two read heads, and which device gets which
//!
//! A modulated delay read with linear interpolation is a **low-pass whose corner
//! moves with the modulation**: the top octave breathes in and out, which on a
//! chorus is heard as a dull warble and on a through-zero flanger destroys the
//! null the device exists for. So there is no linear read head here at all.
//!
//! ⛔ **[`DelayLine::read`] is fifth-order Lagrange and it is accurate to about
//! −45 dB at 8 kHz. That is measured, and it is not the −100 dB the build
//! spec's `Wavelyne Flanger` row asks for.** Fifth-order Lagrange cannot reach −100 dB at a
//! third of Nyquist — no six-tap kernel can, and a spec claiming otherwise is
//! claiming an interpolator nobody has. Rather than shorten the algorithm
//! quietly, both numbers are here:
//!
//! | Head | Taps | Error at 8 kHz | For |
//! |---|--:|--:|---|
//! | [`DelayLine::read`] | 6 | about −45 dB | Every tap that is not asked to null |
//! | [`DelayLine::read_sinc`] | 32 | below −100 dB | `Wavelyne Delay`'s moving read |
//!
//! ⚠ **`Wavelyne Flanger` is NOT on the sinc head**, whatever the build spec's row asks of
//! it: it reads through [`DelayLine::read`], so its through-zero null is the
//! Lagrange head's −45 dB, not the −100 dB in the table.
//!
//! ⚠ The 32-tap head costs about five times the arithmetic, which is why it is
//! a second method rather than the only one: a sixteen-line FDN reading every
//! line through a windowed sinc would not fit the block budget, and none of
//! those lines is asked to cancel anything.
//!
//! ⚠ **The device row's claim moves, not the measurement** —
//! `build-audio-midi-prompts.md` § 5: *"If the device came out narrower than the
//! claim, the claim moves — not the other way round."*
//!
//! ⚠ **The sampler's read head is not here.** It reads a slice rather than a
//! ring, and it stretches its kernel by the read rate so a transposition is
//! band-limited — see [`crate::sample::read_scaled`], which also says why the
//! rate conversion happens in that head rather than once at load.
//!
//! ⛔ **Every line is sized at construction.** A delay time longer than the
//! line is clamped and reported, never grown — `Vec::resize` in `process` is
//! what gate 1 counts.

use crate::filter::OnePole;

/// ⛔ **A delay line with a fractional read head.**
#[derive(Clone, Debug)]
pub struct DelayLine {
    /// The samples: as many as were asked for and the read kernels' reach ([`MARGIN`]), the wrap
    /// a compare (TASK-679F).
    buffer: Vec<f64>,
    /// Where the next write goes.
    cursor: usize,
}

/// ⛔ **What a line holds past the longest delay it was asked for** (TASK-679F): the 32-point
/// sinc kernel's half and the Lagrange kernel's reach, so every read a device makes up to the
/// length it asked for lands where it did when the line was a power of two long — the same bits.
pub const MARGIN: usize = 64;

/// `at` folded into a ring of `length`, for an `at` under three lengths (two compares, no
/// division: the wrap a mask was, for a ring of any length).
#[inline]
fn wrap(mut at: usize, length: usize) -> usize {
    if at >= length {
        at -= length;
    }
    if at >= length {
        at -= length;
    }
    at
}

impl DelayLine {
    /// A line able to hold at least `max_samples`.
    ///
    /// ⛔ **That and [`MARGIN`], rounded up to a power of two only where that costs at most an
    /// eighth more** (TASK-679F). Every line was rounded up, so a line asked for 37 MB of history
    /// held 67 (`Wavelyne Stutter`'s two lines at their slowest tempo); held exactly, every line
    /// lost the mask its Hermite reads wrap by, and `Wavelyne Delay` — 64 Hermite taps a line —
    /// ran a tenth slower (the A/B of 2026-11-18). So a line whose rounding is cheap keeps it, and
    /// one whose rounding is dear is held exactly: the same bits either way. A device asks for the
    /// longest delay its panel offers, and asks once.
    #[must_use]
    pub fn new(max_samples: usize) -> Self {
        let wanted = max_samples.max(8) + MARGIN;
        let rounded = wanted.next_power_of_two();
        let length = if rounded - wanted <= wanted / 8 {
            rounded
        } else {
            wanted
        };
        Self {
            buffer: vec![0.0; length],
            cursor: 0,
        }
    }

    /// The longest delay it can read.
    ///
    /// ⚠ Five samples short of the buffer: the Lagrange kernel reaches two
    /// samples either side of the read point, and a read at the very end would
    /// wrap onto the sample about to be written.
    #[must_use]
    pub fn max_delay(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let length = self.buffer.len() as f64;
        length - 5.0
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.cursor = 0;
    }

    /// Put one sample in.
    pub fn write(&mut self, sample: f64) {
        self.buffer[self.cursor] = sample;
        self.cursor += 1;
        if self.cursor == self.buffer.len() {
            self.cursor = 0;
        }
    }

    /// Read `delay` samples back, whole samples only.
    ///
    /// ⚠ Cheaper than [`Self::read`] and exact; for a tap that does not
    /// modulate, this is the one to use.
    #[must_use]
    pub fn read_integer(&self, delay: usize) -> f64 {
        let length = self.buffer.len();
        let delay = delay.min(length - 1);
        self.buffer[wrap(self.cursor + length - delay - 1, length)]
    }

    /// ⛔ **Read `delay` samples back**, fractionally, fifth-order Lagrange.
    ///
    /// ⚠ A delay past [`Self::max_delay`] is clamped rather than wrapping into
    /// the future, which is what an unclamped read of a ring actually does and
    /// is audible as a loud burst of the wrong material.
    #[must_use]
    pub fn read(&self, delay: f64) -> f64 {
        let (whole, at) = self.lagrange_point(delay);
        lagrange5(&self.taps(whole), at)
    }

    /// ⛔ **Read `delay` samples back with a four-point Hermite** — `crate::shift`'s own
    /// ([`crate::shift::hermite`]), on this line (TASK-642: `Wavelyne Delay`'s taps, up to 128
    /// reads a frame, every one moving while a slot moves the time). ⚠ No division and no
    /// weights to solve: a fifth of a [`Self::read`]'s cost on a moving read, and its first
    /// moment is the delay asked for (it reproduces a straight line), so a tap lands exactly.
    #[must_use]
    pub fn read_hermite(&self, delay: f64) -> f64 {
        crate::shift::hermite(
            &self.buffer,
            self.cursor,
            delay.clamp(0.0, self.max_delay()),
        )
    }

    /// ⛔⛔ **[`Self::read`], THE SAME BITS, ITS SIX WEIGHTS KEPT IN `kernel`
    /// WHILE THE FRACTION HOLDS** — TASK-424.
    ///
    /// ▶ Each read solves six Lagrange weights — thirty multiplies and thirty
    /// divides — and a line read at a length that does not move (every FDN
    /// tank at a Modulation of zero: the strip's Room, `Wavelyne Spring`, `Wavelyne Room`,
    /// `Wavelyne Cabinet`) asks for the same six every frame. Sixteen lines of the
    /// strip's Room were 64 µs of its 170 a block (TASK-424's profile). ⛔
    /// **Bit for bit `read`**: the weights are solved by the same arithmetic in
    /// the same order and summed as `read` sums them
    /// (`a_kept_lagrange_read_is_the_solved_one_to_the_bit`); a moving read
    /// solves them every frame, as before.
    ///
    /// ⚠ The point is kept too (TASK-655): the clamp and the `floor` — a C-runtime call on
    /// baseline x86-64 — ran on every read of a delay that had not moved, sixteen a frame in a
    /// tank. It is the same point for the same delay on a line of the same length, so it is
    /// kept against those two and worked out again when either moves.
    #[must_use]
    pub fn read_kept(&self, delay: f64, kernel: &mut LagrangeKernel) -> f64 {
        let key = (delay.to_bits(), self.buffer.len());
        if kernel.point != Some(key) {
            let (whole, at) = self.lagrange_point(delay);
            kernel.solve(at);
            kernel.whole = whole;
            kernel.point = Some(key);
        }
        weighted_sum(&kernel.weights, &self.taps(kernel.whole))
    }

    /// ⛔ **Where [`Self::read`] reads `delay` from** — clamped to the line:
    /// the whole samples back, and the point among the six taps
    /// (`2.0 ..= 3.0`, the kernel's centre segment).
    fn lagrange_point(&self, delay: f64) -> (usize, f64) {
        let delay = delay.clamp(0.0, self.max_delay());
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = delay.floor() as usize;
        let fraction = delay - delay.floor();
        (whole, fraction + 2.0)
    }

    /// ⛔ **[`Self::read`] at a whole-sample delay, without the kernel.**
    ///
    /// ▶ At a fraction of zero the Lagrange weights are exactly one on the
    /// centre tap and a signed zero on the other five, so `read` answers the
    /// centre tap — after thirty divides. ⚠ **This answers the same bits in
    /// every case**, not merely the same value: the kernel's sum starts at
    /// `+0.0`, so a `-0.0` centre tap comes back `+0.0` (hence the `+ 0.0`),
    /// and a non-finite neighbour turns `0 · ∞` into a NaN — so when any tap is
    /// not finite this runs the kernel after all.
    #[must_use]
    pub fn read_whole(&self, whole: usize) -> f64 {
        let taps = self.taps(whole.min(self.buffer.len() - 5));
        if taps.iter().all(|tap| tap.is_finite()) {
            taps[2] + 0.0
        } else {
            lagrange5(&taps, 2.0)
        }
    }

    /// The six samples the Lagrange kernel reads for a delay of `whole`: two
    /// before the read point, three after.
    fn taps(&self, whole: usize) -> [f64; 6] {
        let length = self.buffer.len();
        let base = self.cursor + length - whole - 1;
        // ⚠ The newest tap's place: clear of the start (nearly always), the six read straight.
        let newest = wrap(base + 2, length);
        if let Some(run) = newest
            .checked_sub(5)
            .and_then(|oldest| self.buffer.get(oldest..=newest))
        {
            return [run[5], run[4], run[3], run[2], run[1], run[0]];
        }
        let mut taps = [0.0_f64; 6];
        for (offset, tap) in taps.iter_mut().enumerate() {
            // offset 0 is one sample *newer* than the read point. ⚠ `base` is at least four (a
            // delay is clamped to `len − 5`), so no length need be added before the fold.
            *tap = self.buffer[wrap(base + 2 - offset, length)];
        }
        taps
    }

    /// ⛔ **A 32-point windowed-sinc read**, for the taps that are asked to
    /// cancel something.
    ///
    /// Below −100 dB of interpolation error across the whole fractional range,
    /// against [`Self::read`]'s −45 dB — see the module header for which device
    /// gets which and why both exist.
    ///
    /// ⚠ The delay is clamped so the kernel cannot reach past the write head
    /// on one side or off the end of the line on the other. A read that wrapped
    /// would be a burst of the wrong audio, at full level, once per buffer.
    ///
    /// ⚠ Its weights solved afresh for every read: [`Self::read_sinc_kept`]
    /// with a kernel of its own (425.1 — the two were the same loop written
    /// twice). A head that reads again keeps its kernel and skips the solving.
    #[must_use]
    pub fn read_sinc(&self, delay: f64) -> f64 {
        self.read_sinc_kept(delay, &mut SincKernel::new())
    }

    /// ⛔⛔ **[`Self::read_sinc`], THE SAME BITS, ITS WEIGHTS KEPT IN `kernel`
    /// WHILE THE FRACTION HOLDS** — TASK-424.
    ///
    /// ▶ Each of `read_sinc`'s 32 taps solves a `sin` and a Kaiser window (a
    /// Bessel series), so one read is about a thousand transcendental steps —
    /// and `Wavelyne Delay` reads twice a frame, a channel: 611 µs of a 2,667 µs block
    /// on the reference laptop, a quarter of the audio thread's whole period
    /// for one delay (TASK-424's profile; TASK-411 measured it 300× the
    /// studio's delay). ⚠ Every weight is a function of the read's FRACTION
    /// alone, and a delay that is not gliding reads the same fraction frame
    /// after frame — so the weights are solved when the fraction changes and
    /// reused while it holds. ⛔ **Bit for bit `read_sinc`** — which is this
    /// read with a kernel solved afresh, the weights multiplied in the order
    /// it always took them (`sample · sinc · window`) and summed in the same
    /// order: a kept kernel reads what a fresh one does
    /// (`a_kept_sinc_read_is_the_solved_one_to_the_bit`). A gliding delay
    /// solves them every frame, as before.
    #[must_use]
    pub fn read_sinc_kept(&self, delay: f64, kernel: &mut SincKernel) -> f64 {
        const HALF: i64 = SincKernel::HALF;
        #[allow(clippy::cast_precision_loss)]
        let lowest = (HALF - 1) as f64;
        #[allow(clippy::cast_precision_loss)]
        let highest = self.buffer.len() as f64 - HALF as f64 - 1.0;
        if highest <= lowest {
            return self.read(delay);
        }
        let delay = delay.clamp(lowest, highest);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = delay.floor() as i64;
        let fraction = delay - delay.floor();
        kernel.solve(fraction);

        let mut sum = 0.0;
        // ⚠ The delay is clamped at `HALF - 1`, so no tap reaches before the write; the taps run
        // back one sample each. Clear of the start (nearly always), they are one run read in the
        // same order — the same sum, the same bits.
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let first = wrap(
            self.cursor + self.buffer.len() - (whole - (HALF - 1)) as usize - 1,
            self.buffer.len(),
        );
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let span = (2 * HALF - 1) as usize;
        if let Some(run) = first
            .checked_sub(span)
            .and_then(|last| self.buffer.get(last..=first))
        {
            for (at, sample) in run.iter().rev().enumerate() {
                sum += sample * kernel.sinc[at] * kernel.window[at];
            }
            return sum;
        }
        for (at, tap) in (-(HALF - 1)..=HALF).enumerate() {
            let back = whole + tap;
            if back < 0 {
                continue;
            }
            #[allow(clippy::cast_sign_loss)]
            let index = wrap(
                self.cursor + self.buffer.len() - back as usize - 1,
                self.buffer.len(),
            );
            sum += self.buffer[index] * kernel.sinc[at] * kernel.window[at];
        }
        sum
    }

    /// How many samples it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Whether it holds nothing. ⚠ Never true — a line is at least 8 long — and
    /// present because clippy asks for it beside `len`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }
}

/// ⛔ **[`DelayLine::read_sinc_kept`]'s weights, for the fraction they were
/// solved at** — TASK-424. One per read head: a device that reads two
/// different fractions a frame keeps two, or each read solves again.
///
/// ⚠ Sized once (two arrays of 32), so a device holds it inline and the audio
/// thread never allocates for it.
#[derive(Clone, Debug)]
pub struct SincKernel {
    /// The fraction the weights are for, as its bits; `None` until the first
    /// read.
    fraction: Option<u64>,
    /// `sinc(tap − fraction)`, taps −15 ..= 16.
    sinc: [f64; 32],
    /// `kaiser(tap − fraction, 16)`, the same taps.
    window: [f64; 32],
}

impl SincKernel {
    /// The kernel's half-width: taps reach `HALF − 1` back and `HALF` ahead.
    const HALF: i64 = 16;

    /// A kernel with no weights solved yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            fraction: None,
            sinc: [0.0; 32],
            window: [0.0; 32],
        }
    }

    /// ⛔ The weights for `fraction` — solved, or kept when they already
    /// are.
    fn solve(&mut self, fraction: f64) {
        if self.fraction == Some(fraction.to_bits()) {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let half = Self::HALF as f64;
        for (at, tap) in (-(Self::HALF - 1)..=Self::HALF).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let distance = tap as f64 - fraction;
            self.sinc[at] = sinc(distance);
            self.window[at] = kaiser(distance, half);
        }
        self.fraction = Some(fraction.to_bits());
    }
}

impl Default for SincKernel {
    fn default() -> Self {
        Self::new()
    }
}

/// ⛔ **[`DelayLine::read_kept`]'s six weights, for the point they were solved
/// at** — TASK-424. One per read head; sized inline, never allocated.
#[derive(Clone, Copy, Debug, Default)]
pub struct LagrangeKernel {
    /// The point the weights are for, as its bits; `None` until the first
    /// read.
    at: Option<u64>,
    /// The weights, tap 0 to 5.
    weights: [f64; 6],
    /// The delay last read, as its bits, and the length of the line it was read on: what
    /// [`Self::whole`] is the whole-sample point for. `None` until the first read.
    point: Option<(u64, usize)>,
    /// The whole samples back for that delay — [`DelayLine::read_kept`]'s kept point.
    whole: usize,
}

impl LagrangeKernel {
    /// A kernel with no weights solved yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            at: None,
            weights: [0.0; 6],
            point: None,
            whole: 0,
        }
    }

    /// ⛔ The weights for `x` — [`lagrange5`]'s own ([`lagrange_weights`]) —
    /// or kept when they already are.
    fn solve(&mut self, x: f64) {
        if self.at == Some(x.to_bits()) {
            return;
        }
        self.weights = lagrange_weights(x);
        self.at = Some(x.to_bits());
    }
}

/// Fifth-order Lagrange interpolation of six equally spaced points at `x`.
///
/// `x` is in samples from `taps[0]`; the useful range is `2.0 ..= 3.0`, which
/// is the centre segment where the kernel is best conditioned.
fn lagrange5(taps: &[f64; 6], x: f64) -> f64 {
    weighted_sum(&lagrange_weights(x), taps)
}

/// ⛔ **Fifth-order Lagrange's six weights at `x`**, tap 0 to 5 — the one
/// place they are solved, for [`lagrange5`] and for a kept kernel
/// ([`LagrangeKernel`]), so the two can never drift apart (425.1).
///
/// ⛔⛔ **Six divisions, not thirty** (TASK-655). Each weight is `Πⱼ≠ᵢ (x − j)` over the
/// constant `Πⱼ≠ᵢ (i − j)` — `−120, 24, −12, 12, −24, 120`, whole numbers, exact — so the
/// numerators are taken as products of the five distances either side (a prefix and a suffix,
/// ten multiplies) and each divided once. ▶ It was `(x − j)/(i − j)` thirty times over, every
/// read of every line that moves: a modulated reverb tank's sixteen lines, every early
/// reflection and input echo, the chorus and the tape's wobble. ⚠ The products round in another
/// order, so a weight moves by rounding alone
/// (`six_divisions_are_the_thirty_within_rounding`); at a whole sample it is still exactly one
/// on the centre tap and a zero on the rest, so [`DelayLine::read_whole`] answers what it did.
fn lagrange_weights(x: f64) -> [f64; 6] {
    const DENOMINATORS: [f64; 6] = [-120.0, 24.0, -12.0, 12.0, -24.0, 120.0];
    let d = [x, x - 1.0, x - 2.0, x - 3.0, x - 4.0, x - 5.0];
    // ⚠ `before[i]` is the product of the distances under `i`, `after[i]` of those over it.
    let mut before = [1.0; 6];
    for i in 1..6 {
        before[i] = before[i - 1] * d[i - 1];
    }
    let mut after = [1.0; 6];
    for i in (0..5).rev() {
        after[i] = after[i + 1] * d[i + 1];
    }
    core::array::from_fn(|i| before[i] * after[i] / DENOMINATORS[i])
}

/// `Σ weight · tap`, summed from tap 0.
fn weighted_sum(weights: &[f64; 6], taps: &[f64; 6]) -> f64 {
    let mut sum = 0.0;
    for (weight, tap) in weights.iter().zip(taps) {
        sum += weight * tap;
    }
    sum
}

/// ⛔ **A modelled bucket-brigade delay line** — the analogue one, with all the
/// things that make it sound like itself.
///
/// ▶ **A BBD is not a delay with a filter on it.** It is a chain of capacitors
/// that pass their charge along on every clock tick, and *every* character it
/// has comes from that being true:
///
/// - **The delay is set by the CLOCK, not by a read position.** `stages` buckets
///   clocked at `f` give `stages / 2f` seconds — so modulating a BBD's delay
///   means changing the clock, and changing the clock changes the *pitch* of
///   what is already in the line. That is why a BBD chorus warbles and a
///   digital one glides.
/// - **The bandwidth follows the clock down.** The clock has to be filtered out
///   of the output, so a long delay is a dark delay. A BBD echo that stayed
///   bright at 400 ms would not be one.
/// - **Charge does not transfer perfectly**, and the loss compounds over
///   thousands of stages — more stages is darker again, on top of the clock.
/// - **There is a compander around it**, because the raw noise floor is
///   unusable. It is what makes a BBD breathe on transients.
///
/// ## ⚠ The honest limit
///
/// The buckets are **not** simulated one at a time. What is modelled is the
/// aggregate: a fractional delay set by the clock, the two filters the clock
/// forces, the compounded transfer loss, the compander and the clock's own
/// whine. ⛔ So `Wavelyne Tape Echo` and `Wavelyne Chorus` warble, darken with length and breathe —
/// but a per-bucket charge simulation would also give the odd-harmonic
/// distortion of the transfer itself, and that is not here.
#[derive(Clone, Debug)]
pub struct Bucket {
    /// The line the delay is read from.
    line: DelayLine,
    /// How many buckets. ⚠ Sets both the delay and the darkness.
    stages: usize,
    /// The anti-alias filter in front, two poles.
    input: [OnePole; 2],
    /// The reconstruction filter behind, two poles. ⚠ This is what buries the
    /// clock.
    output: [OnePole; 2],
    /// The compounded charge-transfer loss.
    loss: OnePole,
    /// The compander's shared envelope.
    envelope: f64,
    /// How fast that envelope moves.
    envelope_coefficient: f64,
    /// Where the clock's own whine has got to, in cycles.
    clock_phase: f64,
    /// How loud that whine is, linear.
    whine: f64,
    /// ⛔ Whether the compander is in circuit — see [`Bucket::set_companding`].
    companding: bool,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// The most stages a modelled BBD offers. ⚠ 4 096 is the largest part anybody
/// shipped.
pub const MAX_BUCKET_STAGES: usize = 4_096;

/// ⛔ **How far above the audio band the clock has to run.**
///
/// ⚠ The clock must be above twice the highest frequency the line carries, or
/// the anti-alias filter is not one. 2.2 rather than 2.0 leaves room for the
/// filters to actually reach their stopband.
const CLOCK_HEADROOM: f64 = 2.2;

impl Bucket {
    /// ⛔ A line able to hold `max_delay_samples`. Allocates.
    #[must_use]
    pub fn new(max_delay_samples: usize, sample_rate: f64) -> Self {
        Self {
            line: DelayLine::new(max_delay_samples.max(64)),
            stages: 1_024,
            input: [OnePole::new(6_000.0, sample_rate); 2],
            output: [OnePole::new(6_000.0, sample_rate); 2],
            loss: OnePole::new(12_000.0, sample_rate),
            envelope: 0.0,
            // ⚠ About 15 ms, which is a compander and not a limiter.
            envelope_coefficient: crate::filter::time_coefficient(0.015, sample_rate),
            clock_phase: 0.0,
            whine: 0.0,
            companding: true,
            sample_rate,
        }
    }

    /// ⛔ **Set the delay, and everything the clock decides with it.**
    ///
    /// ⚠ **One call, because they are one fact.** A caller that could set the
    /// delay without moving the bandwidth would have a BBD that stayed bright
    /// at 400 ms, which is the emulation everyone has heard.
    pub fn set_delay(&mut self, delay_samples: f64, stages: usize) {
        self.set_clock(delay_samples.max(1.0).min(self.line.max_delay()), stages);
    }

    /// ⛔ **[`Self::set_delay`] for a delay held OUTSIDE the bucket** — TASK-642,
    /// `Wavelyne Tape Echo`'s memory, which keeps its own line and wraps these
    /// electronics round it ([`Self::encode`], [`Self::decode`]). ⚠ Not clamped to
    /// the bucket's own line, which such a caller never fills.
    pub fn set_clock(&mut self, delay_samples: f64, stages: usize) {
        self.stages = stages.clamp(64, MAX_BUCKET_STAGES);
        let delay = delay_samples.max(1.0);
        // ⛔ The clock the delay implies: `stages / 2f` seconds.
        #[allow(clippy::cast_precision_loss)]
        let clock_hz = self.stages as f64 * self.sample_rate / (2.0 * delay);
        let corner = (clock_hz / CLOCK_HEADROOM).clamp(800.0, self.sample_rate * 0.45);
        for filter in &mut self.input {
            filter.set_frequency(corner, self.sample_rate);
        }
        for filter in &mut self.output {
            filter.set_frequency(corner, self.sample_rate);
        }
        // ⚠ **More stages is darker on top of the clock.** Charge that does not
        // transfer is charge that stays behind, and it compounds.
        #[allow(clippy::cast_precision_loss)]
        let transfer = 20_000.0 * (1_024.0 / self.stages as f64).sqrt();
        self.loss.set_frequency(
            transfer.clamp(1_200.0, self.sample_rate * 0.45),
            self.sample_rate,
        );
    }

    /// How loud the clock's whine is, in decibels below full scale.
    pub fn set_whine_db(&mut self, whine_db: f64) {
        self.whine = crate::level::from_db(whine_db.min(0.0));
    }

    /// ⛔ **Whether the compander is in circuit.**
    ///
    /// ▶ **A real switch on a real panel, and it changes what the part IS.** A
    /// BBD's raw noise floor is unusable, so every shipping part had a compander
    /// around it — and the compander is what makes a BBD chorus breathe on
    /// transients. Switching it out gives the quieter, flatter, more digital
    /// sound of the line alone, which is exactly what somebody reaching for a
    /// clean chorus wants and exactly not what somebody chasing a Juno wants.
    pub fn set_companding(&mut self, companding: bool) {
        self.companding = companding;
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.line.reset();
        for filter in &mut self.input {
            filter.reset();
        }
        for filter in &mut self.output {
            filter.reset();
        }
        self.loss.reset();
        self.envelope = 0.0;
        self.clock_phase = 0.0;
    }

    /// ⛔ **One sample in, one delayed sample out.**
    ///
    /// ⚠ `delay_samples` is read fresh every sample, because a BBD's delay
    /// moves by moving its clock — see the type's note. A caller that wants the
    /// warble calls [`Self::set_delay`] once per block for the bandwidth and
    /// passes the modulated position here per sample.
    pub fn process(&mut self, input: f64, delay_samples: f64) -> f64 {
        self.process_taps(input, &[(delay_samples, 1.0)])
    }

    /// ⛔⛔ **One sample in, and SEVERAL taps off the same line out** — each
    /// `(delay_samples, gain)`, summed.
    ///
    /// ▶ **CRD15.** A multi-head bucket echo is one line with several taps,
    /// and `Wavelyne Tape Echo` used to call [`Self::process`] once per head — which WROTE
    /// the line once per head, advancing it three times a sample: the "100 ms"
    /// echo came back at a third of that. Here the line is written once and
    /// read at every tap. ⚠ The loss, the whine, the reconstruction filters and
    /// the compander's expansion are linear in what they are handed (or ride
    /// one shared envelope), so they run once on the sum. The first tap is the
    /// one the clock is set for — its delay is what the whine is pitched from.
    pub fn process_taps(&mut self, input: f64, taps: &[(f64, f64)]) -> f64 {
        let signal = self.encode(input);
        self.line.write(signal);

        let max_delay = self.line.max_delay();
        let delay = taps
            .first()
            .map_or(1.0, |(delay, _)| delay.clamp(1.0, max_delay));
        let mut heard = 0.0;
        for (tap, gain) in taps {
            heard += self.line.read(tap.clamp(1.0, max_delay)) * gain;
        }
        self.decode(heard, delay)
    }

    /// ⛔⛔ **The record half of [`Self::process_taps`]**: the compander in and
    /// the anti-alias filters — what a caller holding its own memory writes
    /// (TASK-642: `Wavelyne Tape Echo`'s bucket styles). ⚠ The same code
    /// `process_taps` runs, not a copy of it.
    pub fn encode(&mut self, input: f64) -> f64 {
        // ⛔ **The compander, in.** One detector for both halves, or the
        // expansion does not undo the compression and the device is a
        // compressor with a delay in it.
        let level = input.abs();
        self.envelope = if level > self.envelope {
            level
        } else {
            self.envelope_coefficient
                .mul_add(self.envelope - level, level)
        };
        let compressed = if self.companding && self.envelope > 1e-6 {
            input / self.envelope.sqrt().max(1e-3)
        } else {
            input
        };

        let mut signal = compressed;
        for filter in &mut self.input {
            signal = filter.process(signal);
        }
        signal
    }

    /// ⛔⛔ **The playback half of [`Self::process_taps`]**: the transfer loss,
    /// the clock's whine (pitched from `delay`, the first tap's), the
    /// reconstruction filters and the compander out, on what the taps summed to.
    pub fn decode(&mut self, heard: f64, delay: f64) -> f64 {
        let delay = delay.max(1.0);
        let mut out = self.loss.process(heard);

        // ⚠ The clock's own whine, injected before the reconstruction filter so
        // that filter attenuates it — which is what actually happens.
        //
        // ⛔ **And only while something is going through.** A real part whines
        // whether or not it is fed; a plugin that whines on a silent track is
        // one a producer removes, and `silence_in_silence_out` — the gate that
        // catches a device making noise out of nothing — would fail on it.
        // Found exactly that way.
        if self.whine > 0.0 && self.envelope > 1e-6 {
            #[allow(clippy::cast_precision_loss)]
            let clock_hz = self.stages as f64 * self.sample_rate / (2.0 * delay);
            self.clock_phase = (self.clock_phase + clock_hz / self.sample_rate).fract();
            out += self.whine * (core::f64::consts::TAU * self.clock_phase).sin();
        }

        for filter in &mut self.output {
            out = filter.process(out);
        }

        // ⛔ **The compander, out.** The same envelope, undone.
        if self.companding && self.envelope > 1e-6 {
            out *= self.envelope.sqrt().max(1e-3);
        }
        out
    }
}

/// ⛔ **A Schroeder all-pass**, the diffusion stage in every reverb and echo.
///
/// ⚠ **Flat magnitude, scrambled phase.** That is what makes it a diffuser
/// rather than a comb: adding one does not change the tone, it changes how the
/// energy is spread in time. A "diffusion" control that changed the frequency
/// response would be a filter with the wrong name on it.
#[derive(Clone, Debug)]
pub struct AllPass {
    /// The line.
    line: DelayLine,
    /// The delay, in samples.
    delay: f64,
    /// ⚠ The same delay when it is a whole number of samples — see
    /// [`AllPass::process`].
    whole: Option<usize>,
    /// The coefficient, `-1.0 ..= 1.0`.
    gain: f64,
}

impl AllPass {
    /// An all-pass of `delay` samples and coefficient `gain`.
    #[must_use]
    pub fn new(delay: f64, gain: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let capacity = (delay.max(1.0) as usize) + 8;
        let delay = delay.max(0.0);
        Self {
            line: DelayLine::new(capacity),
            delay,
            whole: Self::whole_of(delay),
            // ⚠ Clamped strictly inside the unit circle: at exactly 1.0 the
            // structure is marginally stable and rings for ever.
            gain: gain.clamp(-0.98, 0.98),
        }
    }

    /// Move the delay. ⚠ Clamped to what the line can hold.
    pub fn set_delay(&mut self, delay: f64) {
        self.delay = delay.clamp(0.0, self.line.max_delay());
        self.whole = Self::whole_of(self.delay);
    }

    /// Move the coefficient.
    pub fn set_gain(&mut self, gain: f64) {
        self.gain = gain.clamp(-0.98, 0.98);
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.line.reset();
    }

    /// One sample through.
    ///
    /// ⚠ **A whole-sample delay skips the Lagrange kernel** — every one of
    /// `Wavelyne Delay`'s diffusers, and the reverbs' at 48 kHz. See
    /// [`DelayLine::read_whole`], which answers what [`DelayLine::read`] would
    /// have to the bit.
    pub fn process(&mut self, input: f64) -> f64 {
        let delayed = match self.whole {
            Some(whole) => self.line.read_whole(whole),
            None => self.line.read(self.delay),
        };
        let stored = self.gain.mul_add(delayed, input);
        self.line.write(stored);
        self.gain.mul_add(-stored, delayed)
    }

    /// The delay as a whole number of samples, if it is one.
    fn whole_of(delay: f64) -> Option<usize> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = delay as usize;
        (delay.fract() == 0.0).then_some(whole)
    }
}

/// A comb filter with a damped feedback path — one line of a reverb network.
#[derive(Clone, Debug)]
pub struct DampedComb {
    /// The line.
    line: DelayLine,
    /// The delay, in samples.
    delay: f64,
    /// The feedback.
    feedback: f64,
    /// The damping pole.
    damping: crate::filter::OnePole,
}

impl DampedComb {
    /// A comb of `delay` samples, feeding back `feedback`, damped at
    /// `damping_hz`.
    #[must_use]
    pub fn new(delay: f64, feedback: f64, damping_hz: f64, sample_rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let capacity = (delay.max(1.0) as usize) + 8;
        Self {
            line: DelayLine::new(capacity),
            delay: delay.max(0.0),
            feedback: feedback.clamp(-0.999, 0.999),
            damping: crate::filter::OnePole::new(damping_hz, sample_rate),
        }
    }

    /// Move the feedback.
    pub fn set_feedback(&mut self, feedback: f64) {
        self.feedback = feedback.clamp(-0.999, 0.999);
    }

    /// ⛔ **Move the delay, keeping the line** — `Wavelyne Stutter`'s tuned lane tunes its combs
    /// to a chord (TASK-652). ⚠ Clamped to the line it was built with, which never grows.
    pub fn set_delay(&mut self, delay: f64) {
        self.delay = delay.clamp(0.0, self.line.max_delay());
    }

    /// Move the damping corner.
    pub fn set_damping(&mut self, damping_hz: f64, sample_rate: f64) {
        self.damping.set_frequency(damping_hz, sample_rate);
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.line.reset();
        self.damping.reset();
    }

    /// One sample through; the output is the delayed signal.
    pub fn process(&mut self, input: f64) -> f64 {
        let delayed = self.line.read(self.delay);
        let damped = self.damping.process(delayed);
        self.line.write(self.feedback.mul_add(damped, input));
        delayed
    }
}

/// ⛔ **A fixed-width 32-point windowed-sinc read of a slice** — and nothing
/// in the product plays through it any more.
///
/// ⚠ **Test-only in practice.** Every sampler reads through
/// [`crate::sample::read_scaled`], which stretches its kernel by the read rate;
/// this one does not, so a fast read folds. It stays because the sampler's
/// alias gate needs the UNSCALED head to show the scaling is what buys the
/// figure — `the_same_head_without_the_scaling_lets_the_fold_straight_through`.
///
/// ⚠ It reads a **slice**, not a ring, and asking past either end answers
/// silence rather than wrapping onto the other end of the sample.
#[must_use]
pub fn sinc_read(source: &[f32], position: f64) -> f64 {
    const HALF: i64 = 16;
    if source.is_empty() {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let whole = position.floor() as i64;
    let fraction = position - position.floor();
    let mut sum = 0.0;
    for tap in -HALF..HALF {
        let index = whole + tap;
        if index < 0 {
            continue;
        }
        #[allow(clippy::cast_sign_loss)]
        let index = index as usize;
        let Some(sample) = source.get(index) else {
            continue;
        };
        #[allow(clippy::cast_precision_loss)]
        let x = tap as f64 - fraction;
        sum += f64::from(*sample) * sinc(x) * kaiser(x, f64::from(HALF as i32));
    }
    sum
}

/// `sin(πx)/(πx)`.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        (core::f64::consts::PI * x).sin() / (core::f64::consts::PI * x)
    }
}

/// The Kaiser shape both windowed-sinc heads are built on.
///
/// ⚠ **Kaiser, not Blackman, and the difference is 25 dB.** A Blackman window
/// over the same 32 taps measured −97.2 dB of interpolation error — close
/// enough to look right and short of what a through-zero null needs. β = 12
/// puts it past −120 dB.
///
/// ⚠ **The window is NOT a table the compiler folds**, whatever this said
/// before: it is evaluated per tap, a Bessel series each, on every read.
/// Only its denominator is a constant — [`WINDOW_NORM`].
const SINC_BETA: f64 = 12.0;

/// ⛔ **The window's denominator, `I₀(β)`, solved once.**
///
/// ⚠ It used to be solved per TAP — a whole Bessel series thrown away
/// thirty-two times a read. Evaluated here by the same [`bessel_i0`] the
/// numerator uses, at compile time, so it is the value the per-tap call
/// produced, to the bit.
const WINDOW_NORM: f64 = bessel_i0(SINC_BETA);

/// A Kaiser window of half-width `half`, centred at zero.
fn kaiser(x: f64, half: f64) -> f64 {
    if x.abs() >= half {
        return 0.0;
    }
    let position = x / half;
    let inside = 1.0 - position * position;
    if inside <= 0.0 {
        return 0.0;
    }
    bessel_i0(SINC_BETA * inside.sqrt()) / WINDOW_NORM
}

/// The modified Bessel function of the first kind, order zero.
///
/// ⚠ `const` so [`WINDOW_NORM`] can be solved by this very function; a `while`
/// rather than a `for` because that is what a `const fn` may loop with. ⚠ Its
/// stopping threshold is `1e-16`, and `crate::sample`'s copy stops at `1e-17`
/// — see the note on that module's `sinc`.
const fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half = x * 0.5;
    let mut k = 1;
    while k < 64 {
        let step = k as f64;
        term *= (half / step) * (half / step);
        sum += term;
        if term < sum * 1e-16 {
            break;
        }
        k += 1;
    }
    sum
}

#[cfg(test)]
mod tests {

    /// A bucket line prepared at the gate rate.
    fn bucket(sample_rate: f64) -> Bucket {
        Bucket::new(1 << 16, sample_rate)
    }

    #[test]
    fn a_bucket_line_gets_darker_as_it_gets_longer() {
        // ⛔⛔ **THE THING THAT MAKES IT A BBD.** The clock sets the delay, the
        // clock has to be filtered out, so a long delay is a dark delay. A
        // model that kept its bandwidth at 400 ms would be a digital delay with
        // a noise floor painted on.
        let brightness = |delay_ms: f64| -> f64 {
            let mut line = bucket(RATE);
            let delay = delay_ms / 1_000.0 * RATE;
            line.set_delay(delay, 1_024);
            let frames = 1 << 14;
            let out: Vec<f64> = (0..frames)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = core::f64::consts::TAU * 6_000.0 * n as f64 / RATE;
                    line.process(0.5 * phase.sin(), delay)
                })
                .collect();
            let mut peak = 0.0_f64;
            for sample in &out[frames / 2..] {
                peak = peak.max(sample.abs());
            }
            peak
        };
        let short = brightness(20.0);
        let long = brightness(400.0);
        assert!(
            long < short * 0.5,
            "6 kHz came through at {short:.4} at 20 ms and {long:.4} at 400 ms"
        );
    }

    #[test]
    fn a_bucket_line_delays_by_what_it_was_asked_for() {
        // ⚠ The model is a model, but the delay is the delay: a producer sets
        // 250 ms and hears the repeat a quarter of a second later.
        let mut line = bucket(RATE);
        let delay = 0.05 * RATE;
        line.set_delay(delay, 1_024);
        let frames = 8_192;
        let out: Vec<f64> = (0..frames)
            .map(|n| line.process(if n == 64 { 1.0 } else { 0.0 }, delay))
            .collect();
        let (peak, _) = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .expect("something came out");
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let expected = 64 + delay as usize;
        assert!(
            peak.abs_diff(expected) < 64,
            "a 50 ms delay peaked at {peak} where {expected} was asked for"
        );
    }

    #[test]
    fn the_clock_whine_stays_where_it_was_set() {
        // ⛔ § 2's acceptance for `Wavelyne Tape Echo`: **the clock whine at least 70 dB
        // down**. ⚠ It is injected before the reconstruction filter, which is
        // where it happens in the part — so the filter attenuates it further,
        // and this asserts the floor rather than an exact level.
        let mut line = bucket(RATE);
        let delay = 0.02 * RATE;
        line.set_delay(delay, 1_024);
        line.set_whine_db(-80.0);
        let frames = 1 << 14;
        let mut peak = 0.0_f64;
        for _ in 0..frames {
            peak = peak.max(line.process(0.0, delay).abs());
        }
        let db = 20.0 * peak.max(1e-30).log10();
        assert!(db < -70.0, "the whine reached {db:.1} dBFS on silence");
    }
    use super::*;

    const RATE: f64 = 48_000.0;

    /// ⛔ TASK-679F: a line holds what it was asked for and the read kernels' reach — never a
    /// power of two rounded up (a line asked for 37 MB held 67) — and every read, across many
    /// wraps, is the same bits a line a power of two long gives. ⚠ From two samples back: nearer,
    /// the Lagrange kernel's newer taps and the Hermite's nearest point lie past the newest
    /// sample, on the slot about to be written — the oldest the line holds, on a line of any
    /// length.
    #[test]
    fn a_line_holds_what_it_was_asked_for_and_reads_the_same_bits_across_its_wrap() {
        let asked = 1_000;
        let mut exact = DelayLine::new(asked);
        assert_eq!(exact.len(), asked + MARGIN, "what it holds");
        // ⚠ Where a power of two costs at most an eighth more it is kept: the mask's reads.
        assert_eq!(DelayLine::new(1_900).len(), 2_048, "a cheap rounding kept");
        let mut ring = DelayLine::new(2_048 - MARGIN);
        assert!(
            ring.len().is_power_of_two(),
            "the reference wraps by its mask"
        );
        for n in 0..10_000_u32 {
            let x = (f64::from(n) * 0.137).sin() + f64::from(n % 7) * 0.01;
            exact.write(x);
            ring.write(x);
            if n % 97 == 0 {
                for delay in [2.0, 2.5, 37.25, 500.0, 997.75, 1_000.0] {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let whole = delay as usize;
                    assert_eq!(
                        exact.read_integer(whole).to_bits(),
                        ring.read_integer(whole).to_bits()
                    );
                    assert_eq!(
                        exact.read(delay).to_bits(),
                        ring.read(delay).to_bits(),
                        "{n} {delay}"
                    );
                    assert_eq!(
                        exact.read_hermite(delay).to_bits(),
                        ring.read_hermite(delay).to_bits(),
                        "{n} {delay}"
                    );
                    assert_eq!(
                        exact.read_sinc(delay).to_bits(),
                        ring.read_sinc(delay).to_bits(),
                        "{n} {delay}"
                    );
                }
            }
        }
    }

    #[test]
    fn an_integer_delay_is_exact() {
        let mut line = DelayLine::new(64);
        for n in 0..64 {
            line.write(f64::from(n));
        }
        assert!((line.read_integer(0) - 63.0).abs() < 1e-12);
        assert!((line.read_integer(10) - 53.0).abs() < 1e-12);
        assert!((line.read(0.0) - 63.0).abs() < 1e-9);
        assert!((line.read(10.0) - 53.0).abs() < 1e-9);
    }

    #[test]
    fn a_fractional_delay_lands_between_its_neighbours() {
        let mut line = DelayLine::new(64);
        for n in 0..64 {
            line.write(f64::from(n));
        }
        let half = line.read(10.5);
        assert!((half - 52.5).abs() < 1e-6, "{half}");
    }

    #[test]
    fn a_delay_past_the_end_is_clamped_rather_than_wrapping_into_the_future() {
        // ⚠ An unclamped ring read answers material from before the write head,
        // which is a burst of the wrong audio at full level.
        let mut line = DelayLine::new(16);
        for n in 0..16 {
            line.write(f64::from(n));
        }
        let clamped = line.read(1_000.0);
        let at_max = line.read(line.max_delay());
        assert!((clamped - at_max).abs() < 1e-9);
    }

    /// The worst fractional-delay error at `freq_hz`, over the whole fractional
    /// range, in decibels relative to full scale.
    fn interpolation_error_db(freq_hz: f64, sinc_head: bool) -> f64 {
        let mut worst = 0.0_f64;
        for step in 0..64 {
            let fraction = f64::from(step) / 64.0;
            let mut line = DelayLine::new(256);
            for n in 0..4_096 {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * freq_hz * n as f64 / RATE;
                line.write(phase.sin());
                if n > 128 {
                    let delay = 32.0 + fraction;
                    let read = if sinc_head {
                        line.read_sinc(delay)
                    } else {
                        line.read(delay)
                    };
                    #[allow(clippy::cast_precision_loss)]
                    let expected =
                        (core::f64::consts::TAU * freq_hz * (n as f64 - delay) / RATE).sin();
                    worst = worst.max((read - expected).abs());
                }
            }
        }
        20.0 * worst.log10()
    }

    #[test]
    fn the_lagrange_head_is_about_forty_five_decibels_and_says_so() {
        // ⛔ **The honest number.** The build spec's `Wavelyne Flanger` row asks for
        // −100 dB at 8 kHz; a six-tap Lagrange kernel gives about −45, and no
        // six-tap kernel gives more. Written down as a measurement rather than
        // left as a claim nothing checks — `read_sinc` is the head for the
        // devices that need the other 55 dB.
        let error = interpolation_error_db(8_000.0, false);
        assert!(
            (-55.0..-35.0).contains(&error),
            "the Lagrange head measured {error:.1} dBFS, not the -45 the docs claim"
        );
        // ⚠ And it IS good enough lower down, which is why it is the default.
        let low = interpolation_error_db(1_000.0, false);
        assert!(low < -85.0, "at 1 kHz it measured {low:.1} dBFS");
    }

    #[test]
    fn the_sinc_head_reaches_the_hundred_decibels_the_null_needs() {
        // ⛔ `Wavelyne Delay`'s moving read needs this. ⚠ `Wavelyne Flanger` does not run on it —
        // see the module header.
        let error = interpolation_error_db(8_000.0, true);
        assert!(error < -100.0, "the sinc head measured {error:.1} dBFS");
    }

    #[test]
    fn the_two_read_heads_agree_on_whole_samples() {
        // ⚠ Two read heads is two answers to one question, so they are made to
        // agree where both are exact.
        let mut line = DelayLine::new(256);
        for n in 0..256 {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 700.0 * n as f64 / RATE;
            line.write(phase.sin());
        }
        for delay in [16.0, 32.0, 64.0, 100.0] {
            let lagrange = line.read(delay);
            let sinc = line.read_sinc(delay);
            assert!(
                (lagrange - sinc).abs() < 1e-9,
                "at {delay}: {lagrange} vs {sinc}"
            );
        }
    }

    /// ⛔⛔ TASK-424: **the kept kernel reads what the solved one reads, to the
    /// bit** — a held delay (the weights kept), a gliding one (solved every
    /// read), one kernel shared by two lines at the same fraction, whole
    /// samples, both clamps, and a line too short for the sinc head.
    #[test]
    fn a_kept_sinc_read_is_the_solved_one_to_the_bit() {
        let mut lines = [DelayLine::new(4_096), DelayLine::new(4_096)];
        let mut kernel = SincKernel::new();
        let mut seed = 0x2545_f491_u32;
        for n in 0..12_000_u32 {
            for (at, line) in lines.iter_mut().enumerate() {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = f64::from(seed) / f64::from(u32::MAX) - 0.5;
                #[allow(clippy::cast_precision_loss)]
                let tone =
                    (core::f64::consts::TAU * 1_234.5 * f64::from(n) / RATE + at as f64).sin();
                line.write(0.6 * tone + 0.2 * noise);
            }
            // A held read for a while, then a glide, then held again, then the
            // ends of the line.
            let delay = match n {
                0..3_000 => 375.257,
                3_000..6_000 => 375.257 + f64::from(n - 3_000) * 0.013_7,
                6_000..9_000 => 16.0,
                9_000..10_000 => 3.25,
                10_000..11_000 => 1.0e9,
                _ => f64::from(n % 97) + 0.5,
            };
            for line in &lines {
                let solved = line.read_sinc(delay);
                let kept = line.read_sinc_kept(delay, &mut kernel);
                assert_eq!(
                    kept.to_bits(),
                    solved.to_bits(),
                    "frame {n}, delay {delay}: {kept} kept against {solved} solved"
                );
            }
        }
        let short = DelayLine::new(8);
        assert_eq!(
            short.read_sinc_kept(3.5, &mut kernel).to_bits(),
            short.read_sinc(3.5).to_bits()
        );
    }

    /// ⛔⛔ TASK-424: **the kept Lagrange read is `read`, to the bit** — a held
    /// length (the weights kept), a moving one (solved every read), whole
    /// samples, one kernel shared by two lines, and both clamps. ⚠ The lines
    /// are of different lengths, so a held delay one of them clamps and the
    /// other does not lands at two points: the kept point is the line's own
    /// (TASK-655).
    #[test]
    fn a_kept_lagrange_read_is_the_solved_one_to_the_bit() {
        let mut lines = [DelayLine::new(2_048), DelayLine::new(1_024)];
        let mut kernel = LagrangeKernel::new();
        let mut seed = 0x1234_5678_u32;
        for n in 0..9_000_u32 {
            for line in &mut lines {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                line.write(f64::from(seed) / f64::from(u32::MAX) - 0.5);
            }
            let delay = match n {
                0..2_000 => 1_187.375,
                2_000..4_000 => 600.25 + 3.0 * (f64::from(n) * 0.01).sin(),
                4_000..5_000 => 37.0,
                5_000..6_000 => -4.0,
                6_000..7_000 => 1.0e9,
                _ => f64::from(n % 211) * 0.37,
            };
            for line in &lines {
                let solved = line.read(delay);
                let kept = line.read_kept(delay, &mut kernel);
                assert_eq!(
                    kept.to_bits(),
                    solved.to_bits(),
                    "frame {n}, delay {delay}: {kept} kept against {solved} solved"
                );
            }
        }
    }

    /// ⛔ TASK-655: **the six-division weights are the thirty-division ones within rounding** —
    /// the old solve, written out here, against the new across the kernel's whole segment, and
    /// exactly one and zeros at a whole sample.
    #[test]
    fn six_divisions_are_the_thirty_within_rounding() {
        let thirty = |x: f64| -> [f64; 6] {
            let mut weights = [1.0; 6];
            for (i, weight) in weights.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let xi = i as f64;
                for j in 0..6 {
                    if j != i {
                        #[allow(clippy::cast_precision_loss)]
                        let xj = j as f64;
                        *weight *= (x - xj) / (xi - xj);
                    }
                }
            }
            weights
        };
        let mut worst = 0.0_f64;
        for step in 0..=100_000_u32 {
            let x = 2.0 + f64::from(step) / 100_000.0;
            for (new, old) in lagrange_weights(x).iter().zip(thirty(x)) {
                worst = worst.max((new - old).abs());
            }
        }
        assert!(worst < 1e-15, "the weights moved by {worst:e}");
        let whole = lagrange_weights(2.0);
        assert_eq!(whole[2], 1.0);
        assert!(whole.iter().enumerate().all(|(i, w)| i == 2 || *w == 0.0));
    }

    #[test]
    fn an_all_pass_is_flat() {
        // ⛔ The property that makes it a diffuser: it must not colour.
        let mut all_pass = AllPass::new(97.0, 0.7);
        let length = 16_384;
        let mut response = Vec::with_capacity(length);
        for n in 0..length {
            response.push(all_pass.process(if n == 0 { 1.0 } else { 0.0 }));
        }
        for probe in [100.0, 700.0, 2_500.0, 9_000.0, 17_000.0] {
            let omega = core::f64::consts::TAU * probe / RATE;
            let mut real = 0.0;
            let mut imag = 0.0;
            for (n, value) in response.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = omega * n as f64;
                real += value * phase.cos();
                imag -= value * phase.sin();
            }
            let db = 20.0 * real.hypot(imag).log10();
            assert!(db.abs() < 0.05, "all-pass at {probe} Hz was {db:.4} dB");
        }
    }

    #[test]
    fn an_all_pass_still_diffuses() {
        // ⚠ The control for the flatness check above: a pass-through is also
        // perfectly flat, and is not a diffuser.
        let mut all_pass = AllPass::new(97.0, 0.7);
        let mut energy_after_the_impulse = 0.0;
        for n in 0..4_096 {
            let out = all_pass.process(if n == 0 { 1.0 } else { 0.0 });
            if n > 0 {
                energy_after_the_impulse += out * out;
            }
        }
        assert!(
            energy_after_the_impulse > 0.4,
            "nothing was spread in time: {energy_after_the_impulse}"
        );
    }

    #[test]
    fn an_all_pass_coefficient_is_clamped_inside_the_unit_circle() {
        let mut all_pass = AllPass::new(32.0, 1.5);
        let mut peak = 0.0_f64;
        for n in 0..200_000 {
            peak = peak.max(all_pass.process(if n == 0 { 1.0 } else { 0.0 }).abs());
        }
        assert!(peak.is_finite() && peak < 100.0, "it rang away to {peak}");
    }

    #[test]
    fn a_damped_comb_loses_its_top_before_its_bottom() {
        let mut comb = DampedComb::new(200.0, 0.9, 2_000.0, RATE);
        let mut low_energy = 0.0;
        let mut high_energy = 0.0;
        let length = 24_000;
        let mut tail = Vec::with_capacity(length);
        for n in 0..length {
            tail.push(comb.process(if n == 0 { 1.0 } else { 0.0 }));
        }
        // Energy in the last quarter, at two probes.
        let late = &tail[length * 3 / 4..];
        for probe in [200.0, 8_000.0] {
            let omega = core::f64::consts::TAU * probe / RATE;
            let mut real = 0.0;
            let mut imag = 0.0;
            for (n, value) in late.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = omega * n as f64;
                real += value * phase.cos();
                imag -= value * phase.sin();
            }
            if probe < 1_000.0 {
                low_energy = real.hypot(imag);
            } else {
                high_energy = real.hypot(imag);
            }
        }
        assert!(
            high_energy < low_energy,
            "damping did nothing: low {low_energy}, high {high_energy}"
        );
    }

    #[test]
    fn a_sinc_read_of_an_integer_position_is_the_sample_itself() {
        let source: Vec<f32> = (0..128).map(|n| (n as f32 * 0.01).sin()).collect();
        for index in 40..80 {
            let read = sinc_read(&source, f64::from(index));
            assert!(
                (read - f64::from(source[index as usize])).abs() < 1e-6,
                "at {index}: {read} vs {}",
                source[index as usize]
            );
        }
    }

    #[test]
    fn a_sinc_read_past_either_end_is_silence_rather_than_a_wrap() {
        let source: Vec<f32> = vec![1.0; 64];
        assert!(sinc_read(&source, -100.0).abs() < 1e-9);
        assert!(sinc_read(&source, 1_000.0).abs() < 1e-9);
        assert_eq!(sinc_read(&[], 0.0), 0.0);
    }

    #[test]
    fn a_sinc_read_transposed_two_octaves_keeps_its_aliasing_under_the_floor() {
        // ⛔ `Wavelyne Sampler`'s realism gate: −96 dBFS on a 1 kHz sine at +24 semitones.
        let length = 200_000;
        let source: Vec<f32> = (0..length)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                (0.5 * phase.sin()) as f32
            })
            .collect();
        let rate = 4.0; // +24 semitones
        let taken = 32_768;
        let mut out = Vec::with_capacity(taken);
        for n in 0..taken {
            #[allow(clippy::cast_precision_loss)]
            let position = 64.0 + n as f64 * rate;
            out.push(sinc_read(&source, position));
        }
        let settled = &out[2_048..];
        let fundamental = magnitude_at(settled, 4_000.0);
        let mut worst = -300.0_f64;
        let mut probe = 500.0_f64;
        while probe < 20_000.0 {
            if (probe - 4_000.0).abs() > 100.0 {
                let level = 20.0 * (magnitude_at(settled, probe) / fundamental).log10();
                worst = worst.max(level);
            }
            probe += 500.0;
        }
        assert!(worst < -96.0, "worst alias at {worst:.1} dB");
    }

    /// The magnitude of `signal` at `freq_hz`.
    fn magnitude_at(signal: &[f64], freq_hz: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / RATE;
        let mut real = 0.0;
        let mut imag = 0.0;
        for (n, sample) in signal.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            real += sample * phase.cos();
            imag -= sample * phase.sin();
        }
        #[allow(clippy::cast_precision_loss)]
        let length = signal.len() as f64;
        2.0 * real.hypot(imag) / length
    }
}
