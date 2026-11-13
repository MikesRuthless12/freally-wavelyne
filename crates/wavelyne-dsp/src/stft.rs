//! ⛔ **The short-time Fourier transform** — analysis, a change, and resynthesis,
//! written once.
//!
//! ▶ **Three devices need the same machine.** `Wavelyne Transient Split` scores each bin and routes
//! it to one of two streams; `Wavelyne Resynth` finds peaks and tracks them; the analyser
//! draws what is there. All three need the same four things: a window, a hop, a
//! transform, and an overlap-add that puts the pieces back together without a
//! seam. Written three times it would be three different answers to "what is the
//! level at 1 kHz", which a producer finds by putting two of them on a track.
//!
//! ## ⛔ COLA, and why the window is applied twice
//!
//! ▶ An overlap-add resynthesis only reconstructs the input if the windows sum
//! to a constant — the *constant overlap-add* condition. A Hann window at 75 %
//! overlap sums to `4·(hop/N) = 1.5`, so the sum is flat and the reconstruction
//! is exact once that constant is divided out.
//!
//! ⛔ **But the window has to be applied on the way OUT as well as in.** Without
//! it, a change made to the spectrum shows up as a discontinuity at every frame
//! boundary — the analysis window tapered the edges and the synthesis has to
//! taper them again, or the seams are audible as a buzz at the hop rate. The
//! square of a Hann at 75 % overlap sums to `3·(hop/N)`, which is the constant
//! this module divides by.
//!
//! ## ⚠ Latency is a whole window, and it is declared
//!
//! A frame cannot be analysed until it has arrived, so a device built on this is
//! late by one window. That is real latency, it is not optional, and every device
//! here declares it — see [`Stft::latency_samples`].

use crate::complex::Complex;
use crate::fft;

/// ⛔ **The default frame length.**
///
/// ⚠ **1024, and it is a compromise both ways.** Longer resolves frequency
/// better and time worse: at 4096 a snare's transient is smeared across 85 ms,
/// which is exactly what a transient splitter must not do. Shorter cannot tell
/// two partials a semitone apart at the bottom of a bass. § 2 asks `Wavelyne Transient Split` for
/// 1024 and `Wavelyne Noise Reduction` for 4096 — **so the frame is a constructor argument**, and
/// this is only what [`Stft::new`] picks.
pub const FRAME: usize = 1024;

/// ⛔ **How far the window moves between frames**, at the default length.
///
/// ⚠ `FRAME / 4` — 75 % overlap. § 2 asks for 256 at 1024, which is this, and
/// for 1024 at 4096, which is also a quarter. [`Stft::with_frame`] keeps the
/// ratio.
pub const HOP: usize = FRAME / 4;

/// How many bins a real transform of [`FRAME`] samples has.
pub const BINS: usize = FRAME / 2 + 1;

/// ⛔ **The Hann window**, computed once.
///
/// ⚠ **Periodic, not symmetric.** `cos(2πn/N)` rather than `cos(2πn/(N−1))`: the
/// periodic form is the one that satisfies the overlap-add condition exactly,
/// and the symmetric one misses it by a part in `N` — which is a slow ripple at
/// the hop rate that nobody can find by looking at a spectrum.
fn hann(index: usize, frame: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let travel = index as f64 / frame as f64;
    0.5 * (1.0 - (core::f64::consts::TAU * travel).cos())
}

/// ⛔ **One channel's short-time Fourier transform**, with overlap-add.
///
/// ⚠ **Every buffer is allocated at construction.** `process` runs on the audio
/// thread and allocates nothing.
#[derive(Clone, Debug)]
pub struct Stft {
    /// The window, computed once.
    window: Vec<f64>,
    /// ⛔ **The last [`FRAME`] samples, as a ring.**
    ///
    /// ⚠ **A ring of a whole FRAME, not a buffer of one HOP.** The first version
    /// wrote arrivals at `0..HOP` and read the frame from a different cursor
    /// entirely — two index spaces that happen to be the same size some of the
    /// time, and a reconstruction that differed from its input by 0.73.
    input: Vec<f64>,
    /// How many samples have arrived since the last frame was taken.
    filled: usize,
    /// The frame being analysed.
    ///
    /// ⚠ Complex rather than two real slices, because [`crate::fft::transform`]
    /// takes it that way — and one representation is one fewer place for the
    /// real and imaginary halves to get out of step.
    spectrum: Vec<Complex>,
    /// What overlap-add has accumulated, ready to leave.
    output: Vec<f64>,
    /// ⛔ **One cursor for both rings**, because they are the same ring in two
    /// halves: the slot being written is the slot being read, and the frame is
    /// laid down starting at the oldest sample, which is the one after it.
    cursor: usize,
    /// ⛔ **How long this transform's frame is.**
    ///
    /// ▶ **A field, not the module's constant.** § 2 asks different devices for
    /// different lengths — 1024 where a transient must not smear, 4096 where a
    /// noise floor has to be resolved to a few hertz — and a transform that
    /// could only be one length meant every device that wanted the other one
    /// shipped with a note explaining why it was wrong.
    frame: usize,
    /// How far the window moves between frames. ⚠ Always a quarter of `frame`.
    hop: usize,
    /// ⛔ `frame − 1`, the wrap of both rings as a mask. ⚠ Exact because
    /// [`Stft::with_frame`] only ever builds a power of two.
    wrap: usize,
    /// ⛔ The normalisation the window's square demands — see the module note.
    scale: f64,
}

