//! ⛔ **Sample mode** — a stub that makes silence, for TASK-664's builder to replace.
//!
//! ⚠ Replace [`SampleOsc`] with the real kind here (or, if it needs `wavelyne_dsp::sample`'s
//! read heads and `SampleData`, write it in `wavelyne_dsp::devices::wavetable::kinds` and
//! install it with `Engine::set_kind`). Its controls go in `params::kinds::SAMPLE_PARAMS`; its
//! data (loop points the controls cannot hold, slices) in the state blob's `SMPL` section
//! (`state::sample`). See `SEAMS.md`.

use super::{OscFrame, OscKind, Start};

/// Silence, until TASK-664.
#[derive(Clone, Copy, Debug, Default)]
pub struct SampleOsc;

impl OscKind for SampleOsc {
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
