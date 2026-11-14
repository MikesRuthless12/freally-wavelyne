//! ⛔⛔ **What a face draws, through the engine's own code** (TASK-674).
//!
//! ▶ Every picture on Wavelyne Wavetable's face is the synth's own arithmetic, never a second
//! drawing of it: an envelope's line is [`Envelope`] run on its controls, an LFO's cycle is
//! [`Lfo::value`] read across one cycle with the patch's own drawings, a filter's curve is its
//! model's [`crate::filter::FilterModel::response_db`] at the settings a voice would hand it.
//! ⚠ All of it off the audio thread: the app calls these for a face, never a voice.

use crate::filter::{self, FilterSettings, Kind};
use crate::modulation::envelope::{EnvelopeMode, EnvelopeTimes};
use crate::modulation::lfo::{Direction, Lfo, LfoMode, LfoShape, LfoTime};
use crate::modulation::{Envelope, ModData};
use crate::params::filter as filter_params;
use crate::params::modulation::{self as mp, env, lfo as lfo_field};
use crate::Engine;

/// A control's value, its default where `params` is short.
fn read(params: &[f64], index: usize) -> f64 {
    params
        .get(index)
        .copied()
        .filter(|value| value.is_finite())
        .unwrap_or_else(|| {
            crate::params::PARAMS
                .get(index)
                .map_or(0.0, |def| def.default)
        })
}

/// A selector's index from its value.
fn choice(value: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().max(0.0) as usize;
    index
}

/// ⛔ **Envelope `n`'s line** (0 = the amp's) as a voice runs it: struck, held for `held`
/// seconds after its attack, hold and decay, then let go — `points` levels across the whole of
/// it, and the share of the line where the key comes up. The global time scale applies; the
/// tempo lock reads at 120 BPM as the voice does at that tempo; no voice's own variation.
#[must_use]
pub fn envelope_line(params: &[f64], n: usize, held: f64, points: usize) -> (Vec<f64>, f64, f64) {
    let field = |f: usize| read(params, mp::envelope(n, f));
    let stretch = read(params, mp::index(mp::ENVELOPE_SCALE)) / 100.0;
    let seconds = |f: usize| (field(f) / 1_000.0 * stretch).max(0.0);
    let times = EnvelopeTimes {
        attack: seconds(env::ATTACK),
        hold: seconds(env::HOLD),
        decay: seconds(env::DECAY),
        sustain: field(env::SUSTAIN) / 100.0,
        release: seconds(env::RELEASE),
        delay: seconds(env::DELAY),
        attack_curve: field(env::ATTACK_CURVE) / 100.0,
        decay_curve: field(env::DECAY_CURVE) / 100.0,
        release_curve: field(env::RELEASE_CURVE) / 100.0,
        mode: EnvelopeMode::from_index(choice(field(env::MODE))),
    };
    let points = points.clamp(2, 4_096);
    let rising = times.delay + times.attack + times.hold + times.decay;
    let up = rising + held.max(0.0);
    // ⚠ A long release is drawn whole, but never past four times the rest: a ten-second tail
    // under a short pluck would squash the pluck to a line.
    let tail = times.release.min(4.0 * up.max(0.05)).max(0.01);
    let total = (up + tail).max(0.01);
    #[allow(clippy::cast_precision_loss)]
    let rate = points as f64 / total;
    let mut envelope = Envelope::default();
    envelope.set_times(&times, rate);
    envelope.trigger();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let release_at = ((up * rate).round() as usize).min(points);
    let mut line = Vec::with_capacity(points);
    for at in 0..points {
        if at == release_at {
            envelope.release(1.0);
        }
        line.push(envelope.advance().clamp(0.0, 1.0));
    }
    #[allow(clippy::cast_precision_loss)]
    let share = release_at as f64 / points as f64;
    (line, total, share)
}

/// ⛔ **LFO `n`'s cycle** (0 = LFO 1): `points` values across one cycle, `-1 ..= 1`, its shape,
/// start phase, smoothing, direction and swing as its controls say, its drawing and its path
/// from `data` (the patch's `LFOS`). ⚠ The cycle itself — never its rate, delay or rise, which
/// are time, not shape.
#[must_use]
pub fn lfo_cycle(params: &[f64], data: &ModData, n: usize, points: usize) -> Vec<f64> {
    let field = |f: usize| read(params, mp::lfo(n, f));
    let lfo = Lfo {
        shape: LfoShape::from_index(choice(field(lfo_field::SHAPE))),
        hz: 1.0,
        mode: LfoMode::Free,
        phase: field(lfo_field::PHASE) / 360.0,
        delay: 0.0,
        rise: 0.0,
        smooth: field(lfo_field::SMOOTH) / 100.0,
        direction: Direction::from_index(choice(field(lfo_field::DIRECTION))),
        swing: field(lfo_field::SWING) / 100.0,
        loop_start: field(lfo_field::LOOP_START) / 100.0,
        buses: [0.0; crate::modulation::shape::BUSES],
    };
    let drawn = data.drawn.get(n).cloned().unwrap_or_default();
    let path = data.paths.get(n).cloned().unwrap_or_default();
    let points = points.clamp(2, 4_096);
    (0..points)
        .map(|at| {
            #[allow(clippy::cast_precision_loss)]
            let elapsed = at as f64 / points as f64;
            let time = LfoTime {
                elapsed,
                age: elapsed,
                released_ago: None,
            };
            lfo.value(&time, 0, &drawn, &path).0.clamp(-1.0, 1.0)
        })
        .collect()
}

