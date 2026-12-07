//! ⛔⛔ **EVERY FACTORY PRESET, NOT ONLY EACH INSTRUMENT'S SIGNATURE** —
//! TASK-361I.
//!
//! ▶ Owner, 2026-10-29: *"Yes, every variant, in M2"*. A part dragged from
//! Freally MIDI Master's Song Mode names its preset by MIDI Master's own
//! `format_id` — `instrument.genre.variation.articulation.tone` — and the
//! factory built only `<instrument>.0.0.0.0`, so every other genre, variation,
//! articulation or tone landed on the instrument's signature sound.
//!
//! ⚠ **What is held here**, on the shared `freally-library` at the workspace's
//! tag, with no copy of its code:
//!
//! - a variant has an id of its own, `factory.<instrument>@<genre>.<variation>.
//!   <articulation>.<tone>` — the last four fields exactly as MIDI Master's
//!   `format_id` writes them — and the registry builds it;
//! - the patch it installs IS `PresetId::build()` of that preset, for a sweep
//!   across the whole roster, compared field by field;
//! - and it RENDERS what the library's patch renders on the shared engine, to
//!   the bit, for a hand-picked set that crosses every road a variant takes:
//!   a modelled genre and variation, a Pizzicato that moves the instrument onto
//!   another engine, a piano played Staccato (whose pedal no longer rings it
//!   out) in a tone colour, wavetable variations and an expansion row.
//!
//! ⛔ **The signature presets keep their own ids and their own sound** — that is
//! `the_factory_sounds_the_same.rs`, bit for bit, and nothing here re-records it.

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::{registry, secretarium, testing};

use freally_library::library::{format_id, parse_id};
use synth::engine::SynthEngine;
use synth::engine_kind::EngineKind;
use synth::modulation::{ModDest, ModSource};
use synth::patch::Patch;

// ⚠ An integration test binary links the whole crate's dependency list.
use png as _;
use serde as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

const RATE: f64 = 48_000.0;
/// ⚠ The block a track renders in, as the goldens use.
const BLOCK: usize = 256;
const VELOCITY: f32 = 0.8;

/// One variant: an instrument by its id, and the four fields after it.
#[derive(Clone, Copy, Debug)]
struct Variant {
    instrument: &'static str,
    genre: usize,
    variation: usize,
    articulation: usize,
    tone: usize,
}

impl Variant {
    const fn of(
        instrument: &'static str,
        genre: usize,
        variation: usize,
        articulation: usize,
        tone: usize,
    ) -> Self {
        Self {
            instrument,
            genre,
            variation,
            articulation,
            tone,
        }
    }

    fn row(self) -> &'static secretarium::Instrument {
        secretarium::find(self.instrument)
            .unwrap_or_else(|| panic!("⛔ the factory has no {}", self.instrument))
    }

    /// ⛔ **Wavelyne's id for it — the form a project file holds.**
    fn id(self) -> String {
        format!(
            "{}@{}.{}.{}.{}",
            self.instrument, self.genre, self.variation, self.articulation, self.tone
        )
    }

    /// MIDI Master's `format_id` for the same preset.
    fn format_id(self) -> String {
        format!(
            "{}.{}.{}.{}.{}",
            freally_library::presets::index_of_instrument(self.row().instrument),
            self.genre,
            self.variation,
            self.articulation,
            self.tone
        )
    }

    /// ⛔ **The library's own patch for it, through MIDI Master's own parser** —
    /// `plugin/src/audio/render.rs` builds a part's sound exactly so.
    fn library_patch(self) -> Patch {
        let text = self.format_id();
        let Some(preset) = parse_id(&text) else {
            panic!("⛔ MIDI Master's parser refused {text}");
        };
        // ⚠ And the id is MIDI Master's own spelling of it, not one this file
        // invented.
        assert_eq!(format_id(&preset), text);
        preset.build()
    }
}

/// ⛔ **The hand-picked set**, each crossing a different road a variant takes.
/// Indices into the taxonomy's own lists: `Articulation::ALL[2]` is Staccato,
/// `[6]` Pizzicato; `Tone::ALL[1]` is Dark, `[3]` Warm.
const PICKED: &[Variant] = &[
    // A modelled engine, another genre and a re-rolled variation.
    Variant::of("factory.cello", 3, 5, 0, 0),
    // ⛔ Pizzicato moves a bowed instrument onto the STRING engine.
    Variant::of("factory.cello", 0, 0, 6, 0),
    // A piano played Staccato — `repedal` off — in a Dark tone.
    Variant::of("factory.grandpiano", 7, 2, 2, 1),
    // Wavetable variations.
    Variant::of("factory.subbass", 12, 4, 0, 0),
    Variant::of("factory.warmpad", 5, 9, 0, 3),
];

