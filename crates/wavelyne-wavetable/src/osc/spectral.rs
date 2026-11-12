//! ⛔ **Spectral mode** — a stub that makes silence, for TASK-666's builder to replace.
//!
//! ⛔ *Patents file, D10* (US 10,430,154, a precaution until the attorney reads it): transients
//! are found **frame by frame** by a broadband onset function (spectral flux with phase
//! deviation), and at a transient frame the phases are re-initialised from the analysis (phase
//! reset). ⛔ Never class individual spectral peaks as tonal or transient into two streams.
//! `wavelyne_dsp::stft` and `wavelyne_dsp::fft` are the shared transforms to reuse — which
//! puts the real kind in `wavelyne_dsp::devices::wavetable::kinds`, installed with
//! `Engine::set_kind`. See `SEAMS.md`.

use super::{OscFrame, OscKind, Start};

/// Silence, until TASK-666.
#[derive(Clone, Copy, Debug, Default)]
pub struct SpectralOsc;

impl OscKind for SpectralOsc {
    fn prepare(&mut self, _rate: f64, _voices: usize) {}

    fn reset(&mut self) {}

    fn start(&mut self, _voice: usize, _start: &Start) {}

    fn render(
        &mut self,
        _voice: usize,
        _frame: &OscFrame<'_>,
        _left: &mut [f64],
        _right: &mut [f64],
    ) {
    }

    fn is_silent(&self) -> bool {
        true
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
