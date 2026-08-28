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
//!   ronin-explorer          ronin-app (here)              ronin-audio
//!   ──────────────          ────────────────              ───────────
//!   opens the .wav   ──▶    walks the clips        ──▶    drains a ring
//!   decodes to f32          mixes down, gains,            and sums it into
//!                           fades, pushes                 the track's channel
//! ```
//!
//! ⚠ **Everything that can be done off the audio thread is done here**, and that
//! is not tidiness: the downmix, the clip gain and both fades are a multiply per
//! sample each, and all three are known in advance. What crosses the ring is
//! finished audio, so the callback's whole job is a copy.
//!
//! ⚠ **Mono, because the graph is mono per node.** See `ronin_audio::player`.

use std::path::PathBuf;

use ronin_audio::player::PlayerBank;
use ronin_explorer::stream::Source;
use ronin_project::clip::ClipContent;
use ronin_project::project::Project;
use ronin_project::{AudioSourceId, TrackId};

/// How many frames one fill pass writes per track, at most.
///
/// ⚠ Bounded so one track with a long clip cannot starve the others: the worker
/// goes round every track, then round again. 4 096 frames is about 85 ms at
/// 48 kHz — well under the ring, so a pass always makes progress without ever
/// filling it in one go.
const CHUNK_FRAMES: usize = 4_096;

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
}

/// One clip's contribution to a chunk, with everything already worked out.
#[derive(Clone, Debug)]
struct Piece {
    source: AudioSourceId,
    /// Where the file lives. ⚠ `None` for a source whose file has moved.
    path: Option<String>,
    /// The frame in the FILE this chunk starts at.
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
    /// Scratch for one chunk of finished mono audio. ⚠ Allocated once.
    mono: Vec<f32>,
}

