//! ⛔⛔ **WHERE THE AUDIO THREAD'S TIME GOES, TRACK BY TRACK AND DEVICE BY
//! DEVICE** — TASK-638, the titlebar's performance meter.
//!
//! ▶ The owner, 2026-11-12, on TASK-620's question: *in, timed only while the
//! detail is open.* The ▾ popover lists the five heaviest tracks and devices on
//! the audio thread, and the engine times them itself — so it costs nothing the
//! rest of the time.
//!
//! ## How it is armed
//!
//! The page opens the popover and says so through a command; the command sets
//! one flag on [`crate::engine::Controls`]; the callback reads that flag ONCE a
//! block (`render_block`) and hands it to the plan (`RenderPlan::set_profiling`),
//! which copies it into the block's `Moment` — so the trunk and every lane, on
//! whichever thread renders it, read the same answer for the whole block.
//!
//! ## What it costs
//!
//! ⛔ **Off, one boolean test per step** — nothing is read from a clock and
//! nothing is written. ⚠ **On, one read of the monotonic clock and one relaxed
//! `fetch_add` per timed step, and one more read where a chain of them starts**
//! (`Stage::step`) — a device or an instrument, never a fader, a sum or a line,
//! which are copies. `tests/the_track_timing_within_its_budget.rs` holds
//! that to a stated fraction of the block, and `tests/audio_thread.rs` holds it
//! to no allocation, on the audio thread and on a pool worker.
//!
//! ## Where the times live
//!
//! ⛔ **In storage sized when the plan is built**, off the audio thread: one
//! word per node ([`StepTimes`]), shared by the plan and its lanes through an
//! `Arc` that the plan, never the callback, lets go of. A plan is retired to the
//! scheduler's thread like every plan (`crate::schedule`), so its words are
//! freed there. ⚠ **One writer per word per block**: a node renders on exactly
//! one thread in a block (the trunk, or the lane it belongs to), and the pool's
//! hand-off orders one block's write before the next. The reader takes each word
//! with a `swap`, so a write and a take can never lose a nanosecond between them.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::graph::{NodeId, NodeKind};

/// ⛔ **Whether a step of this kind is timed** — the two that run a device.
///
/// ⚠ An instrument is timed with its note chain, which renders inside it; a
/// fader, a sum, a line, a player or a capture is a copy, and timing it would
/// cost more than it does.
#[must_use]
pub const fn is_timed(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::Device { .. } | NodeKind::Instrument { .. })
}

/// ⛔⛔ **ONE PLAN'S WORDS** — what each node took while the timing was armed,
/// in nanoseconds, and how many frames were rendered meanwhile.
///
/// ⚠ Every word is written by the thread that rendered its node and taken by the
/// reader's `swap` — see the module header.
#[derive(Debug)]
pub struct StepTimes {
    /// Per node, by [`NodeId`]: nanoseconds since the last take.
    nanos: Box<[AtomicU64]>,
    /// Frames rendered with the timing armed, since the last take.
    frames: AtomicU64,
}

impl StepTimes {
    /// A word for each of `nodes` nodes. ⛔ Off the audio thread: this allocates.
    #[must_use]
    pub fn new(nodes: usize) -> Self {
        Self {
            nanos: (0..nodes).map(|_| AtomicU64::new(0)).collect(),
            frames: AtomicU64::new(0),
        }
    }

    /// ⛔ **The audio thread or a pool worker**: `node` took `took`. Allocates
    /// nothing; a node the plan does not have is ignored.
    #[inline]
    pub fn add(&self, node: NodeId, took: Duration) {
        if let Some(word) = self.nanos.get(node.0 as usize) {
            word.fetch_add(
                u64::try_from(took.as_nanos()).unwrap_or(u64::MAX),
                Ordering::Relaxed,
            );
        }
    }

