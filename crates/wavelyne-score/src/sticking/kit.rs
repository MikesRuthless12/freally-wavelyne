//! The kit's sticking planner (PRD FR-149; roadmap TASK-203): every hit of the Drums part given
//! its kit piece, its limb, its technique and its stroke, and the hi-hat pedal its moves — the
//! same every time.
//!
//! - **Pieces.** The part's notes come here as the kit plays them (after the project's Drum
//!   Map, [`crate::drummap::DrumMap::apply`]); a hit's piece is its note's under General MIDI
//!   ([`gm`]). A hit not on the kit — or the bassline's — is listed, never played.
//! - **Strokes, not notes.** The notes one limb strikes together are one stroke: the kick and
//!   its sub-kick; the snare and a clap, a rimshot or a cross-stick beside it — the snare's
//!   stroke, the others its layers ([`KitEvent::layered`]); the closed hat and the open (the
//!   open); the ride and its bell (the bell). A clap alone is a rimshot.
//! - **Feet.** The kick is the right foot's, the hi-hat pedal the left's (a [`Technique::Chick`],
//!   or a [`Technique::FootSplash`] when accented); a kick is heel-up at [`HEEL_UP_VEL`] and over
//!   or in a style that drives ([`KitStyle::Driving`]), heel-down otherwise. A **double pedal**
//!   only where two kicks come closer than one foot can play ([`DOUBLE_PEDAL_MS`]): the left foot
//!   takes the kick the right cannot, so a run of fast kicks goes right, left, right, left — and
//!   while it does, the hats stay as they were.
//! - **The hats.** The left foot holds them closed while closed hats play, lifts them in the
//!   [`HAT_MOVE_MS`] before an open hat, closes them again onto the next closed or pedalled hit,
//!   and for a chick lifts by [`CHICK_LIFT`] and presses ([`HatMove`]).
//! - **Hands — the groove.** Crossed by default: the right hand on the hats and the ride, the
//!   left on the snare; open-handed ([`KitOptions::open_handed`]), the left hand on the hats and
//!   the right on the snare (the left again when the ride keeps time). Toms, cymbals and the
//!   cowbell are the leading hand's. Two strokes at once: the snare hand under the crossed
//!   right on the hats, else the right hand on the piece further right — never two in one hand.
//! - **Hands — a fill.** Where the hats and the ride fall silent for more than a beat, the snare
//!   and the toms in a run faster than the beat are played **hand to hand, the leading hand on
//!   the beat**: on the run's grid ([`GRIDS`]), the leading hand on the beat and every other
//!   step after it. A run whose accents are the paradiddle's is played as one ([`PARADIDDLE`]).
//! - **Doubles.** ⛔ A hand never strikes within [`HAND_MIN_MS`] of its last stroke, a foot
//!   within [`FOOT_MIN_MS`]: where the hand a stroke wants is still within its limit, the other
//!   hand plays it — the hand that just played plays again, a double. A hit no free limb can take
//!   is unplayable; none are in Playable voicing (FR-119), whose limits are the same.
//! - **Heights and strokes.** A ghost note ([`GHOST_VEL`]) rises [`GHOST_CM`], a normal stroke
//!   [`NORMAL_CM`], an accent ([`ACCENT_VEL`]) [`ACCENT_CM`] — each event carries its
//!   [`Level`]; each stroke is full, down, tap or up by the height the limb's next stroke needs
//!   ([`Stroke`]).
//! - **Implements.** Sticks, rods or brushes as chosen, else by the style: brushes for jazz and
//!   the ballads that call for them, rods for soft acoustic styles, sticks otherwise. With
//!   brushes the left hand's snare strokes sweep in time and every other stroke taps.
//! - **A lesson's sticking** ([`plan_given`]) is kept wherever its limb can play.
//! - **Left-handed:** the mirror — every limb its other side's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::drummap::{gm, KitPiece, Target};
use crate::drums::{FOOT_MIN_MS, HAND_MIN_MS};
use crate::model::{ms_per_tick, PlayedNote, PPQ};

