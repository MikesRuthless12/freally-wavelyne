//! ⛔⛔ **What a rack can hold** — the roster's devices it hosts, and its own four units' controls.
//!
//! ▶ **Hosted, never copied.** A module that is one of Wavelyne's own devices is built through
//! [`crate::registry::build_with`], the one door, with the controls its `DeviceSpec` declares —
//! so a device upgraded on the roster arrives inside the synth with no change here. Which devices
//! a rack may hold is answered from the roster ([`hostable`]): every built audio effect that needs
//! no side-chain key and no file of its own.
//!
//! **The rack's own units** are what no device on the roster is:
//!
//! | id | what | its controls |
//! |---|---|---|
//! | [`SPLIT`] | a splitter: low/high, low/mid/high, left/right or mid/side, each band a rack of its own | [`SPLIT_PARAMS`] |
//! | [`CONVOLVER`] | impulse responses made in code or the producer's own | [`CONVOLVER_PARAMS`] |
//! | [`SHIFTER`] | the frequency shifter, with a feedback delay | [`SHIFTER_PARAMS`] |
//! | [`FILTER`] | the synth's own filter types, run on a bus | [`FILTER_PARAMS`] |
//!
//! ⚠ Their controls are [`ParamSpec`]s like any device's, so the face draws them with the same
//! knob and their labels are translated the same way (`every_label_has_a_key` reads them).
//! ⛔ A module stores its controls positionally: append to these lists, never insert.

use crate::convolve::GENERATED;
use crate::device::{DeviceSpec, Domain, ParamSpec, Status, Taper, Unit};
use crate::registry;

/// ⛔ The splitter's id.
pub const SPLIT: &str = "rack.split";
/// ⛔ The convolver's id.
pub const CONVOLVER: &str = "rack.convolver";
/// ⛔ The frequency shifter's id.
pub const SHIFTER: &str = "rack.shifter";
/// ⛔ The synth's filter, as an effect.
pub const FILTER: &str = "rack.filter";

/// How many of the producer's own impulse files a synth holds (its `fx_impulse` slots).
pub const IMPULSE_SLOTS: usize = 4;

/// The splitter's modes, in its selector's order.
pub const SPLIT_MODES: &[&str] = &[
    "Low / High",
    "Low / Mid / High",
    "Left / Right",
    "Mid / Side",
];

/// The crossover's two kinds.
pub const CROSSOVER_MODES: &[&str] = &["Transparent", "Linear Phase"];

/// The splitter's controls' positions.
pub mod split {
    /// Which split.
    pub const MODE: usize = 0;
    /// The first crossover.
    pub const CROSSOVER_1: usize = 1;
    /// The second.
    pub const CROSSOVER_2: usize = 2;
    /// Transparent or linear phase.
    pub const CROSSOVER_MODE: usize = 3;
    /// Band 1's level (low, left or mid).
    pub const BAND_1_LEVEL: usize = 4;
}

