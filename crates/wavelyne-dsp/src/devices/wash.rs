//! ⛔⛔ **`Wavelyne Granular Wash` — Freally Handscore's Granular knob, as a device**
//! (TASK-378, Handscore's FR-089).
//!
//! ▶ **In Handscore it was a knob on every part's strip and on the master.**
//! Merged, it is a device: it goes on any track, a bus or the master, at any
//! point in a chain, and its one control is automatable like any other. The
//! strip's own knobs are TASK-423's question and this file does not answer it.
//!
//! ## ⛔ Handscore's, bit for bit
//!
//! The DSP is `crate::granular` — Handscore's code ported line for line, in
//! `f32` as Handscore ran it. This device only carries the lanes across: each
//! `f64` sample is narrowed to `f32`, run, and widened back, which is exact both
//! ways for anything that started as `f32`. So a signal that came from an `f32`
//! source comes out of here **the same bits Handscore's strip printed**, at the
//! same seed — `tests/the_granulars_measured.rs` holds three fingerprints taken
//! from Handscore's own code.
//!
//! ## ⚠ The seed
//!
//! Handscore seeded each strip's Granular from the project's seed and the
//! strip. Here it is the project's seed (`Context::seed`) through this device's
//! own domain (`crate::granular::seed_for`), so a rendered project is the same
//! bytes every time and a new project seed re-rolls the wash. ⚠ It is re-read
//! every block and the core is reseeded only when it changes, which costs a
//! compare.
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! A stock device's preset is its recipe line (TASK-084); a one-control device
//! has three worth naming, at the three places Handscore's FR-089 asks the
//! owner to listen:
//!
//! - **Haze** — 25 %: `wavelyne:1:granular_wash:MjU`
//! - **Wash** — 50 %, the default: `wavelyne:1:granular_wash:NTA`
//! - **Drown** — 100 %, the wash alone: `wavelyne:1:granular_wash:MTAw`
//!
//! ⚠ Each is parsed back by a test, so a recipe format change that breaks one
//! is caught by name.
//!
//! ## ⛔ Its face
//!
//! `StereoField`: the correlation of what it puts out, measured. The width is
//! the point of the wash — at 100 % a centred sine comes out at a correlation of
//! about 0.14 — and a correlation is the one picture of it that is a
//! measurement rather than a drawing of the knob.

use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::{Narrowed, Params};
use crate::granular::{seed_for, Granular};
use crate::level::Correlation;

/// How long the correlation reading averages over, in seconds.
const METER_SECONDS: f64 = 0.3;

/// `Wavelyne Granular Wash`'s control indices.
mod controls {
    /// The macro, in percent.
    pub(super) const AMOUNT: usize = 0;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = AMOUNT + 1;
}

/// `Wavelyne Granular Wash`.
pub(crate) struct GranularWash {
    /// Its one control.
    params: Params,
    /// ⛔ Handscore's Granular. Built in `prepare`, at the host's rate.
    core: Granular,
    /// The project seed the core was last seeded from.
    seeded: u64,
    /// The lanes, carried to the core and back.
    lanes: Narrowed,
    /// What the face reads.
    meter: Correlation,
    /// Its last reading.
    last_correlation: f64,
}

impl GranularWash {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            core: Granular::new(48_000.0, seed_for(0)),
            seeded: 0,
            lanes: Narrowed::new(),
            meter: Correlation::new(METER_SECONDS, 48_000.0),
            last_correlation: 0.0,
        }
    }
}

impl StockDevice for GranularWash {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.core = Granular::new(rate, seed_for(0));
        self.seeded = 0;
        self.meter = Correlation::new(METER_SECONDS, sample_rate);
        self.last_correlation = 0.0;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ A wash is not latency: the dry signal passes at once.
        0
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.last_correlation)
    }

    fn reset(&mut self) {
        self.core.reset(seed_for(self.seeded));
        self.last_correlation = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⚠ The project's seed, re-read every block: a compare, and a reseed
        // only on the block it changes.
        if block.context.seed != self.seeded {
            self.seeded = block.context.seed;
            self.core.reseed(seed_for(self.seeded));
        }
        #[allow(clippy::cast_possible_truncation)]
        let amount = (self.params.get(controls::AMOUNT) / 100.0) as f32;
        let [left, right] = &mut block.lanes;
        // ⛔ Narrowed, run, widened: exact both ways for anything that started
        // as `f32`, which is what keeps it Handscore's bit for bit.
        let core = &mut self.core;
        self.lanes
            .run(left, right, |left, right| core.process(amount, left, right));
        for (l, r) in left.iter().zip(right.iter()) {
            self.meter.push(*l, *r);
        }
        self.last_correlation = self.meter.value();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("granular_wash").expect("the wash is on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        assert_eq!(spec.index_of("amount"), Some(controls::AMOUNT));
    }
}
