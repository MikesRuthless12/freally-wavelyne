//! The fretting hand (PRD FR-058; roadmap TASK-075): for every note a guitar plays, the string,
//! the fret and the finger — and so where the hand sits on the neck — as a guitar teacher
//! would finger it: one finger a fret in a position, shifts only when the music asks, open
//! strings where the style plays them, barres where three notes share a fret, and the chord
//! shapes of the table ([`crate::arrange::shapes`]) wherever a chord is one.
//!
//! **A search, priced by rules.** Each moment's notes (a slice, [`crate::hands::slices`]) can
//! be placed several ways; [`search`] walks the song keeping the cheapest ways to have played
//! it so far, each priced by [`Costs`] — a rule a teacher gives, one constant each. ⛔ A
//! fixture that fails is fixed here, in the prices, never in the fixture.
//!
//! Rule-based and deterministic: the same arrangement is always the same plan.

pub mod bass;
mod search;

use std::collections::BTreeMap;

use crate::arrange::bass::bass_style;
use crate::arrange::guitar::{genre_of, picking, style_for, GuitarStyle};
use crate::hands::plan::notes_of;
use crate::hands::{played, Technique};
use crate::model::{
    ms_per_tick, Arrangement, FretEvent, FrettedSpec, HandPlan, InstrumentId, InstrumentSpec,
    PartAssignment, PPQ,
};
use search::Tech;

/// The planner's prices (PRD FR-058), each a teacher's rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Costs {
    /// Each fret a finger reaches past the four frets a position covers.
    pub stretch: f32,
    /// Each fret the hand moves along the neck.
    pub shift_fret: f32,
    /// A shift at all: players stay in a position while the music lets them.
    pub shift: f32,
    /// An open string, in a style played in closed positions.
    pub open_closed: f32,
    /// A fretted note, in an open-position style (the open strings ring).
    pub fretted_open: f32,
    /// Each string crossed between one note of a line and the next.
    pub crossing: f32,
    /// The same finger on another fret for the next note, in a fast passage (a slide's finger
    /// is meant to: never priced).
    pub repeat: f32,
    /// Each note on the little finger, the weakest: where two fingerings fit, the stronger.
    pub little: f32,
    /// Each fret up the neck of a position taken (a low position breaks a tie).
    pub height: f32,
    /// A chord placed as a shape of the table: what a teacher teaches — and, on a bass, an
    /// octave or a fifth framed by one position (the index on the lower note).
    pub shape: f32,
    /// A note still ringing cut short by its string being played again.
    pub cut: f32,
    /// A finger still holding a ringing note lifted by the hand's move.
    pub lift: f32,
    /// Each finger a note alone takes above its fret's own, the hand kept where it is: to
    /// leave the finger below holding a note that rings, never to dodge a repeat.
    pub contract: f32,
    /// A hammer-on or pull-off where FR-067 allows one: cheaper than picking the note.
    pub legato: f32,
    /// A shift slide where FR-067 allows one: cheaper than a re-picked shift.
    pub slide: f32,
    /// A shift on a guide finger — the same finger on the same string either side of it, the
    /// way a bassist moves position: taken off the shift's price (never more than the shift).
    pub guide: f32,
}

/// The prices the bassist plays by (TASK-089): the guitar's, but the little finger is no
/// weaker than the rest — in the low positions it works with the ring beside it — an octave or
/// fifth framed by one position is a small reward, not a chord shape's, and a shift on a guide
/// finger is the easier one.
pub const BASS_COSTS: Costs = Costs {
    little: 0.0,
    shape: -0.5,
    guide: 0.3,
    ..COSTS
};

/// The prices `instrument`'s hand plays by: a bassist's ([`BASS_COSTS`]) or a guitarist's.
pub fn costs_for(instrument: InstrumentId) -> &'static Costs {
    if instrument.is_bass() {
        &BASS_COSTS
    } else {
        &COSTS
    }
}