/// Below this velocity a stroke is a ghost note.
pub const GHOST_VEL: u8 = 50;
/// From this velocity on a stroke is an accent.
pub const ACCENT_VEL: u8 = 110;
/// How high the stick rises for a ghost note (cm): a tap off the head.
pub const GHOST_CM: f32 = 3.0;
/// … for a normal stroke (cm).
pub const NORMAL_CM: f32 = 15.0;
/// … for an accent (cm): the full height of the wrist and forearm.
pub const ACCENT_CM: f32 = 30.0;
/// From this velocity on a kick is played heel-up: the leg's weight for a loud one. Above a
/// plain hit (a lesson's is 96, a generated one rarely more), so only an accented kick lifts
/// the heel outside a driving style.
pub const HEEL_UP_VEL: u8 = 105;
/// Kicks closer than this (ms) call for the double pedal: closer than one foot can play them
/// ([`FOOT_MIN_MS`], the drums' Playable limit).
pub const DOUBLE_PEDAL_MS: f64 = FOOT_MIN_MS;
/// How long the left foot takes to lift the hats open or press them closed (ms).
pub const HAT_MOVE_MS: f64 = 60.0;
/// How far a chick lifts the pedal before pressing it (0 closed … 1 fully open).
pub const CHICK_LIFT: f32 = 0.5;
/// The beat a fill's run is faster than, and the silence of the hats and the ride (longer
/// than it) that makes a fill: a quarter note.
pub const BEAT_TICKS: u32 = PPQ;
/// The grids a run is read on, in steps a beat, coarsest first: eighths, triplets, sixteenths,
/// sextuplets, thirty-seconds and finer. A run takes the coarsest that holds all its hits.
pub const GRIDS: [u32; 7] = [2, 3, 4, 6, 8, 12, 16];
/// The paradiddle, RLRR LRLL, for the leading (right) hand — accented on each group's first.
pub const PARADIDDLE: [Limb; 8] = [
    Limb::RightHand,
    Limb::LeftHand,
    Limb::RightHand,
    Limb::RightHand,
    Limb::LeftHand,
    Limb::RightHand,
    Limb::LeftHand,
    Limb::LeftHand,
];

/// A drummer's limb.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Limb {
    RightHand,
    LeftHand,
    RightFoot,
    LeftFoot,
}

/// A stroke by the height it starts from and the height it leaves the stick at — the next
/// stroke's (the stick left low before a tap, raised before an accent).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Stroke {
    /// From its height back to it.
    Full,
    /// From high, stopped low for the next.
    Down,
    /// Low to low: a ghost note among ghost notes.
    Tap,
    /// From low, lifted for the next.
    Up,
}

/// A stroke's dynamic, by its velocity: a ghost note, a normal stroke or an accent — what its
/// height is, and what the sheet marks.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// Under [`GHOST_VEL`].
    Ghost,
    Normal,
    /// From [`ACCENT_VEL`] on.
    Accent,
}

impl Level {
    /// A stroke's at `vel`.
    pub const fn of(vel: u8) -> Self {
        if vel < GHOST_VEL {
            Self::Ghost
        } else if vel < ACCENT_VEL {
            Self::Normal
        } else {
            Self::Accent
        }
    }

    /// How high the stick (or the foot) rises for it (cm).
    pub const fn height_cm(self) -> f32 {
        match self {
            Self::Ghost => GHOST_CM,
            Self::Normal => NORMAL_CM,
            Self::Accent => ACCENT_CM,
        }
    }
}

/// How a piece is struck.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Technique {
    /// A drum's head (the snare, a tom), or the cowbell.
    Normal,
    /// The rim and the head together.
    Rimshot,
    /// The stick laid across the rim, its shoulder striking.
    CrossStick,
    /// The ride's bell.
    Bell,
    /// A crash's, the china's or the splash's edge, or the open hats'.
    Edge,
    /// The ride's or the closed hats' bow, the stick's tip.
    Bow,
    /// A brush's tap.
    BrushTap,
    /// A brush swept across the snare in time.
    BrushSweep,
    /// The hi-hat pedal pressed, the cymbals closing.
    Chick,
    /// The hi-hat pedal pressed and lifted at once, the cymbals left ringing.
    FootSplash,
    /// The kick with the heel raised, the leg's weight.
    HeelUp,
    /// The kick with the heel on the footboard, the ankle's.
    HeelDown,
}

/// What the hands hold.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Implement {
    #[default]
    Sticks,
    Rods,
    Brushes,
}

/// What a style asks of the drummer.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum KitStyle {
    #[default]
    Standard,
    /// A style that drives (rock, metal, punk): every kick heel-up.
    Driving,
    /// A soft acoustic style: rods.
    Soft,
    /// Jazz, and the ballads that call for brushes: brushes.
    Jazz,
}

/// One stroke of the plan: the hit's note (its main one where notes are layered), its piece,
/// the limb that strikes it and how.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KitEvent {
    pub note_id: u32,
    pub start_tick: u32,
    /// The note as it came.
    pub pitch: u8,
    /// The stroke's: its loudest note's.
    pub vel: u8,
    pub piece: KitPiece,
    pub limb: Limb,
    pub stroke: Stroke,
    pub technique: Technique,
    /// Its dynamic, by `vel`.
    pub level: Level,
    /// How high the stick (or the foot) rises for this stroke (cm): its level's.
    pub height_cm: f32,
    /// The notes sounding with this stroke as its layers (a clap on the snare, a sub-kick).
    pub layered: Vec<u32>,
}

