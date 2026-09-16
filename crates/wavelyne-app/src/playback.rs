//! The worker that carries a project's clips to the audio thread.
//!
//! ⛔ **This is the stage TASK-053A adds, and until it existed the arrangement
//! was silent by construction.** `Mixer::to_graph` built the render plan from
//! channels alone — a clip a producer had recorded, placed, drawn, saved and
//! undone reached nothing that made a sound. The transport rolled, the playhead
//! moved, the meters worked, and the whole surface was a picture of a session
//! nobody could hear. ⚠ It was never anybody's task: `TASK-080A`'s signal-flow
//! line assumes a clip-playback stage and no task in the roadmap had been given
//! it, which is HANDOFF trap 10 in its purest form.
//!
//! # Where the work happens, and why it is here
//!
//! ⛔ **A clip's samples come off a disk, which the audio thread may not touch.**
//! So the split is three ways and this is the middle of it:
//!
//! ```text
//!   wavelyne-explorer          wavelyne-app (here)              wavelyne-audio
//!   ──────────────          ────────────────              ───────────
//!   opens the .wav   ──▶    walks the clips        ──▶    drains a ring
//!   decodes to f32          mixes down, gains,            and sums it into
//!                           fades, pushes                 the track's channel
//! ```
//!
//! ⚠ **Everything that can be done off the audio thread is done here**, and that
//! is not tidiness: the channel placement, the clip gain and both fades are a
//! multiply per sample each, and all three are known in advance. What crosses
//! the ring is finished audio, so the callback's whole job is a copy.
//!
//! ⛔ **Interleaved stereo, since the graph grew a second lane.** ▶ This was
//! mono from Phase 4 until Phase 7 — every stereo file a producer imported was
//! averaged to one channel *here*, before it ever reached the graph. See
//! `wavelyne_audio::player` for why the ring is interleaved and the graph planar.

use std::path::PathBuf;

use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::player::PlayerBank;
use wavelyne_explorer::stream::Source;
use wavelyne_project::clip::{Clip, ClipContent};
use wavelyne_project::project::Project;
use wavelyne_project::{AudioSourceId, TrackId};

/// How many frames one fill pass writes per track, at most.
///
/// ⚠ Bounded so one track with a long clip cannot starve the others: the worker
/// goes round every track, then round again. 4 096 frames is about 85 ms at
/// 48 kHz — well under the ring, so a pass always makes progress without ever
/// filling it in one go.
const CHUNK_FRAMES: usize = 4_096;

/// ⛔ **How many channels the worker finishes and the ring carries.**
///
/// ⚠ The ring's number, which is the graph's number. See
/// [`wavelyne_audio::player::CHANNELS`] — three constants agreeing by accident is
/// how a frame's right channel ends up in the next frame's left.
const PLAYER_CHANNELS: usize = wavelyne_audio::player::CHANNELS;

/// How far a reported position may drift from the worker's own cursor before it
/// is treated as a seek, in frames.
///
/// ⛔ **The whole point is that ordinary progress is NOT a seek.** The engine
/// publishes the playhead at frame rate and the worker runs on its own clock, so
/// the two are always a little apart; treating that as a seek would abandon the
/// read-ahead sixty times a second and the session would be one long dropout.
/// ⚠ Half a second is far larger than any scheduling jitter and far smaller than
/// any drag a producer would call a jump.
const SEEK_TOLERANCE_FRAMES: i64 = 24_000;

/// ⛔ **The shortest thing a clip may loop.**
///
/// ⛔ **A bound because a `.wavelyne` is untrusted.** TASK-053A names this case:
/// *"a one-tick source under a two-hour clip is ten million repetitions, and a
/// file can ask for exactly that."* ⚠ A hundred frames is about two
/// milliseconds — far below anything a producer would loop deliberately, and far
/// above the length at which the repeats stop being audio and start being a
/// denial of service. Below it the clip plays its material once and then
/// silence, which is what it did before looping existed.
const MIN_LOOP_FRAMES: u64 = 100;

/// What one track should play next, decided under the project's lock.
///
/// ⛔ **So the decoding happens WITHOUT that lock.** Every command a producer
/// presses goes through `with_session`, and a worker holding it across a file
/// read would stall the whole window for as long as the disk took — on a network
/// share or a spinning disk, visibly. Planning is a few clip lookups and a
/// couple of clones; reading is the slow part, and it happens after the lock is
/// given back.
#[derive(Clone, Debug)]
pub struct Wanted {
    /// Which stream this is for.
    slot: u32,
    /// How many frames to write.
    frames: usize,
    /// What to play, or `None` for a gap between clips.
    clip: Option<Piece>,
    /// ⛔ **The other take across a comp seam** — TASK-059.
    ///
    /// ⛔ **A real crossfade, not a dip.** Both takes are read and mixed here,
    /// on the worker: fading one out and the other in on a single stream would
    /// duck the level at every seam, which is audible on anything sustained.
    crossfade: Option<Crossfade>,
}

/// ⛔ **One comp seam, as the worker renders it** — TASK-059.
#[derive(Clone, Debug)]
struct Crossfade {
    /// The take on the other side of the seam.
    other: Piece,
    /// Where the fade starts, in timeline frames.
    from_frame: u64,
    /// How long it lasts, in frames. ⚠ Never zero — the caller checks.
    length_frames: u64,
    /// The first frame of the chunk being rendered, in timeline frames.
    chunk_frame: u64,
    /// ⚠ Whether the MAIN piece is the one fading IN. The other fades out.
    rising: bool,
}

/// One clip's contribution to a chunk, with everything already worked out.
#[derive(Clone, Debug)]
struct Piece {
    source: AudioSourceId,
    /// Where the file lives. ⚠ `None` for a source whose file has moved.
    path: Option<String>,
    /// ⛔ **The frame in the source this chunk starts at, at the SESSION's
    /// rate** — carried from TASK-053A.
    ///
    /// ⛔ **Session frames, not file frames.** A 44.1 kHz file in a 48 kHz
    /// session played about 1.5 semitones sharp until `Source::open_at` put the
    /// conversion behind the read. Everything in this module is in session
    /// frames now — clip lengths, fades, envelopes, comp seams and this — so
    /// there is one unit rather than two to convert between at every use.
    read_from: u64,
    /// How far into the clip this chunk starts, for the fades.
    into_clip: u64,
    /// The clip's whole length in frames, for the fade-out.
    clip_frames: u64,
    gain: f32,
    fade_in_frames: u64,
    fade_out_frames: u64,
    /// ⛔ **Plays backwards** — TASK-055A, non-destructively.
    reversed: bool,
    /// ⛔ **The DC offset to subtract** — TASK-055A. ⚠ Zero is no removal.
    ///
    /// ⛔ **Subtracted BEFORE the gains, not after.** DC is an error in the
    /// samples themselves; scaling it first and removing it after would leave a
    /// residue that changes size as the envelope moves — an offset that
    /// *breathes* is worse than one that sits still.
    dc_offset: f32,
    /// ⛔ **The clip's gain envelope**, as (frame into the clip, gain).
    ///
    /// ⚠ Converted to FRAMES when the chunk is planned, so the renderer never
    /// touches a tempo map — it is on the far side of the project's lock.
    envelope: Vec<(u64, f32)>,
    /// ⛔ **How long the material is before it repeats** — `Clip::loop_enabled`.
    ///
    /// ⛔ **Zero is no loop, and that is the ordinary clip.** A looping clip
    /// plays its material over and over to fill its own length; without this
    /// `loop_enabled` was a field nobody read and a clip with looping on played
    /// once, which is trap 10 exactly.
    ///
    /// ⚠ In SESSION frames, like everything else here, and bounded — see
    /// `MIN_LOOP_FRAMES`.
    loop_frames: u64,
    /// ⛔ **Where the loop starts, in session frames from `read_from`'s own
    /// start.** ⚠ Zero for a clip whose loop is its whole material.
    loop_from: u64,
    /// ⛔ **The rate this source is opened at.**
    ///
    /// ⚠ Carried per piece rather than read from the worker, because a comp
    /// seam reads two sources in one pass and they need not be at one rate.
    session_rate: u32,
}

