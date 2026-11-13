//! ⛔ **Sample mode** (TASK-664): the oscillator's own sample, played through the
//! [`super::player`] — start, end, loop points and their crossfade, the six loop modes, slices,
//! the speed and its tempo lock, reverse — at the note's pitch over the sample's root.
//!
//! The sample arrives through the oscillator's file slot (`osc1_sample` …), its edits and root
//! and slices through the `SMPL` section; the device builds a [`Source`] from both off the
//! audio thread and hands it in here ([`SampleKind::set_source`]).

use std::sync::Arc;

use wavelyne_wavetable::osc::{OscFrame, OscKind, Start};

use super::player::{Player, Sound};
use super::source::Source;

/// ⛔ The Sample kind, for every voice of one oscillator.
#[derive(Default)]
pub struct SampleKind {
    /// What it plays, if anything.
    source: Option<Arc<Source>>,
    /// The read heads.
    player: Player,
    /// How many voices it was prepared for.
    voices: usize,
}

impl SampleKind {
    /// ⛔ **What it plays from now on.** Off the audio thread: every voice stops, and the source
    /// it replaces is handed back to be dropped there.
    pub fn set_source(&mut self, source: Option<Arc<Source>>) -> Option<Arc<Source>> {
        self.player.reset();
        std::mem::replace(&mut self.source, source)
    }

    /// What it plays.
    #[must_use]
    pub fn source(&self) -> Option<&Arc<Source>> {
        self.source.as_ref()
    }

    /// ⚠ How many voices it holds — for the tests that its room is made off the thread.
    #[must_use]
    pub const fn voices(&self) -> usize {
        self.voices
    }
}

impl OscKind for SampleKind {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.player.prepare(voices);
        self.voices = voices;
    }

    fn reset(&mut self) {
        self.player.reset();
    }

    fn start(&mut self, voice: usize, start: &Start) {
        self.player.start(voice, start);
    }

    fn render(&mut self, voice: usize, frame: &OscFrame<'_>, left: &mut [f64], right: &mut [f64]) {
        let Some(source) = self.source.as_deref() else {
            return;
        };
        let sound = Sound {
            levels: &source.levels,
            root: source.root,
            slices: &source.slices,
        };
        self.player.render(voice, frame, &sound, left, right);
    }

    fn is_silent(&self) -> bool {
        self.source.is_none()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
