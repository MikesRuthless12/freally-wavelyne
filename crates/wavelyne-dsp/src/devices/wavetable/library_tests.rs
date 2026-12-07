//! ⛔⛔ **Wavelyne Wavetable's factory library, held to what the owner asked of it** (TASK-673;
//! his word of 2026-11-14: *"ensure all instruments that are in my wavetable library … are up to
//! par with my MIDI Master and Wavelyne library or better"*).
//!
//! - **Every family of MIDI Master's library is covered**, and every base type of each by at
//!   least one preset (the ones a producer reaches for most by two or three) — the library's
//!   families read from the library itself (`secretarium::Family::ALL`), never a list typed here.
//! - **Every preset plays across its range**: no dead or clipped note anywhere in it, and a note
//!   struck harder sounds louder.
//! - **The generator's control map is the device's**: `scripts/presets/wavetable/controls.json`
//!   names every control by the index the matrix stores — a block grown after it was written
//!   would move a preset's routes onto other controls in silence, so it is pinned here.
//!
//! The preset gate itself (clean, level-matched, no near-copy, described, sourced) is
//! `tests/the_preset_gate.rs`; the names, `tests/the_clean_room.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;

use crate::device::{Block, Context, NoteMessage, Place, StockDevice, TimedNote, CHANNELS};
use crate::factory::{self, gate, FactoryPreset, Library};
use crate::registry;
use crate::secretarium;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 512;

/// The repository's root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// ⚠ Read from disk, not the build's copy: a library regenerated between two runs of an
/// already-built test is measured as it now is.
fn library() -> Library {
    let text = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("presets/wavetable.toml"),
    )
    .expect("the wavetable library");
    factory::parse("wavetable", &text).expect("it parses")
}

fn json(relative: &str) -> Value {
    let text = std::fs::read_to_string(root().join(relative)).expect(relative);
    serde_json::from_str(&text).expect(relative)
}

/// Each preset's family, base type and range, as the generator wrote them.
fn manifest() -> BTreeMap<String, (String, String, (u8, u8))> {
    json("scripts/presets/wavetable/manifest.json")
        .as_array()
        .expect("a list")
        .iter()
        .map(|entry| {
            let range = entry["range"].as_array().expect("a range");
            let note =
                |at: usize| u8::try_from(range[at].as_u64().expect("a note")).expect("small");
            (
                entry["name"].as_str().expect("a name").to_owned(),
                (
                    entry["family"].as_str().expect("a family").to_owned(),
                    entry["base"].as_str().expect("a base").to_owned(),
                    (note(0), note(1)),
                ),
            )
        })
        .collect()
}

/// ⛔ The library's base types, family by family: the factory shelf's instruments.
fn base_types() -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in secretarium::catalogue() {
        if row.collection == secretarium::Collection::Factory {
            out.entry(format!("{:?}", row.family))
                .or_default()
                .insert(format!("{:?}", row.instrument).to_lowercase());
        }
    }
    out
}

/// The base types a producer reaches for most, each wanted at least twice (the owner's
/// coordinator, 2026-11-14).
const MOST_REACHED: [&str; 18] = [
    "AcousticPiano",
    "ElectricPiano",
    "Organ",
    "Wurlitzer",
    "Clavinet",
    "Strings",
    "Brass",
    "Flute",
    "Saxophone",
    "Choir",
    "VoxChop",
    "Guitar",
    "Harp",
    "Bell",
    "Marimba",
    "MusicBox",
    "Sub808",
    "SubBass",
];

