//! ⛔ **One oversampler for the whole product** — a cascade of polyphase
//! half-band stages, at 2×, 4×, 8× or 16×.
//!
//! ▶ **Why it is shared, and it is the reason AM-A1 comes before every device
//! batch.** Fifteen devices in this crate oversample. Fifteen independently
//! written half-band filters would have fifteen different stopbands, fifteen
//! different latencies — and the graph's delay compensation is only as honest as
//! the number each device *reports*, so fifteen different answers to "how late
//! am I" is a mix that never quite lines up and nobody can say why.
//!
//! ## The structure, and why a half-band is worth the special case
//!
//! A half-band filter's even-offset taps are **exactly zero** except the centre.
//! So interpolating by two costs one multiply-accumulate over half the taps for
//! the odd output samples, and the even ones are a *pure delay* — no arithmetic
//! at all. That is the whole polyphase trick, it is a factor of four against the
//! naive convolution, and it is why 16× is affordable inside `Wavelyne Clipper`.
//!
//! ⛔ **Nothing here allocates after construction.** The delay lines and the
//! working buffer are sized at `new` from `max_block`, and [`Oversampler::run`]
//! refuses a longer block rather than growing — a `Vec::resize` in `process` is
//! precisely what gate 1 of the suite counts.

use core::f64::consts::PI;

/// The oversampling factors a device may ask for.
///
/// ⚠ Powers of two only, because each stage is a 2× half-band. A 3× factor
/// would need a different filter family, and no device in the roster wants one.
pub const FACTORS: [usize; 5] = [1, 2, 4, 8, 16];

/// Taps per half-band branch, per stage.
///
/// ⛔ **The whole filter is `4·BRANCH_TAPS + 1` taps and its centre is at
/// `2·BRANCH_TAPS`**, because only the odd offsets from the centre are
/// non-zero. ⚠ Conflating the two — indexing the polyphase branches by
/// `BRANCH_TAPS/2` instead of by the centre — produces an oversampler that
/// still runs, still reports a latency, and is 6 % wrong on a round trip. It
/// was caught by the transparency test and by nothing else.
///
/// ⚠ **16 is chosen against the latency, not against the stopband.** A Kaiser
/// β of 9 over 65 taps clears the 90 dB any device asks for; going wider buys
/// margin nothing needs and costs samples every device downstream has to be
/// delayed by.
const BRANCH_TAPS: usize = 16;

/// The centre tap's index in the notional full filter — and the group delay of
/// one direction, in samples at the **high** rate.
const CENTRE: usize = BRANCH_TAPS * 2;

/// The Kaiser window's β. ⚠ 9.0 gives roughly 100 dB of stopband attenuation,
/// which leaves margin over the 90 dB any device asks for.
const KAISER_BETA: f64 = 9.0;

/// One 2× half-band stage: the odd-branch taps, and the delay lines.
#[derive(Clone, Debug)]
struct HalfBand {
    /// The odd-offset taps, centre outward.
    taps: Vec<f64>,
    /// Ring for the interpolator's input history.
    up_history: Vec<f64>,
    /// Ring for the decimator's odd-phase history.
    down_odd: Vec<f64>,
    /// Ring for the decimator's even-phase history.
    down_even: Vec<f64>,
    /// ⛔⛔ **The interpolator's write cursor — ITS OWN.**
    ///
    /// ▶ **CRD1: one cursor used to serve all three rings**, and that is a
    /// bug that only shows at the host's period. The interpolator advances it
    /// once per input sample and the decimator once per output sample, so each
    /// ring's writes skipped ahead by however far the other had moved it that
    /// block — and the history a stage read back was whatever an earlier block
    /// had left in the slots it jumped. It came out right only when a block
    /// filled the 128-slot ring exactly, which every test here did (512,
    /// 1 024) and WASAPI's 480- and 441-frame periods do not: every block
    /// boundary was a glitch in `Wavelyne Clipper`, `Wavelyne Tube Saturator`, `Wavelyne Drive`, `Wavelyne Wavefolder`, `Wavelyne Tape`,
    /// `Wavelyne Amp Head`, `Wavelyne Saturator`, `Wavelyne Program EQ`, `Wavelyne Filter`, a driven `Wavelyne Drum Sampler`, `Wavelyne Limiter`'s
    /// detector and the app's true-peak meter.
    /// `the_round_trip_does_not_depend_on_how_the_host_splits_the_blocks`.
    up_cursor: usize,
    /// The decimator's write cursor, for both of its rings — which ARE written
    /// in step, one slot each per output sample.
    down_cursor: usize,
}

impl HalfBand {
    /// A stage with `BRANCH_TAPS` odd taps.
    fn new() -> Self {
        Self {
            taps: half_band_taps(),
            // ⚠ The decimator reaches `CENTRE + BRANCH_TAPS` samples back, so
            // a ring of exactly `CENTRE` would read the sample it just wrote.
            up_history: vec![0.0; (CENTRE * 4).next_power_of_two()],
            down_odd: vec![0.0; (CENTRE * 4).next_power_of_two()],
            down_even: vec![0.0; (CENTRE * 4).next_power_of_two()],
            up_cursor: 0,
            down_cursor: 0,
        }
    }

    /// Empty the delay lines.
    fn reset(&mut self) {
        self.up_history.fill(0.0);
        self.down_odd.fill(0.0);
        self.down_even.fill(0.0);
        self.up_cursor = 0;
        self.down_cursor = 0;
    }

