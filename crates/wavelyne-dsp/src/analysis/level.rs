//! ⛔⛔ **A DYNAMICS DEVICE'S LEVEL CURVE, MEASURED BY RUNNING IT** — TASK-414
//! (FR-122).
//!
//! ▶ A compressor's card draws *"the transfer curve with its moving point"*:
//! level in across, level out up, the knee where the line bends, and the sound
//! now as a dot riding it. [`super::transfer`] is the wrong measurement for
//! that — it reads a waveshaper's instantaneous curve off one half-cycle, and a
//! compressor answers a half-cycle with its attack, not its ratio.
//!
//! ⛔ **So this sends steady tones through the real device and reads what it
//! settles to** — the static curve a compressor's manual draws, measured rather
//! than drawn from the threshold and ratio knobs: a knee, a cell's character, a
//! feed-back topology and the makeup all bend it the way they bend the sound.
//!
//! ⚠ **Rising, and settled at every step.** The tone climbs from [`LOWEST_DB`]
//! to 0 dBFS in [`STEP_DB`] steps, each held until the output stops moving —
//! two windows of [`WINDOW_S`] within [`SETTLED_DB`] — or for [`MOST_S`],
//! whichever comes first. Rising, the device's ATTACK is what settles each
//! step (a gate's release only the first): the curve a producer reads is the
//! one their loud notes meet.

use crate::device::{Block, Context, StockDevice, CHANNELS};

/// The probe tone: 1 kHz, where every dynamics device on the roster detects
/// at full sensitivity.
pub const PROBE_HZ: f64 = 1_000.0;
/// The quietest step, in dBFS.
pub const LOWEST_DB: f64 = -60.0;
/// The step between levels, in dB: thirteen points from −60 to 0.
pub const STEP_DB: f64 = 5.0;
/// One reading's window, in seconds — twenty cycles of the probe.
pub const WINDOW_S: f64 = 0.02;
/// ⚠ The longest a step is held, in seconds — a 300 ms attack settles inside it.
pub const MOST_S: f64 = 0.6;
/// Two windows this close, in dB, and the step has settled.
pub const SETTLED_DB: f64 = 0.05;
/// ⛔ A device whose curve never leaves unity by this much draws nothing.
const MOVED_DB: f64 = 0.1;

/// One point of a measured level curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelPoint {
    /// The tone's level, in dBFS (its peak).
    pub input_db: f64,
    /// What came out, settled, in dBFS (its peak). ⚠ Not clamped — a makeup
    /// gain says so.
    pub output_db: f64,
}

/// A peak in dBFS, floored far below anything drawn.
fn peak_db(peak: f64) -> f64 {
    20.0 * peak.max(1e-12).log10()
}

