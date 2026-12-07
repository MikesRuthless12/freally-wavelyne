//! ⛔⛔ **Shimmer: the pitch moved inside the loop** — TASK-651, on the crate's ONE real-time
//! shifter (`crate::shift`, Bass Unison's and Sub's), never a second pitch engine.
//!
//! ▶ Eight of the network's sixteen lines each carry a shifter. What a line gives back on its
//! way round is blended toward itself shifted, so every pass climbs (or falls) by the interval
//! — and the mix spreads what one line shifted into all of them, which is how the shimmer
//! builds. ⚠ Only what goes ROUND is shifted: the first pass is heard as it was played, and at
//! a Feedback of zero there is no shimmer at all, as the reference has it.
//!
//! ⚠ Patents (the M12–M14 patents check (its design-arounds in the roadmap's TASK-620; the write-up is in `freally-private-docs`), *Shimmer*): a pitch shifter in
//! a reverberator's feedback is 1981's lapsed US 4,268,717 and 1984's studio practice; nothing
//! live was found. This is the generic technique, on a two-tap granular shifter.

use crate::fdn::LINES;
use crate::shift::Shifter;

/// How many lines carry a shifter.
pub(super) const SLOTS: usize = 8;

/// ⛔ Which lines they are: two a side in each quarter of the network, so the shift is fed
/// into every block the butterflies mix.
pub(super) const SHIFTED: [usize; SLOTS] = [0, 1, 4, 5, 8, 9, 12, 13];

/// The grain, in seconds: long enough that an octave is smooth, short enough that the shift
/// does not smear a whole beat.
const GRAIN_S: f64 = 0.05;

/// ⛔ How the shimmer moves the pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// No shimmer.
    Off,
    /// Every shifter by the interval (down for a negative one).
    One,
    /// Half up by the interval and half down by it, at once.
    Both,
    /// [`Self::One`], every grain reversed.
    OneSmooth,
    /// [`Self::Both`], every grain reversed.
    BothSmooth,
}

impl Way {
    /// The `Shimmer Mode` control's index as a way.
    pub(super) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::One,
            2 => Self::Both,
            3 => Self::OneSmooth,
            4 => Self::BothSmooth,
            _ => Self::Off,
        }
    }
}

/// One line's shifter and the ring it reads.
#[derive(Clone, Debug)]
struct Slot {
    /// What the line gave back, most recent last.
    ring: Vec<f64>,
    /// Where the next sample goes.
    write: usize,
    /// The two taps.
    shifter: Shifter,
}

/// ⛔ The eight shifters.
#[derive(Clone, Debug)]
pub(super) struct Shimmer {
    /// One a shifted line.
    slots: Vec<Slot>,
    /// The grain, in samples.
    grain: f64,
    /// How it is tuned now.
    way: Way,
    /// The interval it is tuned to, in semitones.
    semitones: f64,
}

impl Shimmer {
    /// ⛔ Sized for `sample_rate`. Allocates: off the audio thread.
    pub(super) fn new(sample_rate: f64) -> Self {
        let grain = (GRAIN_S * sample_rate).round().max(64.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ring = (grain as usize + 8).next_power_of_two();
        Self {
            slots: (0..SLOTS)
                .map(|_| Slot {
                    ring: vec![0.0; ring],
                    write: 0,
                    shifter: Shifter::new(),
                })
                .collect(),
            grain,
            way: Way::Off,
            semitones: 0.0,
        }
    }

    /// Empty every ring.
    pub(super) fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.ring.fill(0.0);
            slot.write = 0;
            slot.shifter.restart();
        }
    }

    /// Whether it is shifting at all.
    pub(super) fn on(&self) -> bool {
        self.way != Way::Off
    }

    /// ⛔ **Tune every shifter.** ⚠ Cheap when nothing moved; a way switched on empties the
    /// rings first, so nothing from before it was off is heard.
    pub(super) fn tune(&mut self, way: Way, semitones: f64) {
        if way == self.way && semitones.to_bits() == self.semitones.to_bits() {
            return;
        }
        if self.way == Way::Off && way != Way::Off {
            self.reset();
        }
        self.way = way;
        self.semitones = semitones;
        let both = matches!(way, Way::Both | Way::BothSmooth);
        let reversed = matches!(way, Way::OneSmooth | Way::BothSmooth);
        for (index, slot) in self.slots.iter_mut().enumerate() {
            // ⚠ Both ways: the first half of the network up, the second half down.
            let cents = if both {
                let up = index < SLOTS / 2;
                semitones.abs() * 100.0 * if up { 1.0 } else { -1.0 }
            } else {
                semitones * 100.0
            };
            if reversed {
                slot.shifter.tune_reversed(cents, self.grain);
            } else {
                slot.shifter.tune(cents, self.grain);
            }
        }
    }

    /// ⛔⛔ **The loop's shimmer, in place**: each shifted line moved `amount` of the way
    /// toward itself shifted. The audio thread: nothing allocated.
    pub(super) fn run(&mut self, state: &mut [f64; LINES], amount: f64) {
        if self.way == Way::Off {
            return;
        }
        let grain = self.grain;
        for (slot, line) in self.slots.iter_mut().zip(SHIFTED) {
            let mask = slot.ring.len() - 1;
            slot.ring[slot.write] = state[line];
            slot.write = (slot.write + 1) & mask;
            let shifted = slot.shifter.read(&slot.ring, slot.write, grain);
            state[line] = amount.mul_add(shifted - state[line], state[line]);
        }
    }
}
