//! ⛔⛔ **WAVELYNE SIREN'S SOUNDS** — TASK-463 (Freally Klaxon's plan, its FR-015 and FR-016): sixty
//! and more, in five kinds — sirens, dub, rave stabs, zaps and springs — beside the twelve rotor
//! models ([`super::rotor::ROTOR_MODELS`]).
//!
//! ⛔ **Every one is authored here**, as controls and, where it plays one, a pattern and a matrix: no
//! sample and no preset is taken from anywhere. A preset is applied as one undo step — its controls
//! and its block together (`wavelyne_app::siren`).
//!
//! ## ⛔ How a pattern is written
//!
//! One character a step: `x` sounds, `X` sounds accented, `~` sounds and ties into the next, `=`
//! accented and tied, `.` rests. Sixteen are repeated to fill thirty-two, so Steps at 16 or 32
//! both play it whole. The pitches, when given, are one a step in semitones, repeated the same way.

use serde::Serialize;
use ts_rs::TS;

use super::state::{
    SirenDestination as D, SirenSlot, SirenSource as S, SirenState, SirenStep, MATRIX_SLOTS,
    MOD_STEPS, PATTERN_STEPS,
};
use crate::device::DeviceSpec;

/// ⛔ **The five kinds**, in the face's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum SirenKind {
    /// Wails, yelps, air-raids and two-tones.
    Siren,
    /// Dub sirens, made to be thrown into an echo.
    Dub,
    /// Rave stabs, played by the alarm pattern.
    RaveStab,
    /// Laser zaps.
    Zap,
    /// Springs and boings.
    Spring,
}

/// ⛔ **One preset.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SirenPreset {
    /// What the face calls it.
    pub name: &'static str,
    /// Which kind it is.
    pub kind: SirenKind,
    /// Its controls, by id, over the device's defaults.
    controls: &'static [(&'static str, f64)],
    /// Its pattern and the pitches of its steps, if it plays one.
    pattern: Option<(&'static str, &'static [i8])>,
    /// Its matrix.
    matrix: &'static [(S, D, f32)],
    /// Its sequence, in tenths, if not the default ramp.
    sequence: Option<[i8; MOD_STEPS]>,
}

/// A preset with no pattern, matrix or sequence of its own.
const fn plain(
    name: &'static str,
    kind: SirenKind,
    controls: &'static [(&'static str, f64)],
) -> SirenPreset {
    SirenPreset {
        name,
        kind,
        controls,
        pattern: None,
        matrix: &[],
        sequence: None,
    }
}

/// A preset that routes its matrix.
const fn routed(
    name: &'static str,
    kind: SirenKind,
    controls: &'static [(&'static str, f64)],
    matrix: &'static [(S, D, f32)],
) -> SirenPreset {
    SirenPreset {
        name,
        kind,
        controls,
        pattern: None,
        matrix,
        sequence: None,
    }
}

/// A preset that plays a pattern.
const fn patterned(
    name: &'static str,
    kind: SirenKind,
    controls: &'static [(&'static str, f64)],
    steps: &'static str,
    pitches: &'static [i8],
) -> SirenPreset {
    SirenPreset {
        name,
        kind,
        controls,
        pattern: Some((steps, pitches)),
        matrix: &[],
        sequence: None,
    }
}

use SirenKind::{Dub, RaveStab, Siren, Spring, Zap};

