//! The Drum Map (PRD FR-152; roadmap TASK-204): which kit piece each row of a drum part's
//! MIDI notes plays — the owner's *"the end user setup which rows of the actual MIDI patterns
//! do what for drums"*.
//!
//! - **Generated drums need no setup.** The generator's lanes are General MIDI notes, and
//!   General MIDI notes map straight to the kit's pieces ([`gm`]).
//! - **An imported part** keeps its notes as they came and plays them through the project's
//!   map: a [`Preset`] (General MIDI by default, or Handscore's reading of a DAW's or a drum
//!   library's default layout), with any row changed by the producer ([`DrumMap::rows`]).
//! - **The rules for the sounds a kit lacks:** a clap is a [`KitPiece::Rimshot`] alone, and a
//!   layer of the snare beside one (the planner's, `sticking::kit`); an 808's sub notes are the
//!   bassline's ([`Target::Bassline`]), never the kit's; a tambourine, a shaker, claves, hand
//!   percussion and the generator's effects are heard but *not on the kit*
//!   ([`Target::NotOnKit`]).
//! - **Each piece reaches a pad** and each pad is a piece ([`pad_of`], [`piece_of_pad`]): what
//!   the kit plays has a pad in either layout (FR-138). (The switch between the drum machine and
//!   the kit, FR-153, needs no map: both play the part's own notes.)
//!
//! ⛔ A preset is Handscore's reading of a product's default layout, a starting point the
//! producer edits row by row — never a claim to match that product exactly.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::PlayedNote;
use crate::padmap::Layout;

/// A piece of the drum kit (the setup table of PRD § The Drum Kit), a technique of its own
/// where a drummer plays one piece two ways (the snare's cross-stick and rimshot, the ride's
/// bell, the hats closed, open and pedalled).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum KitPiece {
    Kick,
    Snare,
    CrossStick,
    Rimshot,
    HatClosed,
    HatOpen,
    HatPedal,
    /// The rack toms over the kick (10″, 12″) and the floor toms (14″, 16″), high to low.
    Tom1,
    Tom2,
    Tom3,
    Tom4,
    CrashLeft,
    CrashRight,
    Ride,
    RideBell,
    China,
    Splash,
    Cowbell,
}

impl KitPiece {
    /// Every piece, in the Drum Map editor's order.
    pub const ALL: [Self; 18] = [
        Self::Kick,
        Self::Snare,
        Self::CrossStick,
        Self::Rimshot,
        Self::HatClosed,
        Self::HatOpen,
        Self::HatPedal,
        Self::Tom1,
        Self::Tom2,
        Self::Tom3,
        Self::Tom4,
        Self::CrashLeft,
        Self::CrashRight,
        Self::Ride,
        Self::RideBell,
        Self::China,
        Self::Splash,
        Self::Cowbell,
    ];
}

/// What a note row plays.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "piece", rename_all = "camelCase")]
pub enum Target {
    /// A piece of the kit: the drummer plays it.
    Piece(KitPiece),
    /// Heard, never played by the drummer: listed as *not played on the kit*.
    NotOnKit,
    /// An 808's sub notes: the bassline's, never the kit's.
    Bassline,
}

/// Each piece's canonical General MIDI note: what the kit plays for it.
pub const fn note_of(piece: KitPiece) -> u8 {
    match piece {
        KitPiece::Kick => 36,
        KitPiece::Snare => 38,
        KitPiece::CrossStick => 37,
        KitPiece::Rimshot => 40,
        KitPiece::HatClosed => 42,
        KitPiece::HatOpen => 46,
        KitPiece::HatPedal => 44,
        KitPiece::Tom1 => 50,
        KitPiece::Tom2 => 48,
        KitPiece::Tom3 => 45,
        KitPiece::Tom4 => 41,
        KitPiece::CrashLeft => 49,
        KitPiece::CrashRight => 57,
        KitPiece::Ride => 51,
        KitPiece::RideBell => 53,
        KitPiece::China => 52,
        KitPiece::Splash => 55,
        KitPiece::Cowbell => 56,
    }
}

/// General MIDI's reading of a drum note: the default, and how generated drums are played.
/// Six toms fold onto the kit's four; every note that is not a kit piece's — the tambourine,
/// the shaker, claves, hand percussion, the effects at 27–33 — is not on the kit.
pub const fn gm(note: u8) -> Target {
    use KitPiece as P;
    let piece = match note {
        35 | 36 => P::Kick,
        37 => P::CrossStick,
        // 34: the generator's ghost snare (GM leaves 34 unassigned).
        34 | 38 => P::Snare,
        // 39: the clap — a rimshot alone, a layer of the snare beside one.
        39 | 40 => P::Rimshot,
        42 => P::HatClosed,
        44 => P::HatPedal,
        46 => P::HatOpen,
        50 => P::Tom1,
        47 | 48 => P::Tom2,
        43 | 45 => P::Tom3,
        41 => P::Tom4,
        49 => P::CrashLeft,
        57 => P::CrashRight,
        51 | 59 => P::Ride,
        53 => P::RideBell,
        52 => P::China,
        55 => P::Splash,
        56 => P::Cowbell,
        _ => return Target::NotOnKit,
    };
    Target::Piece(piece)
}