    /// The group delay of one direction, in samples at the **high** rate.
    const fn latency_high_rate() -> usize {
        CENTRE
    }
}

/// ⛔ **The half-band taps at odd offsets from the centre**, windowed.
///
/// The ideal half-band impulse response is `0.5·sinc((n−M)/2)`, whose
/// even-offset taps vanish because `sinc` is zero at every non-zero integer.
/// A Kaiser window trades transition width for stopband depth; the sum is
/// normalised so the DC gain is exactly one and a chain of stages does not
/// drift in level.
fn half_band_taps() -> Vec<f64> {
    let count = BRANCH_TAPS;
    #[allow(clippy::cast_precision_loss)]
    let half = count as f64;
    let mut taps = Vec::with_capacity(count);
    // Offsets 1, 3, 5, … from the centre, one side; the filter is symmetric.
    for index in 0..count {
        #[allow(clippy::cast_precision_loss)]
        let offset = 2.0f64.mul_add(index as f64, 1.0);
        let ideal = 0.5 * sinc(offset * 0.5);
        // The window position of this tap, in −1..1 across the whole filter.
        let position = offset / (2.0 * half);
        taps.push(ideal * kaiser(position, KAISER_BETA));
    }
    // ⚠ Normalise against the *whole* filter's DC gain: the centre tap of 0.5
    // plus twice the sum of one side. Skipping this leaves a fraction of a
    // decibel per stage, which at 16× is four stages of it.
    let dc = 2.0f64.mul_add(taps.iter().sum::<f64>(), 0.5);
    if dc.abs() > 1e-12 {
        for tap in &mut taps {
            *tap /= dc;
        }
    }
    taps
}

/// ⛔ **What the trip up to `factor` and back down does to a tone at `freq_hz`**, a gain — for a
/// device that draws the curve it applies (`Wavelyne Filter`, the M12–M14 probe).
///
/// ▶ Every stage's half-band is passed twice, once up and once down, and the stage running at
/// `2^(i+1)` times `sample_rate` hears the tone at its own rate: its zero-phase amplitude
/// `½ + 2·Σ tapₖ·cos((2k+1)ω)` squared, the stages multiplied. ⚠ The phase is left out: it is a
/// pure delay — the latency the device reports, which its dry path is delayed by to line up — so
/// what is left is the top-octave droop the round trip really has. ⚠ Off the audio thread: it
/// designs the taps it measures.
#[must_use]
pub fn round_trip_gain_at(factor: usize, freq_hz: f64, sample_rate: f64) -> f64 {
    let doublings = FACTORS
        .iter()
        .rev()
        .copied()
        .find(|candidate| *candidate <= factor.max(1))
        .unwrap_or(1)
        .trailing_zeros();
    if doublings == 0 {
        return 1.0;
    }
    let taps = half_band_taps();
    let mut gain = 1.0;
    for stage in 0..doublings {
        let high_rate = sample_rate * f64::from(1_u32 << (stage + 1));
        let omega = core::f64::consts::TAU * freq_hz / high_rate;
        let amplitude = taps.iter().enumerate().fold(0.5, |sum, (index, tap)| {
            #[allow(clippy::cast_precision_loss)]
            let offset = 2.0f64.mul_add(index as f64, 1.0);
            (2.0 * tap).mul_add((offset * omega).cos(), sum)
        });
        gain *= amplitude * amplitude;
    }
    gain
}

/// `sin(πx)/(πx)`, with the removable singularity removed.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// A Kaiser window at `position` in `-1.0 ..= 1.0`.
fn kaiser(position: f64, beta: f64) -> f64 {
    let inside = 1.0 - position * position;
    if inside <= 0.0 {
        return 0.0;
    }
    bessel_i0(beta * inside.sqrt()) / bessel_i0(beta)
}

/// The modified Bessel function of the first kind, order zero.
///
/// ⚠ The series converges in about twenty terms for the β this crate uses; the
/// loop stops when a term stops mattering rather than at a fixed count, so a
/// larger β would still be correct.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half = x * 0.5;
    for k in 1..64 {
        #[allow(clippy::cast_precision_loss)]
        let k = f64::from(k);
        term *= (half / k) * (half / k);
        sum += term;
        if term < sum * 1e-16 {
            break;
        }
    }
    sum
}

/// ⛔ **The oversampler a device holds**, at a fixed factor and a fixed maximum
/// block.
#[derive(Clone, Debug)]
pub struct Oversampler {
    /// 1, 2, 4, 8 or 16.
    factor: usize,
    /// One per doubling.
    stages: Vec<HalfBand>,
    /// The working buffer, `max_block · factor` long.
    scratch: Vec<f64>,
    /// The staging buffer a stage writes into.
    staging: Vec<f64>,
    /// ⛔ TASK-424: **one stage's history and input, laid end to end** — see
    /// [`interpolate`]. `max_block · factor + 2·CENTRE` long.
    line: Vec<f64>,
    /// ⚠ The decimator's even phase, laid out the same way.
    line_even: Vec<f64>,
    /// The largest block this instance will accept.
    max_block: usize,
}

/// Why a block could not be run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OversampleError {
    /// The block was longer than the one this instance was sized for.
    ///
    /// ⛔ **Refused rather than grown.** Growing would allocate on the audio
    /// thread, which is the one thing this crate may not do. A host that
    /// changes its block size calls [`Oversampler::new`] again, off-thread,
    /// which is what the device's `prepare` is for.
    #[error("a block of {got} frames in an oversampler sized for {max}")]
    BlockTooLong {
        /// What arrived.
        got: usize,
        /// What it was sized for.
        max: usize,
    },
}

