//! ⛔⛔ **THE STORM'S PHYSICS, AS FORMULAS** — TASK-467 (PRD FR-143).
//!
//! Every number Wavelyne Storm makes a sound from is one of these, written from the published
//! equation and tested against it (the Verify line: *"tests against each model's formula"*):
//!
//! - **Rain's drop sizes**: Marshall and Palmer's exponential, `N(D) = N₀·e^(−ΛD)` with
//!   `Λ = 4.1·R^−0.21` mm⁻¹ and `N₀ = 8 000` m⁻³ mm⁻¹, cut to 0.3–6 mm.
//! - **How fast a drop lands**: the Gunn–Kinzer fit `v(D) = 9.65 − 10.3·e^(−0.6D)` m/s.
//! - **How many land**: the flux `∫ N(D)·v(D) dD`, in closed form.
//! - **A bubble's ring**: Minnaert's `f₀ = (1/2πa)·√(3γp₀/ρ)`, damped by radiation, viscosity
//!   and heat, which van den Doel's liquid sounds measured as one decay rate.
//! - **Thunder's air**: ISO 9613-1's pure-tone absorption for a temperature, a humidity and a
//!   pressure, and the speed of sound `c = 331.3 + 0.606·T` m/s.
//!
//! ⚠ Facts implemented from scratch: no code and no table is copied from a standard's text. ⛔ No
//! sample and no recording anywhere — every drop, bubble, crack and gust is synthesized.

use core::f64::consts::{PI, TAU};

/// Marshall and Palmer's intercept `N₀`, drops per cubic metre per millimetre of diameter.
pub const MP_N0: f64 = 8_000.0;
/// The smallest drop the storm draws, in millimetres.
pub const D_MIN_MM: f64 = 0.3;
/// The largest, in millimetres: a drop bigger than this breaks up as it falls.
pub const D_MAX_MM: f64 = 6.0;

/// ⛔ **Marshall and Palmer's slope `Λ`**, mm⁻¹, for a rain rate in mm/h. ⚠ A rate of zero or less
/// is the drizzle floor rather than an infinity: the device draws no drops at zero anyway.
#[must_use]
pub fn mp_lambda(rain_mm_h: f64) -> f64 {
    4.1 * rain_mm_h.max(1e-6).powf(-0.21)
}

/// The share of the cut distribution at or below `d_mm` — the analytic CDF a sampled histogram is
/// held to (FR-001's Kolmogorov–Smirnov test).
#[must_use]
pub fn mp_cdf(d_mm: f64, lambda: f64) -> f64 {
    let d = d_mm.clamp(D_MIN_MM, D_MAX_MM);
    let span = 1.0 - (-lambda * (D_MAX_MM - D_MIN_MM)).exp();
    (1.0 - (-lambda * (d - D_MIN_MM)).exp()) / span
}

/// ⛔ **A drop's diameter, in mm, for a uniform draw `unit`** — the cut exponential's inverse CDF,
/// so a histogram of draws IS Marshall–Palmer.
#[must_use]
pub fn mp_diameter(unit: f64, lambda: f64) -> f64 {
    let span = 1.0 - (-lambda * (D_MAX_MM - D_MIN_MM)).exp();
    let u = unit.clamp(0.0, 1.0 - 1e-12);
    (D_MIN_MM - (1.0 - u * span).ln() / lambda).clamp(D_MIN_MM, D_MAX_MM)
}

/// ⛔ **Terminal velocity**, m/s, for a diameter in mm — the Gunn–Kinzer fit (FR-003).
#[must_use]
pub fn terminal_velocity(d_mm: f64) -> f64 {
    10.3f64.mul_add(-(-0.6 * d_mm).exp(), 9.65).max(0.0)
}

/// ⛔ **How many drops land on a square metre in a second** at `rain_mm_h` — `∫ N(D)·v(D) dD`
/// over 0.3–6 mm, in closed form (FR-002's rate). ⚠ Zero at zero.
#[must_use]
pub fn drop_flux(rain_mm_h: f64) -> f64 {
    if rain_mm_h <= 0.0 {
        return 0.0;
    }
    let lambda = mp_lambda(rain_mm_h);
    let (a, b, c) = (9.65, 10.3, 0.6);
    let slow = (-lambda * D_MIN_MM).exp() - (-lambda * D_MAX_MM).exp();
    let fast = (-(lambda + c) * D_MIN_MM).exp() - (-(lambda + c) * D_MAX_MM).exp();
    // ⚠ m⁻³·mm⁻¹ × m/s × mm = m⁻²·s⁻¹.
    MP_N0 * (a * slow / lambda - b * fast / (lambda + c))
}

