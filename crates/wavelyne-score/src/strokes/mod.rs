//! The picking hand (PRD FR-059; roadmap TASK-076): every stroke a guitarist's right hand makes
//! for the notes the fretting hand ([`crate::frets`]) holds — a strum's direction, a pick's,
//! which finger plucks — and when each string of a strum sounds.
//!
//! - **Strums** go down on the beat's subdivisions and up between them, on the passage's own
//!   grid (eighths, or sixteenths where it has them); between two strums the hand keeps
//!   swinging, missing the strings (a stroke with none) to keep the pendulum. A down strum
//!   strikes the low string first, an up strum the high; neighbouring strings
//!   [`strum_spread_ms`] apart.
//! - **A pick** alternates: down on the grid's beats, up between — economy picking only where
//!   a string crossing follows the stroke's own direction.
//! - **Fingerstyle:** the thumb (*p*) on the three bass strings, *i*, *m* and *a* on the top
//!   three, no finger twice running on one string, nor on a fast line; a free stroke where the
//!   string rings on, a rest stroke on a melody whose notes do not. A lesson may write the
//!   finger and the stroke of any note ([`Marked`]): a melody's *i m i m* across the strings,
//!   which a line of notes alone cannot tell from an arpeggio's *p i m a*.
//! - **Legato notes** (a hammer-on, a pull-off, a slide) are not picked.
//! - **A bass** plucks its own way ([`bass`]): fingerstyle's index and middle with rakes, slap's
//!   thumb and pops, the upright's pizzicato.
//!
//! [`performed`] is the arrangement as it sounds — each strum's strings at their own times,
//! each note as long as it is fretted — for the sound, the drag and the print alike (what you
//! hear is what you see is what you drag); the plan's notes stay on their beat for the sheets.

mod bass;

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::arrange::guitar::Picking;
use crate::hands::TOGETHER_TICKS;
use crate::model::{ms_per_tick, Arrangement, FretEvent, HandPlan, StrokeEvent, PPQ};

/// The time between two neighbouring strings of a strum (PRD FR-064): 25 ms at its softest,
/// 8 ms at full force; an up strum, lighter, a little quicker (never under 8).
pub fn strum_spread_ms(vel: u8, down: bool) -> f64 {
    let ms = 25.0 - 17.0 * f64::from(vel.min(127)) / 127.0;
    if down {
        ms
    } else {
        (ms * 0.8).max(8.0)
    }
}

/// The fingerstyle finger that plucks `string` (0 = the low E): the thumb on the bass three.
fn finger_for(string: u8, strings: usize) -> &'static str {
    let top = strings as u8;
    match top.saturating_sub(1).saturating_sub(string) {
        0 => "a",
        1 => "m",
        2 => "i",
        _ => "p",
    }
}

/// A fast line's next finger when `finger` plucked the note before: never the same twice.
fn alternate(finger: &'static str) -> &'static str {
    match finger {
        "i" => "m",
        "m" => "i",
        "a" => "m",
        other => other,
    }
}

/// What a lesson writes of the picking hand, by note id: the finger that plucks a note (`p`,
/// `i`, `m`, `a`) and its stroke (`rest`, `free`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marked {
    pub by: BTreeMap<u32, &'static str>,
    pub stroke: BTreeMap<u32, &'static str>,
}

/// The strokes for `frets` (the plan's fretting, sorted by start), with `vel` each note's
/// velocity, played as `picking`, at `bpm`, on a neck of `strings` strings.
pub fn strokes(
    frets: &[FretEvent],
    vel: &dyn Fn(u32) -> u8,
    picking: Picking,
    bpm: f32,
    strings: usize,
) -> Vec<StrokeEvent> {
    strokes_marked(frets, vel, picking, bpm, strings, &Marked::default())
}

