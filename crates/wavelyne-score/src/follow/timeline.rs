//! A score's notes on the clock: ticks to milliseconds at a tempo, with swing (eighths
//! long–short, 2:1), a ritardando over the last bars, and breaths after named bars.

use crate::lessons::notes::Written;
pub use crate::model::Hand;
use crate::model::PPQ;

/// One note the learner should play, on the clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Expected {
    pub pitch: u8,
    pub on: f64,
    pub len: f64,
    pub hand: Hand,
    pub bar: u16,
    /// Its beat in the bar, from 1 (for "bar 2, beat 3").
    pub beat: f32,
    pub accent: bool,
    /// A ghost note (FR-143): to be played clearly softer.
    pub ghost: bool,
    /// The index of its written note (a chord's notes share one).
    pub written: usize,
}

/// How the clock runs.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub bpm: f64,
    /// Ticks per bar.
    pub bar: u32,
    pub swing: bool,
    /// The ritardando's last bars and where the music ends (ticks).
    pub rit_bars: u8,
    pub end: u32,
}

impl Clock {
    pub fn ms_per_tick(&self) -> f64 {
        60_000.0 / self.bpm / f64::from(PPQ)
    }

    /// The time of a tick: straight, then swung, then slowed in the rit.
    pub fn at(&self, tick: u32) -> f64 {
        let mut t = tick;
        if self.swing {
            // An eighth's offbeat moves a third of the way into the beat's second half.
            let in_beat = tick % PPQ;
            if in_beat == PPQ / 2 {
                t = tick - in_beat + PPQ * 2 / 3;
            }
        }
        let base = f64::from(t) * self.ms_per_tick();
        if self.rit_bars == 0 {
            return base;
        }
        let rit_from = self.end.saturating_sub(u32::from(self.rit_bars) * self.bar);
        if tick <= rit_from {
            return base;
        }
        // Each tick inside the rit grows linearly up to 1.5× by the end.
        let into = f64::from(tick - rit_from);
        let span = f64::from(self.end - rit_from).max(1.0);
        base + self.ms_per_tick() * into * (into / span) * 0.25
    }
}

/// Lay the written notes of both hands on the clock.
pub fn expected(
    right: &[Written],
    left: &[Written],
    clock: &Clock,
    pickup: u32,
    beat_ticks: u32,
) -> Vec<Expected> {
    let mut out = Vec::new();
    for (hand, line) in [(Hand::Right, right), (Hand::Left, left)] {
        let mut skip_tied = false;
        for (i, n) in line.iter().enumerate() {
            if skip_tied {
                // The second note of a tie is held, not played.
                skip_tied = n.tied;
                continue;
            }
            let len_ticks = if n.tied {
                n.len + line.get(i + 1).map_or(0, |m| m.len)
            } else {
                n.len
            };
            let in_bar = (n.start + if pickup > 0 { clock.bar - pickup } else { 0 }) % clock.bar;
            for &p in &n.pitches {
                out.push(Expected {
                    pitch: p,
                    on: clock.at(n.start),
                    len: clock.at(n.start + len_ticks) - clock.at(n.start),
                    hand,
                    bar: n.bar,
                    beat: 1.0 + in_bar as f32 / beat_ticks as f32,
                    accent: n.accent,
                    ghost: n.ghost,
                    written: i,
                });
            }
            skip_tied = n.tied;
        }
    }
    out.sort_by(|a, b| a.on.total_cmp(&b.on).then(a.pitch.cmp(&b.pitch)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swing_moves_the_offbeat_eighth_later() {
        let c = Clock {
            bpm: 60.0,
            bar: PPQ * 4,
            swing: true,
            rit_bars: 0,
            end: PPQ * 4,
        };
        assert!((c.at(PPQ / 2) - 666.666).abs() < 1.0);
        assert!((c.at(PPQ) - 1000.0).abs() < 0.01);
    }

    #[test]
    fn a_rit_slows_only_the_last_bars() {
        let c = Clock {
            bpm: 60.0,
            bar: PPQ * 4,
            swing: false,
            rit_bars: 1,
            end: PPQ * 8,
        };
        assert!((c.at(PPQ * 4) - 4000.0).abs() < 0.01);
        assert!(c.at(PPQ * 8) > 8000.0);
    }
}