/// Air's ratio of specific heats, the bubble's gas.
const GAMMA: f64 = 1.4;
/// The pressure at the water's surface, Pa.
const P0: f64 = 101_325.0;
/// Water's density, kg/m³.
const RHO_WATER: f64 = 998.2;
/// The speed of sound in water, m/s — what a bubble radiates into.
const C_WATER: f64 = 1_481.0;
/// Water's viscosity, Pa·s.
const MU_WATER: f64 = 1.0e-3;
/// Air's thermal diffusivity, m²/s — the bubble's heat leaving through its wall.
const THERMAL_DIFFUSIVITY: f64 = 2.0e-5;

/// `√(3γp₀/ρ)`, m/s: Minnaert's constant.
fn minnaert_speed() -> f64 {
    (3.0 * GAMMA * P0 / RHO_WATER).sqrt()
}

/// ⛔ **Minnaert's resonance**, Hz, for a bubble of `radius_m` (FR-005).
#[must_use]
pub fn minnaert_hz(radius_m: f64) -> f64 {
    minnaert_speed() / (TAU * radius_m.max(1e-6))
}

/// The radius, in metres, whose Minnaert resonance is `hz` — the inverse, for key-snapped bubbles.
#[must_use]
pub fn bubble_radius_for_hz(hz: f64) -> f64 {
    minnaert_speed() / (TAU * hz.max(1.0))
}

/// The smallest bubble the storm rings, metres (FR-006's range).
pub const BUBBLE_MIN_M: f64 = 0.000_5;
/// The largest, metres.
pub const BUBBLE_MAX_M: f64 = 0.005;

/// ⛔⛔ **A BUBBLE'S DECAY RATE**, 1/s, for `radius_m`: the sum of three dampings (FR-005).
///
/// ▶ Each loss is a dimensionless damping `δ` and decays the ring at `β = δ·ω₀/2`:
///
/// - **radiation**, `δ = ω₀a/c` — the ring leaving as sound;
/// - **viscosity**, `δ = 4μ/(ρω₀a²)`;
/// - **heat**, `δ = 3(γ−1)·√(D/2ω₀)/a` — the gas warmed and cooled through its wall, in the
///   thin boundary layer a bubble this size has.
///
/// ⚠ At a millimetre this is about 420/s, where van den Doel's measured fit
/// `0.043·f₀ + 0.0014·f₀^1.5` gives 404/s: the physics and the measurement agree within a few
/// per cent, and the test holds the rendered decay to this law.
#[must_use]
pub fn bubble_damping(radius_m: f64) -> f64 {
    let a = radius_m.max(1e-6);
    let omega = TAU * minnaert_hz(a);
    let radiation = omega * a / C_WATER;
    let viscous = 4.0 * MU_WATER / (RHO_WATER * omega * a * a);
    let thermal = 3.0 * (GAMMA - 1.0) * (THERMAL_DIFFUSIVITY / (2.0 * omega)).sqrt() / a;
    (radiation + viscous + thermal) * omega / 2.0
}

/// ⛔ **The speed of sound in air**, m/s, at `temp_c` — what a strike's segments arrive by
/// (FR-011).
#[must_use]
pub fn speed_of_sound(temp_c: f64) -> f64 {
    0.606f64.mul_add(temp_c.clamp(-40.0, 50.0), 331.3)
}

/// ⛔ **The air thunder crosses**: a temperature, a relative humidity and a pressure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// Degrees Celsius.
    pub temp_c: f64,
    /// Relative humidity, per cent.
    pub humidity_pct: f64,
    /// Kilopascals.
    pub pressure_kpa: f64,
}

impl Air {
    /// A temperate day at sea level.
    pub const STANDARD: Self = Self {
        temp_c: 20.0,
        humidity_pct: 70.0,
        pressure_kpa: 101.325,
    };
}

