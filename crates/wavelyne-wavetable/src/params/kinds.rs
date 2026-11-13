//! ⛔ **The oscillator kinds' and the editor's controls** — [`super::BlockId::Sample`],
//! [`super::BlockId::Granular`], [`super::BlockId::Spectral`] and [`super::BlockId::Editor`].
//!
//! ⚠ **Each list is one builder's**: TASK-664 (sample and multisample), TASK-665 (granular),
//! TASK-666 (spectral, [`spectral`]), TASK-663 (the editor, if it needs a control at all). A
//! builder fills their own list here, in this file, with their own index constants and an
//! `index(oscillator, field)` like [`super::osc::index`] if their controls are per oscillator
//! (three copies, by a macro, as the oscillators' are). Nothing else moves.
//!
//! ⛔ **A kind reads its own controls through [`controls_of`]**: the voice hands the sounding
//! kind its block's values once a tick, read through the matrix (`crate::osc::KindControls`), so
//! modulation reaches them. A builder whose kind has controls adds its arm there.

use super::ParamDef;
use crate::osc::KindId;

/// Sample and Multisample modes' controls (TASK-664).
pub const SAMPLE_PARAMS: &[ParamDef] = &[];

/// Granular mode's controls (TASK-665).
pub const GRANULAR_PARAMS: &[ParamDef] = &[];

/// ⛔ Spectral mode's controls (TASK-666): [`spectral::FIELDS`] for each oscillator.
pub const SPECTRAL_PARAMS: &[ParamDef] = &spectral::PARAMS;

/// The wavetable editor's controls (TASK-663).
pub const EDITOR_PARAMS: &[ParamDef] = &[];

/// ⛔ **Where `kind`'s own controls for oscillator `oscillator` sit**: the first index into
/// [`super::PARAMS`] and how many, in the kind's own field order; `None` for a kind with none.
#[must_use]
pub const fn controls_of(kind: KindId, oscillator: usize) -> Option<(usize, usize)> {
    match kind {
        KindId::Spectral => Some((spectral::index(oscillator, 0), spectral::FIELDS)),
        _ => None,
    }
}

/// ⛔⛔ **Spectral mode** (TASK-666): sixteen controls an oscillator, written once by
/// `spectral_block!` and laid out oscillator after oscillator, like the oscillators' own.
///
/// ⛔ The names are ours, plain English for what each does — no reference's mode, filter or warp
/// label (`data/clean-room-denylist.json`).
pub mod spectral {
    use super::super::{ParamDef, Taper, Unit};

    /// Where the oscillator's spectrum comes from. ⚠ A source with nothing in it (no sample in
    /// the oscillator's spectral slot, no image in the patch) plays [`HARMONICS`] instead.
    pub const SOURCES: &[&str] = &["Sample", "Image", "Table", "Harmonics"];
    /// The source: the oscillator's own spectral sample slot.
    pub const SOURCE_SAMPLE: usize = 0;
    /// The source: the patch's image, read as a spectrum.
    pub const SOURCE_IMAGE: usize = 1;
    /// The source: the oscillator's own wavetable, at its position.
    pub const SOURCE_TABLE: usize = 2;
    /// The source: a harmonic series made in code, its shape morphed by the position.
    pub const HARMONICS: usize = 3;

