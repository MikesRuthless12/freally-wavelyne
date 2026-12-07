//! ⛔ **Spectral mode's placeholder** — silence, until the device installs the real kind.
//!
//! ▶ The spectral kind (TASK-666) needs the crate's one FFT and the studio's YIN, so it lives in
//! the device, `wavelyne_dsp::devices::wavetable::spectral`, and `Wavetable::new` installs it
//! over this placeholder with `Engine::set_kind` (SEAMS.md, *Where code lives*). Its controls are
//! `params::kinds::spectral`, handed to it each tick through `OscKind::controls`; its data is the
//! blob's `SPEC` section (`state::Spectral`: the drawn masks and the patch's image).
//!
//! ⛔ *Patents file, D10* (US 10,430,154, a precaution until the attorney reads it): transients
//! are found **frame by frame** by a broadband onset function (spectral flux with phase
//! deviation), and at a transient frame the phases are re-initialised from the analysis (phase
//! reset). ⛔ Never class individual spectral peaks as tonal or transient into two streams.

use super::{OscFrame, OscKind, Start};

/// Silence: what an engine without the device's spectral kind plays.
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
