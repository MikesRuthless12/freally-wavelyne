//! ⛔⛔ **Wavetables: frames of 2,048 samples, read band-limited** (TASK-661, TASK-662).
//!
//! ## The mip levels
//!
//! A frame is kept as [`LEVELS`] versions, each with fewer harmonics: level `k` holds harmonics
//! `1 ..= 512 >> k` ([`harmonics`]) — a brick wall at a whole harmonic, so nothing above it is
//! there at all. A voice reads the level whose top harmonic stays under the Nyquist frequency at
//! the rate it reads ([`level_for`]), so **no harmonic of the table ever folds back**.
//!
//! ⚠ **Each level is stored at sixteen samples per harmonic** ([`length`]): eight times
//! oversampled. Reading between stored samples makes images of the table's own spectrum, and at
//! a 2,048-sample frame read near the top of its bandwidth those images fold back at −60 dB —
//! measured in this file's history before the levels were lengthened. At eight times oversampled
//! and a four-point Lagrange read ([`lagrange`]) they sit under −100 dB, and the test
//! `a_saw_keeps_its_aliases_under_minus_ninety_db` in the device holds the line at −90 across
//! the keyboard. ⚠ The top level stops at harmonic 512, so a note under 47 Hz keeps its first
//! 512 harmonics rather than 1,024 — everything above 24 kHz at 47 Hz, which nobody hears.
//!
//! ## ⛔ Built off the audio thread, handed over whole
//!
//! [`build`] makes a [`Wavetable`] from each frame's harmonics, through [`build::Fourier`] — the
//! one FFT, `wavelyne_dsp::fft`, handed in by the device. A table reaches a voice as an
//! `Arc<Wavetable>` through `Engine::set_table`, called off the audio thread; the audio thread
//! only reads it, and never drops the last reference.
//!
//! ## The editor (TASK-663)
//!
//! [`edit`]: drawing, formulas, harmonic bins, morphs, processing, audio and image import, and the
//! export — every operation a pure function over the table being edited ([`edit::Frames`]), off
//! the audio thread. A finished table reaches the oscillator as a file in its slot.

pub mod build;
pub mod edit;
pub mod factory;

pub use build::{build, from_samples, Fourier, Harmonics, Normalise, HARMONICS};

/// ⛔ The samples in one frame of a table in the common layout.
pub const FRAME: usize = 2_048;

/// ⛔ The most frames a table holds.
pub const MAX_FRAMES: usize = 256;

/// How many mip levels a frame is kept as.
pub const LEVELS: usize = 10;

/// The most harmonics any level keeps (level 0's).
pub const TOP_HARMONIC: usize = 512;

/// Samples stored per harmonic: eight times the two the sampling theorem asks.
const SAMPLES_PER_HARMONIC: usize = 16;

/// ⛔ **The shortest a level is stored, however few harmonics it keeps.**
///
/// ▶ With few harmonics the top one is loud against the fundamental (a saw's fourth is a quarter
/// of it), so its interpolation image counts for more: at eight times oversampled a four-harmonic
/// level read at 3.5 kHz folded back at −87 dB (measured, `a_saw_keeps_its_aliases_under_minus_
/// ninety_db_across_the_mip_levels`). 256 samples gives the short levels 16 to 128 times
/// oversampled, for under 5 % more memory.
const SHORTEST: usize = 256;

/// Guard samples around each stored frame: one before, three after, so a four-point read at any
/// phase needs no wrap.
const GUARD: usize = 4;

/// ⛔ **The top harmonic level `level` keeps.**
#[must_use]
pub const fn harmonics(level: usize) -> usize {
    TOP_HARMONIC >> level
}

/// ⛔ **How many samples level `level` stores per frame.**
#[must_use]
pub const fn length(level: usize) -> usize {
    let wanted = harmonics(level) * SAMPLES_PER_HARMONIC;
    if wanted < SHORTEST {
        SHORTEST
    } else {
        wanted
    }
}