/// The layouts an imported part can be read by: General MIDI, or Handscore's reading of a
/// DAW's or a drum library's default drum layout.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    #[default]
    GeneralMidi,
    AbletonDrumRack,
    FlStudioFpc,
    LogicDrummer,
    /// EZdrummer and Superior Drummer.
    Toontrack,
    AddictiveDrums,
}

/// What `note` plays under `preset`.
///
/// ⚠ Each preset starts from General MIDI and changes only the rows Handscore is confident
/// of; it is a starting point the producer edits, row by row (FR-152), never a claim to match
/// the product exactly:
/// - **Ableton's Drum Rack** and **FL Studio's FPC**: their pads start at note 36 and their
///   default kits name General MIDI's notes — read as General MIDI.
/// - **Logic's Drummer** (Drum Kit Designer) is General MIDI compatible; its own articulations
///   outside General MIDI's rows are not read (they come up *not on the kit*, for the producer
///   to assign).
/// - **Addictive Drums**: likewise its General MIDI rows; its own articulations are not read.
/// - **Toontrack's EZdrummer and Superior Drummer**: the hi-hat's edge articulations below the
///   kick — 21 the pedal's splash, 22 closed, 23–26 open by stages — and the toms counted down
///   from 48 (48 the first rack tom, 47 the second, 45 the third onto the first floor tom, 43
///   and 41 the floor toms onto the kit's last); 59, the ride's edge, is General MIDI's ride.
pub const fn preset_target(preset: Preset, note: u8) -> Target {
    match preset {
        Preset::GeneralMidi
        | Preset::AbletonDrumRack
        | Preset::FlStudioFpc
        | Preset::LogicDrummer
        | Preset::AddictiveDrums => gm(note),
        Preset::Toontrack => match note {
            21 => Target::Piece(KitPiece::HatPedal),
            22 => Target::Piece(KitPiece::HatClosed),
            23..=26 => Target::Piece(KitPiece::HatOpen),
            48 => Target::Piece(KitPiece::Tom1),
            47 => Target::Piece(KitPiece::Tom2),
            45 => Target::Piece(KitPiece::Tom3),
            41 | 43 => Target::Piece(KitPiece::Tom4),
            _ => gm(note),
        },
    }
}

/// A project's Drum Map: its preset, and the rows the producer changed (a row overrides the
/// preset). Saved with the project; a map can be kept as a user preset on this machine.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DrumMap {
    pub preset: Preset,
    pub rows: BTreeMap<u8, Target>,
}

impl DrumMap {
    /// What `note` plays: its row, else the preset's reading.
    pub fn target(&self, note: u8) -> Target {
        self.rows
            .get(&note)
            .copied()
            .unwrap_or_else(|| preset_target(self.preset, note))
    }

    /// The note `note`'s hits sound on: its piece's canonical note ([`note_of`]), or `note`
    /// itself when it is not on the kit or the bassline's.
    pub fn plays(&self, note: u8) -> u8 {
        match self.target(note) {
            Target::Piece(piece) => note_of(piece),
            Target::NotOnKit | Target::Bassline => note,
        }
    }

    /// `raw` (an imported part's notes, as they came) as the kit plays them: each note of a
    /// piece renamed to its piece's canonical note ([`note_of`]), the notes not on the kit and
    /// the bassline's kept as they came; sorted by `(start_tick, pitch)`, their ids kept. Two
    /// rows on one piece struck at one moment are one hit, the louder (a piece is struck once
    /// at a time).
    pub fn apply(&self, raw: &[PlayedNote]) -> Vec<PlayedNote> {
        let mut out: Vec<PlayedNote> = raw
            .iter()
            .map(|n| PlayedNote {
                pitch: self.plays(n.pitch),
                ..n.clone()
            })
            .collect();
        out.sort_by_key(|n| (n.start_tick, n.pitch, std::cmp::Reverse(n.vel), n.id));
        out.dedup_by_key(|n| (n.start_tick, n.pitch));
        out
    }

    /// The editor's rows: every note `raw` holds, how many hits it has, and what it plays —
    /// by note, low to high.
    pub fn rows_found(&self, raw: &[PlayedNote]) -> Vec<(u8, u32, Target)> {
        let mut counts: BTreeMap<u8, u32> = BTreeMap::new();
        for n in raw {
            *counts.entry(n.pitch).or_default() += 1;
        }
        counts
            .into_iter()
            .map(|(note, count)| (note, count, self.target(note)))
            .collect()
    }
}

/// The pad that plays `piece` in `layout`: the pad of the piece's own note, or the pad its
/// fold reaches ([`Layout::fold`]); of a mirrored pair, the first. Every piece reaches a pad in
/// both layouts.
pub fn pad_of(piece: KitPiece, layout: Layout) -> usize {
    layout.pads_of(note_of(piece)).first().copied().unwrap_or(0)
}

/// The piece a pad plays in `layout`: its note's under General MIDI (the clap's pad the
/// rimshot's). Every pad of both layouts is a piece's; a pad past the sixteenth, the snare.
pub fn piece_of_pad(pad: usize, layout: Layout) -> KitPiece {
    match layout.notes().get(pad).map(|&note| gm(note)) {
        Some(Target::Piece(piece)) => piece,
        _ => KitPiece::Snare,
    }
}
