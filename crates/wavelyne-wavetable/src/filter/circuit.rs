//! ⛔ **The circuit models** — four families on one solver ([`super::network`]), each its own
//! model (its own index in [`super::MODELS`]):
//!
//! - **The transistor ladder** ([`Circuit::ladder`]): four buffered one-poles inside one
//!   feedback loop, read at any pole (6, 12, 18, 24 dB) or mixed from the poles (high, band,
//!   notch and a phase-shifting mix, as a polyphonic expander module's multimode mixes them),
//!   plus three voicings: driven (the whole sum saturates), round (the bass kept at resonance) and
//!   buzzing (a lopsided saturator).
//! - **The diode cascade** ([`Circuit::diode`]): the same four capacitors without buffers between
//!   them, each loading the next, so the slope and the resonance are its own; 24 and 18 dB, and a
//!   squelching voicing with a high pass in its loop that never quite self-oscillates.
//! - **The Sallen-Key pair** ([`Circuit::sallen_key`]): an aggressive two-pole whose feedback is
//!   taken across both capacitors; low, high and band, and two howling voicings driven far past
//!   their self-oscillation.
//! - **The saturating state-variable filter** ([`Circuit::hot`]): the state-variable filter with
//!   its resonance fed back through a saturator — low, band, high, notch and all-pass, then low
//!   pass through four more curves (hard clip, fold, lopsided, crushed).
//!
//! Each was written from its published circuit equations (the ladder of US 3,475,623, long
//! lapsed; the unbuffered diode cascade; the 1955 two-pole active filter; the 2012 published virtual-analogue design), never another
//! product's code. ⛔ The resonance of every self-oscillating voicing sits on the cutoff: the
//! ladder's and the Sallen-Key's by their own equations, the diode cascade's by its measured
//! crossing ([`super::network::Topology::crossing`]).
//!
//! **Shape** (`ShapeRole::Saturation`): the saturator's hardness, ×¼ at −100 % to ×4 at +100 %.

use super::math::{self, Curve, Cx, Drive};
use super::network::{read, Place, Solved, Tap, Topology, MAX};
use super::{FilterModel, FilterSettings};

/// One selectable voicing of a circuit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Voicing {
    /// The circuit.
    topology: Topology,
    /// What is read from it.
    tap: Read,
    /// The resonance at 0 and at 1.
    k: (f64, f64),
    /// The bass compensation.
    comp: f64,
    /// The saturator's hardness.
    h: f64,
}

/// How a voicing reads its circuit: a fixed mix, or the state-variable filter's band-normalised
/// outputs, whose mix follows the damping.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Read {
    /// A fixed mix.
    Fixed(Tap),
    /// Band pass, unity at the peak: `K·v1`.
    Band,
    /// Notch: `u − d·v1` (`x − K·v1` small).
    Notch,
    /// All-pass: `x − 2K·v1`.
    AllPass,
}

/// The saturating state-variable filter's own fixed damping, under the saturated part.
const SVF_DAMPING: f64 = 0.04;

impl Read {
    /// The tap at resonance `k`.
    fn tap(self, k: f64) -> Tap {
        let big_k = k + SVF_DAMPING;
        match self {
            Self::Fixed(tap) => tap,
            Self::Band => Tap::mix(0.0, [big_k.max(0.05), 0.0, 0.0, 0.0]),
            Self::Notch => Tap::mix(1.0, [-SVF_DAMPING, 0.0, 0.0, 0.0]),
            Self::AllPass => Tap::mix(1.0, [-SVF_DAMPING - big_k, 0.0, 0.0, 0.0]),
        }
    }
}

/// An `n × n` coupling, the rest zero.
const fn couplings(rows: [[f64; MAX]; MAX]) -> [[f64; MAX]; MAX] {
    rows
}

/// The input into the first integrator.
const FIRST: [f64; MAX] = [1.0, 0.0, 0.0, 0.0, 0.0];

