//! ⛔⛔ **TONE — harmonics that carry the low end where there is none** (TASK-607; PRD FR-195;
//! TASK-600 (e): four characters).
//!
//! A generated sub is clean, and a phone's speaker or an earbud plays almost none of it. Tone
//! saturates the whole processed signal — the source and the subs together, so they cohere — and
//! the harmonics it makes are what a small speaker plays, and what the ear rebuilds the sub from.
//!
//! | Character | The curve | Its harmonics |
//! |---|---|---|
//! | **Tube** | `tanh` with a bias, its resting value taken out | the second and the third, warm |
//! | **Tape** | a soft `atan`, its top rolled off at 9 kHz | odd, gentle, the top softened |
//! | **Transistor** | a cubic knee | odd, a harder edge |
//! | **Rectifier** | the signal plus a share of its smoothed absolute value | a strong second: the octave a phone hears |
//!
//! **Amount** drives it harder (to 18 dB into the curve) and mixes more of it, with a make-up that
//! keeps a −12 dBFS sine at its level. Tube, Tape and Transistor run the product's one shaper
//! (`crate::shaper`, first-order antiderivative anti-aliasing); **Oversample** runs all four at 4×
//! through its one oversampler (`crate::oversample`), its latency declared. A DC blocker follows,
//! for the bias and the rectifier.
//!
//! ⛔ **At an Amount of 0, with Oversample off, the signal leaves untouched to the last bit** —
//! only the blocker runs, unheard, so it is warm when Tone comes in. ⛔ And the blocker comes in
//! and goes out over the device's switch time: put in or taken out in one sample, a 5 Hz
//! high-pass's phase on a bass is a step of a tenth of it (`tones_blocker_switches_at_nothing_…`).

use crate::device::CHANNELS;
use crate::devices::Smoothed;
use crate::filter::{DcBlocker, OnePole};
use crate::oversample::Oversampler;
use crate::shaper::{self, Curve, Shaper};

use super::SWITCH_S;

/// Which curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Character {
    /// Asymmetric `tanh`.
    Tube,
    /// Soft `atan`, rolled off.
    Tape,
    /// Cubic knee.
    Transistor,
    /// The octave up.
    Rectifier,
}

/// The oversampling factor when Oversample is on.
pub(crate) const FACTOR: usize = 4;
/// The level the make-up holds, linear (−12 dBFS).
const REFERENCE: f64 = 0.25;
/// Tube's bias.
const TUBE_BIAS: f64 = 0.2;
/// The rectifier's share of the absolute value, and the absolute value's smoothing.
const RECTIFY: f64 = 0.7;
const RECTIFY_SOFT: f64 = 1e-4;
/// Tape's top, Hz.
const TAPE_TOP_HZ: f64 = 9_000.0;
/// The most drive, linear (18 dB).
const MOST_DRIVE: f64 = 7.943;
/// The DC blocker's corner, Hz.
const DC_HZ: f64 = 5.0;

/// The rectifier's curve.
#[inline]
fn rectified(x: f64) -> f64 {
    RECTIFY.mul_add(x.mul_add(x, RECTIFY_SOFT).sqrt() - RECTIFY_SOFT.sqrt(), x)
}

/// ⛔ **Where a character's curve rests in silence**: Tube's at its bias, the others at 0. A
/// shaper's history is put here (`Shaper::prime`), never left at 0 under a curve run at the bias —
/// whose first anti-aliased sample out of silence was then −0.03 (the gate suite's
/// `no_device_makes_a_sound_out_of_silence`, red first).
fn rest(character: Character) -> f64 {
    if character == Character::Tube {
        TUBE_BIAS
    } else {
        0.0
    }
}

/// A character's curve at a point, without anti-aliasing — for the make-up only.
fn curve(character: Character, x: f64) -> f64 {
    match character {
        Character::Tube => (x + TUBE_BIAS).tanh() - TUBE_BIAS.tanh(),
        Character::Tape => Curve::Arctan.evaluate(x),
        Character::Transistor => Curve::Cubic.evaluate(x),
        Character::Rectifier => rectified(x),
    }
}

