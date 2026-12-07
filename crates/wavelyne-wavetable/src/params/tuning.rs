//! ⛔ **The keyboard, the tuning, the layers and expression's controls** —
//! [`super::BlockId::Tuning`] (TASK-672) — and **the appendix**, [`super::BlockId::Appendix`].
//!
//! - **The keyboard**: a transpose within two octaves, a key and a scale every played note (and
//!   every arpeggiated or clip note) can be snapped to, and the swing the arpeggiator and the
//!   clips share. Read by the note stage ([`crate::note_stage`]).
//! - **The tuning**: the concert pitch, and whether the patch plays in equal temperament or in
//!   the Scala scale and keyboard map of its `TUNE` section ([`crate::tuning`]) — applied to the
//!   played note, or after modulation so a semitone of modulation is a step of the scale.
//! - **The layers** ([`crate::layers`]): two layers, stacked or split at a key, each with its own
//!   key and velocity range, transpose and level; each source belongs to one.
//! - **Expression**: a smoothing time for a note's own (MPE) bend.
//!
//! ⛔ The appendix stays empty until `v0.20.0` ships; from then, every control any builder adds
//! goes at its end, so no saved project's positions move.

use super::{BlockId, ParamDef, Taper, Unit};

/// The twelve keys a scale can start on.
pub const ROOTS: &[&str] = &[
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// ⛔ **The scales**, in the piano roll's own order (`wavelyne_project::ScaleKind`), so a face
/// can hand the project's scale straight across. ⚠ Their notes are
/// [`crate::note_stage::keyboard::SCALES`], at the same index; "Chromatic" (every note, so nothing
/// moves) is the last, and the default.
pub const SCALES: &[&str] = &[
    "Major",
    "Minor",
    "Harmonic Minor",
    "Melodic Minor",
    "Dorian",
    "Phrygian",
    "Lydian",
    "Mixolydian",
    "Locrian",
    "Major Pentatonic",
    "Minor Pentatonic",
    "Blues",
    "Chromatic",
];

/// Which notes the scale snaps.
pub const SCALE_SNAPS: &[&str] = &["Played and Pattern Notes", "Played Notes", "Pattern Notes"];

/// The grid the swing pushes every second line of. ⚠ Each one's length in beats is
/// [`SWING_GRID_BEATS`].
pub const SWING_GRIDS: &[&str] = &["1/8", "1/16", "1/32"];

/// Each [`SWING_GRIDS`] entry, in beats.
pub const SWING_GRID_BEATS: [f64; 3] = [0.5, 0.25, 0.125];

/// ⛔ **Where the patch's pitches come from.** "Scale File" plays the `TUNE` section's scale on
/// its keyboard map (equal temperament when it has none); "After Modulation" maps the pitch
/// through the scale after the bends, glides and modulation, so each semitone of them is one step
/// of the scale.
pub const TUNINGS: &[&str] = &["Equal", "Scale File", "Scale File After Modulation"];

/// How the two layers share the keyboard. ⚠ Order is [`crate::layers::Mode`]'s.
pub const LAYER_MODES: &[&str] = &["Off", "Stacked", "Split"];

/// Which layer a source belongs to.
pub const LAYER_CHOICES: &[&str] = &["Layer 1", "Layer 2"];

/// Every played note moved, in semitones.
pub const TRANSPOSE: usize = 0;
/// The key the scale starts on.
pub const ROOT: usize = 1;
/// The scale.
pub const SCALE: usize = 2;
/// Which notes it snaps.
pub const SCALE_SNAP: usize = 3;
/// How far every second line of the grid is pushed late, in percent of a line.
pub const SWING: usize = 4;
/// The swing's grid.
pub const SWING_GRID: usize = 5;
/// A4's frequency, in hertz.
pub const CONCERT: usize = 6;
/// Equal, the scale file, or the scale file after modulation.
pub const TUNING: usize = 7;
/// How long a note's own bend takes to arrive, in milliseconds.
pub const BEND_SMOOTHING: usize = 8;
/// Off, stacked or split.
pub const LAYER_MODE: usize = 9;
/// The first key of layer 2 when split.
pub const SPLIT_KEY: usize = 10;
/// Layer 1's lowest key; layer 2's is [`LAYER_FIELDS`] further on.
pub const LAYER_KEY_LOW: usize = 11;
/// Its highest key.
pub const LAYER_KEY_HIGH: usize = 12;
/// Its softest key (MIDI velocity).
pub const LAYER_VELOCITY_LOW: usize = 13;
/// Its hardest key.
pub const LAYER_VELOCITY_HIGH: usize = 14;
/// Its sources moved, in semitones.
pub const LAYER_TRANSPOSE: usize = 15;
/// Its sources' level, in percent.
pub const LAYER_LEVEL: usize = 16;
/// How many controls a layer has.
pub const LAYER_FIELDS: usize = 6;
/// Which layer oscillator 1 belongs to; oscillators 2 and 3, the sub and the noise follow.
pub const SOURCE_LAYER: usize = LAYER_KEY_LOW + 2 * LAYER_FIELDS;
/// How many.
pub const FIELDS: usize = SOURCE_LAYER + 5;

/// Layer `layer` (`0` or `1`)'s field `field` (one of the `LAYER_*` above).
#[must_use]
pub const fn layer(layer: usize, field: usize) -> usize {
    field + layer * LAYER_FIELDS
}

/// A MIDI note or velocity number.
const fn midi(id: &'static str, name: &'static str, default: f64) -> ParamDef {
    ParamDef::new(id, name, Unit::None, 0.0, 127.0, default, Taper::Stepped, 0)
}

/// ⛔ One layer's six controls, its number in every id and label.
macro_rules! layer_block {
    ($n:literal) => {
        [
            midi(
                concat!("layer", $n, "_key_low"),
                concat!("Layer ", $n, " Key Low"),
                0.0,
            ),
            midi(
                concat!("layer", $n, "_key_high"),
                concat!("Layer ", $n, " Key High"),
                127.0,
            ),
            midi(
                concat!("layer", $n, "_velocity_low"),
                concat!("Layer ", $n, " Velocity Low"),
                0.0,
            ),
            midi(
                concat!("layer", $n, "_velocity_high"),
                concat!("Layer ", $n, " Velocity High"),
                127.0,
            ),
            ParamDef::new(
                concat!("layer", $n, "_transpose"),
                concat!("Layer ", $n, " Transpose"),
                Unit::Semitones,
                -48.0,
                48.0,
                0.0,
                Taper::Stepped,
                0,
            ),
            ParamDef::percent(
                concat!("layer", $n, "_level"),
                concat!("Layer ", $n, " Level"),
                0.0,
                100.0,
                100.0,
            )
            .fixed(),
        ]
    };
}

/// The two layers' controls.
const LAYERS: [[ParamDef; LAYER_FIELDS]; 2] = [layer_block!(1), layer_block!(2)];

/// The controls before the layers'.
const HEAD: [ParamDef; 11] = [
    ParamDef::new(
        "transpose",
        "Transpose",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamDef::choice("root", "Root", ROOTS, 0.0),
    ParamDef::choice("scale", "Scale", SCALES, 12.0),
    ParamDef::choice("scale_snap", "Scale Snap", SCALE_SNAPS, 0.0),
    ParamDef::percent("swing", "Swing", -75.0, 75.0, 0.0).fixed(),
    ParamDef::choice("swing_grid", "Swing Grid", SWING_GRIDS, 1.0),
    ParamDef::new(
        "concert_pitch",
        "Concert Pitch",
        Unit::Hertz,
        400.0,
        480.0,
        440.0,
        Taper::Linear,
        1,
    )
    .fixed(),
    ParamDef::choice("tuning", "Tuning", TUNINGS, 1.0),
    ParamDef::new(
        "bend_smoothing",
        "Bend Smoothing",
        Unit::Milliseconds,
        0.0,
        200.0,
        0.0,
        Taper::Squared,
        0,
    )
    .fixed(),
    ParamDef::choice("layer_mode", "Layer Mode", LAYER_MODES, 0.0),
    midi("split_key", "Split Key", 60.0),
];

/// The sources' layer selectors.
const SOURCES: [ParamDef; 5] = [
    ParamDef::choice("osc1_layer", "Osc 1 Layer", LAYER_CHOICES, 0.0),
    ParamDef::choice("osc2_layer", "Osc 2 Layer", LAYER_CHOICES, 0.0),
    ParamDef::choice("osc3_layer", "Osc 3 Layer", LAYER_CHOICES, 0.0),
    ParamDef::choice("sub_layer", "Sub Layer", LAYER_CHOICES, 0.0),
    ParamDef::choice("noise_layer", "Noise Layer", LAYER_CHOICES, 0.0),
];

/// ⛔ Tunings, layers and expression (TASK-672), in panel order — laid out at compile time.
const PARAMS_ARRAY: [ParamDef; FIELDS] = {
    let mut out = [HEAD[0]; FIELDS];
    let mut at = 0;
    while at < HEAD.len() {
        out[at] = HEAD[at];
        at += 1;
    }
    let mut unit = 0;
    while unit < 2 {
        let mut field = 0;
        while field < LAYER_FIELDS {
            out[LAYER_KEY_LOW + unit * LAYER_FIELDS + field] = LAYERS[unit][field];
            field += 1;
        }
        unit += 1;
    }
    let mut source = 0;
    while source < SOURCES.len() {
        out[SOURCE_LAYER + source] = SOURCES[source];
        source += 1;
    }
    out
};

/// Tunings, layers and expression (TASK-672).
pub const PARAMS: &[ParamDef] = &PARAMS_ARRAY;

/// ⛔ **Field `field`'s index in the whole table.**
#[must_use]
pub const fn index(field: usize) -> usize {
    super::base(BlockId::Tuning) + field
}

/// ⛔ Every control added after `v0.20.0`, in the order it came.
pub const APPENDIX_PARAMS: &[ParamDef] = &[];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let at = |field: usize| PARAMS[field].id;
        for (field, id) in [
            (TRANSPOSE, "transpose"),
            (ROOT, "root"),
            (SCALE, "scale"),
            (SCALE_SNAP, "scale_snap"),
            (SWING, "swing"),
            (SWING_GRID, "swing_grid"),
            (CONCERT, "concert_pitch"),
            (TUNING, "tuning"),
            (BEND_SMOOTHING, "bend_smoothing"),
            (LAYER_MODE, "layer_mode"),
            (SPLIT_KEY, "split_key"),
            (layer(0, LAYER_KEY_LOW), "layer1_key_low"),
            (layer(0, LAYER_KEY_HIGH), "layer1_key_high"),
            (layer(0, LAYER_VELOCITY_LOW), "layer1_velocity_low"),
            (layer(0, LAYER_VELOCITY_HIGH), "layer1_velocity_high"),
            (layer(0, LAYER_TRANSPOSE), "layer1_transpose"),
            (layer(0, LAYER_LEVEL), "layer1_level"),
            (layer(1, LAYER_KEY_LOW), "layer2_key_low"),
            (layer(1, LAYER_LEVEL), "layer2_level"),
            (SOURCE_LAYER, "osc1_layer"),
            (SOURCE_LAYER + 2, "osc3_layer"),
            (SOURCE_LAYER + 3, "sub_layer"),
            (SOURCE_LAYER + 4, "noise_layer"),
        ] {
            assert_eq!(at(field), id);
            assert_eq!(super::super::PARAMS[index(field)].id, id);
        }
        assert_eq!(PARAMS.len(), FIELDS);
        assert_eq!(SWING_GRIDS.len(), SWING_GRID_BEATS.len());
        // ⛔ Read once a block or at a note's start, never per voice per tick through the
        // matrix.
        assert!(PARAMS.iter().all(|param| !param.modulatable));
    }
}