/// The transistor ladder: four one-poles in a row, the last fed back.
const LADDER: Topology = Topology {
    n: 4,
    a: couplings([
        [-1.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, -1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, -1.0, 0.0],
        [0.0; MAX],
    ]),
    b: FIRST,
    f: [0.0, 0.0, 0.0, 1.0, 0.0],
    curve: Curve::Soft,
    place: Place::Feedback,
    scale: 1.0,
};

/// The diode cascade: four capacitors, each loaded by the next.
const DIODE: Topology = Topology {
    n: 4,
    a: couplings([
        [-2.0, 1.0, 0.0, 0.0, 0.0],
        [1.0, -2.0, 1.0, 0.0, 0.0],
        [0.0, 1.0, -2.0, 1.0, 0.0],
        [0.0, 0.0, 1.0, -1.0, 0.0],
        [0.0; MAX],
    ]),
    b: FIRST,
    f: [0.0, 0.0, 0.0, 1.0, 0.0],
    curve: Curve::Soft,
    place: Place::Feedback,
    scale: 1.0,
};

/// The diode cascade at three capacitors.
const DIODE_THREE: Topology = Topology {
    n: 3,
    a: couplings([
        [-2.0, 1.0, 0.0, 0.0, 0.0],
        [1.0, -2.0, 1.0, 0.0, 0.0],
        [0.0, 1.0, -1.0, 0.0, 0.0],
        [0.0; MAX],
        [0.0; MAX],
    ]),
    b: FIRST,
    f: [0.0, 0.0, 1.0, 0.0, 0.0],
    curve: Curve::Soft,
    place: Place::Feedback,
    scale: 1.0,
};

/// How slowly the squelching cascade's in-loop high pass follows, against the cutoff.
const SQUELCH_HIGH_PASS: f64 = 0.15;

/// The diode cascade with a high pass in its loop (a fifth integrator following the fourth).
const DIODE_SQUELCH: Topology = Topology {
    n: 5,
    a: couplings([
        [-2.0, 1.0, 0.0, 0.0, 0.0],
        [1.0, -2.0, 1.0, 0.0, 0.0],
        [0.0, 1.0, -2.0, 1.0, 0.0],
        [0.0, 0.0, 1.0, -1.0, 0.0],
        [0.0, 0.0, 0.0, SQUELCH_HIGH_PASS, -SQUELCH_HIGH_PASS],
    ]),
    b: FIRST,
    f: [0.0, 0.0, 0.0, 1.0, -1.0],
    curve: Curve::Soft,
    place: Place::Feedback,
    scale: 1.0,
};

/// The Sallen-Key pair: two one-poles, fed back across both.
const SALLEN_KEY: Topology = Topology {
    n: 2,
    a: couplings([
        [-1.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, -1.0, 0.0, 0.0, 0.0],
        [0.0; MAX],
        [0.0; MAX],
        [0.0; MAX],
    ]),
    b: FIRST,
    f: [-1.0, 1.0, 0.0, 0.0, 0.0],
    curve: Curve::Soft,
    place: Place::Feedback,
    scale: 1.0,
};

/// The state-variable filter with its damping (beyond [`SVF_DAMPING`]) fed back through the
/// saturator.
const HOT_SVF: Topology = Topology {
    n: 2,
    a: couplings([
        [-SVF_DAMPING, -1.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0, 0.0],
        [0.0; MAX],
        [0.0; MAX],
        [0.0; MAX],
    ]),
    b: FIRST,
    f: FIRST,
    curve: Curve::Soft,
    place: Place::Feedback,
    scale: 1.0,
};

/// How far past its own self-oscillation a ringing voicing's resonance reaches at 100 %.
const PAST: f64 = 1.06;

/// One voice's two channels' integrator states.
type State = [[f64; MAX]; 2];

/// ⛔ **A circuit model**: one family's voicings, for every voice of one unit.
#[derive(Clone, Debug)]
pub struct Circuit {
    /// Its voicings, by mode.
    voicings: Vec<Voicing>,
    /// Which voicings ring (self-oscillate) at full resonance.
    rings: Vec<bool>,
    /// One state per voice.
    states: Vec<State>,
}

