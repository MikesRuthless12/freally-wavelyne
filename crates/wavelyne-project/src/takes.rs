//! ⛔ **Take lanes and comping** — TASK-059, FR-021.
//!
//! ⛔ **A COMP IS A LIST OF CHOICES, NOT A COPY.** Choosing take 3 for bar 5 does
//! not move audio, duplicate a clip or bounce anything: it writes *"bar 5 plays
//! lane 3"*. Every take stays exactly where it was recorded, every choice is one
//! operation, and undo takes back a decision rather than un-deleting a file.
//!
//! ⛔ **The comp belongs to the TRACK.** A take lane is a row of that track, and
//! which lane plays where is a fact about the track — not about any one clip. A
//! comp stored per clip would be one that stopped meaning anything the moment a
//! clip was trimmed.
//!
//! ⛔ **THE REGIONS ARE SORTED, NON-OVERLAPPING AND GAPLESS-BY-DEFAULT.** Two
//! regions covering one tick would be two answers to what a producer hears at
//! that tick, and a comp that could disagree with itself is the § 5 defect with
//! extra steps. [`swipe`] is the only way to write one, and it keeps the rule.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// ⛔ **Which take lane plays over one span.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CompRegion {
    /// Where the choice starts, in ticks.
    #[ts(type = "number")]
    pub from_tick: u64,
    /// Where it ends. ⚠ Exclusive.
    #[ts(type = "number")]
    pub to_tick: u64,
    /// ⛔ Which lane plays. ⚠ Lane 0 is the one a clip records into first.
    pub lane: u32,
}

/// The most regions one track's comp may hold.
///
/// ⛔ A `.wavelyne` is untrusted input, and this list is walked to decide what
/// plays. A comp of ten million regions is a file that makes the arrangement
/// unusable and the planner late.
pub const MAX_COMP_REGIONS: usize = 8_192;

/// The most take lanes one track may have.
///
/// ⚠ A bound rather than a product limit: a producer who has sung ninety-nine
/// takes of one line has a different problem, and a file claiming four billion
/// lanes is a drawing nobody can scroll.
pub const MAX_TAKE_LANES: u32 = 128;

/// ⛔ **Which lane plays at a tick**, or `None` where nothing has been chosen.
///
/// ⛔ **One answer, and both the drawing and the planner ask it.** § 5.
///
/// ⚠ `None` is not "lane 0": a span nobody has comped plays whatever was
/// recorded there in the ordinary way, and treating it as a choice would make
/// every untouched track silently a comp of its own first lane.
#[must_use]
pub fn comp_at(regions: &[CompRegion], tick: u64) -> Option<u32> {
    // ⚠ Binary search rather than a walk: a long session's comp is thousands of
    // regions and this is asked per clip per planning pass.
    let at = regions.partition_point(|region| region.from_tick <= tick);
    let region = regions.get(at.checked_sub(1)?)?;
    (tick < region.to_tick).then_some(region.lane)
}

/// ⛔ **One swipe across the take lanes** — the comping gesture.
///
/// *"Choose per region with a drag."* Everything the swipe covers becomes
/// `lane`; what it does not cover is left exactly as it was, including a region
/// it cut in half.
///
/// ⛔ **ONE call, ONE list, ONE operation, ONE press of undo** — however many
/// regions the swipe split, replaced or joined. That is what makes comping feel
/// like choosing rather than like editing.
///
/// ⚠ Adjacent regions on the same lane are joined, so swiping the same take
/// twice does not walk the list towards its bound.
#[must_use]
pub fn swipe(regions: &[CompRegion], from_tick: u64, to_tick: u64, lane: u32) -> Vec<CompRegion> {
    let (from_tick, to_tick) = (from_tick.min(to_tick), from_tick.max(to_tick));
    if from_tick >= to_tick {
        return regions.to_vec();
    }

    let mut out: Vec<CompRegion> = Vec::with_capacity(regions.len() + 2);
    for region in regions {
        // ⚠ The part of this region BEFORE the swipe survives.
        if region.from_tick < from_tick {
            out.push(CompRegion {
                from_tick: region.from_tick,
                to_tick: region.to_tick.min(from_tick),
                lane: region.lane,
            });
        }
        // ⚠ And the part after it.
        if region.to_tick > to_tick {
            out.push(CompRegion {
                from_tick: region.from_tick.max(to_tick),
                to_tick: region.to_tick,
                lane: region.lane,
            });
        }
    }
    out.push(CompRegion {
        from_tick,
        to_tick,
        lane,
    });
    // ⚠ Empty halves are dropped: a swipe that exactly covered a region leaves
    // two zero-length pieces, and a region with nothing in it is a row in the
    // list that can never be heard.
    out.retain(|region| region.to_tick > region.from_tick);
    out.sort_by_key(|region| region.from_tick);
    join(out)
}

