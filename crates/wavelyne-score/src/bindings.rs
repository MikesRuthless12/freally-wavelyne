//! ⛔ **The score's TypeScript, in one file: `src/bindings/score.ts`.**
//!
//! Every type of this crate that crosses to the page, with every type of MIDI
//! Master's engine and library it reaches (`Song`, `Pattern`, `Scale`, …),
//! declared once each, sorted by name, in one module with no imports.
//!
//! ▶ **Why not `#[ts(export)]` per type, as the rest of the workspace does.**
//! Handscore exported this crate's types into one file (`ipc-types.ts`), and
//! the engine's own types export to `../../src/lib/ipc-types.ts` from their
//! side — a path written for that layout. Exported per type from here, ts-rs
//! would write the engine's declarations to `crates/src/lib/ipc-types.ts`,
//! outside `src/bindings/`, and every score binding would import from that
//! stray file. So the export attributes were taken off the 131 types (Phase M1,
//! TASK-315) and this test writes the one file instead, from the same derives:
//! `T::decl()` and `T::docs()` are what ts-rs itself writes.
//!
//! ⚠ **The `bindings` gate runs it**: its name holds `export_bindings`, the
//! filter `scripts/check-bindings.mjs` runs `cargo test` with, and the gate's
//! snapshot-and-compare holds `score.ts` like every other binding. Its
//! source-level name scan does not see these types (they carry no `export`):
//! they live in a module of their own, so a `Clip` here and `Clip.ts` beside it
//! never write one file. This test fails instead if two Rust types reach one
//! TypeScript name inside `score.ts`.
//!
//! ⚠ **A new type for the page goes in [`ROOTS`]**, or it is not written.

use std::any::TypeId;
use std::collections::BTreeMap;

use ts_rs::{TypeVisitor, TS};

/// Each declaration by its TypeScript name: the Rust type that wrote it, and the
/// text.
struct Collect {
    seen: BTreeMap<String, (TypeId, &'static str, String)>,
    clash: Vec<String>,
}

impl TypeVisitor for Collect {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // A primitive, a std container or a type with no declaration of its own.
        if T::output_path().is_none() {
            return;
        }
        let name = T::ident();
        let id = TypeId::of::<T>();
        if let Some((was, rust, _)) = self.seen.get(&name) {
            if *was != id {
                self.clash.push(format!(
                    "{name}: both {rust} and {}",
                    std::any::type_name::<T>()
                ));
            }
            return;
        }
        let mut text = T::docs().unwrap_or_default();
        text.push_str("export ");
        text.push_str(&T::decl());
        self.seen
            .insert(name, (id, std::any::type_name::<T>(), text));
        T::visit_dependencies(self);
    }
}

/// Every type the page reads, as Handscore exported them.
macro_rules! roots {
    ($($t:ty),* $(,)?) => {
        fn visit_roots(v: &mut Collect) {
            $(v.visit::<$t>();)*
        }
        /// How many there are, so a type dropped from the list is seen.
        const ROOTS: usize = [$(stringify!($t)),*].len();
    };
}

