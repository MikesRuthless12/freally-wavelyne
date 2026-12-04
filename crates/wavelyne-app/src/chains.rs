//! ⛔⛔ **THE FACTORY CHAINS — A WHOLE RACK, READY, ON THE BROWSER'S SHELF** —
//! TASK-374A.
//!
//! ▶ From TASK-374's measurement (`wavelyne-dsp`'s `the_rock_guitars_measured`,
//! 2026-10-31). Freally Handscore's Overdriven and Distortion Guitars were MIDI
//! Master's clean electric string through Handscore's amp, Crunch and High Gain,
//! and only then the patch's own delay and reverb (its `plugin/src/amped.rs`: *"a
//! guitarist's pedals and room come after the amp, never before it"*). Wavelyne
//! has every part of that — the factory Electric Guitar, the Wavelyne Guitar Amp
//! (TASK-379), a delay and a reverb — and the stage already stands an Electric
//! Guitar into a switched-on Wavelyne Guitar Amp as the rock guitar (`score::stage`'s
//! `through_the_amp`). What it did not have was the chain *assembled*, and the
//! measurement found three things a producer building it by hand gets wrong:
//!
//! 1. ⛔ **The factory Electric sends its own space INTO the amp** — its
//!    reverb, 8 % wet (its delay is authored off). The amp then distorts the
//!    room, which is not a guitar rig. So the chain's guitar is the factory's
//!    own **Intimate** tone of it ([`DRY_ELECTRIC`]) — `freally-library`'s
//!    *"Dry and close: strip the space entirely"*, reverb and delay off — and a
//!    delay and a reverb come back after the amp as Wavelyne's own devices.
//! 2. ⛔ **The string reaches the amp near 0 dBFS**, where Crunch is saturated
//!    flat. The amp's **Input is cut** so Crunch keeps its touch
//!    ([`AMP_INPUT_DB`]: the roadmap's *about −12 dB* was measured, and it takes
//!    −17).
//! 3. ⛔ **At 0 dB trims the amped track is 11–17 LU quieter than the dry
//!    guitar**, so the amp's **Output makes the level up** — which needed the
//!    Output's range taken to +24 dB (`registry::AMP_PARAMS` says why): a chain
//!    swapped in for the dry guitar arrives at its level.
//!
//! `tests/the_rock_guitars_are_a_ready_chain.rs` renders both and holds them to
//! it: each within 3 dB of the dry guitar's loudness, and Crunch more than 2 dB
//! between soft and hard. Measured there (an E5 power chord held 3 s,
//! integrated LUFS, velocity 0.9 against 0.35):
//!
//! | | LUFS | against the dry guitar | soft to hard |
//! |---|---|---|---|
//! | Electric Guitar, dry (the signature) | −13.6 | — | 4.2 LU |
//! | as first built: signature → amp at 0 dB trims, Crunch | −27.3 | −13.8 | 0.8 LU |
//! | as first built, High Gain | −30.3 | −16.8 | 0.2 LU |
//! | **Overdriven Guitar** | −13.50 | +0.06 | **2.23 LU** |
//! | **Distortion Guitar** | −13.39 | +0.17 | 0.56 LU |
//!
//! ## ⛔ A factory chain is a CHAIN PRESET that ships, not a second format
//!
//! A chain preset is a whole rack recalled onto a track as one undo step
//! (`wavelyne_project::chain_preset`, TASK-084A), and a factory chain lands
//! through the same door: [`chain`] answers a [`DeviceChain`] that
//! `chain::replace_chain` puts on the track, exactly as a recalled
//! `.oscillaterack` does. ⚠ **Not a file in the bundle**: a factory chain is
//! built from the registry this binary compiled in, so it cannot name a device
//! the build does not have, and every control is set by its stable id
//! ([`Setting`]) over the device's own defaults — never by index, so a control
//! added to a device later cannot shift a knob onto its neighbour.
//!
//! ⚠ **Each device is made as a drop makes it** (`smf_import::factory_device`,
//! the browser's own road): its domain, its defaults, its sample slots and its
//! declared latency, the variant's preset name on the instrument's card. Once
//! on the track it is an ordinary rack — every knob a producer's, and *Save
//! chain* writes it out like any other.
//!
//! ## ⚠ Names are the factory's words, untranslated
//!
//! *Overdriven Guitar* and *Distortion Guitar* are the names Handscore's picker
//! gave these sounds and the stage's header gives them still; like the factory
//! instruments' names (*Electric Guitar*) and the devices' (*Wavelyne Guitar Amp*) they
//! are drawn as they are in every language. Only the shelf's own label
//! (`places.chains`) and its button are translated.

