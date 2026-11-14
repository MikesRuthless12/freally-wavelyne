//! ⛔⛔ **Where in its cycle a shaper is** — synced to the song from 1/128 to 32 bars (straight,
//! dotted or triplet), free in Hz up to audio rate, or at the played note's pitch; restarted by the
//! song, by MIDI notes or by audio transients; looping, or once with an end it holds (TASK-649).
//!
//! ▶ A synced cycle reads the transport's beat position from the crate's one transport clock
//! (`devices::note::StepClock`): anchored when the transport starts, jumps or changes tempo, and
//! counted in frames between — so a curve lands on the same sample at every block size.
//!
//! ⚠ **Swing and pulse width bend the read position, never the curve**: swing pushes the second
//! step of every pair on a sixteen-step grid late; pulse width moves where the cycle's middle
//! falls. Both are monotonic, so a curve still plays start to end once a cycle.

use super::controls::SYNCS;

/// ⛔ How long a cycle is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cycle {
    /// So many quarter notes, locked to the transport.
    Quarters(f64),
    /// So many cycles a second.
    Hertz(f64),
}

/// The note values, in quarter notes, in [`SYNCS`]' order (each then dotted and triplet). ⚠ The
/// last six are bars, whose length the meter decides.
const NOTE_QUARTERS: [f64; 7] = [
    4.0 / 128.0,
    4.0 / 64.0,
    4.0 / 32.0,
    4.0 / 16.0,
    4.0 / 8.0,
    4.0 / 4.0,
    4.0 / 2.0,
];
/// The bar counts after them.
const BAR_COUNTS: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

/// ⛔⛔ **The cycle [`SYNCS`] position `sync` names** — `rate_hz` when it is Free, `note_hz` when it
/// is the played note, otherwise a note value in quarter notes, a bar `bar_quarters` long.
#[must_use]
pub(crate) fn cycle_of(sync: usize, rate_hz: f64, note_hz: f64, bar_quarters: f64) -> Cycle {
    if sync == 0 {
        return Cycle::Hertz(rate_hz.max(0.0));
    }
    if sync >= SYNCS.len() - 1 {
        return Cycle::Hertz(note_hz.max(0.0));
    }
    let base = (sync - 1) / 3;
    let feel = (sync - 1) % 3;
    let quarters = NOTE_QUARTERS.get(base).copied().unwrap_or_else(|| {
        BAR_COUNTS
            .get(base - NOTE_QUARTERS.len())
            .copied()
            .unwrap_or(1.0)
            * bar_quarters
    });
    let scaled = match feel {
        1 => quarters * 1.5,
        2 => quarters * 2.0 / 3.0,
        _ => quarters,
    };
    Cycle::Quarters(scaled.max(1e-6))
}

/// ⛔ What restarts a shaper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trigger {
    /// Nothing: it follows the song (synced) or runs free.
    Song,
    /// A MIDI note.
    Midi,
    /// An audio transient.
    Audio,
}

impl Trigger {
    /// The trigger a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Midi,
            2 => Self::Audio,
            _ => Self::Song,
        }
    }
}

/// ⛔ **A shaper's timing for one block**, read from its controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Timing {
    /// How long a cycle is.
    pub(crate) cycle: Cycle,
    /// What restarts it.
    pub(crate) trigger: Trigger,
    /// Once per restart, holding at [`Self::end`].
    pub(crate) one_shot: bool,
    /// Where a one-shot stops, 0 → 1 of the cycle.
    pub(crate) end: f64,
    /// The curve's start moved along the cycle, 0 → 1.
    pub(crate) phase: f64,
    /// ⛔ 2 → 16: a MIDI or audio trigger steps the curve on by one of so many steps and holds it
    /// there, rather than restarting it (1: it restarts).
    pub(crate) steps: u32,
}

/// ⛔ **One shaper's place in time** — what a restart resets and a frame advances.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Runner {
    /// The beat a synced, triggered cycle started on.
    start_beats: f64,
    /// Cycles run since the last restart, in Hz mode.
    free: f64,
    /// Whether a restart has happened — a one-shot waits at its end until one does.
    armed: bool,
    /// ⛔ Whether a song-synced cycle has been restarted (by a bank change) and counts from
    /// [`Self::start_beats`] rather than from the song's start.
    anchored: bool,
    /// The steps a stepping trigger has taken.
    step: u64,
}

