//! ⛔⛔ **THE STOCK DEVICES' OLD IDS, AND THE ID EACH ONE HAS NOW** — the owner's rename,
//! 2026-11-12.
//!
//! ▶ *"do not call my eq Whetstone...give it normal names like Wavelyne EQ or whatever, the
//! same with all my other plugins"*. Every stock device is shown as `Wavelyne <plain name>`,
//! and asked whether the ids a project file keeps should stay, the owner chose to **rename the
//! ids too, with old projects migrated so they still open**: `whetstone` is `eq` now, `vise` is
//! `compressor`, and so on for all seventy-seven.
//!
//! ⛔ **An old id is accepted for ever, wherever one can arrive from outside the running app**:
//! a `.wavelyne` file, its journal, a template or a chain preset (all read through
//! `wavelyne_project::track::DeviceKind`), a room peer's operation (the same), and a recipe
//! line somebody pasted ([`crate::preset::from_recipe`]). Each of those readers asks this one
//! table, and a project that was saved with `whetstone` is saved back with `eq`.
//!
//! ⚠ **Never an id twice, never an old id that is somebody's new one**, and never shrunk: a row
//! taken out is a project somewhere that opens with a placeholder where its compressor was.
//! `every_old_id_resolves_to_a_device_on_the_roster` and
//! `no_old_id_is_still_on_the_roster` hold it.
//!
//! ⚠ **One file, two crates.** `wavelyne-project` does not depend on this crate, so it reads
//! this same file as a module of its own (`#[path]`) rather than keeping a second copy that
//! could drift.

/// ⛔ **Every renamed stock device**: the id it was saved under, and the id it has now.
pub const RENAMED: &[(&str, &str)] = &[
    ("whetstone", "eq"),
    ("hilt", "channel_strip"),
    ("temper", "program_eq"),
    ("vise", "compressor"),
    ("weld", "bus_compressor"),
    ("strata", "multiband"),
    ("parry", "gate"),
    ("guard", "smart_gate"),
    ("ceiling", "limiter"),
    ("shear", "clipper"),
    ("peen", "transient_shaper"),
    ("quench", "de_esser"),
    ("stance", "utility"),
    ("waypoint", "section_compressor"),
    ("gild", "saturator"),
    ("triode", "tube_saturator"),
    ("oxide", "tape"),
    ("rasp", "drive"),
    ("fold", "wavefolder"),
    ("wear", "lo_fi"),
    ("skywave", "radio"),
    ("furnace", "amp_head"),
    ("baffle", "cabinet"),
    ("amp", "guitar_amp"),
    ("relay", "delay"),
    ("spool", "tape_echo"),
    ("sparks", "pitch_delay"),
    ("lantern", "ducking_delay"),
    ("granular", "granular_wash"),
    ("chamber", "reverb"),
    ("foil", "plate"),
    ("coil", "spring"),
    ("vault", "room"),
    ("herald", "reverse_reverb"),
    ("shoal", "chorus"),
    ("veer", "phaser"),
    ("comb", "flanger"),
    ("edge", "filter"),
    ("feint", "stutter"),
    ("ply", "harmony"),
    ("toll", "resonator"),
    ("strand", "resynth"),
    ("cleave", "transient_split"),
    ("sift", "noise_reduction"),
    ("quarry", "frequency_carve"),
    ("bevel", "chain_morph"),
    ("rein", "midi_modulator"),
    ("runner", "arpeggiator"),
    ("stack", "chord_builder"),
    ("hone", "scale"),
    ("weight", "velocity"),
    ("hold", "note_length"),
    ("scatter", "randomizer"),
    ("trail", "note_echo"),
    ("hand", "humanizer"),
    ("weave", "voice_leading"),
    ("yield", "range_avoid"),
    ("approach", "fill_builder"),
    ("tread", "groove_extract"),
    ("rake", "strummer"),
    ("revoice", "auto_comp"),
    ("turn", "phrase_mutate"),
    ("press", "mpe_shaper"),
    ("crucible", "modelled_synth"),
    ("flint", "sampler"),
    ("armory", "multisampler"),
    ("bench", "drum_machine"),
    ("hammer", "drum_sampler"),
    ("skin", "drums"),
    ("bronze", "cymbals"),
    ("sideband", "fm_percussion"),
    ("quiver", "instrument_rack"),
    ("outpost", "hardware"),
    ("ember", "track_replay"),
    ("filings", "granular_player"),
    ("muster", "section_player"),
    ("salvage", "folder_kit"),
];

/// ⛔ **The id a stock device has now, for the id it was saved under** — `None` for an id that
/// was never renamed (a current one, a factory instrument's, or one this build never had).
#[must_use]
pub fn renamed_type_id(old: &str) -> Option<&'static str> {
    RENAMED
        .iter()
        .find(|(was, _)| *was == old)
        .map(|(_, now)| *now)
}

/// ⛔ **The id to look `id` up by**: its new name when it was renamed, itself otherwise.
#[must_use]
pub fn canonical_type_id(id: &str) -> &str {
    renamed_type_id(id).unwrap_or(id)
}