/// One track's playback stream, as the worker sees it.
struct Stream {
    slot: u32,
    track: TrackId,
    /// The next timeline frame this track needs audio for.
    next_frame: u64,
    /// The file currently open, if any. ⚠ Kept between passes: reopening a
    /// `.wav` per block would be a file open per 85 ms per track.
    open: Option<(AudioSourceId, Source)>,
    /// ⛔ **How far ahead this track's NOTES have been pushed, in subticks.**
    ///
    /// ⛔ **Notes are pushed once and only once.** The worker runs fifty times a
    /// second over a window a beat wide, so without a high-water mark every note
    /// in that beat would be pushed on every pass — fifty note-ons for one hit,
    /// which is a stuck voice and a ring that overflows within a bar.
    ///
    /// ⚠ Reset by a seek, because the events for the bar the producer left are
    /// abandoned and the new bar's have never been sent.
    notes_to: u64,
    /// ⛔ The file on the OTHER side of a comp seam — TASK-059.
    ///
    /// ⚠ A second handle rather than reusing `open`: a crossfade reads both
    /// takes in one chunk, and swapping one handle back and forth would reopen
    /// two files per chunk for the length of every seam.
    other: Option<(AudioSourceId, Source)>,
}

/// Fills every track's stream from the project's clips.
///
/// ⛔ **Off the audio thread, always.** It opens files, seeks in them and
/// decodes — see the module note.
pub struct Playback {
    streams: Vec<Stream>,
    sample_rate: u32,
    /// Where the worker believes the playhead is, in frames.
    cursor: u64,
    /// Scratch for one chunk of interleaved source audio. ⚠ Allocated once.
    interleaved: Vec<f32>,
    /// Scratch for one chunk of finished **interleaved stereo** audio, ready to
    /// push. ⚠ Allocated once, and [`PLAYER_CHANNELS`] times as long as a
    /// chunk's frame count.
    chunk: Vec<f32>,
    /// ⛔ **Where the note planner believes the playhead is, in subticks.**
    ///
    /// ⚠ On the worker rather than per stream, because a jump is a fact about
    /// the transport and every track's notes are abandoned together. See
    /// `plan_notes`.
    note_cursor: u64,
    /// ⛔ **Which pass of the transport this is** — B5-2's loop variation.
    ///
    /// ⚠ Bumped on every seek, which is the only moment the queued events are
    /// abandoned — see [`Self::seek_notes`] for why no other moment would be
    /// safe. ⛔ It is NOT saved and NOT sent: it is a property of this playback,
    /// so two peers listening to the same loop hear their own passes, exactly as
    /// they hear their own playhead.
    note_pass: u64,
    /// ⛔ Scratch for the OTHER take across a comp seam — TASK-059.
    ///
    /// ⚠ Allocated once and shaped like `chunk`. A crossfade needs both takes at
    /// the same time, and mixing them here — on the worker, off the audio thread
    /// — is what lets one ring per track carry a real crossfade rather than a
    /// dip.
    blend: Vec<f32>,
    /// ⛔⛔ **WHICH TRACKS THIS WORKER MAY READ FROM DISK**, or `None` for all
    /// of them.
    ///
    /// ⛔⛔ **`None` IS THE ONLY VALUE LIVE PLAYBACK MAY EVER HAVE**, and that
    /// is not caution. A producer un-mutes a track and expects it *now*; a
    /// worker that had stopped reading a muted track would have an empty ring
    /// and a silence the length of its read-ahead at the moment the mute came
    /// off. Live must read everything.
    ///
    /// ▶ **An offline render is the opposite case, and that is what makes this
    /// safe:** its audibility is fixed for its whole length — `bounce::render`
    /// clones the mixer, applies one exclusive solo, and never touches it again
    /// — so a track that is inaudible at the first block is inaudible at the
    /// last. Reading it decodes a whole file to multiply it by zero.
    ///
    /// ⚠ **The cost this removes is SQUARED in the track count.**
    /// `companion::export` calls `bounce::render` once per track, and each call
    /// planned every stream: a 32-track export did 32 x 32 track passes, and the
    /// disk read grew as the square of what a producer sees on screen.
    reading: Option<std::collections::BTreeSet<TrackId>>,
}

impl Playback {
    /// A worker for a session at this rate, with no streams yet.
    #[must_use]
    pub fn new(sample_rate: u32) -> Self {
        Self {
            streams: Vec::new(),
            sample_rate: sample_rate.max(1),
            cursor: 0,
            note_cursor: 0,
            note_pass: 0,
            // ⚠ Sized for the widest source `stream::Source` will hand back.
            interleaved: vec![0.0; CHUNK_FRAMES * 2],
            chunk: vec![0.0; CHUNK_FRAMES * PLAYER_CHANNELS],
            blend: vec![0.0; CHUNK_FRAMES * PLAYER_CHANNELS],
            // ⛔ Everything, which is what live playback needs and what a worker
            // that has not been told otherwise must do.
            reading: None,
        }
    }

    /// ⛔⛔ **Narrows what this worker reads to the tracks that can be heard.**
    ///
    /// ⚠ **For an OFFLINE render only** — see [`Self::reading`] for why live
    /// playback must never call this with anything but `None`.
    ///
    /// ⛔ **The set is the AUDIBLE set, not "the soloed track".** Soloing a
    /// track inside a group leaves the group audible too, and a group can carry
    /// clips of its own — so a filter that kept only the soloed track would drop
    /// audio that is genuinely in the mix, silently. `Mixer::audible` is the one
    /// answer to that question and this takes what it says.
    pub fn only_read(&mut self, tracks: Option<std::collections::BTreeSet<TrackId>>) {
        self.reading = tracks;
    }

    /// Whether this worker may read `track`.
    fn reads(&self, track: TrackId) -> bool {
        self.reading
            .as_ref()
            .is_none_or(|allowed| allowed.contains(&track))
    }

    /// ⛔ **Puts the worker on the rate the device opened at.**
    ///
    /// ⚠ A change re-seeks, because every cursor it holds is a frame index and
    /// a frame means something different at a different rate. A device that
    /// comes back after an unplug at 44.1 rather than 48 is exactly that case.
    pub fn set_sample_rate(&mut self, rate: u32) {
        let rate = rate.max(1);
        if rate == self.sample_rate {
            return;
        }
        self.sample_rate = rate;
        for stream in &mut self.streams {
            stream.next_frame = self.cursor;
        }
    }

    /// How many tracks it is feeding.
    #[must_use]
    pub fn len(&self) -> usize {
        self.streams.len()
    }

