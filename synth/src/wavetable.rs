//! Wavetable representation, band-limited mip generation, and the factory set.
//!
//! A [`Wavetable`] is a stack of single-cycle *frames*. Sweeping the frame
//! position ("WT Pos") morphs between timbres. To keep the oscillator alias-free
//! across the whole keyboard, every frame is pre-processed into a pyramid of
//! band-limited *mip* levels: each higher note plays back a table whose harmonics
//! were truncated so the top partial never crosses Nyquist. This is the same
//! general approach a wavetable synth like Serum uses; it works for procedurally
//! generated *and* imported single-cycle content.

use crate::fft::fft_inplace;
use core::f32::consts::PI;

/// Samples per single-cycle frame. Power of two (required by the FFT).
pub const TABLE_SIZE: usize = 2048;

/// One band-limited level of a wavetable.
pub struct WtMip {
    /// This level is alias-free for phase increments up to this value
    /// (`phase_inc = freq / sample_rate`).
    pub max_phase_inc: f32,
    /// One vector per frame, each `TABLE_SIZE + 1` long (last is a guard sample
    /// equal to the first, so linear interpolation never wraps).
    pub frames: Vec<Vec<f32>>,
}

/// A named, multi-frame, mip-mapped wavetable.
pub struct Wavetable {
    pub name: String,
    pub num_frames: usize,
    /// Ordered from most harmonics (index 0) to fewest.
    pub mips: Vec<WtMip>,
}

impl Wavetable {
    /// Build a mip-mapped wavetable from raw single-cycle frames.
    /// Each input frame must be exactly [`TABLE_SIZE`] samples.
    pub fn from_frames(name: impl Into<String>, frames: Vec<Vec<f32>>) -> Self {
        assert!(!frames.is_empty(), "wavetable needs at least one frame");
        let n = TABLE_SIZE;
        for f in &frames {
            assert_eq!(f.len(), n, "frame must be TABLE_SIZE samples");
        }

        // Forward-transform each frame once.
        let spectra: Vec<(Vec<f32>, Vec<f32>)> = frames
            .iter()
            .map(|f| {
                let mut re = f.clone();
                let mut im = vec![0.0f32; n];
                fft_inplace(&mut re, &mut im, false);
                (re, im)
            })
            .collect();

        let mut mips = Vec::new();
        let mut max_h = n / 2;
        loop {
            let mut mip_frames = Vec::with_capacity(spectra.len());
            for (re0, im0) in &spectra {
                let mut re = re0.clone();
                let mut im = im0.clone();
                // Zero every harmonic above max_h (and its conjugate).
                for h in (max_h + 1)..=(n / 2) {
                    re[h] = 0.0;
                    im[h] = 0.0;
                    re[n - h] = 0.0;
                    im[n - h] = 0.0;
                }
                fft_inplace(&mut re, &mut im, true);
                let mut cyc = re; // real part is the band-limited cycle
                cyc.truncate(n);
                cyc.push(cyc[0]); // guard sample
                mip_frames.push(cyc);
            }
            // Highest harmonic must satisfy max_h * phase_inc <= 0.5.
            let max_phase_inc = 0.5 / max_h as f32;
            mips.push(WtMip {
                max_phase_inc,
                frames: mip_frames,
            });
            if max_h <= 1 {
                break;
            }
            max_h /= 2;
        }

        Wavetable {
            name: name.into(),
            num_frames: frames.len(),
            mips,
        }
    }

    /// Select the mip level with the most harmonics that is still alias-free
    /// at the given phase increment.
    #[inline]
    pub fn select_mip(&self, phase_inc: f32) -> &WtMip {
        let inc = phase_inc.abs();
        for m in &self.mips {
            if m.max_phase_inc >= inc {
                return m;
            }
        }
        self.mips.last().unwrap()
    }

    /// Sample the table with bilinear interpolation across sample position and
    /// frame position. `phase` in [0,1), `frame_pos` in [0, num_frames-1].
    #[inline]
    pub fn sample(&self, phase: f32, frame_pos: f32, phase_inc: f32) -> f32 {
        let mip = self.select_mip(phase_inc);
        let nf = self.num_frames;
        let fp = frame_pos.clamp(0.0, (nf - 1) as f32);
        let f0 = fp.floor() as usize;
        let f1 = (f0 + 1).min(nf - 1);
        let ff = fp - f0 as f32;

        let pos = phase * TABLE_SIZE as f32;
        let i0 = pos.floor() as usize & (TABLE_SIZE - 1);
        let frac = pos - pos.floor();
        let i1 = i0 + 1; // guard sample makes this safe

        let a = lerp(mip.frames[f0][i0], mip.frames[f0][i1], frac);
        let b = lerp(mip.frames[f1][i0], mip.frames[f1][i1], frac);
        lerp(a, b, ff)
    }
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A collection of wavetables addressable by index, plus their names.
pub struct WavetableSet {
    pub tables: Vec<Wavetable>,
}

impl WavetableSet {
    pub fn get(&self, index: usize) -> &Wavetable {
        &self.tables[index.min(self.tables.len() - 1)]
    }