/// Where the hi-hat pedal is: `open` at `tick`, 0 closed … 1 fully open. Between two moves the
/// pedal goes in a straight line; before the first it is at the first's, after the last at the
/// last's.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HatMove {
    pub tick: u32,
    pub open: f32,
}

/// How the drummer plays.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct KitOptions {
    /// The kit and the limbs mirrored.
    pub left_handed: bool,
    /// The leading hand stays on its side: the other hand on the hats.
    pub open_handed: bool,
    /// `None`: by the style.
    pub implement: Option<Implement>,
    pub style: KitStyle,
}

/// The plan for the Drums part on the kit: its events (sorted by start, then right hand, left
/// hand, right foot, left foot), the hi-hat pedal's moves, what the hands hold, whether the kick
/// needs a double pedal, the hits not on the kit, and the hits no free limb could take.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KitPlan {
    pub events: Vec<KitEvent>,
    pub hats: Vec<HatMove>,
    pub implement: Implement,
    pub double_pedal: bool,
    pub not_on_kit: Vec<u32>,
    pub unplayable: Vec<u32>,
}

/// What one limb strikes as one stroke.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Kick,
    Pedal,
    Snare,
    Hats,
    Ride,
    Own(KitPiece),
}

const fn group(piece: KitPiece) -> Group {
    match piece {
        KitPiece::Kick => Group::Kick,
        KitPiece::HatPedal => Group::Pedal,
        KitPiece::Snare | KitPiece::Rimshot | KitPiece::CrossStick => Group::Snare,
        KitPiece::HatClosed | KitPiece::HatOpen => Group::Hats,
        KitPiece::Ride | KitPiece::RideBell => Group::Ride,
        other => Group::Own(other),
    }
}

/// Which of a group's pieces the stroke is (lower first): the snare's head before its rim, the
/// open hat before the closed, the ride's bell before its bow.
const fn lead_rank(piece: KitPiece) -> u8 {
    match piece {
        KitPiece::Rimshot | KitPiece::HatClosed | KitPiece::Ride => 1,
        KitPiece::CrossStick => 2,
        _ => 0,
    }
}

/// How soon a hand stroke is given up when there are more than two (lower is kept first):
/// Playable voicing's order — the backbeat, the crashes, the hats, the ride, the toms.
const fn rank(group: Group) -> u8 {
    match group {
        Group::Kick | Group::Pedal | Group::Snare => 0,
        Group::Own(
            KitPiece::CrashLeft | KitPiece::CrashRight | KitPiece::China | KitPiece::Splash,
        ) => 1,
        Group::Hats => 2,
        Group::Ride => 3,
        Group::Own(KitPiece::Tom1) => 4,
        Group::Own(KitPiece::Tom2) => 5,
        Group::Own(KitPiece::Tom3) => 6,
        Group::Own(KitPiece::Tom4) => 7,
        Group::Own(_) => 8,
    }
}

/// Where across a right-handed kit a piece stands, counted from the left (the setup table's
/// order of `x`): which of two strokes at once is further right.
const fn across(piece: KitPiece) -> u8 {
    match piece {
        KitPiece::HatClosed | KitPiece::HatOpen | KitPiece::HatPedal => 0,
        KitPiece::CrashLeft => 1,
        KitPiece::Splash => 2,
        KitPiece::Tom1 => 3,
        KitPiece::Snare | KitPiece::Rimshot | KitPiece::CrossStick => 4,
        KitPiece::Cowbell => 5,
        KitPiece::Kick => 6,
        KitPiece::Tom2 => 7,
        KitPiece::CrashRight => 8,
        KitPiece::Tom3 => 9,
        KitPiece::Tom4 => 10,
        KitPiece::Ride | KitPiece::RideBell => 11,
        KitPiece::China => 12,
    }
}

const fn is_drum(group: Group) -> bool {
    matches!(
        group,
        Group::Snare
            | Group::Own(KitPiece::Tom1 | KitPiece::Tom2 | KitPiece::Tom3 | KitPiece::Tom4)
    )
}

const fn is_foot(group: Group) -> bool {
    matches!(group, Group::Kick | Group::Pedal)
}

/// Whether `note` is a foot's under General MIDI: the kick's, or the hi-hat pedal's.
pub const fn is_foot_note(note: u8) -> bool {
    matches!(gm(note), Target::Piece(KitPiece::Kick | KitPiece::HatPedal))
}

const fn other(limb: Limb) -> Limb {
    match limb {
        Limb::RightHand => Limb::LeftHand,
        Limb::LeftHand => Limb::RightHand,
        Limb::RightFoot => Limb::LeftFoot,
        Limb::LeftFoot => Limb::RightFoot,
    }
}

const fn slot(limb: Limb) -> usize {
    match limb {
        Limb::RightHand => 0,
        Limb::LeftHand => 1,
        Limb::RightFoot => 2,
        Limb::LeftFoot => 3,
    }
}