/// One of the three performances the goldens play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Take {
    Note,
    Chord,
    Release,
}

impl Take {
    const ALL: [Self; 3] = [Self::Note, Self::Chord, Self::Release];

    /// The events, each at the top of its block, and how many blocks to render.
    fn events(self, root: u8) -> (Vec<(usize, NoteMessage)>, usize) {
        let on = |note: u8| NoteMessage::on(note, VELOCITY);
        match self {
            Self::Note => (vec![(0, on(root))], blocks(0.5)),
            Self::Chord => (
                vec![
                    (0, on(root)),
                    (0, on(root.saturating_add(4).min(127))),
                    (0, on(root.saturating_add(7).min(127))),
                ],
                blocks(0.5),
            ),
            Self::Release => (
                vec![
                    (0, on(root)),
                    (blocks(0.25), NoteMessage::off(root)),
                    (blocks(0.5), NoteMessage::ChangePedal),
                ],
                blocks(0.75),
            ),
        }
    }
}

/// Whole blocks in `seconds`.
fn blocks(seconds: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * RATE) as usize;
    frames / BLOCK
}

/// `take` on a device, emptied first: each block's left then right lane.
fn device_render(device: &mut dyn StockDevice, root: u8, take: Take) -> Vec<f64> {
    device.reset();
    let (events, count) = take.events(root);
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let mut out = Vec::with_capacity(count * BLOCK * CHANNELS);
    for index in 0..count {
        scratch.fill(0.0);
        let context = Context {
            sample_rate: RATE,
            rolling: false,
            ..Context::default()
        };
        let notes: Vec<TimedNote> = events
            .iter()
            .filter(|(at, _)| *at == index)
            .map(|(_, message)| TimedNote {
                frame: 0,
                message: *message,
            })
            .collect();
        let mut block = Block::split_with_notes(&mut scratch, &notes, context);
        device.process(&mut block);
        out.extend_from_slice(&scratch);
    }
    out
}

/// ⛔ **The library's render**: its patch on the shared engine, set up the way
/// any host of it sets one up (`set_patch`, then `prime`), the same events at
/// the same frames. Laid out as [`device_render`] lays its blocks out.
fn library_render(engine: &mut SynthEngine, root: u8, take: Take) -> Vec<f64> {
    engine.reset();
    let (events, count) = take.events(root);
    let mut left = vec![0.0_f32; BLOCK];
    let mut right = vec![0.0_f32; BLOCK];
    let mut out = Vec::with_capacity(count * BLOCK * CHANNELS);
    for index in 0..count {
        for (_, message) in events.iter().filter(|(at, _)| *at == index) {
            match *message {
                NoteMessage::On { note, velocity, .. } => engine.note_on(note, velocity),
                NoteMessage::Off { note, .. } => engine.note_off(note),
                NoteMessage::ChangePedal => engine.change_pedal(),
                other => panic!("⛔ the takes play no {other:?}"),
            }
        }
        left.fill(0.0);
        right.fill(0.0);
        engine.process(&mut left, &mut right);
        out.extend(left.iter().map(|sample| f64::from(*sample)));
        out.extend(right.iter().map(|sample| f64::from(*sample)));
    }
    out
}

/// ⚠ **Whether `Wavelyne Modelled Synth`'s panel, at its defaults, leaves this patch exactly
/// as the library made it.** At zero the macro row ADDS nothing to reverb,
/// delay, drive, the bowed vibrato or a wavetable patch's own LFO 1 → pitch
/// route (TASK-361J, 2026-10-30; it used to switch that route off). ⚠ Only a
/// mix or drive outside the unit range is moved, by the row's clamp, so the
/// bit-level comparison is made on patches inside it, and says so when one is
/// picked that it is not.
fn the_panel_leaves_it_alone(patch: &Patch) -> bool {
    let unit = |value: f32| (0.0..=1.0).contains(&value);
    unit(patch.fx.reverb.mix) && unit(patch.fx.delay.mix) && unit(patch.fx.drive)
}

/// A device for `id`, built the way a track builds one.
fn build(id: &str) -> Box<dyn StockDevice> {
    registry::build(id, RATE, BLOCK).unwrap_or_else(|| panic!("⛔ {id} could not be built"))
}