impl Circuit {
    /// From voicings and which of them ring.
    fn from(voicings: Vec<(Voicing, bool)>) -> Self {
        let (voicings, rings) = voicings.into_iter().unzip();
        Self {
            voicings,
            rings,
            states: Vec::new(),
        }
    }

    /// ⛔ **The transistor ladder** — modes: Low 6, 12, 18, 24; High 12, 24; Band 12, 24; Notch;
    /// Phase; Driven 24; Round 24; Buzz 24.
    #[must_use]
    pub fn ladder() -> Self {
        let ring = |tap: Tap, place: Place, curve: Curve, comp: f64, h: f64, rings: bool| {
            (
                Voicing {
                    topology: Topology {
                        place,
                        curve,
                        ..LADDER
                    },
                    tap: Read::Fixed(tap),
                    k: (0.0, 4.0 * PAST),
                    comp,
                    h,
                },
                rings,
            )
        };
        let plain = |tap: Tap| ring(tap, Place::Feedback, Curve::Soft, 0.0, 1.0, true);
        Self::from(vec![
            plain(Tap::integrator(0)),
            plain(Tap::integrator(1)),
            plain(Tap::integrator(2)),
            plain(Tap::integrator(3)),
            plain(Tap::mix(1.0, [-2.0, 1.0, 0.0, 0.0])),
            plain(Tap::mix(1.0, [-4.0, 6.0, -4.0, 1.0])),
            plain(Tap::mix(0.0, [2.0, -2.0, 0.0, 0.0])),
            plain(Tap::mix(0.0, [0.0, 4.0, -8.0, 4.0])),
            // ⚠ The notch's zero sits on the loop's own frequency: it never shows the ring.
            ring(
                Tap::mix(1.0, [-2.0, 2.0, 0.0, 0.0]),
                Place::Feedback,
                Curve::Soft,
                0.0,
                1.0,
                false,
            ),
            plain(Tap::mix(1.0, [-8.0, 24.0, -32.0, 16.0])),
            ring(Tap::integrator(3), Place::Sum, Curve::Soft, 0.0, 0.5, true),
            ring(
                Tap::integrator(3),
                Place::Feedback,
                Curve::Soft,
                1.0,
                0.7,
                true,
            ),
            ring(
                Tap::integrator(3),
                Place::Sum,
                Curve::Lopsided,
                0.0,
                0.8,
                true,
            ),
        ])
    }

    /// ⛔ **The diode cascade** — modes: Low 24, Low 18, Squelch 24.
    #[must_use]
    pub fn diode() -> Self {
        let tuned = |topology: Topology| {
            let (w, k) = topology.crossing();
            (
                Topology {
                    scale: 1.0 / w,
                    ..topology
                },
                k,
            )
        };
        let (four, k4) = tuned(DIODE);
        let (three, k3) = tuned(DIODE_THREE);
        let (squelch, ks) = tuned(DIODE_SQUELCH);
        Self::from(vec![
            (
                Voicing {
                    topology: four,
                    tap: Read::Fixed(Tap::integrator(3)),
                    k: (0.0, k4 * PAST),
                    comp: 0.0,
                    h: 1.5,
                },
                true,
            ),
            (
                Voicing {
                    topology: three,
                    tap: Read::Fixed(Tap::integrator(2)),
                    k: (0.0, k3 * PAST),
                    comp: 0.0,
                    h: 1.5,
                },
                true,
            ),
            (
                Voicing {
                    topology: squelch,
                    tap: Read::Fixed(Tap::integrator(3)),
                    // ⚠ Never quite sustains: it squelches.
                    k: (0.0, ks * 0.9),
                    comp: 0.0,
                    h: 2.0,
                },
                false,
            ),
        ])
    }

