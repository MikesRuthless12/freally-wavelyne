//! The hand plan (PRD FR-017): the split and the fingering together, as the
//! stage reads them — a finger for every note, and where each hand sits.

use crate::model::{
    Arrangement, FingerEvent, Hand, HandAnchor, HandPlan, InstrumentId, PadFingers, PlayedNote,
    PIANO_HIGH, PIANO_LOW,
};
use crate::padmap::Layout;
use crate::sticking::pads;

use super::costs::{self, WHITE};
use super::{fingering, slices, split, PlanNote};

/// ⛔ The keys `instrument`'s keyboard has (TASK-951, TASK-952): the 88, or a shorter keyboard's
/// own — the page's `KEYS_OF` (`src/stage/pianos/ids.ts`) is the same table.
pub fn keys_of(instrument: InstrumentId) -> (u8, u8) {
    use crate::model::PianoModel as M;
    match instrument {
        InstrumentId::Piano(M::Synth) => crate::instruments::SYNTH_KEYS,
        InstrumentId::Piano(M::ElectricPiano) => (28, 100),
        InstrumentId::Piano(M::Wurlitzer) => (33, 96),
        InstrumentId::Piano(M::Organ | M::ChurchOrgan | M::Celesta) => (36, 96),
        InstrumentId::Piano(M::Harmonium | M::Harpsichord) => (29, 89),
        InstrumentId::Piano(M::Clavinet) => (29, 88),
        InstrumentId::Piano(M::ToyPiano) => (48, 84),
        _ => (PIANO_LOW, PIANO_HIGH),
    }
}

/// ⛔ How `instrument`'s keyboard reaches what its keys do not hold (TASK-951, TASK-952): a
/// synth with its octave buttons and an organ with its stops' footage move a phrase by whole
/// octaves onto the keys (`hands::onto`); a celesta's keys are written an octave under what
/// it sounds; any other leaves a note off its keys unplayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Off the keys, unplayed.
    Keys,
    /// A phrase at a time, by whole octaves.
    Octaves,
    /// Every note pressed this many octaves under the note heard.
    Written(i8),
}

/// [`Reach`] for `instrument`.
pub fn reach_of(instrument: InstrumentId) -> Reach {
    use crate::model::PianoModel as M;
    match instrument {
        InstrumentId::Piano(M::Synth | M::Organ | M::ChurchOrgan) => Reach::Octaves,
        InstrumentId::Piano(M::Celesta) => Reach::Written(1),
        // ⛔ A xylophone's bars are written an octave under what it sounds, a glockenspiel's two.
        InstrumentId::Mallets(crate::model::MalletModel::Xylophone) => Reach::Written(1),
        InstrumentId::Mallets(crate::model::MalletModel::Glockenspiel) => Reach::Written(2),
        _ => Reach::Keys,
    }
}

/// The notes the hands play: every part that is heard ([`Arrangement::heard`]:
/// what you hear is what you see), sorted by start, then pitch.
pub fn notes_of(arrangement: &Arrangement) -> Vec<PlanNote> {
    let mut notes: Vec<PlanNote> = arrangement
        .parts
        .iter()
        .filter(|p| arrangement.heard(p))
        .flat_map(|part| {
            part.notes.iter().map(|n| PlanNote {
                id: n.id,
                part: part.kind,
                start: n.start_tick,
                len: n.len_ticks.max(1),
                pitch: n.pitch,
                vel: n.vel,
            })
        })
        .collect();
    notes.sort_by_key(|n| (n.start, n.pitch, n.part, n.id));
    notes
}

/// What a song's card draws (Select Mode): every note that sounds, as
/// `[start, length, pitch]` in ticks.
pub fn card_notes(arrangement: &Arrangement) -> Vec<[u32; 3]> {
    notes_of(arrangement)
        .iter()
        .map(|n| [n.start, n.len, u32::from(n.pitch)])
        .collect()
}

