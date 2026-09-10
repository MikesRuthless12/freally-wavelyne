//! ⛔⛔ **RENDER THE ARRANGED SONG TO AUDIO — PER TRACK AND SUMMED.**
//!
//! `docs/build-mixsir-prompts.md` prompts 1 and 2, and the foundation every
//! later one stands on. ▶ Owner, 2026-09-02: *"i want to be able to listen to my
//! song arrangement within my DAW on my phone, be able to mix it … and be able
//! to download the mix with a .mp3 or .wav"*.
//!
//! ## ⛔ Why this exists at all
//!
//! `wavelyne_audio::freeze::render_offline` has been in the tree since Phase 3 and
//! **nothing has ever called it.** ⚠ That is the seventh instance in this
//! project of a mechanism that is correct with nothing reaching it, and it is
//! the largest one still open — a whole offline renderer that no gesture, no
//! command and no test ever drove. This module is its first caller.
//!
//! ## ⛔ IT IS NOT A SECOND RENDERER, AND THAT IS THE DESIGN
//!
//! ▶ The spec is explicit: *"reusing `export_stems`' renderer … do not write a
//! second renderer."* The obvious way to bounce a song offline is to write a
//! loop that reads clips and sums them, and it is the wrong way — a bounce that
//! did its own reading would drift from what the transport plays, and the
//! producer would find out by hearing a mix that is not the mix.
//!
//! **So every step below is the live path's own:**
//!
//! | Step | The same call the audio callback makes |
//! |---|---|
//! | Build the graph | [`Mixer::to_graph`] |
//! | Fill the audio rings | [`Playback::plan`] then [`Playback::render`] |
//! | Push the notes | [`Playback::plan_notes`] |
//! | Sweep automation | [`Projection::automate`] |
//! | Turn a block into samples | [`RenderPlan::process`], through `render_offline` |
//!
//! ⚠ **The only difference is the clock.** The live worker is paced by a real
//! device callback; this one advances the playhead itself, as fast as the
//! machine allows. Nothing else changes, which is what makes the bounce sound
//! like the session.
//!
//! ## ⛔ A stem is a whole arranged track, not a loop
//!
//! The spec's § 8: *"a song is not a longer loop"*. [`stems`] renders each track
//! **over the arrangement's full length**, so a phone that receives them is
//! balancing the song rather than eight bars a listener has to imagine the rest
//! of.
//!
//! ⚠ **One pass per track, each with exactly one track audible.** A cheaper
//! design would render once and tap each track's fader — and it would be wrong
//! the moment a track feeds a group or a send, because the tap would miss the
//! group's own processing. Soloing renders each stem *through the same master
//! chain the mix uses*, so the stems sum to the mix.

use wavelyne_audio::freeze::{render_offline, FreezeError};
use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{Mixer, SoloMode};
use wavelyne_audio::notes::NoteBank;
use wavelyne_audio::player::PlayerBank;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::id::TrackId;
use wavelyne_project::project::Project;
use std::sync::Arc;

use crate::mixer::Projection;
use crate::playback::Playback;

/// ⛔ **Stereo, always.** A phone plays stereo, a WAV writer takes stereo, and
/// the graph's `Emit` nodes are addressed by channel — so a mono bounce would be
/// a second shape for every consumer to handle.
pub const CHANNELS: u16 = 2;

/// ⛔ **The longest song this will render**, in frames.
///
/// ⚠ **Ten minutes at 48 kHz, and it is a refusal rather than a truncation.** A
/// bounce that quietly stopped at ten minutes would hand a producer a song with
/// its last verse missing and nothing to say so. `render_offline` has its own
/// cap for the same reason; this one is lower and named, so the message a
/// producer sees names the song rather than the buffer.
pub const MAX_SONG_FRAMES: usize = 48_000 * 60 * 10;

/// What went wrong, named.
#[derive(Debug, thiserror::Error)]
pub enum BounceError {
    /// ⛔ **The arrangement is empty**, so there is nothing to render.
    ///
    /// ⚠ Said out loud rather than answering an empty file. A producer who
    /// pressed *Send to phone* on an empty project gets a sentence, not silence.
    #[error("the arrangement is empty — there is nothing to render")]
    Empty,
    /// The song is longer than [`MAX_SONG_FRAMES`].
    #[error(
        "the song is {frames} frames long, and {max} is the most that can be rendered at once"
    )]
    TooLong {
        /// How long it is.
        frames: usize,
        /// How long it may be.
        max: usize,
    },
    /// The graph could not be built from the project's mixer.
    #[error("the mixer does not build a graph: {0}")]
    Graph(String),
    /// The offline renderer refused.
    #[error("the renderer refused: {0}")]
    Render(#[from] FreezeError),
}

