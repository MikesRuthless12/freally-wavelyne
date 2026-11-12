//! ⛔⛔ **WHAT IS AHEAD OF THE PLAYHEAD**, computed off the audio thread.
//!
//! ▶ **Three devices claimed this and none of them had it.**
//! `wavelyne_dsp::device::Lookahead` has been the shape of Phase 7's headline
//! advantage since the phase began — *"a plugin is told where the playhead is
//! and never what is ahead of it"* — and **nothing in the product ever filled
//! one in**. `graph.rs` built its [`Context`](wavelyne_dsp::device::Context) with
//! `..Context::default()`, so `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay` read
//! `next_section_ticks: None` every block for ever, and were an ordinary
//! compressor, gate and delay with a dead Look Ahead control.
//!
//! ⚠ **Every gate stayed green because every gate built its own `Lookahead`.**
//! `devices::timeline`'s tests call `render_with(device, signal, Lookahead {
//! next_section_ticks: Some(…) })`, and the gate suite's
//! `a_timeline_device_changes_when_the_structure_does_and_the_audio_does_not`
//! does the same. They all asked whether a device **responds** to a lookahead;
//! not one asked whether it ever **receives** one. Same shape as the roster
//! being unreachable from the browser, and the same question finds it: *what
//! would a producer actually press?*
//!
//! ## ⛔ Absolute ticks in, relative ticks out
//!
//! A `Lookahead` is *"how far away"*, which changes every block. This index
//! holds **absolute** positions, so it stays valid as the playhead moves and is
//! rebuilt only when the arrangement changes. The audio thread turns absolute
//! into relative with a binary search and a subtraction.
//!
//! ⚠ **`Arc`, like [`crate::player::PlayerBank`] and
//! [`crate::notes::NoteBank`]**, and for the same reason: it outlives the plan.
//! A fader move rebuilds the plan and must not throw the arrangement away, and
//! the audio thread never drops one — the scheduler hands the old plan back.
//!
//! ## ⚠ What it does NOT hold, said rather than implied
//!
//! `next_section_level_db` is *"how loud this track's next section is, relative
//! to now"*, and **loudness is a property of rendered audio**. Nothing short of
//! rendering the next section knows it. What this computes instead is the sum
//! of the clip gains in that section against the clip gains under the playhead
//! — ⛔ **a level a producer SET, not a level anything measured** — which moves
//! in the right direction for the case `Wavelyne Section Compressor` exists for (a chorus whose
//! clips are pushed up) and says nothing at all about a chorus that is louder
//! because it was played harder. The honest limit is written here rather than
//! left for somebody to discover from a compressor that did not move.

use std::sync::Arc;

use wavelyne_dsp::device::{Lookahead, PitchSet, TrackPulse};

/// ⛔ **The most positions one track's index may hold.**
///
/// ⛔ **A bound against a project, not a product limit.** A `.wavelyne` file is
/// untrusted (HANDOFF trap 3) and a track may hold tens of thousands of notes;
/// this index is rebuilt on every arrangement edit, so an unbounded one would
/// be a copy of the whole song per keystroke.
///
/// ⚠ **Running out is not silent.** Past the end the device sees `None`, which
/// is exactly what it sees past the last section anyway — *"nothing is
/// coming"*. See [`TrackAhead::exhausted`].
pub const MAX_POSITIONS: usize = 4_096;