/// [`strokes`], with the fingers and strokes a lesson writes played as written.
pub fn strokes_marked(
    frets: &[FretEvent],
    vel: &dyn Fn(u32) -> u8,
    picking: Picking,
    bpm: f32,
    strings: usize,
    marked: &Marked,
) -> Vec<StrokeEvent> {
    if matches!(
        picking,
        Picking::FingerBass | Picking::Slap | Picking::Pizzicato
    ) {
        return bass::plucks(frets, vel, picking, strings, marked);
    }
    let mut picked: Vec<&FretEvent> = frets.iter().filter(|e| e.technique == "pick").collect();
    picked.sort_by_key(|e| (e.start_tick, e.string));
    // Struck together: one stroke's worth.
    let mut groups: Vec<Vec<&FretEvent>> = Vec::new();
    for e in picked {
        match groups.last_mut() {
            Some(g) if e.start_tick <= g[0].start_tick + TOGETHER_TICKS => g.push(e),
            _ => groups.push(vec![e]),
        }
    }
    // The grid: sixteenths where the passage has them, else eighths.
    let sixteenths = groups.iter().any(|g| g[0].start_tick % (PPQ / 2) != 0);
    let grid = if sixteenths { PPQ / 4 } else { PPQ / 2 };
    let slot = |tick: u32| (tick + grid / 2) / grid;
    let per_tick = ms_per_tick(bpm);
    let mut out: Vec<StrokeEvent> = Vec::new();
    let mut last_strum: Option<u32> = None;
    // The note picked before (its string, and the pick's way down), and the note plucked
    // before (its string, its finger, its tick).
    let mut last_pick: Option<(u8, bool)> = None;
    let mut last_finger: Option<(u8, &'static str, u32)> = None;
    for (k, group) in groups.iter().enumerate() {
        let tick = group[0].start_tick;
        let here = slot(tick);
        let on_beat = here % 2 == 0;
        let vel_max = group.iter().map(|e| vel(e.note_id)).max().unwrap_or(90);
        let next_start = groups.get(k + 1).map_or(u32::MAX, |g| g[0].start_tick);
        match picking {
            Picking::Fingers => {
                // One stroke a finger: a pinch is several at once.
                let mut by_finger: BTreeMap<u8, (&'static str, Vec<&FretEvent>)> = BTreeMap::new();
                for e in group {
                    let mut finger = finger_for(e.string, strings);
                    if let Some(&by) = marked.by.get(&e.note_id) {
                        finger = by;
                    } else if let Some((string, before, at)) =
                        last_finger.filter(|_| group.len() == 1)
                    {
                        // Never the same finger twice running on one string, nor on a fast line.
                        let again = string == e.string || tick - at < PPQ / 2;
                        if before == finger && finger != "p" && again {
                            finger = alternate(finger);
                        }
                    }
                    // The stroke before the next: this note, or none after a pinch.
                    last_finger = (group.len() == 1).then_some((e.string, finger, tick));
                    let order = ["p", "i", "m", "a"]
                        .iter()
                        .position(|f| *f == finger)
                        .unwrap_or(0);
                    by_finger
                        .entry(order as u8)
                        .or_insert((finger, Vec::new()))
                        .1
                        .push(e);
                }
                for (_, (finger, events)) in by_finger {
                    // As the lesson writes it; else it rings on past the next note: a free
                    // stroke; a melody's, a rest stroke. The last note is plucked as the one
                    // before it was.
                    let written = events.iter().find_map(|e| marked.stroke.get(&e.note_id));
                    let direction = if let Some(&stroke) = written {
                        stroke
                    } else if next_start == u32::MAX {
                        out.last().map_or("free", |s: &StrokeEvent| {
                            if s.direction == "rest" {
                                "rest"
                            } else {
                                "free"
                            }
                        })
                    } else if group.len() > 1
                        || events.iter().any(|e| {
                            e.start_tick + e.len_ticks > next_start.saturating_add(TOGETHER_TICKS)
                        })
                    {
                        "free"
                    } else {
                        "rest"
                    };
                    out.push(StrokeEvent {
                        tick,
                        strings: events.iter().map(|e| e.string).collect(),
                        direction: direction.into(),
                        by: finger.into(),
                        vel: vel_max,
                        notes: events.iter().map(|e| e.note_id).collect(),
                        offsets: Vec::new(),
                    });
                }
            }
            _ if group.len() > 1 => {
                // Between two strums the hand keeps swinging through the strokes it misses.
                if let Some(before) = last_strum {
                    if here > before + 1 && here - before <= 2 * (PPQ / grid) {
                        for s in before + 1..here {
                            out.push(StrokeEvent {
                                tick: s * grid,
                                strings: Vec::new(),
                                direction: if s % 2 == 0 { "down" } else { "up" }.into(),
                                by: "pick".into(),
                                vel: 0,
                                notes: Vec::new(),
                                offsets: Vec::new(),
                            });
                        }
                    }
                }
                last_strum = Some(here);
                last_pick = None;
                let down = on_beat;
                let mut struck: Vec<&FretEvent> = group.clone();
                struck.sort_by_key(|e| e.string);
                if !down {
                    struck.reverse();
                }
                let spread = strum_spread_ms(vel_max, down) / per_tick;
                out.push(StrokeEvent {
                    tick,
                    strings: struck.iter().map(|e| e.string).collect(),
                    direction: if down { "down" } else { "up" }.into(),
                    by: "pick".into(),
                    vel: vel_max,
                    notes: struck.iter().map(|e| e.note_id).collect(),
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    offsets: (0..struck.len())
                        .map(|i| (i as f64 * spread).round() as u32)
                        .collect(),
                });
            }
            _ => {
                let e = group[0];
                let mut down = on_beat;
                // Economy: crossing to the next string the way the pick already moves.
                if let Some((string, was_down)) = last_pick {
                    if was_down && !down && e.string > string {
                        down = true;
                    } else if !was_down && down && e.string < string {
                        down = false;
                    }
                }
                last_pick = Some((e.string, down));
                out.push(StrokeEvent {
                    tick,
                    strings: vec![e.string],
                    direction: if down { "down" } else { "up" }.into(),
                    by: "pick".into(),
                    vel: vel_max,
                    notes: vec![e.note_id],
                    offsets: Vec::new(),
                });
            }
        }
    }
    out
}

/// `arrangement` as the guitar sounds it: each strum's strings at their own times (PRD
/// FR-064), each note ending where it did — or where the plan stops fretting it, its string
/// played again or its finger gone elsewhere. Borrowed when nothing is strummed or cut.
pub fn performed<'a>(arrangement: &'a Arrangement, plan: &HandPlan) -> Cow<'a, Arrangement> {
    let late: BTreeMap<u32, u32> = plan
        .strokes
        .iter()
        .flat_map(|s| s.notes.iter().copied().zip(s.offsets.iter().copied()))
        .filter(|&(_, offset)| offset > 0)
        .collect();
    let fretted: BTreeMap<u32, u32> = plan
        .frets
        .iter()
        .map(|e| (e.note_id, e.len_ticks))
        .collect();
    // An 808 slide's note too: its glide is timed on the note as the hand holds it (PRD
    // FR-067).
    let shorter =
        |n: &crate::model::PlayedNote| fretted.get(&n.id).is_some_and(|&len| len < n.len_ticks);
    let touched = arrangement.parts.iter().any(|p| {
        p.notes
            .iter()
            .any(|n| late.contains_key(&n.id) || shorter(n))
    });
    if !touched {
        return Cow::Borrowed(arrangement);
    }
    let mut out = arrangement.clone();
    for part in &mut out.parts {
        for note in &mut part.notes {
            if let Some(&len) = fretted.get(&note.id) {
                note.len_ticks = note.len_ticks.min(len.max(1));
            }
            if let Some(&offset) = late.get(&note.id) {
                let offset = offset.min(note.len_ticks.saturating_sub(1));
                note.start_tick += offset;
                note.len_ticks -= offset;
            }
        }
        part.notes.sort_by_key(|n| (n.start_tick, n.pitch));
    }
    Cow::Owned(out)
}