use wavelyne_project::track::{Device, DeviceChain, DeviceKind};
use serde::Serialize;
use ts_rs::TS;

/// ⛔⛔ **THE FACTORY ELECTRIC GUITAR WITH ITS OWN DELAY AND REVERB OFF.**
///
/// ▶ `factory.electricguitar` is the signature (House, variation 0, sustain,
/// Natural); this is the same preset in its **Intimate** tone — `freally-library`'s
/// `tone::apply`: *"Dry and close: strip the space entirely"*, its reverb and
/// delay switched off. ⚠ The factory's own dry electric, chosen rather than a
/// switch added to `Wavelyne Modelled Synth`: no instrument's sound and no panel changes for
/// it. The tone also lowers the patch's filter to nine tenths of its cutoff
/// (14.7 kHz to 13.2 kHz), far above where the amp's cabinet is already −19.6 dB
/// (8 kHz). Measured dry, it is the signature without its room: the same
/// loudness (−13.58 against −13.56 LUFS) and the same touch (4.23 against
/// 4.22 LU, soft to hard).
///
/// ⚠ A type id by `secretarium::id_of`'s grammar
/// (`<genre>.<variation>.<articulation>.<tone>`, Intimate the seventh tone);
/// the test asks the catalogue that it is the Electric Guitar and that its
/// patch has neither effect on.
pub const DRY_ELECTRIC: &str = "factory.electricguitar@0.0.0.6";

/// ⛔ **The Wavelyne Guitar Amp's type id** (TASK-379, `wavelyne_dsp::registry`) — named
/// here once: the stage reads a rock guitar through it (`score::stage`) and the
/// lesson bar's Monitor puts it on (`score::listen::AMP` is this).
pub(crate) const GUITAR_AMP: &str = "guitar_amp";

/// ⛔⛔ **HOW HARD THE STRING HITS THE AMP, IN dB — MEASURED, NOT THE ESTIMATE.**
///
/// ▶ TASK-374 found the string arriving near 0 dBFS, where Crunch is flat, and
/// estimated that −12 dB in would keep its touch. Measured through the whole
/// chain (integrated LUFS, a soft and a hard E5 chord), with a first, wetter
/// delay and room: −12 dB keeps 1.8 LU between them, −15 dB 2.1, −16 dB 2.2,
/// −18 dB 2.4 — against the dry guitar's 4.2 and 0.7 at 0 dB. With this
/// chain's own delay and room, −16 dB keeps 2.1 and **−17 dB 2.23**. ⚠ −17 is
/// the nearest to the estimate that clears TASK-374A's 2 dB with room to
/// spare; TASK-374's own steady window (a tenth of a second at the chord's
/// loudest) reads 1.4 dB there, because the amp squeezes hardest just after
/// the pick. One Input for both voicings: High Gain is meant to be flat, and
/// loses nothing it is for at −17.
pub const AMP_INPUT_DB: f64 = -17.0;

/// One control of one device in a factory chain, by its stable id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    /// A knob, in the control's own unit.
    Value(&'static str, f64),
    /// ⚠ A choice **by its label**, so the setting reads as the panel does and a
    /// choice inserted into the list later cannot move it.
    Choice(&'static str, &'static str),
}

/// One device of a factory chain: what it is, and what differs from its
/// defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// Its type id — a stock device's, or a factory instrument's.
    pub type_id: &'static str,
    /// The controls moved off their defaults.
    pub settings: &'static [Setting],
}

/// ⛔ **A chain Wavelyne ships.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FactoryChain {
    /// Stable for ever: what the page sends back to load it.
    pub id: &'static str,
    /// What it is called, the factory's word.
    pub name: &'static str,
    /// The devices, in the order they play.
    pub links: &'static [Link],
}

/// ⛔⛔ **THE DELAY AFTER THE AMP** — the Wavelyne Delay, tempo-locked to a
/// dotted eighth, low.
///
/// ▶ Handscore's string (MIDI Master's Electric Guitar, Jazz) carried a delay
/// authored *off* — a dotted eighth against an eighth, as the library writes
/// every echo — so its rock guitars were the amp and a room. The roadmap asks
/// for a delay after the amp as well, so this is one that stays out of the way:
/// ⚠ the dotted eighth the library writes (the Wavelyne Delay has had one
/// since TASK-642 grew its Sync), locked to the project's tempo, so the repeats
/// land on the grid of whatever song the chain is in; 12 % wet with a quarter fed back, a couple of repeats that thicken a
/// riff rather than echo it; its top cut at 4.5 kHz so they sit behind the
/// guitar, as an analogue echo's do, and its low cut keeping the cabinet's
/// thump dry. A producer who wants a lead's echo turns the mix up.
const DELAY: Link = Link {
    type_id: "delay",
    settings: &[
        Setting::Choice("sync", "1/8D"),
        Setting::Value("feedback", 25.0),
        Setting::Value("low_cut", 150.0),
        Setting::Value("high_cut", 4_500.0),
        Setting::Value("mix", 12.0),
    ],
};