/// ⛔ **One track's upcoming events**, in absolute ticks, ascending.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackAhead {
    /// Where each clip on this track starts.
    pub clip_starts: Box<[u64]>,
    /// Where each note on this track begins. ⚠ Note-ONs only: `Wavelyne Smart Gate` opens on
    /// a hit, and a note-off is not one.
    pub note_ons: Box<[u64]>,
    /// ⛔ **How hard each of [`Self::note_ons`] was struck**, 1–127, in the
    /// same order.
    ///
    /// ⚠ **Parallel to `note_ons` rather than folded into it**, because that
    /// list is what three devices already binary-search and changing its type
    /// would touch all of them for one device's benefit. ⛔ The two are the
    /// same length; `fill_pulse` relies on it and `the_velocities_line_up_with_
    /// the_note_ons` says so.
    pub velocities: Box<[u8]>,
    /// ⛔⛔ **WHICH PITCHES THIS TRACK IS SOUNDING, AS A TIMELINE.**
    ///
    /// ▶ **Change points, not notes, and that is what makes the query cheap.**
    /// § 2 asks `Wavelyne Range Avoid` for *"the pitch set every watched track is sounding"*
    /// **each block**. Walking a track's notes to find the ones spanning the
    /// playhead is O(notes) on the audio thread, with a branch per note, at the
    /// exact moment a producer is playing a chord. A sorted list of *"from this
    /// tick, this set"* answers the same question with one binary search.
    ///
    /// ⚠ Each entry holds the set sounding **from** its tick until the next
    /// entry's. The first entry is at tick 0 and is usually empty.
    ///
    /// ⚠ Capped at [`MAX_POSITIONS`] like everything else here, and `exhausted`
    /// says when the cap bit.
    pub occupancy: Box<[(u64, PitchSet)]>,
    /// ⛔ Whether either list was cut short by [`MAX_POSITIONS`].
    ///
    /// ⚠ Reported rather than hidden, exactly as a note overflow is. A device
    /// that stopped looking ahead two thirds of the way through a long song
    /// would be a device that worked in the verse and not in the outro.
    pub exhausted: bool,
}

/// ⛔ **The whole arrangement, as the devices that read it need it.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArrangementIndex {
    /// ⛔⛔ **THE PROJECT'S SEED**, and it was always zero.
    ///
    /// ▶ Six note devices — `Wavelyne Arpeggiator`, `Wavelyne Velocity`, `Wavelyne Randomizer`, `Wavelyne Humanizer`, `Wavelyne Phrase Mutate`,
    /// `Wavelyne Fill Builder` — draw from `rng::stream(context.seed, …)`, and the graph
    /// built its `Context` with `..Context::default()`. **Every project
    /// humanised identically.** There was nothing to pass either: the project
    /// model had no seed at all.
    ///
    /// ⚠ **It rides HERE rather than in a field of its own**, and that is the
    /// point. Both are *"what this session is"*, both are rebuilt when the
    /// project changes, and both are handed to the plan at the same moment —
    /// so carrying them separately would be two things that can disagree about
    /// which project the audio thread is rendering.
    pub seed: u64,
    /// ⛔ Section boundaries, ascending, shared by every track — a section is a
    /// property of the song rather than of a lane.
    pub sections: Box<[u64]>,
    /// ⛔ **How loud each section is relative to the one before**, in decibels,
    /// parallel to [`Self::sections`]. ⚠ Set gains, not measured loudness — see
    /// the module header.
    pub section_levels: Box<[f64]>,
    /// One entry per mixer channel, in the projection's channel order.
    pub tracks: Box<[TrackAhead]>,
}

impl ArrangementIndex {
    /// ⛔ **What `channel` should be told at `playhead`.**
    ///
    /// ⚠ **Allocation-free and `&self`** — it runs on the audio thread. Three
    /// binary searches over sorted slices and a subtraction.
    ///
    /// ⚠ A channel this index does not have answers an empty [`Lookahead`],
    /// which is what a track added since the last rebuild should see: nothing,
    /// rather than another track's future.
    #[must_use]
    pub fn lookahead_at(&self, channel: usize, playhead: u64) -> Lookahead {
        let section = next_at(&self.sections, playhead);
        Lookahead {
            next_section_ticks: section.map(|(_, at)| at.saturating_sub(playhead)),
            // ⚠ **The level of the section being APPROACHED**, which is the one
            // at that index — not the one the playhead is in.
            next_section_level_db: section
                .and_then(|(index, _)| self.section_levels.get(index).copied()),
            next_note_ticks: self
                .tracks
                .get(channel)
                .and_then(|track| next_at(&track.note_ons, playhead))
                .map(|(_, at)| at.saturating_sub(playhead)),
            next_clip_ticks: self
                .tracks
                .get(channel)
                .and_then(|track| next_at(&track.clip_starts, playhead))
                .map(|(_, at)| at.saturating_sub(playhead)),
        }
    }

