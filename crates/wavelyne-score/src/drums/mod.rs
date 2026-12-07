//! The Drums row (PRD FR-119; roadmap TASK-287): a song's drum hits as MIDI Master's drums
//! generator writes them, each its General MIDI drum note, played by the style's drum
//! machine — and **Playable drums** (owner instruction 109): in Playable voicing only what a
//! drummer's two hands and two feet can play, so the pads (Phase 4E) and the kit (Phase 4F)
//! can always play what was generated.
//!
//! The limbs: the kick (and its sub-kick layer) is the right foot, the pedalled hat the left;
//! every other piece is a hand's. Voices struck together on one piece count once — the kick
//! and its sub-kick, a snare and the clap or snap layered on it, a closed and an open hat — so
//! a production's layers stay while the strokes are counted as a drummer plays them. At any
//! moment at most two hand strokes and one stroke a foot; no hand strikes again sooner than
//! [`HAND_MIN_MS`], no foot sooner than [`FOOT_MIN_MS`]. A stroke that does not fit is dropped,
//! the backbeat kept before the hats, the hats before the toms and the percussion.

pub mod edit;
pub mod import;
pub mod kit;

pub use engine::midi::gm_drum_note;
pub use engine::pattern::Lane;
use engine::pattern::LaneTrack;
use freally_library::drumkit::Machine;

use crate::model::PlayedNote;

/// The drum lanes, as the generator writes them: not the pitched parts, nor the 808 that plays
/// a bassline (the Bass part's, `Lane::Sub`).
pub const LANES: [Lane; 31] = [
    Lane::Kick,
    Lane::SubKick,
    Lane::Snare,
    Lane::OffSnare,
    Lane::GhostSnare,
    Lane::Clap,
    Lane::ClosedHat,
    Lane::OpenHat,
    Lane::PedalHat,
    Lane::Ride,
    Lane::RideBell,
    Lane::Crash,
    Lane::Tom,
    Lane::TomHigh,
    Lane::TomLow,
    Lane::Rim,
    Lane::Snap,
    Lane::Perc,
    Lane::Perc2,
    Lane::Shaker,
    Lane::Tambourine,
    Lane::Cowbell,
    Lane::Clave,
    Lane::Conga,
    Lane::Bongo,
    Lane::Timbale,
    Lane::Triangle,
    Lane::Woodblock,
    Lane::Riser,
    Lane::Impact,
    Lane::Reverse,
];

/// The soonest a hand strikes again (ms): twenty strokes a second, forty with both hands.
pub const HAND_MIN_MS: f64 = 50.0;
/// The soonest a foot strikes again (ms).
pub const FOOT_MIN_MS: f64 = 90.0;

/// The drum lane a General MIDI drum note is, if it is one of [`LANES`].
pub fn lane_of(note: u8) -> Option<Lane> {
    LANES
        .iter()
        .copied()
        .find(|&lane| gm_drum_note(lane) == note)
}

/// The machine whose sounds a song's drums play on: the 808.
///
/// ⚠ **Handscore asked its style roster** (MIDI Master's `machine_for` over the
/// style's model) and gave the 808 to an unknown style or a song built by hand.
/// No style dataset came into Wavelyne (Phase M1, TASK-315: no generator is
/// built in), so here every song is one built by hand; a song from the bundled
/// MIDI Master names its own machine when its drag lands (Phase M2).
pub const SONG_MACHINE: Machine = Machine::Tr808;

