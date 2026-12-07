//! Drums played in, layer on layer (PRD FR-142; owner instruction 66): a take is its passes over
//! the loop, each pass's hits a layer added to the ones before, so a kick, then a snare, then the
//! hats build up; the takes are kept with the project, the newest 32, and one of them — or the
//! generated drums — is the Drums part.
//!
//! Quantise is off: each take says how far it sits off the sixteenth grid (its average offset and
//! its spread, in milliseconds), and *Quantise* at Stop snaps its hits to the grid.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{Drums, PlayedNote, MAX_DRUM_HITS};

/// The most takes a project keeps; a newer one lets the oldest go.
pub const MAX_TAKES: usize = 32;

/// One take: its layers, each pass's hits, in the order they were played.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DrumTake {
    pub layers: Vec<Vec<PlayedNote>>,
}

impl DrumTake {
    /// Every layer's hits as one part: sorted, one hit a note a moment, numbered from 0, never
    /// more than [`MAX_DRUM_HITS`].
    pub fn notes(&self) -> Vec<PlayedNote> {
        let mut notes: Vec<PlayedNote> = self.layers.iter().flatten().cloned().collect();
        crate::model::one_a_moment(&mut notes);
        notes.truncate(MAX_DRUM_HITS);
        for (i, n) in notes.iter_mut().enumerate() {
            n.id = u32::try_from(i).unwrap_or(u32::MAX);
        }
        notes
    }
}

/// The project's takes, and which is the Drums part (`None`: the generated drums).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DrumTakes {
    pub takes: Vec<DrumTake>,
    pub current: Option<usize>,
    /// The loop's own drums while a take stands in for them, to come back when it is let go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub generated: Option<Drums>,
}

impl DrumTakes {
    /// A new take kept and made the Drums part; past [`MAX_TAKES`] the oldest lets go.
    pub fn keep(&mut self, take: DrumTake) -> usize {
        self.takes.push(take);
        if self.takes.len() > MAX_TAKES {
            self.takes.remove(0);
        }
        let at = self.takes.len() - 1;
        self.current = Some(at);
        at
    }

    /// Whether every take keeps the bounds a project file must meet.
    pub fn is_sound(&self) -> bool {
        self.takes.len() <= MAX_TAKES
            && self.current.is_none_or(|i| i < self.takes.len())
            && self.generated.as_ref().is_none_or(|d| d.is_sound(u32::MAX))
            && self.takes.iter().all(|t| {
                t.layers.iter().map(Vec::len).sum::<usize>() <= MAX_DRUM_HITS * 4
                    && t.layers
                        .iter()
                        .flatten()
                        .all(|n| n.pitch < 128 && (1..=127).contains(&n.vel))
            })
    }
}

/// The sixteenth's length in ticks.
const SIXTEENTH: u32 = crate::drums::edit::STEP;

/// How far `notes` sit off the sixteenth grid at `bpm`: their average offset (ms, late is
/// positive) and their spread (the offsets' standard deviation, ms). `(0, 0)` for none.
pub fn timing(notes: &[PlayedNote], bpm: f32) -> (f64, f64) {
    let ms = crate::model::ms_per_tick(bpm);
    let offsets: Vec<f64> = notes
        .iter()
        .map(|n| {
            let off = i64::from(n.start_tick % SIXTEENTH);
            let off = if off > i64::from(SIXTEENTH / 2) {
                off - i64::from(SIXTEENTH)
            } else {
                off
            };
            #[allow(clippy::cast_precision_loss)]
            let off = off as f64;
            off * ms
        })
        .collect();
    crate::follow::feedback::mean_spread(&offsets).unwrap_or((0.0, 0.0))
}

/// `notes` snapped to the nearest sixteenth inside a loop `loop_ticks` long (one hit a note a
/// moment).
pub fn quantised(notes: &[PlayedNote], loop_ticks: u32) -> Vec<PlayedNote> {
    let mut out: Vec<PlayedNote> = notes
        .iter()
        .map(|n| {
            let snapped = (n.start_tick + SIXTEENTH / 2) / SIXTEENTH * SIXTEENTH;
            PlayedNote {
                start_tick: if snapped >= loop_ticks { 0 } else { snapped },
                ..n.clone()
            }
        })
        .collect();
    crate::model::one_a_moment(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(tick: u32, pitch: u8) -> PlayedNote {
        PlayedNote {
            id: 0,
            start_tick: tick,
            len_ticks: 60,
            pitch,
            vel: 100,
            slide_to: None,
            slide_ms: None,
            slide_overlap_ticks: None,
        }
    }

    #[test]
    fn a_take_is_its_layers_as_one_part() {
        let take = DrumTake {
            layers: vec![
                vec![hit(0, 36), hit(960, 36)],
                vec![hit(480, 38), hit(0, 36)],
            ],
        };
        let notes = take.notes();
        assert_eq!(
            notes
                .iter()
                .map(|n| (n.start_tick, n.pitch))
                .collect::<Vec<_>>(),
            vec![(0, 36), (480, 38), (960, 36)]
        );
        assert_eq!(
            notes.iter().map(|n| n.id).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn the_newest_takes_are_kept_and_the_new_one_is_the_drums() {
        let mut takes = DrumTakes::default();
        for i in 0..MAX_TAKES + 3 {
            let at = takes.keep(DrumTake {
                layers: vec![vec![hit(u32::try_from(i).unwrap(), 36)]],
            });
            assert_eq!(takes.current, Some(at));
        }
        assert_eq!(takes.takes.len(), MAX_TAKES);
        assert_eq!(
            takes.takes[0].layers[0][0].start_tick, 3,
            "the oldest let go"
        );
        assert!(takes.is_sound());
    }

    #[test]
    fn a_take_says_how_far_it_sits_off_the_grid_and_quantise_snaps_it() {
        // At 120 BPM a tick is 60000 / (120 × 960) ms; 24 ticks late is 12.5 ms.
        let late = [hit(24, 36), hit(240 + 24, 42), hit(480 + 24, 38)];
        let (mean, spread) = timing(&late, 120.0);
        assert!((mean - 12.5).abs() < 1e-6, "{mean}");
        assert!(spread.abs() < 1e-6);
        let early = [hit(240 - 24, 42)];
        assert!(timing(&early, 120.0).0 < 0.0, "early is negative");
        let snapped = quantised(&late, 3840);
        assert_eq!(
            snapped.iter().map(|n| n.start_tick).collect::<Vec<_>>(),
            vec![0, 240, 480]
        );
        assert_eq!(
            quantised(&[hit(3830, 36)], 3840)[0].start_tick,
            0,
            "the loop's end is its start"
        );
    }
}