    /// ⛔⛔ **WHAT EVERY TRACK IS SOUNDING AT `playhead`**, into `into`.
    ///
    /// ▶ **Written into a buffer the caller owns**, because the answer changes
    /// every block and a device is handed a `&[PitchSet]` — there is nowhere in
    /// an `Arc<ArrangementIndex>` to put a per-block answer.
    ///
    /// ⚠ **Allocation-free when `into` is already the right length**, which is
    /// what [`Self::tracks_len`] is for: the plan sizes it when an arrangement
    /// is published, off the audio thread, and this only writes.
    ///
    /// ⚠ A buffer shorter than the index simply fills what it has, rather than
    /// growing — growing here would be an allocation in the render callback.
    pub fn fill_sounding(&self, playhead: u64, into: &mut [PitchSet]) {
        for (slot, track) in into.iter_mut().zip(self.tracks.iter()) {
            *slot = sounding_at(&track.occupancy, playhead);
        }
        // ⚠ Tracks the buffer has and the index does not are cleared rather
        // than left holding the previous arrangement's notes.
        for slot in into.iter_mut().skip(self.tracks.len()) {
            *slot = PitchSet::new();
        }
    }

    /// ⛔⛔ **EVERYTHING THAT SOUNDS BETWEEN `from` AND `to`**, into `into`.
    ///
    /// ▶ **A union across a window, not a snapshot at its end.** § 2 gives
    /// `Wavelyne Range Avoid` a *"Lookahead (0-2 beats)"*, and what a producer wants from it
    /// is *"do not land on anything that is about to start"* — a note that
    /// begins and ends inside the window would be invisible to a snapshot taken
    /// at the far edge.
    ///
    /// ⚠ Allocation-free, and bounded by the change points inside the window
    /// rather than by the track's length — see the `partition_point` below, which
    /// is what makes that true rather than merely stated.
    pub fn fill_window(&self, from: u64, to: u64, into: &mut [PitchSet]) {
        for (slot, track) in into.iter_mut().zip(self.tracks.iter()) {
            // ⛔⛔ **FOUND, NOT WALKED TO.**
            //
            // ▶ This used to iterate from index 0 and skip everything at or
            // before `from` with an `if`, breaking only once past `to`. So it
            // walked every change point from tick 0 up to the window — on the
            // AUDIO THREAD, twice per block, once per track — and the cost grew
            // as the playhead advanced. The doc comment above claimed it was
            // *"bounded by the change points inside the window rather than by
            // the track's length"*, which was the opposite of what it did.
            //
            // ⚠ `occupancy` is sorted — `sounding_at` binary-searches it — and
            // `fill_pulse` below already did exactly this. Same output, bit for
            // bit: the entries this skips are the ones the old
            // `if *tick > from` discarded.
            let mut next = track.occupancy.partition_point(|(tick, _)| *tick <= from);
            *slot = union_through(
                &track.occupancy,
                &mut next,
                sounding_at(&track.occupancy, from),
                to,
            );
        }
        for slot in into.iter_mut().skip(self.tracks.len()) {
            *slot = PitchSet::new();
        }
    }