/// The stroke from a level's height to the next's.
fn stroke(now: Level, next: Level) -> Stroke {
    if next > now {
        Stroke::Up
    } else if next < now {
        Stroke::Down
    } else if now == Level::Ghost {
        Stroke::Tap
    } else {
        Stroke::Full
    }
}

/// A stroke being planned: one limb's strike at one moment, and the notes it sounds.
struct Hit<'a> {
    tick: u32,
    group: Group,
    piece: KitPiece,
    note: &'a PlayedNote,
    layered: Vec<u32>,
    vel: u8,
}

/// The plan for `notes` (the Drums part as the kit plays it) at `bpm`, played as `options` say.
pub fn plan<'a>(
    notes: impl IntoIterator<Item = &'a PlayedNote>,
    bpm: f32,
    options: &KitOptions,
) -> KitPlan {
    plan_given(notes, bpm, options, &BTreeMap::new())
}

/// As [`plan`], with a lesson's limb for some hits by note id — a rudiment's sticking, the
/// feet of a double-pedal exercise — as written for a right-handed drummer (mirrored with the
/// rest for a left-handed one): those are struck so wherever that limb can.
pub fn plan_given<'a>(
    notes: impl IntoIterator<Item = &'a PlayedNote>,
    bpm: f32,
    options: &KitOptions,
    given: &BTreeMap<u32, Limb>,
) -> KitPlan {
    let ms = ms_per_tick(bpm);
    let mut out = KitPlan {
        implement: options.implement.unwrap_or(match options.style {
            KitStyle::Jazz => Implement::Brushes,
            KitStyle::Soft => Implement::Rods,
            KitStyle::Standard | KitStyle::Driving => Implement::Sticks,
        }),
        ..KitPlan::default()
    };
    let moments = moments(notes, &mut out.not_on_kit);
    let runs = runs(&moments);
    let given_of = |hit: &Hit, hands: bool| {
        std::iter::once(hit.note.id)
            .chain(hit.layered.iter().copied())
            .find_map(|id| given.get(&id).copied())
            .filter(|&l| matches!(l, Limb::RightHand | Limb::LeftHand) == hands)
    };
    let lead = Limb::RightHand;
    let hats_hand = if options.open_handed {
        other(lead)
    } else {
        lead
    };
    // When each limb last struck (ms), and whether the ride keeps time now (not the hats).
    let mut last = [f64::NEG_INFINITY; 4];
    let mut riding = false;
    let mut played: Vec<(&Hit, Limb)> = Vec::new();
    for (m, hits) in moments.iter().enumerate() {
        let Some(first) = hits.first() else {
            continue;
        };
        let now = f64::from(first.tick) * ms;
        let free = |last: &[f64; 4], limb: Limb| {
            let limit = if slot(limb) < 2 {
                HAND_MIN_MS
            } else {
                FOOT_MIN_MS
            };
            now - last[slot(limb)] >= limit
        };
        let mut unplayable = |hit: &Hit| {
            out.unplayable.push(hit.note.id);
            out.unplayable.extend(&hit.layered);
        };
        // The feet: the kick the right foot's (the left's on the double pedal), the pedal the
        // left foot's.
        for hit in hits.iter().filter(|h| is_foot(h.group)) {
            let tries = match hit.group {
                Group::Kick => {
                    let first = given_of(hit, false).unwrap_or(Limb::RightFoot);
                    [first, other(first)]
                }
                _ => [Limb::LeftFoot; 2],
            };
            match tries.into_iter().find(|&l| free(&last, l)) {
                Some(limb) => {
                    last[slot(limb)] = now;
                    played.push((hit, limb));
                }
                None => unplayable(hit),
            }
        }
        // The hands: at most two strokes, the first by rank kept.
        let hand_hits: Vec<&Hit> = hits.iter().filter(|h| !is_foot(h.group)).collect();
        let snare_hand = if options.open_handed && !riding {
            lead
        } else {
            other(lead)
        };
        let groove = |hit: &Hit| match hit.group {
            Group::Snare => snare_hand,
            Group::Hats => hats_hand,
            _ => lead,
        };
        let wants: Vec<Limb> = match hand_hits.as_slice() {
            [] => Vec::new(),
            [hit] => vec![given_of(hit, true)
                .or_else(|| runs.get(&m).copied())
                .unwrap_or_else(|| groove(hit))],
            [a, b, ..] => {
                let first = match (given_of(a, true), given_of(b, true)) {
                    (Some(g), _) => g,
                    (None, Some(g)) => other(g),
                    // Crossed: the right hand over the left onto the hats.
                    _ if !options.open_handed
                        && matches!((a.group, b.group), (Group::Snare, Group::Hats)) =>
                    {
                        other(lead)
                    }
                    _ if across(a.piece) >= across(b.piece) => lead,
                    _ => other(lead),
                };
                vec![first, other(first)]
            }
        };
        for (k, &hit) in hand_hits.iter().enumerate() {
            let Some(&want) = wants.get(k) else {
                unplayable(hit);
                continue;
            };
            match [want, other(want)].into_iter().find(|&l| free(&last, l)) {
                Some(limb) => {
                    last[slot(limb)] = now;
                    played.push((hit, limb));
                }
                None => unplayable(hit),
            }
        }
        if hand_hits.iter().any(|h| h.group == Group::Hats) {
            riding = false;
        } else if hand_hits.iter().any(|h| h.group == Group::Ride) {
            riding = true;
        }
    }
    let mut events: Vec<KitEvent> = played
        .into_iter()
        .map(|(hit, limb)| {
            let mut layered = hit.layered.clone();
            layered.sort_unstable();
            let level = Level::of(hit.vel);
            KitEvent {
                note_id: hit.note.id,
                start_tick: hit.tick,
                pitch: hit.note.pitch,
                vel: hit.vel,
                piece: hit.piece,
                limb,
                stroke: Stroke::Full,
                technique: technique(hit.piece, limb, hit.vel, out.implement, options.style),
                level,
                height_cm: level.height_cm(),
                layered,
            }
        })
        .collect();
    events.sort_by_key(|e| (e.start_tick, e.limb));
    out.double_pedal = events
        .iter()
        .any(|e| e.piece == KitPiece::Kick && e.limb == Limb::LeftFoot);
    out.hats = hat_moves(&events, ms);
    // Each stroke by the height the limb's next one needs.
    let mut next = [None::<Level>; 4];
    for e in events.iter_mut().rev() {
        e.stroke = stroke(e.level, next[slot(e.limb)].unwrap_or(e.level));
        next[slot(e.limb)] = Some(e.level);
    }
    if options.left_handed {
        for e in &mut events {
            e.limb = other(e.limb);
        }
        events.sort_by_key(|e| (e.start_tick, e.limb));
    }
    out.events = events;
    out.not_on_kit.sort_unstable();
    out.unplayable.sort_unstable();
    out
}