    /// ⛔ **The Sallen-Key pair** — modes: Low 12, High 12, Band 12, Howl Low, Howl Band.
    #[must_use]
    pub fn sallen_key() -> Self {
        let voice = |tap: Tap, place: Place, top: f64, h: f64| {
            (
                Voicing {
                    topology: Topology {
                        place,
                        ..SALLEN_KEY
                    },
                    tap: Read::Fixed(tap),
                    k: (0.0, top),
                    comp: 0.0,
                    h,
                },
                true,
            )
        };
        let low = Tap::integrator(1);
        let band = Tap::mix(0.0, [2.0, -2.0, 0.0, 0.0]);
        Self::from(vec![
            voice(low, Place::Feedback, 2.0 * PAST, 1.5),
            voice(
                Tap::mix(1.0, [-2.0, 1.0, 0.0, 0.0]),
                Place::Feedback,
                2.0 * PAST,
                1.5,
            ),
            voice(band, Place::Feedback, 2.0 * PAST, 1.5),
            // ⚠ Howling: sustaining from 83 % up, the whole sum saturating.
            voice(low, Place::Sum, 2.4, 1.2),
            voice(band, Place::Sum, 2.4, 1.2),
        ])
    }

    /// ⛔ **The saturating state-variable filter** — modes: Low, Band, High, Notch, All-Pass
    /// (soft), then Low through the hard clip, the fold, the lopsided curve and the crush.
    #[must_use]
    pub fn hot() -> Self {
        // The total damping K = k + SVF_DAMPING runs from √2 to −0.04: past zero it sustains.
        let top = core::f64::consts::SQRT_2 - SVF_DAMPING;
        let bottom = -0.04 - SVF_DAMPING;
        let voice = |tap: Read, curve: Curve, rings: bool| {
            (
                Voicing {
                    topology: Topology { curve, ..HOT_SVF },
                    tap,
                    k: (top, bottom),
                    comp: 0.0,
                    h: 1.0,
                },
                rings,
            )
        };
        let low = Read::Fixed(Tap::integrator(1));
        Self::from(vec![
            voice(low, Curve::Soft, true),
            voice(Read::Band, Curve::Soft, true),
            voice(
                Read::Fixed(Tap::mix(1.0, [-SVF_DAMPING, -1.0, 0.0, 0.0])),
                Curve::Soft,
                true,
            ),
            voice(Read::Notch, Curve::Soft, false),
            voice(Read::AllPass, Curve::Soft, true),
            voice(low, Curve::Hard, true),
            voice(low, Curve::Fold, true),
            voice(low, Curve::Lopsided, true),
            voice(low, Curve::Steps, true),
        ])
    }

    /// The voicing at a mode; past the end, the first.
    fn voicing(&self, mode: usize) -> Voicing {
        self.voicings
            .get(mode)
            .or_else(|| self.voicings.first())
            .copied()
            .unwrap_or(Voicing {
                topology: LADDER,
                tap: Read::Fixed(Tap::integrator(3)),
                k: (0.0, 0.0),
                comp: 0.0,
                h: 1.0,
            })
    }

    /// ⛔ Whether mode `mode` self-oscillates on its cutoff at full resonance.
    #[must_use]
    pub fn rings(&self, mode: usize) -> bool {
        self.rings.get(mode).copied().unwrap_or(false)
    }

    /// The resonance `k` a voicing runs at.
    fn k_of(voicing: &Voicing, resonance: f64) -> f64 {
        let r = if resonance.is_finite() {
            resonance.clamp(0.0, 1.0)
        } else {
            0.0
        };
        voicing.k.0 + (voicing.k.1 - voicing.k.0) * r
    }