impl Oversampler {
    /// An oversampler at `factor`, able to take blocks up to `max_block`.
    ///
    /// ⚠ A factor that is not in [`FACTORS`] is rounded **down** to one that
    /// is. Rounding up would silently cost a producer twice the CPU they asked
    /// for.
    #[must_use]
    pub fn new(factor: usize, max_block: usize) -> Self {
        let factor = FACTORS
            .iter()
            .rev()
            .copied()
            .find(|candidate| *candidate <= factor.max(1))
            .unwrap_or(1);
        let doublings = factor.trailing_zeros() as usize;
        Self {
            factor,
            stages: (0..doublings).map(|_| HalfBand::new()).collect(),
            scratch: vec![0.0; max_block * factor],
            staging: vec![0.0; max_block * factor],
            line: vec![0.0; max_block * factor + 2 * CENTRE],
            line_even: vec![0.0; max_block * factor + 2 * CENTRE],
            max_block,
        }
    }

    /// The factor actually in use.
    #[must_use]
    pub const fn factor(&self) -> usize {
        self.factor
    }

    /// ⛔ **The round-trip latency, in samples at the base rate.**
    ///
    /// ⚠ **This is the number the device reports to the graph** and § 4's gate
    /// measures it against an impulse. Each stage contributes its group delay
    /// twice — once going up, once coming down — and a stage running at 4× only
    /// costs a quarter of a base sample per tap.
    #[must_use]
    pub fn latency_samples(&self) -> f64 {
        2.0 * Self::kernel_latency_at(self.factor)
    }

    /// ⛔ **How late the stream `kernel` is handed is**, in samples at the base
    /// rate — the way UP only, half of [`Self::latency_samples`].
    ///
    /// ▶ For a device that reads the stream inside `kernel` — `Wavelyne Saturator` lines the
    /// level it measures there up with its dry path by this — and for a voice
    /// made at the high rate, which only comes DOWN (`Wavelyne FM Percussion`): the way
    /// down is as long as the way up.
    #[must_use]
    pub fn kernel_latency_samples(&self) -> f64 {
        Self::kernel_latency_at(self.factor)
    }

    /// ⚠ [`Self::kernel_latency_samples`] for an oversampler at `factor`,
    /// without building one — so a device can report the latency of a factor
    /// it has not prepared yet, and nothing allocates to answer a question.
    #[must_use]
    pub fn kernel_latency_at(factor: usize) -> f64 {
        let doublings = FACTORS
            .iter()
            .rev()
            .copied()
            .find(|candidate| *candidate <= factor.max(1))
            .unwrap_or(1)
            .trailing_zeros();
        let mut latency = 0.0;
        for index in 0..doublings {
            // Stage `index` runs at `2^(index+1)` times the base rate.
            let rate_multiple = f64::from(1_u32 << (index + 1));
            #[allow(clippy::cast_precision_loss)]
            let per_direction = HalfBand::latency_high_rate() as f64;
            latency += per_direction / rate_multiple;
        }
        latency
    }

    /// Empty every stage. For a transport stop, not a parameter move.
    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.scratch.fill(0.0);
        self.staging.fill(0.0);
    }

    /// ⛔ **Up, through `kernel`, and back down** — in place.
    ///
    /// `kernel` is handed the oversampled block and must process it in place.
    /// At a factor of one it is handed the caller's own block and nothing is
    /// filtered, which is the honest zero-cost path rather than a 1× filter
    /// that colours the signal for nothing.
    ///
    /// # Errors
    ///
    /// [`OversampleError::BlockTooLong`] if `block` is longer than the
    /// `max_block` it was built with. See that variant for why this is a
    /// refusal.
    pub fn run<F>(&mut self, block: &mut [f64], mut kernel: F) -> Result<(), OversampleError>
    where
        F: FnMut(&mut [f64]),
    {
        if block.len() > self.max_block {
            return Err(OversampleError::BlockTooLong {
                got: block.len(),
                max: self.max_block,
            });
        }
        if self.factor == 1 {
            kernel(block);
            return Ok(());
        }

        let length = self.up(block)?;
        kernel(&mut self.scratch[..length]);
        self.down(block);
        Ok(())
    }

    /// ⛔ **The way up only** — `block` interpolated into this oversampler's own buffer, which
    /// [`Self::high`] then lends out; answers the high-rate length. ⚠ For a device whose two
    /// lanes must be worked TOGETHER at the high rate (a linked detector, a mid/side band:
    /// TASK-625's `Wavelyne Multiband`), which one [`Self::run`] per lane cannot do: up each
    /// lane, work both, then [`Self::down`] each. [`Self::run`] is exactly these three.
    ///
    /// # Errors
    ///
    /// [`OversampleError::BlockTooLong`], as [`Self::run`].
    pub fn up(&mut self, block: &[f64]) -> Result<usize, OversampleError> {
        if block.len() > self.max_block {
            return Err(OversampleError::BlockTooLong {
                got: block.len(),
                max: self.max_block,
            });
        }
        Ok(self.interpolate_all(block))
    }

    /// The high-rate stream [`Self::up`] left, `length` samples of it, to be worked in place.
    pub fn high(&mut self, length: usize) -> &mut [f64] {
        let length = length.min(self.scratch.len());
        &mut self.scratch[..length]
    }

    /// ⛔ **The way down only** — the high-rate stream decimated back into `block`, which must
    /// be the block [`Self::up`] was handed (its length is what is read).
    pub fn down(&mut self, block: &mut [f64]) {
        let frames = block.len().min(self.max_block);
        let mut length = frames * self.factor;
        for stage in self.stages.iter_mut().rev() {
            decimate(
                stage,
                &self.scratch[..length],
                &mut self.staging[..length / 2],
                &mut self.line,
                &mut self.line_even,
            );
            length /= 2;
            self.scratch[..length].copy_from_slice(&self.staging[..length]);
        }
        block[..frames].copy_from_slice(&self.scratch[..frames]);
    }

    /// Every stage's interpolator over `block`, leaving the oversampled
    /// stream in `scratch`; answers its length. ⚠ The caller has checked the
    /// block against `max_block`.
    fn interpolate_all(&mut self, block: &[f64]) -> usize {
        let mut length = block.len();
        self.scratch[..length].copy_from_slice(block);
        for stage in &mut self.stages {
            interpolate(
                stage,
                &self.scratch[..length],
                &mut self.staging[..length * 2],
                &mut self.line,
            );
            length *= 2;
            self.scratch[..length].copy_from_slice(&self.staging[..length]);
        }
        length
    }
}