/// ⛔ **The level to read at `rate` cycles per sample**, or `None` when even the fundamental is
/// past the Nyquist frequency (the voice is then silent rather than aliased).
///
/// ⚠ `rate` is the fastest the table is swept anywhere in the cycle — a sync or a bend reads
/// some of the cycle faster than the note's own pitch (D9: the mip level chosen for the synced
/// read rate).
#[must_use]
pub fn level_for(rate: f64) -> Option<usize> {
    let rate = rate.abs();
    if !rate.is_finite() || rate > 0.5 {
        return None;
    }
    if rate * TOP_HARMONIC as f64 <= 0.5 {
        return Some(0);
    }
    // ⚠ The smallest `k` with `(512 >> k) · rate ≤ ½`.
    let mut level = 0;
    while level + 1 < LEVELS && harmonics(level) as f64 * rate > 0.5 {
        level += 1;
    }
    Some(level)
}

/// ⛔ **The four-point, third-order Lagrange read** between `y0` and `y1` at `x` in `0 ..= 1`,
/// with their neighbours `ym1` and `y2`.
///
/// ⚠ Chosen over a cubic Hermite by measurement: at eight times oversampled its images sit
/// 15–20 dB lower for the same four reads.
#[inline]
#[must_use]
pub fn lagrange(ym1: f64, y0: f64, y1: f64, y2: f64, x: f64) -> f64 {
    const THIRD: f64 = 1.0 / 3.0;
    const SIXTH: f64 = 1.0 / 6.0;
    let c1 = y1 - ym1 * THIRD - y0 * 0.5 - y2 * SIXTH;
    let c2 = 0.5 * (ym1 + y1) - y0;
    let c3 = (y2 - ym1) * SIXTH + 0.5 * (y0 - y1);
    ((c3 * x + c2) * x + c1) * x + y0
}

/// One mip level of every frame of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    /// Samples per frame at this level.
    len: usize,
    /// `len + GUARD`.
    stride: usize,
    /// Every frame, guarded, end to end.
    data: Vec<f32>,
}

impl Level {
    /// An empty level for `frames` frames at `level`.
    fn new(level: usize, frames: usize) -> Self {
        let len = length(level);
        Self {
            len,
            stride: len + GUARD,
            data: vec![0.0; frames * (len + GUARD)],
        }
    }

    /// ⛔ Store frame `frame`'s samples (`len` of them) with its guards.
    fn store(&mut self, frame: usize, samples: &[f64]) {
        let len = self.len;
        let start = frame * self.stride;
        let Some(out) = self.data.get_mut(start..start + self.stride) else {
            return;
        };
        for (stored, value) in out.iter_mut().enumerate() {
            // `s[j] = x[(j − 1) mod len]`.
            let at = (stored + len - 1) % len;
            #[allow(clippy::cast_possible_truncation)]
            let narrowed = samples.get(at).copied().unwrap_or(0.0) as f32;
            *value = narrowed;
        }
    }

    /// Samples per frame.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether it stores nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// ⛔ **Frame `frame`'s stored samples at this level**, without the guards.
    #[must_use]
    pub fn frame(&self, frame: usize) -> &[f32] {
        let start = frame * self.stride + 1;
        self.data.get(start..start + self.len).unwrap_or(&[])
    }

    /// Scale every sample.
    fn scale(&mut self, frame: usize, by: f64) {
        let start = frame * self.stride;
        if let Some(out) = self.data.get_mut(start..start + self.stride) {
            for value in out {
                #[allow(clippy::cast_possible_truncation)]
                let scaled = (f64::from(*value) * by) as f32;
                *value = scaled;
            }
        }
    }
}

/// ⛔⛔ **A band-limited wavetable**: [`LEVELS`] mip levels of `frames` frames.
#[derive(Clone, Debug, PartialEq)]
pub struct Wavetable {
    /// How many frames.
    frames: usize,
    /// The levels, most harmonics first.
    levels: Vec<Level>,
}