/// The drum hits in `lanes`, each its General MIDI drum note, inside a song `loop_ticks` long,
/// sorted by `(start_tick, pitch)`.
pub fn hits_of(lanes: &[LaneTrack], loop_ticks: u32) -> Vec<PlayedNote> {
    let mut notes: Vec<PlayedNote> = lanes
        .iter()
        .filter(|track| LANES.contains(&track.lane))
        .flat_map(|track| {
            let pitch = gm_drum_note(track.lane);
            track
                .notes
                .iter()
                .filter(move |n| n.start_tick < loop_ticks && n.len_ticks > 0)
                .map(move |n| PlayedNote {
                    id: 0,
                    start_tick: n.start_tick,
                    len_ticks: n.len_ticks.min(loop_ticks - n.start_tick),
                    pitch,
                    vel: n.vel.clamp(1, 127),
                    slide_to: None,
                    slide_ms: None,
                    slide_overlap_ticks: None,
                })
        })
        .collect();
    crate::model::one_a_moment(&mut notes);
    notes
}

/// Which limb strikes a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limb {
    RightFoot,
    LeftFoot,
    Hand,
}

/// The piece a lane is struck on (voices layered on one piece share it), its limb, and how
/// soon it is given up when the hands are full (lower is kept first).
pub fn piece_of(lane: Lane) -> (u8, Limb, u8) {
    use Lane as L;
    match lane {
        L::Kick | L::SubKick => (0, Limb::RightFoot, 0),
        L::PedalHat => (1, Limb::LeftFoot, 0),
        L::Snare | L::Clap | L::Snap => (2, Limb::Hand, 0),
        L::Crash => (3, Limb::Hand, 1),
        L::ClosedHat | L::OpenHat => (4, Limb::Hand, 2),
        L::Ride | L::RideBell => (5, Limb::Hand, 3),
        L::Tom => (6, Limb::Hand, 4),
        L::TomHigh => (7, Limb::Hand, 5),
        L::TomLow => (8, Limb::Hand, 6),
        L::Rim => (9, Limb::Hand, 7),
        L::OffSnare => (10, Limb::Hand, 8),
        L::GhostSnare => (11, Limb::Hand, 9),
        L::Cowbell => (12, Limb::Hand, 10),
        L::Clave => (13, Limb::Hand, 11),
        L::Woodblock => (14, Limb::Hand, 12),
        L::Conga => (15, Limb::Hand, 13),
        L::Bongo => (16, Limb::Hand, 14),
        L::Timbale => (17, Limb::Hand, 15),
        L::Tambourine => (18, Limb::Hand, 16),
        L::Shaker => (19, Limb::Hand, 17),
        L::Triangle => (20, Limb::Hand, 18),
        L::Perc => (21, Limb::Hand, 19),
        L::Perc2 => (22, Limb::Hand, 20),
        L::Riser => (23, Limb::Hand, 21),
        L::Impact => (24, Limb::Hand, 22),
        _ => (25, Limb::Hand, 23),
    }
}

/// One moment's strokes: each piece struck, its limb and rank, and the hits it sounds.
fn strokes(hits: &[&PlayedNote]) -> Vec<(u8, Limb, u8, Vec<PlayedNote>)> {
    let mut out: Vec<(u8, Limb, u8, Vec<PlayedNote>)> = Vec::new();
    for hit in hits {
        let Some(lane) = lane_of(hit.pitch) else {
            continue;
        };
        let (piece, limb, rank) = piece_of(lane);
        match out.iter_mut().find(|s| s.0 == piece) {
            Some(stroke) => stroke.3.push((*hit).clone()),
            None => out.push((piece, limb, rank, vec![(*hit).clone()])),
        }
    }
    out.sort_by_key(|s| (s.2, s.0));
    out
}