/// ⛔ **The splitter's controls.**
pub const SPLIT_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("mode", "Mode", SPLIT_MODES, 0.0),
    ParamSpec::new(
        "crossover1",
        "Crossover 1",
        Unit::Hertz,
        40.0,
        16_000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover2",
        "Crossover 2",
        Unit::Hertz,
        40.0,
        16_000.0,
        3_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("crossover_mode", "Crossover Mode", CROSSOVER_MODES, 0.0),
    ParamSpec::new(
        "band1_level",
        "Band 1 Level",
        Unit::Decibels,
        -48.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band2_level",
        "Band 2 Level",
        Unit::Decibels,
        -48.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band3_level",
        "Band 3 Level",
        Unit::Decibels,
        -48.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// How many impulses a convolver offers: the producer's own first, then the generated ones —
/// so [`GENERATED`] can grow at its end without moving a saved choice.
pub const IMPULSE_CHOICES_LEN: usize = IMPULSE_SLOTS + GENERATED.len();

/// ⛔ The convolver's impulse selector: the four own files, then every generated impulse.
pub const IMPULSE_CHOICES: [&str; IMPULSE_CHOICES_LEN] = {
    let mut out = [""; IMPULSE_CHOICES_LEN];
    out[0] = "Own Impulse 1";
    out[1] = "Own Impulse 2";
    out[2] = "Own Impulse 3";
    out[3] = "Own Impulse 4";
    let mut at = 0;
    while at < GENERATED.len() {
        out[IMPULSE_SLOTS + at] = GENERATED[at];
        at += 1;
    }
    out
};

/// The convolver's controls' positions.
pub mod convolver {
    /// Which impulse.
    pub const IMPULSE: usize = 0;
    /// Dry against wet.
    pub const MIX: usize = 1;
    /// The wet's delay, free.
    pub const PRE_DELAY: usize = 2;
    /// The wet's delay, synced.
    pub const SYNC: usize = 3;
    /// ⛔ Retired 2026-12-05: the impulse was resampled by a size (a live patent's claim 1).
    pub const STRETCH: usize = 4;
    /// The impulse's fade in.
    pub const ATTACK: usize = 5;
    /// How much of the tail is kept.
    pub const DECAY: usize = 6;
    /// The tail darkened as it goes.
    pub const DAMPING: usize = 7;
    /// The wet's low cut.
    pub const LOW_CUT: usize = 8;
    /// The wet's high cut.
    pub const HIGH_CUT: usize = 9;
    /// Minimum phase, off or on.
    pub const MINIMUM_PHASE: usize = 10;
}

/// ⛔ **The convolver's controls.**
pub const CONVOLVER_PARAMS: &[ParamSpec] = &[
    // ⚠ Default: the first generated impulse after the own ones, a Concert Hall.
    ParamSpec::choice(
        "impulse",
        "Impulse",
        &IMPULSE_CHOICES,
        (IMPULSE_SLOTS + 2) as f64,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pre_delay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        500.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::choice("sync", "Sync", registry::SYNC_DIVISIONS, 0.0),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app). It resampled the impulse
    // in time, which US 10,559,295 B1's claim 1 claims for a room-size control; its place is kept
    // so a saved patch's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "stretch",
        "Stretch",
        Unit::Percent,
        25.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    )
    .retired(),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Percent,
        1.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "damping",
        "Damping",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        2_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        500.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("minimum_phase", "Minimum Phase", &["Off", "On"], 0.0),
];

/// The frequency shifter's directions.
pub const DIRECTIONS: &[&str] = &["Up", "Down"];

/// The frequency shifter's controls' positions.
pub mod shifter {
    /// How far, in hertz.
    pub const SHIFT: usize = 0;
    /// Up or down.
    pub const DIRECTION: usize = 1;
    /// How far the right side turns the other way.
    pub const SPREAD: usize = 2;
    /// How much goes round the delay again.
    pub const FEEDBACK: usize = 3;
    /// The delay's time, free.
    pub const TIME: usize = 4;
    /// The delay's time, synced.
    pub const SYNC: usize = 5;
    /// The oscillator restarted at every note.
    pub const RETRIGGER: usize = 6;
    /// Dry against wet.
    pub const MIX: usize = 7;
}

/// ⛔ **The frequency shifter's controls.**
pub const SHIFTER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "shift",
        "Frequency Shift",
        Unit::Hertz,
        0.0,
        5_000.0,
        100.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::choice("direction", "Direction", DIRECTIONS, 0.0),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        95.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "time",
        "Time",
        Unit::Milliseconds,
        1.0,
        2_000.0,
        120.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice("sync", "Sync", registry::SYNC_DIVISIONS, 0.0),
    ParamSpec::choice("retrigger", "Retrigger", &["Off", "On"], 0.0),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
];

/// The synth filter unit's controls' positions.
pub mod filter {
    /// Which of the synth's filter types.
    pub const TYPE: usize = 0;
    /// The cutoff.
    pub const CUTOFF: usize = 1;
    /// The resonance.
    pub const RESONANCE: usize = 2;
    /// The drive.
    pub const DRIVE: usize = 3;
    /// Dry against filtered.
    pub const MIX: usize = 4;
    /// ⛔ The type-dependent control, −100 % to +100 %, as a voice's
    /// (`wavelyne_wavetable::filter::ShapeRole` says what it does for each type).
    pub const SHAPE: usize = 5;
    /// ⛔ The stereo offset, in semitones: the left cutoff half of it below, the right half
    /// above.
    pub const STEREO: usize = 6;
    /// Clean drive: the input pushed, never clipped.
    pub const CLEAN: usize = 7;
}

/// ⛔ **The synth's filter as an effect**: its type selector is the synth's own
/// (`wavelyne_wavetable::filter::TYPE_NAMES`), so every type the filters grow arrives here, and
/// every field of `wavelyne_wavetable::filter::FilterSettings` a voice's controls set has a
/// control here too (Shape, Stereo and Clean Drive appended after the first five; a voice's Key
/// Track and Morph are the voice's, not the filter's settings).
pub const FILTER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "filter_type",
        "Filter Type",
        wavelyne_wavetable::filter::TYPE_NAMES,
        0.0,
    ),
    ParamSpec::new(
        "cutoff",
        "Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        1_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "resonance",
        "Resonance",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "shape",
        "Shape",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "stereo",
        "Stereo",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("clean", "Clean Drive", &["Off", "On"], 0.0),
];