/// ⛔⛔ **Measures how `device` answers each steady level, by sending it.**
///
/// Answers an empty vector for a device whose curve is unity everywhere —
/// a transient shaper (steady tones have no transients), a ducker with no key,
/// anything a steady tone does not move — and for a device whose output stops
/// being a number. ⚠ `device` is left reset, prepared for the host's period
/// (10 ms), exactly as [`super::transfer::measure`] leaves it.
#[must_use]
pub fn measure(device: &mut dyn StockDevice, sample_rate: f64) -> Vec<LevelPoint> {
    if !(sample_rate.is_finite() && sample_rate > 0.0) {
        return Vec::new();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let window = (sample_rate * WINDOW_S).round().max(16.0) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let most = (MOST_S / WINDOW_S).round().max(2.0) as usize;
    device.prepare(sample_rate, window);
    device.settle();
    device.reset();

    let step = std::f64::consts::TAU * PROBE_HZ / sample_rate;
    let mut phase = 0.0_f64;
    let mut chunk = vec![0.0_f64; window * CHANNELS];
    let context = Context {
        sample_rate,
        ..Context::default()
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (-LOWEST_DB / STEP_DB).round() as usize;
    let mut points = Vec::with_capacity(steps + 1);
    for at in 0..=steps {
        #[allow(clippy::cast_precision_loss)]
        let input_db = LOWEST_DB + STEP_DB * at as f64;
        let amplitude = 10_f64.powf(input_db / 20.0);
        let mut last = f64::NAN;
        let mut output_db = f64::NAN;
        for _ in 0..most {
            for frame in 0..window {
                let sample = amplitude * phase.sin();
                phase = (phase + step) % std::f64::consts::TAU;
                for lane in 0..CHANNELS {
                    chunk[lane * window + frame] = sample;
                }
            }
            device.process(&mut Block::split(&mut chunk, context));
            // ⛔ 425.2 (D15): every sample checked, not the peak — `f64::max`
            // passes over a NaN, so an all-NaN chunk read as a −240 dB point.
            if chunk.iter().any(|sample| !sample.is_finite()) {
                device.reset();
                return Vec::new();
            }
            let peak = chunk
                .iter()
                .fold(0.0_f64, |peak, sample| peak.max(sample.abs()));
            output_db = peak_db(peak);
            let settled = (output_db - last).abs() < SETTLED_DB;
            last = output_db;
            if settled {
                break;
            }
        }
        points.push(LevelPoint {
            input_db,
            output_db,
        });
    }
    device.reset();

    let moved = points
        .iter()
        .any(|point| (point.output_db - point.input_db).abs() > MOVED_DB);
    if moved {
        points
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    const RATE: f64 = 48_000.0;

    /// A device built at `values`, by index.
    fn built(type_id: &str, values: &[(usize, f64)]) -> Box<dyn StockDevice> {
        match registry::build_with(type_id, values, RATE, 512) {
            Some(device) => device,
            None => panic!("{type_id} is not on the roster"),
        }
    }

    /// The index of a control by its id.
    fn param(type_id: &str, id: &str) -> usize {
        registry::find(type_id)
            .and_then(|spec| spec.params.iter().position(|param| param.id == id))
            .unwrap_or_else(|| panic!("{type_id} has no {id}"))
    }

    #[test]
    fn a_compressor_draws_its_threshold_and_ratio() {
        // ⛔ Wavelyne Compressor at −30 dB, 4:1, a hard knee, no makeup: below the
        // threshold the line is unity; 30 dB above it, 3/4 of that is taken.
        let mut compressor = built(
            "compressor",
            &[
                (param("compressor", "threshold"), -30.0),
                (param("compressor", "ratio"), 4.0),
                (param("compressor", "knee"), 0.0),
                (param("compressor", "attack"), 1.0),
            ],
        );
        let curve = measure(compressor.as_mut(), RATE);
        assert_eq!(curve.len(), 13);
        let at = |db: f64| {
            curve
                .iter()
                .find(|point| (point.input_db - db).abs() < 1e-9)
                .map_or(f64::NAN, |point| point.output_db)
        };
        assert!(
            (at(-50.0) + 50.0).abs() < 1.0,
            "below the threshold read {}",
            at(-50.0)
        );
        let above = at(0.0) - at(-30.0);
        assert!(
            (above - 7.5).abs() < 2.5,
            "30 dB over a 4:1 threshold came out {above:.2} dB louder, not about 7.5"
        );
        // ⚠ And it never rises less as the tone does.
        for pair in curve.windows(2) {
            assert!(
                pair[1].output_db + 0.5 >= pair[0].output_db,
                "the curve fell: {pair:?}"
            );
        }
    }

    #[test]
    fn a_gate_draws_its_threshold_against_the_level() {
        // ⛔ The Wavelyne Gate shut under its threshold and open over it.
        let threshold = -30.0;
        let mut gate = built("gate", &[(param("gate", "threshold"), threshold)]);
        let curve = measure(gate.as_mut(), RATE);
        assert!(!curve.is_empty(), "the gate drew no curve");
        let below = curve
            .iter()
            .find(|point| point.input_db <= threshold - 15.0)
            .map_or(f64::NAN, |point| point.output_db - point.input_db);
        let above = curve
            .iter()
            .find(|point| point.input_db >= threshold + 10.0)
            .map_or(f64::NAN, |point| point.output_db - point.input_db);
        assert!(
            below < -6.0,
            "under the threshold the gate took only {below:.1} dB"
        );
        assert!(
            above.abs() < 1.0,
            "over it the gate changed the level by {above:.1} dB"
        );
    }

    #[test]
    fn a_device_a_steady_tone_does_not_move_draws_nothing() {
        // ⚠ A pass-through EQ at rest: a straight line is not information.
        let mut eq = built("eq", &[]);
        assert!(measure(eq.as_mut(), RATE).is_empty());
    }

    #[test]
    fn a_rate_that_is_not_one_draws_nothing() {
        let mut compressor = built("compressor", &[]);
        assert!(measure(compressor.as_mut(), 0.0).is_empty());
        assert!(measure(compressor.as_mut(), f64::NAN).is_empty());
    }

    /// ⛔ A broken device (425.2, D15): it halves what it is sent — a curve
    /// that moves — and answers `poison` on every sample, or on one.
    struct Poisoned {
        poison: f64,
        everywhere: bool,
    }

    impl StockDevice for Poisoned {
        fn spec(&self) -> &'static crate::device::DeviceSpec {
            registry::find("compressor").expect("the Wavelyne Compressor is on the roster")
        }
        fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}
        fn set_param(&mut self, _index: usize, _value: f64) {}
        fn param(&self, _index: usize) -> f64 {
            0.0
        }
        fn latency_samples(&self) -> u32 {
            0
        }
        fn reset(&mut self) {}
        fn process(&mut self, block: &mut Block<'_>) {
            for lane in &mut block.lanes {
                for sample in lane.iter_mut() {
                    *sample = if self.everywhere {
                        self.poison
                    } else {
                        *sample * 0.5
                    };
                }
            }
            if let Some(first) = block.lanes[1].first_mut() {
                *first = self.poison;
            }
        }
    }

    #[test]
    fn a_device_whose_output_is_not_a_number_draws_nothing() {
        // ⛔⛔ 425.2 (D15): `f64::max` ignores a NaN, so an all-NaN output
        // read as a −240 dB peak — a finite point — and a curve came back for
        // a device that had stopped making sound. Every non-number is refused,
        // NaN as much as an infinity, and one in a chunk as much as all of it.
        for poison in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for everywhere in [true, false] {
                let curve = measure(&mut Poisoned { poison, everywhere }, RATE);
                assert!(
                    curve.is_empty(),
                    "a device answering {poison} (everywhere: {everywhere}) drew {} points",
                    curve.len()
                );
            }
        }
    }
}