    /// ⛔⛔ **HOW HARD AND HOW BUSY EVERY TRACK IS**, into `into`.
    ///
    /// ▶ Measured over the beat ending at `playhead` — see [`TrackPulse`] for
    /// why a beat and not a block.
    ///
    /// ⚠ Allocation-free, and bounded by the note-ons inside that beat rather
    /// than by the track's length.
    pub fn fill_pulse(&self, playhead: u64, beat_ticks: u64, into: &mut [TrackPulse]) {
        for (slot, track) in into.iter_mut().zip(self.tracks.iter()) {
            *slot = pulse_of(track, playhead, beat_ticks);
        }
        for slot in into.iter_mut().skip(self.tracks.len()) {
            *slot = TrackPulse::default();
        }
    }

    /// ⛔⛔ **ALL FOUR PER-SPAN ANSWERS AT ONCE** — what the plan fills at the
    /// top of every span.
    ///
    /// Exactly [`Self::fill_sounding`] at `playhead`, [`Self::fill_window`]
    /// across the next beat and across the next two, and [`Self::fill_pulse`]
    /// over the beat ending at `playhead` — the same sets, bit for bit.
    ///
    /// ▶ **One walk per track instead of four.** Called separately they asked
    /// each track the same question three times — *what is sounding at the
    /// playhead* — and searched for the first change point after it twice.
    /// Here each is asked once, and the two-beat window carries on from where
    /// the one-beat window stopped: a union is a bitwise OR, so the order the
    /// change points are folded in cannot change the set.
    ///
    /// ⚠ Allocation-free, and writes only what each buffer already has room
    /// for — exactly as the four separate fills do.
    pub fn fill_span(
        &self,
        playhead: u64,
        beat_ticks: u64,
        sounding: &mut [PitchSet],
        soon: &mut [PitchSet],
        ahead: &mut [PitchSet],
        pulse: &mut [TrackPulse],
    ) {
        let one_beat = playhead + beat_ticks;
        let two_beats = playhead + beat_ticks * 2;
        for (index, track) in self.tracks.iter().enumerate() {
            let now = sounding_at(&track.occupancy, playhead);
            let mut next = track
                .occupancy
                .partition_point(|(tick, _)| *tick <= playhead);
            let within_one = union_through(&track.occupancy, &mut next, now, one_beat);
            let within_two = union_through(&track.occupancy, &mut next, within_one, two_beats);
            if let Some(slot) = sounding.get_mut(index) {
                *slot = now;
            }
            if let Some(slot) = soon.get_mut(index) {
                *slot = within_one;
            }
            if let Some(slot) = ahead.get_mut(index) {
                *slot = within_two;
            }
            if let Some(slot) = pulse.get_mut(index) {
                *slot = pulse_of(track, playhead, beat_ticks);
            }
        }
        let tracks = self.tracks.len();
        for slot in sounding
            .iter_mut()
            .skip(tracks)
            .chain(soon.iter_mut().skip(tracks))
            .chain(ahead.iter_mut().skip(tracks))
        {
            *slot = PitchSet::new();
        }
        for slot in pulse.iter_mut().skip(tracks) {
            *slot = TrackPulse::default();
        }
    }

    /// How many tracks this index describes.
    #[must_use]
    pub fn tracks_len(&self) -> usize {
        self.tracks.len()
    }

    /// Whether any track's index was cut short. ⚠ For the status line, not for
    /// the audio thread.
    #[must_use]
    pub fn exhausted(&self) -> bool {
        self.tracks.iter().any(|track| track.exhausted)
    }
}

/// ⛔ **The set in force at `at`** — the last change point at or before it.
///
/// ⚠ See [`ArrangementIndex::fill_sounding`].
///
/// ⚠ **At or before, where `next_at` is strictly after**, and the difference is
/// the boundary rule each one needs: a section marker under the playhead has
/// been *reached* and is no longer ahead, but a note starting under the
/// playhead **is sounding**.
fn sounding_at(points: &[(u64, PitchSet)], at: u64) -> PitchSet {
    match points.binary_search_by(|(tick, _)| tick.cmp(&at)) {
        Ok(index) => points[index].1,
        // ⚠ `Err(0)` means the playhead is before the first change point, which
        // is silence rather than the first set.
        Err(0) => PitchSet::new(),
        Err(index) => points[index - 1].1,
    }
}