/// ⛔⛔ **THE PRESETS**, in the face's order: sixty-two.
pub const PRESETS: &[SirenPreset] = &[
    // ── Sirens ──────────────────────────────────────────────────────────────────────────────
    plain(
        "Police Wail",
        Siren,
        &[
            ("type", 0.0),
            ("shape", 1.0),
            ("range", 12.0),
            ("rate", 0.35),
            ("rotor", 1.0),
            ("spin_down", 1.5),
            ("release", 900.0),
        ],
    ),
    plain(
        "Fast Yelp",
        Siren,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 10.0),
            ("rate", 3.5),
            ("rotor", 9.0),
            ("spin_down", 0.8),
            ("tone", 8_000.0),
        ],
    ),
    plain(
        "Air-Raid Drum",
        Siren,
        &[
            ("type", 1.0),
            ("shape", 1.0),
            ("range", 14.0),
            ("rate", 0.08),
            ("rotor", 4.0),
            ("spin_down", 6.0),
            ("attack", 300.0),
            ("release", 4_000.0),
        ],
    ),
    plain(
        "Civil Defence",
        Siren,
        &[
            ("type", 1.0),
            ("shape", 0.0),
            ("range", 12.0),
            ("rate", 0.05),
            ("rotor", 12.0),
            ("spin_down", 9.0),
            ("release", 6_000.0),
            ("tone", 6_000.0),
        ],
    ),
    plain(
        "Euro Two-Tone",
        Siren,
        &[
            ("type", 2.0),
            ("shape", 2.0),
            ("interval", 5.0),
            ("rate", 0.9),
            ("rotor", 2.0),
            ("spin_down", 0.4),
            ("tone", 7_000.0),
        ],
    ),
    plain(
        "Hi-Lo",
        Siren,
        &[
            ("type", 2.0),
            ("shape", 1.0),
            ("interval", 7.0),
            ("rate", 1.2),
            ("rotor", 0.0),
            ("tone", 5_000.0),
        ],
    ),
    plain(
        "Ship Horn Wail",
        Siren,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 5.0),
            ("rate", 0.15),
            ("rotor", 5.0),
            ("spin_down", 3.0),
            ("tone", 2_500.0),
            ("attack", 400.0),
        ],
    ),
    plain(
        "Fire Hall",
        Siren,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 16.0),
            ("rate", 0.25),
            ("rotor", 3.0),
            ("spin_down", 2.5),
        ],
    ),
    plain(
        "Toy Whirler",
        Siren,
        &[
            ("type", 0.0),
            ("shape", 1.0),
            ("range", 9.0),
            ("rate", 2.2),
            ("rotor", 6.0),
            ("spin_down", 0.3),
            ("level", -3.0),
        ],
    ),
    plain(
        "Heavy Flywheel",
        Siren,
        &[
            ("type", 1.0),
            ("shape", 3.0),
            ("range", 10.0),
            ("rate", 0.12),
            ("rotor", 7.0),
            ("spin_down", 10.0),
            ("tone", 4_000.0),
        ],
    ),
    plain(
        "Turbine Rise",
        Siren,
        &[
            ("type", 1.0),
            ("shape", 0.0),
            ("range", 24.0),
            ("rate", 0.06),
            ("rotor", 10.0),
            ("spin_down", 4.0),
        ],
    ),
    plain(
        "Twin Rotor Wail",
        Siren,
        &[
            ("type", 0.0),
            ("shape", 1.0),
            ("range", 12.0),
            ("rate", 0.5),
            ("rotor", 8.0),
            ("mode", 2.0),
            ("spin_down", 2.0),
        ],
    ),
    plain(
        "Loose Bearing",
        Siren,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 8.0),
            ("rate", 0.7),
            ("rotor", 11.0),
            ("spin_down", 1.2),
            ("tone", 6_500.0),
        ],
    ),
    patterned(
        "Alarm Bell Pulse",
        Siren,
        &[
            ("type", 2.0),
            ("shape", 2.0),
            ("interval", 12.0),
            ("rate", 4.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("decay", 80.0),
            ("sustain", 0.0),
            ("release", 60.0),
        ],
        "x.x.x.x.x.x.x.x.",
        &[],
    ),
    // ── Dub ─────────────────────────────────────────────────────────────────────────────────
    plain(
        "Dub Siren Classic",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 4.0),
            ("rate", 6.0),
            ("range", 7.0),
            ("pitch_env", 12.0),
            ("pitch_env_time", 300.0),
            ("rotor", 0.0),
            ("release", 1_200.0),
        ],
    ),
    plain(
        "Dub Saw Rise",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 2.0),
            ("rate", 3.0),
            ("range", 12.0),
            ("rotor", 0.0),
            ("release", 1_500.0),
        ],
    ),
    plain(
        "Dub Ramp Fall",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 3.0),
            ("lfo_shape", 3.0),
            ("rate", 2.0),
            ("range", 12.0),
            ("rotor", 0.0),
            ("tone", 5_000.0),
        ],
    ),
    plain(
        "Dub Wobble",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 8.0),
            ("range", 4.0),
            ("pitch_env", -12.0),
            ("pitch_env_time", 600.0),
            ("rotor", 0.0),
        ],
    ),
    plain(
        "Dub Random",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 5.0),
            ("rate", 9.0),
            ("range", 12.0),
            ("rotor", 0.0),
            ("tone", 6_000.0),
        ],
    ),
    plain(
        "Sound System Call",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 4.0),
            ("rate", 1.5),
            ("range", 12.0),
            ("glide", 40.0),
            ("rotor", 9.0),
            ("spin_down", 1.0),
        ],
    ),
    plain(
        "Dub Laser Siren",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 3.0),
            ("lfo_shape", 2.0),
            ("rate", 12.0),
            ("range", 24.0),
            ("pitch_env", 24.0),
            ("pitch_env_time", 120.0),
            ("rotor", 0.0),
        ],
    ),
    plain(
        "Dub Triangle",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 1.0),
            ("rate", 4.0),
            ("range", 5.0),
            ("rotor", 0.0),
            ("release", 2_000.0),
        ],
    ),
    routed(
        "Dub Two-Speed",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 4.0),
            ("rate", 2.0),
            ("range", 9.0),
            ("rotor", 0.0),
            ("env2_attack", 900.0),
            ("env2_sustain", 100.0),
        ],
        &[(S::Env2, D::Lfo1Rate, 0.5)],
    ),
    plain(
        "Dub Slow Sweep",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 0.3),
            ("range", 19.0),
            ("rotor", 2.0),
            ("spin_down", 2.0),
            ("release", 2_500.0),
        ],
    ),
    plain(
        "Dub Siren Synced",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 4.0),
            ("sync", 3.0),
            ("range", 7.0),
            ("rotor", 0.0),
        ],
    ),
    routed(
        "Dub Mod Wheel",
        Dub,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 0.0),
            ("rate", 5.0),
            ("range", 3.0),
            ("rotor", 0.0),
        ],
        &[(S::ModWheel, D::Lfo1Rate, 0.5)],
    ),
    // ── Rave stabs ──────────────────────────────────────────────────────────────────────────
    patterned(
        "Rave Horn Stab",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("mode", 2.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("attack", 1.0),
            ("decay", 150.0),
            ("sustain", 0.0),
            ("release", 80.0),
            ("pitch_env", 12.0),
            ("pitch_env_time", 15.0),
        ],
        "X..x..x.X..x.x..",
        &[],
    ),
    patterned(
        "Alarm Stab",
        RaveStab,
        &[
            ("type", 2.0),
            ("shape", 2.0),
            ("interval", 7.0),
            ("rate", 8.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("decay", 120.0),
            ("sustain", 0.0),
            ("release", 60.0),
        ],
        "x.x.x.x.X.x.x.x.",
        &[],
    ),
    patterned(
        "Gated Siren",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 1.0),
            ("rate", 0.5),
            ("range", 12.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 5.0),
            ("decay", 40.0),
            ("sustain", 0.0),
            ("release", 20.0),
        ],
        "xxxxxxxxxxxxxxxx",
        &[],
    ),
    patterned(
        "Rave Pulse",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("decay", 120.0),
            ("sustain", 0.0),
            ("release", 60.0),
        ],
        "X.x.X.x.X.x.X.x.",
        &[0, 0, 12, 0, 0, 0, 12, 0, 0, 0, 12, 0, 7, 0, 12, 0],
    ),
    patterned(
        "Stab Chord Ladder",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("mode", 2.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("decay", 180.0),
            ("sustain", 0.0),
            ("release", 90.0),
            ("tone", 5_000.0),
        ],
        "x.x.x.x.x.x.x.x.",
        &[0, 0, 3, 0, 7, 0, 10, 0, 12, 0, 10, 0, 7, 0, 3, 0],
    ),
    SirenPreset {
        name: "Acid Alarm",
        kind: RaveStab,
        controls: &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("mode", 1.0),
            ("glide", 60.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("decay", 200.0),
            ("sustain", 20.0),
            ("release", 80.0),
            ("tone", 3_000.0),
            ("env2_decay", 150.0),
            ("env2_sustain", 0.0),
        ],
        pattern: Some((
            "x~x.x~x.x.x~x.x.",
            &[0, 12, 0, 0, 3, 15, 0, 0, 7, 0, 5, 17, 0, 0, 10, 0],
        )),
        matrix: &[(S::Env2, D::Tone, 0.6)],
        sequence: None,
    },
    patterned(
        "Breakbeat Siren",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("rate", 1.0),
            ("range", 7.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("swing", 20.0),
            ("decay", 140.0),
            ("sustain", 0.0),
            ("release", 70.0),
        ],
        "x..x..x.x..x..x.",
        &[],
    ),
    patterned(
        "Triplet Hooter",
        RaveStab,
        &[
            ("type", 2.0),
            ("shape", 2.0),
            ("interval", 5.0),
            ("rate", 3.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 4.0),
            ("decay", 100.0),
            ("sustain", 0.0),
            ("release", 50.0),
        ],
        "x.xx.xx.xx.xx.x.",
        &[],
    ),
    patterned(
        "Rave Horn",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 2.0),
            ("rate", 6.0),
            ("rotor", 9.0),
            ("spin_down", 0.3),
            ("mode", 2.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("decay", 300.0),
            ("sustain", 0.0),
            ("release", 120.0),
        ],
        "X...X...X...X...",
        &[],
    ),
    patterned(
        "Strobe Siren",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("rate", 2.0),
            ("range", 12.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 6.0),
            ("decay", 25.0),
            ("sustain", 0.0),
            ("release", 15.0),
        ],
        "xxxxxxxxxxxxxxxx",
        &[],
    ),
    patterned(
        "Stab Drop",
        RaveStab,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("pitch_env", -24.0),
            ("pitch_env_time", 60.0),
            ("decay", 250.0),
            ("sustain", 0.0),
            ("release", 100.0),
        ],
        "X.......X.......",
        &[],
    ),
    SirenPreset {
        name: "32 Step Alarm",
        kind: RaveStab,
        controls: &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("steps", 32.0),
            ("pattern_rate", 3.0),
            ("decay", 90.0),
            ("sustain", 0.0),
            ("release", 50.0),
        ],
        pattern: Some((
            "x.x.x.x.X.x.x.x.x.x.x.x.X.x.X.X.",
            &[
                0, 0, 2, 0, 4, 0, 5, 0, 7, 0, 5, 0, 4, 0, 2, 0, 0, 0, 2, 0, 4, 0, 5, 0, 7, 0, 9, 0,
                11, 0, 12, 0,
            ],
        )),
        matrix: &[],
        sequence: None,
    },
    // ── Zaps ────────────────────────────────────────────────────────────────────────────────
    plain(
        "Laser Zap",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 48.0),
            ("pitch_env_time", 40.0),
            ("decay", 200.0),
            ("sustain", 0.0),
            ("release", 50.0),
        ],
    ),
    plain(
        "Pew",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 36.0),
            ("pitch_env_time", 25.0),
            ("decay", 120.0),
            ("sustain", 0.0),
            ("release", 40.0),
        ],
    ),
    routed(
        "Blaster",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 24.0),
            ("pitch_env_time", 60.0),
            ("decay", 250.0),
            ("sustain", 0.0),
            ("release", 60.0),
            ("lfo3_rate", 30.0),
            ("lfo3_shape", 5.0),
        ],
        &[(S::Lfo3, D::Pitch, 0.05)],
    ),
    plain(
        "Ray Gun",
        Zap,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 0.0),
            ("rate", 28.0),
            ("range", 2.0),
            ("rotor", 0.0),
            ("pitch_env", 30.0),
            ("pitch_env_time", 90.0),
            ("decay", 400.0),
            ("sustain", 0.0),
            ("release", 80.0),
        ],
    ),
    plain(
        "Zap Down Low",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 0.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 48.0),
            ("pitch_env_time", 120.0),
            ("decay", 500.0),
            ("sustain", 0.0),
            ("release", 100.0),
            ("tone", 4_000.0),
        ],
    ),
    plain(
        "Up Zap",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", -36.0),
            ("pitch_env_time", 50.0),
            ("decay", 220.0),
            ("sustain", 0.0),
            ("release", 60.0),
        ],
    ),
    plain(
        "Sonar Ping",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 0.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 7.0),
            ("pitch_env_time", 30.0),
            ("decay", 900.0),
            ("sustain", 0.0),
            ("release", 1_500.0),
        ],
    ),
    patterned(
        "Coin Zap",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 5.0),
            ("pitch_env", 12.0),
            ("pitch_env_time", 10.0),
            ("decay", 160.0),
            ("sustain", 0.0),
            ("release", 40.0),
        ],
        "X~x.............",
        &[0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    patterned(
        "Machine Gun Zap",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 5.0),
            ("pitch_env", 24.0),
            ("pitch_env_time", 15.0),
            ("decay", 40.0),
            ("sustain", 0.0),
            ("release", 20.0),
        ],
        "xxxxxxxx........",
        &[],
    ),
    plain(
        "Zap Sweep Wide",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 48.0),
            ("pitch_env_time", 300.0),
            ("decay", 600.0),
            ("sustain", 0.0),
            ("release", 120.0),
        ],
    ),
    routed(
        "Glitch Zap",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 2.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 24.0),
            ("pitch_env_time", 20.0),
            ("decay", 70.0),
            ("sustain", 0.0),
            ("release", 30.0),
        ],
        &[(S::Random, D::Pitch, 0.5)],
    ),
    routed(
        "Phaser Fire",
        Zap,
        &[
            ("type", 0.0),
            ("shape", 3.0),
            ("range", 0.0),
            ("rotor", 0.0),
            ("pitch_env", 36.0),
            ("pitch_env_time", 35.0),
            ("decay", 180.0),
            ("sustain", 0.0),
            ("release", 50.0),
            ("lfo3_rate", 40.0),
            ("lfo3_shape", 0.0),
        ],
        &[(S::Lfo3, D::Pitch, 0.03)],
    ),
    // ── Springs ─────────────────────────────────────────────────────────────────────────────
    routed(
        "Boing",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 6.0),
            ("range", 4.0),
            ("rotor", 0.0),
            ("pitch_env", 7.0),
            ("pitch_env_time", 180.0),
            ("decay", 600.0),
            ("sustain", 0.0),
            ("release", 200.0),
            ("env2_attack", 0.5),
            ("env2_decay", 500.0),
            ("env2_sustain", 0.0),
        ],
        &[(S::Env2, D::Lfo1Rate, 0.5)],
    ),
    plain(
        "Spring Drop",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 4.0),
            ("range", 3.0),
            ("rotor", 0.0),
            ("pitch_env", 12.0),
            ("pitch_env_time", 300.0),
            ("decay", 800.0),
            ("sustain", 0.0),
            ("release", 200.0),
        ],
    ),
    plain(
        "Door Spring",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 3.0),
            ("lfo_shape", 0.0),
            ("rate", 9.0),
            ("range", 2.0),
            ("rotor", 0.0),
            ("tone", 3_000.0),
            ("decay", 900.0),
            ("sustain", 0.0),
            ("release", 300.0),
        ],
    ),
    plain(
        "Jaw Harp",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 0.0),
            ("rate", 7.0),
            ("range", 1.5),
            ("rotor", 0.0),
            ("tone", 2_500.0),
            ("pitch_env", 2.0),
            ("pitch_env_time", 80.0),
            ("sustain", 30.0),
            ("decay", 300.0),
        ],
    ),
    plain(
        "Rubber Band",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 0.0),
            ("lfo_shape", 0.0),
            ("rate", 11.0),
            ("range", 5.0),
            ("rotor", 0.0),
            ("pitch_env", -5.0),
            ("pitch_env_time", 120.0),
            ("decay", 500.0),
            ("sustain", 0.0),
            ("release", 150.0),
        ],
    ),
    patterned(
        "Coil Bounce",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 12.0),
            ("range", 2.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("pitch_env", 9.0),
            ("pitch_env_time", 60.0),
            ("decay", 150.0),
            ("sustain", 0.0),
            ("release", 60.0),
        ],
        "X...x...x..x.x.x",
        &[0, 0, 0, 0, -2, 0, 0, 0, -4, 0, 0, -6, 0, -8, 0, -10],
    ),
    routed(
        "Slinky",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 3.0),
            ("range", 6.0),
            ("rotor", 0.0),
            ("mode", 1.0),
            ("glide", 300.0),
            ("env2_decay", 1_200.0),
            ("env2_sustain", 0.0),
        ],
        &[(S::Env2, D::Range, 1.0)],
    ),
    plain(
        "Twang",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 3.0),
            ("lfo_shape", 0.0),
            ("rate", 14.0),
            ("range", 2.0),
            ("rotor", 0.0),
            ("pitch_env", 4.0),
            ("pitch_env_time", 40.0),
            ("decay", 400.0),
            ("sustain", 0.0),
            ("release", 120.0),
        ],
    ),
    routed(
        "Spring Reverb Hit",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 18.0),
            ("range", 1.0),
            ("rotor", 0.0),
            ("pitch_env", 9.0),
            ("pitch_env_time", 250.0),
            ("decay", 1_200.0),
            ("sustain", 0.0),
            ("release", 400.0),
            ("lfo2_rate", 25.0),
            ("lfo2_shape", 5.0),
        ],
        &[(S::Lfo2, D::Pitch, 0.02)],
    ),
    routed(
        "Cartoon Boing",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 0.0),
            ("lfo_shape", 0.0),
            ("rate", 8.0),
            ("range", 6.0),
            ("rotor", 0.0),
            ("pitch_env", 19.0),
            ("pitch_env_time", 220.0),
            ("decay", 700.0),
            ("sustain", 0.0),
            ("release", 200.0),
            ("env2_decay", 600.0),
            ("env2_sustain", 0.0),
        ],
        &[(S::Env2, D::Lfo1Rate, 0.8)],
    ),
    plain(
        "Metal Spring",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 2.0),
            ("lfo_shape", 0.0),
            ("rate", 22.0),
            ("range", 1.0),
            ("rotor", 0.0),
            ("pitch_env", 12.0),
            ("pitch_env_time", 90.0),
            ("tone", 6_000.0),
            ("decay", 500.0),
            ("sustain", 0.0),
            ("release", 150.0),
        ],
    ),
    patterned(
        "Pogo",
        Spring,
        &[
            ("type", 3.0),
            ("shape", 1.0),
            ("lfo_shape", 0.0),
            ("rate", 10.0),
            ("range", 3.0),
            ("rotor", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("pitch_env", 12.0),
            ("pitch_env_time", 150.0),
            ("decay", 350.0),
            ("sustain", 0.0),
            ("release", 120.0),
        ],
        "X.......x.......",
        &[],
    ),
];