roots![
    crate::drum_takes::DrumTake,
    crate::drum_takes::DrumTakes,
    crate::drummap::KitPiece,
    crate::drummap::Target,
    crate::drummap::Preset,
    crate::drummap::DrumMap,
    crate::drums::edit::StepHit,
    crate::drums::edit::StepRef,
    crate::drums::edit::DrumEdit,
    crate::drums::kit::DrumsBy,
    crate::drums::kit::SampleRef,
    crate::drums::kit::SampleEdits,
    crate::drums::kit::Layer,
    crate::drums::kit::LayerMode,
    crate::drums::kit::Envelope,
    crate::drums::kit::FilterKind,
    crate::drums::kit::Filter,
    crate::drums::kit::PadSound,
    crate::drums::kit::Character,
    crate::drums::kit::DrumMachine,
    crate::drums::kit::Mics,
    crate::drums::kit::KitSettings,
    crate::edit::NewNote,
    crate::edit::Edit,
    crate::envelope::Bend,
    crate::envelope::EnvPoint,
    crate::envelope::LoopMode,
    crate::envelope::EnvShape,
    crate::envelope::Trigger,
    crate::envelope::Envelope,
    crate::envelope::PartEnvelopes,
    crate::follow::feedback::Issue,
    crate::follow::feedback::Summary,
    crate::follow::feedback::Drift,
    crate::follow::feedback::Next,
    crate::grade::CheckId,
    crate::grade::Group,
    crate::grade::Outcome,
    crate::grade::Missing,
    crate::grade::Check,
    crate::grade::Letter,
    crate::grade::Grade,
    crate::lessons::day::Tool,
    crate::lessons::day::Hands,
    crate::lessons::day::Click,
    crate::lessons::progress::Progress,
    crate::lessons::progress::CourseProgress,
    crate::lessons::progress::Clocks,
    crate::lessons::progress::Place,
    crate::lessons::progress::ReadAloud,
    crate::lessons::work::Found,
    crate::listen::ListenKind,
    crate::listen::tuner::Strings,
    crate::listen::tuner::OpenString,
    crate::lyrics::craft::Line,
    crate::lyrics::craft::Rhyme,
    crate::lyrics::craft::Stock,
    crate::lyrics::craft::Person,
    crate::lyrics::craft::Prosody,
    crate::lyrics::craft::FlowBar,
    crate::lyrics::Placed,
    crate::lyrics::LineStatus,
    crate::lyrics::LineFit,
    crate::lyrics::BrokenWord,
    crate::lyrics::Fit,
    crate::matching::MatchReport,
    crate::matching::PartMatch,
    crate::model::PartKind,
    crate::model::PlayedNote,
    crate::model::Part,
    crate::model::StripSound,
    crate::model::StripCompressor,
    crate::model::Origin,
    crate::model::Voicing,
    crate::model::Arrangement,
    crate::model::Drums,
    crate::model::Lyrics,
    crate::model::Hand,
    crate::model::FingerEvent,
    crate::model::PadEvent,
    crate::model::PadFingers,
    crate::model::HandAnchor,
    crate::model::FretEvent,
    crate::model::StrokeEvent,
    crate::model::HandPlan,
    crate::model::OctaveShift,
    crate::model::TouchEvent,
    crate::model::MalletModel,
    crate::model::BrassModel,
    crate::model::WindModel,
    crate::model::ReedModel,
    crate::model::HandDrumModel,
    crate::model::SmallPercussion,
    crate::model::StrungModel,
    crate::model::PianoModel,
    crate::model::InstrumentId,
    crate::model::PartAssignment,
    crate::model::FretWire,
    crate::model::FrettedSpec,
    crate::model::InstrumentSpec,
    crate::model::View,
    crate::model::UpdateNotice,
    crate::model::StyleRef,
    crate::model::ChordMark,
    crate::model::Recipe,
    crate::model::Generation,
    crate::model::Overrides,
    crate::model::PersistedArrangement,
    crate::model::Session,
    crate::model::ImportMix,
    crate::model::PluginFormat,
    crate::model::PluginRef,
    crate::model::InstrumentSlot,
    crate::model::Credits,
    crate::model::SampleCredit,
    crate::padmap::Layout,
    crate::song::SongDoc,
    crate::song::craft::Measure,
    crate::song::edit::Clip,
    crate::song::edit::Copied,
    crate::song::edit::SongEdit,
    crate::song::nashville::ChartChord,
    crate::song::nashville::ChartBar,
    crate::song::nashville::ChartSection,
    crate::song::nashville::Chart,
    crate::song::versions::Version,
    crate::song::versions::WordsChange,
    crate::song::versions::Named,
    crate::song::versions::SectionChange,
    crate::song::versions::Diff,
    crate::sticking::kit::Limb,
    crate::sticking::kit::Stroke,
    crate::sticking::kit::Level,
    crate::sticking::kit::Technique,
    crate::sticking::kit::Implement,
    crate::sticking::kit::KitStyle,
    crate::sticking::kit::KitEvent,
    crate::sticking::kit::HatMove,
    crate::sticking::kit::KitOptions,
    crate::sticking::kit::KitPlan,
];

/// The file, as `cargo test export_bindings` writes it.
fn score_ts() -> String {
    let mut all = Collect {
        seen: BTreeMap::new(),
        clash: Vec::new(),
    };
    visit_roots(&mut all);
    assert!(
        all.clash.is_empty(),
        "two Rust types reach one TypeScript name in score.ts — give one a \
         `#[ts(rename = \"...\")]`:\n{}",
        all.clash.join("\n")
    );
    let mut out = String::from(
        "// This file was generated by [ts-rs](https://github.com/Aleph-Alpha/ts-rs). \
         Do not edit this file manually.\n\
         // Written by `wavelyne_score`'s `export_bindings_score` test (`crates/wavelyne-score/src/bindings.rs`).\n",
    );
    for (_, _, text) in all.seen.values() {
        out.push('\n');
        out.push_str(text);
        out.push('\n');
    }
    out
}

#[test]
fn export_bindings_score() {
    assert_eq!(
        ROOTS, 140,
        "Handscore's 132, less `Edition` (no sales code came), and Phase M14.2's `OctaveShift`, `TouchEvent`, `MalletModel`, `BrassModel`, `WindModel`, `ReedModel`, `HandDrumModel`, `SmallPercussion` and `StrungModel`"
    );
    // ⛔ Where ts-rs writes every other crate's bindings: `../../../src/bindings/` from
    // `TS_RS_EXPORT_DIR`, which `scripts/check-bindings.mjs` points at a stage of its own, so a
    // run that fails or is killed leaves the tree's `src/bindings` as it was. Unset (a plain
    // `cargo test`), the tree's own.
    let path = std::env::var_os("TS_RS_EXPORT_DIR").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/bindings/score.ts"),
        |base| std::path::PathBuf::from(base).join("../../../src/bindings/score.ts"),
    );
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).expect("src/bindings/ is there");
    }
    std::fs::write(&path, score_ts()).expect("src/bindings/score.ts is written");
}
