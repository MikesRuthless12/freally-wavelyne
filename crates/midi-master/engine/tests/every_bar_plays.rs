//! ⛔⛔ **EVERY BAR OF A GENERATED PART PLAYS** — Mike, 2026-10-12: *"you need
//! to never leave a bar empty, if it's 4 bars, then the generation should be 4
//! bars, if it's 8, then the generation should be 8"*.
//!
//! A part an artist writes sounds in every bar of the loop: a note starts in
//! it or one is still held through it. Asked of every shipped model, every
//! part, at 4 and at 8 bars. A part the model writes nothing for at all (an
//! 808 that lives in the drums, a model with no counter) is not a bar left
//! empty, so it is counted apart and not failed here.

mod common;

use common::shipped_models;
use rayon::prelude::*;

use engine::context::SessionContext;
use engine::parts::{render, Seeds};
use engine::pattern::{LaneTrack, Part, Pattern, PPQ};
use engine::vary::vary;

const PARTS: [Part; 5] = [
    Part::Drums,
    Part::Bass,
    Part::Chords,
    Part::Melody,
    Part::Counter,
];
const SEEDS: u64 = 12;

/// The bars in which nothing sounds: a note starts in it or is held through it.
fn silent_in(lanes: &[LaneTrack], ctx: &SessionContext) -> Option<Vec<u16>> {
    let notes: Vec<_> = lanes.iter().flat_map(|t| t.notes.iter()).collect();
    if notes.is_empty() {
        return None;
    }
    let per_bar = ctx.ticks_per_bar();
    Some(
        (0..ctx.bars)
            .filter(|&bar| {
                let (from, to) = (u32::from(bar) * per_bar, u32::from(bar + 1) * per_bar);
                !notes
                    .iter()
                    .any(|n| n.start_tick < to && n.start_tick + n.len_ticks.max(1) > from)
            })
            .collect(),
    )
}

fn ctx(bars: u16) -> SessionContext {
    SessionContext {
        bars,
        ..Default::default()
    }
}

/// The take, as the page holds it, so it can be Re-Dreamed.
fn take(model: &engine::StyleModel, part: Part, bars: u16, seed: u64) -> Pattern {
    let ctx = ctx(bars);
    Pattern {
        id: format!("take-{seed}"),
        part,
        artist_id: "test".to_owned(),
        seed,
        song_seed: seed,
        bars,
        bpm: ctx.bpm,
        time_sig_num: ctx.time_sig_num,
        time_sig_den: ctx.time_sig_den,
        key_root: ctx.key_root,
        scale: ctx.scale,
        lanes: render(model, &ctx, Seeds::shared(seed), part),
        ppq: PPQ,
        mood: None,
        loop_region: None,
        clip_region: None,
    }
}

/// Every render — or, with `dreams`, every Re-Dream of every render — that
/// left a bar silent, printed per part and length.
fn sweep(dreams: bool) -> usize {
    let models = shipped_models();
    let found: Vec<(Part, u16, String, u64, Vec<u16>)> = models
        .par_iter()
        .flat_map_iter(|(id, model)| {
            let mut out = Vec::new();
            for part in PARTS {
                for bars in [4u16, 8] {
                    for seed in 0..SEEDS {
                        let original = take(model, part, bars, seed);
                        let versions: Vec<Pattern> = if dreams {
                            (1..=3).map(|draw| vary(&original, 1.0, draw)).collect()
                        } else {
                            vec![original]
                        };
                        for version in versions {
                            if let Some(silent) = silent_in(&version.lanes, &ctx(bars)) {
                                if !silent.is_empty() {
                                    out.push((part, bars, id.clone(), seed, silent));
                                }
                            }
                        }
                    }
                }
            }
            out
        })
        .collect();

    let kind = if dreams { "Re-Dreams" } else { "renders" };
    println!(
        "
  {} models, {kind}",
        models.len()
    );
    for part in PARTS {
        for bars in [4u16, 8] {
            let hits: Vec<_> = found
                .iter()
                .filter(|f| f.0 == part && f.1 == bars)
                .collect();
            let models_hit: std::collections::BTreeSet<_> = hits.iter().map(|f| &f.2).collect();
            println!(
                "  {part:?} at {bars} bars: {} with a silent bar, {} models; e.g. {:?}",
                hits.len(),
                models_hit.len(),
                hits.iter()
                    .take(3)
                    .map(|f| (&f.2, f.3, &f.4))
                    .collect::<Vec<_>>()
            );
        }
    }
    found.len()
}

#[test]
fn every_bar_of_every_generated_part_plays() {
    let silent = sweep(false);
    assert_eq!(silent, 0, "{silent} renders left a bar empty");
}

/// A Re-Dream drops notes as one of its moves, so it can empty a bar its take
/// filled — asked at the furthest distance, three dreams of every take.
#[test]
fn every_bar_of_every_re_dream_plays() {
    let silent = sweep(true);
    assert_eq!(silent, 0, "{silent} Re-Dreams left a bar empty");
}