#[test]
fn a_variant_renders_what_the_library_renders_to_the_bit() {
    // ⛔ The picked set must be one the comparison can be exact on, and an
    // expansion row joins it — the first of each pack whose patch the panel
    // leaves alone, so the set widens with the packs.
    let mut picked: Vec<Variant> = PICKED.to_vec();
    for &shelf in secretarium::Collection::ALL {
        if shelf == secretarium::Collection::Factory {
            continue;
        }
        let row = secretarium::on_shelf(shelf)
            .map(|row| Variant::of(row.id.as_str(), 4, 3, 0, 2))
            .find(|variant| the_panel_leaves_it_alone(&variant.library_patch()));
        picked.extend(row);
    }
    for variant in &picked {
        assert!(
            the_panel_leaves_it_alone(&variant.library_patch()),
            "⛔ {} is a patch Wavelyne Modelled Synth's panel changes at its defaults — pick another",
            variant.id()
        );
    }

    let heard = testing::in_parallel(&picked, |variant| {
        let id = variant.id();
        let root = variant.row().note;
        let mut device = build(&id);
        let mut signature = build(variant.instrument);
        let mut engine = SynthEngine::new(48_000.0);
        engine.set_patch(variant.library_patch());
        engine.prime();
        Some(
            Take::ALL
                .iter()
                .map(|&take| {
                    let ours = device_render(device.as_mut(), root, take);
                    let theirs = library_render(&mut engine, root, take);
                    let plain = device_render(signature.as_mut(), root, take);
                    (id.clone(), take, ours, theirs, plain)
                })
                .collect::<Vec<_>>(),
        )
    });

    let mut wrong = Vec::new();
    for (id, take, ours, theirs, plain) in heard.into_iter().flatten() {
        assert_eq!(
            ours.len(),
            theirs.len(),
            "{id} {take:?} rendered a different length"
        );
        let worst = ours
            .iter()
            .zip(&theirs)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        let differ = ours
            .iter()
            .zip(&theirs)
            .filter(|(a, b)| a.to_bits() != b.to_bits())
            .count();
        if differ > 0 {
            wrong.push(format!(
                "{id} {take:?}: {differ} samples differ, the worst by {worst:e}"
            ));
        }
        // ⛔ **And it is not the signature** — otherwise a registry that built
        // the signature for every variant would pass whenever the two happened
        // to agree, and the comparison above would prove nothing.
        assert!(
            ours.iter().any(|sample| sample.abs() > 1e-6),
            "⛔ {id} {take:?} rendered silence"
        );
        if take == Take::Note {
            assert_ne!(
                ours, plain,
                "⛔ {id} rendered its instrument's signature sound, not itself"
            );
        }
    }
    assert!(
        wrong.is_empty(),
        "⛔ a variant built here does not sound as the library makes it:\n  {}",
        wrong.join("\n  ")
    );
}

/// ⛔ **Whether a patch carries its own vibrato**: a wavetable patch with an
/// LFO 1 → pitch route switched on, as the library's `vibrato()` writes it.
fn carries_its_own_vibrato(patch: &Patch) -> bool {
    patch.engine == EngineKind::Wavetable
        && patch.mod_matrix.iter().any(|route| {
            route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch && route.enabled
        })
}