impl SirenPreset {
    /// ⛔ **Its controls, every one, in panel order** — the device's defaults with its own over
    /// them. ⚠ An id the device does not have is left out; `every_control_a_preset_names_is_real`
    /// holds that there are none.
    #[must_use]
    pub fn values(&self, spec: &DeviceSpec) -> Vec<f64> {
        let mut values = spec.defaults();
        for (id, value) in self.controls {
            if let Some(at) = spec.index_of(id) {
                values[at] = spec.params[at].clamp(*value);
            }
        }
        values
    }

    /// ⛔ **Its block** — the pattern, the sequence and the matrix it plays.
    #[must_use]
    pub fn state(&self) -> SirenState {
        let mut state = SirenState::default();
        if let Some((steps, pitches)) = self.pattern {
            let marks: Vec<char> = steps.chars().collect();
            for (at, slot) in state.pattern.iter_mut().enumerate().take(PATTERN_STEPS) {
                let mark = marks.get(at % marks.len().max(1)).copied().unwrap_or('.');
                let pitch = if pitches.is_empty() {
                    0
                } else {
                    pitches[at % pitches.len()]
                };
                *slot = SirenStep {
                    gate: mark != '.',
                    pitch,
                    accent: mark == 'X' || mark == '=',
                    tie: mark == '~' || mark == '=',
                };
            }
        }
        if let Some(sequence) = self.sequence {
            for (slot, tenths) in state.mod_seq.iter_mut().zip(sequence) {
                *slot = f32::from(tenths) / 10.0;
            }
        }
        for (slot, (source, destination, depth)) in
            state.matrix.iter_mut().zip(self.matrix).take(MATRIX_SLOTS)
        {
            *slot = SirenSlot {
                source: *source,
                destination: *destination,
                depth: *depth,
            };
        }
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Block, Context, NoteMessage, TimedNote, CHANNELS};
    use crate::registry;

