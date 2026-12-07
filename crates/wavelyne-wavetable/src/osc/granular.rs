//! ⛔ **Granular mode's placeholder** — silence, for an engine no device has installed into.
//!
//! ▶ The real kind (TASK-665) reads its grains through Wavelyne Grain Layers' levels and
//! windows in `wavelyne_dsp`, so it is
//! `wavelyne_dsp::devices::wavetable::kinds::granular::GranularKind`, installed with
//! `Engine::set_kind`; every scatter is drawn from the voice's [`super::Start::seed`].

use super::{OscFrame, OscKind, Start};

/// Silence, until TASK-665.
#[derive(Clone, Copy, Debug, Default)]
pub struct GranularOsc;

impl OscKind for GranularOsc {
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
