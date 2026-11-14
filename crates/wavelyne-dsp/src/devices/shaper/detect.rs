//! ⛔⛔ **The transient detector every shaper shares** — what restarts a curve on a hit (TASK-649).
//!
//! Three laws, each a fast envelope rising over a slower reference by a set ratio, inside a band
//! the producer sets and over an absolute threshold:
//!
//! - **Drums** — a fast peak follower over a *floor* that falls at once and climbs back over
//!   0.4 s, so a hit after a gap is measured against the gap (the kick detector's law in
//!   `wavelyne_studio::lowend::Onset`, here over any band and any threshold);
//! - **General** — a fast follower over a slower one: the onset of anything;
//! - **Dense** — the same on the signal's first difference, which weighs the top of the spectrum
//!   and finds hits inside a full mix.
//!
//! After a restart it is deaf for the hold, and until its level has fallen back under the line.
//! ⚠ A restart lands `shift` later than the hit (0 → 10 ms); one earlier than the hit would need
//! the whole device to run late, which it does not.
//!
//! ⚠ Built on the crate's [`Follower`] and [`Svf`] — no detector, envelope or filter of its own.

use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};

/// ⛔ The detector's laws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Law {
    /// A fast follower over a falling-at-once floor.
    Drums,
    /// A fast follower over a slow one.
    #[default]
    General,
    /// The same on the first difference.
    Dense,
}

impl Law {
    /// The law a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Drums,
            2 => Self::Dense,
            _ => Self::General,
        }
    }

    /// Its fast follower's attack and release, its reference's, and the ratio over it a hit is.
    const fn times(self) -> (f64, f64, f64, f64, f64) {
        match self {
            Self::Drums => (0.000_3, 0.02, 0.4, 0.000_05, 2.0),
            Self::General => (0.001, 0.04, 0.03, 0.3, 1.6),
            Self::Dense => (0.000_5, 0.015, 0.015, 0.15, 1.8),
        }
    }
}

/// ⛔ The detector's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DetectSettings {
    /// Which law.
    pub(crate) law: Law,
    /// The absolute threshold, linear.
    pub(crate) threshold: f64,
    /// The band's low edge, Hz.
    pub(crate) low_cut: f64,
    /// The band's high edge, Hz.
    pub(crate) high_cut: f64,
    /// How late a restart lands, frames.
    pub(crate) shift: u32,
    /// The shortest time between restarts, frames.
    pub(crate) hold: u32,
}

/// ⛔ **The detector.**
#[derive(Clone, Debug)]
pub(crate) struct Detector {
    /// Its settings.
    settings: DetectSettings,
    /// The band's high-pass.
    low_cut: Svf,
    /// The band's low-pass.
    high_cut: Svf,
    /// The fast follower.
    fast: Follower,
    /// The reference.
    slow: Follower,
    /// The previous band sample, for the first difference.
    previous: f64,
    /// The last band sample — what Listen plays.
    band: f64,
    /// Frames since the last restart.
    since: u32,
    /// Whether the level is over the line.
    over: bool,
    /// A restart waiting out the shift.
    pending: Option<u32>,
    /// The rate.
    rate: f64,
}

impl Detector {
    /// A detector at `rate`.
    pub(crate) fn new(settings: DetectSettings, rate: f64) -> Self {
        let (fast_attack, fast_release, slow_attack, slow_release, _) = settings.law.times();
        let mut detector = Self {
            settings,
            low_cut: Svf::new(Band::high_pass(settings.low_cut, 0.707), rate),
            high_cut: Svf::new(Band::low_pass(settings.high_cut, 0.707), rate),
            fast: Follower::new(Detection::Peak, fast_attack, fast_release, rate),
            slow: Follower::new(Detection::Peak, slow_attack, slow_release, rate),
            previous: 0.0,
            band: 0.0,
            since: settings.hold,
            over: false,
            pending: None,
            rate,
        };
        detector.set(settings);
        detector
    }

    /// ⛔ Its settings for the next block — the filters and followers moved only on change.
    pub(crate) fn set(&mut self, settings: DetectSettings) {
        if settings.low_cut != self.settings.low_cut {
            self.low_cut
                .set(Band::high_pass(settings.low_cut, 0.707), self.rate);
        }
        if settings.high_cut != self.settings.high_cut {
            self.high_cut
                .set(Band::low_pass(settings.high_cut, 0.707), self.rate);
        }
        if settings.law != self.settings.law {
            let (fast_attack, fast_release, slow_attack, slow_release, _) = settings.law.times();
            self.fast.set_times(fast_attack, fast_release, self.rate);
            self.slow.set_times(slow_attack, slow_release, self.rate);
        }
        self.settings = settings;
    }

    /// Forget everything heard.
    pub(crate) fn reset(&mut self) {
        self.low_cut.reset();
        self.high_cut.reset();
        self.fast.reset();
        self.slow.reset();
        self.previous = 0.0;
        self.band = 0.0;
        self.since = self.settings.hold;
        self.over = false;
        self.pending = None;
    }

    /// ⛔ **What it heard last** — the sample inside its band, what Listen plays.
    #[must_use]
    pub(crate) const fn heard(&self) -> f64 {
        self.band
    }

    /// ⛔⛔ **One sample (the louder channel's); `true` on the frame a restart lands.**
    #[inline]
    pub(crate) fn tick(&mut self, sample: f64) -> bool {
        let sample = if sample.is_finite() { sample } else { 0.0 };
        let mut band = sample;
        if self.settings.low_cut > 20.5 {
            band = self.low_cut.process(band);
        }
        if self.settings.high_cut < 19_999.0 {
            band = self.high_cut.process(band);
        }
        self.band = band;
        let heard = if self.settings.law == Law::Dense {
            let difference = band - self.previous;
            self.previous = band;
            difference
        } else {
            band
        };
        let level = self.fast.process(heard);
        let reference = self.slow.process(heard);
        let (.., ratio) = self.settings.law.times();
        let line = (reference * ratio).max(self.settings.threshold);
        self.since = self.since.saturating_add(1);
        let crossed = !self.over && level > line && self.since > self.settings.hold;
        if crossed {
            self.since = 0;
            if self.pending.is_none() {
                self.pending = Some(self.settings.shift);
            }
        }
        // ⚠ Under the line again, with room, so the ripple of a decaying hit is not a second one.
        self.over = if crossed {
            true
        } else {
            self.over && level > line * 0.7
        };
        match self.pending {
            Some(0) => {
                self.pending = None;
                true
            }
            Some(left) => {
                self.pending = Some(left - 1);
                false
            }
            None => false,
        }
    }
}