impl Playback {
    /// A worker for a session at this rate, with no streams yet.
    #[must_use]
    pub fn new(sample_rate: u32) -> Self {
        Self {
            streams: Vec::new(),
            sample_rate: sample_rate.max(1),
            cursor: 0,
            // ⚠ Sized for the widest source `stream::Source` will hand back.
            interleaved: vec![0.0; CHUNK_FRAMES * 2],
            mono: vec![0.0; CHUNK_FRAMES],
        }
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

    /// ⛔ **Assigns a stream slot to every audio track**, and forgets the rest.
    ///
    /// ⚠ **A track keeps its slot across a rebuild.** The slot is what the render
    /// plan names, and re-minting them on every commit would make every edit
    /// swap which stream a channel plays — a click on every fader move.
    pub fn reproject(&mut self, project: &Project) {
        let wanted: Vec<TrackId> = project
            .tracks()
            .iter()
            .filter(|track| track.kind == ronin_project::TrackKind::Audio)
            .map(|track| track.id)
            .collect();

        self.streams.retain(|stream| wanted.contains(&stream.track));
        let mut next = self.streams.iter().map(|s| s.slot + 1).max().unwrap_or(0);
        for track in wanted {
            if self.streams.iter().any(|stream| stream.track == track) {
                continue;
            }
            self.streams.push(Stream {
                slot: next,
                track,
                next_frame: self.cursor,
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
    /// `ronin_audio::player` for why nothing is cleared.
    pub fn seek(&mut self, bank: &PlayerBank, frame: u64) {
        self.cursor = frame;
        for stream in &mut self.streams {
            stream.next_frame = frame;
        }
        bank.seek_all();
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
            let Some(ring) = bank.ring(stream.slot as usize) else {
                continue;
            };
            // ⚠ One chunk per track per pass, so a track with a long clip
            // cannot starve the others — see `CHUNK_FRAMES`.
            if ring.room() < CHUNK_FRAMES {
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
        let tick = ronin_project::timeline::tick_at(seconds, ppq, tempo);

        // ⚠ A one-tick window: what is playing *now*. The clip's own end
        // decides how much of this chunk it covers.
        let covering = project
            .clips_between(stream.track, tick, tick.saturating_add(1))
            .into_iter()
            .find(|clip| !clip.muted && matches!(clip.content, ClipContent::Audio { .. }));

        let Some(clip) = covering else {
            return Wanted {
                slot: stream.slot,
                // ⛔ **Silence is written, not skipped.** A gap between clips is
                // part of the timeline, and a stream that only pushed audio
                // would run ahead of the playhead by the length of every
                // silence — so every clip after the first gap would play early.
                frames: self.silence_frames(project, stream.track, tick, from_frame),
                clip: None,
            };
        };

        let ClipContent::Audio {
            source_id,
            source_start_frame,
            ..
        } = clip.content
        else {
            return Wanted {
                slot: stream.slot,
                frames: CHUNK_FRAMES,
                clip: None,
            };
        };

        let clip_start_frame = self.frame_at(project, clip.start_tick);
        let end_frame = self.frame_at(project, clip.end_tick());
        let into_clip = from_frame.saturating_sub(clip_start_frame);
        let remaining = end_frame.saturating_sub(from_frame) as usize;
        // ⚠ At least one frame, so a clip whose last tick has already passed
        // still makes progress rather than spinning on a zero-length chunk.
        let frames = remaining.clamp(1, CHUNK_FRAMES);

        Wanted {
            slot: stream.slot,
            frames,
            clip: Some(Piece {
                source: source_id,
                path: project
                    .audio_source(source_id)
                    .and_then(|source| source.path.clone()),
                // ⛔ `source_start_frame` is what honours a trimmed clip. Without
                // it a split replays its material from the beginning, which is
                // what a split sounds like when it is wrong.
                read_from: source_start_frame.saturating_add(into_clip),
                into_clip,
                clip_frames: end_frame.saturating_sub(clip_start_frame),
                gain: ronin_audio::mixer::db_to_linear(clip.gain_db),
                reversed: matches!(clip.content, ClipContent::Audio { reversed: true, .. }),
                dc_offset: clip.dc_offset,
                // ⚠ Ticks to frames HERE, under the project's lock, because
                // that is where the tempo map is. A renderer that converted
                // would need the map on the far side of the lock this whole
                // shape exists to give back.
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
                fade_in_frames: self.fade_frames(
                    project,
                    clip.start_tick,
                    clip.fade_in.length_ticks,
                ),
                fade_out_frames: self.fade_frames(
                    project,
                    clip.start_tick,
                    clip.fade_out.length_ticks,
                ),
            }),
        }
    }

    /// The timeline frame a tick falls on.
    fn frame_at(&self, project: &Project, tick: u64) -> u64 {
        let seconds = ronin_project::timeline::seconds_at(tick, project.ppq(), project.tempo_map());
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
            ronin_project::timeline::tick_at(seconds, project.ppq(), project.tempo_map())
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
            let taken = ring.push(&self.mono[..frames]);
            if let Some(stream) = self.streams.iter_mut().find(|s| s.slot == item.slot) {
                stream.next_frame += taken as u64;
            }
        }
    }

    /// Renders one chunk into [`Self::mono`].
    fn render_one(&mut self, item: &Wanted, frames: usize) {
        for sample in self.mono.iter_mut().take(frames) {
            *sample = 0.0;
        }
        let Some(piece) = item.clip.as_ref() else {
            return;
        };
        // ⛔ **A source whose file has moved plays silence and does not stop the
        // transport.** The project still opens and the clip draws as missing —
        // see `AudioSource`. One moved sample must never stop a session.
        let Some(path) = piece.path.as_ref() else {
            return;
        };

        let Some(index) = self.streams.iter().position(|s| s.slot == item.slot) else {
            return;
        };
        if self.streams[index].open.as_ref().map(|(id, _)| *id) != Some(piece.source) {
            match Source::open(PathBuf::from(path)) {
                Ok(opened) => self.streams[index].open = Some((piece.source, opened)),
                // ⚠ Unreadable is silence, for the same reason as missing.
                Err(_) => return,
            }
        }

        let Some((_, open)) = self.streams[index].open.as_mut() else {
            return;
        };
        let channels = open.channels() as usize;
        let capacity = self.interleaved.len();
        let wanted_samples = (frames * channels).min(capacity);
        // ⛔ **Reversed reads from the OTHER END, and flips what it read.**
        // Non-destructive: the file is untouched and the clip carries a flag —
        // see `ClipContent::Audio::reversed`. ⚠ The chunk that is `into_clip`
        // frames from the START of a reversed clip is the one that is
        // `into_clip` frames from its END.
        let read_from = if piece.reversed {
            let from_end = piece
                .clip_frames
                .saturating_sub(piece.into_clip)
                .saturating_sub(frames as u64);
            piece
                .read_from
                .saturating_sub(piece.into_clip)
                .saturating_add(from_end)
        } else {
            piece.read_from
        };
        let read = open
            .read_at(read_from, &mut self.interleaved[..wanted_samples])
            .unwrap_or(0);
        if piece.reversed {
            // ⚠ By FRAME, not by sample: reversing an interleaved buffer
            // sample-by-sample swaps the channels as well as the time.
            let taken = read.min(frames);
            let channels = open.channels() as usize;
            for frame in 0..taken / 2 {
                let (low, high) = (frame * channels, (taken - 1 - frame) * channels);
                for channel in 0..channels {
                    self.interleaved.swap(low + channel, high + channel);
                }
            }
        }

        // ⛔ **Downmix, clip gain and both fades, here.** Every one is a
        // multiply the callback would otherwise do per sample, and all three are
        // known off the audio thread.
        for frame in 0..frames.min(read) {
            let mut value = 0.0_f32;
            for channel in 0..channels {
                value += self.interleaved[frame * channels + channel];
            }
            #[allow(clippy::cast_precision_loss)]
            {
                value /= channels as f32;
            }
            let at = piece.into_clip + frame as u64;
            // ⛔ **DC comes off the SAMPLE, before every gain.** See
            // `Piece::dc_offset`.
            self.mono[frame] = (value - piece.dc_offset)
                * piece.gain
                // ⛔ **The envelope multiplies, it does not replace.** The clip's
                // fixed gain, its envelope and the track's automation are three
                // different controls — see `Clip::gain_points`.
                * envelope_at(&piece.envelope, at)
                * fade_at(
                    at,
                    piece.clip_frames,
                    piece.fade_in_frames,
                    piece.fade_out_frames,
                );
        }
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
            #[allow(clippy::cast_precision_loss)]
            let progress = (length - at) as f32 / fade_out as f32;
            gain *= progress.clamp(0.0, 1.0).sqrt();
        }
    }
    gain
}

#[cfg(test)]
mod tests {
    use super::*;

    use ronin_project::project::Project;
    use ronin_project::track::{Track, TrackKind};
    use ronin_project::{ops, AudioSource, AudioSourceId, AuthorId};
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

    /// A project with one audio track carrying one clip of a constant tone.
    fn session(name: &str, value: f32) -> (Project, TrackId, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("ronin-playback-{name}.wav"));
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