/// ⚠ **`set`, with every change point from `*next` that is at or before `to`
/// folded in** — leaving `next` at the first one past it, so a wider window can
/// carry on from where a narrower one stopped.
fn union_through(
    points: &[(u64, PitchSet)],
    next: &mut usize,
    mut set: PitchSet,
    to: u64,
) -> PitchSet {
    while let Some((tick, pitches)) = points.get(*next) {
        if *tick > to {
            break;
        }
        set = set.union(*pitches);
        *next += 1;
    }
    set
}

/// ⚠ **How hard and how busy one track is** over the beat ending at
/// `playhead` — see [`ArrangementIndex::fill_pulse`].
fn pulse_of(track: &TrackAhead, playhead: u64, beat_ticks: u64) -> TrackPulse {
    let from = playhead.saturating_sub(beat_ticks);
    let mut pulse = TrackPulse::default();
    // ⚠ The first note-on at or after `from`, then walk while it is at or
    // before the playhead — one search and a short walk.
    let start = track.note_ons.partition_point(|tick| *tick < from);
    for index in start..track.note_ons.len() {
        if track.note_ons[index] > playhead {
            break;
        }
        pulse.density = pulse.density.saturating_add(1);
        let velocity = track.velocities.get(index).copied().unwrap_or(0);
        pulse.velocity = pulse.velocity.max(f32::from(velocity) / 127.0);
    }
    pulse
}

/// ⛔ **The first entry strictly after `at`**, with its index, or `None`.
///
/// ⚠ **Strictly after, and that is the whole of the boundary rule.** A section
/// marker exactly under the playhead has been *reached*; reporting it as "zero
/// ticks away" would make `Wavelyne Ducking Delay` flush its tail on every block for the whole
/// bar it sat on, rather than once as it arrived.
fn next_at(positions: &[u64], at: u64) -> Option<(usize, u64)> {
    // ⚠ `partition_point` is a binary search and allocates nothing.
    let index = positions.partition_point(|position| *position <= at);
    positions.get(index).map(|position| (index, *position))
}

/// ⛔ **A shared index, ready for the plan.**
pub type SharedArrangement = Arc<ArrangementIndex>;

#[cfg(test)]
mod tests {
    use super::*;

    /// One pitch, sounding. ⚠ A fixture, so a gate reads as a sentence.
    fn one_pitch(note: u8) -> PitchSet {
        let mut set = PitchSet::new();
        set.insert(note);
        set
    }

    fn index() -> ArrangementIndex {
        ArrangementIndex {
            seed: 7,
            sections: vec![0, 3_840, 15_360].into_boxed_slice(),
            section_levels: vec![0.0, 2.0, 6.0].into_boxed_slice(),
            tracks: vec![
                TrackAhead {
                    clip_starts: vec![0, 7_680].into_boxed_slice(),
                    note_ons: vec![0, 960, 1_920].into_boxed_slice(),
                    velocities: vec![100, 64, 127].into_boxed_slice(),
                    // ⚠ Three notes held one after another, so a query at any
                    // tick has exactly one right answer to check.
                    occupancy: vec![
                        (0, one_pitch(60)),
                        (960, one_pitch(64)),
                        (1_920, one_pitch(67)),
                        (2_880, PitchSet::new()),
                    ]
                    .into_boxed_slice(),
                    exhausted: false,
                },
                TrackAhead::default(),
            ]
            .into_boxed_slice(),
        }
    }

    #[test]
    fn it_answers_how_far_away_the_next_section_is() {
        let index = index();
        let ahead = index.lookahead_at(0, 1_000);
        assert_eq!(ahead.next_section_ticks, Some(3_840 - 1_000));
        // ⚠ The level of the section being approached, not the one we are in.
        assert_eq!(ahead.next_section_level_db, Some(2.0));
    }