impl Default for Stft {
    fn default() -> Self {
        Self::new()
    }
}

impl Stft {
    /// ⛔ A transform with everything allocated, at [`FRAME`]. Off the audio
    /// thread.
    #[must_use]
    pub fn new() -> Self {
        Self::with_frame(FRAME)
    }

    /// ⛔ **A transform of `frame` samples**, hopping a quarter of it.
    ///
    /// ⚠ `frame` is rounded up to a power of two and held at or above 64 —
    /// [`crate::fft::transform`] is radix-2, and a length it cannot factor
    /// would be a silent wrong answer rather than a failure.
    #[must_use]
    pub fn with_frame(frame: usize) -> Self {
        let frame = frame.max(64).next_power_of_two();
        let hop = frame / 4;
        let window: Vec<f64> = (0..frame).map(|index| hann(index, frame)).collect();
        // ⛔ **The sum of the window's SQUARE across the overlaps.** Applying the
        // window twice — once on analysis, once on synthesis — is what keeps a
        // modified spectrum from buzzing at the hop rate, and this is the
        // constant that undoes it.
        let mut overlap = 0.0;
        let mut at = 0;
        while at < frame {
            overlap += window[at] * window[at];
            at += hop;
        }
        Self {
            window,
            input: vec![0.0; frame],
            filled: 0,
            spectrum: vec![Complex::ZERO; frame],
            output: vec![0.0; frame],
            cursor: 0,
            scale: 1.0 / overlap.max(1e-12),
            frame,
            hop,
            wrap: frame - 1,
        }
    }

    /// ⛔ **How late this makes a device**, in samples. One whole frame.
    #[must_use]
    pub const fn latency_samples(&self) -> usize {
        self.frame
    }

    /// How many bins below and including Nyquist it has.
    #[must_use]
    pub const fn bins(&self) -> usize {
        self.frame / 2 + 1
    }

    /// Empty every buffer.
    pub fn reset(&mut self) {
        self.input.fill(0.0);
        self.output.fill(0.0);
        self.spectrum.fill(Complex::ZERO);
        self.filled = 0;
        self.cursor = 0;
    }

    /// ⛔ **One sample in, one delayed and modified sample out.**
    ///
    /// `change` is handed the frame's whole spectrum, called once per hop.
    /// ⚠ It runs on the audio thread and must not allocate.
    ///
    /// ⚠ The bins above Nyquist are the conjugate mirror of those below it; a
    /// caller that changes only the first [`BINS`] and leaves the mirror alone
    /// gets a complex output. [`Self::mirror`] fixes that up and every caller
    /// here uses it.
    pub fn process<F: FnMut(&mut [Complex])>(&mut self, sample: f64, change: &mut F) -> f64 {
        let (out, due) = self.push(sample);
        if due {
            self.run_frame(change);
        }
        out
    }

    /// ⛔ **One sample in, one out — and whether a frame is due now** — the first
    /// half of [`Self::process`], for a caller that changes two channels'
    /// frames together (`Wavelyne EQ`'s linear phase and spectral bands, whose
    /// mid/side and linked detection read both at once — TASK-621).
    ///
    /// ⚠ When it answers `true`, call [`Self::analysed`], change the spectrum,
    /// then [`Self::resynthesise`] — before the next `push`. The sample handed
    /// back was read before the frame, exactly as `process` reads it, so the
    /// split is the same arithmetic in the same order.
    pub fn push(&mut self, sample: f64) -> (f64, bool) {
        // ⚠ **In, out, advance, then maybe a frame** — in that order. The slot
        // being read is the one being overwritten, and it has to be emptied
        // before the next frame adds to it.
        self.input[self.cursor] = sample;
        let out = self.output[self.cursor] * self.scale;
        self.output[self.cursor] = 0.0;
        self.cursor = (self.cursor + 1) & self.wrap;

        self.filled += 1;
        let due = self.filled >= self.hop;
        if due {
            self.filled = 0;
        }
        (out, due)
    }