impl Wavetable {
    /// An empty table of `frames` frames (at least one, at most [`MAX_FRAMES`]).
    #[must_use]
    pub fn empty(frames: usize) -> Self {
        let frames = frames.clamp(1, MAX_FRAMES);
        Self {
            frames,
            levels: (0..LEVELS).map(|level| Level::new(level, frames)).collect(),
        }
    }

    /// How many frames.
    #[must_use]
    pub const fn frames(&self) -> usize {
        self.frames
    }

    /// One mip level.
    #[must_use]
    pub fn level(&self, level: usize) -> Option<&Level> {
        self.levels.get(level)
    }

    /// ⛔ Store level `level` of frame `frame`.
    pub fn store(&mut self, level: usize, frame: usize, samples: &[f64]) {
        if frame < self.frames {
            if let Some(slot) = self.levels.get_mut(level) {
                slot.store(frame, samples);
            }
        }
    }

    /// ⛔ The largest magnitude in frame `frame` at its fullest level.
    #[must_use]
    pub fn peak(&self, frame: usize) -> f64 {
        self.levels.first().map_or(0.0, |level| {
            level
                .frame(frame)
                .iter()
                .fold(0.0_f64, |peak, value| peak.max(f64::from(value.abs())))
        })
    }

    /// Scale one frame, every level.
    pub fn scale_frame(&mut self, frame: usize, by: f64) {
        if frame < self.frames && by.is_finite() {
            for level in &mut self.levels {
                level.scale(frame, by);
            }
        }
    }

    /// ⛔⛔ **One sample: frames `a` and `b` crossfaded by `mix`, at `phase` cycles, on
    /// `level`.** The audio thread. Never panics: a level or frame it does not have reads 0.
    ///
    /// ⚠ The four points are crossfaded between the frames first and read once — the same
    /// value as reading both frames and crossfading, for half the arithmetic; one frame (or no
    /// mix) is read with no crossfade at all.
    ///
    /// ⚠ **The hot path of the whole synth** — a call per unison copy per sample. A phase the
    /// oscillators keep wrapped (`0 ..= 1`) is read with a truncation, not a `floor` (a call into
    /// the C runtime on baseline x86-64), and no `mul_add` (the same).
    #[inline]
    #[must_use]
    pub fn read(&self, level: usize, a: usize, b: usize, mix: f64, phase: f64) -> f64 {
        self.view(level, a, b, mix)
            .map_or(0.0, |view| view.read(phase))
    }

    /// ⛔ **Two frames of one level, ready to read many samples from** — what a unison copy
    /// holds for a segment, so the level and frame lookups happen once, not once a sample.
    /// `None` for a level or frame the table does not have.
    #[inline]
    #[must_use]
    pub fn view(&self, level: usize, a: usize, b: usize, mix: f64) -> Option<View<'_>> {
        let level = self.levels.get(level)?;
        let frame = |index: usize| {
            level
                .data
                .get(index * level.stride..(index + 1) * level.stride)
        };
        let first = frame(a)?;
        let single = a == b || mix == 0.0 || !mix.is_finite();
        let second = if single { first } else { frame(b)? };
        Some(View {
            a: first,
            b: second,
            len: level.len,
            scale: level.len as f64,
            mix: if single { 0.0 } else { mix },
            single,
        })
    }

    /// ⛔ **Where `position` (0 to 1) falls between frames**: the two frames and the mix.
    #[must_use]
    pub fn frames_at(&self, position: f64) -> (usize, usize, f64) {
        if self.frames <= 1 || !position.is_finite() {
            return (0, 0, 0.0);
        }
        let at = position.clamp(0.0, 1.0) * (self.frames - 1) as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = (at as usize).min(self.frames - 1);
        let second = (first + 1).min(self.frames - 1);
        (first, second, at - first as f64)
    }
}

/// ⛔ Two frames of one level, crossfaded by a fixed mix — see [`Wavetable::view`].
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    /// The first frame, guards included.
    a: &'a [f32],
    /// The second.
    b: &'a [f32],
    /// Samples per frame.
    len: usize,
    /// `len` as a float.
    scale: f64,
    /// How far towards `b`.
    mix: f64,
    /// Whether only `a` is read.
    single: bool,
}