/// ⛔⛔ **Every family covered, every base type at least once, the most reached-for at least
/// twice** — and the manifest and the library name the same presets. Prints the counts.
#[test]
fn every_family_and_base_type_of_the_library_has_wavetable_presets() {
    let library = library();
    let manifest = manifest();
    let names: BTreeSet<&str> = library.presets.iter().map(|p| p.name.as_str()).collect();
    let listed: BTreeSet<&str> = manifest.keys().map(String::as_str).collect();
    assert_eq!(names, listed, "the manifest and the library disagree");

    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut bases: BTreeMap<String, usize> = BTreeMap::new();
    for (family, base, _) in manifest.values() {
        *families.entry(family.as_str()).or_default() += 1;
        *bases.entry(base.to_lowercase()).or_default() += 1;
    }
    let shelf = base_types();
    let mut missing = Vec::new();
    for family in secretarium::Family::ALL {
        let name = format!("{family:?}");
        let have = families.get(name.as_str()).copied().unwrap_or(0);
        println!("{name}: {have} presets");
        if have == 0 {
            missing.push(format!("the family {name}"));
        }
        for base in shelf.get(&name).into_iter().flatten() {
            let count = bases.get(base).copied().unwrap_or(0);
            println!("    {base}: {count}");
            if count == 0 {
                missing.push(format!("{name} › {base}"));
            }
        }
    }
    for base in MOST_REACHED {
        let count = bases.get(&base.to_lowercase()).copied().unwrap_or(0);
        if count < 2 {
            missing.push(format!("{base} has {count}, two wanted"));
        }
    }
    // A base named in the manifest that is not one of the library's is a typo, not a type.
    let known: BTreeSet<&str> = shelf.values().flatten().map(String::as_str).collect();
    for base in bases.keys() {
        if !known.contains(base.as_str()) {
            missing.push(format!("{base} is not one of the library's base types"));
        }
    }
    println!("{} presets in all", library.presets.len());
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// One note's loudness (RMS, dB) and peak, the device reset first so nothing rings into it.
fn strike(device: &mut dyn StockDevice, note: u8, velocity: f32) -> (f64, f64) {
    device.reset();
    let frames = (0.6 * RATE) as usize;
    let off = (0.3 * RATE) as usize;
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let (mut energy, mut peak) = (0.0_f64, 0.0_f64);
    let mut at = 0;
    while at < frames {
        let take = BLOCK.min(frames - at);
        let mut notes = Vec::new();
        if at == 0 {
            notes.push(TimedNote {
                frame: 0,
                message: NoteMessage::On {
                    note,
                    velocity,
                    place: Place::CENTRE,
                },
            });
        }
        if (at..at + take).contains(&off) {
            notes.push(TimedNote {
                frame: u32::try_from(off - at).unwrap_or(0),
                message: NoteMessage::Off {
                    note,
                    velocity: NoteMessage::DEFAULT_RELEASE,
                },
            });
        }
        scratch.fill(0.0);
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            playhead_ticks: (at as f64 / RATE * 2.0 * 960.0) as u64,
            ..Context::default()
        };
        {
            let (head, rest) = scratch.split_at_mut(BLOCK);
            let mut block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &notes,
                context,
            };
            device.process(&mut block);
        }
        for x in scratch[..take].iter().chain(&scratch[BLOCK..BLOCK + take]) {
            energy += x * x;
            peak = peak.max(x.abs());
        }
        at += take;
    }
    let rms = (energy / (2.0 * frames as f64)).sqrt();
    (20.0 * rms.max(1e-12).log10(), peak)
}

/// What is wrong with one preset across its range, if anything.
fn playing_problems(preset: &FactoryPreset, range: (u8, u8)) -> Vec<String> {
    let part = &preset.parts[0];
    let Ok(mut device) = part.build(&preset.name, RATE, BLOCK) else {
        return vec![format!("{}: will not build", preset.name)];
    };
    let (low, high) = range;
    let notes: Vec<u8> = (0..5)
        .map(|i| low + ((u16::from(high - low) * i) / 4) as u8)
        .collect();
    let mut problems = Vec::new();
    let mut struck = Vec::new();
    for &note in &notes {
        let soft = strike(device.as_mut(), note, 40.0 / 127.0);
        let hard = strike(device.as_mut(), note, 120.0 / 127.0);
        struck.push((note, soft, hard));
    }
    let loudest = struck
        .iter()
        .map(|(_, _, hard)| hard.0)
        .fold(f64::NEG_INFINITY, f64::max);
    for (note, soft, hard) in struck {
        for (velocity, (db, peak)) in [(40, soft), (120, hard)] {
            if db < loudest - 40.0 || db < -75.0 {
                problems.push(format!(
                    "{}: note {note} at {velocity} is dead ({db:.1} dB)",
                    preset.name
                ));
            }
            if peak > gate::CLIP {
                problems.push(format!(
                    "{}: note {note} at {velocity} clips ({peak:.3})",
                    preset.name
                ));
            }
        }
        if hard.0 <= soft.0 {
            problems.push(format!(
                "{}: note {note} struck harder is not louder ({:.1} ≤ {:.1} dB)",
                preset.name, hard.0, soft.0
            ));
        }
    }
    problems
}