/// ⛔⛔ **THE ROOM AFTER THE DELAY** — the Wavelyne Reverb, made small.
///
/// ▶ Handscore's room was the string's own algorithmic reverb, moved after the
/// amp: 11 % wet, size 0.59 of the engine's range — a mid-sized room. ⚠ The
/// Wavelyne Reverb rather than the Plate or the Spring because it is that: a room,
/// with its size and decay separate. Eight metres and 1.2 s is a live room a
/// cabinet is miked in, not a hall, at Handscore's wetness (12 %); 15 ms of
/// pre-delay keeps the pick clear of it, and its low cut keeps a palm-muted
/// chug from booming.
const ROOM: Link = Link {
    type_id: "reverb",
    settings: &[
        Setting::Value("size", 8.0),
        Setting::Value("decay", 1.2),
        Setting::Value("predelay", 15.0),
        Setting::Value("low_cut", 200.0),
        Setting::Value("high_cut", 7_000.0),
        Setting::Value("mix", 12.0),
    ],
};

/// ⛔ **The two rock guitars** — what the stage stands as the Overdriven and the
/// Distortion Guitar, ready to put on a track.
///
/// ⚠ **The Output of each is measured, not guessed** (the module header's
/// table): the level it takes for the whole chain, delay and room included, to
/// land on the dry guitar's loudness, to the half decibel. Crunch at −17 dB in
/// needs +17, High Gain +16.5.
pub const FACTORY: &[FactoryChain] = &[
    FactoryChain {
        id: "overdriven-guitar",
        name: "Overdriven Guitar",
        links: &[
            Link {
                type_id: DRY_ELECTRIC,
                settings: &[],
            },
            Link {
                type_id: GUITAR_AMP,
                settings: &[
                    Setting::Choice("model", "Crunch"),
                    Setting::Value("input", AMP_INPUT_DB),
                    Setting::Value("output", 17.0),
                ],
            },
            DELAY,
            ROOM,
        ],
    },
    FactoryChain {
        id: "distortion-guitar",
        name: "Distortion Guitar",
        links: &[
            Link {
                type_id: DRY_ELECTRIC,
                settings: &[],
            },
            Link {
                type_id: GUITAR_AMP,
                settings: &[
                    Setting::Choice("model", "High Gain"),
                    Setting::Value("input", AMP_INPUT_DB),
                    Setting::Value("output", 16.5),
                ],
            },
            DELAY,
            ROOM,
        ],
    },
];

/// ⛔ **One factory chain on the browser's shelf.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ChainRow {
    /// What the page sends back to load it.
    pub id: String,
    /// What it is called — the factory's word, untranslated.
    pub name: String,
    /// ⚠ **Its devices, in order, by the names their cards show** — so a
    /// producer reads what the chain is before loading it, and the search box
    /// finds *Wavelyne Guitar Amp* in it.
    pub devices: Vec<String>,
    /// ⛔ Its group on the shelf (TASK-679H): `guitars`, or a vocal chain's `rap`, `singing`,
    /// `backing`, `spoken` or `effects`.
    pub group: String,
    /// A vocal chain's words, translated on the page (`chains.role.<role>`,
    /// `chains.flavour.<flavour>`); none on the guitars, whose name is the factory's word.
    pub role: Option<String>,
    /// Its colour's word (`chains.flavour.<flavour>`); none on the guitars.
    pub flavour: Option<String>,
}

/// ⚠ By `plugins::device_name`, the name the rack's card draws, so the shelf and the loaded rack
/// agree about what each device is.
fn names_of(links: &[Link]) -> Vec<String> {
    links
        .iter()
        .map(|link| {
            crate::plugins::device_name(&DeviceKind::Stock {
                type_id: link.type_id.to_owned(),
            })
        })
        .collect()
}

/// ⛔ **The factory chains as the browser lists them**, in the order they ship: the guitars,
/// then the vocal chains (TASK-679H) by their groups.
#[must_use]
pub fn rows() -> Vec<ChainRow> {
    let guitars = FACTORY.iter().map(|chain| ChainRow {
        id: chain.id.to_owned(),
        name: chain.name.to_owned(),
        devices: names_of(chain.links),
        group: "guitars".to_owned(),
        role: None,
        flavour: None,
    });
    let vocal = crate::vocal_chains::VOCAL.iter().map(|chain| ChainRow {
        id: chain.id.to_owned(),
        name: chain.name.to_owned(),
        devices: names_of(chain.links),
        group: chain.group.to_owned(),
        role: Some(chain.role.to_owned()),
        flavour: Some(chain.flavour.to_owned()),
    });
    guitars.chain(vocal).collect()
}