    /// ⛔ **The audio thread**: a span of `frames` was rendered with the timing
    /// armed. Allocates nothing.
    #[inline]
    pub fn rendered(&self, frames: usize) {
        self.frames
            .fetch_add(u64::try_from(frames).unwrap_or(u64::MAX), Ordering::Relaxed);
    }

    /// The nanoseconds `node` took since the last take, taken. Off the audio
    /// thread.
    fn take(&self, node: u32) -> u64 {
        self.nanos
            .get(node as usize)
            .map_or(0, |word| word.swap(0, Ordering::Relaxed))
    }
}

/// ⛔ **What one timed node is**, fixed when the plan is built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timed {
    /// The node.
    pub node: u32,
    /// ⛔ **The mixer channel it is on**, by its place in the mixer's list —
    /// the index `Mixer::to_graph` hands every device as its channel. ⚠
    /// `u32::MAX` for a node on no channel.
    pub channel: u32,
    /// ⛔ **What the producer calls its device**: a stock device's name off the
    /// registry, a hosted plugin's own. ⚠ `None` for an instrument node with no
    /// instrument on it — it drains notes and renders silence, and counts only
    /// toward its track.
    pub device: Option<String>,
}

/// ⛔⛔ **A PUBLISHED PLAN'S TIMING, AS THE READER HOLDS IT** — what
/// `RenderPlan::profile` answers, kept by whoever publishes the plan.
///
/// ⚠ Cheap to clone: three `Arc`s and a number. Holding one keeps the plan's
/// words alive after the plan is retired, which is harmless — they are only
/// numbers, and the next published plan's profile replaces it.
#[derive(Clone, Debug)]
pub struct Profile {
    times: Arc<StepTimes>,
    timed: Arc<[Timed]>,
    channels: Arc<[String]>,
    latency: u32,
}

/// ⛔ **One heavy thing on the audio thread** — a track or a device, with what
/// it took.
#[derive(Clone, Debug, PartialEq)]
pub struct Heavy {
    /// The track's name, or the device's.
    pub name: String,
    /// ⚠ For a device, the track it is on (`None` for a track itself, or a
    /// device on no track).
    pub track: Option<String>,
    /// ⛔ **Nanoseconds per frame rendered** — what it costs the audio thread,
    /// whatever the block size: times the frames of a block it is that block's
    /// share, and over a frame's own length it is the share of the thread.
    pub nanos_per_frame: f64,
}

/// ⛔ **What one take read** — the heaviest tracks and devices, heaviest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    /// Frames rendered with the timing armed since the last take. ⚠ Zero is
    /// "nothing was timed" — the timing off, or no block rendered — and every
    /// list is then empty, never a column of zeros.
    pub frames: u64,
    /// The heaviest tracks.
    pub tracks: Vec<Heavy>,
    /// The heaviest devices.
    pub devices: Vec<Heavy>,
}

impl Profile {
    /// ⛔ A plan's timing — see `RenderPlan::profile`.
    #[must_use]
    pub fn new(
        times: Arc<StepTimes>,
        timed: Arc<[Timed]>,
        channels: Arc<[String]>,
        latency: u32,
    ) -> Self {
        Self {
            times,
            timed,
            channels,
            latency,
        }
    }

    /// Every timed node of the plan.
    #[must_use]
    pub fn timed(&self) -> &[Timed] {
        &self.timed
    }

    /// ⛔ **How late the plan's output is**, in frames — the delay its devices
    /// and plugins add, levelled at every sum (`RenderPlan::output_latency`).
    #[must_use]
    pub fn latency_frames(&self) -> u32 {
        self.latency
    }

    /// What the mixer calls channel `channel`, or `None`.
    #[must_use]
    pub fn channel_name(&self, channel: u32) -> Option<&str> {
        self.channels.get(channel as usize).map(String::as_str)
    }

