//! ⛔ **The metronome's voice.**
//!
//! ⛔ **The clicks were computed and thrown away.** `Transport::advance` has
//! collected sample-accurate [`Click`]s since Phase 2 and **nothing outside
//! `transport.rs` had ever read a `BlockTimeline`** — so `set_metronome` had no
//! callers, the count-in was silent, and a producer who asked for four bars in
//! got four bars of nothing to count against. Trap 8 in its purest form: every
//! piece built, every piece tested, the feature absent.
//!
//! ⛔ **Mixed after the graph, never into it.** A metronome is a monitoring aid.
//! Through the mixer it would follow the master fader, be caught by the master
//! meters, and — the one that matters — a producer who muted the master to hear
//! their own headphone cue would lose the count they were singing against. The
//! take is written from the INPUT, so the click cannot reach the recording
//! whichever path it takes; this is about what a producer hears.
//!
//! ⚠ **Nothing here allocates or locks.** `tests/audio_thread.rs` is watching.

use crate::transport::Click;

/// How long one click sounds, in seconds.
///
/// ⚠ Short enough not to smear into the next sixteenth at 999 BPM — a beat
/// there is 60 ms — and long enough to have a pitch rather than a tick.
const LENGTH_SECONDS: f32 = 0.030;

/// The downbeat's pitch, in hertz. ⚠ Different sound, not a louder one.
const ACCENT_HZ: f32 = 1_600.0;

/// Every other beat's pitch.
const BEAT_HZ: f32 = 1_000.0;

/// How loud a click is at its peak.
///
/// ⚠ **Under a take, not over it.** A metronome that competes with the vocal is
/// one a producer turns off, and a count-in they cannot hear is the bug this
/// module exists to fix — so it is audible and it is not the loudest thing in
/// the room.
const PEAK: f32 = 0.22;

/// ⛔ **One voice, retriggered.**
///
/// ⚠ Retriggering rather than mixing two voices is deliberate: two clicks close
/// enough to overlap are a tempo nobody counts against, and the newer one is the
/// one the producer is listening for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Metronome {
    /// Where the sine is, in radians.
    phase: f32,
    /// How far the phase moves per sample.
    step: f32,
    /// Samples left in this click.
    left: u32,
    /// How long this click started out, so the envelope knows where it is.
    length: u32,
}

impl Metronome {
    /// A silent voice.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: 0.0,
            step: 0.0,
            left: 0,
            length: 0,
        }
    }

    /// Starts a click.
    fn strike(&mut self, accent: bool, sample_rate: u32) {
        let rate = if sample_rate == 0 {
            48_000
        } else {
            sample_rate
        };
        #[allow(clippy::cast_precision_loss)]
        let length = (LENGTH_SECONDS * rate as f32) as u32;
        let hz = if accent { ACCENT_HZ } else { BEAT_HZ };
        #[allow(clippy::cast_precision_loss)]
        {
            self.step = std::f32::consts::TAU * hz / rate as f32;
        }
        self.phase = 0.0;
        self.length = length.max(1);
        self.left = self.length;
    }

    /// Whether a click is still sounding.
    #[must_use]
    pub const fn ringing(&self) -> bool {
        self.left > 0
    }

    /// ⛔ **Adds the block's clicks to an interleaved output buffer.**
    ///
    /// ⚠ It walks frames rather than clicks, because a click that started in a
    /// previous block has to keep ringing through this one — a voice that only
    /// rendered from its own trigger point would cut every click at the block
    /// boundary, which is a tick at 512 frames and a click at 4 096.
    pub fn mix(
        &mut self,
        out: &mut [f32],
        channels: usize,
        frames: usize,
        clicks: &[Click],
        sample_rate: u32,
    ) {
        if channels == 0 {
            return;
        }
        let mut next = 0;
        for frame in 0..frames {
            // ⚠ A `while`, not an `if`: two clicks on one frame would otherwise
            // leave the second to fire on the next frame and drift.
            while next < clicks.len() && clicks[next].frame == frame {
                self.strike(clicks[next].accent, sample_rate);
                next += 1;
            }
            if self.left == 0 {
                continue;
            }

            #[allow(clippy::cast_precision_loss)]
            let progress = 1.0 - (self.left as f32 / self.length as f32);
            // ⚠ Squared, so it decays like something struck rather than fading
            // out linearly — a linear tail is what makes a click sound like a
            // beep.
            let fall = (1.0 - progress) * (1.0 - progress);
            let value = self.phase.sin() * fall * PEAK;
            self.phase += self.step;
            if self.phase > std::f32::consts::TAU {
                self.phase -= std::f32::consts::TAU;
            }
            self.left -= 1;

            // ⚠ Every device lane, at the same level: a metronome that is
            // panned is one a producer hears in one ear.
            let base = frame * channels;
            for lane in 0..channels {
                if let Some(sample) = out.get_mut(base + lane) {
                    *sample += value;
                }
            }
        }
    }
}