/// ⛔⛔ **ISO 9613-1's pure-tone absorption**, dB per metre, at `freq_hz` through `air` (FR-012).
///
/// ▶ Oxygen's and nitrogen's relaxation frequencies from the humidity (the molar concentration of
/// water vapour from the saturation pressure's fit), then the classical and rotational term and
/// the two vibrational ones. ⚠ A humidity of zero or a temperature far below freezing still
/// answers a finite figure (the plan's edge cases).
#[must_use]
pub fn absorption_db_per_m(freq_hz: f64, air: Air) -> f64 {
    let t = air.temp_c.clamp(-40.0, 50.0) + 273.15;
    let t0 = 293.15;
    let t01 = 273.16;
    let pr = 101.325;
    let pa = air.pressure_kpa.clamp(50.0, 120.0) / pr;
    let rh = air.humidity_pct.clamp(0.0, 100.0);
    let c = (-6.8346f64).mul_add((t01 / t).powf(1.261), 4.6151);
    let psat = 10f64.powf(c);
    // ⚠ A floor under the vapour's concentration keeps the relaxation frequencies finite at 0 %.
    let h = (rh * psat / pa).max(1e-6);
    let fr_o = pa * (24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h));
    let fr_n = pa
        * (t / t0).powf(-0.5)
        * (9.0 + 280.0 * h * (-4.170 * ((t / t0).powf(-1.0 / 3.0) - 1.0)).exp());
    let f2 = freq_hz * freq_hz;
    8.686
        * f2
        * (1.84e-11 / pa * (t / t0).sqrt()
            + (t / t0).powf(-2.5)
                * (0.01275 * (-2239.1 / t).exp() / (fr_o + f2 / fr_o)
                    + 0.1068 * (-3352.0 / t).exp() / (fr_n + f2 / fr_n)))
}

/// ⛔ **Where a distance has taken `db` decibels out**, in Hz: the frequency at which ISO 9613-1's
/// absorption over `distance_m` reaches `db`. ⚠ Bisected on a log axis, off the audio thread —
/// the tables are built from it.
#[must_use]
pub fn frequency_absorbed_by(db: f64, distance_m: f64, air: Air) -> f64 {
    let (mut low, mut high) = (20.0f64.ln(), 96_000.0f64.ln());
    if absorption_db_per_m(96_000.0, air) * distance_m < db {
        return 96_000.0;
    }
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if absorption_db_per_m(mid.exp(), air) * distance_m < db {
            low = mid;
        } else {
            high = mid;
        }
    }
    (0.5 * (low + high)).exp()
}

/// A one-pole low-pass's coefficient for `cutoff_hz` at `sample_rate`: `y += a·(x − y)`.
#[must_use]
pub fn one_pole(cutoff_hz: f64, sample_rate: f64) -> f64 {
    1.0 - (-TAU * cutoff_hz.clamp(1.0, 0.49 * sample_rate) / sample_rate).exp()
}

/// ⛔ **The pole of `stages` one-poles in a row that take exactly 6 dB out at `f6_hz`** — the
/// distance filter's shape: a cascade's loss at a frequency is `stages·10·log₁₀(1 + (f/p)²)`.
#[must_use]
pub fn cascade_pole_hz(f6_hz: f64, stages: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let per_stage = 6.0 / stages.max(1) as f64;
    let ratio = (10f64.powf(per_stage / 10.0) - 1.0).sqrt();
    f6_hz / ratio
}

/// ⛔ **An exponential wait**, for a uniform draw in `0..1` — Poisson's inter-arrival.
#[must_use]
pub fn exponential(unit: f64) -> f64 {
    -(1.0 - unit.clamp(0.0, 1.0 - 1e-12)).ln()
}

/// ⛔ **How likely a drop is to trap a bubble** as it lands on water, for its diameter: the two
/// regular-entrainment bands, 0.8–1.1 mm and 2–3 mm, scaled by the Bubbles control.
#[must_use]
pub fn entrainment(d_mm: f64, bubbles: f64) -> f64 {
    let small = (-((d_mm - 0.95) / 0.12).powi(2)).exp();
    let large = (-((d_mm - 2.5) / 0.4).powi(2)).exp();
    (bubbles.clamp(0.0, 1.0) * (small + 0.8 * large)).clamp(0.0, 1.0)
}