/// ⛔⛔ **Every preset plays across its range, and answers velocity** — five notes from the
/// bottom of its range to the top, each at velocity 40 and 120: none dead, none clipped, the
/// harder one louder.
#[test]
fn every_preset_plays_across_its_range_and_answers_velocity() {
    let library = library();
    let manifest = manifest();
    let work: Vec<(&FactoryPreset, (u8, u8))> = library
        .presets
        .iter()
        .map(|preset| (preset, manifest.get(&preset.name).map_or((36, 84), |m| m.2)))
        .collect();
    let problems: Vec<String> = crate::testing::in_parallel(&work, |(preset, range)| {
        Some(playing_problems(preset, *range))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(
        problems.is_empty(),
        "{} problem(s):\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// ⛔ **The generator's control map is the device's** — every control's index, range and
/// choices, and each hosted device's controls in order.
#[test]
fn the_generator_s_control_map_is_the_device_s() {
    let controls = json("scripts/presets/wavetable/controls.json");
    let spec = registry::find("wavetable").expect("on the roster");
    let params = controls["params"].as_array().expect("params");
    assert_eq!(params.len(), spec.params.len(), "the control count moved");
    for (at, (written, real)) in params.iter().zip(spec.params).enumerate() {
        assert_eq!(written["id"].as_str(), Some(real.id), "control {at}");
        assert_eq!(written["i"].as_u64(), Some(at as u64), "{}", real.id);
        assert_eq!(written["min"].as_f64(), Some(real.min), "{}", real.id);
        assert_eq!(written["max"].as_f64(), Some(real.max), "{}", real.id);
        let choices: Vec<&str> = written["choices"]
            .as_array()
            .map(|list| list.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        assert_eq!(choices, real.choices, "{}", real.id);
        let modulatable = wavelyne_wavetable::params::PARAMS[at].modulatable;
        assert_eq!(written["mod"].as_bool(), Some(modulatable), "{}", real.id);
    }
    for hosted in controls["hosted"].as_array().expect("hosted") {
        let kind = hosted["type"].as_str().expect("a type");
        let real = super::rack::units::controls_of(kind).expect("a kind the rack hosts");
        let ids: Vec<&str> = hosted["params"]
            .as_array()
            .expect("params")
            .iter()
            .filter_map(|p| p["id"].as_str())
            .collect();
        let real_ids: Vec<&str> = real.iter().map(|p| p.id).collect();
        assert_eq!(ids, real_ids, "{kind}'s controls moved");
    }
}

/// The controls of a list of specs, as the generator reads them.
fn specs_json(params: &[crate::device::ParamSpec]) -> Value {
    Value::Array(
        params
            .iter()
            .enumerate()
            .map(|(i, p)| {
                serde_json::json!({ "i": i, "id": p.id, "min": p.min, "max": p.max,
                    "default": p.default, "choices": p.choices })
            })
            .collect(),
    )
}

/// ⛔ **The generator's control map, written** (`CONTROLS_TO`, or `controls.json` in place):
/// every control with its index, range, choices and whether the matrix reaches it; every
/// device a rack hosts and the rack's own units; the library's factory shelf. Run by hand when
/// a block grows; [`the_generator_s_control_map_is_the_device_s`] says when.
#[test]
#[ignore = "a generator's input, run by hand"]
fn write_the_control_map() {
    use super::rack::units;
    let spec = registry::find("wavetable").expect("on the roster");
    let mut params = specs_json(spec.params);
    for (at, param) in params
        .as_array_mut()
        .expect("a list")
        .iter_mut()
        .enumerate()
    {
        param["mod"] = Value::from(wavelyne_wavetable::params::PARAMS[at].modulatable);
    }
    // ⚠ Only the devices the recipes host: the map is pinned, so it holds what they use.
    let hosted: Vec<Value> = units::hostable_devices()
        .filter(|s| {
            ["reverb", "delay", "chorus", "drive", "phaser", "limiter"].contains(&s.type_id)
        })
        .map(|s| serde_json::json!({ "type": s.type_id, "params": specs_json(s.params) }))
        .collect();
    let own: Vec<Value> = [
        units::SPLIT,
        units::CONVOLVER,
        units::SHIFTER,
        units::FILTER,
    ]
    .iter()
    .map(|kind| {
        serde_json::json!({ "type": kind,
                "params": specs_json(units::controls_of(kind).expect("a unit")) })
    })
    .collect();
    let library: Vec<Value> = secretarium::catalogue()
        .iter()
        .filter(|row| row.collection == secretarium::Collection::Factory)
        .map(|row| {
            serde_json::json!({ "id": row.id, "base": format!("{:?}", row.instrument),
                "family": format!("{:?}", row.family), "pitched": row.pitched })
        })
        .collect();
    let out = serde_json::json!({
        "params": params,
        "hosted": hosted,
        "rackUnits": own,
        "library": library,
    });
    let path = std::env::var("CONTROLS_TO").unwrap_or_else(|_| {
        root()
            .join("scripts/presets/wavetable/controls.json")
            .to_string_lossy()
            .into_owned()
    });
    std::fs::write(path, serde_json::to_string(&out).expect("json")).expect("written");
}

/// ⛔ **The most a preset may lean on an end-of-rack limiter at its loudest note**, in dB of gain
/// reduction. ▶ The owner's bar is commercial-grade sound (his coordinator, 2026-11-14): a
/// limiter that only catches a sound's peaks is mastering, one pushed further is the sound
/// squashed — so a preset reaches its loudness window by its own level, and a limiter may take
/// at most this much off its loudest moment.
const MOST_LIMITING_DB: f64 = 6.0;

/// A preset's output level, dB.
fn level_of(preset: &FactoryPreset) -> f64 {
    let spec = registry::find("wavetable").expect("on the roster");
    let at = spec.index_of("level").expect("a level");
    preset.parts[0]
        .values(&preset.name)
        .ok()
        .and_then(|values| values.into_iter().find(|(i, _)| *i == at))
        .map_or(spec.params[at].default, |(_, value)| value)
}

/// ⛔ **How hard a preset leans on its limiter at its loudest note** — `(reduction, input)` in
/// dB, or `None` for a preset with no limiter. The preset is played its phrase with its limiters
/// switched off: that render's peak, under the output level, is what reaches the limiter; lifted
/// by the limiter's own gain, whatever of it stands over the ceiling is what the limiter takes
/// off at that moment.
fn limiting_db(
    preset: &FactoryPreset,
    dry: &gate::Rendered,
    notes: &[factory::phrase::PhraseNote],
) -> Option<(f64, f64)> {
    let (open, ceiling, gain) = without_limiters(preset)?;
    let render = gate::render_playing(dry, notes, &open, RATE).ok()?;
    let peak = render
        .left
        .iter()
        .chain(&render.right)
        .fold(0.0_f64, |p, x| p.max(x.abs()));
    let input = 20.0 * peak.max(1e-9).log10() - level_of(preset);
    Some(((input + gain - ceiling).max(0.0), input))
}

/// ⛔ `preset` with its limiters switched off, and the last one's ceiling and gain — or `None`
/// for a preset with none.
fn without_limiters(preset: &FactoryPreset) -> Option<(FactoryPreset, f64, f64)> {
    use wavelyne_wavetable::state::PatchState;
    let part = &preset.parts[0];
    if part.state.is_empty() {
        return None;
    }
    let mut patch = PatchState::decode(&part.state).ok()?;
    let defaults = super::rack::units::controls_of("limiter")?;
    let position = |id: &str| defaults.iter().position(|p| p.id == id);
    let (ceiling_at, gain_at) = (position("ceiling")?, position("gain")?);
    let mut limiter = None;
    for chain in &mut patch.rack.chains {
        for module in chain
            .modules
            .iter_mut()
            .filter(|m| m.kind == "limiter" && m.on)
        {
            let control = |at: usize| {
                module
                    .controls
                    .get(at)
                    .copied()
                    .unwrap_or(defaults[at].default)
            };
            limiter = Some((control(ceiling_at), control(gain_at)));
            module.on = false;
        }
    }
    let (ceiling, gain) = limiter?;
    let mut open = preset.clone();
    open.parts[0].state = patch.encode();
    Some((open, ceiling, gain))
}

/// ⛔⛔ **No preset leans on its limiter more than [`MOST_LIMITING_DB`] at its loudest note** —
/// the preset gate's loudness window reached by the sound's own level, never by squashing it.
#[test]
fn no_preset_leans_on_its_limiter_more_than_six_db() {
    let library = library();
    let dry = gate::dry_phrase(&library, RATE);
    let notes = factory::phrase::notes_of(library.category);
    let indices: Vec<usize> = (0..library.presets.len()).collect();
    let mut over: Vec<String> = crate::testing::in_parallel(&indices, |at| {
        let preset = &library.presets[*at];
        let (reduction, _) = limiting_db(preset, &dry, notes)?;
        (reduction > MOST_LIMITING_DB).then(|| format!("{}: {reduction:.1} dB", preset.name))
    });
    over.sort();
    assert!(
        over.is_empty(),
        "{} preset(s) lean on their limiter more than {MOST_LIMITING_DB} dB at their loudest \
         note:\n{}",
        over.len(),
        over.join("\n")
    );
}

/// ⛔ **Each preset's loudness on the instrument phrase**, written for the generator to level
/// the library by (`LEVELS_TO`): `{ name: { lufs, peak, level } }`, and for a preset with a
/// limiter, how much it takes off (`limiting`) and the peak that reaches it (`input`), both dB;
/// and how far each falls with its key held, limiters off (`fall`, `gate::one_shot_fall_db`).
/// Run by hand after a change to the recipes; the gate then holds the result.
#[test]
#[ignore = "a generator's measurement, run by hand"]
fn measure_the_library() {
    let library = library();
    let dry = gate::dry_phrase(&library, RATE);
    let notes = factory::phrase::notes_of(library.category);
    let spec = registry::find("wavetable").expect("on the roster");
    let level_at = spec.index_of("level").expect("a level");
    let indices: Vec<usize> = (0..library.presets.len()).collect();
    let measured = crate::testing::in_parallel(&indices, |at| {
        let preset = &library.presets[*at];
        let level = preset.parts[0]
            .values(&preset.name)
            .ok()?
            .into_iter()
            .find(|(i, _)| *i == level_at)
            .map_or(spec.params[level_at].default, |(_, v)| v);
        let (lufs, peak) = match gate::render_playing(&dry, notes, preset, RATE) {
            Ok(render) => {
                let peak = render
                    .left
                    .iter()
                    .chain(&render.right)
                    .fold(0.0_f64, |p, x| p.max(x.abs()));
                (gate::lufs(&render, RATE), peak)
            }
            Err(_) => (f64::NAN, 0.0),
        };
        let limiting = limiting_db(preset, &dry, notes);
        // How far it dies away with its key held, as it would ship as a one-shot: unlimited.
        let open = without_limiters(preset).map_or_else(|| preset.clone(), |(open, _, _)| open);
        let fall = gate::one_shot_fall_db(&open, RATE).unwrap_or(0.0);
        Some((preset.name.clone(), lufs, peak, level, limiting, fall))
    });
    let mut out = serde_json::Map::new();
    for (name, lufs, peak, level, limiting, fall) in measured {
        let lufs = if lufs.is_finite() {
            Value::from(lufs)
        } else {
            Value::Null
        };
        let mut row =
            serde_json::json!({ "lufs": lufs, "peak": peak, "level": level, "fall": fall });
        if let Some((reduction, input)) = limiting {
            row["limiting"] = Value::from(reduction);
            row["input"] = Value::from(input);
        }
        out.insert(name, row);
    }
    let path = std::env::var("LEVELS_TO").unwrap_or_else(|_| {
        root()
            .join("scripts/presets/wavetable/levels.json")
            .to_string_lossy()
            .into_owned()
    });
    std::fs::write(
        path,
        serde_json::to_string_pretty(&Value::Object(out)).expect("json"),
    )
    .expect("written");
}

/// ⛔ **The preset gate over the library as it is on disk** — what `tests/the_preset_gate.rs`
/// runs over the build's copy, for a generator run between two builds. Findings, one a line,
/// to `GATE_TO` (or printed).
#[test]
#[ignore = "the generator's loop, run by hand; the gate itself is tests/the_preset_gate.rs"]
fn gate_the_library_on_disk() {
    let library = library();
    let findings: Vec<String> = gate::check(&library, RATE)
        .into_iter()
        .map(|(name, finding)| format!("{name} · {finding:?}"))
        .collect();
    let text = findings.join("\n");
    match std::env::var("GATE_TO") {
        Ok(path) => std::fs::write(path, &text).expect("written"),
        Err(_) => println!("{text}"),
    }
    println!(
        "{} finding(s) over {} presets",
        findings.len(),
        library.presets.len()
    );
}