/// ⛔ **The rack's own units**: id, what the browser calls it, and its controls.
pub const UNITS: &[(&str, &str, &[ParamSpec])] = &[
    (SPLIT, "Splitter", SPLIT_PARAMS),
    (CONVOLVER, "Convolver", CONVOLVER_PARAMS),
    (SHIFTER, "Frequency Shifter", SHIFTER_PARAMS),
    (FILTER, "Synth Filter", FILTER_PARAMS),
];

/// ⛔ **The keyed devices a rack hosts anyway**: a key is one of their options, never what they
/// are — with no key they listen to their own signal, and inside the synth no key arrives. A
/// device that is nothing without its key (a ducker, a kick carve) stays out, and so does any
/// keyed device not named here. ▶ Wavelyne Compressor and Wavelyne Bus Compressor gained their
/// key (TASK-622, TASK-623) after TASK-671 named the compressor among the ten a rack hosts; Wavelyne
/// EQ's dynamic and spectral bands gained theirs (TASK-621) after it named the EQ, and Wavelyne
/// Limiter its outside key (TASK-624), Wavelyne Multiband its bands' keys (TASK-625), Wavelyne
/// De-Esser its trigger's (TASK-626) and Wavelyne Gate and Smart Gate theirs (TASK-627) after the
/// rack hosted them; Wavelyne Filter its side chain (TASK-645) after TASK-671 named the filter;
/// Wavelyne Channel Strip its External Key (TASK-629), Wavelyne Saturator its side chain
/// (TASK-641) and Wavelyne Guitar Amp its pedals' key (TASK-648) after the rack hosted them.
const KEY_OPTIONAL: &[&str] = &[
    "eq",
    "filter",
    "compressor",
    "bus_compressor",
    "limiter",
    "multiband",
    "de_esser",
    "gate",
    "smart_gate",
    "channel_strip",
    "saturator",
    "guitar_amp",
];

/// ⛔ **Whether the rack may host the roster's device `spec`**: a built audio effect that needs
/// no side-chain key (there is none inside the synth; see [`KEY_OPTIONAL`]) and no file of its
/// own (a rack has no slots to give it).
#[must_use]
pub fn hostable(spec: &DeviceSpec) -> bool {
    spec.domain == Domain::Audio
        && spec.status == Status::Built
        && spec.samples.is_empty()
        && (!registry::takes_key(spec.type_id) || KEY_OPTIONAL.contains(&spec.type_id))
}

/// ⛔ Every device on the roster a rack may host, in the roster's order.
pub fn hostable_devices() -> impl Iterator<Item = &'static DeviceSpec> {
    registry::ALL.iter().filter(|spec| hostable(spec))
}

/// ⛔ **The controls a module of `kind` has** — a unit's, or a hosted device's own `DeviceSpec`'s
/// (an old id read as today's) — or `None` for a kind a rack cannot hold.
#[must_use]
pub fn controls_of(kind: &str) -> Option<&'static [ParamSpec]> {
    if let Some((_, _, params)) = UNITS.iter().find(|(id, _, _)| *id == kind) {
        return Some(params);
    }
    registry::find(registry::canonical_type_id(kind))
        .filter(|spec| hostable(spec))
        .map(|spec| spec.params)
}