/// A factory chain by its id.
#[must_use]
pub fn find(id: &str) -> Option<&'static FactoryChain> {
    FACTORY.iter().find(|chain| chain.id == id)
}

/// ⛔⛔ **A FACTORY CHAIN, READY TO PUT ON A TRACK** — fresh device ids, every
/// device as a drop makes it with its settings over its defaults.
///
/// ⚠ `None` for an id that is not one of [`FACTORY`], or — which the tests make
/// impossible — a link this build cannot make or a setting it cannot place.
#[must_use]
pub fn chain(id: &str) -> Option<DeviceChain> {
    // The guitars' or a vocal chain's (TASK-679H).
    let links = find(id)
        .map(|found| found.links)
        .or_else(|| crate::vocal_chains::find(id).map(|found| found.links))?;
    let devices = links
        .iter()
        .map(device_of)
        .collect::<Option<Vec<Device>>>()?;
    Some(DeviceChain { devices })
}

/// One link as a device: made as a drop makes it, then its settings written.
fn device_of(link: &Link) -> Option<Device> {
    let mut device = crate::smf_import::factory_device(link.type_id)?;
    let spec = crate::panel::spec_of(link.type_id)?;
    for setting in link.settings {
        let (index, value) = placed(spec, setting)?;
        *device.params.get_mut(index)? = value;
    }
    Some(device)
}

