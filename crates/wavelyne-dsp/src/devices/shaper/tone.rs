//! ⛔ **The filter shaper** — a multimode filter whose cutoff (lane A) and resonance (lane B) are
//! drawn (TASK-649).
//!
//! Low pass, high pass, band pass, notch or peak; 6, 12 or 24 dB/oct; clean, or warm (drive into
//! it and a saturated resonance, as `Wavelyne Filter`'s state-variable topology does); the cutoff
//! between a low and a high the producer sets (20.6 Hz → 21.1 kHz), spread apart between the
//! channels by up to five octaves, following the played note; and self-oscillation when asked.
//!
//! ⚠ **Its coefficients are solved every sample** — the crate's zero-delay-feedback state
//! variable — so a cutoff drawn at audio rate is followed, not stepped.

use super::state::BANDS;
use crate::device::CHANNELS;
use crate::filter::{Band, OnePole, Shape, Svf};
use crate::shaper::{Curve, Shaper};

/// ⛔ The filter's types, in the selector's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FilterType {
    /// Below passes.
    #[default]
    LowPass,
    /// Above passes.
    HighPass,
    /// A band passes.
    BandPass,
    /// A band is taken out.
    Notch,
    /// A band is lifted.
    Peak,
}

impl FilterType {
    /// The type a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::HighPass,
            2 => Self::BandPass,
            3 => Self::Notch,
            4 => Self::Peak,
            _ => Self::LowPass,
        }
    }
}

/// ⛔ The filter's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ToneSettings {
    /// Which type.
    pub(crate) kind: FilterType,
    /// 0: 6, 1: 12, 2: 24 dB/oct.
    pub(crate) slope: usize,
    /// Drive and a saturated resonance.
    pub(crate) warm: bool,
    /// That saturation clipped hard rather than rounded.
    pub(crate) hard: bool,
    /// The cutoff at the curve's bottom, Hz.
    pub(crate) low: f64,
    /// At its top, Hz.
    pub(crate) high: f64,
    /// The resonance lane B's top reaches, 0 → 1.
    pub(crate) resonance: f64,
    /// The channels apart, semitones.
    pub(crate) spread: f64,
    /// Drive, linear.
    pub(crate) drive: f64,
    /// Let it ring.
    pub(crate) self_oscillation: bool,
    /// How far the cutoff follows the note, 0 → 1.
    pub(crate) key_track: f64,
    /// The peak's lift, dB.
    pub(crate) peak_gain: f64,
}

/// One channel of one band.
#[derive(Clone, Copy, Debug, Default)]
struct Channel {
    /// The first section.
    first: Svf,
    /// The second, at 24 dB/oct.
    second: Svf,
    /// The 6 dB/oct pole.
    pole: OnePole,
    /// The warm resonance's saturation.
    shaper: Shaper,
}

/// ⛔ **The filter shaper's state** — a filter per channel per band.
#[derive(Clone, Debug)]
pub(crate) struct Tone {
    /// `[band][channel]`.
    channels: [[Channel; CHANNELS]; BANDS],
    /// The rate.
    rate: f64,
}

impl Tone {
    /// A filter at `rate`.
    pub(crate) fn new(rate: f64) -> Self {
        let channel = Channel {
            shaper: Shaper::new(Curve::Tanh),
            ..Channel::default()
        };
        Self {
            channels: [[channel; CHANNELS]; BANDS],
            rate,
        }
    }

    /// Empty every filter.
    pub(crate) fn reset(&mut self) {
        for channel in self.channels.iter_mut().flatten() {
            channel.first.reset();
            channel.second.reset();
            channel.pole.reset();
            channel.shaper.reset();
        }
    }

    /// ⛔ **The cutoff, Hz, at curve value `a`** — from the low to the high on a log scale, the
    /// depth pulling the curve's bottom up towards its top, and the note's key tracking.
    #[must_use]
    pub(crate) fn cutoff(settings: &ToneSettings, a: f64, depth: f64, note: u8) -> f64 {
        let travel = depth.mul_add(a - 1.0, 1.0);
        let low = settings.low.max(1.0);
        let high = settings.high.max(1.0);
        let track = (settings.key_track * (f64::from(note) - 60.0) / 12.0).exp2();
        low * (high / low).powf(travel) * track
    }