    pub fn len(&self) -> usize {
        self.tables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    pub fn names(&self) -> Vec<String> {
        self.tables.iter().map(|t| t.name.clone()).collect()
    }

    /// Build the built-in factory wavetables. These are generated additively so
    /// they are inherently band-limited before mip processing, giving clean,
    /// professional-sounding starting points.
    pub fn factory() -> Self {
        let mut tables = Vec::new();

        // --- Classic single-shape tables (each morphs sine -> shape) ---
        tables.push(morph_table("Sine", &[frame_sine()]));
        tables.push(morph_table(
            "Basic Shapes",
            &[frame_sine(), frame_triangle(), frame_saw(), frame_square()],
        ));
        tables.push(morph_table("Saw", &[frame_sine(), frame_saw()]));
        tables.push(morph_table("Square", &[frame_sine(), frame_square()]));
        tables.push(morph_table("Triangle", &[frame_sine(), frame_triangle()]));

        // --- Pulse-width sweep (great for basses/leads) ---
        {
            let frames: Vec<Vec<f32>> = (0..16)
                .map(|i| frame_pulse(0.5 - 0.45 * (i as f32 / 15.0)))
                .collect();
            tables.push(Wavetable::from_frames("PWM Sweep", frames));
        }

        // --- Additive "harmonic stack": progressively brighter ---
        {
            let frames: Vec<Vec<f32>> = (0..16)
                .map(|i| {
                    let bright = i as f32 / 15.0;
                    frame_additive(|h| {
                        let rolloff = 1.0 - bright * 0.6;
                        (1.0 / h as f32) * rolloff.powi(h as i32 - 1)
                    })
                })
                .collect();
            tables.push(Wavetable::from_frames("Harmonic Stack", frames));
        }

        // --- Formant-ish vowel morph (adds resonant peaks) ---
        {
            let peaks = [3usize, 7, 12, 20];
            let frames: Vec<Vec<f32>> = (0..peaks.len())
                .map(|pi| {
                    let center = peaks[pi] as f32;
                    frame_additive(|h| {
                        let d = (h as f32 - center).abs();
                        let base = 1.0 / h as f32;
                        base * (-0.25 * d).exp() + base * 0.15
                    })
                })
                .collect();
            tables.push(Wavetable::from_frames("Vox Formants", frames));
        }

        // --- "Digital" tables built from mixed odd/even harmonic recipes ---
        {
            let frames: Vec<Vec<f32>> = (0..12)
                .map(|i| {
                    let t = i as f32 / 11.0;
                    frame_additive(|h| {
                        let odd = if h % 2 == 1 { 1.0 } else { t };
                        let phase_ripple = (h as f32 * 1.7).sin() * 0.3 + 0.7;
                        odd * phase_ripple / h as f32
                    })
                })
                .collect();
            tables.push(Wavetable::from_frames("Digital Morph", frames));
        }

        // --- Growl / reese-friendly detuned-partials table ---
        {
            let frames: Vec<Vec<f32>> = (0..8)
                .map(|i| {
                    let warp = i as f32 / 7.0;
                    frame_additive_phase(|h| {
                        let amp = 1.0 / (h as f32).powf(0.9);
                        let phase = (h as f32 * (0.3 + warp)).sin() * PI;
                        (amp, phase)
                    })
                })
                .collect();
            tables.push(Wavetable::from_frames("Reese Growl", frames));
        }

        WavetableSet { tables }
    }
}

/// Build a wavetable from a list of complete frames (each already TABLE_SIZE).
fn morph_table(name: &str, frames: &[Vec<f32>]) -> Wavetable {
    Wavetable::from_frames(name, frames.to_vec())
}

// ----- Single-cycle frame generators (all peak-normalized to ~1.0) -----

fn normalize(mut f: Vec<f32>) -> Vec<f32> {
    let peak = f.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    if peak > 1e-9 {
        let g = 1.0 / peak;
        for x in &mut f {
            *x *= g;
        }
    }
    f
}

fn frame_sine() -> Vec<f32> {
    (0..TABLE_SIZE)
        .map(|i| (2.0 * PI * i as f32 / TABLE_SIZE as f32).sin())
        .collect()
}

/// Additive frame: `amp(h)` gives the amplitude of harmonic `h` (1-indexed).
fn frame_additive<F: Fn(usize) -> f32>(amp: F) -> Vec<f32> {
    let max_h = TABLE_SIZE / 2;
    let mut out = vec![0.0f32; TABLE_SIZE];
    for h in 1..=max_h {
        let a = amp(h);
        if a.abs() < 1e-6 {
            continue;
        }
        for (i, s) in out.iter_mut().enumerate() {
            *s += a * (2.0 * PI * h as f32 * i as f32 / TABLE_SIZE as f32).sin();
        }
    }
    normalize(out)
}

/// Additive frame with per-harmonic phase: `f(h) -> (amp, phase)`.
fn frame_additive_phase<F: Fn(usize) -> (f32, f32)>(f: F) -> Vec<f32> {
    let max_h = TABLE_SIZE / 2;
    let mut out = vec![0.0f32; TABLE_SIZE];
    for h in 1..=max_h {
        let (a, ph) = f(h);
        if a.abs() < 1e-6 {
            continue;
        }
        for (i, s) in out.iter_mut().enumerate() {
            *s += a * (2.0 * PI * h as f32 * i as f32 / TABLE_SIZE as f32 + ph).sin();
        }
    }
    normalize(out)
}

fn frame_saw() -> Vec<f32> {
    frame_additive(|h| 1.0 / h as f32)
}

fn frame_square() -> Vec<f32> {
    frame_additive(|h| if h % 2 == 1 { 1.0 / h as f32 } else { 0.0 })
}

fn frame_triangle() -> Vec<f32> {
    frame_additive_phase(|h| {
        if h % 2 == 1 {
            let sign = if (h / 2) % 2 == 0 { 1.0 } else { -1.0 };
            (sign / (h * h) as f32, 0.0)
        } else {
            (0.0, 0.0)
        }
    })
}

/// Band-limited pulse of a given duty cycle (0..1) via harmonic series.
fn frame_pulse(duty: f32) -> Vec<f32> {
    let d = duty.clamp(0.02, 0.98);
    frame_additive_phase(|h| {
        let a = (2.0 / (h as f32 * PI)) * (PI * h as f32 * d).sin();
        (a.abs(), if a >= 0.0 { 0.0 } else { PI })
    })
}
