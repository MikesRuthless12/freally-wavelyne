//! ⛔ **Where each of `Wavelyne EQ`'s 498 controls sits**, and the controls read as settings
//! (TASK-621). ⛔ A project stores the controls by position: bands 1–4's four each, then Auto Gain
//! and Output Trim (the eighteen it always had), then bands 5–24's four each, then sixteen more for
//! every band 1–24, then the device-wide ones — see `registry.rs`'s `eq_params!`. Held by
//! `the_layout_names_the_controls_the_registry_has`.

use super::eq_bands::{BandSetting, Dynamics, BANDS};
use crate::devices::Params;
use crate::eqdesign::{Listen, Shape};

/// Bands 1–4: the ones every `Wavelyne EQ` always had.
const OLD_BANDS: usize = 4;
/// Shape, frequency, gain, Q.
const PER_BAND: usize = 4;
/// Index of the auto-gain switch.
pub(crate) const W_AUTO_GAIN: usize = OLD_BANDS * PER_BAND;
/// Index of the output trim.
pub(crate) const W_OUTPUT: usize = W_AUTO_GAIN + 1;
/// Where bands 5–24's four each begin.
const MORE_FROM: usize = W_OUTPUT + 1;
/// Where every band's sixteen more begin.
const EVERY_FROM: usize = MORE_FROM + (BANDS - OLD_BANDS) * PER_BAND;
/// How many more each band has.
const EVERY: usize = 16;
/// Where the device-wide controls begin.
const GLOBAL_FROM: usize = EVERY_FROM + BANDS * EVERY;
/// How many controls in all — what the tests hold the registry's list to.
#[cfg(test)]
pub(crate) const PARAMS: usize = GLOBAL_FROM + 16;

/// A band's own controls, by what they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Shape,
    Frequency,
    Gain,
    Q,
    On,
    Slope,
    Brickwall,
    Placement,
    Dynamics,
    Threshold,
    Range,
    Ratio,
    Attack,
    Release,
    AutoThreshold,
    Trigger,
    Key,
    Detector,
    KeyLow,
    KeyHigh,
}

/// ⛔ **The index of band `band`'s (0-based) `field`.**
#[must_use]
pub(crate) fn band_index(band: usize, field: Field) -> usize {
    let classic = |offset: usize| {
        if band < OLD_BANDS {
            band * PER_BAND + offset
        } else {
            MORE_FROM + (band - OLD_BANDS) * PER_BAND + offset
        }
    };
    let every = |offset: usize| EVERY_FROM + band * EVERY + offset;
    match field {
        Field::Shape => classic(0),
        Field::Frequency => classic(1),
        Field::Gain => classic(2),
        Field::Q => classic(3),
        Field::On => every(0),
        Field::Slope => every(1),
        Field::Brickwall => every(2),
        Field::Placement => every(3),
        Field::Dynamics => every(4),
        Field::Threshold => every(5),
        Field::Range => every(6),
        Field::Ratio => every(7),
        Field::Attack => every(8),
        Field::Release => every(9),
        Field::AutoThreshold => every(10),
        Field::Trigger => every(11),
        Field::Key => every(12),
        Field::Detector => every(13),
        Field::KeyLow => every(14),
        Field::KeyHigh => every(15),
    }
}

/// The device-wide controls, in order.
pub(crate) const G_PHASE_MODE: usize = GLOBAL_FROM;
pub(crate) const G_RESOLUTION: usize = GLOBAL_FROM + 1;
pub(crate) const G_CHARACTER: usize = GLOBAL_FROM + 2;
pub(crate) const G_GAIN_SCALE: usize = GLOBAL_FROM + 3;
pub(crate) const G_BELL_Q: usize = GLOBAL_FROM + 4;
pub(crate) const G_MIX: usize = GLOBAL_FROM + 5;
pub(crate) const G_SPECTRAL_DENSITY: usize = GLOBAL_FROM + 6;
pub(crate) const G_DETECTOR_TILT: usize = GLOBAL_FROM + 7;
pub(crate) const G_AUTO_RELEASE: usize = GLOBAL_FROM + 8;
pub(crate) const G_SOLO_BAND: usize = GLOBAL_FROM + 9;
pub(crate) const G_SOLO_SOURCE: usize = GLOBAL_FROM + 10;
pub(crate) const G_OUTPUT_PAN: usize = GLOBAL_FROM + 11;
pub(crate) const G_PAN_MODE: usize = GLOBAL_FROM + 12;
pub(crate) const G_POLARITY: usize = GLOBAL_FROM + 13;
pub(crate) const G_DELTA: usize = GLOBAL_FROM + 14;
pub(crate) const G_INPUT_FORMAT: usize = GLOBAL_FROM + 15;

/// Where a band sits in the stereo field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Stereo,
    Left,
    Right,
    Mid,
    Side,
}