/// How many outputs [`interpolate`] and [`decimate`] work out side by side.
const ABREAST: usize = 4;

/// The samples a group of [`ABREAST`] outputs reads on one side of the centre.
const WINDOW: usize = ABREAST + BRANCH_TAPS - 1;

/// ⛔⛔ **One 2× interpolation. `output` is exactly twice `input`** — and,
/// since TASK-424, **the same bits a little over twice as fast.**
///
/// ▶ Each odd output is a 16-term sum, and each term waits for the one before
/// it: the stage was bound by the adder's latency, one output at a time, with
/// a masked ring index on every read. Three such stages each way are what an
/// 8× saturator spent most of its 120–160 µs a block on (TASK-424's profile).
/// ⚠ **Now the ring's last samples and the block are laid end to end in
/// `line`**, so the reads are plain offsets, and **four outputs are summed
/// side by side** — four independent chains the core runs at once. ⛔ Each
/// output's sum is still taken in the same order, term by term, from the same
/// products (`tap · (near + far)`), so every bit is what it was
/// (`the_interleaved_stages_are_the_ring_stages_to_the_bit`). The ring is
/// written as before, so the next block, a reset and a latency read see
/// exactly the state they always did.
fn interpolate(stage: &mut HalfBand, input: &[f64], output: &mut [f64], line: &mut [f64]) {
    let mask = stage.up_history.len() - 1;
    let cursor = stage.up_cursor;
    let frames = input.len();
    // ⚠ The far tap reaches `CENTRE − 1` samples behind the newest.
    let back = CENTRE - 1;
    let half = CENTRE / 2;
    for (at, slot) in line[..back].iter_mut().enumerate() {
        *slot = stage.up_history[(cursor + mask + 1 - back + at) & mask];
    }
    line[back..back + frames].copy_from_slice(input);
    let taps = &stage.taps;
    let mut index = 0;
    while index + ABREAST <= frames {
        // ⛔ The group's two windows, fixed in size (the Saturator's budget, 2026-11-15): lane
        // `l`'s near tap `t` is `line[newest + 1 + t − half]`, `near[l + t]`; its far tap
        // `line[newest − half − t]`, `far[l + BRANCH_TAPS − 1 − t]`. Read through arrays whose
        // length the compiler knows, nothing in the loop is bounds-checked and the compiler is
        // free to pack the lanes: a round trip at 8× in under half the time it took (48 of
        // them a tick, the Saturator's six bands' corners: 810 µs a block to 370, the P-cores).
        // ⚠ Each lane's sum is still taken tap by tap, in order, from the same products: the
        // same bits (`the_interleaved_stages_are_the_ring_stages_to_the_bit`).
        let base = back + index;
        let (Some((near, _)), Some((far, _)), Some((taps, _))) = (
            line[base + 1 - half..].split_first_chunk::<WINDOW>(),
            line[base + 1 - half - BRANCH_TAPS..].split_first_chunk::<WINDOW>(),
            taps.split_first_chunk::<BRANCH_TAPS>(),
        ) else {
            break;
        };
        let mut odd = [0.0_f64; ABREAST];
        for (tap_index, tap) in taps.iter().enumerate() {
            for (lane, sum) in odd.iter_mut().enumerate() {
                *sum += tap * (near[lane + tap_index] + far[lane + BRANCH_TAPS - 1 - tap_index]);
            }
        }
        for (lane, sum) in odd.iter().enumerate() {
            let newest = back + index + lane;
            output[(index + lane) * 2] = line[newest - half];
            output[(index + lane) * 2 + 1] = 2.0 * sum;
        }
        index += ABREAST;
    }
    while index < frames {
        let newest = back + index;
        let mut odd = 0.0;
        for (tap_index, tap) in taps.iter().enumerate() {
            let near = line[newest + 1 + tap_index - half];
            let far = line[newest - half - tap_index];
            odd += tap * (near + far);
        }
        output[index * 2] = line[newest - half];
        output[index * 2 + 1] = 2.0 * odd;
        index += 1;
    }
    for (at, sample) in input.iter().enumerate() {
        stage.up_history[(cursor + at) & mask] = *sample;
    }
    stage.up_cursor = (cursor + frames) & mask;
}