/// ⛔ **One rendered part**, ready to be written or sent.
#[derive(Clone, Debug)]
pub struct Stem {
    /// Which track it is, or `None` for the summed mix.
    ///
    /// ⚠ **`None` rather than a separate type.** The mix and a stem are the same
    /// object to everything downstream — the WAV writer, the encoder, the phone's
    /// mixer strip — and giving the sum its own type would make every one of
    /// them handle two shapes.
    pub track: Option<TrackId>,
    /// What to call it. ⚠ Carries the track's own name, so a file is still
    /// identifiable a week later on a phone (§ 9).
    pub name: String,
    /// Interleaved stereo, `CHANNELS` per frame.
    pub samples: Vec<f32>,
    /// The rate it was rendered at.
    pub sample_rate: u32,
}

impl Stem {
    /// How many frames it holds.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(CHANNELS)
    }

    /// Its loudest sample, for a gate that wants to know it is not silence.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.samples
            .iter()
            .fold(0.0_f32, |worst, sample| worst.max(sample.abs()))
    }
}

/// ⛔ **How long the arrangement is**, in frames at `sample_rate`.
///
/// ⚠ **The project's own length, converted through its tempo map** — not a
/// bar count times a constant. A song with a tempo change is a different number
/// of frames than the same song at a fixed tempo, and this is the one place that
/// arithmetic happens.
#[must_use]
pub fn song_frames(project: &Project, sample_rate: u32) -> usize {
    // ⚠ **`content_end_tick`, not `timeline_end_tick`.** The timeline runs to
    // wherever the producer dragged the end marker, which is routinely far past
    // the last clip — rendering to it would put minutes of silence on the end of
    // every download. What the phone wants is the song.
    let end = project.content_end_tick();
    if end == 0 {
        return 0;
    }
    let seconds = project.seconds_at(end);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let frames = (seconds * f64::from(sample_rate)) as usize;
    frames
}

/// ⛔⛔ **RENDER THE WHOLE ARRANGEMENT ONCE**, with whatever the mixer says is
/// audible.
///
/// ⚠ **`solo` is what makes a stem a stem.** Passing `Some(track)` renders with
/// that track soloed, so it goes through the same group and master chain the mix
/// does — see this module's header for why tapping a fader instead would be
/// wrong.
///
/// # Errors
/// [`BounceError`], every variant of which names what it could not do.
pub fn render(
    project: &Project,
    mixer: &Mixer,
    playback: &mut Playback,
    players: &Arc<PlayerBank>,
    notes: &Arc<NoteBank>,
    projection: &Projection,
    sample_rate: u32,
    solo: Option<TrackId>,
) -> Result<Vec<f32>, BounceError> {
    let frames = song_frames(project, sample_rate);
    if frames == 0 {
        return Err(BounceError::Empty);
    }
    if frames > MAX_SONG_FRAMES {
        return Err(BounceError::TooLong {
            frames,
            max: MAX_SONG_FRAMES,
        });
    }

    // ⛔ **A copy of the mixer, because soloing is a change to it.** The
    // producer's own solo state is theirs and a bounce must not move it — a
    // stem export that left one track soloed when it finished is a session that
    // plays wrong afterwards, and nothing would say why.
    let mut mixer = mixer.clone();
    if let Some(track) = solo {
        mixer.clear_solos();
        // ⚠ **The projection is the one thing that knows which channel a track
        // is.** A second lookup here would be a second answer to that question,
        // and the two would disagree the first time a track was added mid-render.
        if let Some(channel) = projection.channel_of(track) {
            mixer.press_solo(channel, SoloMode::Exclusive);
        }
    }

    let mut plan = mixer
        // ⛔⛔ **THE VOICES A BOUNCE IS GIVEN, AND TODAY THAT IS NONE.**
        //
        // ▶ **This line silently exported without the producer's plugins.** It
        // read `.to_graph(MAX_BLOCK_FRAMES)` against an entry point that
        // defaulted the supplier, so every bounce and every stem came out
        // missing every VST 3 and CLAP on the session — the defect TASK-088D
        // fixed for playback, alive in the export path. Found by `/simplify`.
        //
        // ⛔ **Saying `NoVoices` out loud is the point.** `bounce` runs on a
        // worker thread and does not own the sandboxes — `src-tauri` does — so
        // it genuinely has none to give, and the export is still wrong. ▶ **The
        // fix is to hand them in**, which needs `render` to take a supplier from
        // its caller; that is TASK-098's carried debt and it is written down
        // rather than hidden behind a default.
        .to_graph(MAX_BLOCK_FRAMES, &mut wavelyne_audio::mixer::NoVoices)
        .map_err(|error| BounceError::Graph(format!("{error:?}")))?;

    // ⛔⛔ **THE SAME FIVE STEPS `publish_plan` MAKES.** A plan that reached the
    // renderer without its player bank, note bank or arrangement would render
    // silence for every clip and turn three devices into ordinary ones — which
    // is exactly what happened once when the recipe was written twice.
    // ⚠ **The SAME banks the live path publishes**, cloned as `Arc`s rather
    // than rebuilt. A bounce with banks of its own would render from a second
    // copy of the audio, and the two would diverge the moment a clip was
    // re-imported.
    plan.set_players(Arc::clone(players));
    plan.set_notes(Arc::clone(notes));
    // ⛔ **Rolling.** A player renders silence when the transport is stopped, and
    // an offline bounce has no transport to roll — so it is told. Without this
    // line every stem is silence and every gate that only checks length passes.
    plan.set_rolling(true);

    // ⚠ From the top, every time. `seek` is what the live path does on a jump,
    // and a bounce is the biggest jump there is.
    playback.rewind(players);
    notes.seek_all();

    // ⚠ **Meters the bounce throws away.** `process` writes into them and
    // nothing offline reads them, but the argument is not optional — and a
    // shared set would let a silent bounce move the meters a producer is
    // watching.
    let meters = Meters::new(usize::from(CHANNELS));
    let block = plan.max_frames();
    let mut rendered: Vec<f32> = Vec::with_capacity(frames * usize::from(CHANNELS));
    let mut done = 0usize;

    while done < frames {
        let wanted = block.min(frames - done);

        // ⛔ **Fill the rings and push the notes for this window before
        // rendering it**, in the order the live worker does. Reversing them
        // renders a block whose notes have not arrived yet, which is a bounce
        // that drops the first note of every clip.
        // ⚠ **Where the playhead is, in the project's own subticks.** Derived
        // by walking the tempo map rather than by a constant: a song with a
        // tempo change is a different number of frames per tick in each section,
        // and a bounce that assumed one tempo would drift against the notes.
        #[allow(clippy::cast_precision_loss)]
        let seconds = done as f64 / f64::from(sample_rate);
        let position = subticks_at_seconds(project, seconds);
        let ahead = position.saturating_add(u64::from(project.ppq()) * SUBTICKS_PER_TICK);
        playback.plan_notes(project, notes, position, ahead);

        #[allow(clippy::cast_possible_truncation)]
        let plans = playback.plan(project, players, done as u64);
        playback.render(&plans, players);

        // ⚠ **`render_offline` a block at a time rather than in one call**,
        // because the note and clip windows have to advance between blocks. It
        // is the same function either way — see its own note about `input`
        // being silence.
        let chunk = render_offline(&mut plan, wanted, CHANNELS, &meters)?;
        if chunk.is_empty() {
            // ⛔ A plan that renders nothing would loop for ever. Stopping and
            // returning what there is beats a bounce that never finishes.
            break;
        }
        done += chunk.len() / usize::from(CHANNELS);
        rendered.extend_from_slice(&chunk);
    }

    Ok(rendered)
}