impl Place {
    const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Left,
            2 => Self::Right,
            3 => Self::Mid,
            4 => Self::Side,
            _ => Self::Stereo,
        }
    }

    /// Whether it runs on the pair made mid/side.
    pub(crate) const fn is_mid_side(self) -> bool {
        matches!(self, Self::Mid | Self::Side)
    }

    /// The other half of its pair — what a band keyed from the opposite side listens to: the
    /// side for the mid, the right for the left; both channels for a stereo band.
    pub(crate) const fn opposite(self) -> Self {
        match self {
            Self::Stereo => Self::Stereo,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Mid => Self::Side,
            Self::Side => Self::Mid,
        }
    }
}

/// How a bell's Q answers its gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BellQ {
    /// As set.
    Constant,
    /// Narrower as the gain grows (either way).
    Proportional,
    /// A boost wider than a cut at the same Q.
    WiderBoosts,
}

/// The three phase modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The bilinear sections, zero latency — every `Wavelyne EQ` before TASK-621.
    ZeroLatency,
    /// Matched sections: the analogue prototype's magnitude and phase, zero latency.
    AnalogMatch,
    /// The analog-match magnitude with no phase at all, in the frames, at the Resolution's latency.
    Linear,
}

/// The character after the bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Character {
    Clean,
    Gentle,
    Rich,
}

/// ⛔ **The device-wide controls, read.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Globals {
    pub mode: Mode,
    pub resolution: usize,
    pub character: Character,
    /// Gain Scale as a multiplier (−2 … 2).
    pub gain_scale: f64,
    pub bell_q: BellQ,
    /// Mix, 0–1.
    pub mix: f64,
    /// Spectral Density, 0–1.
    pub density: f64,
    pub detector_tilt: bool,
    pub auto_release: bool,
    /// The soloed band, 0-based.
    pub solo: Option<usize>,
    pub solo_trigger: bool,
    /// Output Pan, −1 … 1.
    pub pan: f64,
    pub pan_mid_side: bool,
    pub invert: bool,
    pub delta: bool,
    pub mid_side_mics: bool,
}

/// The globals as the controls ask.
pub(crate) fn globals(params: &Params) -> Globals {
    let solo = params.index_at(G_SOLO_BAND);
    Globals {
        mode: match params.index_at(G_PHASE_MODE) {
            1 => Mode::AnalogMatch,
            2 => Mode::Linear,
            _ => Mode::ZeroLatency,
        },
        resolution: params.index_at(G_RESOLUTION).min(4),
        character: match params.index_at(G_CHARACTER) {
            1 => Character::Gentle,
            2 => Character::Rich,
            _ => Character::Clean,
        },
        gain_scale: params.get(G_GAIN_SCALE) / 100.0,
        bell_q: match params.index_at(G_BELL_Q) {
            1 => BellQ::Proportional,
            2 => BellQ::WiderBoosts,
            _ => BellQ::Constant,
        },
        mix: params.get(G_MIX) / 100.0,
        density: params.get(G_SPECTRAL_DENSITY) / 100.0,
        detector_tilt: params.on(G_DETECTOR_TILT),
        auto_release: params.on(G_AUTO_RELEASE),
        solo: (solo >= 1 && solo <= BANDS).then(|| solo - 1),
        solo_trigger: params.on(G_SOLO_SOURCE),
        pan: params.get(G_OUTPUT_PAN) / 100.0,
        pan_mid_side: params.on(G_PAN_MODE),
        invert: params.on(G_POLARITY),
        delta: params.on(G_DELTA),
        mid_side_mics: params.on(G_INPUT_FORMAT),
    }
}

/// ⛔ **Band `band` as its controls ask**, its gain already scaled by `gain_scale`.
pub(crate) fn band_setting(params: &Params, band: usize, gain_scale: f64) -> BandSetting {
    let at = |field: Field| params.get(band_index(band, field));
    let index = |field: Field| params.index_at(band_index(band, field));
    let on = |field: Field| params.on(band_index(band, field));
    let shape = Shape::from_index(index(Field::Shape));
    let gain = if shape.has_gain() {
        at(Field::Gain) * gain_scale
    } else {
        0.0
    };
    BandSetting {
        on: on(Field::On),
        shape,
        freq_hz: at(Field::Frequency),
        // ⚠ `-0.0` is a band at 0 dB, left out like one.
        gain_db: if gain == 0.0 { 0.0 } else { gain },
        q: at(Field::Q),
        slope: at(Field::Slope),
        brickwall: on(Field::Brickwall),
        place: Place::from_index(index(Field::Placement)),
        dynamics: match index(Field::Dynamics) {
            1 => Dynamics::Dynamic,
            2 => Dynamics::Spectral,
            _ => Dynamics::Off,
        },
        threshold_db: at(Field::Threshold),
        range_db: at(Field::Range),
        ratio: at(Field::Ratio),
        attack_ms: at(Field::Attack),
        release_ms: at(Field::Release),
        auto_threshold: on(Field::AutoThreshold),
        below: on(Field::Trigger),
        external: index(Field::Key) == 1,
        opposite: index(Field::Key) == 2,
        listen: match index(Field::Detector) {
            1 => Listen::Wide,
            2 => Listen::Free {
                low_hz: at(Field::KeyLow),
                high_hz: at(Field::KeyHigh),
            },
            _ => Listen::Band,
        },
    }
}

