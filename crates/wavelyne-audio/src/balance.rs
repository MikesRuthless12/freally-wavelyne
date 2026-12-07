//! ⛔⛔ **THE AUDIO ↔ MIDI BALANCE, AS THE ENGINE HEARS IT** — TASK-393B (owner,
//! 2026-11-02, TASK-390: the sheet tray's slider blends the project's audio
//! tracks against its MIDI tracks — left only the audio, right only the MIDI,
//! the centre both at full).
//!
//! # ⛔ A listening aid, never a fader, and never in an export
//!
//! ▶ The balance is the project's one number (`wavelyne_project`'s
//! `ProjectField::AudioMidiBalance`), and nothing writes it into a track's
//! fader. ⚠ The engine applies it as ONE stage where each track's signal
//! leaves its devices (`Mixer::to_graph`), so the track's fader, its sends and
//! a side-chain key taken from it all hear one decision — a [`Side`] the mixer
//! projection gives every audio and MIDI track (`Channel::balance`), and a
//! [`Balance`] the LIVE publish attaches to the plan (`RenderPlan::set_balance`).
//!
//! ⛔⛔ **An export does not hear it.** A bounce, a stem, a freeze and a drag
//! build their plans and never attach a [`Balance`], so every side plays at
//! unity there: the owner's expectation that the slider is a listening aid,
//! and the rule every other monitoring control in the product keeps — what is
//! written to disk is the mix, not what the producer was listening to it with.
//!
//! # ⛔ Heard at once, and never a click
//!
//! ▶ The slider is dragged, and a drag moves the target many times a second.
//! ⚠ The target is an atomic the seam writes and the audio thread reads once a
//! block — no plan is rebuilt to hear it — and the audio thread GLIDES each
//! side toward its target at most [`GLIDE_SECONDS`] for the whole travel: a
//! step from one end to the other is a ramp over a few blocks, sample by
//! sample, never a jump. ⚠ Where each side stands is the plan's and is handed
//! on at a swap (`RenderPlan::take_over`), so a rebuild mid-glide carries on
//! from where it was.
//!
//! ⛔ **Nothing here allocates on the audio thread**: an `AtomicU32` and a pair
//! of floats.

use std::sync::atomic::{AtomicU32, Ordering};

/// ⛔ **How long the whole travel — full to silent — takes to glide**, in
/// seconds. ⚠ Long enough that a step from one end to the other is a fade a
/// listener hears as one (not a click), short enough that a drag is heard at
/// once: the strip's own knobs glide over 30 ms.
pub const GLIDE_SECONDS: f64 = 0.02;

/// ⛔ **Which side of the balance a track is on** — what the slider blends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// A track of recorded audio: heard alone at −1.
    Audio,
    /// A track of notes through an instrument: heard alone at +1.
    Midi,
}

impl Side {
    /// Its index into a pair of `[audio, midi]`.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Audio => 0,
            Self::Midi => 1,
        }
    }
}

/// ⛔⛔ **WHAT EACH SIDE IS MULTIPLIED BY AT A BALANCE** — `[audio, midi]`.
///
/// ⚠ The owner's three points, and straight lines between them: −1 is the
/// audio at full and the MIDI silent, 0 is both at full, +1 the MIDI at full
/// and the audio silent. ⚠ Trusts its input: the travel is held at the model's
/// door (`ops::set_audio_midi_balance`) and at the engine's ([`Balance::set`]),
/// and only what [`Balance::get`] answers reaches here.
#[must_use]
pub fn gains(balance: f32) -> [f32; 2] {
    [
        if balance > 0.0 { 1.0 - balance } else { 1.0 },
        if balance < 0.0 { 1.0 + balance } else { 1.0 },
    ]
}