/// `notes` moment by moment, each moment's strokes by rank; the hits not on the kit listed.
fn moments<'a>(
    notes: impl IntoIterator<Item = &'a PlayedNote>,
    not_on_kit: &mut Vec<u32>,
) -> Vec<Vec<Hit<'a>>> {
    let mut sorted: Vec<&PlayedNote> = notes.into_iter().collect();
    sorted.sort_by_key(|n| (n.start_tick, n.pitch, n.id));
    let mut out: Vec<Vec<Hit>> = Vec::new();
    let mut i = 0;
    while i < sorted.len() {
        let tick = sorted[i].start_tick;
        let mut hits: Vec<Hit> = Vec::new();
        while i < sorted.len() && sorted[i].start_tick == tick {
            let note = sorted[i];
            i += 1;
            let Target::Piece(piece) = gm(note.pitch) else {
                not_on_kit.push(note.id);
                continue;
            };
            let g = group(piece);
            match hits.iter_mut().find(|h| h.group == g) {
                // A group's leading piece is the stroke's; the others are its layers.
                Some(hit) if lead_rank(piece) < lead_rank(hit.piece) => {
                    hit.layered.push(hit.note.id);
                    hit.piece = piece;
                    hit.note = note;
                    hit.vel = hit.vel.max(note.vel);
                }
                Some(hit) => {
                    hit.layered.push(note.id);
                    hit.vel = hit.vel.max(note.vel);
                }
                None => hits.push(Hit {
                    tick,
                    group: g,
                    piece,
                    note,
                    layered: Vec::new(),
                    vel: note.vel,
                }),
            }
        }
        hits.sort_by_key(|h| (rank(h.group), h.group));
        out.push(hits);
    }
    out
}