    /// ⛔ **The frame due now, windowed and transformed** — see [`Self::push`].
    /// The whole frame's spectrum, `frame` bins long.
    pub fn analysed(&mut self) -> &mut [Complex] {
        // ⚠ **The oldest sample is at `cursor`**, because the cursor has just
        // moved past the newest one. So the window runs forward from there and
        // wraps, and the frame it produces is laid back down in the same
        // places — which puts its first sample where the next `process` will
        // read it, and makes the latency one whole frame.
        let frame = self.frame;
        for index in 0..frame {
            let from = (self.cursor + index) & self.wrap;
            self.spectrum[index] = Complex::new(self.input[from] * self.window[index], 0.0);
        }
        fft::transform(&mut self.spectrum[..frame]);
        &mut self.spectrum[..frame]
    }

    /// ⛔ **The changed spectrum back to time, added in** — see [`Self::push`].
    pub fn resynthesise(&mut self) {
        let frame = self.frame;
        inverse(&mut self.spectrum[..frame]);
        for index in 0..frame {
            let into = (self.cursor + index) & self.wrap;
            self.output[into] += self.spectrum[index].re * self.window[index];
        }
    }

    /// ⛔ **Analyse, change, resynthesise and add one frame in.**
    fn run_frame<F: FnMut(&mut [Complex])>(&mut self, change: &mut F) {
        change(self.analysed());
        self.resynthesise();
    }

    /// ⛔⛔ **A shorter frame inside the buffers already allocated** — TASK-621,
    /// `Wavelyne EQ`'s linear-phase Resolution, which a producer changes while
    /// it plays. ▶ Built [`Self::with_frame`] at the longest it may need, a
    /// transform is set to any power of two up to that without allocating:
    /// the window is recomputed into its own buffer (one `cos` a sample, once)
    /// and every buffer is emptied, so it starts as a fresh one of that length.
    /// ⚠ A frame longer than it was built for is refused (`false`), the
    /// transform unchanged.
    pub fn set_frame(&mut self, frame: usize) -> bool {
        let frame = frame.max(64).next_power_of_two();
        if frame > self.window.len() {
            return false;
        }
        let hop = frame / 4;
        for (index, slot) in self.window.iter_mut().enumerate() {
            *slot = if index < frame {
                hann(index, frame)
            } else {
                0.0
            };
        }
        let mut overlap = 0.0;
        let mut at = 0;
        while at < frame {
            overlap += self.window[at] * self.window[at];
            at += hop;
        }
        self.frame = frame;
        self.hop = hop;
        self.wrap = frame - 1;
        self.scale = 1.0 / overlap.max(1e-12);
        self.reset();
        true
    }

    /// The frame it runs now.
    #[must_use]
    pub const fn frame(&self) -> usize {
        self.frame
    }

    /// How far the window moves between frames.
    #[must_use]
    pub const fn hop(&self) -> usize {
        self.hop
    }

    /// ⛔ **Make the top half the conjugate mirror of the bottom.**
    ///
    /// ⚠ A real signal's spectrum is conjugate-symmetric. A caller that changes
    /// only the bins below Nyquist and inverse-transforms gets a signal with an
    /// imaginary part — which shows up as a quiet copy of the change, delayed
    /// and inverted. One line, and every caller needs it.
    pub fn mirror(spectrum: &mut [Complex]) {
        // ⚠ The mirror takes its length from the slice, so it is right for any
        // frame a caller chose — and so, now, is the Nyquist line.
        //
        // ⛔⛔ **It used to read `FRAME / 2`**, which is Nyquist only for a
        // 1 024-point frame: at `Wavelyne Noise Reduction`'s and `Wavelyne Harmony`'s 4 096 it zeroed the
        // imaginary part of bin 512 — a real bin at 6 kHz, in the middle of
        // the band — and left the true Nyquist bin at 2 048 complex, and on a
        // frame under 1 024 it indexed off the end and panicked on the audio
        // thread.
        let frame = spectrum.len();
        for index in 1..frame / 2 {
            spectrum[frame - index] = Complex::new(spectrum[index].re, -spectrum[index].im);
        }
        if let Some(dc) = spectrum.first_mut() {
            dc.im = 0.0;
        }
        if let Some(nyquist) = spectrum.get_mut(frame / 2) {
            nyquist.im = 0.0;
        }
    }
}