/// ⛔ **One 2× decimation. `output` is exactly half `input`** — laid end to
/// end and summed four abreast as [`interpolate`] is, the same bits.
fn decimate(
    stage: &mut HalfBand,
    input: &[f64],
    output: &mut [f64],
    line: &mut [f64],
    line_even: &mut [f64],
) {
    let mask = stage.down_odd.len() - 1;
    let cursor = stage.down_cursor;
    let frames = output.len();
    let half = CENTRE / 2;
    // ⚠ The odd phase's far tap reaches `CENTRE` behind the newest; the even
    // phase is read only at the centre.
    let back = CENTRE;
    for (at, slot) in line[..back].iter_mut().enumerate() {
        *slot = stage.down_odd[(cursor + mask + 1 - back + at) & mask];
    }
    for (at, slot) in line_even[..half].iter_mut().enumerate() {
        *slot = stage.down_even[(cursor + mask + 1 - half + at) & mask];
    }
    for index in 0..frames {
        line_even[half + index] = input[index * 2];
        line[back + index] = input[index * 2 + 1];
    }
    let taps = &stage.taps;
    let mut index = 0;
    while index + ABREAST <= frames {
        // ⛔ Fixed windows, as [`interpolate`]'s: lane `l`'s near tap `t` is
        // `line[newest + t − half]`, `near[l + t]`; its far tap `line[newest − half − 1 − t]`,
        // `far[l + BRANCH_TAPS − 1 − t]`. The same sums in the same order: the same bits.
        let base = back + index;
        let (Some((near, _)), Some((far, _)), Some((taps, _))) = (
            line[base - half..].split_first_chunk::<WINDOW>(),
            line[base - half - BRANCH_TAPS..].split_first_chunk::<WINDOW>(),
            taps.split_first_chunk::<BRANCH_TAPS>(),
        ) else {
            break;
        };
        let mut filtered = [0.0_f64; ABREAST];
        for (tap_index, tap) in taps.iter().enumerate() {
            for (lane, sum) in filtered.iter_mut().enumerate() {
                *sum += tap * (near[lane + tap_index] + far[lane + BRANCH_TAPS - 1 - tap_index]);
            }
        }
        for (lane, sum) in filtered.iter().enumerate() {
            let delayed = line_even[index + lane];
            // ⚠ A multiply and an add, not `mul_add` (a call into the C runtime on baseline
            // x86-64, every output of every stage; TASK-655). Halving is exact, so the one
            // rounding left is the add's: the same bits as the fused form.
            output[index + lane] = 0.5 * delayed + *sum;
        }
        index += ABREAST;
    }
    while index < frames {
        let newest = back + index;
        let mut filtered = 0.0;
        for (tap_index, tap) in taps.iter().enumerate() {
            let near = line[newest + tap_index - half];
            let far = line[newest - half - 1 - tap_index];
            filtered += tap * (near + far);
        }
        output[index] = 0.5 * line_even[index] + filtered;
        index += 1;
    }
    for index in 0..frames {
        stage.down_even[(cursor + index) & mask] = input[index * 2];
        stage.down_odd[(cursor + index) & mask] = input[index * 2 + 1];
    }
    stage.down_cursor = (cursor + frames) & mask;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::to_db;

    const RATE: f64 = 48_000.0;

    /// The ring interpolator as it was before TASK-424 — the reference.
    fn interpolate_ring(stage: &mut HalfBand, input: &[f64], output: &mut [f64]) {
        let mask = stage.up_history.len() - 1;
        for (index, sample) in input.iter().enumerate() {
            let cursor = stage.up_cursor;
            stage.up_history[cursor] = *sample;
            let half = CENTRE / 2;
            let delayed = stage.up_history[(cursor + mask + 1 - half) & mask];
            let mut odd = 0.0;
            for (tap_index, tap) in stage.taps.iter().enumerate() {
                let near = stage.up_history[(cursor + mask + 1 - half + 1 + tap_index) & mask];
                let far = stage.up_history[(cursor + mask + 1 - half - tap_index) & mask];
                odd += tap * (near + far);
            }
            output[index * 2] = delayed;
            output[index * 2 + 1] = 2.0 * odd;
            stage.up_cursor = (cursor + 1) & mask;
        }
    }

    /// The ring decimator as it was before TASK-424 — the reference.
    fn decimate_ring(stage: &mut HalfBand, input: &[f64], output: &mut [f64]) {
        let mask = stage.down_odd.len() - 1;
        for (index, slot) in output.iter_mut().enumerate() {
            let cursor = stage.down_cursor;
            let even = input[index * 2];
            let odd = input[index * 2 + 1];
            stage.down_even[cursor] = even;
            stage.down_odd[cursor] = odd;
            let half = CENTRE / 2;
            let delayed = stage.down_even[(cursor + mask + 1 - half) & mask];
            let mut filtered = 0.0;
            for (tap_index, tap) in stage.taps.iter().enumerate() {
                let near = stage.down_odd[(cursor + mask + 1 - half + tap_index) & mask];
                let far = stage.down_odd[(cursor + mask + 1 - half - 1 - tap_index) & mask];
                filtered += tap * (near + far);
            }
            *slot = 0.5 * delayed + filtered;
            stage.down_cursor = (cursor + 1) & mask;
        }
    }

    /// ⛔⛔ TASK-424: **the stages laid end to end and summed four abreast give
    /// the ring stages' bits** — every factor, every block length a host or a
    /// loop wrap hands over (one frame to the whole block, and past the ring's
    /// 128), a kernel that shapes in between, then a reset, and the rings and
    /// cursors left as the old code left them.
    #[test]
    fn the_interleaved_stages_are_the_ring_stages_to_the_bit() {
        let mut seed = 0x9E37_79B9_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            f64::from(seed) / f64::from(u32::MAX) - 0.5
        };
        let shape = |over: &mut [f64]| {
            for sample in over.iter_mut() {
                *sample = (1.7 * *sample).tanh();
            }
        };
        for factor in [2, 4, 8, 16] {
            let mut fast = Oversampler::new(factor, 512);
            let mut stages: Vec<HalfBand> = (0..factor.trailing_zeros())
                .map(|_| HalfBand::new())
                .collect();
            let mut scratch = vec![0.0; 512 * factor];
            let mut staging = vec![0.0; 512 * factor];
            for (round, frames) in [
                1_usize, 3, 4, 5, 7, 64, 127, 128, 129, 300, 441, 480, 512, 2,
            ]
            .into_iter()
            .enumerate()
            {
                if round == 9 {
                    fast.reset();
                    for stage in &mut stages {
                        stage.reset();
                    }
                }
                let block: Vec<f64> = (0..frames).map(|_| next()).collect();
                let mut fast_out = block.clone();
                fast.run(&mut fast_out, shape).expect("sized for 512");
                // The reference: `run`, step for step, on the ring stages.
                let mut length = frames;
                scratch[..length].copy_from_slice(&block);
                for stage in &mut stages {
                    interpolate_ring(stage, &scratch[..length], &mut staging[..length * 2]);
                    length *= 2;
                    scratch[..length].copy_from_slice(&staging[..length]);
                }
                shape(&mut scratch[..length]);
                for stage in stages.iter_mut().rev() {
                    decimate_ring(stage, &scratch[..length], &mut staging[..length / 2]);
                    length /= 2;
                    scratch[..length].copy_from_slice(&staging[..length]);
                }
                for (at, (got, want)) in fast_out.iter().zip(&scratch[..frames]).enumerate() {
                    assert_eq!(
                        got.to_bits(),
                        want.to_bits(),
                        "{factor}x, round {round} ({frames} frames), sample {at}: {got} against {want}"
                    );
                }
                for (got, want) in fast.stages.iter().zip(&stages) {
                    assert_eq!(got.up_cursor, want.up_cursor);
                    assert_eq!(got.down_cursor, want.down_cursor);
                    assert_eq!(got.up_history, want.up_history);
                    assert_eq!(got.down_odd, want.down_odd);
                    assert_eq!(got.down_even, want.down_even);
                }
            }
        }
    }

    #[test]
    fn a_factor_of_one_is_a_pass_through_rather_than_a_filter() {
        let mut oversampler = Oversampler::new(1, 64);
        let mut block: Vec<f64> = (0..64).map(|n| f64::from(n) * 0.01).collect();
        let original = block.clone();
        oversampler.run(&mut block, |_| {}).expect("64 into 64");
        assert_eq!(block, original);
        assert_eq!(oversampler.latency_samples(), 0.0);
    }

    #[test]
    fn a_block_longer_than_it_was_sized_for_is_refused_not_grown() {
        // ⛔ Gate 1's shape: growing here would allocate on the audio thread.
        let mut oversampler = Oversampler::new(4, 64);
        let mut block = vec![0.0; 65];
        assert_eq!(
            oversampler.run(&mut block, |_| {}),
            Err(OversampleError::BlockTooLong { got: 65, max: 64 })
        );
    }

    #[test]
    fn a_factor_that_is_not_a_power_of_two_rounds_down() {
        // ⚠ Down, not up: rounding up spends a producer's CPU without asking.
        assert_eq!(Oversampler::new(3, 16).factor(), 2);
        assert_eq!(Oversampler::new(0, 16).factor(), 1);
        assert_eq!(Oversampler::new(99, 16).factor(), 16);
    }

    #[test]
    fn a_transparent_kernel_gives_back_the_signal_it_was_given() {
        // ⚠ Up and straight back down must be a delay and a level, nothing else.
        for factor in [2, 4, 8] {
            let mut oversampler = Oversampler::new(factor, 512);
            let latency = oversampler.latency_samples().round() as usize;
            let length = 4_096;
            let mut input = Vec::with_capacity(length);
            for n in 0..length {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                input.push(0.5 * phase.sin());
            }
            let mut output = input.clone();
            for chunk in output.chunks_mut(512) {
                oversampler.run(chunk, |_| {}).expect("sized for 512");
            }
            // Compare the settled middle, aligned by the reported latency.
            let start = 1_024;
            let mut error = 0.0_f64;
            for n in start..(length - latency - 8) {
                error = error.max((output[n + latency] - input[n]).abs());
            }
            assert!(
                error < 0.01,
                "{factor}x round trip was not transparent: peak error {error}"
            );
        }
    }

    #[test]
    fn the_round_trip_gain_it_answers_is_the_one_it_has() {
        // ⛔ `round_trip_gain_at` against a tone sent up and straight back down: flat through
        // the band, and the top octave's droop where it really is (`Wavelyne Filter` draws it).
        for factor in [1, 2, 4] {
            for target in [1_000.0, 12_000.0, 18_000.0, 20_000.0, 21_500.0] {
                // ⚠ A whole number of cycles in the window, so nothing leaks into the bin.
                let bin = RATE / 8_192.0;
                let freq: f64 = (target / bin).round() * bin;
                let mut oversampler = Oversampler::new(factor, 512);
                let length = 16_384;
                let mut signal: Vec<f64> = (0..length)
                    .map(|n| {
                        #[allow(clippy::cast_precision_loss)]
                        let phase = core::f64::consts::TAU * freq * n as f64 / RATE;
                        0.5 * phase.sin()
                    })
                    .collect();
                for chunk in signal.chunks_mut(512) {
                    oversampler.run(chunk, |_| {}).expect("sized for 512");
                }
                let measured = goertzel(&signal[8_192..], freq, RATE) / 0.5;
                let answered = round_trip_gain_at(factor, freq, RATE);
                assert!(
                    (to_db(measured) - to_db(answered)).abs() < 0.02,
                    "{factor}x at {freq:.0} Hz: measured {:.3} dB, answered {:.3} dB",
                    to_db(measured),
                    to_db(answered)
                );
            }
        }
        // ⚠ And it is not flat everywhere: the half-band's edge is in the top octave.
        assert!(to_db(round_trip_gain_at(4, 22_000.0, RATE)) < -0.5);
    }

    #[test]
    fn the_round_trip_does_not_depend_on_how_the_host_splits_the_blocks() {
        // ⛔⛔ **CRD1 — THE HOST'S OWN PERIOD WAS THE ONE THAT BROKE IT.**
        //
        // ▶ WASAPI shared mode hands out 480 frames at 48 kHz and 441 at
        // 44.1 kHz. One write cursor served the interpolator's ring AND both
        // decimator rings, so each ring's writes skipped ahead by the other's
        // every block, and the history a stage read was whatever an earlier
        // block had left there — a glitch at every block boundary unless the
        // block length happened to fill the 128-slot ring exactly. Every test
        // here ran at 512 or 1 024, which is precisely where it hid.
        let length = 6_000;
        let input: Vec<f64> = (0..length)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                0.4 * (core::f64::consts::TAU * 1_000.0 * at).sin()
                    + 0.2 * (core::f64::consts::TAU * 7_300.0 * at).sin()
            })
            .collect();
        for factor in [2, 4, 8, 16] {
            let reference = {
                let mut oversampler = Oversampler::new(factor, 512);
                let mut out = input.clone();
                for chunk in out.chunks_mut(1) {
                    oversampler.run(chunk, |_| {}).expect("sized for 512");
                }
                out
            };
            for block in [480_usize, 441, 512, 64] {
                let mut oversampler = Oversampler::new(factor, 512);
                let mut out = input.clone();
                for chunk in out.chunks_mut(block) {
                    oversampler.run(chunk, |_| {}).expect("sized for 512");
                }
                let worst = out
                    .iter()
                    .zip(&reference)
                    .fold(0.0_f64, |worst, (a, b)| worst.max((a - b).abs()));
                assert!(
                    worst < 1e-12,
                    "{factor}x in {block}-frame blocks differed from one frame at a time by {worst:e}"
                );
            }
        }
    }

    #[test]
    fn the_kernel_hears_the_signal_late_by_the_kernel_latency() {
        // ⚠ `Wavelyne Saturator` delays the level it measures inside the kernel by exactly
        // this figure, so it is measured rather than trusted — and at the
        // host's own period. (Until TASK-411 it was `Wavelyne Limiter`'s detector, read
        // through an `upsample` that went with it.)
        let input: Vec<f64> = (0..4_800)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                0.5 * (core::f64::consts::TAU * 900.0 * at).sin()
            })
            .collect();
        for factor in [2, 4, 8] {
            let mut oversampler = Oversampler::new(factor, 480);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let late = oversampler.kernel_latency_samples().round() as usize;
            assert!(
                (Oversampler::kernel_latency_at(factor) - oversampler.kernel_latency_samples())
                    .abs()
                    < 1e-12
            );
            let mut on_the_beat = Vec::with_capacity(input.len());
            for chunk in input.chunks(480) {
                let mut block = chunk.to_vec();
                oversampler
                    .run(&mut block, |over| {
                        on_the_beat.extend(over.iter().step_by(factor).copied());
                    })
                    .expect("sized for 480");
            }
            let worst = (late..input.len())
                .map(|n| (on_the_beat[n] - input[n - late]).abs())
                .fold(0.0_f64, f64::max);
            assert!(
                worst < 1e-12,
                "{factor}x: the kernel did not hear the input {late} samples late: {worst:e}"
            );
        }
    }

    #[test]
    fn the_reported_latency_is_the_measured_latency() {
        // ⛔ Gate 2's shape at the primitive level. The graph's compensation is
        // only as honest as this number, so it is measured rather than trusted.
        for factor in [2, 4, 8, 16] {
            let mut oversampler = Oversampler::new(factor, 1_024);
            let reported = oversampler.latency_samples();
            let mut block = vec![0.0; 1_024];
            block[0] = 1.0;
            oversampler.run(&mut block, |_| {}).expect("sized for 1024");
            let (peak_index, _) = block
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .expect("a non-empty block");
            #[allow(clippy::cast_precision_loss)]
            let measured = peak_index as f64;
            assert!(
                (measured - reported).abs() <= 1.0,
                "{factor}x reports {reported} and measures {measured}"
            );
        }
    }

    /// The tone both alias tests drive.
    ///
    /// ⛔ **5 kHz, and the choice is load-bearing.** At 1 kHz into 48 kHz the
    /// sample rate is an EVEN multiple of the fundamental, so every folded odd
    /// harmonic lands exactly on another odd harmonic and an alias test finds
    /// nothing however broken the filter is. The test would have been green
    /// against no oversampling at all. At 5 kHz the folds land at 3, 7, 13, 17
    /// and 23 kHz, none of which is a harmonic of 5 kHz.
    const ALIAS_TONE_HZ: f64 = 5_000.0;

    /// The worst non-harmonic component in `signal`, relative to the
    /// fundamental, in decibels.
    fn worst_alias_db(signal: &[f64]) -> f64 {
        let fundamental = goertzel(signal, ALIAS_TONE_HZ, RATE);
        let mut worst = -300.0_f64;
        let mut probe = 500.0_f64;
        while probe < 20_000.0 {
            let harmonic = probe / ALIAS_TONE_HZ;
            let is_harmonic = (harmonic - harmonic.round()).abs() < 1e-6;
            if !is_harmonic {
                worst = worst.max(to_db(goertzel(signal, probe, RATE) / fundamental));
            }
            probe += 500.0;
        }
        worst
    }

    /// A tone, clipped through `kernel` at `factor`, and its worst alias.
    fn clipped_alias_db(factor: usize, kernel: impl FnMut(&mut [f64])) -> f64 {
        let length = 32_768;
        let mut block = Vec::with_capacity(length);
        for n in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * ALIAS_TONE_HZ * n as f64 / RATE;
            block.push(4.0 * phase.sin());
        }
        let mut oversampler = Oversampler::new(factor, 1_024);
        let mut kernel = kernel;
        for chunk in block.chunks_mut(1_024) {
            oversampler.run(chunk, &mut kernel).expect("sized for 1024");
        }
        worst_alias_db(&block[8_192..])
    }

    #[test]
    fn oversampling_alone_buys_about_forty_decibels_and_not_ninety() {
        // ⛔ **The honest limit of oversampling on its own, measured rather
        // than assumed.** A point-sampled hard clip of a 12 dB overdriven sine
        // generates harmonics that never stop, and the ones near a multiple of
        // the oversampled rate fold *inside the oversampled domain* — where no
        // decimation filter can reach them, because by then they are at 3 kHz.
        //
        // ⚠ Raising BRANCH_TAPS from 16 to 32 and β from 9 to 10.5 moved this
        // figure by 0.0 dB, which is what says the residue is the clipper's and
        // not the filter's. `Wavelyne Clipper` clears 90 dB by pairing this with
        // `shaper::Shaper`; see the test below.
        let naive = clipped_alias_db(16, |over| {
            for sample in over.iter_mut() {
                *sample = sample.clamp(-1.0, 1.0);
            }
        });
        let none = clipped_alias_db(1, |over| {
            for sample in over.iter_mut() {
                *sample = sample.clamp(-1.0, 1.0);
            }
        });
        assert!(
            naive < none - 30.0,
            "16x bought only {:.1} dB (16x {naive:.1}, 1x {none:.1})",
            none - naive
        );
    }

    #[test]
    fn oversampling_with_antiderivative_shaping_clears_ninety_decibels() {
        // ⛔ `Wavelyne Clipper`'s realism gate, against the two primitives that together
        // have to deliver it: aliasing at least 90 dB below the fundamental
        // with a sine driven 12 dB into a hard clip.
        let mut shaper = crate::shaper::Shaper::new(crate::shaper::Curve::HardClip);
        let worst = clipped_alias_db(16, move |over| {
            for sample in over.iter_mut() {
                *sample = shaper.process(*sample);
            }
        });
        assert!(
            worst < -90.0,
            "worst alias sat at {worst:.1} dB below the fundamental"
        );
    }

    #[test]
    fn the_half_band_rejects_its_image_by_ninety_decibels() {
        // ⚠ The oversampler's OWN figure, separated from the clipper's. A
        // 12 kHz tone upsampled to 96 kHz must leave nothing at its image.
        let mut oversampler = Oversampler::new(2, 4_096);
        let mut captured = Vec::new();
        let mut block: Vec<f64> = (0..4_096)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 12_000.0 * n as f64 / RATE;
                0.5 * phase.sin()
            })
            .collect();
        // Two passes so the delay lines are full before the one that is read.
        for _ in 0..2 {
            captured.clear();
            oversampler
                .run(&mut block, |over| captured.extend_from_slice(over))
                .expect("sized for 4096");
        }
        // ⚠ The image is at `RATE − f`, not at `2·RATE − f`. Zero-stuffing
        // makes the 48 kHz-periodic spectrum visible in a 96 kHz domain, so the
        // replica that lands inside the new Nyquist band is at 36 kHz. Probing
        // 84 kHz measures the tone itself and reads 0 dB however good the
        // filter is — a test that cannot fail.
        let high_rate = RATE * 2.0;
        let tone = goertzel(&captured, 12_000.0, high_rate);
        let image = goertzel(&captured, RATE - 12_000.0, high_rate);
        let rejection = to_db(image / tone);
        assert!(rejection < -90.0, "image rejection was {rejection:.1} dB");
    }

    #[test]
    fn without_oversampling_the_same_clipper_aliases_badly() {
        // ⚠ The control. Without it the test above would pass against an
        // oversampler that did nothing at all — gate 1's "an absence check
        // passes trivially against a device that does nothing", one layer down.
        let length = 32_768;
        let mut block = Vec::with_capacity(length);
        for n in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * ALIAS_TONE_HZ * n as f64 / RATE;
            block.push((4.0 * phase.sin()).clamp(-1.0, 1.0));
        }
        let worst = worst_alias_db(&block[8_192..]);
        assert!(
            worst > -90.0,
            "the unoversampled control did not alias: {worst:.1} dB"
        );
    }

    /// The magnitude of `signal` at `freq_hz`, by direct evaluation.
    fn goertzel(signal: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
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