    /// ⛔ **One band's frame through the filter** — `a` its cutoff lane, `b` its resonance lane.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn process(
        &mut self,
        settings: &ToneSettings,
        band: usize,
        input: [f64; CHANNELS],
        a: f64,
        b: f64,
        depth: f64,
        note: u8,
    ) -> [f64; CHANNELS] {
        let centre = Self::cutoff(settings, a, depth, note);
        let ceiling = self.rate * 0.45;
        let resonance = (b * settings.resonance).clamp(0.0, 1.0);
        // ⚠ A Butterworth corner at no resonance, so a low-pass drawn wide open is flat.
        let q = core::f64::consts::FRAC_1_SQRT_2
            + resonance
                * resonance
                * if settings.self_oscillation {
                    40.0
                } else {
                    12.0
                };
        let mut out = [0.0; CHANNELS];
        let Some(pair) = self.channels.get_mut(band) else {
            return input;
        };
        for (channel, state) in pair.iter_mut().enumerate() {
            let side = if channel == 0 { -1.0 } else { 1.0 };
            let freq = (centre * (side * settings.spread / 24.0).exp2()).clamp(10.0, ceiling);
            let x = if settings.warm {
                input[channel] * settings.drive
            } else {
                input[channel]
            };
            let filtered = if settings.slope == 0
                && matches!(settings.kind, FilterType::LowPass | FilterType::HighPass)
            {
                state.pole.set_frequency(freq, self.rate);
                let low = state.pole.process(x);
                if settings.kind == FilterType::LowPass {
                    low
                } else {
                    x - low
                }
            } else {
                let shape = match settings.kind {
                    FilterType::LowPass => Shape::LowPass,
                    FilterType::HighPass => Shape::HighPass,
                    FilterType::BandPass => Shape::BandPass,
                    FilterType::Notch => Shape::Notch,
                    FilterType::Peak => Shape::Bell,
                };
                let gain_db = if settings.kind == FilterType::Peak {
                    settings.peak_gain
                } else {
                    0.0
                };
                let steep = settings.slope == 2;
                // ⚠ At 24 dB/oct the first section is the gentle Butterworth pole pair and the
                // second carries the resonance; a peak and a notch stay one section.
                let cascade =
                    steep && !matches!(settings.kind, FilterType::Peak | FilterType::Notch);
                let first_q = if cascade { 0.541 } else { q };
                state.first.set(
                    Band {
                        shape,
                        freq_hz: freq,
                        q: first_q,
                        gain_db,
                    },
                    self.rate,
                );
                // ⚠ Warm needs the band tap for its resonance, so it reads the three taps and
                // mixes them itself (a peak has no tap of its own and stays clean).
                let saturating = settings.warm && settings.kind != FilterType::Peak;
                let mut band_tap = 0.0;
                let mut y = if saturating {
                    let taps = state.first.process_taps(x);
                    band_tap = taps.band;
                    match settings.kind {
                        FilterType::HighPass => taps.high,
                        FilterType::BandPass => taps.band,
                        FilterType::Notch => taps.low + taps.high,
                        FilterType::LowPass | FilterType::Peak => taps.low,
                    }
                } else {
                    state.first.process(x)
                };
                if cascade {
                    state.second.set(
                        Band {
                            shape,
                            freq_hz: freq,
                            q: q.max(1.307),
                            gain_db,
                        },
                        self.rate,
                    );
                    y = state.second.process(y);
                }
                if saturating {
                    // ⛔ The resonance saturated off the loop's band tap, as Wavelyne Filter's
                    // state-variable topology: clean at low resonance, singing at high — softly
                    // (warm) or clipped flat (hard), by the crate's one anti-aliased shaper.
                    state.shaper.set_curve(if settings.hard {
                        Curve::HardClip
                    } else {
                        Curve::Tanh
                    });
                    y += state.shaper.process(band_tap * resonance) * 0.2;
                }
                y
            };
            out[channel] = if settings.warm {
                filtered / settings.drive.sqrt().max(1.0)
            } else {
                filtered
            };
        }
        out
    }
}