/// Every band as the controls ask.
pub(crate) fn band_settings(params: &Params, gain_scale: f64) -> [BandSetting; BANDS] {
    core::array::from_fn(|band| band_setting(params, band, gain_scale))
}

/// ⛔ **The globals and the bands, read together** — a solo of a band that is off solos
/// nothing (there is nothing of it to hear), so it is no solo at all.
pub(crate) fn read(params: &Params) -> (Globals, [BandSetting; BANDS]) {
    let mut g = globals(params);
    let settings = band_settings(params, g.gain_scale);
    if g.solo.is_some_and(|band| !settings[band].on) {
        g.solo = None;
    }
    (g, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    #[test]
    fn the_layout_names_the_controls_the_registry_has() {
        // ⛔ Two answers to one question: the registry's list and these indices.
        let spec = registry::find("eq").expect("in the roster");
        assert_eq!(spec.params.len(), PARAMS);
        assert_eq!(spec.params[W_AUTO_GAIN].id, "auto_gain");
        assert_eq!(spec.params[W_OUTPUT].id, "output");
        let fields = [
            (Field::Shape, "shape"),
            (Field::Frequency, "freq"),
            (Field::Gain, "gain"),
            (Field::Q, "q"),
            (Field::On, "on"),
            (Field::Slope, "slope"),
            (Field::Brickwall, "brickwall"),
            (Field::Placement, "place"),
            (Field::Dynamics, "dynamics"),
            (Field::Threshold, "threshold"),
            (Field::Range, "range"),
            (Field::Ratio, "ratio"),
            (Field::Attack, "attack"),
            (Field::Release, "release"),
            (Field::AutoThreshold, "auto_threshold"),
            (Field::Trigger, "trigger"),
            (Field::Key, "key"),
            (Field::Detector, "detector"),
            (Field::KeyLow, "key_low"),
            (Field::KeyHigh, "key_high"),
        ];
        let mut seen = vec![false; PARAMS];
        for band in 0..BANDS {
            for (field, id) in fields {
                let index = band_index(band, field);
                assert_eq!(
                    spec.params[index].id,
                    format!("{id}{}", band + 1),
                    "band {} {field:?}",
                    band + 1
                );
                assert!(!seen[index], "two fields at {index}");
                seen[index] = true;
            }
        }
        for (index, id) in [
            (G_PHASE_MODE, "phase_mode"),
            (G_RESOLUTION, "resolution"),
            (G_CHARACTER, "character"),
            (G_GAIN_SCALE, "gain_scale"),
            (G_BELL_Q, "bell_q"),
            (G_MIX, "mix"),
            (G_SPECTRAL_DENSITY, "spectral_density"),
            (G_DETECTOR_TILT, "detector_tilt"),
            (G_AUTO_RELEASE, "auto_release"),
            (G_SOLO_BAND, "solo_band"),
            (G_SOLO_SOURCE, "solo_source"),
            (G_OUTPUT_PAN, "output_pan"),
            (G_PAN_MODE, "pan_mode"),
            (G_POLARITY, "polarity"),
            (G_DELTA, "delta"),
            (G_INPUT_FORMAT, "input_format"),
        ] {
            assert_eq!(spec.params[index].id, id);
            seen[index] = true;
        }
        seen[W_AUTO_GAIN] = true;
        seen[W_OUTPUT] = true;
        assert!(seen.iter().all(|s| *s), "a control no index names");
    }

    #[test]
    fn the_old_bands_keep_their_six_shapes_where_they_were() {
        // ⛔ A project saved before TASK-621 stored a band's shape as 0–5: each must still name
        // the shape it named.
        let spec = registry::find("eq").expect("in the roster");
        let old = [
            "Low cut",
            "Low shelf",
            "Bell",
            "High shelf",
            "High cut",
            "Notch",
        ];
        for band in 0..BANDS {
            let choices = spec.params[band_index(band, Field::Shape)].choices;
            assert_eq!(&choices[..6], &old, "band {}", band + 1);
            for (index, _) in old.iter().enumerate() {
                assert_eq!(
                    Shape::from_index(index),
                    [
                        Shape::LowCut,
                        Shape::LowShelf,
                        Shape::Bell,
                        Shape::HighShelf,
                        Shape::HighCut,
                        Shape::Notch
                    ][index]
                );
            }
        }
        // ⚠ And bands 1–4 start on, as they always sounded; 5–24 start off.
        for band in 0..BANDS {
            let default = spec.params[band_index(band, Field::On)].default;
            assert_eq!(
                default,
                if band < OLD_BANDS { 1.0 } else { 0.0 },
                "band {}",
                band + 1
            );
        }
    }
}
