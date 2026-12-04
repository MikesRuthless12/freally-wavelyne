//! ⛔ **Sample mode's placeholder** — silence, for an engine no device has installed into.
//!
//! ▶ The real kind (TASK-664) reads `wavelyne_dsp::sample`'s band-limited head and
//! `SampleData`, so it is `wavelyne_dsp::devices::wavetable::kinds::sample::SampleKind`,
//! installed by the device with `Engine::set_kind`. Its controls are [`crate::params::sample`];
//! its data (root, slices, edits) the state blob's `SMPL` section ([`crate::state::sample`]).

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