impl Runner {
    /// ⛔ **Start the cycle again** at beat `beats`.
    pub(crate) const fn restart(&mut self, beats: f64) {
        self.start_beats = beats;
        self.free = 0.0;
        self.armed = true;
    }

    /// ⛔ **Start the cycle again at beat `beats` whatever restarts it** — a song-synced one
    /// included, which then counts from here (a bank change's restart).
    pub(crate) const fn anchor(&mut self, beats: f64) {
        self.restart(beats);
        self.anchored = true;
    }

    /// ⛔ **One step on** (a stepping trigger).
    pub(crate) const fn step_on(&mut self) {
        self.step = self.step.wrapping_add(1);
        self.armed = true;
    }

    /// Back to a fresh device's: no restart yet.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// ⛔ **Where in the cycle it is at beat `beats`** (with `free` cycles run, in Hz mode) — the
    /// raw position (0 → 1, before swing and pulse width) and which cycle it is in.
    pub(crate) fn position_with(&self, timing: &Timing, beats: f64, free: f64) -> (f64, u64) {
        // ⛔ Stepping: held on the step the triggers have reached, at its start.
        if timing.steps >= 2 && timing.trigger != Trigger::Song {
            let steps = u64::from(timing.steps);
            #[allow(clippy::cast_precision_loss)]
            let at = (self.step % steps) as f64 / steps as f64;
            return ((timing.phase + at).fract(), self.step);
        }
        let elapsed = match (timing.cycle, timing.trigger) {
            (Cycle::Quarters(quarters), Trigger::Song) if !self.anchored => beats / quarters,
            (Cycle::Quarters(quarters), _) => (beats - self.start_beats) / quarters,
            (Cycle::Hertz(_), _) => free,
        }
        .max(0.0);
        if timing.one_shot && timing.trigger != Trigger::Song {
            if !self.armed {
                return (timing.end, 0);
            }
            return ((timing.phase + elapsed).min(timing.end), 0);
        }
        let raw = timing.phase + elapsed;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cycle = raw.floor() as u64;
        (raw.fract(), cycle)
    }

    /// The same, now.
    pub(crate) fn position(&self, timing: &Timing, beats: f64) -> (f64, u64) {
        self.position_with(timing, beats, self.free)
    }

    /// ⛔ One frame on, at `sample_rate`: only Hz mode counts here (a synced cycle reads the
    /// transport).
    pub(crate) fn advance(&mut self, timing: &Timing, sample_rate: f64) {
        if let Cycle::Hertz(rate) = timing.cycle {
            self.free += rate / sample_rate;
        }
    }

    /// The cycles in Hz mode `frames` frames from now.
    pub(crate) fn free_ahead(&self, timing: &Timing, frames: f64, sample_rate: f64) -> f64 {
        match timing.cycle {
            Cycle::Hertz(rate) => (rate / sample_rate).mul_add(frames, self.free),
            Cycle::Quarters(_) => self.free,
        }
    }
}

/// ⛔⛔ **A raw cycle position read through the pulse width and the swing** — `width` 0.01 → 0.99
/// (½ is even), `swing` 0 → ⅓ of a step.
#[must_use]
pub(crate) fn warp(x: f64, width: f64, swing: f64) -> f64 {
    let width = width.clamp(0.01, 0.99);
    let x = if (width - 0.5).abs() < 1e-12 {
        x
    } else if x < width {
        0.5 * x / width
    } else {
        0.5f64.mul_add((x - width) / (1.0 - width), 0.5)
    };
    if swing <= 0.0 {
        return x;
    }
    // ⚠ Sixteen steps, in pairs: the first of each pair lasts `1 + swing` steps, the second the
    // rest — the off-step arrives late.
    let steps = x * 16.0;
    let pair = (steps * 0.5).floor();
    let into = 2.0f64.mul_add(-pair, steps);
    let border = 1.0 + swing.min(0.9);
    let warped = if into < border {
        into / border
    } else {
        1.0 + (into - border) / (2.0 - border)
    };
    (2.0f64.mul_add(pair, warped) / 16.0).min(1.0)
}

/// ⛔ The pitch of MIDI note `note` transposed by `semitones`, in Hz.
#[must_use]
pub(crate) fn note_hz(note: u8, semitones: f64) -> f64 {
    440.0 * ((f64::from(note) - 69.0 + semitones) / 12.0).exp2()
}
