//! ⛔ **Granular mode** — a stub that makes silence, for TASK-665's builder to replace.
//!
//! ⚠ Seeded: draw every grain's scatter from the voice's [`super::Start::seed`], never from a
//! clock or a shared generator, so a seed re-renders identically (TASK-665's Verify).
//! `wavelyne_dsp::granular` is the shared grain engine to reuse — which puts the real kind in
//! `wavelyne_dsp::devices::wavetable::kinds`, installed with `Engine::set_kind`. See `SEAMS.md`.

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
