//! ⛔ **The noise source's player** (TASK-661): a colour from [`crate::noise::Bank`] read at a
//! rate, from a start, once or looped, the right channel half a buffer on from the left so the
//! two are uncorrelated.

use crate::noise::{Bank, Random, LENGTH};

use super::Ramp;

/// One voice's place in its buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    /// Where it reads, in samples.
    position: f64,
    /// Whether a one-shot has run out.
    done: bool,
}

/// ⛔ The noise player, for every voice.
#[derive(Clone, Debug, Default)]
pub struct NoisePlayer {
    /// One place per voice.
    places: Vec<Place>,
}

/// What a segment of noise is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseFrame {
    /// Where the segment starts within its tick.
    pub offset: usize,
    /// The read rate, in buffer samples an output sample.
    pub rate: Ramp,
    /// Loop, or play once.
    pub looped: bool,
}

/// One sample of `buffer` at `position`, linearly between its neighbours, wrapping.
#[inline]
fn sample(buffer: &[f32], position: f64) -> f64 {
    let len = buffer.len();
    if len == 0 || !position.is_finite() {
        return 0.0;
    }
    let span = len as f64;
    // ⚠ The player keeps its place inside the buffer; the right channel reads half a buffer on.
    let wrapped = if position >= span {
        position - span
    } else if position < 0.0 {
        position + span
    } else {
        position
    };
    if !(0.0..span).contains(&wrapped) {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = (wrapped as usize).min(len - 1);
    let fraction = wrapped - whole as f64;
    let a = f64::from(buffer[whole]);
    let b = f64::from(buffer[(whole + 1) % len]);
    (b - a) * fraction + a
}

impl NoisePlayer {
    /// ⛔ Room for `voices` voices. Off the audio thread.
    pub fn prepare(&mut self, voices: usize) {
        self.places = vec![Place::default(); voices];
    }

    /// Every voice back to the start.
    pub fn reset(&mut self) {
        self.places.fill(Place::default());
    }

    /// ⛔ A voice starts at `start` (`0 ..= 1` of the buffer) plus `random` of a seeded draw.
    pub fn start(&mut self, voice: usize, start: f64, random: f64, seed: u64) {
        if let Some(place) = self.places.get_mut(voice) {
            let mut draw = Random::new(seed ^ 0x6E01_5E00);
            let at = random
                .clamp(0.0, 1.0)
                .mul_add(draw.unit(), start.clamp(0.0, 1.0));
            place.position = (at - at.floor()) * LENGTH as f64;
            place.done = false;
        }
    }

    /// ⛔ **ADD one voice's segment**, unit level, stereo. The audio thread.
    pub fn render(
        &mut self,
        voice: usize,
        buffer: &[f32],
        frame: &NoiseFrame,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let Some(place) = self.places.get_mut(voice) else {
            return;
        };
        let half = (LENGTH / 2) as f64;
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            if place.done {
                return;
            }
            *l += sample(buffer, place.position);
            *r += sample(buffer, place.position + half);
            let step = frame.rate.at(frame.offset + i).clamp(0.0, 64.0);
            place.position += step;
            if place.position >= LENGTH as f64 {
                if frame.looped {
                    place.position -= LENGTH as f64;
                } else {
                    place.done = true;
                }
            }
        }
    }

    /// The colour's buffer from the bank. ⚠ A convenience for the engine's one call.
    #[must_use]
    pub fn buffer(bank: &Bank, colour: usize) -> &[f32] {
        bank.buffer(crate::noise::Colour::from_index(colour))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_one_shot_stops_and_a_loop_runs_on() {
        let bank = crate::noise::bank();
        let buffer = NoisePlayer::buffer(&bank, 0);
        let mut player = NoisePlayer::default();
        player.prepare(1);
        player.start(0, 0.99, 0.0, 1);
        let frame = |looped| NoiseFrame {
            offset: 0,
            rate: Ramp::hold(4.0),
            looped,
        };
        let mut left = vec![0.0; 2_000];
        let mut right = vec![0.0; 2_000];
        player.render(0, buffer, &frame(false), &mut left, &mut right);
        assert!(left[..100].iter().any(|x| *x != 0.0));
        assert!(left[1_500..].iter().all(|x| *x == 0.0));
        player.start(0, 0.99, 0.0, 1);
        let mut left = vec![0.0; 2_000];
        let mut right = vec![0.0; 2_000];
        player.render(0, buffer, &frame(true), &mut left, &mut right);
        assert!(left[1_500..].iter().any(|x| *x != 0.0));
        // ⚠ The two sides differ.
        assert!(left.iter().zip(&right).any(|(a, b)| (a - b).abs() > 1e-3));
    }
}
