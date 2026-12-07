//! ⛔⛔ **THE COMMAND DOOR INTO A HOSTED FREALLY PLUGIN** — TASK-617 (TASK-437N), FR-198.
//!
//! ▶ The phone's *Generate* asks the bundled MIDI Master for a new take. Wavelyne cannot
//! reach inside a plugin, and must not: MIDI Master's session builds the door in its own
//! plugin (TASK-308's rule, asked by message on 2026-11-11), and its spec is the strings
//! here — **one parameter, named [`NAME`], in the module [`MODULE`], stepped 0/1, default
//! 0, hidden from automation** (its string id `door_generate`).
//!
//! ## ⛔ How a press goes
//!
//! 1. The host sets the parameter to [`PRESS`].
//! 2. MIDI Master latches the 0→1 edge in its shared state (never on the audio thread's
//!    path beyond the latch), and its page takes the press on its existing poll and presses
//!    its own *Generate*: the same seed handling, the same take, the same undo step as a
//!    click.
//! 3. MIDI Master sets the parameter back to 0 itself.
//!
//! ⚠ **Its first rung needs the plugin's window open** — the page owns *Generate*, and with
//! no window there is no page — so the application opens the window before it presses
//! (`src-tauri/src/door.rs`). A press with the window closed would wait for the next open,
//! which on a phone is a key that does nothing.
//!
//! ## ⛔ Where the take is undone
//!
//! **In MIDI Master's own history, as a click on its *Generate* is.** ⚠ Never on Wavelyne's
//! undo stack: a plugin's state is an opaque blob, and every capture of one used to be a
//! whole-track operation — three 5 MB plugins cost ~320 MB per save until the file could not
//! be opened (`capture_plugin_states`, H1 review item 3). The take is saved with the project
//! the way every plugin setting is: captured at save time.

use wavelyne_host::device::{ParamId, ParamInfo};

/// ⛔ **The door's name** — MIDI Master's spec (2026-11-12).
pub const NAME: &str = "Generate";

/// ⛔ **The door's module** — MIDI Master's spec. ⚠ Versioned, so a door that changes what a
/// press means is a new module and an older Wavelyne finds no door rather than the wrong one.
pub const MODULE: &str = "Freally Door v1";

/// ⛔ **The value a press sets**, normalised. MIDI Master sets it back to 0 itself.
pub const PRESS: f64 = 1.0;

/// ⛔⛔ **The door, if this plugin has it** — the parameter named [`NAME`] in [`MODULE`],
/// with two states, that the host may set.
///
/// ⚠ All of it, never the name alone: *Generate* is an ordinary name for a control, and a
/// press on another plugin's would do something nobody on the phone asked for.
#[must_use]
pub fn generate_of(params: &[ParamInfo]) -> Option<ParamId> {
    params
        .iter()
        .find(|info| {
            info.name == NAME && info.module == MODULE && !info.flags.read_only && two_states(info)
        })
        .map(|info| info.id)
}

/// ⚠ Stepped 0/1 — VST3 says so with one step, CLAP with its stepped flag over a span of one.
fn two_states(info: &ParamInfo) -> bool {
    info.step_count == 1
        || (info.flags.stepped && (info.max_plain - info.min_plain - 1.0).abs() < f64::EPSILON)
}

/// ⛔⛔ **The first plugin with the door, in the order given** — the project's own track
/// order, so the phone's one key always reaches the same MIDI Master.
///
/// `door_of` asks one hosted device for its door ([`generate_of`] over what it reports), and
/// answers `None` for one with no door, or one that is not loaded — a plugin that has not
/// started has no parameters to answer with. ⚠ A closure rather than a list, so the caller
/// holds each plugin's lock only while that one answers. The device and its door both come
/// back, so the press goes to the parameter that was found and not a lookup of its own.
#[must_use]
pub fn first_door<D>(
    hosted: impl IntoIterator<Item = D>,
    mut door_of: impl FnMut(&D) -> Option<ParamId>,
) -> Option<(D, ParamId)> {
    hosted
        .into_iter()
        .find_map(|device| door_of(&device).map(|door| (device, door)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_host::device::ParamFlags;

    /// A parameter as a stand-in plugin reports it.
    fn param(id: u32, name: &str, module: &str, steps: u32) -> ParamInfo {
        ParamInfo {
            id: ParamId(id),
            name: name.to_owned(),
            module: module.to_owned(),
            unit: String::new(),
            min_plain: 0.0,
            max_plain: 1.0,
            default_normalized: 0.0,
            step_count: steps,
            flags: ParamFlags::default(),
        }
    }

    /// ⛔ MIDI Master with the door, as its spec has it: beside its own controls.
    fn midi_master() -> Vec<ParamInfo> {
        vec![
            param(1, "Density", "", 0),
            param(2, "Generate", "", 1),
            param(7, NAME, MODULE, 1),
            param(9, "Swing", "Groove", 0),
        ]
    }

    #[test]
    fn the_door_is_found_by_all_of_its_spec() {
        assert_eq!(generate_of(&midi_master()), Some(ParamId(7)));
    }

    #[test]
    fn a_control_merely_named_generate_is_not_the_door() {
        // ⛔ Another plugin's *Generate* would do something nobody on the phone asked for.
        for wrong in [
            param(7, NAME, "", 1),
            param(7, NAME, "Freally Door v2", 1),
            param(7, NAME, "Freally door v1", 1),
            param(7, "Generate ", MODULE, 1),
            param(7, "Randomise", MODULE, 1),
            // ⚠ Continuous, or more than two states, is not a press.
            param(7, NAME, MODULE, 0),
            param(7, NAME, MODULE, 4),
        ] {
            assert_eq!(
                generate_of(std::slice::from_ref(&wrong)),
                None,
                "{wrong:?} was taken for the door"
            );
        }
    }

    #[test]
    fn a_read_only_door_is_no_door() {
        let mut door = param(7, NAME, MODULE, 1);
        door.flags.read_only = true;
        assert_eq!(generate_of(&[door]), None);
    }

    #[test]
    fn clap_says_two_states_with_its_stepped_flag() {
        // ⚠ The CLAP build reports a span and a flag rather than a step count.
        let mut door = param(7, NAME, MODULE, 0);
        door.flags.stepped = true;
        assert_eq!(generate_of(&[door.clone()]), Some(ParamId(7)));
        door.max_plain = 3.0;
        assert_eq!(
            generate_of(&[door]),
            None,
            "a four-state switch was taken for a press"
        );
    }

    #[test]
    fn the_first_loaded_midi_master_in_track_order_is_the_one_pressed() {
        // ⛔ The phone has one key, so it always reaches the same plugin: the first with the
        // door in the project's order — past a plugin with no door, and one not yet loaded.
        let other = vec![param(1, "Cutoff", "", 0)];
        let master = midi_master();
        let reports = |device: &&str| match *device {
            "synth" => Some(other.as_slice()),
            "midi master" | "another" => Some(master.as_slice()),
            _ => None,
        };
        let door_of = |device: &&str| reports(device).and_then(generate_of);
        let hosted = ["synth", "unloaded", "midi master", "another"];
        assert_eq!(
            first_door(hosted, door_of),
            Some(("midi master", ParamId(7)))
        );
        assert_eq!(first_door(["synth", "unloaded"], door_of), None);
        assert_eq!(first_door(Vec::<&str>::new(), door_of), None);
    }
}