    #[test]
    fn a_marker_exactly_under_the_playhead_has_been_reached_not_approached() {
        // ⛔ Strictly after. A boundary reported as zero ticks away would make
        // `Wavelyne Ducking Delay` flush its tail on every block of the bar it sat on.
        let index = index();
        let ahead = index.lookahead_at(0, 3_840);
        assert_eq!(ahead.next_section_ticks, Some(15_360 - 3_840));
        assert_eq!(ahead.next_section_level_db, Some(6.0));
    }

    #[test]
    fn past_the_last_one_there_is_nothing_coming() {
        let index = index();
        let ahead = index.lookahead_at(0, 100_000);
        assert_eq!(ahead.next_section_ticks, None);
        assert_eq!(ahead.next_section_level_db, None);
        assert_eq!(ahead.next_note_ticks, None);
        assert_eq!(ahead.next_clip_ticks, None);
    }

    #[test]
    fn each_track_gets_its_own_notes_and_clips_and_the_shared_sections() {
        let index = index();
        let first = index.lookahead_at(0, 500);
        assert_eq!(first.next_note_ticks, Some(960 - 500));
        assert_eq!(first.next_clip_ticks, Some(7_680 - 500));

        let second = index.lookahead_at(1, 500);
        // ⚠ An empty track has no notes and no clips ahead of it — and still
        // sees the song's sections, because a section is not a lane's.
        assert_eq!(second.next_note_ticks, None);
        assert_eq!(second.next_clip_ticks, None);
        assert_eq!(second.next_section_ticks, Some(3_840 - 500));
    }

    #[test]
    fn a_channel_the_index_does_not_have_sees_nothing_rather_than_another_ones() {
        // ⚠ A track added since the last rebuild. Answering with whatever was
        // at that index would give it a stranger's future.
        let index = index();
        let ahead = index.lookahead_at(99, 0);
        assert_eq!(ahead.next_note_ticks, None);
        assert_eq!(ahead.next_clip_ticks, None);
    }

    /// ⛔ **One walk answers what four fills did, bit for bit** — at, between
    /// and past every change point, and into buffers longer than the index,
    /// whose spare slots must be cleared rather than left holding stale sets.
    #[test]
    fn filling_a_span_at_once_answers_what_the_four_fills_do() {
        let index = index();
        let stale = one_pitch(99);
        for playhead in [0, 1, 959, 960, 961, 1_920, 2_000, 2_880, 3_000, 100_000] {
            let (mut sounding, mut soon, mut ahead) = ([stale; 3], [stale; 3], [stale; 3]);
            let mut pulse = [TrackPulse::default(); 3];
            index.fill_span(
                playhead,
                960,
                &mut sounding,
                &mut soon,
                &mut ahead,
                &mut pulse,
            );

            let (mut want_sounding, mut want_soon, mut want_ahead) =
                ([stale; 3], [stale; 3], [stale; 3]);
            let mut want_pulse = [TrackPulse::default(); 3];
            index.fill_sounding(playhead, &mut want_sounding);
            index.fill_window(playhead, playhead + 960, &mut want_soon);
            index.fill_window(playhead, playhead + 960 * 2, &mut want_ahead);
            index.fill_pulse(playhead, 960, &mut want_pulse);

            assert_eq!(sounding, want_sounding, "sounding at {playhead}");
            assert_eq!(soon, want_soon, "one beat from {playhead}");
            assert_eq!(ahead, want_ahead, "two beats from {playhead}");
            assert_eq!(pulse, want_pulse, "pulse at {playhead}");
        }
    }

    #[test]
    fn an_empty_index_answers_nothing_and_never_panics() {
        let empty = ArrangementIndex::default();
        assert_eq!(empty.lookahead_at(0, 0), Lookahead::default());
        assert!(!empty.exhausted());
    }
}
