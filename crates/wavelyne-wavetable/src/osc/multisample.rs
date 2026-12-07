//! ⛔ **Multisample mode's placeholder** — silence, for an engine no device has installed into.
//!
//! ▶ Multisamples are rendered from Freally MIDI Master's library (`freally_library`, which
//! only `wavelyne_dsp` links), so the real kind (TASK-664) is
//! `wavelyne_dsp::devices::wavetable::kinds::multisample::MultisampleKind`, installed with
//! `Engine::set_kind`. The instrument's id and the zones' layout ride in the `SMPL` section.

use super::{OscFrame, OscKind, Start};

/// Silence, until TASK-664.
#[derive(Clone, Copy, Debug, Default)]
pub struct MultisampleOsc;

impl OscKind for MultisampleOsc {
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
