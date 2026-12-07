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
//! ## ▶ Several lanes at once (`Wavelyne Resonance`, TASK-631)
//!
//! A device that must see BOTH channels' spectra — or a key's — before it changes either takes
//! [`Stft::process`] apart: [`Stft::exchange`] per sample, then [`Stft::analyse`], its change,
//! and [`Stft::resynthesise`] when a frame is due. Two lanes in step can share one complex FFT
//! each way ([`Stft::analyse_pair`], [`Stft::resynthesise_pair`]), and [`Stft::set_overlap`]
//! hops an eighth or a sixteenth of a frame where a change must follow the sound more closely.
//!
//! ## ▶ A shorter frame in place (`Wavelyne EQ`, TASK-621)
//!
//! Built [`Stft::with_frame`] at the longest it may need, a transform is set to any shorter power
//! of two by [`Stft::set_frame`] without allocating — the EQ's linear-phase Resolution, which a
//! producer moves while it plays. Every call above then works on that frame.
//!
//! ## ⛔ One planned transform (the integration follow-ups, 2026-11-14)
//!
//! Every frame runs [`crate::fft::Plan`]: its twiddles and its bit reversal tabled once, when
//! the transform is built, at the longest frame it may run (a shorter one set in place reads the
//! same table with a stride). It used to run [`crate::fft::transform`], which works a `sin` and a
//! `cos` out for every stage and offset of every frame — measured, most of what an STFT device
//! spent. ⚠ The two agree to rounding (`the_plan_and_the_transform_agree`), not to the bit.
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
pub(crate) fn hann(index: usize, frame: usize) -> f64 {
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
    /// ⚠ Complex rather than two real slices, because the transform takes it
    /// that way — and one representation is one fewer place for the real and
    /// imaginary halves to get out of step.
    spectrum: Vec<Complex>,
    /// ⛔ **The transform, planned** at the longest frame this was built for —
    /// see the module note.
    plan: fft::Plan,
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
    /// How far the window moves between frames. ⚠ A quarter of `frame` unless
    /// [`Stft::set_overlap`] asked for an eighth or a sixteenth.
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
    /// the transform is radix-2, and a length it cannot factor would be a
    /// silent wrong answer rather than a failure.
    #[must_use]
    pub fn with_frame(frame: usize) -> Self {
        let frame = frame.max(64).next_power_of_two();
        let window: Vec<f64> = (0..frame).map(|index| hann(index, frame)).collect();
        let mut stft = Self {
            window,
            input: vec![0.0; frame],
            filled: 0,
            spectrum: vec![Complex::ZERO; frame],
            plan: fft::Plan::new(frame),
            output: vec![0.0; frame],
            cursor: 0,
            scale: 1.0,
            frame,
            hop: frame / 4,
            wrap: frame - 1,
        };
        stft.set_overlap(4);
        stft
    }

    /// ⛔ **A transform of `frame` samples, hopping `frame / overlap`** — more frames a second
    /// for a caller whose change must follow the sound more closely (`Wavelyne Resonance`'s
    /// Update Rate). See [`Self::set_overlap`].
    #[must_use]
    pub fn with_overlap(frame: usize, overlap: usize) -> Self {
        let mut stft = Self::with_frame(frame);
        stft.set_overlap(overlap);
        stft
    }

    /// ⛔ **How many frames overlap each sample**: 4 (a quarter-frame hop, the default), 8 or 16.
    ///
    /// ⚠ Rounded to a power of two and held between 4 and `frame / 4`, because the squared
    /// Hann window sums flat only at a hop of a third of the frame or less — so every overlap
    /// this takes reconstructs exactly (`every_overlap_reconstructs_its_input`). ⚠ The rings
    /// are emptied: what overlap-add had built up was scaled for the old hop. Nothing is
    /// allocated, so the audio thread may call it.
    pub fn set_overlap(&mut self, overlap: usize) {
        let overlap = overlap
            .clamp(4, (self.frame / 4).max(4))
            .next_power_of_two();
        self.hop = (self.frame / overlap).max(1);
        // ⛔ **The sum of the window's SQUARE across the overlaps.** Applying the
        // window twice — once on analysis, once on synthesis — is what keeps a
        // modified spectrum from buzzing at the hop rate, and this is the
        // constant that undoes it.
        let mut sum = 0.0;
        let mut at = 0;
        while at < self.frame {
            sum += self.window[at] * self.window[at];
            at += self.hop;
        }
        self.scale = 1.0 / sum.max(1e-12);
        self.reset();
    }

    /// How far the window moves between frames, in samples.
    #[must_use]
    pub const fn hop(&self) -> usize {
        self.hop
    }

    /// ⛔⛔ **A shorter frame inside the buffers already allocated** — TASK-621,
    /// `Wavelyne EQ`'s linear-phase Resolution, which a producer changes while
    /// it plays. ▶ Built [`Self::with_frame`] at the longest it may need, a
    /// transform is set to any power of two up to that without allocating:
    /// the window is recomputed into its own buffer (one `cos` a sample, once),
    /// the overlap it had is kept ([`Self::set_overlap`]), and every buffer is
    /// emptied, so it starts as a fresh one of that length.
    /// ⚠ A frame longer than it was built for is refused (`false`), the
    /// transform unchanged.
    pub fn set_frame(&mut self, frame: usize) -> bool {
        let frame = frame.max(64).next_power_of_two();
        if frame > self.window.len() {
            return false;
        }
        let overlap = self.frame / self.hop.max(1);
        for (index, slot) in self.window.iter_mut().enumerate() {
            *slot = if index < frame {
                hann(index, frame)
            } else {
                0.0
            };
        }
        self.frame = frame;
        self.wrap = frame - 1;
        self.set_overlap(overlap);
        true
    }

    /// The frame it runs now, in samples.
    #[must_use]
    pub const fn frame(&self) -> usize {
        self.frame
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
        let (out, due) = self.exchange(sample);
        if due {
            change(self.analyse());
            self.resynthesise();
        }
        out
    }

    /// ⛔ **One sample in and one out, the frame's work left to the caller** — [`Self::process`]
    /// split in three, for a caller that must see SEVERAL transforms' spectra before it changes
    /// any of them (a stereo link, a side-chain key, mid and side read together).
    ///
    /// ▶ Answers the delayed sample and whether a frame is due now. When it is, the caller
    /// calls [`Self::analyse`], changes the spectrum it answers, then [`Self::resynthesise`] —
    /// exactly what `process` does, in the same order. A transform whose spectrum is only READ
    /// (a key) may skip `resynthesise`: its output stays silent and nothing else changes.
    pub fn exchange(&mut self, sample: f64) -> (f64, bool) {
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

    /// ⛔ **The frame due now, windowed and transformed** — every bin, the mirror included.
    pub fn analyse(&mut self) -> &mut [Complex] {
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
        self.plan.forward(&mut self.spectrum[..frame]);
        &mut self.spectrum[..frame]
    }

    /// The spectrum [`Self::analyse`] last answered, as it stands now.
    #[must_use]
    pub fn spectrum(&self) -> &[Complex] {
        &self.spectrum[..self.frame]
    }

    /// The same, to change before [`Self::resynthesise`].
    pub fn spectrum_mut(&mut self) -> &mut [Complex] {
        &mut self.spectrum[..self.frame]
    }

    /// ⛔ **The (changed) spectrum back to time and added into the output.**
    pub fn resynthesise(&mut self) {
        let frame = self.frame;
        self.plan.inverse(&mut self.spectrum[..frame]);
        for index in 0..frame {
            let into = (self.cursor + index) & self.wrap;
            self.output[into] += self.spectrum[index].re * self.window[index];
        }
    }

    /// ⛔⛔ **Two transforms' frames analysed with ONE FFT** — [`Self::analyse`] for both,
    /// at half the cost.
    ///
    /// ▶ Both signals are real, so one rides the real part and the other the imaginary part of a
    /// single complex transform, and the two spectra are separated by their symmetry:
    /// `A[k] = (Z[k] + conj Z[N−k]) / 2`, `B[k] = (Z[k] − conj Z[N−k]) / 2i`. Each lands in its
    /// own transform's spectrum, exactly as `analyse` would leave it (to rounding:
    /// `a_pair_is_two_transforms_at_half_the_cost`).
    ///
    /// ⚠ Answers `false`, and does nothing, unless the two are in step: the same frame, hop and
    /// cursor — two lanes of one device, built and reset together. The caller then calls
    /// `analyse` on each.
    pub fn analyse_pair(a: &mut Self, b: &mut Self) -> bool {
        if !a.in_step(b) {
            return false;
        }
        let (frame, wrap, cursor) = (a.frame, a.wrap, a.cursor);
        for index in 0..frame {
            let from = (cursor + index) & wrap;
            let w = a.window[index];
            a.spectrum[index] = Complex::new(a.input[from] * w, b.input[from] * w);
        }
        a.plan.forward(&mut a.spectrum[..frame]);
        for k in 0..=frame / 2 {
            let mirror = (frame - k) & wrap;
            let (z, m) = (a.spectrum[k], a.spectrum[mirror]);
            // A = (z + conj m) / 2; B = (z − conj m) / 2i.
            let left = Complex::new(0.5 * (z.re + m.re), 0.5 * (z.im - m.im));
            let right = Complex::new(0.5 * (z.im + m.im), -0.5 * (z.re - m.re));
            a.spectrum[k] = left;
            b.spectrum[k] = right;
            a.spectrum[mirror] = Complex::new(left.re, -left.im);
            b.spectrum[mirror] = Complex::new(right.re, -right.im);
        }
        true
    }

    /// ⛔⛔ **Two transforms' changed spectra back to time with ONE inverse FFT** —
    /// [`Self::resynthesise`] for both. ⚠ Each spectrum must be conjugate-symmetric (call
    /// [`Self::mirror`] after changing it), so each half of the result is real; and the pair in
    /// step, as for [`Self::analyse_pair`] — answers `false` and does nothing otherwise.
    pub fn resynthesise_pair(a: &mut Self, b: &mut Self) -> bool {
        if !a.in_step(b) {
            return false;
        }
        let (frame, wrap, cursor) = (a.frame, a.wrap, a.cursor);
        for (z, y) in a.spectrum[..frame].iter_mut().zip(&b.spectrum[..frame]) {
            // Z = A + iB.
            let x = *z;
            *z = Complex::new(x.re - y.im, x.im + y.re);
        }
        a.plan.inverse(&mut a.spectrum[..frame]);
        for index in 0..frame {
            let into = (cursor + index) & wrap;
            let w = a.window[index];
            a.output[into] += a.spectrum[index].re * w;
            b.output[into] += a.spectrum[index].im * w;
        }
        true
    }

    /// Whether `other` is at the same place of the same frame and hop.
    fn in_step(&self, other: &Self) -> bool {
        self.frame == other.frame && self.hop == other.hop && self.cursor == other.cursor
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
    fn every_overlap_reconstructs_its_input() {
        // ⛔ `set_overlap`'s promise: an eighth- or sixteenth-frame hop is still an exact round
        // trip, at every frame a caller might pick.
        let frames = 1 << 14;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                0.4 * (core::f64::consts::TAU * 437.0 * at).sin()
                    + 0.2 * (core::f64::consts::TAU * 3_011.0 * at).sin()
            })
            .collect();
        for frame in [256_usize, 2_048, 4_096] {
            for overlap in [4_usize, 8, 16] {
                let mut stft = Stft::with_overlap(frame, overlap);
                assert_eq!(stft.hop(), frame / overlap);
                let mut nothing = |_: &mut [Complex]| {};
                let out: Vec<f64> = input
                    .iter()
                    .map(|sample| stft.process(*sample, &mut nothing))
                    .collect();
                let delay = stft.latency_samples();
                let worst = ((delay + frame)..frames)
                    .map(|index| (out[index] - input[index - delay]).abs())
                    .fold(0.0_f64, f64::max);
                assert!(
                    worst < 1e-9,
                    "frame {frame} at {overlap}× overlap differed by {worst:.3e}"
                );
            }
        }
    }

    #[test]
    fn the_split_calls_are_process_exactly() {
        // ⚠ `exchange`, `analyse` and `resynthesise` are `process` in three: the same change
        // made either way gives the same samples, to the bit.
        let input: Vec<f64> = (0..8_192)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                0.5 * (core::f64::consts::TAU * 1_234.0 * at).sin()
            })
            .collect();
        let mut halve = |spectrum: &mut [Complex]| {
            for bin in spectrum.iter_mut() {
                bin.re *= 0.5;
                bin.im *= 0.5;
            }
        };
        let mut whole = Stft::new();
        let mut split = Stft::new();
        for sample in &input {
            let a = whole.process(*sample, &mut halve);
            let (b, due) = split.exchange(*sample);
            if due {
                halve(split.analyse());
                split.resynthesise();
            }
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }

    #[test]
    fn a_shorter_frame_set_in_place_is_a_fresh_one_of_that_length() {
        // ⛔ TASK-621: a transform built long and set shorter is a fresh one of that length, at
        // the overlap it had; a frame past its buffers is refused.
        let input: Vec<f64> = (0..1 << 13)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 613.0 * n as f64 / RATE;
                0.3 * phase.sin() + if n % 97 == 0 { 0.2 } else { 0.0 }
            })
            .collect();
        let mut short = Stft::with_frame(4_096);
        assert!(short.set_frame(256));
        assert!(
            !short.set_frame(8_192),
            "a frame past its buffers was taken"
        );
        assert_eq!(short.latency_samples(), 256);
        assert_eq!(short.frame(), 256);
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
        let mut eighths = Stft::with_overlap(4_096, 8);
        assert!(eighths.set_frame(1_024));
        assert_eq!(eighths.hop(), 128, "the overlap was not kept");
    }

    #[test]
    fn a_pair_is_two_transforms_at_half_the_cost() {
        // ⛔ `analyse_pair` and `resynthesise_pair` are `analyse` and `resynthesise` on each,
        // with a different change made to each side — the same samples to rounding.
        let tone = |hz: f64, n: usize| {
            #[allow(clippy::cast_precision_loss)]
            let at = n as f64 / RATE;
            (core::f64::consts::TAU * hz * at).sin()
        };
        let left: Vec<f64> = (0..8_192)
            .map(|n| 0.5 * tone(440.0, n) + 0.2 * tone(5_000.0, n))
            .collect();
        let right: Vec<f64> = (0..8_192)
            .map(|n| 0.3 * tone(1_234.0, n) + 0.1 * tone(9_000.0, n))
            .collect();
        let change_left = |spectrum: &mut [Complex]| {
            for bin in spectrum.iter_mut().take(200) {
                bin.re *= 0.25;
                bin.im *= 0.25;
            }
            Stft::mirror(spectrum);
        };
        let change_right = |spectrum: &mut [Complex]| {
            for bin in spectrum.iter_mut().skip(100).take(300) {
                *bin = Complex::ZERO;
            }
            Stft::mirror(spectrum);
        };
        let (mut a, mut b) = (Stft::with_overlap(1_024, 8), Stft::with_overlap(1_024, 8));
        let (mut c, mut d) = (Stft::with_overlap(1_024, 8), Stft::with_overlap(1_024, 8));
        let mut worst = 0.0_f64;
        for (l, r) in left.iter().zip(&right) {
            let (x, due) = a.exchange(*l);
            let (y, _) = b.exchange(*r);
            let (u, _) = c.exchange(*l);
            let (v, _) = d.exchange(*r);
            if due {
                assert!(Stft::analyse_pair(&mut a, &mut b));
                change_left(a.spectrum_mut());
                change_right(b.spectrum_mut());
                assert!(Stft::resynthesise_pair(&mut a, &mut b));
                change_left(c.analyse());
                c.resynthesise();
                change_right(d.analyse());
                d.resynthesise();
            }
            worst = worst.max((x - u).abs()).max((y - v).abs());
        }
        assert!(worst < 1e-9, "the pair differed by {worst:.3e}");
        // ⚠ Out of step, a pair is refused rather than mixed up.
        let mut late = Stft::with_overlap(1_024, 8);
        let _ = late.exchange(0.0);
        assert!(!Stft::analyse_pair(&mut a, &mut late));
        assert!(!Stft::resynthesise_pair(&mut a, &mut late));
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

    /// ⚠ **What the planned transform saves**, printed (`--ignored --nocapture`): a frame's
    /// forward and inverse through [`fft::transform`] (the twiddles worked out, the inverse by
    /// conjugation) against [`fft::Plan`], interleaved in one run so the machine's load moves
    /// both alike. A measurement, not a gate.
    #[test]
    #[ignore = "a measurement, read by hand"]
    fn what_the_planned_transform_saves() {
        for frame in [256_usize, 1_024, 2_048, 4_096, 8_192] {
            let signal: Vec<Complex> = (0..frame)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let x = n as f64;
                    Complex::new((x * 0.37).sin(), 0.0)
                })
                .collect();
            let plan = fft::Plan::new(frame);
            let rounds = (1 << 22) / frame;
            let (mut worked, mut planned) = (f64::INFINITY, f64::INFINITY);
            let mut data = signal.clone();
            for _ in 0..5 {
                let started = std::time::Instant::now();
                for _ in 0..rounds {
                    data.copy_from_slice(&signal);
                    fft::transform(&mut data);
                    for bin in &mut data {
                        bin.im = -bin.im;
                    }
                    fft::transform(&mut data);
                }
                worked = worked.min(started.elapsed().as_secs_f64());
                let started = std::time::Instant::now();
                for _ in 0..rounds {
                    data.copy_from_slice(&signal);
                    plan.forward(&mut data);
                    plan.inverse(&mut data);
                }
                planned = planned.min(started.elapsed().as_secs_f64());
            }
            #[allow(clippy::cast_precision_loss)]
            let per = |seconds: f64| seconds * 1e6 / rounds as f64;
            println!(
                "{frame} points, forward and inverse: {:.2} µs worked out, {:.2} µs planned ({:.2}×)",
                per(worked),
                per(planned),
                worked / planned
            );
        }
    }
}