/// The fills' runs: for each moment of a run, the hand its drum stroke wants — the leading
/// hand on the beat and hand to hand on the run's grid, or the paradiddle's sticking.
fn runs(moments: &[Vec<Hit>]) -> BTreeMap<usize, Limb> {
    let tick = |m: usize| moments[m].first().map_or(0, |h| h.tick);
    let keep: Vec<u32> = (0..moments.len())
        .filter(|&m| {
            moments[m]
                .iter()
                .any(|h| matches!(h.group, Group::Hats | Group::Ride))
        })
        .map(tick)
        .collect();
    // A drum struck while the hats and the ride are silent for more than a beat.
    let fill: Vec<usize> = (0..moments.len())
        .filter(|&m| {
            let t = tick(m);
            moments[m].iter().any(|h| is_drum(h.group))
                && match keep.binary_search(&t) {
                    Ok(_) => false,
                    Err(k) => match (k.checked_sub(1).map(|p| keep[p]), keep.get(k)) {
                        (Some(before), Some(&after)) => after - before > BEAT_TICKS,
                        _ => true,
                    },
                }
        })
        .collect();
    // Two of a fill's drums in one run: faster than the beat, with no time kept between.
    let joined = |a: usize, b: usize| {
        let (a, b) = (tick(a), tick(b));
        b - a < BEAT_TICKS && keep.partition_point(|&k| k < a) == keep.partition_point(|&k| k < b)
    };
    let mut out = BTreeMap::new();
    let mut start = 0;
    while start < fill.len() {
        let mut end = start + 1;
        while end < fill.len() && joined(fill[end - 1], fill[end]) {
            end += 1;
        }
        let run = &fill[start..end];
        if run.len() >= 2 {
            let ticks: Vec<u32> = run.iter().map(|&m| tick(m)).collect();
            let accents: Vec<bool> = run
                .iter()
                .map(|&m| {
                    moments[m]
                        .iter()
                        .filter(|h| is_drum(h.group))
                        .any(|h| h.vel >= ACCENT_VEL)
                })
                .collect();
            for (&m, hand) in run.iter().zip(sticking(&ticks, &accents)) {
                out.insert(m, hand);
            }
        }
        start = end;
    }
    out
}

/// A run's hands: the paradiddle's where its accents are the paradiddle's, else the leading
/// hand on the beat and every other step of the run's grid (hand to hand off the grid).
fn sticking(ticks: &[u32], accents: &[bool]) -> Vec<Limb> {
    let by = |k: u32| {
        if k.is_multiple_of(2) {
            Limb::RightHand
        } else {
            Limb::LeftHand
        }
    };
    let grid = GRIDS
        .into_iter()
        .map(|d| BEAT_TICKS / d)
        .find(|&step| ticks.iter().all(|t| t.is_multiple_of(step)));
    let n = ticks.len();
    let paradiddle = grid.is_some_and(|step| {
        n >= 8 && n.is_multiple_of(4) && ticks.windows(2).all(|w| w[1] - w[0] == step)
    }) && accents
        .iter()
        .enumerate()
        .all(|(i, &accent)| accent == i.is_multiple_of(4));
    (0..n)
        .map(|i| match grid {
            _ if paradiddle => PARADIDDLE[i % 8],
            Some(step) => by(ticks[i] % BEAT_TICKS / step),
            None => by(u32::try_from(i).unwrap_or(0)),
        })
        .collect()
}

/// How `piece` is struck by `limb` (right-handed) at `vel` with `implement` in `style`.
fn technique(
    piece: KitPiece,
    limb: Limb,
    vel: u8,
    implement: Implement,
    style: KitStyle,
) -> Technique {
    match piece {
        KitPiece::Kick if vel >= HEEL_UP_VEL || style == KitStyle::Driving => Technique::HeelUp,
        KitPiece::Kick => Technique::HeelDown,
        KitPiece::HatPedal if vel >= ACCENT_VEL => Technique::FootSplash,
        KitPiece::HatPedal => Technique::Chick,
        KitPiece::CrossStick => Technique::CrossStick,
        KitPiece::Rimshot => Technique::Rimshot,
        KitPiece::Snare if implement == Implement::Brushes && limb == Limb::LeftHand => {
            Technique::BrushSweep
        }
        _ if implement == Implement::Brushes => Technique::BrushTap,
        KitPiece::HatClosed | KitPiece::Ride => Technique::Bow,
        KitPiece::RideBell => Technique::Bell,
        KitPiece::HatOpen
        | KitPiece::CrashLeft
        | KitPiece::CrashRight
        | KitPiece::China
        | KitPiece::Splash => Technique::Edge,
        KitPiece::Snare
        | KitPiece::Tom1
        | KitPiece::Tom2
        | KitPiece::Tom3
        | KitPiece::Tom4
        | KitPiece::Cowbell => Technique::Normal,
    }
}