    const RATE: f64 = 48_000.0;

    /// ⛔ A preset, played: the note `note` held 1.2 s of 2 s, the transport rolling, in blocks of
    /// `block`, through a device built fresh and handed its controls and block as the rack does.
    fn render(preset: &SirenPreset, block: usize) -> Vec<f64> {
        let spec = registry::find("siren").expect("on the roster");
        let saved: Vec<(usize, f64)> = preset.values(spec).into_iter().enumerate().collect();
        let mut device = registry::build_with("siren", &saved, RATE, block).expect("it builds");
        assert!(
            device.load_state(&preset.state().encode()),
            "{} has a bad block",
            preset.name
        );
        let frames = 96_000;
        let mut out = Vec::with_capacity(frames);
        let mut scratch = vec![0.0; block * CHANNELS];
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            let mut notes = Vec::new();
            for (frame, message) in [
                (0, NoteMessage::on(72, 0.85)),
                (57_600, NoteMessage::off(72)),
            ] {
                if (at..at + take).contains(&frame) {
                    notes.push(TimedNote {
                        frame: u32::try_from(frame - at).expect("small"),
                        message,
                    });
                }
            }
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let context = Context {
                sample_rate: RATE,
                tempo_bpm: 128.0,
                rolling: true,
                playhead_ticks: (at as f64 * 128.0 / 60.0 / RATE * 960.0).floor() as u64,
                seed: 29,
                ..Context::default()
            };
            scratch.fill(0.0);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &notes,
                    context,
                };
                device.process(&mut frame);
            }
            out.extend_from_slice(&scratch[..take]);
            at += take;
        }
        out
    }

    #[test]
    fn sixty_or_more_in_five_kinds_every_name_its_own() {
        assert!(PRESETS.len() >= 60, "{} presets", PRESETS.len());
        for kind in [
            SirenKind::Siren,
            SirenKind::Dub,
            SirenKind::RaveStab,
            SirenKind::Zap,
            SirenKind::Spring,
        ] {
            let count = PRESETS.iter().filter(|preset| preset.kind == kind).count();
            assert!(count >= 10, "{kind:?} has {count}");
        }
        let mut names: Vec<&str> = PRESETS.iter().map(|preset| preset.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PRESETS.len(), "two presets share a name");
    }

    #[test]
    fn every_control_a_preset_names_is_real_and_in_range() {
        let spec = registry::find("siren").expect("on the roster");
        for preset in PRESETS {
            for (id, value) in preset.controls {
                let Some(at) = spec.index_of(id) else {
                    panic!("{} names {id}, which the siren has not", preset.name);
                };
                let param = &spec.params[at];
                assert!(
                    (param.min..=param.max).contains(value),
                    "{}: {id} at {value} is outside {}..{}",
                    preset.name,
                    param.min,
                    param.max
                );
            }
            if let Some((steps, pitches)) = preset.pattern {
                assert!(
                    steps.len() == 16 || steps.len() == 32,
                    "{}'s pattern",
                    preset.name
                );
                assert!(
                    steps.chars().all(|mark| "xX~=.".contains(mark)),
                    "{}",
                    preset.name
                );
                assert!(
                    pitches.is_empty() || pitches.len() == steps.len(),
                    "{}",
                    preset.name
                );
            }
            preset.state().check().expect("its block is a good one");
        }
    }

    /// ⛔⛔ **TASK-463's Verify: every preset sounds** — audible, finite, and never past +6 dBFS.
    #[test]
    fn every_preset_sounds() {
        for preset in PRESETS {
            let out = render(preset, 256);
            assert!(
                out.iter().all(|x| x.is_finite()),
                "{} is not finite",
                preset.name
            );
            let peak = out.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
            let db = 20.0 * peak.log10();
            assert!(db > -40.0, "{} peaks at {db:.1} dBFS", preset.name);
            assert!(db < 6.0, "{} peaks at {db:.1} dBFS", preset.name);
        }
    }

    /// ⛔⛔ **TASK-463's Verify: a render the same every time** — every preset twice, bit for bit,
    /// and the same again when the host splits the stream another way.
    #[test]
    fn every_preset_renders_the_same_every_time() {
        for preset in PRESETS {
            let bits = |x: Vec<f64>| x.into_iter().map(f64::to_bits).collect::<Vec<_>>();
            let first = bits(render(preset, 256));
            assert_eq!(
                first,
                bits(render(preset, 256)),
                "{} rendered two takes",
                preset.name
            );
            assert_eq!(
                first,
                bits(render(preset, 441)),
                "{} changed with the block",
                preset.name
            );
        }
    }

    /// ⛔ And no two are the same sound.
    #[test]
    fn no_two_presets_are_the_same_sound() {
        let renders: Vec<Vec<f64>> = PRESETS.iter().map(|preset| render(preset, 512)).collect();
        for (a, first) in renders.iter().enumerate() {
            for (b, second) in renders.iter().enumerate().skip(a + 1) {
                let power: f64 = first.iter().chain(second.iter()).map(|x| x * x).sum();
                let apart: f64 = first
                    .iter()
                    .zip(second)
                    .map(|(x, y)| (x - y) * (x - y))
                    .sum();
                assert!(
                    apart > power * 0.01,
                    "{} and {} sound the same",
                    PRESETS[a].name,
                    PRESETS[b].name
                );
            }
        }
    }
}
