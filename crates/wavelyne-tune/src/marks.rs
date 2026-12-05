//! Pitch marks (roadmap TASK-047): one point in every period of a voiced
//! signal, a period apart — where the shifter cuts its grains.
//!
//! A run of marks starts on the strongest sample of the newest period (and is
//! carried back over the run's first periods, which the detector heard as
//! voiced only once their window had passed); each next mark is one period on,
//! drawn a little toward the strongest sample around it, so the marks stay on
//! the same point of the waveform without jumping between two similar peaks.
//! ⛔ What matters to the grains is that marks sit a period apart: a grain cut
//! at each is the same piece of the wave, so laying them closer or further
//! apart changes the pitch and nothing else.

use crate::ring::Recent;

/// How many marks are kept: at 1200 Hz, 53 ms of them — more than the
/// shifter reaches back.
pub const MAX_MARKS: usize = 64;

/// How far around the predicted mark the strongest sample is looked for, as a
/// share of the period; and how far toward it the mark moves.
const SEARCH: f64 = 0.125;
const PULL: f64 = 0.3;

/// One mark: a position in input frames, and the period there.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mark {
    /// Where the mark sits, in input frames.
    pub at: f64,
    /// The period there, in frames.
    pub period: f32,
}

/// The newest marks, and where the next is expected.
#[derive(Debug, Clone, Copy, Default)]
pub struct Marks {
    marks: Recent<Mark, MAX_MARKS>,
    /// Where the next mark is expected, during a voiced run.
    next: Option<f64>,
}

impl Marks {
    /// Forgets every mark (a new phrase).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The mark nearest `t`.
    pub fn nearest(&self, t: f64) -> Option<Mark> {
        let mut best: Option<Mark> = None;
        for m in self.marks.iter() {
            if best.is_none_or(|b| (m.at - t).abs() < (b.at - t).abs()) {
                best = Some(m);
            }
            // older ones are only further away
            if m.at < t - f64::from(m.period) * 2.0 {
                break;
            }
        }
        best
    }

    /// Place the marks the signal has reached, its newest sample at `newest`,
    /// voiced with `period` frames (0: unvoiced, and the run ends). `read(i)`
    /// is the sample at `i`; a new run is carried back up to `backfill` frames.
    pub fn follow(&mut self, newest: u64, period: f32, backfill: f64, read: impl Fn(u64) -> f32) {
        if period <= 1.0 || !period.is_finite() {
            self.next = None;
            return;
        }
        let t = f64::from(period);
        let now = newest as f64;
        let strongest = |from: f64, to: f64| -> f64 {
            let (lo, hi) = (from.max(0.0).ceil() as u64, to.max(0.0).floor() as u64);
            (lo..=hi.min(newest))
                .max_by(|&a, &b| read(a).total_cmp(&read(b)))
                .map_or(from, |i| i as f64)
        };
        let mut next = match self.next {
            Some(n) => n,
            // ⛔ not in the stream's first period (since the start, or a
            // reset): the strongest sample of a period not yet heard would be
            // looked for before the stream began, and a first mark off the
            // wave's peak drags every later one toward it — the grains laid
            // from them drift a fraction of a period
            None if now < t => return,
            None => {
                // a new run: the strongest sample of the newest period, and
                // the run carried back from it
                let peak = strongest(now - t, now);
                let floor = self
                    .marks
                    .get(0)
                    .map_or(f64::NEG_INFINITY, |m| m.at + t * 0.5);
                let mut first = peak;
                while first - t >= (now - backfill).max(floor) {
                    first -= t;
                }
                while first < peak {
                    self.marks.push(Mark { at: first, period });
                    first += t;
                }
                self.marks.push(Mark { at: peak, period });
                peak + t
            }
        };
        let reach = (t * SEARCH).max(1.0);
        while now >= next + reach {
            let peak = strongest(next - reach, next + reach);
            let at = next + PULL * (peak - next);
            self.marks.push(Mark { at, period });
            next = at + t;
        }
        self.next = Some(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a steady wave the marks sit a period apart, on its peaks.
    #[test]
    fn marks_sit_a_period_apart_on_the_peaks() {
        let period = 100.0f32;
        let x: Vec<f32> = (0..4_000)
            .map(|i| (2.0 * std::f32::consts::PI * i as f32 / period).sin())
            .collect();
        let mut m = Marks::default();
        for newest in 0..x.len() as u64 {
            m.follow(newest, period, 0.0, |i| x[i as usize]);
        }
        let mut all: Vec<Mark> = m.marks.iter().collect();
        all.reverse();
        assert!(all.len() > 30);
        // the peaks are at 25 + 100k
        for pair in all.windows(2) {
            assert!((pair[1].at - pair[0].at - 100.0).abs() < 1.0, "{pair:?}");
        }
        for mark in &all {
            let off = (mark.at - 25.0).rem_euclid(100.0);
            assert!(off.min(100.0 - off) < 2.0, "{mark:?}");
        }
        assert!((m.nearest(1_030.0).unwrap().at - 1_025.0).abs() < 2.0);
    }

    /// A run is carried back over the periods before its first mark, and an
    /// unvoiced stretch ends it.
    #[test]
    fn a_run_starts_carried_back_and_ends_unvoiced() {
        let x = vec![0.5f32; 2_000];
        let mut m = Marks::default();
        m.follow(1_000, 100.0, 450.0, |i| x[i as usize]);
        assert_eq!(
            m.marks.len(),
            5,
            "the peak and four periods back within 450 frames"
        );
        m.follow(1_001, 0.0, 450.0, |i| x[i as usize]);
        assert!(m.next.is_none());
    }
}