    /// Is it feeding nothing?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.streams.is_empty()
    }

    /// Which slot a track's audio goes to, if it has one.
    #[must_use]
    pub fn slot_of(&self, track: TrackId) -> Option<u32> {
        self.streams
            .iter()
            .find(|stream| stream.track == track)
            .map(|stream| stream.slot)
    }

    /// ⛔ **Assigns a stream slot to every track that plays something**, and
    /// forgets the rest.
    ///
    /// ⛔ **MIDI tracks too**, since TASK-053A's note stream was built: a
    /// track's slot is what names BOTH its audio ring and its note ring, and a
    /// MIDI track without one has nowhere for its notes to go. ⚠ Its audio
    /// ring carries silence, which costs a ring per MIDI track and buys the
    /// property that a channel cannot have its samples on one slot and its notes
    /// on another.
    ///
    /// ⚠ **A track keeps its slot across a rebuild.** The slot is what the
    /// render plan names, and re-minting them on every commit would make every
    /// edit swap which stream a channel plays — a click on every fader move.
    pub fn reproject(&mut self, project: &Project) {
        let wanted: Vec<TrackId> = project
            .tracks()
            .iter()
            .filter(|track| {
                matches!(
                    track.kind,
                    wavelyne_project::TrackKind::Audio | wavelyne_project::TrackKind::Midi
                )
            })
            .map(|track| track.id)
            .collect();

        self.streams.retain(|stream| wanted.contains(&stream.track));
        let mut next = self.streams.iter().map(|s| s.slot + 1).max().unwrap_or(0);
        for track in wanted {
            if self.streams.iter().any(|stream| stream.track == track) {
                continue;
            }
            self.streams.push(Stream {
                other: None,
                slot: next,
                track,
                next_frame: self.cursor,
                notes_to: 0,
                open: None,
            });
            next += 1;
        }
    }

    /// How many slots a bank must have to feed every stream.
    #[must_use]
    pub fn slots_needed(&self) -> usize {
        self.streams
            .iter()
            .map(|stream| stream.slot as usize + 1)
            .max()
            .unwrap_or(0)
    }

    /// ⛔ **Puts every stream back where the playhead is**, abandoning what it
    /// had read ahead.
    ///
    /// ⛔ **For a bank that has just been replaced.** Growing the bank hands the
    /// engine brand-new, empty rings, and the streams' own cursors would still
    /// be wherever the old read-ahead had reached — so adding a track while
    /// rolling skipped up to a ring's worth of audio on **every** track at once.
    /// Found by the Phase Gate review.
    pub fn rewind(&mut self, bank: &PlayerBank) {
        let at = self.cursor;
        self.seek(bank, at);
    }

    /// ⛔ **Moves every stream to a new position**, abandoning the read-ahead.
    ///
    /// ⚠ Called when the playhead jumps, and when playback starts. See
    /// `wavelyne_audio::player` for why nothing is cleared.
    pub fn seek(&mut self, bank: &PlayerBank, frame: u64) {
        self.cursor = frame;
        for stream in &mut self.streams {
            stream.next_frame = frame;
        }
        bank.seek_all();
    }

    /// ⛔ **Abandons the notes as well** — TASK-053A's other half.
    ///
    /// ⚠ A separate function rather than a second argument to [`Self::seek`],
    /// because the two banks are held separately and a caller that has only one
    /// of them must still be able to seek. A seek that moved the audio and left
    /// the notes would play the bar the producer left, over the bar they went to.
    pub fn seek_notes(&mut self, bank: &NoteBank, position: u64) {
        for stream in &mut self.streams {
            stream.notes_to = position;
        }
        // ⛔⛔ **EVERY SEEK IS A NEW PASS, AND THAT IS WHAT MAKES B5-2's CHANCE
        // VARY INSIDE A LOOP BRACE.**
        //
        // ▶ `Note::plays_at` is keyed on the timeline subtick, which a loop
        // rewinds to the same value every time round — so without this a hat at
        // `chance: 50` was present on every pass or absent on every pass, for as
        // long as the loop ran.
        //
        // ⚠ **Here rather than anywhere else**, because a seek is exactly where
        // the queued events are abandoned (`bank.seek_all()` below). A pass that
        // changed at any other moment could put a note's ON in one pass and its
        // OFF in the next, which is a stuck note.
        self.note_pass = self.note_pass.wrapping_add(1);
        bank.seek_all();
    }

    /// ⛔ **Pushes every note between `position` and `ahead` into the rings** —
    /// the half of TASK-053A that was carried.
    ///
    /// ⛔ **Under the project's lock, in SUBTICKS, and once each.** The clips
    /// and the patterns live behind the lock; the events do not need a tempo map
    /// at all, because a note's place is musical — see `wavelyne_audio::notes`.
    ///
    /// ⚠ `ahead` is how far to look; the caller decides, and the worker's own
    /// tick rate decides what is generous. Anything already pushed is skipped
    /// through each stream's own high-water mark.
    pub fn plan_notes(&mut self, project: &Project, bank: &NoteBank, position: u64, ahead: u64) {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        // ⛔ **A JUMP IS A SEEK, NOT A CATCH-UP**, exactly as the sample player
        // treats one: pushing everything between where the playhead was and
        // where it now is would play the intervening bars all at once.
        //
        // ⚠ **Against the last POSITION, not against how far ahead the notes
        // have been pushed.** Written the other way first, and
        // `a_note_is_pushed_once_however_often_the_worker_runs` said so: the
        // high-water mark is a beat ahead of the playhead by design, so every
        // pass read as a backwards jump and re-sent the whole beat — twenty
        // note-ons for one hit within half a second.
        //
        // ⚠ One beat of tolerance, in the project's own ticks, so no tempo
        // arithmetic is needed and a pass that runs late is not a seek.
        let tolerance = u64::from(project.ppq()) * PER;
        if position < self.note_cursor || position > self.note_cursor.saturating_add(tolerance) {
            self.seek_notes(bank, position);
        }
        self.note_cursor = position;

        // ⚠ A copy, because the loop below borrows `self.streams` mutably and
        // `reads` borrows `self`. Three words per offline render.
        let reading = self.reading.clone();
        for stream in &mut self.streams {
            // ⛔ Same filter as `plan`, and for the same reason: an inaudible
            // track's instrument renders into a channel multiplied by zero.
            if reading
                .as_ref()
                .is_some_and(|allowed| !allowed.contains(&stream.track))
            {
                continue;
            }
            let from = stream.notes_to.max(position);
            let to = ahead.max(from);
            if to == from {
                continue;
            }

            let mut events: Vec<NoteEvent> = Vec::new();
            // ⛔ **One tick earlier than the window, because a note's OFF can
            // be the last thing a clip does.** A note that runs to its clip's
            // end has its *off* at exactly `end_tick` — and a clip that ends
            // there does not overlap a window that starts there, so the query
            // would not return it and the note would never stop. ⚠ Found by
            // the Phase Gate 5 review, which is also how the whole event-window
            // rule came to be re-derived.
            let first_tick = (from / PER).saturating_sub(1);
            for clip in project.clips_between(stream.track, first_tick, to.div_ceil(PER)) {
                if clip.muted {
                    continue;
                }
                let ClipContent::Midi {
                    source_id,
                    transpose_semis,
                } = clip.content
                else {
                    continue;
                };
                let Some(source) = project.midi_source(source_id) else {
                    continue;
                };
                let clip_end = clip.end_tick();
                // ⚠ **`values()` rather than `notes_in_time_order`**, and
                // deliberately: that function exists because *"a scheduler that
                // walked it directly would emit note-ons out of time"* — but
                // this one emits an OFF as well as an ON, and an off's time is
                // not its note's start. Sorting the finished events by subtick
                // is the only order that is right, and it makes the source's own
                // order irrelevant.
                for note in source.notes.values() {
                    // ⛔ **The pattern's tick, placed on the timeline.**
                    // `content_offset_ticks` is what a trim from the left moved,
                    // so a trimmed clip plays the notes it shows rather than the
                    // ones it used to start with.
                    let Some(into_clip) = note.start_tick.checked_sub(clip.content_offset_ticks)
                    else {
                        continue;
                    };
                    let at = clip.start_tick.saturating_add(into_clip);
                    if at >= clip_end {
                        continue;
                    }
                    // ⚠ **The note stops where the CLIP does**, however long the
                    // pattern says it is: a note running past its clip is a note
                    // a producer trimmed away and can still hear.
                    let ends = at.saturating_add(note.length_ticks.max(1)).min(clip_end);
                    let (on, off) = (at * PER, ends * PER);
                    // ⚠ **An early-out only, and it has to agree with the two
                    // checks below.** It used to be `off <= from || on >= to`,
                    // which was the old whole-note-pair rule — and it skipped
                    // every note whose *off* landed exactly on the boundary the
                    // pass before, so a note-off could never be pushed at all.
                    if !(from..to).contains(&on) && !(from..to).contains(&off) {
                        continue;
                    }
                    // ⛔ **Transposed by the PLACEMENT, not by the pattern** —
                    // `ClipContent::Midi::transpose_semis`. Two clips of one
                    // pattern can sit a fifth apart, which is the whole reason
                    // the field is on the clip.
                    let Ok(pitch) = u8::try_from(
                        i32::from(note.pitch).saturating_add(i32::from(transpose_semis)),
                    ) else {
                        // ⚠ Transposed off the keyboard: dropped, never wrapped.
                        // A note that wrapped from 127 to 0 is a bass note where
                        // a cymbal was.
                        continue;
                    };
                    if pitch > wavelyne_audio::notes::MAX_PITCH {
                        continue;
                    }
                    // ⛔⛔ **B5-2, AND IT IS ASKED BEFORE EITHER EVENT.** ▶ The
                    // on and the off are pushed by the two `if`s below, which
                    // can fall in DIFFERENT PASSES for a note longer than one
                    // look-ahead. A coin tossed twice would give *note-on, no
                    // note-off* one time in four — a stuck note on the audio
                    // thread. ⚠ `Note::plays_at` is a pure function of the note
                    // and its subtick, so both passes get the same answer; see
                    // its doc for the whole argument.
                    if !note.plays_at(on, self.note_pass) {
                        continue;
                    }
                    // ⛔ **AN EVENT IS PUSHED WHEN ITS OWN SUBTICK IS IN THE
                    // WINDOW, AND ONLY THEN.** The windows are disjoint and
                    // advance, so each event goes in exactly once — and
                    // everything pushed in a pass is inside it, so the ring
                    // stays in time order.
                    //
                    // ⛔ **The off used to be pushed unconditionally**, which
                    // was two bugs at once: a note whose end lay past the
                    // look-ahead was re-pushed fifty times a second, and its
                    // far-future subtick sat at the HEAD of the ring — where
                    // `drain_until` stops on the first event past the span. One
                    // whole note at the top of a bar blocked every note behind
                    // it until the playhead reached its end. Found by the Phase
                    // Gate 5 review.
                    if (from..to).contains(&on) {
                        // ⛔ **B5-3.** ⚠ `struck_at`, not `velocity`: the
                        // deviation is decided from the same coordinate, so a
                        // bounce is reproducible and two peers hear one take.
                        events.push(NoteEvent::on(on, pitch, note.struck_at(on, self.note_pass)));
                    }
                    if (from..to).contains(&off) {
                        events.push(NoteEvent::off(off, pitch));
                    }
                }
            }

            // ⛔ **In time order, because a ring is a queue.** The clips come
            // back in start order and the notes inside one do not, so a pattern
            // whose second note starts before its first ends would arrive with
            // its events interleaved wrongly.
            events.sort_by_key(|event| event.at_subtick);
            if let Some(ring) = bank.ring(stream.slot as usize) {
                // ⛔ **A window is consumed only when it FITS.** Advancing the
                // high-water mark past events the ring had no room for would
                // lose them for ever — a note-on with no off, or an off with no
                // on. ⚠ Leaving the mark alone retries the same window next
                // pass, by which time the callback has drained.
                if events.len() > ring.room() {
                    continue;
                }
                ring.push(&events);
            }
            stream.notes_to = to;
        }
    }

    /// ⛔ **Decides what every stream should play next.** Under the project's
    /// lock, and nothing here touches a disk — see [`Wanted`].
    ///
    /// `position_frame` is where the engine says the playhead actually is. ⚠ A
    /// jump past [`SEEK_TOLERANCE_FRAMES`] re-seeds rather than trying to catch
    /// up, because catching up would play the intervening audio at speed.
    #[must_use]
    pub fn plan(
        &mut self,
        project: &Project,
        bank: &PlayerBank,
        position_frame: u64,
    ) -> Vec<Wanted> {
        let drift = position_frame as i64 - self.cursor as i64;
        if drift.abs() > SEEK_TOLERANCE_FRAMES {
            self.seek(bank, position_frame);
        } else {
            self.cursor = position_frame;
        }

        let mut wanted = Vec::new();
        for stream in &self.streams {
            // ⛔⛔ **An offline render reads only what can be heard.** See
            // [`Self::reading`]: live playback is always `None` here, and an
            // offline render's audibility is fixed for its whole length.
            if !self.reads(stream.track) {
                continue;
            }
            let Some(ring) = bank.ring(stream.slot as usize) else {
                continue;
            };
            // ⚠ One chunk per track per pass, so a track with a long clip
            // cannot starve the others — see `CHUNK_FRAMES`.
            // ⛔ **Frames, because `CHUNK_FRAMES` is frames.** `room()` is
            // samples; comparing the two directly would have let a pass start
            // with half the room it needs and push a truncated chunk.
            if ring.room_frames() < CHUNK_FRAMES {
                continue;
            }
            wanted.push(self.plan_one(project, stream));
        }
        wanted
    }

    /// What one stream should play next.
    fn plan_one(&self, project: &Project, stream: &Stream) -> Wanted {
        let ppq = project.ppq();
        let tempo = project.tempo_map();
        let from_frame = stream.next_frame;

        #[allow(clippy::cast_precision_loss)]
        let seconds = from_frame as f64 / f64::from(self.sample_rate);
        let tick = wavelyne_project::timeline::tick_at(seconds, ppq, tempo);

        // ⛔ **THE COMP DECIDES WHICH TAKE IS HEARD** — TASK-059.
        //
        // ⛔ **A comp is a list of CHOICES, not a copy.** Every take stays where
        // it was recorded; what changes is which lane this tick plays. A track
        // whose comp says nothing about this tick plays whatever is here in the
        // ordinary way, which is what every session that has never been comped
        // is. See `takes::comp_at`.
        //
        // ⚠ `comp_at` is the ONE answer, and the arrangement's take lanes draw
        // from it too — § 5.
        let chosen = project
            .track(stream.track)
            .and_then(|track| wavelyne_project::takes::comp_at(&track.comp, tick));

        // ⚠ A one-tick window: what is playing *now*. The clip's own end
        // decides how much of this chunk it covers.
        // ⛔ **With nothing chosen, the LOWEST lane plays** — TASK-060.
        //
        // ⛔ A producer who cleared the comp over stacked takes must hear the
        // same take every time. Taking whichever the index happened to return
        // first would make what is heard depend on map order — and a shadow
        // take could surface without anybody choosing it, which is exactly what
        // F-13 says must never happen.
        let covering = project
            .clips_between(stream.track, tick, tick.saturating_add(1))
            .into_iter()
            .filter(|clip| {
                !clip.muted
                    && matches!(clip.content, ClipContent::Audio { .. })
                    && chosen.is_none_or(|lane| clip.take_lane == lane)
            })
            .min_by_key(|clip| clip.take_lane);

        let Some(clip) = covering else {
            return Wanted {
                slot: stream.slot,
                // ⛔ **Silence is written, not skipped.** A gap between clips is
                // part of the timeline, and a stream that only pushed audio
                // would run ahead of the playhead by the length of every
                // silence — so every clip after the first gap would play early.
                frames: self.silence_frames(project, stream.track, tick, from_frame),
                clip: None,
                crossfade: None,
            };
        };

        // ⚠ A MIDI clip on an audio track is a project that is already
        // inconsistent; it writes silence rather than stopping the transport.
        // `piece_of` refuses it too — this is the early exit that keeps the
        // chunk length honest.
        if !matches!(clip.content, ClipContent::Audio { .. }) {
            return Wanted {
                slot: stream.slot,
                frames: CHUNK_FRAMES,
                clip: None,
                crossfade: None,
            };
        }

        let end_frame = self.frame_at(project, clip.end_tick());
        let remaining = end_frame.saturating_sub(from_frame) as usize;
        // ⚠ At least one frame, so a clip whose last tick has already passed
        // still makes progress rather than spinning on a zero-length chunk.
        let frames = remaining.clamp(1, CHUNK_FRAMES);
        // ⚠ Where this chunk ENDS, in ticks — a chunk is about 170 of them at
        // 120 BPM, and a seam anywhere inside it needs its crossfade. See
        // `seam_at`.
        #[allow(clippy::cast_precision_loss)]
        let end_seconds =
            from_frame.saturating_add(frames as u64) as f64 / f64::from(self.sample_rate);
        let end_of_chunk = wavelyne_project::timeline::tick_at(end_seconds, ppq, tempo);

        Wanted {
            slot: stream.slot,
            frames,
            clip: self.piece_of(project, clip, from_frame),
            // ⚠ **The chunk's whole tick span**, not just its first tick —
            // see `seam_at`.
            crossfade: self.seam_at(
                project,
                stream.track,
                tick,
                end_of_chunk,
                from_frame,
                chosen,
            ),
        }
    }

    /// ⛔ **One clip, worked out into everything the renderer needs.**
    ///
    /// ⚠ **One function, two callers**: the take that is playing and the take
    /// on the other side of a comp seam. Two copies of this would be two places
    /// the content offset, the fades and the envelope could drift apart — and
    /// the offset in particular is the rule a split sounds wrong without.
    fn piece_of(&self, project: &Project, clip: &Clip, from_frame: u64) -> Option<Piece> {
        let ClipContent::Audio {
            source_id,
            source_start_frame,
            reversed,
            ..
        } = clip.content
        else {
            return None;
        };
        let clip_start_frame = self.frame_at(project, clip.start_tick);
        let end_frame = self.frame_at(project, clip.end_tick());
        let into_clip = from_frame.saturating_sub(clip_start_frame);
        let source = project.audio_source(source_id);

        // ⛔ **The file's own offset, at the SESSION's rate** — carried from
        // TASK-053A. `source_start_frame` is a position in the FILE, and the
        // file need not be at the session's rate; adding a session frame to a
        // file frame is what made a 44.1 kHz sample play sharp.
        let start_at_session = source.map_or(source_start_frame, |source| {
            at_session_rate(source_start_frame, source.sample_rate, self.sample_rate)
        });

        // ⛔ **How much material there is to repeat** — `Clip::loop_enabled`.
        //
        // ⚠ **From the source's own length**, minus where the clip starts in
        // it. A clip trimmed from the left loops the part it plays, which is
        // what a producer means by looping a trimmed clip.
        let material = source.map_or(0, |source| {
            at_session_rate(source.frames, source.sample_rate, self.sample_rate)
                .saturating_sub(start_at_session)
        });
        let loop_frames = if clip.loop_enabled && material >= MIN_LOOP_FRAMES {
            material
        } else {
            0
        };

        Some(Piece {
            source: source_id,
            path: source.and_then(|source| source.path.clone()),
            // ⛔ `source_start_frame` is what honours a trimmed clip. Without it
            // a split replays its material from the beginning, which is what a
            // split sounds like when it is wrong.
            read_from: start_at_session.saturating_add(into_clip),
            loop_frames,
            loop_from: start_at_session,
            session_rate: self.sample_rate,
            into_clip,
            clip_frames: end_frame.saturating_sub(clip_start_frame),
            gain: wavelyne_audio::mixer::db_to_linear(clip.gain_db),
            reversed,
            dc_offset: clip.dc_offset,
            // ⚠ Ticks to frames HERE, under the project's lock, because that is
            // where the tempo map is. A renderer that converted would need the
            // map on the far side of the lock this whole shape exists to give
            // back.
            envelope: clip
                .gain_points
                .iter()
                .map(|point| {
                    (
                        self.frame_at(project, clip.start_tick.saturating_add(point.tick))
                            .saturating_sub(clip_start_frame),
                        point.gain,
                    )
                })
                .collect(),
            fade_in_frames: self.fade_frames(project, clip.start_tick, clip.fade_in.length_ticks),
            fade_out_frames: self.fade_frames(project, clip.start_tick, clip.fade_out.length_ticks),
        })
    }

    /// ⛔ **The other take across a comp seam, if this chunk is on one** —
    /// TASK-059.
    ///
    /// ⛔ **A real crossfade needs BOTH takes.** Fading one out and the other in
    /// on a single stream would duck the level at every seam, which is audible
    /// on anything sustained — a held note, a room tone, a pad. Both are read
    /// here, on the worker, and mixed before the ring.
    ///
    /// ⚠ `None` is the ordinary case: no comp, no seam nearby, or the take on
    /// the other side is not there to read.
    fn seam_at(
        &self,
        project: &Project,
        track: TrackId,
        tick: u64,
        end_tick: u64,
        from_frame: u64,
        chosen: Option<u32>,
    ) -> Option<Crossfade> {
        let held = project.track(track)?;
        let crossfade_ticks = held.comp_crossfade_ticks;
        if crossfade_ticks == 0 || held.comp.is_empty() {
            return None;
        }
        let chosen = chosen?;

        // ⚠ The seam nearest this CHUNK, within half a crossfade either side —
        // which is what makes the fade CENTRED on the join rather than starting
        // at it. A fade that started at the seam would be one take at full
        // level up to the join and a ramp after it: audibly lopsided.
        //
        // ⛔ **The chunk's whole span, not its first tick.** A chunk is 4 096
        // frames — about 170 ticks at 120 BPM — and the default crossfade is 30,
        // so a window of ±15 ticks around the chunk's START missed roughly five
        // seams in six. Those chunks rendered straight through the join as a
        // hard cut: the click TASK-059 exists to remove, on most of the seams a
        // producer makes. Found by the Phase Gate 5 review.
        let half = crossfade_ticks / 2;
        let seam = wavelyne_project::takes::seams(&held.comp)
            .into_iter()
            .find(|seam| end_tick + half >= *seam && *seam + half >= tick)?;

        // ⚠ The lane on the far side. `comp_at(seam)` is the incoming one, so
        // the outgoing is whatever is a tick before it.
        let incoming = wavelyne_project::takes::comp_at(&held.comp, seam)?;
        let outgoing = wavelyne_project::takes::comp_at(&held.comp, seam.saturating_sub(1))?;
        let far = if chosen == incoming {
            outgoing
        } else {
            incoming
        };
        if far == chosen {
            return None;
        }

        let other = project
            .clips_between(track, tick, tick.saturating_add(1))
            .into_iter()
            .find(|clip| {
                !clip.muted
                    && clip.take_lane == far
                    && matches!(clip.content, ClipContent::Audio { .. })
            })?;

        let piece = self.piece_of(project, other, from_frame)?;
        let from_tick = seam.saturating_sub(half);
        Some(Crossfade {
            other: piece,
            from_frame: self.frame_at(project, from_tick),
            // ⚠ At least one frame: a crossfade of zero frames would divide by
            // zero, and a seam shorter than a sample is a hard cut anyway.
            length_frames: self.fade_frames(project, from_tick, crossfade_ticks).max(1),
            chunk_frame: from_frame,
            rising: chosen == incoming,
        })
    }

    /// The timeline frame a tick falls on.
    fn frame_at(&self, project: &Project, tick: u64) -> u64 {
        let seconds =
            wavelyne_project::timeline::seconds_at(tick, project.ppq(), project.tempo_map());
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let frame = (seconds * f64::from(self.sample_rate)) as u64;
        frame
    }

    /// A fade's length in frames.
    fn fade_frames(&self, project: &Project, at_tick: u64, length_ticks: u64) -> u64 {
        if length_ticks == 0 {
            return 0;
        }
        self.frame_at(project, at_tick.saturating_add(length_ticks))
            .saturating_sub(self.frame_at(project, at_tick))
    }

    /// How many frames of silence to write before the next clip starts.
    fn silence_frames(
        &self,
        project: &Project,
        track: TrackId,
        tick: u64,
        from_frame: u64,
    ) -> usize {
        // ⚠ Look ahead by one chunk's worth of ticks, so a clip starting
        // inside this chunk is not overrun with silence.
        let ahead_tick = {
            #[allow(clippy::cast_precision_loss)]
            let seconds = (from_frame + CHUNK_FRAMES as u64) as f64 / f64::from(self.sample_rate);
            wavelyne_project::timeline::tick_at(seconds, project.ppq(), project.tempo_map())
        };
        let next_start = project
            .clips_between(track, tick, ahead_tick.max(tick + 1))
            .into_iter()
            .filter(|clip| clip.start_tick > tick)
            .map(|clip| clip.start_tick)
            .min();

        match next_start {
            None => CHUNK_FRAMES,
            Some(start) => (self.frame_at(project, start).saturating_sub(from_frame) as usize)
                .clamp(1, CHUNK_FRAMES),
        }
    }

    /// ⛔ **Reads the files and fills the rings.** No project lock is held here.
    pub fn render(&mut self, wanted: &[Wanted], bank: &PlayerBank) {
        for item in wanted {
            let Some(ring) = bank.ring(item.slot as usize) else {
                continue;
            };
            let frames = item.frames.min(CHUNK_FRAMES);
            if frames == 0 {
                continue;
            }
            self.render_one(item, frames);
            let taken = ring.push(&self.chunk[..frames * PLAYER_CHANNELS]);
            if let Some(stream) = self.streams.iter_mut().find(|s| s.slot == item.slot) {
                // ⛔ **The ring counts samples and a stream counts frames.**
                // The one conversion, in the one place — forgetting it advances
                // the read-ahead at twice the speed of the audio, and every clip
                // after the first would play early.
                stream.next_frame += (taken / PLAYER_CHANNELS) as u64;
            }
        }
    }

    /// Renders one chunk into [`Self::chunk`], interleaved.
    fn render_one(&mut self, item: &Wanted, frames: usize) {
        for sample in self.chunk.iter_mut().take(frames * PLAYER_CHANNELS) {
            *sample = 0.0;
        }
        let Some(index) = self.streams.iter().position(|s| s.slot == item.slot) else {
            return;
        };
        let Some(piece) = item.clip.as_ref() else {
            return;
        };
        Self::fill(
            &mut self.streams[index].open,
            piece,
            frames,
            &mut self.interleaved,
            &mut self.chunk,
        );

        // ⛔ **A comp seam is a real crossfade** — TASK-059. Both takes are
        // read and mixed HERE, on the worker: fading one out and the other in on
        // a single stream would duck the level at every seam, which is audible
        // on anything sustained.
        let Some(seam) = item.crossfade.as_ref() else {
            return;
        };
        for sample in self.blend.iter_mut().take(frames * PLAYER_CHANNELS) {
            *sample = 0.0;
        }
        Self::fill(
            &mut self.streams[index].other,
            &seam.other,
            frames,
            &mut self.interleaved,
            &mut self.blend,
        );

        for frame in 0..frames {
            let at = seam.chunk_frame.saturating_add(frame as u64);
            #[allow(clippy::cast_precision_loss)]
            let across = ((at.saturating_sub(seam.from_frame)) as f32 / seam.length_frames as f32)
                .clamp(0.0, 1.0);
            // ⛔ **EQUAL POWER, not equal amplitude.** Two takes of one line are
            // partly correlated and partly not; a linear crossfade dips by up to
            // 3 dB in the middle of every seam, which is exactly the artefact
            // this whole feature exists to avoid.
            let rising = across.sqrt();
            let falling = (1.0 - across).sqrt();
            let (here, there) = if seam.rising {
                (rising, falling)
            } else {
                (falling, rising)
            };
            // ⛔ **The SAME pair of gains on both channels.** A crossfade is a
            // time gesture, not a pan: computing it per lane would be identical
            // arithmetic twice, and getting it not-identical would swing the
            // image across every seam.
            for lane in 0..PLAYER_CHANNELS {
                let at = frame * PLAYER_CHANNELS + lane;
                self.chunk[at] = self.chunk[at] * here + self.blend[at] * there;
            }
        }
    }

    /// ⛔ **Reads one piece into `out`**, placed in stereo with its gains
    /// applied.
    ///
    /// ⚠ **One function, two callers** — the take that is playing and the take
    /// on the other side of a seam. `open` is the caller's own handle, kept
    /// between passes: reopening a `.wav` per chunk would be a file open per
    /// 85 ms per take.
    fn fill(
        open: &mut Option<(AudioSourceId, Source)>,
        piece: &Piece,
        frames: usize,
        interleaved: &mut [f32],
        out: &mut [f32],
    ) {
        // ⛔ **A source whose file has moved plays silence and does not stop the
        // transport.** The project still opens and the clip draws as missing —
        // see `AudioSource`. One moved sample must never stop a session.
        let Some(path) = piece.path.as_ref() else {
            return;
        };
        if open.as_ref().map(|(id, _)| *id) != Some(piece.source) {
            // ⛔ **Opened at the SESSION's rate** — carried from TASK-053A.
            // Everything past this point is in session frames; a 44.1 kHz file
            // in a 48 kHz session played sharp until the conversion moved behind
            // this read. See `wavelyne_explorer::resample`.
            match Source::open_at(PathBuf::from(path), piece.session_rate) {
                Ok(opened) => *open = Some((piece.source, opened)),
                // ⚠ Unreadable is silence, for the same reason as missing.
                Err(_) => return,
            }
        }
        let Some((_, source)) = open.as_mut() else {
            return;
        };

        let channels = source.channels() as usize;
        if channels == 0 {
            return;
        }

        // ⛔ **READ AND DOWNMIX IN PIECES THE SCRATCH CAN HOLD.**
        //
        // ⛔ **The scratch is two channels wide and a file is not.** A `.wav`
        // may declare up to `MAX_CHANNELS`, and this used to slice
        // `interleaved[..frames * channels]` — which for a six-channel stem is
        // three times the buffer. The non-looping path clamped and played 28 ms
        // of every 85 ms as silence; the looping path added by TASK-053A's carry
        // did not clamp at all and panicked the worker thread, taking every
        // track's playback with it for the rest of the session. Both found by
        // the Phase Gate 5 review.
        //
        // ⚠ A pass per `per_pass` frames costs one extra seek per 85 ms of
        // audio on a stereo file — which is none, because a stereo chunk fits in
        // one pass.
        let per_pass = (interleaved.len() / channels).max(1);
        let mut done = 0;
        while done < frames {
            let run = per_pass.min(frames - done);
            let taken = Self::read_run(source, piece, done, run, channels, interleaved);
            if taken == 0 {
                break;
            }
            Self::place(piece, done, taken, channels, interleaved, out);
            done += taken;
        }
    }

    /// ⛔ **One pass of a piece's samples, in OUTPUT order.**
    ///
    /// Answers how many frames were written into `interleaved`. ⚠ Zero means
    /// the source ran out, which is silence rather than an error — a clip longer
    /// than its material plays to its end.
    fn read_run(
        source: &mut Source,
        piece: &Piece,
        done: usize,
        run: usize,
        channels: usize,
        interleaved: &mut [f32],
    ) -> usize {
        let into = &mut interleaved[..run * channels];

        // ⛔ **A LOOPING CLIP WRAPS BACK TO ITS MATERIAL'S START** —
        // `Clip::loop_enabled`, which nothing read until Phase 5.
        //
        // ⚠ **A pass can straddle the wrap**, so it is read in as many pieces
        // as it crosses. Reading one and leaving the rest would be a gap at
        // every repeat, which is the shape a loop is heard as when it is wrong.
        if piece.loop_frames > 0 && !piece.reversed {
            let mut filled = 0;
            while filled < run {
                let at = piece.into_clip.saturating_add((done + filled) as u64) % piece.loop_frames;
                let piece_run = ((piece.loop_frames - at) as usize).min(run - filled);
                let taken = source
                    .read_at(
                        piece.loop_from.saturating_add(at),
                        &mut into[filled * channels..(filled + piece_run) * channels],
                    )
                    .unwrap_or(0);
                if taken == 0 {
                    break;
                }
                filled += taken;
            }
            return filled;
        }

        // ⛔ **Reversed reads from the OTHER END, and flips what it read.**
        // Non-destructive: the file is untouched and the clip carries a flag —
        // see `ClipContent::Audio::reversed`. ⚠ The output frames of a pass map
        // to one contiguous source range, backwards; each pass flips its own.
        if piece.reversed {
            let base = piece.read_from.saturating_sub(piece.into_clip);
            let ends = piece
                .clip_frames
                .saturating_sub(piece.into_clip.saturating_add(done as u64));
            let from = base.saturating_add(ends.saturating_sub(run as u64));
            let taken = source.read_at(from, into).unwrap_or(0).min(run);
            // ⚠ By FRAME, not by sample: reversing an interleaved buffer
            // sample-by-sample swaps the channels as well as the time.
            for frame in 0..taken / 2 {
                let (low, high) = (frame * channels, (taken - 1 - frame) * channels);
                for channel in 0..channels {
                    into.swap(low + channel, high + channel);
                }
            }
            return taken;
        }

        source
            .read_at(piece.read_from.saturating_add(done as u64), into)
            .unwrap_or(0)
            .min(run)
    }

    /// ⛔ **Downmix, clip gain, envelope and both fades — one pass of them.**
    ///
    /// ⚠ Every one is a multiply the callback would otherwise do per sample,
    /// and all of them are known off the audio thread.
    fn place(
        piece: &Piece,
        done: usize,
        taken: usize,
        channels: usize,
        interleaved: &[f32],
        out: &mut [f32],
    ) {
        for frame in 0..taken {
            let source = frame * channels;
            // ⛔ **A mono source goes to BOTH sides at unity.**
            //
            // ⚠ Not at −3 dB. Where a mono clip *sits* in the image is the
            // strip's pan, and the strip pans a mono source with the constant
            // power law — see `wavelyne_audio::graph::PanLaw`. Attenuating here as
            // well would place it twice, which is the 3-dB-per-bus bug the two
            // laws exist to prevent.
            let (mut left, mut right) = if channels == 1 {
                (interleaved[source], interleaved[source])
            } else {
                (interleaved[source], interleaved[source + 1])
            };
            if channels > PLAYER_CHANNELS {
                // ⛔ **More channels than Wavelyne has, folded into the pair.**
                //
                // ⚠ Channels 0 and 1 ARE the stereo pair — that is what every
                // interleaved format says they are — and everything past them
                // joins both sides at equal power. A six-channel stem in a
                // two-channel product has to lose something; losing it evenly is
                // honest, and guessing a surround matrix would be inventing a
                // mix nobody made. ▶ What it replaced averaged all six into one
                // number and called it playback.
                let mut extra = 0.0_f32;
                for channel in PLAYER_CHANNELS..channels {
                    extra += interleaved[source + channel];
                }
                #[allow(clippy::cast_precision_loss)]
                let share = extra / (channels - PLAYER_CHANNELS) as f32;
                left += share * core::f32::consts::FRAC_1_SQRT_2;
                right += share * core::f32::consts::FRAC_1_SQRT_2;
            }

            let at = piece.into_clip + (done + frame) as u64;
            // ⛔ **One scale for both channels.** A clip's gain, its envelope and
            // its fades are all time gestures; applying them per lane would be
            // the same multiply twice, and any drift between the two would move
            // the image rather than the level.
            //
            // ⛔ **The envelope multiplies, it does not replace.** The clip's
            // fixed gain, its envelope and the track's automation are three
            // different controls — see `Clip::gain_points`.
            let scale = piece.gain
                * envelope_at(&piece.envelope, at)
                * fade_at(
                    at,
                    piece.clip_frames,
                    piece.fade_in_frames,
                    piece.fade_out_frames,
                );
            let slot = (done + frame) * PLAYER_CHANNELS;
            // ⛔ **DC comes off the SAMPLE, before every gain.** See
            // `Piece::dc_offset`.
            out[slot] = (left - piece.dc_offset) * scale;
            out[slot + 1] = (right - piece.dc_offset) * scale;
        }
    }
}