/// The plan for `arrangement` on `instrument` (a keyboard): who plays every
/// note, with which finger, and where each hand sits. A note beyond the
/// keyboard (an imported file can name one) is no key to play: unreachable.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId) -> HandPlan {
    plan_given(arrangement, instrument, &std::collections::BTreeMap::new())
}

/// The plan for an arrangement whose notes come with their hand and, mostly, their finger — a
/// lesson's exercise, written for a hand and fingered as a teacher fingers it (`given`, by note
/// id). A hand's notes without a finger are fingered as [`plan`] fingers them; a note not given
/// is played by the hand [`plan`]'s split would give it.
pub fn plan_given(
    arrangement: &Arrangement,
    instrument: InstrumentId,
    given: &std::collections::BTreeMap<u32, (Hand, Option<u8>)>,
) -> HandPlan {
    // ⛔ The keys the keyboard has (TASK-951): the 88, or a shorter keyboard's own.
    let (low, high) = keys_of(instrument);
    let (notes, beyond): (Vec<PlanNote>, Vec<PlanNote>) = notes_of(arrangement)
        .into_iter()
        .partition(|n| (low..=high).contains(&n.pitch));
    let split = split::split(&notes);
    let mut cost = split.cost;
    let hands: Vec<Hand> = notes
        .iter()
        .zip(&split.hands)
        .map(|(n, &h)| given.get(&n.id).map_or(h, |g| g.0))
        .collect();
    let mut finger: Vec<Option<u8>> = vec![None; notes.len()];
    let mut anchors = Vec::new();
    for hand in [Hand::Left, Hand::Right] {
        let mine: Vec<usize> = (0..notes.len()).filter(|&i| hands[i] == hand).collect();
        let own: Vec<PlanNote> = mine.iter().map(|&i| notes[i]).collect();
        let written: Vec<Option<u8>> = own
            .iter()
            .map(|n| given.get(&n.id).and_then(|g| g.1))
            .collect();
        let fingers: Vec<Option<u8>> = if written.iter().all(Option::is_some) {
            written
        } else {
            let worked = fingering::finger(&own, hand, Some(arrangement.key_root));
            cost += worked.cost;
            written
                .iter()
                .zip(worked.fingers)
                .map(|(w, f)| w.or(f))
                .collect()
        };
        for (&i, &f) in mine.iter().zip(&fingers) {
            finger[i] = f;
        }
        anchors.extend(anchors_of(&own, &fingers, hand));
    }
    let mut events: Vec<FingerEvent> = Vec::new();
    let mut unreachable: Vec<u32> = beyond.iter().map(|n| n.id).collect();
    for (note, (&f, &hand)) in notes.iter().zip(finger.iter().zip(&hands)) {
        match f {
            Some(f) => events.push(FingerEvent {
                note_id: note.id,
                part: note.part,
                start_tick: note.start,
                len_ticks: note.len,
                pitch: note.pitch,
                vel: note.vel,
                hand,
                finger: f,
            }),
            None => unreachable.push(note.id),
        }
    }
    events.sort_by_key(|e| (e.start_tick, e.pitch, e.part, e.note_id));
    anchors.sort_by_key(|a| (a.tick, a.hand == Hand::Right));
    unreachable.sort_unstable();
    #[allow(clippy::cast_possible_truncation)]
    HandPlan {
        events,
        anchors,
        unreachable,
        cost: cost as f32,
        ..HandPlan::new(arrangement.id, instrument)
    }
}

/// The plan with the pad controller on stage (PRD FR-136, FR-139): the Drums part on the
/// pads, if it is heard, by `layout` with `fingers` (and a lesson's `given` sticking); the
/// parts are heard, not played. `instrument` is still the parts' voice.
pub fn plan_pads(
    arrangement: &Arrangement,
    instrument: InstrumentId,
    layout: Layout,
    fingers: PadFingers,
    given: &std::collections::BTreeMap<u32, (Hand, Option<u8>)>,
) -> HandPlan {
    let notes = match &arrangement.drums {
        Some(drums) if arrangement.drums_heard() => &drums.notes[..],
        _ => &[],
    };
    plan_hits(arrangement, notes, instrument, layout, fingers, given)
}