/// ⛔ Playable drums: `notes` (sorted by start) as two hands and two feet play them at `bpm` —
/// the strokes that do not fit dropped, as the module says. The same notes give the same.
pub fn playable(notes: &[PlayedNote], bpm: f32) -> Vec<PlayedNote> {
    let ms = crate::model::ms_per_tick(bpm);
    let mut hands = [f64::NEG_INFINITY; 2];
    let mut feet = [f64::NEG_INFINITY; 2];
    let mut kept = Vec::with_capacity(notes.len());
    let mut i = 0;
    while i < notes.len() {
        let tick = notes[i].start_tick;
        let mut j = i;
        while j < notes.len() && notes[j].start_tick == tick {
            j += 1;
        }
        let now = f64::from(tick) * ms;
        let at: Vec<&PlayedNote> = notes[i..j].iter().collect();
        let mut strikes = 0;
        for (_, limb, _, sounds) in strokes(&at) {
            let free = match limb {
                Limb::RightFoot => (now - feet[0] >= FOOT_MIN_MS).then_some(&mut feet[0]),
                Limb::LeftFoot => (now - feet[1] >= FOOT_MIN_MS).then_some(&mut feet[1]),
                Limb::Hand if strikes < 2 => {
                    // The hand free the longest.
                    let h = usize::from(hands[1] < hands[0]);
                    (now - hands[h] >= HAND_MIN_MS).then_some(&mut hands[h])
                }
                Limb::Hand => None,
            };
            if let Some(last) = free {
                *last = now;
                if limb == Limb::Hand {
                    strikes += 1;
                }
                kept.extend(sounds);
            }
        }
        i = j;
    }
    kept.sort_by_key(|n| (n.start_tick, n.pitch));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PPQ;

    fn hit(tick: u32, lane: Lane) -> PlayedNote {
        PlayedNote {
            id: 0,
            start_tick: tick,
            len_ticks: 120,
            pitch: gm_drum_note(lane),
            vel: 100,
            slide_to: None,
            slide_ms: None,
            slide_overlap_ticks: None,
        }
    }

    #[test]
    fn every_drum_lane_is_its_own_note_and_back() {
        for lane in LANES {
            assert_eq!(lane_of(gm_drum_note(lane)), Some(lane), "{lane:?}");
        }
        assert_eq!(lane_of(gm_drum_note(Lane::Melody)), None);
    }

    #[test]
    fn layers_struck_together_count_once_and_a_third_hand_stroke_goes() {
        // Kick and sub-kick, snare and clap: one foot, one hand — all kept.
        let layered = vec![
            hit(0, Lane::Kick),
            hit(0, Lane::SubKick),
            hit(0, Lane::Snare),
            hit(0, Lane::Clap),
            hit(0, Lane::ClosedHat),
        ];
        let mut sorted = layered.clone();
        sorted.sort_by_key(|n| (n.start_tick, n.pitch));
        assert_eq!(playable(&sorted, 120.0), sorted);
        // Snare, hat and a tom at once: the tom is the third hand stroke.
        let mut three = vec![
            hit(0, Lane::Snare),
            hit(0, Lane::ClosedHat),
            hit(0, Lane::Tom),
        ];
        three.sort_by_key(|n| (n.start_tick, n.pitch));
        let kept = playable(&three, 120.0);
        assert_eq!(kept.len(), 2);
        assert!(kept.iter().all(|n| n.pitch != gm_drum_note(Lane::Tom)));
    }

    #[test]
    fn no_limb_strikes_faster_than_it_can() {
        // Hats every 20 ms, faster than two hands alternating: some go, and what stays has
        // neither hand striking within 50 ms of its last.
        let ticks_per_ms = f64::from(PPQ) * 120.0 / 60_000.0;
        let hats: Vec<PlayedNote> = (0..40)
            .map(|k| hit((f64::from(k) * 20.0 * ticks_per_ms) as u32, Lane::ClosedHat))
            .collect();
        let kept = playable(&hats, 120.0);
        assert!(kept.len() < hats.len() && kept.len() >= hats.len() / 3);
        assert_eq!(playable(&kept, 120.0), kept, "what stays, stays");
        // Kicks every 60 ms: the one foot takes every other.
        let kicks: Vec<PlayedNote> = (0..20)
            .map(|k| hit((f64::from(k) * 60.0 * ticks_per_ms) as u32, Lane::Kick))
            .collect();
        assert_eq!(playable(&kicks, 120.0).len(), 10);
    }
}
