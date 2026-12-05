//! Zero-delay-feedback state-variable filter (Andrew Simper / Cytomic topology).
//! Stable when modulated, gives LP/BP/HP/notch from one core, with an optional
//! tanh drive stage for analog-ish saturation.

use core::f32::consts::PI;

#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FilterMode {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    Peak,
}

impl Default for FilterMode {
    fn default() -> Self {
        FilterMode::LowPass
    }
}

impl FilterMode {
    pub const ALL: [FilterMode; 5] = [
        FilterMode::LowPass,
        FilterMode::HighPass,
        FilterMode::BandPass,
        FilterMode::Notch,
        FilterMode::Peak,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            FilterMode::LowPass => "LP",
            FilterMode::HighPass => "HP",
            FilterMode::BandPass => "BP",
            FilterMode::Notch => "Notch",
            FilterMode::Peak => "Peak",
        }
    }
}

/// One sample's [`Svf`] coefficients, for a cutoff in Hz and a resonance 0..1.
#[derive(Copy, Clone)]
pub struct SvfCoeffs {
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl SvfCoeffs {
    #[inline]
    pub fn new(cutoff: f32, res: f32, sample_rate: f32) -> Self {
        let fc = cutoff.clamp(15.0, sample_rate * 0.49);
        let g = (PI * fc / sample_rate).tan();
        let k = 2.0 - 1.98 * res.clamp(0.0, 1.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        SvfCoeffs { k, a1, a2, a3 }
    }
}

#[derive(Default, Clone)]
pub struct Svf {
    ic1eq: f32,
    ic2eq: f32,
}

impl Svf {
    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    /// Process one sample. `cutoff` in Hz, `res` 0..1, `drive` 0..1 (extra pre-gain
    /// through a tanh).
    #[inline]
    pub fn process(
        &mut self,
        input: f32,
        cutoff: f32,
        res: f32,
        drive: f32,
        sample_rate: f32,
        mode: FilterMode,
    ) -> f32 {
        self.process_with(
            input,
            &SvfCoeffs::new(cutoff, res, sample_rate),
            drive,
            mode,
        )
    }

    /// [`Self::process`] with the coefficients already worked out, so a stereo
    /// pair pays one `tan` per sample instead of two (the RC mark, 2026-11-12).
    #[inline]
    pub fn process_with(&mut self, input: f32, c: &SvfCoeffs, drive: f32, mode: FilterMode) -> f32 {
        let x = if drive > 1e-4 {
            let d = 1.0 + drive * 6.0;
            (input * d).tanh() / (0.6 + drive)
        } else {
            input
        };
        let SvfCoeffs { k, a1, a2, a3 } = *c;

        let v3 = x - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;

        match mode {
            FilterMode::LowPass => v2,
            FilterMode::BandPass => v1,
            FilterMode::HighPass => x - k * v1 - v2,
            FilterMode::Notch => x - k * v1,
            FilterMode::Peak => 2.0 * v2 - x + k * v1,
        }
    }
}