/// The drive into the curve at `amount` (0 … 1).
fn drive_at(amount: f64) -> f64 {
    1.0 + (MOST_DRIVE - 1.0) * amount
}

/// The make-up after the curve at `drive`: what brings the reference level back to itself.
fn makeup_at(character: Character, drive: f64) -> f64 {
    let at_reference = curve(character, drive * REFERENCE).abs();
    if at_reference > 1e-9 {
        REFERENCE / at_reference
    } else {
        1.0
    }
}

/// ⛔ **Tone.**
pub(crate) struct Tone {
    rate: f64,
    character: Character,
    amount: f64,
    oversample: bool,
    /// ⛔⛔ **Amount, gliding** over the device's switch time, at the rate the curve runs at: a
    /// fix found when Light was retired (2026-12-07). Amount jumped the moment the control moved,
    /// so a move from full to nothing put the shaped wave and the plain one side by side in one
    /// sample (a step of 0.147 on the test bass at Best, where its own largest is 0.024). With
    /// Light's zero latency the test's switch happened to fall where the two all but met, and it
    /// passed by luck. The drive and the make-up follow the glide, sample by sample.
    glide: Smoothed,
    oversamplers: [Oversampler; CHANNELS],
    shapers: [Shaper; CHANNELS],
    dc: [DcBlocker; CHANNELS],
    /// Tape's roll-off, at the rate the curve runs at: 1×, or the oversampled while Oversample is
    /// on.
    tape: [OnePole; CHANNELS],
    max_block: usize,
    /// ⛔ How much of the DC blocker is heard, 0 … 1: in while Amount is above 0, out at 0, over the
    /// device's switch time.
    blocker: Smoothed,
    /// Per channel, the last input the curve was handed (driven, before any bias): a change of
    /// character primes the shapers there, so the next anti-aliased sample is never an average
    /// across the bias.
    last_driven: [f64; CHANNELS],
    /// Whether the curve ran in the last block. ⚠ One that starts again primes its shapers at the
    /// first sample it is handed, never at what it last saw before it stopped.
    curving: bool,
}

impl Tone {
    /// ⚠ Allocates (the oversamplers): off the audio thread.
    pub(crate) fn new(rate: f64, max_block: usize) -> Self {
        let max_block = max_block.max(1);
        let mut tone = Self {
            rate,
            character: Character::Tube,
            amount: 0.0,
            oversample: false,
            glide: Smoothed::seconds(0.0, SWITCH_S),
            oversamplers: [
                Oversampler::new(FACTOR, max_block),
                Oversampler::new(FACTOR, max_block),
            ],
            shapers: [Shaper::new(Curve::Tanh), Shaper::new(Curve::Tanh)],
            dc: [DcBlocker::new(DC_HZ, rate), DcBlocker::new(DC_HZ, rate)],
            tape: [OnePole::new(TAPE_TOP_HZ, rate); CHANNELS],
            max_block,
            blocker: Smoothed::seconds(0.0, SWITCH_S),
            last_driven: [0.0; CHANNELS],
            curving: false,
        };
        tone.blocker.prepare(rate);
        tone.glide.prepare(rate);
        tone.set(Character::Tube, 0.0, false);
        tone.reset();
        tone
    }