/// ⛔ **Takes one span back out of the comp**, leaving it unchosen.
///
/// ⚠ Different from choosing lane 0 — see [`comp_at`].
#[must_use]
pub fn clear(regions: &[CompRegion], from_tick: u64, to_tick: u64) -> Vec<CompRegion> {
    let (from_tick, to_tick) = (from_tick.min(to_tick), from_tick.max(to_tick));
    if from_tick >= to_tick {
        return regions.to_vec();
    }
    let mut out: Vec<CompRegion> = Vec::with_capacity(regions.len() + 1);
    for region in regions {
        if region.from_tick < from_tick {
            out.push(CompRegion {
                from_tick: region.from_tick,
                to_tick: region.to_tick.min(from_tick),
                lane: region.lane,
            });
        }
        if region.to_tick > to_tick {
            out.push(CompRegion {
                from_tick: region.from_tick.max(to_tick),
                to_tick: region.to_tick,
                lane: region.lane,
            });
        }
    }
    out.retain(|region| region.to_tick > region.from_tick);
    out.sort_by_key(|region| region.from_tick);
    join(out)
}

/// Joins touching regions on the same lane.
fn join(regions: Vec<CompRegion>) -> Vec<CompRegion> {
    let mut out: Vec<CompRegion> = Vec::with_capacity(regions.len());
    for region in regions {
        match out.last_mut() {
            Some(last) if last.lane == region.lane && last.to_tick >= region.from_tick => {
                last.to_tick = last.to_tick.max(region.to_tick);
            }
            _ => out.push(region),
        }
    }
    out
}

/// ⛔ **The seams of a comp** — where one lane gives way to another.
///
/// ⚠ **Only where the LANE changes.** Two touching regions on one lane are not a
/// seam; crossfading there would duck the middle of a take for no reason.
#[must_use]
pub fn seams(regions: &[CompRegion]) -> Vec<u64> {
    regions
        .windows(2)
        .filter(|pair| pair[0].lane != pair[1].lane && pair[0].to_tick == pair[1].from_tick)
        .map(|pair| pair[0].to_tick)
        .collect()
}

/// The default crossfade at a comp seam, in ticks.
///
/// ⛔ **Not zero.** A hard cut between two takes of the same line clicks — the
/// waveforms are at different points of the same performance and the join is a
/// step. ⚠ About a thirty-second of a beat at 960 PPQ: long enough to hide the
/// step, short enough not to smear a consonant.
pub const DEFAULT_COMP_CROSSFADE: u64 = 30;

/// The longest a comp crossfade may be.
///
/// ⚠ One beat. Past that it is not a seam, it is an arrangement decision — and a
/// crossfade longer than the region it joins would reach past its neighbours.
pub const MAX_COMP_CROSSFADE: u64 = 960;

/// ⛔ **How many bytes one take's audio costs.**
///
/// ⛔ **The honest way to bound shadow takes is to TELL the producer**, never
/// to prune. F-13: *"Never prune automatically, by age, by count or by size.
/// Never hide the storage cost."* A DAW that quietly threw away the take
/// somebody wanted is a DAW nobody trusts with the take they wanted.
///
/// ⚠ Frames × channels × four, which is what a 32-bit float `.wav` holds.
/// It is the file's audio, not its header — a number a producer can check
/// against what they see in a folder.
#[must_use]
pub fn take_bytes(source: &crate::AudioSource) -> u64 {
    source
        .frames
        .saturating_mul(u64::from(source.channels))
        .saturating_mul(4)
}