/// The hi-hat pedal's moves for `events` (right-handed, sorted by start): closed for closed
/// hats, open for an open one, a chick lifted and pressed — and none while the left foot is on
/// the double pedal, the hats as they were.
fn hat_moves(events: &[KitEvent], ms: f64) -> Vec<HatMove> {
    let lift = (HAT_MOVE_MS / ms).round() as u32;
    let second_kicks: Vec<f64> = events
        .iter()
        .filter(|e| e.piece == KitPiece::Kick && e.limb == Limb::LeftFoot)
        .map(|e| f64::from(e.start_tick) * ms)
        .collect();
    // The left foot on the double pedal at some time from `a` to `b` (the kicks are in time
    // order: the first past `a`'s window is the one to look at).
    let busy = |a: u32, b: u32| {
        let (a, b) = (f64::from(a) * ms, f64::from(b) * ms);
        let first = second_kicks.partition_point(|&k| k <= a - FOOT_MIN_MS);
        second_kicks
            .get(first)
            .is_some_and(|&k| k < b + FOOT_MIN_MS)
    };
    let hits: Vec<(u32, KitPiece, Technique)> = events
        .iter()
        .filter(|e| {
            matches!(
                e.piece,
                KitPiece::HatClosed | KitPiece::HatOpen | KitPiece::HatPedal
            )
        })
        .map(|e| (e.start_tick, e.piece, e.technique))
        .collect();
    let mut moves: Vec<HatMove> = Vec::new();
    // Never two moves at one tick, never back in time: a later move at the last one's tick
    // replaces it.
    let push = |moves: &mut Vec<HatMove>, tick: u32, open: f32| match moves.last_mut() {
        Some(last) if last.tick >= tick => last.open = open,
        _ => moves.push(HatMove { tick, open }),
    };
    let mut state: Option<f32> = None;
    let mut before = 0;
    for (i, &(t, piece, technique)) in hits.iter().enumerate() {
        let last_tick = moves.last().map_or(0, |m| m.tick);
        let floor = before.max(last_tick);
        let target = if piece == KitPiece::HatOpen { 1.0 } else { 0.0 };
        let from = t.saturating_sub(lift).max(floor);
        match (piece, state) {
            // A chick: the foot lifts the pedal, then presses it.
            (KitPiece::HatPedal, None) => {
                if t >= lift && !busy(t - lift, t) {
                    push(&mut moves, t - lift, CHICK_LIFT);
                }
                push(&mut moves, t, 0.0);
                state = Some(0.0);
            }
            (KitPiece::HatPedal, Some(s)) if s <= 0.0 => {
                let up = t.saturating_sub(lift);
                let hold = t.saturating_sub(2 * lift).max(floor);
                if up > floor && !busy(hold, t) {
                    if hold > last_tick {
                        push(&mut moves, hold, 0.0);
                    }
                    push(&mut moves, up, CHICK_LIFT);
                    push(&mut moves, t, 0.0);
                }
            }
            // Already where this hit needs them.
            (_, Some(s)) if (s - target).abs() < f32::EPSILON => {}
            (_, None) => {
                if !busy(t, t) {
                    push(&mut moves, t, target);
                    state = Some(target);
                }
            }
            (_, Some(s)) => {
                if piece == KitPiece::HatPedal || !busy(from, t) {
                    if from > last_tick {
                        push(&mut moves, from, s);
                    }
                    push(&mut moves, t, target);
                    state = Some(target);
                }
            }
        }
        // A foot splash: pressed, then lifted at once, the cymbals left ringing — where the
        // next hat hit leaves the time.
        if technique == Technique::FootSplash
            && hits
                .get(i + 1)
                .is_none_or(|&(next, _, _)| next >= t + 2 * lift)
            && !busy(t, t + lift)
        {
            push(&mut moves, t + lift, 1.0);
            state = Some(1.0);
        }
        before = t;
    }
    moves
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, tick: u32, pitch: u8, vel: u8) -> PlayedNote {
        PlayedNote::new(id, tick, PPQ / 4, pitch, vel)
    }

    fn one(events: &[KitEvent], id: u32) -> &KitEvent {
        events.iter().find(|e| e.note_id == id).unwrap()
    }

    #[test]
    fn a_clap_beside_the_snare_is_its_layer_and_alone_a_rimshot() {
        let notes = vec![
            note(0, 0, 38, 100),
            note(1, 0, 39, 120),
            note(2, PPQ, 39, 100),
            note(3, 2 * PPQ, 37, 80),
            note(4, 3 * PPQ, 54, 80),
        ];
        let planned = plan(&notes, 100.0, &KitOptions::default());
        assert_eq!(planned.events.len(), 3);
        let snare = one(&planned.events, 0);
        assert_eq!(
            (snare.piece, snare.technique, &snare.layered[..], snare.vel),
            (KitPiece::Snare, Technique::Normal, &[1][..], 120)
        );
        let clap = one(&planned.events, 2);
        assert_eq!(
            (clap.piece, clap.technique),
            (KitPiece::Rimshot, Technique::Rimshot)
        );
        let side = one(&planned.events, 3);
        assert_eq!(side.technique, Technique::CrossStick);
        assert_eq!(
            planned.not_on_kit,
            vec![4],
            "the tambourine is not on the kit"
        );
    }

    #[test]
    fn the_heights_follow_the_dynamics_and_the_strokes_the_next_height() {
        let notes = vec![
            note(0, 0, 38, 30),
            note(1, PPQ, 38, 80),
            note(2, 2 * PPQ, 38, 127),
            note(3, 3 * PPQ, 38, 127),
        ];
        let planned = plan(&notes, 100.0, &KitOptions::default());
        let heights: Vec<f32> = planned.events.iter().map(|e| e.height_cm).collect();
        assert_eq!(heights, vec![GHOST_CM, NORMAL_CM, ACCENT_CM, ACCENT_CM]);
        let levels: Vec<Level> = planned.events.iter().map(|e| e.level).collect();
        assert_eq!(
            levels,
            vec![Level::Ghost, Level::Normal, Level::Accent, Level::Accent]
        );
        let strokes: Vec<Stroke> = planned.events.iter().map(|e| e.stroke).collect();
        assert_eq!(
            strokes,
            vec![Stroke::Up, Stroke::Up, Stroke::Full, Stroke::Full]
        );
    }

    #[test]
    fn each_piece_has_its_technique_and_each_style_its_implement() {
        let notes = vec![
            note(0, 0, 53, 90),
            note(1, PPQ, 49, 90),
            note(2, 2 * PPQ, 46, 90),
            note(3, 3 * PPQ, 52, 90),
        ];
        let planned = plan(&notes, 100.0, &KitOptions::default());
        let techniques: Vec<Technique> = planned.events.iter().map(|e| e.technique).collect();
        assert_eq!(
            techniques,
            vec![
                Technique::Bell,
                Technique::Edge,
                Technique::Edge,
                Technique::Edge
            ]
        );
        for (style, implement) in [
            (KitStyle::Standard, Implement::Sticks),
            (KitStyle::Driving, Implement::Sticks),
            (KitStyle::Soft, Implement::Rods),
            (KitStyle::Jazz, Implement::Brushes),
        ] {
            let options = KitOptions {
                style,
                ..KitOptions::default()
            };
            assert_eq!(plan(&notes, 100.0, &options).implement, implement);
        }
        let chosen = KitOptions {
            style: KitStyle::Jazz,
            implement: Some(Implement::Rods),
            ..KitOptions::default()
        };
        assert_eq!(plan(&notes, 100.0, &chosen).implement, Implement::Rods);
    }

    #[test]
    fn a_triplet_fill_leads_each_beat_with_the_leading_hand() {
        // Eighth-note triplets on the toms, no hats: R L R, R L R.
        let step = PPQ / 3;
        let notes: Vec<PlayedNote> = (0..6u32)
            .map(|k| note(k, k * step, [50, 48, 45][(k % 3) as usize], 90))
            .collect();
        let planned = plan(&notes, 90.0, &KitOptions::default());
        let hands: Vec<Limb> = planned.events.iter().map(|e| e.limb).collect();
        use Limb::{LeftHand as L, RightHand as R};
        assert_eq!(hands, vec![R, L, R, R, L, R]);
    }

    #[test]
    fn a_hand_within_its_limit_gives_the_stroke_to_the_other_a_double() {
        // A crash in the right hand 30 ms before a sixteenth-note fill on the beat: the beat is
        // the right hand's by the grid, but the right hand is within its limit — the left plays
        // it, and the next by the grid: a double.
        let bpm = 125.0; // a tick is 0.5 ms
        let notes = vec![
            note(0, PPQ - 60, 49, 100),
            note(1, PPQ, 38, 90),
            note(2, PPQ + 240, 38, 90),
            note(3, PPQ + 480, 38, 90),
        ];
        let planned = plan(&notes, bpm, &KitOptions::default());
        let hands: Vec<Limb> = planned.events.iter().map(|e| e.limb).collect();
        use Limb::{LeftHand as L, RightHand as R};
        assert!(planned.unplayable.is_empty());
        assert_eq!(hands, vec![R, L, L, R]);
    }

    #[test]
    fn on_the_double_pedal_the_hats_stay_as_they_were() {
        // Closed hats, then an open one while sixteenth-note kicks at 180 BPM keep the left
        // foot on the double pedal: the hats are not opened.
        let step = PPQ / 4;
        let mut notes = vec![note(0, 0, 42, 90)];
        for k in 0..8u32 {
            notes.push(note(1 + k, (8 + k) * step, 36, 100));
        }
        notes.push(note(20, 11 * step, 46, 90));
        let planned = plan(&notes, 180.0, &KitOptions::default());
        assert!(planned.double_pedal);
        assert_eq!(planned.hats, vec![HatMove { tick: 0, open: 0.0 }]);
    }

    #[test]
    fn a_left_handed_drummer_plays_the_mirror() {
        let notes = vec![note(0, 0, 36, 90), note(1, 0, 42, 90), note(2, 0, 38, 90)];
        let right = plan(&notes, 100.0, &KitOptions::default());
        let left = plan(
            &notes,
            100.0,
            &KitOptions {
                left_handed: true,
                ..KitOptions::default()
            },
        );
        for e in &right.events {
            assert_eq!(one(&left.events, e.note_id).limb, other(e.limb));
        }
    }
}