/// The prices the planner plays by.
pub const COSTS: Costs = Costs {
    stretch: 3.0,
    shift_fret: 0.75,
    shift: 0.5,
    open_closed: 1.0,
    fretted_open: 0.3,
    crossing: 0.1,
    repeat: 1.0,
    little: 0.1,
    height: 0.02,
    shape: -2.0,
    cut: 2.0,
    lift: 3.0,
    contract: 1.5,
    legato: -0.2,
    slide: -0.4,
    guide: 0.0,
};

/// The most a legato note may start after the note before it on its string ends (a 32nd, the
/// planner's own "close"): any later, and it is struck again.
pub const LEGATO_GAP: u32 = crate::model::PPQ / 8;

/// How long a slide takes for each fret it crosses, at most half its first note (PRD FR-067).
pub const SLIDE_MS_PER_FRET: f64 = 30.0;

/// The softest a slapped note sounds as itself: softer, and a sixteenth or shorter, it is a
/// ghost note (PRD FR-059) — MIDI Master writes its ghosts at about 40.
pub const GHOST_VEL: u8 = 50;

/// The places `pitch` can be played on a neck: `(string, fret)`, the low string first.
pub fn places(pitch: u8, fretted: &FrettedSpec) -> impl Iterator<Item = (u8, u8)> + '_ {
    fretted
        .tuning
        .iter()
        .enumerate()
        .filter(move |&(_, &open)| pitch >= open && pitch - open <= fretted.frets)
        .map(move |(s, &open)| (s as u8, pitch - open))
}

/// The guitars' planner: the fretting hand (this module) and the picking hand
/// ([`crate::strokes`]).
pub struct Fretted;

impl Technique for Fretted {
    fn plan(
        &self,
        arrangement: &Arrangement,
        _spec: &InstrumentSpec,
        assignment: &PartAssignment,
    ) -> HandPlan {
        let genre = genre_of(arrangement);
        let style = if assignment.instrument.is_bass() {
            bass_style(genre)
        } else {
            style_for(assignment.instrument, genre)
        };
        plan_styled(
            arrangement,
            assignment,
            style,
            costs_for(assignment.instrument),
        )
    }
}

/// The plan for `arrangement` on the guitar `assignment` puts on stage, in `style`, priced by
/// `costs`.
pub fn plan_styled(
    arrangement: &Arrangement,
    assignment: &PartAssignment,
    style: GuitarStyle,
    costs: &Costs,
) -> HandPlan {
    plan_given(arrangement, assignment, style, costs, &BTreeMap::new())
}

/// The plan, with the notes in `given` (by id) played at their string and fret — a lesson's
/// TAB, written as a teacher writes it; their fingers and the rest are the planner's.
pub fn plan_given(
    arrangement: &Arrangement,
    assignment: &PartAssignment,
    style: GuitarStyle,
    costs: &Costs,
    given: &BTreeMap<u32, (u8, u8)>,
) -> HandPlan {
    plan_written(
        arrangement,
        assignment,
        style,
        costs,
        &Written {
            places: given.clone(),
            ..Written::default()
        },
    )
}

/// A legato move a lesson writes into its TAB (`H`, `P`, `S`): the note is sounded so, whatever
/// its tempo — a beginner's slow hammer-on is a hammer-on (FR-067's own rules are the
/// planner's for the music it fingers itself).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Legato {
    Hammer,
    Pull,
    Slide,
}

/// What a lesson writes of how its notes are played (by note id): each one's string and fret,
/// its finger (1 index … 4 little), its legato, the picking hand's way, the fingers and
/// strokes that pluck them, and a bass's ghost notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub places: BTreeMap<u32, (u8, u8)>,
    pub fingers: BTreeMap<u32, u8>,
    pub legato: BTreeMap<u32, Legato>,
    pub picking: Option<crate::arrange::guitar::Picking>,
    pub plucks: crate::strokes::Marked,
    pub ghosts: std::collections::BTreeSet<u32>,
}