/// ⛔ The impulse slot a sample slot's id names (`fx_impulse1` is 0), or `None`.
#[must_use]
pub fn impulse_slot(id: &str) -> Option<usize> {
    let number = id.strip_prefix("fx_impulse")?.parse::<usize>().ok()?;
    (1..=IMPULSE_SLOTS).contains(&number).then(|| number - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        assert_eq!(SPLIT_PARAMS[split::MODE].id, "mode");
        assert_eq!(SPLIT_PARAMS[split::CROSSOVER_1].id, "crossover1");
        assert_eq!(SPLIT_PARAMS[split::CROSSOVER_2].id, "crossover2");
        assert_eq!(SPLIT_PARAMS[split::CROSSOVER_MODE].id, "crossover_mode");
        assert_eq!(SPLIT_PARAMS[split::BAND_1_LEVEL].id, "band1_level");
        assert_eq!(SPLIT_PARAMS[split::BAND_1_LEVEL + 2].id, "band3_level");
        assert_eq!(CONVOLVER_PARAMS[convolver::IMPULSE].id, "impulse");
        assert_eq!(CONVOLVER_PARAMS[convolver::MIX].id, "mix");
        assert_eq!(CONVOLVER_PARAMS[convolver::PRE_DELAY].id, "pre_delay");
        assert_eq!(CONVOLVER_PARAMS[convolver::SYNC].id, "sync");
        assert_eq!(CONVOLVER_PARAMS[convolver::STRETCH].id, "stretch");
        assert_eq!(CONVOLVER_PARAMS[convolver::ATTACK].id, "attack");
        assert_eq!(CONVOLVER_PARAMS[convolver::DECAY].id, "decay");
        assert_eq!(CONVOLVER_PARAMS[convolver::DAMPING].id, "damping");
        assert_eq!(CONVOLVER_PARAMS[convolver::LOW_CUT].id, "low_cut");
        assert_eq!(CONVOLVER_PARAMS[convolver::HIGH_CUT].id, "high_cut");
        assert_eq!(
            CONVOLVER_PARAMS[convolver::MINIMUM_PHASE].id,
            "minimum_phase"
        );
        assert_eq!(SHIFTER_PARAMS[shifter::SHIFT].id, "shift");
        assert_eq!(SHIFTER_PARAMS[shifter::DIRECTION].id, "direction");
        assert_eq!(SHIFTER_PARAMS[shifter::SPREAD].id, "spread");
        assert_eq!(SHIFTER_PARAMS[shifter::FEEDBACK].id, "feedback");
        assert_eq!(SHIFTER_PARAMS[shifter::TIME].id, "time");
        assert_eq!(SHIFTER_PARAMS[shifter::SYNC].id, "sync");
        assert_eq!(SHIFTER_PARAMS[shifter::RETRIGGER].id, "retrigger");
        assert_eq!(SHIFTER_PARAMS[shifter::MIX].id, "mix");
        assert_eq!(FILTER_PARAMS[filter::TYPE].id, "filter_type");
        assert_eq!(FILTER_PARAMS[filter::CUTOFF].id, "cutoff");
        assert_eq!(FILTER_PARAMS[filter::RESONANCE].id, "resonance");
        assert_eq!(FILTER_PARAMS[filter::DRIVE].id, "drive");
        assert_eq!(FILTER_PARAMS[filter::MIX].id, "mix");
        assert_eq!(FILTER_PARAMS[filter::SHAPE].id, "shape");
        assert_eq!(FILTER_PARAMS[filter::STEREO].id, "stereo");
        assert_eq!(FILTER_PARAMS[filter::CLEAN].id, "clean");
        assert_eq!(FILTER_PARAMS.len(), filter::CLEAN + 1);
        // ⚠ The convolver's default is a generated impulse, never an empty own slot.
        let default = CONVOLVER_PARAMS[convolver::IMPULSE].default as usize;
        assert!(default >= IMPULSE_SLOTS);
        assert_eq!(IMPULSE_CHOICES[default], "Concert Hall");
    }

    #[test]
    fn the_rack_hosts_the_roster_and_never_an_instrument_or_a_keyed_device() {
        let hosted: Vec<&str> = hostable_devices().map(|spec| spec.type_id).collect();
        // ⛔ TASK-671's named ten, all hosted.
        for id in [
            "chorus",
            "phaser",
            "flanger",
            "drive",
            "delay",
            "reverb",
            "eq",
            "compressor",
            "filter",
            "utility",
        ] {
            assert!(hosted.contains(&id), "{id} is not hostable");
        }
        // ⚠ A key that is only an option does not keep a device out.
        assert!(hosted.contains(&"bus_compressor"));
        for id in [
            "wavetable",
            "arpeggiator",
            "ducker",
            "kick_carve",
            "sampler",
        ] {
            assert!(!hosted.contains(&id), "{id} must not be hosted");
        }
        // ⛔ Every keyed device hosted is one named as hosting without its key.
        for id in &hosted {
            assert!(
                !registry::takes_key(id) || KEY_OPTIONAL.contains(id),
                "{id}"
            );
        }
        // An old id finds today's controls; a unit finds its own; nonsense finds nothing.
        assert_eq!(controls_of("whetstone"), controls_of("eq"));
        assert_eq!(controls_of(CONVOLVER), Some(CONVOLVER_PARAMS));
        assert!(controls_of("no_such_device").is_none());
        assert!(controls_of("wavetable").is_none());
        assert_eq!(impulse_slot("fx_impulse1"), Some(0));
        assert_eq!(impulse_slot("fx_impulse4"), Some(3));
        assert_eq!(impulse_slot("fx_impulse5"), None);
        assert_eq!(impulse_slot("osc1_table"), None);
    }
}