    /// ⛔ The scan's tempo lock: how long the whole source takes at 100 %.
    pub const SYNCS: &[&str] = &[
        "Off", "1 Beat", "2 Beats", "1 Bar", "2 Bars", "4 Bars", "8 Bars", "16 Bars",
    ];
    /// Each [`SYNCS`] entry in beats (0: free, in the source's own time).
    pub const SYNC_BEATS: [f64; 8] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0];

    /// What the scan does at the source's end.
    pub const LOOPS: &[&str] = &["Hold", "Loop", "Back and Forth"];

    /// ⛔ The spectral filter's shapes, each over a log-frequency axis around the cutoff.
    /// ⚠ Append only: the selector's index is saved.
    pub const FILTERS: &[&str] = &[
        "Off",
        "Low Pass",
        "High Pass",
        "Band Pass",
        "Band Reject",
        "Peak",
        "Comb",
        "Comb Inverted",
        "Bands",
        "Drawn Mask",
        "Table Mask",
    ];

    /// ⛔ The spectral warps, two slots an oscillator, each acting on the partials. ⚠ Append
    /// only: the selector's index is saved. Order is the device's `Warp` enum's.
    pub const WARPS: &[&str] = &[
        "Off",
        "Shift",
        "Stretch",
        "Harmonic Stretch",
        "Formant Hold",
        "Formant Move",
        "Smear",
        "Blur",
        "Enhance",
        "Odd/Even",
        "Partials",
        "Tilt",
        "Random",
        "Phase Scatter",
        "Time Skew",
        "Crush",
        "Vocode",
        "Mask",
    ];

    /// Which source ([`SOURCES`]).
    pub const SOURCE: usize = 0;
    /// The scan's speed through a sample or an image, −400 to 400 % (0: frozen at the position).
    pub const SCAN: usize = 1;
    /// The scan's tempo lock ([`SYNCS`]).
    pub const SYNC: usize = 2;
    /// What the scan does at the end ([`LOOPS`]).
    pub const LOOP: usize = 3;
    /// How hard a transient frame lands, 0 to 200 % (0: no phase reset, the attack smeared).
    pub const TRANSIENTS: usize = 4;
    /// Whether each partial's neighbours keep its phase (on: no smearing).
    pub const PHASE_LOCK: usize = 5;
    /// The band's lower edge, in hertz.
    pub const LOW_CUT: usize = 6;
    /// The band's upper edge, in hertz.
    pub const HIGH_CUT: usize = 7;
    /// The spectral filter's shape ([`FILTERS`]).
    pub const FILTER: usize = 8;
    /// Where it sits, in hertz.
    pub const CUTOFF: usize = 9;
    /// How wide its shape is, 0 to 100 %.
    pub const WIDTH: usize = 10;
    /// Dry against filtered.
    pub const MIX: usize = 11;
    /// The first warp slot ([`WARPS`]).
    pub const WARP1: usize = 12;
    /// Its amount, −100 to 100 %.
    pub const WARP1_AMOUNT: usize = 13;
    /// The second warp slot.
    pub const WARP2: usize = 14;
    /// Its amount.
    pub const WARP2_AMOUNT: usize = 15;
    /// How many fields an oscillator has.
    pub const FIELDS: usize = WARP2_AMOUNT + 1;

    /// ⛔ **Oscillator `oscillator` (0, 1 or 2)'s spectral field `field`**, as an index into
    /// [`super::super::PARAMS`].
    #[must_use]
    pub const fn index(oscillator: usize, field: usize) -> usize {
        super::super::base(super::super::BlockId::Spectral) + oscillator * FIELDS + field
    }

    /// One oscillator's spectral controls, its number written into every id and label.
    macro_rules! spectral_block {
        ($n:literal) => {
            [
                ParamDef::choice(
                    concat!("osc", $n, "_spectral_source"),
                    concat!("Osc ", $n, " Spectral Source"),
                    SOURCES,
                    0.0,
                ),
                ParamDef::percent(
                    concat!("osc", $n, "_spectral_scan"),
                    concat!("Osc ", $n, " Spectral Scan"),
                    -400.0,
                    400.0,
                    100.0,
                ),
                ParamDef::choice(
                    concat!("osc", $n, "_spectral_sync"),
                    concat!("Osc ", $n, " Spectral Sync"),
                    SYNCS,
                    0.0,
                ),
                ParamDef::choice(
                    concat!("osc", $n, "_spectral_loop"),
                    concat!("Osc ", $n, " Spectral Loop"),
                    LOOPS,
                    1.0,
                ),
                ParamDef::percent(
                    concat!("osc", $n, "_spectral_transients"),
                    concat!("Osc ", $n, " Spectral Transients"),
                    0.0,
                    200.0,
                    100.0,
                ),
                ParamDef::switch(
                    concat!("osc", $n, "_spectral_phase_lock"),
                    concat!("Osc ", $n, " Spectral Phase Lock"),
                    true,
                ),
                ParamDef::new(
                    concat!("osc", $n, "_spectral_low_cut"),
                    concat!("Osc ", $n, " Spectral Low Cut"),
                    Unit::Hertz,
                    20.0,
                    20_000.0,
                    20.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamDef::new(
                    concat!("osc", $n, "_spectral_high_cut"),
                    concat!("Osc ", $n, " Spectral High Cut"),
                    Unit::Hertz,
                    20.0,
                    20_000.0,
                    20_000.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamDef::choice(
                    concat!("osc", $n, "_spectral_filter"),
                    concat!("Osc ", $n, " Spectral Filter"),
                    FILTERS,
                    0.0,
                ),
                ParamDef::new(
                    concat!("osc", $n, "_spectral_cutoff"),
                    concat!("Osc ", $n, " Spectral Cutoff"),
                    Unit::Hertz,
                    20.0,
                    20_000.0,
                    1_000.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamDef::percent(
                    concat!("osc", $n, "_spectral_width"),
                    concat!("Osc ", $n, " Spectral Width"),
                    0.0,
                    100.0,
                    50.0,
                ),
                ParamDef::percent(
                    concat!("osc", $n, "_spectral_mix"),
                    concat!("Osc ", $n, " Spectral Mix"),
                    0.0,
                    100.0,
                    100.0,
                ),
                ParamDef::choice(
                    concat!("osc", $n, "_spectral_warp1"),
                    concat!("Osc ", $n, " Spectral Warp 1"),
                    WARPS,
                    0.0,
                ),
                ParamDef::percent(
                    concat!("osc", $n, "_spectral_warp1_amount"),
                    concat!("Osc ", $n, " Spectral Warp 1 Amount"),
                    -100.0,
                    100.0,
                    0.0,
                ),
                ParamDef::choice(
                    concat!("osc", $n, "_spectral_warp2"),
                    concat!("Osc ", $n, " Spectral Warp 2"),
                    WARPS,
                    0.0,
                ),
                ParamDef::percent(
                    concat!("osc", $n, "_spectral_warp2_amount"),
                    concat!("Osc ", $n, " Spectral Warp 2 Amount"),
                    -100.0,
                    100.0,
                    0.0,
                ),
            ]
        };
    }

    /// The three oscillators' blocks, end to end.
    const fn three(
        first: [ParamDef; FIELDS],
        second: [ParamDef; FIELDS],
        third: [ParamDef; FIELDS],
    ) -> [ParamDef; 3 * FIELDS] {
        let mut out = [first[0]; 3 * FIELDS];
        let mut field = 0;
        while field < FIELDS {
            out[field] = first[field];
            out[FIELDS + field] = second[field];
            out[2 * FIELDS + field] = third[field];
            field += 1;
        }
        out
    }

    /// ⛔ The block.
    pub const PARAMS: [ParamDef; 3 * FIELDS] = three(
        spectral_block!("1"),
        spectral_block!("2"),
        spectral_block!("3"),
    );
}

#[cfg(test)]
mod tests {
    use super::spectral::*;
    use super::*;
    use crate::params::{Unit, PARAMS as ALL};

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let fields = [
            (SOURCE, "source"),
            (SCAN, "scan"),
            (SYNC, "sync"),
            (LOOP, "loop"),
            (TRANSIENTS, "transients"),
            (PHASE_LOCK, "phase_lock"),
            (LOW_CUT, "low_cut"),
            (HIGH_CUT, "high_cut"),
            (FILTER, "filter"),
            (CUTOFF, "cutoff"),
            (WIDTH, "width"),
            (MIX, "mix"),
            (WARP1, "warp1"),
            (WARP1_AMOUNT, "warp1_amount"),
            (WARP2, "warp2"),
            (WARP2_AMOUNT, "warp2_amount"),
        ];
        assert_eq!(fields.len(), FIELDS);
        for oscillator in 0..crate::OSCILLATORS {
            for (field, id) in fields {
                assert_eq!(
                    ALL[index(oscillator, field)].id,
                    format!("osc{}_spectral_{id}", oscillator + 1)
                );
            }
        }
        assert_eq!(SPECTRAL_PARAMS.len(), crate::OSCILLATORS * FIELDS);
        assert_eq!(SYNCS.len(), SYNC_BEATS.len());
        assert_eq!(SOURCES[HARMONICS], "Harmonics");
    }

    #[test]
    fn only_the_spectral_kind_has_controls_here_and_they_are_its_own_block() {
        for oscillator in 0..crate::OSCILLATORS {
            let (first, count) = controls_of(KindId::Spectral, oscillator).expect("its block");
            assert_eq!(first, index(oscillator, 0));
            assert_eq!(count, FIELDS);
            assert_eq!(
                crate::params::block_of(first + count - 1),
                Some(crate::params::BlockId::Spectral)
            );
            assert!(controls_of(KindId::Wavetable, oscillator).is_none());
        }
        // ⚠ The selectors never move under the matrix; the continuous controls do.
        for param in SPECTRAL_PARAMS {
            assert_eq!(
                param.modulatable,
                param.unit != Unit::Choice,
                "{}",
                param.id
            );
        }
    }
}