/// ⛔⛔ **THE ARRANGED SONG, PER TRACK AND SUMMED.**
///
/// The mix is first, then one stem per track that has anything on it.
///
/// ⚠ **The mix is sent even when a producer only wants the stems, and the stems
/// even when they only want the mix** — the spec's § 7: *"send stems even when
/// the producer only wants the mix. The mix is then just the stems at unity, and
/// the difference costs one download instead of two."*
///
/// # Errors
/// [`BounceError`].
pub fn stems(
    project: &Project,
    mixer: &Mixer,
    playback: &mut Playback,
    players: &Arc<PlayerBank>,
    notes: &Arc<NoteBank>,
    projection: &Projection,
    sample_rate: u32,
) -> Result<Vec<Stem>, BounceError> {
    let mut out = Vec::new();

    // ⛔ **The mix first**, because it is the object the phone opens on (§ 6:
    // *"the mix is the default object"*).
    out.push(Stem {
        track: None,
        name: project.name().to_owned(),
        samples: render(
            project,
            mixer,
            playback,
            players,
            notes,
            projection,
            sample_rate,
            None,
        )?,
        sample_rate,
    });

    for track in project.tracks() {
        // ⚠ **Only tracks with something on them.** A stem of an empty track is
        // a silent file on somebody's phone and a strip on the mixer that does
        // nothing — and the spec's § 1 says the strip count is *discovered*.
        if project.clips_on(track.id).is_empty() {
            continue;
        }
        out.push(Stem {
            track: Some(track.id),
            name: track.name.clone(),
            samples: render(
                project,
                mixer,
                playback,
                players,
                notes,
                projection,
                sample_rate,
                Some(track.id),
            )?,
            sample_rate,
        });
    }

    Ok(out)
}

/// ⛔ **Seconds → subticks, through the project's own tempo map.**
///
/// ⚠ **A search rather than a division**, because the map can change tempo mid
/// song and `seconds_at` only runs the other way. The live worker does the same
/// conversion in the opposite direction; this is the inverse, and it is here
/// rather than in `wavelyne-project` because nothing else needs it yet.
///
/// ⚠ Binary search over ticks, so a ten-minute song costs about twenty
/// `seconds_at` calls per block rather than a walk.
fn subticks_at_seconds(project: &Project, seconds: f64) -> u64 {
    if seconds <= 0.0 {
        return 0;
    }
    let mut low = 0_u64;
    let mut high = project.content_end_tick().max(1);
    while low < high {
        let mid = low + (high - low) / 2;
        if project.seconds_at(mid) < seconds {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low.saturating_mul(SUBTICKS_PER_TICK)
}