/// ⛔ **A frame count at one rate, as a frame count at another.**
///
/// ⚠ **One function, three callers** — the clip's start in its source, the
/// source's own length, and the loop's length. Three copies of a rounding rule
/// is three places for a 44.1 kHz sample to end up one frame short of where the
/// loop expects it. ⚠ Equal rates pass straight through, which is the
/// overwhelmingly common case and must cost nothing.
fn at_session_rate(frames: u64, source_rate: u32, session_rate: u32) -> u64 {
    // ⛔ **It has to agree with `Resampler::new` about what gets converted.**
    // The resampler refuses a ratio outside `MAX_RATIO` and the source then
    // reads at the file's own rate — so scaling here anyway would break the
    // *"everything past this point is in session frames"* invariant the whole
    // change rests on, for exactly the files that are already odd.
    if wavelyne_explorer::resample::Resampler::new(source_rate, session_rate).is_none() {
        return frames;
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    {
        (frames as f64 * f64::from(session_rate) / f64::from(source_rate)) as u64
    }
}

/// ⛔ **The envelope's gain at a frame into the clip.**
///
/// ⚠ **Linear between points, flat outside them.** A curve that fell to
/// silence before its first point would make every envelope start with a fade
/// nobody drew; holding the first value is what a producer means by *"from
/// here"*.
///
/// ⚠ An empty envelope is unity, so a clip nobody has drawn on is untouched.
fn envelope_at(points: &[(u64, f32)], at: u64) -> f32 {
    let Some(first) = points.first() else {
        return 1.0;
    };
    if at <= first.0 {
        return first.1;
    }
    // ⚠ A linear scan, and that is the right shape here: the bound is
    // `MAX_GAIN_POINTS` and a chunk walks forwards through a handful of them.
    let mut previous = *first;
    for point in points.iter().skip(1) {
        if at <= point.0 {
            let span = point.0.saturating_sub(previous.0);
            if span == 0 {
                return point.1;
            }
            #[allow(clippy::cast_precision_loss)]
            let progress = (at - previous.0) as f32 / span as f32;
            return previous.1 + (point.1 - previous.1) * progress;
        }
        previous = *point;
    }
    previous.1
}

/// The fade multiplier at a frame into a clip.
///
/// ⚠ **Equal power, not linear.** A linear crossfade dips in the middle, which
/// is audible as a hole on every join — the reason `FadeCurve::EqualPower` is
/// what the arrangement's fade drag commits.
#[must_use]
fn fade_at(at: u64, length: u64, fade_in: u64, fade_out: u64) -> f32 {
    let mut gain = 1.0_f32;
    if fade_in > 0 && at < fade_in {
        #[allow(clippy::cast_precision_loss)]
        let progress = at as f32 / fade_in as f32;
        gain *= progress.clamp(0.0, 1.0).sqrt();
    }
    if fade_out > 0 && length > 0 {
        let from = length.saturating_sub(fade_out);
        if at >= from {
            // ⚠ **Saturating**, because `at` can be past `length`. A comp
            // crossfade renders the FAR take for as many frames as the chosen
            // one needs, and the far take can be the shorter of the two — so
            // this subtracted with overflow (a panic under test, a wrap in
            // release that clamped to 1.0 and dropped the far take's fade-out).
            // Found by the Phase Gate 5 review.
            #[allow(clippy::cast_precision_loss)]
            let progress = length.saturating_sub(at) as f32 / fade_out as f32;
            gain *= progress.clamp(0.0, 1.0).sqrt();
        }
    }
    gain
}

#[cfg(test)]
mod tests {
    use super::*;

    use wavelyne_project::project::Project;
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId};
    use std::io::Write;

    /// A float32 `.wav` of a constant value, so a rendered block can be checked
    /// against a number rather than against a shape.
    fn tone(path: &std::path::Path, frames: u32, value: f32) {
        let data = frames * 4;
        let mut file = std::fs::File::create(path).expect("creates");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16_u32.to_le_bytes()).unwrap();
        file.write_all(&3_u16.to_le_bytes()).unwrap();
        file.write_all(&1_u16.to_le_bytes()).unwrap();
        file.write_all(&48_000_u32.to_le_bytes()).unwrap();
        file.write_all(&(48_000_u32 * 4).to_le_bytes()).unwrap();
        file.write_all(&4_u16.to_le_bytes()).unwrap();
        file.write_all(&32_u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data.to_le_bytes()).unwrap();
        for _ in 0..frames {
            file.write_all(&value.to_le_bytes()).unwrap();
        }
    }

    /// A mono `.wav` whose every sample says which frame it is.
    ///
    /// ⛔ **A constant tone cannot tell you WHERE in a file you are**, and that
    /// is what the read-ahead cursor is for. Every fixture here was a constant
    /// until Phase 7, so a worker that read the file at twice the speed would
    /// have produced exactly the same numbers.
    fn ramp(path: &std::path::Path, frames: u32) {
        let data = frames * 4;
        let mut file = std::fs::File::create(path).expect("creates");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16_u32.to_le_bytes()).unwrap();
        file.write_all(&3_u16.to_le_bytes()).unwrap();
        file.write_all(&1_u16.to_le_bytes()).unwrap();
        file.write_all(&48_000_u32.to_le_bytes()).unwrap();
        file.write_all(&(48_000_u32 * 4).to_le_bytes()).unwrap();
        file.write_all(&4_u16.to_le_bytes()).unwrap();
        file.write_all(&32_u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data.to_le_bytes()).unwrap();
        for frame in 0..frames {
            file.write_all(&(frame as f32 / frames as f32).to_le_bytes())
                .unwrap();
        }
    }

    /// A project with one audio track carrying one clip of a constant tone.
    fn session(name: &str, value: f32) -> (Project, TrackId, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("wavelyne-playback-{name}.wav"));
        let _ = std::fs::remove_file(&path);
        tone(&path, 48_000, value);

        let mut project = Project::new(AuthorId::nil(), "Playback", 0);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");

        let source = AudioSource {
            id: AudioSourceId::new(),
            name: "tone".to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 48_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        // ⚠ One second at 120 BPM is two beats — 1 920 ticks at 960 PPQ.
        project
            .commit(ops::import_audio(source, id, 0, 1_920, "tone"), 2)
            .expect("commits")
            .expect("applies");
        (project, id, path)
    }

    #[test]
    fn a_clips_samples_reach_the_ring() {
        // ⛔ **The claim TASK-053A exists for.** Not "the worker ran" — that is
        // the version that passes while the arrangement is silent. This walks a
        // real project's clip, opens a real file, and asserts the **samples**
        // that come out the other side.
        let (project, track, path) = session("reaches", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        assert_eq!(worker.len(), 1, "the audio track got no stream");

        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let mut out = [0.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(read > 0, "nothing was written for a clip that is playing");
        assert!(
            (out[0] - 0.5).abs() < 1e-3,
            "the clip played {} where the file holds 0.5",
            out[0]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_read_ahead_advances_one_frame_per_frame_across_a_chunk_seam() {
        // ⛔⛔ **THE ONE CONVERSION IN THE STEREO PASS.** A ring counts SAMPLES
        // and a stream counts FRAMES, and `render` divides between them. Drop
        // the division and the worker reads the file at twice the speed: every
        // second chunk of every clip is skipped, and every clip after the first
        // plays early.
        //
        // ⚠ **Nothing caught it.** All 196 tests in this crate and all 15 in
        // `an_arrangement_plays` passed with the division removed, because every
        // fixture was a constant tone — the same number wherever you read it —
        // and every assertion looked at the first chunk. This one uses a ramp,
        // so a sample says which frame it is, and reads across the seam between
        // two chunks where the cursor is used.
        const FRAMES: u32 = 48_000;
        let path = std::env::temp_dir().join("wavelyne-playback-ramp.wav");
        let _ = std::fs::remove_file(&path);
        ramp(&path, FRAMES);

        let mut project = Project::new(AuthorId::nil(), "Ramp", 0);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let source = AudioSource {
            id: AudioSourceId::new(),
            name: "ramp".to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: u64::from(FRAMES),
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        project
            .commit(ops::import_audio(source, id, 0, 1_920, "ramp"), 2)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        // ⚠ Two passes, so the second one starts from the cursor the first
        // moved. One pass could never see this.
        for _ in 0..2 {
            let wanted = worker.plan(&project, &bank, 0);
            worker.render(&wanted, &bank);
        }

        let slot = worker.slot_of(id).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let wanted_frames = CHUNK_FRAMES + 8;
        let mut out = vec![0.0_f32; wanted_frames * PLAYER_CHANNELS];
        let read = ring.pop(&mut out);
        assert_eq!(
            read,
            wanted_frames * PLAYER_CHANNELS,
            "two passes did not fill two chunks"
        );

        // ⛔ **Every frame, in order, at one frame per frame.** The seam is at
        // `CHUNK_FRAMES`; the assertion is over all of it because a cursor that
        // is wrong is wrong everywhere after the first chunk.
        for frame in 0..wanted_frames {
            #[allow(clippy::cast_precision_loss)]
            let expected = frame as f32 / FRAMES as f32;
            let got = out[frame * PLAYER_CHANNELS];
            assert!(
                (got - expected).abs() < 1e-6,
                "frame {frame} played {got} where the file holds {expected}"
            );
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_muted_clip_plays_silence() {
        let (mut project, track, path) = session("muted", 0.8);
        let clip = project.clips_between(track, 0, 10_000)[0].id;
        project
            .commit(ops::set_clip_muted(clip, true), 3)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let mut out = [9.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(read > 0, "a muted clip must still fill the timeline");
        assert!(
            out[..read].iter().all(|sample| sample.abs() < 1e-6),
            "a muted clip was audible"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_source_whose_file_has_moved_plays_silence_and_does_not_stop_anything() {
        // ⛔ Owner-facing rule from `AudioSource`: the project still opens and
        // the clip draws as missing. One moved sample must never stop a session.
        let (project, track, path) = session("moved", 0.9);
        std::fs::remove_file(&path).expect("removes");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let mut out = [9.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(read > 0);
        assert!(out[..read].iter().all(|sample| sample.abs() < 1e-6));
    }

    #[test]
    fn a_gap_between_clips_is_written_as_silence_rather_than_skipped() {
        // ⛔ A stream that only pushed audio would run ahead of the playhead by
        // the length of every silence, and every clip after the first gap would
        // play early.
        let (project, track, path) = session("gap", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());

        // Past the end of the only clip.
        worker.seek(&bank, 96_000);
        let wanted = worker.plan(&project, &bank, 96_000);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        assert!(!ring.is_empty(), "the gap wrote nothing at all");
        let mut out = [9.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(out[..read].iter().all(|sample| sample.abs() < 1e-6));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_track_keeps_its_slot_across_a_rebuild() {
        // ⛔ The slot is what the render plan names. Re-minting them on every
        // commit would swap which stream a channel plays — a click on every
        // fader move, which is the Phase Gate 2 meter-slot defect again.
        let (project, track, path) = session("slots", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let first = worker.slot_of(track);
        worker.reproject(&project);
        assert_eq!(worker.slot_of(track), first);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn ordinary_progress_is_not_treated_as_a_seek() {
        // ⛔ The engine publishes the playhead at frame rate and the worker runs
        // on its own clock, so the two are always a little apart. Treating that
        // as a seek would abandon the read-ahead sixty times a second, and the
        // session would be one long dropout.
        let (project, track, path) = session("drift", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot") as usize;
        let before = bank.ring(slot).expect("ring").generation();
        // A block's worth of ordinary progress.
        let wanted = worker.plan(&project, &bank, 1_024);
        worker.render(&wanted, &bank);
        assert_eq!(
            bank.ring(slot).expect("ring").generation(),
            before,
            "ordinary progress abandoned the read-ahead"
        );

        // A drag across the arrangement.
        let wanted = worker.plan(&project, &bank, 4_000_000);
        worker.render(&wanted, &bank);
        assert_ne!(
            bank.ring(slot).expect("ring").generation(),
            before,
            "a jump did not re-seed"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_fade_in_starts_silent_and_reaches_unity() {
        assert!(fade_at(0, 1_000, 100, 0) < 0.01);
        assert!((fade_at(100, 1_000, 100, 0) - 1.0).abs() < 1e-6);
        assert!((fade_at(500, 1_000, 100, 0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_fade_out_reaches_silence_at_the_end() {
        assert!((fade_at(0, 1_000, 0, 100) - 1.0).abs() < 1e-6);
        assert!(fade_at(1_000, 1_000, 0, 100) < 0.01);
    }

    #[test]
    fn the_middle_of_an_equal_power_fade_is_above_a_linear_one() {
        // ⚠ A linear crossfade dips in the middle, which is audible as a hole on
        // every join. Equal power is 0.707 at the half-way point, not 0.5.
        let half = fade_at(50, 1_000, 100, 0);
        assert!(
            half > 0.6 && half < 0.8,
            "equal power at the half-way point: {half}"
        );
    }

    #[test]
    fn no_fade_is_unity_everywhere() {
        assert!((fade_at(0, 100, 0, 0) - 1.0).abs() < 1e-6);
        assert!((fade_at(99, 100, 0, 0) - 1.0).abs() < 1e-6);
    }
}