impl View<'_> {
    /// ⛔⛔ **One sample at `phase` cycles** — the synth's hot path: a call per unison copy per
    /// sample. A phase the oscillators keep wrapped (`0 ..= 1`) is read by truncation, not a
    /// `floor` (a call into the C runtime on baseline x86-64), and with no `mul_add` (the same).
    /// Never panics: a phase that is not a number reads 0.
    #[inline]
    #[must_use]
    pub fn read(&self, phase: f64) -> f64 {
        let phase = if (0.0..1.0).contains(&phase) {
            phase
        } else if phase.is_finite() {
            crate::warp::fraction(phase)
        } else {
            return 0.0;
        };
        let x = phase * self.scale;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = (x as usize).min(self.len - 1);
        let fraction = x - whole as f64;
        let Some(pa) = self.a.get(whole..whole + 4) else {
            return 0.0;
        };
        if self.single {
            return lagrange(
                f64::from(pa[0]),
                f64::from(pa[1]),
                f64::from(pa[2]),
                f64::from(pa[3]),
                fraction,
            );
        }
        let Some(pb) = self.b.get(whole..whole + 4) else {
            return 0.0;
        };
        let mix = self.mix;
        let point = |k: usize| {
            let from = f64::from(pa[k]);
            (f64::from(pb[k]) - from) * mix + from
        };
        lagrange(point(0), point(1), point(2), point(3), fraction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_keeps_eight_times_its_bandwidth_or_more() {
        for level in 0..LEVELS {
            assert!(length(level) >= 16 * harmonics(level), "{level}");
            assert!(harmonics(level) >= 1);
        }
        assert_eq!(harmonics(0), 512);
        assert_eq!(length(0), 8_192);
    }

    #[test]
    fn the_level_chosen_never_puts_a_harmonic_past_nyquist() {
        for step in 1..2_000 {
            let rate = f64::from(step) * 0.000_25;
            match level_for(rate) {
                Some(level) => {
                    assert!(harmonics(level) as f64 * rate <= 0.5 + 1e-12, "{rate}");
                    // ⚠ And it is the fullest that does.
                    if level > 0 {
                        assert!(harmonics(level - 1) as f64 * rate > 0.5, "{rate}");
                    }
                }
                None => assert!(rate > 0.5),
            }
        }
        assert_eq!(level_for(0.0), Some(0));
        assert_eq!(level_for(f64::NAN), None);
        assert_eq!(level_for(-0.01), level_for(0.01));
    }

    #[test]
    fn lagrange_passes_through_its_points_and_is_exact_on_a_cubic() {
        let cubic = |x: f64| 0.3 * x * x * x - x * x + 2.0 * x - 0.5;
        for step in 0..=10 {
            let x = f64::from(step) / 10.0;
            let read = lagrange(cubic(-1.0), cubic(0.0), cubic(1.0), cubic(2.0), x);
            assert!((read - cubic(x)).abs() < 1e-12);
        }
    }

    #[test]
    fn a_read_off_the_end_answers_silence_rather_than_a_panic() {
        let table = Wavetable::empty(2);
        assert_eq!(table.read(LEVELS, 0, 0, 0.0, 0.25), 0.0);
        assert_eq!(table.read(0, 7, 9, 0.5, 0.25), 0.0);
        assert!(table.read(0, 0, 1, 0.5, f64::NAN).abs() < 1.0);
    }

    #[test]
    fn a_position_lands_between_the_right_two_frames() {
        let table = Wavetable::empty(5);
        assert_eq!(table.frames_at(0.0), (0, 1, 0.0));
        let (a, b, mix) = table.frames_at(0.5);
        assert_eq!((a, b), (2, 3));
        assert!(mix.abs() < 1e-12);
        assert_eq!(table.frames_at(1.0), (4, 4, 0.0));
        assert_eq!(Wavetable::empty(1).frames_at(0.7), (0, 0, 0.0));
    }
}