    /// The hardness at a shape.
    fn hardness(voicing: &Voicing, shape: f64) -> f64 {
        let shape = if shape.is_finite() {
            shape.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        voicing.h * (2.0 * shape).exp2()
    }

    /// The crush's steps at a shape (the crushing voicing only).
    fn steps(shape: f64) -> f64 {
        let shape = if shape.is_finite() {
            shape.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        (5.0 - 3.0 * shape).exp2()
    }
}

impl FilterModel for Circuit {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.states = vec![[[0.0; MAX]; 2]; voices];
    }

    fn reset(&mut self) {
        self.states.fill([[0.0; MAX]; 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(state) = self.states.get_mut(voice) {
            *state = [[0.0; MAX]; 2];
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let voicing = self.voicing(settings.mode);
        let Some(state) = self.states.get_mut(voice) else {
            return;
        };
        let k = Self::k_of(&voicing, settings.resonance);
        let h = Self::hardness(&voicing, settings.shape);
        let steps = Self::steps(settings.shape);
        let tap = voicing.tap.tap(k);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        let n = voicing.topology.n;
        let mut solved: Option<(f64, Solved)> = None;
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let cutoff = settings.cutoff_of(channel);
            let reuse = matches!(solved, Some((at, _)) if at == cutoff);
            if !reuse {
                let g = math::warp(cutoff, settings.rate) * voicing.topology.scale;
                solved = Some((cutoff, voicing.topology.solve(g, k, voicing.comp, h, steps)));
            }
            let Some((_, solved)) = solved.as_ref() else {
                continue;
            };
            let s = &mut state[channel];
            for sample in lane.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let (u, v) = solved.step(s, x);
                let wet = read(&tap, u, &v, n) * drive.pull;
                *sample = (wet - dry) * mix + dry;
            }
            for value in s.iter_mut() {
                *value = math::clean(*value);
            }
        }
    }

    fn response_db(&self, settings: &FilterSettings, freq: f64) -> f64 {
        self.response(settings, freq).db()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Circuit {
    /// ⛔ The small-signal response, as a complex number (the face's phase view too).
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let voicing = self.voicing(settings.mode);
        let k = Self::k_of(&voicing, settings.resonance);
        let g = math::warp(settings.cutoff, settings.rate) * voicing.topology.scale;
        let w = math::analog(freq, settings.rate, g);
        let h = voicing
            .topology
            .response(w, k, voicing.comp, &voicing.tap.tap(k));
        math::mixed(h, settings.mix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladder_sustains_at_four_and_the_sallen_key_at_two() {
        let (w, k) = LADDER.crossing();
        assert!((w - 1.0).abs() < 1e-6 && (k - 4.0).abs() < 1e-6, "{w} {k}");
        let (w, k) = SALLEN_KEY.crossing();
        assert!((w - 1.0).abs() < 1e-6 && (k - 2.0).abs() < 1e-6, "{w} {k}");
        // The diode cascade's crossing is its own, and finite.
        let (w, k) = DIODE.crossing();
        assert!(w > 0.1 && w < 10.0 && k > 1.0 && k < 100.0, "{w} {k}");
    }

    #[test]
    fn every_ladder_tap_has_the_slope_it_says() {
        let ladder = Circuit::ladder();
        let at_cutoff = |mode: usize, cutoff: f64, freq: f64| {
            ladder.response_db(
                &FilterSettings {
                    mode,
                    cutoff,
                    ..FilterSettings::default()
                },
                freq,
            )
        };
        let at = |mode: usize, freq: f64| at_cutoff(mode, 500.0, freq);
        for (mode, slope) in [(0, 6.0), (1, 12.0), (2, 18.0), (3, 24.0)] {
            // Three octaves above a low cutoff, clear of the trapezoidal map's steepening.
            let fall = at_cutoff(mode, 100.0, 800.0) - at_cutoff(mode, 100.0, 1_600.0);
            assert!((fall - slope).abs() < 1.0, "mode {mode}: {fall}");
            assert!(at(mode, 10.0).abs() < 0.05);
        }
        // The high passes rise at their slopes; the notch is deep at the cutoff.
        assert!((at(4, 60.0) - at(4, 30.0) - 12.0).abs() < 1.0);
        assert!((at(5, 60.0) - at(5, 30.0) - 24.0).abs() < 1.0);
        assert!(at(8, 500.0) < -60.0);
        // The phase mix is flat with no resonance.
        for freq in [50.0, 500.0, 5_000.0] {
            assert!(at(9, freq).abs() < 0.01, "{}", at(9, freq));
        }
    }
}