    /// ⛔⛔ **Takes what was timed since the last take**, and answers the
    /// `most` heaviest tracks and devices. Off the audio thread: this allocates.
    ///
    /// ⚠ A track is what its devices and its instrument took together — the
    /// work that costs; its faders, sums and lines are copies, and untimed.
    #[must_use]
    pub fn take(&self, most: usize) -> Taken {
        let frames = self.times.frames.swap(0, Ordering::Relaxed);
        // ⚠ Every word is taken whether or not it is read, so nothing timed
        // before an idle spell is reported after it.
        let took: Vec<u64> = self
            .timed
            .iter()
            .map(|timed| self.times.take(timed.node))
            .collect();
        if frames == 0 {
            return Taken::default();
        }
        #[allow(clippy::cast_precision_loss)]
        let per_frame = |nanos: u64| nanos as f64 / frames as f64;
        let mut by_channel: Vec<(u32, u64)> = Vec::new();
        let mut devices: Vec<Heavy> = Vec::new();
        for (timed, &nanos) in self.timed.iter().zip(&took) {
            if timed.channel != u32::MAX {
                match by_channel
                    .iter_mut()
                    .find(|(channel, _)| *channel == timed.channel)
                {
                    Some((_, sum)) => *sum = sum.saturating_add(nanos),
                    None => by_channel.push((timed.channel, nanos)),
                }
            }
            if let Some(device) = &timed.device {
                devices.push(Heavy {
                    name: device.clone(),
                    track: self.channel_name(timed.channel).map(str::to_owned),
                    nanos_per_frame: per_frame(nanos),
                });
            }
        }
        let mut tracks: Vec<Heavy> = by_channel
            .into_iter()
            .map(|(channel, nanos)| Heavy {
                name: self
                    .channel_name(channel)
                    .map_or_else(|| channel.saturating_add(1).to_string(), str::to_owned),
                track: None,
                nanos_per_frame: per_frame(nanos),
            })
            .collect();
        for list in [&mut tracks, &mut devices] {
            // ⚠ Heaviest first; a tie keeps the mixer's order.
            list.sort_by(|a, b| b.nanos_per_frame.total_cmp(&a.nanos_per_frame));
            list.truncate(most);
        }
        Taken {
            frames,
            tracks,
            devices,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timed(node: u32, channel: u32, device: Option<&str>) -> Timed {
        Timed {
            node,
            channel,
            device: device.map(str::to_owned),
        }
    }

    fn profile(times: &Arc<StepTimes>) -> Profile {
        Profile::new(
            Arc::clone(times),
            Arc::from(vec![
                timed(1, 0, Some("Crucible")),
                timed(2, 0, Some("Weld")),
                timed(4, 1, Some("Chamber")),
                timed(5, 1, None),
                timed(7, 2, Some("Quench")),
            ]),
            Arc::from(vec![
                "Keys".to_owned(),
                "Drums".to_owned(),
                "Bass".to_owned(),
            ]),
            480,
        )
    }

    #[test]
    fn a_track_is_its_devices_together_and_each_device_stands_alone() {
        let times = Arc::new(StepTimes::new(8));
        times.add(NodeId(1), Duration::from_nanos(6_000));
        times.add(NodeId(2), Duration::from_nanos(1_000));
        times.add(NodeId(4), Duration::from_nanos(4_000));
        times.add(NodeId(5), Duration::from_nanos(500));
        times.add(NodeId(7), Duration::from_nanos(2_000));
        times.rendered(100);
        let taken = profile(&times).take(5);
        assert_eq!(taken.frames, 100);
        let tracks: Vec<(&str, f64)> = taken
            .tracks
            .iter()
            .map(|heavy| (heavy.name.as_str(), heavy.nanos_per_frame))
            .collect();
        // ⛔ Keys: 6 000 + 1 000; Drums: 4 000 + 500 (its silent instrument
        // counts toward it); Bass: 2 000 — over 100 frames.
        assert_eq!(tracks, [("Keys", 70.0), ("Drums", 45.0), ("Bass", 20.0)]);
        let devices: Vec<(&str, Option<&str>, f64)> = taken
            .devices
            .iter()
            .map(|heavy| {
                (
                    heavy.name.as_str(),
                    heavy.track.as_deref(),
                    heavy.nanos_per_frame,
                )
            })
            .collect();
        assert_eq!(
            devices,
            [
                ("Crucible", Some("Keys"), 60.0),
                ("Chamber", Some("Drums"), 40.0),
                ("Quench", Some("Bass"), 20.0),
                ("Weld", Some("Keys"), 10.0),
            ]
        );
    }

    #[test]
    fn a_take_empties_the_words_so_the_next_reads_only_what_came_after() {
        let times = Arc::new(StepTimes::new(8));
        let profile = profile(&times);
        times.add(NodeId(1), Duration::from_nanos(9_000));
        times.rendered(10);
        assert_eq!(
            profile.take(5).tracks.first().map(|t| t.nanos_per_frame),
            Some(900.0)
        );
        times.add(NodeId(7), Duration::from_nanos(50));
        times.rendered(10);
        let again = profile.take(5);
        assert_eq!(
            again
                .tracks
                .iter()
                .map(|heavy| (heavy.name.as_str(), heavy.nanos_per_frame))
                .collect::<Vec<_>>(),
            [("Bass", 5.0), ("Keys", 0.0), ("Drums", 0.0)]
        );
    }

    #[test]
    fn nothing_timed_is_no_list_at_all_never_a_column_of_zeros() {
        let times = Arc::new(StepTimes::new(8));
        // ⚠ A word written with no frames counted — the timing switched off
        // mid-block — is taken and dropped, not reported later.
        times.add(NodeId(1), Duration::from_nanos(9_000));
        let profile = profile(&times);
        assert_eq!(profile.take(5), Taken::default());
        times.rendered(10);
        assert!(profile
            .take(5)
            .tracks
            .iter()
            .all(|heavy| heavy.nanos_per_frame == 0.0));
    }

    #[test]
    fn the_list_is_cut_at_the_heaviest_few() {
        let times = Arc::new(StepTimes::new(8));
        for node in [1, 2, 4, 7] {
            times.add(NodeId(node), Duration::from_nanos(u64::from(node) * 100));
        }
        times.rendered(1);
        let taken = profile(&times).take(2);
        assert_eq!(taken.tracks.len(), 2);
        assert_eq!(taken.devices.len(), 2);
        assert_eq!(taken.devices[0].name, "Quench");
        assert_eq!(taken.devices[1].name, "Chamber");
    }

    #[test]
    fn a_node_the_plan_does_not_have_is_ignored_rather_than_a_panic() {
        let times = StepTimes::new(2);
        times.add(NodeId(9), Duration::from_nanos(1));
        assert_eq!(times.take(9), 0);
    }

    #[test]
    fn only_the_steps_that_run_a_device_are_timed() {
        assert!(is_timed(NodeKind::Device {
            slot: 0,
            channel: 0
        }));
        assert!(is_timed(NodeKind::Instrument {
            slot: 0,
            note_chain: (0, 0),
            listeners: (0, 0),
            device: None,
            channel: 0,
            emits_to: None,
            notes_from: None,
            capture: false,
        }));
        assert!(!is_timed(NodeKind::Sum));
        assert!(!is_timed(NodeKind::Silence));
        assert!(!is_timed(NodeKind::Delay { line: 0 }));
        assert!(!is_timed(NodeKind::Player { slot: 0 }));
    }

    #[test]
    fn the_profile_carries_the_plans_latency_and_names() {
        let times = Arc::new(StepTimes::new(8));
        let profile = profile(&times);
        assert_eq!(profile.latency_frames(), 480);
        assert_eq!(profile.channel_name(1), Some("Drums"));
        assert_eq!(profile.channel_name(9), None);
        assert_eq!(profile.timed().len(), 5);
    }
}
