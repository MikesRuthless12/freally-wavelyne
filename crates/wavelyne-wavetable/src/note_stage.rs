//! ⛔ **The note stage: what happens to the notes before the voices hear them** — the seam the
//! arpeggiator and the clip sequencer fill (TASK-670).
//!
//! ▶ The engine hands every block's events to its [`NoteStage`] first and plays what comes out.
//! The stage reads the transport (`event::Transport`: tempo, the beat the block starts on,
//! whether it rolls), so a pattern lands sample-accurately on the song's grid; it writes into a
//! bounded buffer and says when it ran out of room ([`crate::event::EventBuffer::overflowed`]).
//!
//! ⚠ **A stage that holds notes past the block** (an arpeggio's steps) keeps them itself and
//! emits each in the block it falls in; it must let every note up on an all-off.
//!
//! Until TASK-670, [`PassThrough`]: every event as it came.

use crate::event::{EventBuffer, TimedEvent, Transport};

/// ⛔⛔ **What turns the played notes into the notes the voices hear.**
pub trait NoteStage: Send {
    /// Size anything it keeps. Off the audio thread.
    fn prepare(&mut self, rate: f64, max_block: usize);
    /// Forget every held note and pattern position.
    fn reset(&mut self);
    /// ⛔ **One block**: `input` (in time order, frames within `frames`) to `output`, in time
    /// order. The audio thread: no allocation.
    fn process(
        &mut self,
        input: &[TimedEvent],
        output: &mut EventBuffer,
        frames: usize,
        transport: &Transport,
    );
    /// For handing a stage its patterns off the audio thread: the device downcasts. `self`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// ⛔ Every event, unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct PassThrough;

impl NoteStage for PassThrough {
    fn prepare(&mut self, _rate: f64, _max_block: usize) {}

    fn reset(&mut self) {}

    fn process(
        &mut self,
        input: &[TimedEvent],
        output: &mut EventBuffer,
        _frames: usize,
        _transport: &Transport,
    ) {
        for event in input {
            if !output.push(*event) {
                break;
            }
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::NoteEvent;

    #[test]
    fn the_pass_through_passes_everything_through() {
        let input = [
            TimedEvent::at(0, NoteEvent::AllOff),
            TimedEvent::at(5, NoteEvent::ModWheel(0.5)),
        ];
        let mut output = EventBuffer::with_capacity(8);
        PassThrough.process(&input, &mut output, 64, &Transport::default());
        assert_eq!(output.as_slice(), &input);
    }
}