/// ⛔ **A bubble's radius for the drop that trapped it**, metres, inside 0.5–5 mm.
#[must_use]
pub fn bubble_radius_for_drop(d_mm: f64) -> f64 {
    (0.000_5 + 0.000_75 * (d_mm - D_MIN_MM)).clamp(BUBBLE_MIN_M, BUBBLE_MAX_M)
}

/// ⛔ **A contact pulse's length**, seconds: the Hertzian impact, `τ ∝ D·v^−0.2`.
#[must_use]
pub fn contact_seconds(d_mm: f64, velocity: f64) -> f64 {
    (0.000_12 * d_mm * velocity.max(0.5).powf(-0.2)).clamp(0.000_05, 0.002)
}

/// `π`, for the half-sine pulse.
pub(crate) const HALF_TURN: f64 = PI;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_drop_size_histogram_is_marshall_palmer() {
        // ⛔ FR-001: a histogram of drawn diameters at 10 mm/h against the cut exponential's
        // analytic CDF — the Kolmogorov–Smirnov statistic under 0.01.
        let lambda = mp_lambda(10.0);
        assert!((lambda - 4.1 * 10f64.powf(-0.21)).abs() < 1e-12);
        let mut stream = crate::rng::stream(7, "storm/test/sizes");
        let mut drawn: Vec<f64> = (0..200_000)
            .map(|_| mp_diameter(stream.unit(), lambda))
            .collect();
        drawn.sort_by(f64::total_cmp);
        let n = drawn.len() as f64;
        let mut worst = 0.0_f64;
        for (index, d) in drawn.iter().enumerate() {
            let analytic = mp_cdf(*d, lambda);
            let below = index as f64 / n;
            let above = (index + 1) as f64 / n;
            worst = worst
                .max((analytic - below).abs())
                .max((analytic - above).abs());
        }
        assert!(worst < 0.01, "KS statistic {worst}");
        assert!(drawn.first().is_some_and(|d| *d >= D_MIN_MM));
        assert!(drawn.last().is_some_and(|d| *d <= D_MAX_MM));
    }

    #[test]
    fn terminal_velocity_matches_gunn_and_kinzer_within_three_per_cent() {
        // ⛔ FR-003: Gunn and Kinzer's measured fall speeds (1949), m/s.
        for (d, measured) in [
            (0.5, 2.06),
            (1.0, 4.03),
            (2.0, 6.49),
            (3.0, 8.06),
            (5.0, 9.09),
        ] {
            let v = terminal_velocity(d);
            assert!(
                (v - measured).abs() / measured < 0.03,
                "{d} mm fell at {v:.3} m/s, measured {measured}"
            );
        }
    }

    #[test]
    fn the_flux_is_the_integral_of_size_times_speed() {
        // ⛔ The closed form against a numerical integral of N(D)·v(D), at three rates; and none
        // at all at zero.
        for rate in [0.5, 10.0, 120.0] {
            let lambda = mp_lambda(rate);
            let steps = 200_000;
            let dd = (D_MAX_MM - D_MIN_MM) / f64::from(steps);
            let mut sum = 0.0;
            for k in 0..steps {
                let d = D_MIN_MM + (f64::from(k) + 0.5) * dd;
                sum += MP_N0 * (-lambda * d).exp() * terminal_velocity(d) * dd;
            }
            let closed = drop_flux(rate);
            assert!(
                (closed - sum).abs() / sum < 1e-6,
                "{rate} mm/h: {closed} against {sum}"
            );
        }
        assert_eq!(drop_flux(0.0), 0.0);
        // ⚠ Heavier rain, more drops.
        assert!(drop_flux(50.0) > drop_flux(5.0));
    }

    #[test]
    fn minnaert_rings_three_point_three_kilohertz_at_a_millimetre() {
        // ⛔ FR-005: f₀·a = √(3γp₀/ρ)/2π ≈ 3.29 m·Hz.
        let f = minnaert_hz(0.001);
        assert!((f - 3_286.0).abs() < 5.0, "{f}");
        for radius in [0.000_5, 0.001, 0.002, 0.005] {
            let back = bubble_radius_for_hz(minnaert_hz(radius));
            assert!((back - radius).abs() < 1e-12);
        }
    }

    #[test]
    fn a_bubbles_damping_agrees_with_the_measured_law() {
        // ⚠ van den Doel's fit of measured bubbles, 0.043·f₀ + 0.0014·f₀^1.5 (1/s), against the
        // three physical losses — within a fifth across the storm's range of radii.
        for radius in [0.000_7, 0.001, 0.002, 0.004] {
            let f = minnaert_hz(radius);
            let measured = 0.043 * f + 0.0014 * f.powf(1.5);
            let physics = bubble_damping(radius);
            assert!(
                (physics - measured).abs() / measured < 0.2,
                "{radius} m: {physics:.1}/s against {measured:.1}/s"
            );
        }
    }

    #[test]
    fn the_speed_of_sound_rises_with_the_temperature() {
        assert!((speed_of_sound(0.0) - 331.3).abs() < 1e-12);
        assert!((speed_of_sound(20.0) - 343.42).abs() < 1e-9);
    }

    #[test]
    fn iso_9613_1_matches_the_published_absorption_within_half_a_decibel_a_kilometre() {
        // ⛔ FR-012: the standard's published pure-tone figures (ISO 9613-2, table 2: dB/km at
        // the octave bands' exact mid-frequencies), 500 Hz to 8 kHz, at six climates.
        let rows: [(f64, f64, [f64; 5]); 6] = [
            (10.0, 70.0, [1.9, 3.7, 9.7, 32.8, 117.0]),
            (20.0, 70.0, [2.8, 5.0, 9.0, 22.9, 76.6]),
            (30.0, 70.0, [3.1, 7.4, 12.7, 23.1, 59.3]),
            (15.0, 20.0, [2.7, 8.2, 28.2, 88.8, 202.0]),
            (15.0, 50.0, [2.2, 4.2, 10.8, 36.2, 129.0]),
            (15.0, 80.0, [2.4, 4.1, 8.3, 23.7, 82.8]),
        ];
        for (temp_c, humidity_pct, published) in rows {
            let air = Air {
                temp_c,
                humidity_pct,
                pressure_kpa: 101.325,
            };
            for (k, want) in published.iter().enumerate() {
                // 500 Hz is band −1 from 1 kHz; the exact mid-frequency is 1000·10^(3n/10).
                #[allow(clippy::cast_precision_loss)]
                let band = k as f64 - 1.0;
                let f = 1_000.0 * 10f64.powf(3.0 * band / 10.0);
                let per_km = absorption_db_per_m(f, air) * 1_000.0;
                assert!(
                    (per_km - want).abs() < 0.5,
                    "{temp_c} °C {humidity_pct} %: {f:.0} Hz absorbed {per_km:.2} dB/km, \
                     published {want}"
                );
            }
        }
        // ⚠ The plan's edge: far below freezing and bone dry is still a finite answer.
        let harsh = Air {
            temp_c: -25.0,
            humidity_pct: 0.0,
            pressure_kpa: 101.325,
        };
        assert!(absorption_db_per_m(4_000.0, harsh).is_finite());
    }

    #[test]
    fn the_distance_filter_takes_six_decibels_where_the_air_does() {
        let air = Air::STANDARD;
        for distance in [200.0, 1_000.0, 5_000.0] {
            let f6 = frequency_absorbed_by(6.0, distance, air);
            assert!(
                (absorption_db_per_m(f6, air) * distance - 6.0).abs() < 1e-6,
                "{distance} m"
            );
            for stages in 1..=3 {
                let pole = cascade_pole_hz(f6, stages);
                #[allow(clippy::cast_precision_loss)]
                let loss = stages as f64 * 10.0 * (1.0 + (f6 / pole).powi(2)).log10();
                assert!((loss - 6.0).abs() < 1e-9, "{stages} stages lose {loss} dB");
            }
        }
        // ⚠ Farther is darker.
        assert!(frequency_absorbed_by(6.0, 5_000.0, air) < frequency_absorbed_by(6.0, 500.0, air));
    }

    #[test]
    fn a_bubble_is_trapped_in_the_two_entrainment_bands() {
        assert!(entrainment(0.95, 1.0) > 0.9);
        assert!(entrainment(2.5, 1.0) > 0.7);
        assert!(entrainment(1.7, 1.0) < 0.2);
        assert_eq!(entrainment(0.95, 0.0), 0.0);
        for d in [0.3, 1.0, 3.0, 6.0] {
            let a = bubble_radius_for_drop(d);
            assert!((BUBBLE_MIN_M..=BUBBLE_MAX_M).contains(&a));
        }
    }
}