/// The plan for a lesson's notes as `written` (a TAB or a chord shape): the fingers written,
/// the planner's for the rest, the legato written as written, and the picking hand the Day's.
pub fn plan_written(
    arrangement: &Arrangement,
    assignment: &PartAssignment,
    style: GuitarStyle,
    costs: &Costs,
    written: &Written,
) -> HandPlan {
    let given = &written.places;
    let instrument = assignment.instrument;
    let Some(fretted) = assignment.spec().fretted else {
        return HandPlan::new(arrangement.id, instrument);
    };
    let heard = played(arrangement, assignment);
    let notes = notes_of(&heard);
    let pins: Vec<Option<(u8, u8)>> = notes.iter().map(|n| given.get(&n.id).copied()).collect();
    // A bass's 808 slides (PRD FR-067): each note's glide to its target, in semitones.
    let sliding: BTreeMap<u32, &crate::model::PlayedNote> = heard
        .parts
        .iter()
        .flat_map(|p| &p.notes)
        .filter(|n| crate::slides::target(n).is_some())
        .map(|n| (n.id, n))
        .collect();
    let glides: Vec<Option<i8>> = notes
        .iter()
        .map(|n| {
            let to = crate::slides::target(sliding.get(&n.id)?)?;
            i8::try_from(i16::from(to) - i16::from(n.pitch)).ok()
        })
        .collect();
    let fingers: Vec<Option<u8>> = notes
        .iter()
        .map(|n| written.fingers.get(&n.id).copied())
        .collect();
    let found = search::search(
        &notes,
        &pins,
        &fingers,
        &glides,
        &fretted,
        style,
        costs,
        bass::Reach::of(instrument),
        arrangement.bpm,
    );
    let mut frets: Vec<FretEvent> = found
        .placed
        .iter()
        .map(|p| {
            let n = &notes[p.note];
            let (technique, slide_from) = match p.tech {
                Tech::Pick => ("pick", None),
                Tech::Hammer => ("hammer", None),
                Tech::Pull => ("pull", None),
                Tech::Slide(from) => ("slide", Some(from)),
            };
            // An 808 slide glides to its target on the string (its steps once the note's end
            // is known, below).
            let to = search::glided(p.fret, glides[p.note], fretted.frets);
            let slide_to = (to != p.fret).then_some(to);
            FretEvent {
                note_id: n.id,
                start_tick: n.start,
                len_ticks: n.len,
                string: p.string,
                fret: p.fret,
                finger: if p.fret == 0 && slide_to.is_some() {
                    1
                } else {
                    p.finger
                },
                barre_to: p.barre_to,
                technique: technique.into(),
                slide_from,
                slide_to,
                steps: Vec::new(),
            }
        })
        .collect();
    frets.sort_by_key(|e| (e.start_tick, e.string, e.note_id));
    // ⛔ A note sounds while it is fretted (PRD FR-060): until its string is played again, or
    // its finger lets go to fret elsewhere — what the hand shows is what is heard.
    let lifted: BTreeMap<u32, u32> = found
        .lifted
        .iter()
        .map(|&(i, tick)| (notes[i].id, tick))
        .collect();
    for e in &mut frets {
        if let Some(&tick) = lifted.get(&e.note_id) {
            e.len_ticks = e.len_ticks.min(tick.saturating_sub(e.start_tick).max(1));
        }
    }
    for k in 0..frets.len() {
        let (start, string) = (frets[k].start_tick, frets[k].string);
        if let Some(again) = frets[k + 1..]
            .iter()
            .find(|e| e.string == string && e.start_tick > start)
            .map(|e| e.start_tick)
        {
            frets[k].len_ticks = frets[k].len_ticks.min(again - start);
        }
    }
    // An 808 slide glides over its note as the hand holds it — to its string played again or
    // its finger gone — crossing a wire a semitone from the crossover; from or to the open
    // string, the finger lands or leaves at the crossover (a hammer-on or a pull-off, all at
    // once).
    for e in &mut frets {
        let (Some(to), Some(note)) = (e.slide_to, sliding.get(&e.note_id)) else {
            continue;
        };
        let held = crate::model::PlayedNote {
            start_tick: e.start_tick,
            len_ticks: e.len_ticks,
            ..(*note).clone()
        };
        e.steps = if e.fret > 0 && to > 0 {
            crate::slides::glide_steps(&held, e.fret, to, arrangement.bpm)
        } else {
            let at = held.start_tick + crate::slides::crossover(held.len_ticks);
            vec![at; usize::from(e.fret.abs_diff(to))]
        };
    }
    // The legato a lesson writes, from the note before on the string — sounding up to it (a
    // note after a rest is picked: nothing is held through the rest).
    for (&id, &legato) in &written.legato {
        let Some(k) = frets.iter().position(|e| e.note_id == id) else {
            continue;
        };
        let start = frets[k].start_tick;
        let before = frets[..k]
            .iter()
            .rev()
            .find(|e| e.string == frets[k].string)
            .filter(|e| e.start_tick + e.len_ticks + LEGATO_GAP >= start)
            .map(|e| e.fret);
        let e = &mut frets[k];
        match (legato, before) {
            (Legato::Hammer, Some(_)) => e.technique = "hammer".into(),
            (Legato::Pull, Some(_)) => e.technique = "pull".into(),
            (Legato::Slide, Some(from)) if from != e.fret && from > 0 && e.fret > 0 => {
                e.technique = "slide".into();
                e.slide_from = Some(from);
            }
            _ => {}
        }
    }
    slide_steps(&mut frets, arrangement.bpm);
    let mut unreachable: Vec<u32> = found.unplaced.iter().map(|&i| notes[i].id).collect();
    unreachable.sort_unstable();
    let part = assignment
        .plays
        .first()
        .copied()
        .unwrap_or(crate::model::PartKind::Chords);
    let hand = written
        .picking
        .unwrap_or_else(|| picking(instrument, part, genre_of(arrangement)));
    let vels: BTreeMap<u32, u8> = notes.iter().map(|n| (n.id, n.vel)).collect();
    let vel = |id: u32| vels.get(&id).copied().unwrap_or(90);
    // A slapped funk line's soft, short notes are ghost notes (PRD FR-059): the fretting hand
    // only touches the string, the plucking hand strikes it, and it sounds a dead thud.
    // A lesson writes its own (`x`).
    for e in &mut frets {
        let soft = vel(e.note_id) <= GHOST_VEL && e.len_ticks <= PPQ / 4;
        let slapped = hand == crate::arrange::guitar::Picking::Slap && soft;
        if e.technique == "pick" && (slapped || written.ghosts.contains(&e.note_id)) {
            e.technique = "ghost".into();
        }
    }
    let strokes = crate::strokes::strokes_marked(
        &frets,
        &vel,
        hand,
        arrangement.bpm,
        fretted.tuning.len(),
        &written.plucks,
    );
    HandPlan {
        frets,
        strokes,
        unreachable,
        cost: found.cost,
        ..HandPlan::new(arrangement.id, instrument)
    }
}

/// Each slide's steps (PRD FR-067): the fingertip leaves its fret late in the note before and
/// crosses one wire a step, [`SLIDE_MS_PER_FRET`] apart (at most half that note), the last
/// step on the slid-to note's own onset.
pub fn slide_steps(frets: &mut [FretEvent], bpm: f32) {
    let per_tick = ms_per_tick(bpm);
    for k in 0..frets.len() {
        let Some(from) = frets[k].slide_from else {
            continue;
        };
        let (string, start, to) = (frets[k].string, frets[k].start_tick, frets[k].fret);
        let before = frets[..k]
            .iter()
            .rev()
            .find(|e| e.string == string)
            .map_or(start, |e| start - e.start_tick);
        let count = u32::from(from.abs_diff(to));
        // A tick a fret at least — but never back past the note slid from (nor the song's top).
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let span = ((f64::from(count) * SLIDE_MS_PER_FRET / per_tick) as u32)
            .min(before / 2)
            .max(count)
            .min(before);
        frets[k].steps = (1..=count)
            .map(|i| start - span + span * i / count)
            .collect();
    }
}