/// ⛔⛔ **THE BALANCE THE PRODUCER IS LISTENING AT** — shared between the seam,
/// which writes it, and the live plan, which reads it once a block.
///
/// ⚠ An `f32` in an `AtomicU32`, relaxed: one number, read whole, and a block
/// that reads the previous value glides to the new one on the next.
#[derive(Debug)]
pub struct Balance {
    bits: AtomicU32,
}

impl Default for Balance {
    fn default() -> Self {
        Self::new()
    }
}

impl Balance {
    /// Both at full.
    #[must_use]
    pub fn new() -> Self {
        Self {
            bits: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    /// ⛔ **Where the producer has the slider.** Off the audio thread. ⚠ Past
    /// the travel is its end, and not a number is the centre — both at full,
    /// the one safe answer: the engine's door, so [`gains`] can trust it.
    pub fn set(&self, balance: f32) {
        let balance = if balance.is_finite() {
            balance.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.bits.store(balance.to_bits(), Ordering::Relaxed);
    }

    /// What it is set to.
    #[must_use]
    pub fn get(&self) -> f32 {
        f32::from_bits(self.bits.load(Ordering::Relaxed))
    }
}

/// ⛔ **One block's glide for each side** — `[audio, midi]`, each `(from, to)`:
/// the multiplier at the block's first frame is a step past `from`, and the
/// last frame's is `to`. ⚠ `(1, 1)` is unity and costs nothing.
pub type Glide = [(f32, f32); 2];

/// Unity on both sides: what a plan with no [`Balance`] plays.
pub const UNITY: Glide = [(1.0, 1.0); 2];

/// ⛔⛔ **MOVES `now` TOWARD `target` FOR ONE BLOCK OF `frames`** and answers
/// the block's glide. ⚠ At most `frames / (GLIDE_SECONDS × rate)` of the travel
/// a block, so a jump of the slider is a ramp sample by sample. Allocates
/// nothing; the audio thread calls it once per block.
#[must_use]
pub fn glide(now: &mut [f32; 2], target: [f32; 2], frames: usize, sample_rate: f64) -> Glide {
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let most = (frames as f64 / (GLIDE_SECONDS * sample_rate.max(1.0))) as f32;
    let mut out = UNITY;
    for (side, slot) in out.iter_mut().enumerate() {
        let from = now[side];
        let to = from + (target[side] - from).clamp(-most, most);
        now[side] = to;
        *slot = (from, to);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_points_the_owner_named() {
        assert_eq!(gains(-1.0), [1.0, 0.0], "only the audio");
        assert_eq!(gains(0.0), [1.0, 1.0], "both at full");
        assert_eq!(gains(1.0), [0.0, 1.0], "only the MIDI");
        assert_eq!(gains(-0.5), [1.0, 0.5]);
    }

    #[test]
    fn a_jump_is_a_glide_never_a_step() {
        let mut now = [1.0, 1.0];
        let block = 128;
        let rate = 48_000.0;
        let mut blocks = 0;
        loop {
            let [_, (from, to)] = glide(&mut now, gains(-1.0), block, rate);
            assert!(
                (to - from).abs() <= 1.0 / (GLIDE_SECONDS as f32 * 48_000.0) * block as f32 + 1e-6,
                "one block moved the MIDI side {from} → {to}"
            );
            blocks += 1;
            if to == 0.0 {
                break;
            }
            assert!(blocks < 100, "the glide never arrived");
        }
        // ⚠ 20 ms of 128-frame blocks at 48 kHz is 7.5 of them.
        assert_eq!(blocks, 8);
        assert_eq!(now, [1.0, 0.0]);
    }

    #[test]
    fn the_shared_balance_clamps_and_reads_back() {
        let balance = Balance::new();
        assert!(balance.get() == 0.0);
        balance.set(-0.25);
        assert!((balance.get() + 0.25).abs() < f32::EPSILON);
        balance.set(4.0);
        assert!((balance.get() - 1.0).abs() < f32::EPSILON);
        balance.set(f32::NAN);
        assert!(balance.get() == 0.0);
    }
}