/// ⛔ **Filter `unit`'s curve as drawn** (0 = filter 1): its type's response, dB, at each of
/// `freqs`, at the cutoff its knob says (key tracking at middle C, no modulation) — and its
/// morph type's beside it while the morph is above zero. `None` for a type whose response is a
/// nominal line (a hold, a ring, a shifter: [`Kind::Nominal`]), which the face says in words.
#[must_use]
pub fn filter_curve(
    engine: &Engine,
    params: &[f64],
    unit: usize,
    freqs: &[f64],
    rate: f64,
) -> FilterCurve {
    let at = |field: usize| read(params, filter_params::index(unit, field));
    let settings = FilterSettings {
        mode: 0,
        cutoff: at(filter_params::CUTOFF),
        resonance: at(filter_params::RESONANCE) / 100.0,
        drive: at(filter_params::DRIVE) / 100.0,
        mix: at(filter_params::MIX) / 100.0,
        rate,
        shape: at(filter_params::SHAPE) / 100.0,
        stereo: 0.0,
        clean: at(filter_params::CLEAN) >= 0.5,
    };
    let curve_of = |type_index: usize| {
        (filter::type_at(type_index).kind != Kind::Nominal).then(|| {
            freqs
                .iter()
                .map(|freq| engine.filter_response_db(type_index, &settings, *freq))
                .collect::<Vec<f64>>()
        })
    };
    let morph = (at(filter_params::MORPH) / 100.0).clamp(0.0, 1.0);
    FilterCurve {
        main: curve_of(choice(at(filter_params::TYPE))),
        morph: (morph > 0.0)
            .then(|| curve_of(choice(at(filter_params::MORPH_TYPE))))
            .flatten(),
        morph_amount: morph,
    }
}

/// [`filter_curve`]'s answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilterCurve {
    /// The type's response, dB, or `None` for a nominal one.
    pub main: Option<Vec<f64>>,
    /// The morph type's, while the morph is above zero.
    pub morph: Option<Vec<f64>>,
    /// How far into the morph type, `0 ..= 1`.
    pub morph_amount: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params;

    fn set(params: &mut [f64], index: usize, value: f64) {
        params[index] = value;
    }

    /// ⛔ The amp envelope's line rises, holds its sustain while held, and falls after the key —
    /// the engine's own envelope run, so its sustain is its control's.
    #[test]
    fn an_envelope_line_is_the_envelope_run() {
        let mut p = params::defaults();
        set(&mut p, mp::envelope(0, env::ATTACK), 100.0);
        set(&mut p, mp::envelope(0, env::DECAY), 100.0);
        set(&mut p, mp::envelope(0, env::SUSTAIN), 50.0);
        set(&mut p, mp::envelope(0, env::RELEASE), 200.0);
        let (line, total, release) = envelope_line(&p, 0, 0.3, 500);
        assert_eq!(line.len(), 500);
        assert!(total > 0.5, "{total}");
        assert!(line[0] < 0.1, "starts low: {}", line[0]);
        let held = (release * 500.0) as usize - 2;
        assert!((line[held] - 0.5).abs() < 0.02, "sustains: {}", line[held]);
        assert!(*line.last().expect("points") < 0.1, "falls after the key");
        let peak = line.iter().fold(0.0_f64, |a, b| a.max(*b));
        assert!(peak > 0.95, "{peak}");
    }

    /// ⛔ An LFO's cycle is its shape, as the engine reads it: a sine crosses zero rising at the
    /// start of its cycle; a square is ±1; a start phase of 90° starts a sine at its top.
    #[test]
    fn an_lfo_cycle_is_its_shape() {
        let mut p = params::defaults();
        let data = ModData::default();
        let sine = lfo_cycle(&p, &data, 0, 64);
        assert!(
            sine[0].abs() < 1e-9 && sine[16] > 0.99,
            "{} {}",
            sine[0],
            sine[16]
        );
        set(&mut p, mp::lfo(0, lfo_field::PHASE), 90.0);
        let turned = lfo_cycle(&p, &data, 0, 64);
        assert!(turned[0] > 0.99, "{}", turned[0]);
        let square = LfoShape::ALL
            .iter()
            .position(|shape| *shape == LfoShape::Square)
            .expect("a square");
        set(&mut p, mp::lfo(2, lfo_field::SHAPE), square as f64);
        let cycle = lfo_cycle(&p, &data, 2, 64);
        assert!(cycle.iter().all(|v| (v.abs() - 1.0).abs() < 1e-9));
    }

    /// ⛔ A low pass's curve passes the lows and falls past its cutoff; a nominal type draws no
    /// line, and the morph's line comes only while the morph is above zero.
    #[test]
    fn a_filter_curve_is_its_models_response() {
        let engine = Engine::new();
        let mut p = params::defaults();
        set(
            &mut p,
            filter_params::index(0, filter_params::CUTOFF),
            1_000.0,
        );
        let freqs = [50.0, 1_000.0, 10_000.0];
        let curve = filter_curve(&engine, &p, 0, &freqs, 48_000.0);
        let main = curve.main.expect("a low pass has a response");
        assert!(main[0].abs() < 1.0, "{main:?}");
        assert!(main[2] < -20.0, "{main:?}");
        assert!(curve.morph.is_none());
        set(&mut p, filter_params::index(0, filter_params::MORPH), 50.0);
        let morphing = filter_curve(&engine, &p, 0, &freqs, 48_000.0);
        assert!(morphing.morph.is_some());
        let nominal = filter::TYPES
            .iter()
            .position(|kind| kind.kind == Kind::Nominal)
            .expect("a nominal type");
        set(
            &mut p,
            filter_params::index(0, filter_params::TYPE),
            nominal as f64,
        );
        assert!(filter_curve(&engine, &p, 0, &freqs, 48_000.0)
            .main
            .is_none());
    }
}