#[test]
fn a_preset_s_own_vibrato_plays_as_the_library_plays_it() {
    // ⛔⛔ **TASK-361J** (owner, 2026-10-30: *"Fix it now"*). Wavelyne Modelled Synth's Pitch
    // macro at its default of zero switched off the LFO 1 → pitch route a
    // wavetable preset ships with, so every factory preset carrying the
    // library's vibrato played without it here and with it in MIDI Master —
    // the signatures as much as a dragged variant. ▶ At zero the macro row
    // adds nothing, so a vibrato preset renders here what the library renders.
    let mut picked: Vec<Variant> = secretarium::catalogue()
        .iter()
        .map(|row| Variant::of(row.id.as_str(), 0, 0, 0, 0))
        .filter(|variant| carries_its_own_vibrato(&variant.library_patch()))
        .take(3)
        .collect();
    assert!(
        !picked.is_empty(),
        "⛔ no factory signature carries its own vibrato — the test proves nothing"
    );
    // ⚠ And a variant, the road a dragged part takes.
    let variant = secretarium::catalogue()
        .iter()
        .map(|row| Variant::of(row.id.as_str(), 4, 3, 0, 2))
        .find(|variant| carries_its_own_vibrato(&variant.library_patch()));
    picked.extend(variant);

    let heard = testing::in_parallel(&picked, |variant| {
        let id = if (
            variant.genre,
            variant.variation,
            variant.articulation,
            variant.tone,
        ) == (0, 0, 0, 0)
        {
            variant.instrument.to_owned()
        } else {
            variant.id()
        };
        let root = variant.row().note;
        let mut device = build(&id);
        let mut engine = SynthEngine::new(48_000.0);
        engine.set_patch(variant.library_patch());
        engine.prime();
        Some(
            [Take::Note, Take::Release]
                .iter()
                .map(|&take| {
                    let ours = device_render(device.as_mut(), root, take);
                    let theirs = library_render(&mut engine, root, take);
                    (id.clone(), take, ours, theirs)
                })
                .collect::<Vec<_>>(),
        )
    });

    let mut wrong = Vec::new();
    for (id, take, ours, theirs) in heard.into_iter().flatten() {
        let differ = ours
            .iter()
            .zip(&theirs)
            .filter(|(a, b)| a.to_bits() != b.to_bits())
            .count();
        let worst = ours
            .iter()
            .zip(&theirs)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        if ours.len() != theirs.len() || differ > 0 {
            wrong.push(format!(
                "{id} {take:?}: {differ} samples differ, the worst by {worst:e}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "⛔ a preset with its own vibrato does not sound as the library makes it:\n  {}",
        wrong.join("\n  ")
    );
}

#[test]
fn every_instrument_s_variants_install_the_library_s_own_patch() {
    // ⛔⛔ **No fork, held across the roster.** Each of the 1,648 instruments
    // in three variants that each change something different — the patch
    // `registry::build` installs for the variant's id is the one
    // `PresetId::build` makes, compared as data, every field. ⚠ No engine is
    // built: a patch is microseconds, a primed `Wavelyne Modelled Synth` is over a second.
    let mut wrong = Vec::new();
    for row in secretarium::catalogue() {
        for (genre, variation, articulation, tone) in [(1, 7, 0, 0), (0, 0, 3, 0), (9, 23, 13, 9)] {
            let variant = Variant {
                instrument: row.id.as_str(),
                genre,
                variation,
                articulation,
                tone,
            };
            let id = variant.id();
            let Some(found) = secretarium::find(&id) else {
                wrong.push(format!("{id}: not found"));
                continue;
            };
            let ours = serde_json::to_string(&secretarium::patch_for(found));
            let theirs = serde_json::to_string(&variant.library_patch());
            match (ours, theirs) {
                (Ok(ours), Ok(theirs)) if ours == theirs => {}
                (Ok(_), Ok(_)) => wrong.push(format!("{id}: another patch")),
                _ => wrong.push(format!("{id}: a patch did not serialise")),
            }
            // ⛔ **The row names the engine its patch plays on** — the Engine
            // selector a device is seeded with is read from it
            // (`wavelyne_app::panel::defaults_of`), and a selector that
            // disagrees with the patch un-pins it: a Pizzicato cello would play
            // the bowed engine's default sound.
            if found.engine != variant.library_patch().engine {
                wrong.push(format!(
                    "{id}: the row says {:?} and the patch plays {:?}",
                    found.engine,
                    variant.library_patch().engine
                ));
            }
        }
        if wrong.len() > 12 {
            break;
        }
    }
    assert!(
        wrong.is_empty(),
        "⛔ a variant does not install the library's patch:\n  {}",
        wrong.join("\n  ")
    );
}

#[test]
fn a_pizzicato_is_built_on_the_engine_it_plays_on() {
    // ⛔ The one articulation that changes the engine (`articulation::apply`):
    // the device opens with its Engine selector on String, so the saved
    // controls a track hands back do not un-pin it.
    let pizzicato = Variant::of("factory.cello", 0, 0, 6, 0);
    let device = build(&pizzicato.id());
    let selector = device
        .spec()
        .params
        .iter()
        .position(|param| param.id == "engine")
        .unwrap_or_else(|| panic!("⛔ Wavelyne Modelled Synth has no engine selector"));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = device.param(selector) as usize;
    assert_eq!(
        device.spec().params[selector].choices.get(at).copied(),
        Some(EngineKind::String.name()),
        "⛔ a Pizzicato cello opened on another engine"
    );
    let found = secretarium::find(&pizzicato.id())
        .unwrap_or_else(|| panic!("⛔ {} does not resolve", pizzicato.id()));
    assert_eq!(found.engine, EngineKind::String);
    assert!(
        !found.pitch_mod,
        "⛔ the String engine has no pitch to modulate, and the row says it has"
    );
}