    /// Its controls: the character, Amount (0 … 1) and Oversample.
    pub(crate) fn set(&mut self, character: Character, amount: f64, oversample: bool) {
        if character != self.character {
            let shape = match character {
                Character::Tape => Curve::Arctan,
                Character::Transistor => Curve::Cubic,
                Character::Tube | Character::Rectifier => Curve::Tanh,
            };
            // ⛔ Tube runs its shapers at the bias and the Rectifier does not run them at all: a
            // change of character primes them where the last input leaves the new curve, so the
            // next anti-aliased sample is never an average across the bias
            // (`tube_makes_no_sound_out_of_silence`, red first).
            for (shaper, last) in self.shapers.iter_mut().zip(self.last_driven) {
                shaper.set_curve(shape);
                shaper.prime(last + rest(character));
            }
        }
        if oversample != self.oversample {
            // ⛔ Back on, the oversamplers start empty: they kept the filters' history of the
            // passage before they went off, and played its tail out of silence
            // (`oversample_back_on_never_leaks_what_it_last_oversampled`, red first). ⚠ A fill,
            // nothing allocated: this runs on the audio thread.
            if oversample {
                for over in &mut self.oversamplers {
                    over.reset();
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let at = if oversample {
                self.rate * FACTOR as f64
            } else {
                self.rate
            };
            for tape in &mut self.tape {
                tape.set_frequency(TAPE_TOP_HZ, at);
            }
            self.glide.prepare(at);
        }
        self.character = character;
        self.amount = amount.clamp(0.0, 1.0);
        self.oversample = oversample;
        self.glide.set(self.amount);
        self.blocker.set(self.blocker_share());
    }

    /// Where the blocker's fade goes: heard while Amount is above 0.
    fn blocker_share(&self) -> f64 {
        if self.amount > 0.0 {
            1.0
        } else {
            0.0
        }
    }

    /// ⛔ The blocker where Amount puts it, now — for a rebuild handed its saved values (CRD16),
    /// never during play.
    pub(crate) fn settle(&mut self) {
        self.glide.jump(self.amount);
        self.blocker.jump(self.blocker_share());
    }

    /// Whether the curve runs at all.
    fn curves(&self) -> bool {
        self.amount > 0.0 || !self.glide.rests_at(0.0) || self.oversample
    }

    /// ⛔ **How late it makes the signal**, samples (rounded): the oversampler's round trip.
    pub(crate) fn latency(oversample: bool) -> usize {
        if oversample {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = (2.0 * Oversampler::kernel_latency_at(FACTOR)).round() as usize;
            samples
        } else {
            0
        }
    }

    pub(crate) fn reset(&mut self) {
        for over in &mut self.oversamplers {
            over.reset();
        }
        for shaper in &mut self.shapers {
            shaper.prime(rest(self.character));
        }
        self.last_driven = [0.0; CHANNELS];
        for dc in &mut self.dc {
            dc.reset();
        }
        for tape in &mut self.tape {
            tape.reset();
        }
    }

    /// ⛔ **One block, in place** — in pieces no longer than the oversampler was built for.
    pub(crate) fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        let frames = left.len().min(right.len());
        let lanes = [&mut left[..frames], &mut right[..frames]];
        let curving = self.curves();
        let fresh = curving && !self.curving;
        self.curving = curving;
        if !curving && self.blocker.rests_at(0.0) {
            // ⛔ At rest: untouched to the last bit, the blocker warmed on what passes, unheard.
            for (dc, lane) in self.dc.iter_mut().zip(lanes) {
                for x in lane.iter() {
                    let _ = dc.process(*x);
                }
            }
            return;
        }
        // ⚠ Each channel walks the same stretch of the blocker's fade, and of Amount's glide.
        let (blocker, glide) = (self.blocker, self.glide);
        for (channel, lane) in lanes.into_iter().enumerate() {
            self.blocker = blocker;
            self.glide = glide;
            let mut first = fresh;
            for piece in lane.chunks_mut(self.max_block) {
                if curving {
                    self.curve(channel, piece, first);
                }
                first = false;
                self.block_dc(channel, piece);
            }
        }
    }

    /// One channel's piece through the curve. `fresh`: the curve did not run in the last block,
    /// so its shapers are primed at this piece's first sample.
    fn curve(&mut self, channel: usize, piece: &mut [f64], fresh: bool) {
        let character = self.character;
        let shaper = &mut self.shapers[channel];
        if fresh {
            if let Some(first) = piece.first() {
                shaper.prime(first.mul_add(drive_at(self.glide.now()), rest(character)));
            }
        }
        let tape = &mut self.tape[channel];
        let last = &mut self.last_driven[channel];
        let glide = &mut self.glide;
        let mut kernel = |samples: &mut [f64]| {
            for x in samples.iter_mut() {
                let amount = glide.advance();
                let drive = drive_at(amount);
                let makeup = makeup_at(character, drive);
                let driven = *x * drive;
                *last = driven;
                let shaped = match character {
                    Character::Tube => shaper::with_bias(shaper, driven, TUBE_BIAS),
                    Character::Tape => tape.process(shaper.process(driven)),
                    Character::Transistor => shaper.process(driven),
                    Character::Rectifier => rectified(driven),
                } * makeup;
                *x += amount * (shaped - *x);
            }
        };
        if self.oversample {
            // ⚠ A piece is never longer than the oversampler's block: `process` cut it so.
            let _ = self.oversamplers[channel].run(piece, &mut kernel);
        } else {
            kernel(piece);
        }
    }

    /// ⛔ One channel's piece through the DC blocker, at the share its fade has reached. ⚠ Only a
    /// curve that bends leaves an offset; at an Amount of nothing the blocker would only turn the
    /// lows, so it is heard only while Amount is above 0 — and ticked always, so it comes in warm.
    fn block_dc(&mut self, channel: usize, piece: &mut [f64]) {
        let dc = &mut self.dc[channel];
        for x in piece.iter_mut() {
            let blocked = dc.process(*x);
            let share = self.blocker.advance();
            if share == 1.0 {
                *x = blocked;
            } else if share > 0.0 {
                *x = share.mul_add(blocked - *x, *x);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Character, Tone};

    const RATE: f64 = 48_000.0;

    /// A 55 Hz sine at 0.4, `n` samples on from sample `from`.
    fn sine(from: usize, n: usize) -> Vec<f64> {
        (from..from + n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f64 / RATE;
                0.4 * (core::f64::consts::TAU * 55.0 * t).sin()
            })
            .collect()
    }

    /// `left` and `right` the same, through `tone` in 128-sample blocks.
    fn through(tone: &mut Tone, signal: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(signal.len());
        for block in signal.chunks(128) {
            let (mut l, mut r) = (block.to_vec(), block.to_vec());
            tone.process(&mut l, &mut r);
            out.extend_from_slice(&l);
        }
        out
    }

    /// ⛔⛔ **OVERSAMPLE BACK ON NEVER LEAKS WHAT IT LAST OVERSAMPLED** — M11's review. ▶ Tone's
    /// oversamplers kept their filters' history when Oversample went off, so turning it back on
    /// played the tail of the passage from before, out of silence. Against a Tone that played
    /// the same passage without oversampling: the first samples back must be no louder.
    #[test]
    fn oversample_back_on_never_leaks_what_it_last_oversampled() {
        let run = |oversampled_first: bool| {
            let mut tone = Tone::new(RATE, 128);
            tone.set(Character::Transistor, 1.0, oversampled_first);
            tone.settle();
            let _ = through(&mut tone, &sine(0, 4_800));
            tone.set(Character::Transistor, 1.0, false);
            let _ = through(&mut tone, &vec![0.0; 4_800]);
            tone.set(Character::Transistor, 1.0, true);
            let back = through(&mut tone, &vec![0.0; 256]);
            back.iter().fold(0.0_f64, |most, x| most.max(x.abs()))
        };
        let (stale, clean) = (run(true), run(false));
        assert!(
            stale <= clean + 1e-4,
            "⛔ Oversample back on played {stale:.5} out of silence, where a Tone that never \
             oversampled the passage plays {clean:.5}"
        );
    }
}