/// ⛔ **Where a setting goes and what it writes**, or `None` if the device has
/// no such control, no such choice, or the value is outside the control's range
/// — ⚠ refused, never clamped, so a typo here is a failing test rather than a
/// knob quietly parked at its end.
fn placed(spec: &wavelyne_dsp::device::DeviceSpec, setting: &Setting) -> Option<(usize, f64)> {
    match *setting {
        Setting::Value(id, value) => {
            let index = spec.index_of(id)?;
            let param = spec.params.get(index)?;
            (value.is_finite() && param.choices.is_empty() && param.clamp(value) == value)
                .then_some((index, value))
        }
        Setting::Choice(id, label) => {
            let index = spec.index_of(id)?;
            let choice = spec
                .params
                .get(index)?
                .choices
                .iter()
                .position(|c| *c == label)?;
            Some((index, f64::from(u32::try_from(choice).ok()?)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::Domain;

    /// The type id a stock device plays.
    fn type_id_of(device: &Device) -> Option<&str> {
        match &device.kind {
            DeviceKind::Stock { type_id } => Some(type_id),
            DeviceKind::Vst3 { .. } | DeviceKind::Clap { .. } => None,
        }
    }

    #[test]
    fn every_factory_chain_is_made_whole() {
        // ⛔ Every link built, every setting placed: `chain` answers `None` for
        // a typo'd control id, a choice the device does not offer or a value
        // out of its range, so a shipped chain cannot silently lose a knob.
        assert!(!FACTORY.is_empty());
        for factory in FACTORY {
            let made = chain(factory.id)
                .unwrap_or_else(|| panic!("⛔ {} did not make a chain", factory.id));
            assert_eq!(made.devices.len(), factory.links.len(), "{}", factory.id);
            assert!(
                made.is_valid(),
                "⛔ {} is not `Note* Instrument? Audio*`",
                factory.id
            );
            for (device, link) in made.devices.iter().zip(factory.links) {
                assert_eq!(type_id_of(device), Some(link.type_id), "{}", factory.id);
                assert!(
                    device.enabled,
                    "{}: {} is switched off",
                    factory.id, link.type_id
                );
            }
        }
        assert!(chain("no-such-chain").is_none());
    }

    /// ⛔ TASK-679H: about eighty vocal chains, each made whole, effects only (so it goes on an
    /// audio track), in one of the five groups, its id unique and its name its words.
    #[test]
    fn every_vocal_chain_is_made_whole_and_goes_on_an_audio_track() {
        use crate::vocal_chains::VOCAL;
        assert!((70..=100).contains(&VOCAL.len()), "{}", VOCAL.len());
        let mut ids: Vec<&str> = VOCAL.iter().map(|chain| chain.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), VOCAL.len(), "every id its own");
        for vocal in VOCAL {
            assert!(
                ["rap", "singing", "backing", "spoken", "effects"].contains(&vocal.group),
                "{}",
                vocal.id
            );
            assert!(find(vocal.id).is_none(), "{}: not a guitar's id", vocal.id);
            let made =
                chain(vocal.id).unwrap_or_else(|| panic!("⛔ {} did not make a chain", vocal.id));
            assert_eq!(made.devices.len(), vocal.links.len(), "{}", vocal.id);
            assert!(made.is_valid(), "{}", vocal.id);
            for device in &made.devices {
                assert_eq!(device.domain, Domain::Audio, "{}: effects only", vocal.id);
                assert!(device.enabled, "{}", vocal.id);
            }
        }
        // The shelf lists them after the guitars, each with its words.
        let rows = rows();
        assert_eq!(rows.len(), FACTORY.len() + VOCAL.len());
        assert!(rows
            .iter()
            .filter(|row| row.group != "guitars")
            .all(|row| row.role.is_some() && row.flavour.is_some()));
    }

    /// ⛔ TASK-679H: every control a vocal chain sets has its sources written beside it
    /// (`crates/wavelyne-app/vocal-chains-sources.md`'s table, `type_id.control`).
    #[test]
    fn the_sources_cover_every_setting() {
        const SOURCES: &str = include_str!("../vocal-chains-sources.md");
        for vocal in crate::vocal_chains::VOCAL {
            for link in vocal.links {
                for setting in link.settings {
                    let id = match setting {
                        Setting::Value(id, _) | Setting::Choice(id, _) => id,
                    };
                    let key = format!("`{}.{id}`", link.type_id);
                    assert!(
                        SOURCES.contains(&key),
                        "⛔ {}: {key} has no source in crates/wavelyne-app/vocal-chains-sources.md",
                        vocal.id
                    );
                }
            }
        }
    }

    #[test]
    fn a_chain_loaded_twice_is_two_racks() {
        // ⛔ Ids identify a device in one project — chain_preset's own rule.
        let first = chain("overdriven-guitar").expect("ships");
        let second = chain("overdriven-guitar").expect("ships");
        assert_ne!(first.devices[0].id, second.devices[0].id);
    }

    #[test]
    fn the_rock_guitars_are_the_dry_electric_into_the_amp_then_a_delay_and_a_room() {
        // ⛔ The order IS the point (the module header's first finding): the
        // instrument, the amp, and only then the delay and the reverb.
        for (id, model) in [("overdriven-guitar", 0.0), ("distortion-guitar", 1.0)] {
            let made: DeviceChain = chain(id).expect("ships");
            let kinds: Vec<&str> = made.devices.iter().filter_map(type_id_of).collect();
            assert_eq!(kinds, [DRY_ELECTRIC, GUITAR_AMP, "delay", "reverb"], "{id}");
            assert_eq!(made.devices[0].domain, Domain::Instrument);
            let amp = &made.devices[1];
            let spec = wavelyne_dsp::registry::find(GUITAR_AMP).expect("stock");
            let at = |control: &str| amp.params[spec.index_of(control).expect("a control")];
            assert!(
                (at("model") - model).abs() < f64::EPSILON,
                "{id}: its Model"
            );
            assert!(
                (at("input") - AMP_INPUT_DB).abs() < f64::EPSILON,
                "{id}: its Input"
            );
        }
    }

    #[test]
    fn the_shelf_lists_each_chain_by_its_devices() {
        let rows = rows();
        let names: Vec<&str> = rows
            .iter()
            .filter(|row| row.group == "guitars")
            .map(|row| row.name.as_str())
            .collect();
        assert_eq!(names, ["Overdriven Guitar", "Distortion Guitar"]);
        assert_eq!(
            rows[0].devices,
            [
                "Electric Guitar",
                "Wavelyne Guitar Amp",
                "Wavelyne Delay",
                "Wavelyne Reverb"
            ]
        );
    }

    #[test]
    fn a_setting_off_its_control_is_refused_not_clamped() {
        let amp = wavelyne_dsp::registry::find(GUITAR_AMP).expect("stock");
        assert!(placed(amp, &Setting::Value("input", -12.0)).is_some());
        assert!(
            placed(amp, &Setting::Value("input", -99.0)).is_none(),
            "⛔ clamped"
        );
        assert!(placed(amp, &Setting::Value("no_such", 0.0)).is_none());
        assert!(placed(amp, &Setting::Choice("model", "Clean")).is_none());
        assert!(
            placed(amp, &Setting::Value("model", 1.0)).is_none(),
            "⛔ a choice by number"
        );
        assert!(placed(amp, &Setting::Value("input", f64::NAN)).is_none());
    }
}