/// `notes` — `arrangement`'s drums, heard or not — on the pads by `layout` with `fingers` and
/// `given` sticking, as [`plan_pads`] plans them.
pub fn plan_hits(
    arrangement: &Arrangement,
    notes: &[PlayedNote],
    instrument: InstrumentId,
    layout: Layout,
    fingers: PadFingers,
    given: &std::collections::BTreeMap<u32, (Hand, Option<u8>)>,
) -> HandPlan {
    let planned = pads::plan_given(notes, layout, fingers, arrangement.bpm, given);
    HandPlan {
        pads: planned.events,
        off_pads: planned.off_pads,
        unreachable: planned.unplayable,
        ..HandPlan::new(arrangement.id, instrument)
    }
}

/// The Drums part on the drum kit (PRD FR-149, FR-153), if it is heard: each hit given its
/// limb and stroke with `options`, as the kit's plan.
pub fn plan_kit(
    arrangement: &Arrangement,
    options: &crate::sticking::kit::KitOptions,
) -> crate::sticking::kit::KitPlan {
    let Some(drums) = arrangement
        .drums
        .as_ref()
        .filter(|_| arrangement.drums_heard())
    else {
        return crate::sticking::kit::plan(&[], arrangement.bpm, options);
    };
    // ⛔ The rows the Drum Map puts on no kit piece are heard, never played (FR-152).
    let off: std::collections::BTreeSet<(u32, u8)> = drums.off_kit.iter().copied().collect();
    let (played, left): (Vec<&PlayedNote>, Vec<&PlayedNote>) = drums
        .notes
        .iter()
        .partition(|n| !off.contains(&(n.start_tick, n.pitch)));
    let mut plan = crate::sticking::kit::plan(played, arrangement.bpm, options);
    plan.not_on_kit.extend(left.iter().map(|n| n.id));
    plan.not_on_kit.sort_unstable();
    plan
}

/// The key under the thumb when finger `f` plays `pitch`: the thumb's natural
/// place, `f − 1` white keys toward the other hand, on the nearest white key.
pub fn thumb_key(pitch: u8, f: u8, hand: Hand) -> u8 {
    if f == 1 {
        return pitch;
    }
    let toward = if hand == Hand::Left { 1.0 } else { -1.0 };
    costs::white_near(costs::x(pitch) + toward * f64::from(f - 1) * WHITE)
}

/// Where one hand sits (FR-017): a new anchor at each slice where the key
/// under its thumb changes, spanning the keys it plays until the next.
fn anchors_of(notes: &[PlanNote], fingers: &[Option<u8>], hand: Hand) -> Vec<HandAnchor> {
    let mut out: Vec<HandAnchor> = Vec::new();
    for slice in slices(notes) {
        let played: Vec<(u8, u8)> = slice
            .onsets
            .iter()
            .filter_map(|&n| fingers[n].map(|f| (notes[n].pitch, f)))
            .collect();
        // The finger nearest the thumb says best where the thumb is.
        let Some(&(pitch, f)) = played.iter().min_by_key(|(p, f)| (*f, *p)) else {
            continue;
        };
        let thumb = thumb_key(pitch, f, hand);
        let (low, high) = played.iter().fold((u8::MAX, u8::MIN), |(lo, hi), &(p, _)| {
            (lo.min(p), hi.max(p))
        });
        match out.last_mut() {
            Some(anchor) if anchor.thumb_pitch == thumb => {
                anchor.span_low = anchor.span_low.min(low);
                anchor.span_high = anchor.span_high.max(high);
            }
            _ => out.push(HandAnchor {
                tick: slice.tick,
                hand,
                thumb_pitch: thumb,
                span_low: low,
                span_high: high,
            }),
        }
    }
    out
}