/// ⛔ **The inverse transform, from the forward one.**
///
/// ▶ **`ifft(x) = conj(fft(conj(x)))/N`**, which is three lines and no second
/// implementation. `fft::transform` is the only butterfly in the crate; a
/// separate inverse would be a second place for a sign to be wrong, and a wrong
/// sign in an inverse transform is a signal that is time-reversed inside every
/// frame — which sounds almost right.
fn inverse(spectrum: &mut [Complex]) {
    for bin in spectrum.iter_mut() {
        bin.im = -bin.im;
    }
    fft::transform(spectrum);
    #[allow(clippy::cast_precision_loss)]
    let scale = 1.0 / spectrum.len().max(1) as f64;
    for bin in spectrum.iter_mut() {
        bin.re *= scale;
        bin.im *= -scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn a_transform_that_changes_nothing_reconstructs_its_input() {
        // ⛔⛔ **THE PROPERTY EVERYTHING ELSE RESTS ON.** If an unmodified round
        // trip is not the input, every device built on this is applying a
        // colouration nobody asked for — and one that only shows on the seams,
        // which is the hardest kind to find.
        let frames = 1 << 14;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 437.0 * n as f64 / RATE;
                0.5 * phase.sin()
            })
            .collect();
        let mut stft = Stft::new();
        let mut nothing = |_: &mut [Complex]| {};
        let out: Vec<f64> = input
            .iter()
            .map(|sample| stft.process(*sample, &mut nothing))
            .collect();

        // ⚠ Delayed by one frame, and the first frame is the buffer filling.
        let delay = Stft::new().latency_samples();
        let mut worst = 0.0_f64;
        for index in (delay + FRAME)..frames {
            worst = worst.max((out[index] - input[index - delay]).abs());
        }
        assert!(
            worst < 1e-9,
            "an unmodified round trip differed by {worst:.3e}"
        );
    }

    #[test]
    fn a_change_to_one_bin_does_not_buzz_at_the_hop_rate() {
        // ⛔ **This is what applying the window TWICE is for.** With the
        // synthesis window left out, a modified spectrum steps at every frame
        // boundary and the result is a tone at the hop rate — 187 Hz at a 256
        // hop and 48 kHz, which is squarely in the middle of everything.
        let frames = 1 << 14;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                0.5 * phase.sin()
            })
            .collect();
        let mut stft = Stft::new();
        // ⚠ Halve everything: a change that is uniform across the spectrum, so
        // anything left at the hop rate is the seam and not the change.
        let mut halve = |spectrum: &mut [Complex]| {
            for bin in spectrum.iter_mut() {
                bin.re *= 0.5;
                bin.im *= 0.5;
            }
        };
        let out: Vec<f64> = input
            .iter()
            .map(|sample| stft.process(*sample, &mut halve))
            .collect();

        let settled = &out[FRAME * 4..];
        #[allow(clippy::cast_precision_loss)]
        let hop_hz = RATE / HOP as f64;
        let at_hop = crate::testing::magnitude_at(settled, hop_hz, RATE);
        let at_tone = crate::testing::magnitude_at(settled, 1_000.0, RATE);
        assert!(at_tone > 0.2, "the tone did not come through: {at_tone}");
        assert!(
            at_hop < at_tone * 0.001,
            "the seam rang at {at_hop:.6} against a tone of {at_tone:.6}"
        );
    }

    #[test]
    fn a_bin_can_be_silenced_and_the_rest_survives() {
        // ⚠ The claim `Wavelyne Transient Split` and `Wavelyne Resynth` both need: a change to one part of
        // the spectrum leaves the other parts alone.
        let frames = 1 << 14;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                0.4 * (core::f64::consts::TAU * 500.0 * at).sin()
                    + 0.4 * (core::f64::consts::TAU * 5_000.0 * at).sin()
            })
            .collect();
        let mut stft = Stft::new();
        // ⚠ The bin 5 kHz falls in, and the two either side of it.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let target = (5_000.0 / RATE * FRAME as f64).round() as usize;
        let mut cut = move |spectrum: &mut [Complex]| {
            let from = target.saturating_sub(2);
            let to = (target + 2).min(BINS - 1);
            for bin in &mut spectrum[from..=to] {
                *bin = Complex::ZERO;
            }
            Stft::mirror(spectrum);
        };
        let out: Vec<f64> = input
            .iter()
            .map(|sample| stft.process(*sample, &mut cut))
            .collect();

        let settled = &out[FRAME * 4..];
        let low = crate::testing::magnitude_at(settled, 500.0, RATE);
        let high = crate::testing::magnitude_at(settled, 5_000.0, RATE);
        assert!(low > 0.3, "500 Hz was lost too: {low}");
        assert!(high < low * 0.02, "5 kHz survived at {high} against {low}");
    }

    #[test]
    fn the_mirror_clears_the_nyquist_bin_of_the_frame_it_was_handed() {
        // ⛔⛔ **The Nyquist line read `FRAME / 2` — 512 — whatever the frame.**
        // ▶ At `Wavelyne Noise Reduction`'s and `Wavelyne Harmony`'s 4 096 it zeroed the imaginary part of bin
        // 512, a perfectly good bin in the middle of the band, and left the
        // real Nyquist bin at 2 048 complex; below 1 024 it indexed past the
        // end of the slice and panicked on the audio thread.
        for frame in [64_usize, 256, 1_024, 4_096] {
            let mut spectrum: Vec<Complex> = (0..frame)
                .map(|bin| {
                    #[allow(clippy::cast_precision_loss)]
                    let at = bin as f64;
                    Complex::new(at.cos(), at.sin() + 0.5)
                })
                .collect();
            let before = spectrum.clone();
            Stft::mirror(&mut spectrum);
            assert_eq!(spectrum[0].im, 0.0, "{frame}: DC kept an imaginary part");
            assert_eq!(
                spectrum[frame / 2].im,
                0.0,
                "{frame}: Nyquist kept an imaginary part"
            );
            for bin in 1..frame / 2 {
                assert_eq!(
                    spectrum[bin].im, before[bin].im,
                    "{frame}: bin {bin} below Nyquist was changed"
                );
            }
        }
        // ⚠ And nothing panics on a slice too short to have a Nyquist.
        let mut empty: Vec<Complex> = Vec::new();
        Stft::mirror(&mut empty);
        let mut one = vec![Complex::new(1.0, 1.0)];
        Stft::mirror(&mut one);
        assert_eq!(one[0].im, 0.0);
    }

    #[test]
    fn the_split_frame_is_the_whole_one_and_a_shorter_frame_reconstructs_too() {
        // ⛔ TASK-621's additions: `push`/`analysed`/`resynthesise` are `process` taken apart,
        // bit for bit; and a transform built long and set shorter is a fresh one of that length.
        let frames = 1 << 13;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 613.0 * n as f64 / RATE;
                0.3 * phase.sin() + if n % 97 == 0 { 0.2 } else { 0.0 }
            })
            .collect();
        let mut halve = |spectrum: &mut [Complex]| {
            for bin in spectrum.iter_mut() {
                *bin = *bin * 0.5;
            }
        };
        let mut whole = Stft::new();
        let mut split = Stft::new();
        for sample in &input {
            let a = whole.process(*sample, &mut halve);
            let (b, due) = split.push(*sample);
            if due {
                halve(split.analysed());
                split.resynthesise();
            }
            assert_eq!(a.to_bits(), b.to_bits(), "the split frame moved a sample");
        }

        let mut short = Stft::with_frame(4_096);
        assert!(short.set_frame(256));
        assert!(
            !short.set_frame(8_192),
            "a frame past its buffers was taken"
        );
        assert_eq!(short.latency_samples(), 256);
        assert_eq!(short.hop(), 64);
        let mut fresh = Stft::with_frame(256);
        let mut nothing = |_: &mut [Complex]| {};
        for sample in &input {
            let a = short.process(*sample, &mut nothing);
            let b = fresh.process(*sample, &mut nothing);
            assert!(
                (a - b).abs() < 1e-12,
                "a shortened frame is not a fresh one: {a} {b}"
            );
        }
    }

    #[test]
    fn the_window_sums_flat_across_its_overlaps() {
        // ⛔ **The constant overlap-add condition, asserted.** A window that
        // does not satisfy it gives a reconstruction with a ripple at the hop
        // rate, and no amount of care in the change function fixes that.
        let window: Vec<f64> = (0..FRAME).map(|index| hann(index, FRAME)).collect();
        for offset in 0..HOP {
            let mut sum = 0.0_f64;
            let mut at = offset;
            while at < FRAME {
                sum += window[at] * window[at];
                at += HOP;
            }
            let first = {
                let mut total = 0.0;
                let mut at = 0;
                while at < FRAME {
                    total += window[at] * window[at];
                    at += HOP;
                }
                total
            };
            assert!(
                (sum - first).abs() < 1e-9,
                "the squared window sums to {sum} at offset {offset} and {first} at zero"
            );
        }
    }
}
