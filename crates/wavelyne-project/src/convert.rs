//! ⛔⛔ **TURNING A CLIP INTO THE OTHER KIND** — TASK-099A.
//!
//! ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
//! that contains an instrument within the arrangement view when the audio/midi
//! clip is right clicked."*
//!
//! ⚠ **This module plans; it does not analyse and it does not render.**
//! `wavelyne-midiex` hears the audio and `wavelyne-app` renders the notes — both of
//! those need samples, and a project model that could reach samples would be a
//! project model that opens files. ▶ What arrives here is *notes in seconds* or
//! *samples already rendered*, and what leaves is a `Gesture`.
//!
//! # ⛔ It lands BESIDE the source, never over it
//!
//! ⚠ **The roadmap's own rule**, and it is the difference between a conversion
//! and a destruction: *"a MIDI clip rendered to audio lands beside its source
//! rather than over it — the producer asked for the other kind, not for the
//! first one to stop existing."*
//!
//! # ⛔ One gesture, one undo press
//!
//! A conversion is a source **and** a clip, and two operations would mean undo
//! removing the clip and leaving the pattern behind — the rule `capture_take`
//! carries, for the same reason.
//!
//! # ⛔⛔ A classic's material converted is still the classic's
//!
//! 425.2's last batch (AR12''). ▶ Only a classic's chords may leave Wavelyne
//! (FR-118, `wavelyne_app::dragout`), and the lock follows the material: a
//! pattern a classic lands carries its title (`MidiSource::classic`), and so
//! does each track it lands (`Track::classic`). *Convert to audio* made a new
//! audio source nothing marked, on a track nothing marked, and the melody left
//! through that track's handle; *Convert to MIDI* of that audio made a pattern
//! nothing marked. ⛔ A clip that is a classic's ([`classic_of`]) lands its
//! render on a track marked with the classic — a new one made so, or the
//! producer's own marked, in the same gesture — and the notes heard in a
//! classic's track's audio are a pattern marked with it.

use crate::clip::{Clip, ClipContent};
use crate::id::{ClipId, NoteId, TrackId};
use crate::op::{Edit, OpKind, Target, Value};
use crate::ops;
use crate::project::Project;
use crate::source::{MidiSource, Note};
use crate::track::TrackKind;
use crate::AudioSource;

/// Why a conversion was refused, in the producer's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConvertRefusal {
    /// There is no such clip.
    NoSuchClip,
    /// ⛔ The clip is not the kind this conversion converts.
    WrongKind,
    /// There is nowhere to put the result.
    NoSuchTrack,
    /// ⛔ **Nothing was found in it** — an audio clip with no pitched onsets.
    Nothing,
}

impl ConvertRefusal {
    /// What the seam says. ⚠ A sentence, like every other command error.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::NoSuchClip => "that clip is not there any more",
            Self::WrongKind => "that clip is already the other kind",
            Self::NoSuchTrack => "there is nowhere to put the result",
            Self::Nothing => {
                "nothing in that clip could be read as notes \u{2014} a drum loop or a chord \
                 usually cannot be"
            }
        }
    }
}

/// ⛔⛔ **WHERE A CONVERSION LANDS.**
///
/// ⚠ **`NewTrack` is in the SAME gesture**, which is the whole reason it is
/// here rather than a second command the page calls first. ▶ TASK-099A:
/// *"One undo step for the whole conversion"* — a producer who converted a clip
/// and pressed undo once must not be left with an empty track they did not ask
/// for.
///
/// ⚠ The same shape `drop::Onto` has, and for the same reason: a drop onto
/// empty ground makes the right kind of track rather than refusing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    /// A track that is already there. ⛔ It must be the right kind.
    Track(TrackId),
    /// ⛔ **A new track of the right kind**, named after the clip.
    NewTrack,
}

/// One note as `wavelyne-midiex` hears it: seconds from the start of the clip.
///
/// ⚠ **Its own type rather than `midiex::Note`**, so `wavelyne-project` does not
/// depend on the analyser. ▶ The model must be buildable from a `.wavelyne` file
/// alone; a dependency here would make the project model need a DSP crate to
/// compile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    /// When it starts, in seconds from the clip's start.
    pub start: f64,
    /// How long it lasts, in seconds.
    pub duration: f64,
    /// MIDI note number.
    pub key: u8,
    /// MIDI velocity, 1–127.
    pub velocity: u8,
}

/// ⛔⛔ **AN AUDIO CLIP BECOMES A MIDI CLIP BESIDE IT** — TASK-099A.
///
/// `heard` is what the analyser made of the clip's samples, in **seconds**;
/// this puts it on the project's own grid.
///
/// # Errors
/// [`ConvertRefusal`], one variant per reason.
pub fn audio_to_midi(
    project: &Project,
    clip_id: ClipId,
    heard: &[Heard],
    onto: Beside,
) -> Result<(OpKind, Vec<Edit>), ConvertRefusal> {
    let clip = project.clip(clip_id).ok_or(ConvertRefusal::NoSuchClip)?;
    if !matches!(clip.content, ClipContent::Audio { .. }) {
        return Err(ConvertRefusal::WrongKind);
    }
    if heard.is_empty() {
        // ⛔ **A refusal, not an empty clip.** FR-054: a drum loop cannot be read
        // as notes, and an empty pattern on a new track is a producer wondering
        // what they did wrong.
        return Err(ConvertRefusal::Nothing);
    }

    // ⚠ **The track is settled before any note is built**, so a refused
    // destination costs nothing and an accepted one is the first edit in the
    // gesture — a clip whose track is added after it would not apply.
    let mut edits: Vec<Edit> = Vec::new();
    let onto = destination(
        project,
        onto,
        TrackKind::Midi,
        &clip.name.clone(),
        None,
        &mut edits,
    )?;

    let start_tick = clip.start_tick;
    let mut source = MidiSource::empty(clip.name.clone(), clip.length_ticks.max(1));
    // ⛔ The notes heard in a classic's audio are the classic's pattern —
    // wherever they land (see the module's note).
    source.classic = classic_of(project, clip);
    for note in heard {
        let start = ticks_for(project, start_tick, note.start);
        let length = ticks_for(project, start_tick.saturating_add(start), note.duration).max(1);
        let id = NoteId::new();
        source.notes.insert(
            id,
            Note {
                id,
                start_tick: start,
                length_ticks: length,
                pitch: note.key.min(127),
                velocity: note.velocity.clamp(1, 127),
                release_velocity: 64,
                channel: 0,
                // ⚠ A note heard in an audio clip is one a producer played, so
                // it plays every time and at the velocity it was played at —
                // B5-2 and B5-3 are things they ADD afterwards, never something
                // a conversion invents for them.
                chance: crate::source::FULL_CHANCE,
                velocity_deviation: 0,
                pan: 0,
                fine: 0,
                expression: Default::default(),
                group: 0,
                author: project.author(),
            },
        );
    }

    let source_id = source.id;
    edits.push(ops::edit(
        Target::MidiSource { id: source_id },
        Value::MidiSource(Box::new(source)),
    ));
    // ⛔ **Beside the source, at the same tick**, on the track the producer
    // chose. The audio clip is untouched.
    edits.extend(
        ops::place_pattern(
            onto,
            source_id,
            start_tick,
            clip.length_ticks,
            clip.name.clone(),
        )
        .1,
    );
    Ok((OpKind::AddClip, edits))
}

/// ⛔⛔ **A MIDI CLIP BECOMES AN AUDIO CLIP BESIDE IT** — TASK-099A.
///
/// `rendered` is the audio somebody already made of it — see the module note on
/// why this does not render.
///
/// # Errors
/// [`ConvertRefusal`].
pub fn midi_to_audio(
    project: &Project,
    clip_id: ClipId,
    rendered: AudioSource,
    onto: Beside,
) -> Result<(OpKind, Vec<Edit>), ConvertRefusal> {
    let clip = project.clip(clip_id).ok_or(ConvertRefusal::NoSuchClip)?;
    if !matches!(clip.content, ClipContent::Midi { .. }) {
        return Err(ConvertRefusal::WrongKind);
    }

    let mut edits: Vec<Edit> = Vec::new();
    // ⛔ A classic's render lands on a track marked with it (the module's note).
    let onto = destination(
        project,
        onto,
        TrackKind::Audio,
        &clip.name.clone(),
        classic_of(project, clip).as_deref(),
        &mut edits,
    )?;

    // ⚠ **The clip's own length**, not the render's: the render is longer by its
    // release tail, and a clip that covered the tail would leave a gap of
    // silence a producer has to trim off every time.
    edits.extend(
        ops::import_audio(
            rendered,
            onto,
            clip.start_tick,
            clip.length_ticks.max(1),
            clip.name.clone(),
        )
        .1,
    );
    Ok((OpKind::AddClip, edits))
}

/// ⛔⛔ **A MIDI CLIP BECOMES AUDIO AND THE MIDI GOES** — OWNER-D3.
///
/// ▶ **Owner, 2026-09-16:** *"can i have a button or something to automatically
/// change all midi clips that are selected into audio files all at once and only
/// change them back to their original midi clips with 'Undo'"*.
///
/// # ⛔ THE DIFFERENCE FROM [`midi_to_audio`], AND WHY BOTH EXIST
///
/// ⚠ [`midi_to_audio`] puts the audio **beside** the notes and leaves them
/// there — which is what the right-click *Convert* has always meant, and what a
/// producer wants when they are auditioning a render. ▶ This one **replaces**:
/// the words were *"change them INTO audio files"*, and *"only change them back
/// with Undo"* says plainly that the MIDI is expected to be gone until then.
///
/// ⛔ **Two verbs, two functions, rather than a flag.** A `replace: bool` on one
/// function is a parameter every future caller has to get right, and the two
/// gestures land in the undo history under different names.
///
/// ⛔ **The audio cannot land on the MIDI track**, so the removal is not a swap
/// in place: a MIDI track holds MIDI clips. ▶ The audio goes to a track of its
/// own — which is what Ableton's *Freeze and Flatten* does to the whole track —
/// and the producer's notes come back on one press of undo, because this is one
/// gesture.
///
/// # Errors
/// Names the clip that was not there, was not MIDI, or the track that was not
/// an audio track.
pub fn midi_to_audio_replacing(
    project: &Project,
    clip_id: ClipId,
    rendered: AudioSource,
    onto: Beside,
) -> Result<(OpKind, Vec<Edit>), ConvertRefusal> {
    let (_, mut edits) = midi_to_audio(project, clip_id, rendered, onto)?;
    // ⛔ **The removal goes LAST.** ▶ `midi_to_audio` reads the clip to place
    // the audio where it was; an edit list that took it away first would be
    // planning against a project that no longer had it. ⚠ `Project::apply`
    // walks the edits in order, so the order here is the order it happens.
    // ⛔ CRPA6: and no pattern row goes on playing the clip that left.
    edits.extend(ops::remove_clips_from(project, &[clip_id]).1);
    // ⚠ **`AddClip` still**, because that is what a producer sees: audio
    // appeared. The undo menu naming it *"remove clip"* would describe the
    // smaller half of what the gesture did.
    Ok((OpKind::AddClip, edits))
}

/// ⛔ **The audio track a bounce of `from`'s clips lands on** — the bulk
/// *Bounce* (`clips_to_audio`): one per source track, added to the gesture
/// before any of its clips, and named after the track the notes came from —
/// the name a producer already has for that part.
///
/// ⛔ **Marked with the classic any of `clips` on `from` is** ([`classic_of`],
/// the module's note) — here, before any clip is planned, so the lane is the
/// classic's as the gesture adds it, and no clip's plan has to write the track
/// a second time (a room refuses an operation that writes one place twice).
#[must_use]
pub fn bounce_lane(project: &Project, from: TrackId, clips: &[ClipId]) -> crate::track::Track {
    let name = project
        .track(from)
        .map_or_else(|| "Bounce".to_owned(), |track| track.name.clone());
    let mut lane = crate::track::Track::new(TrackKind::Audio, name);
    lane.classic = clips
        .iter()
        .filter_map(|id| project.clip(*id))
        .filter(|clip| clip.track_id == from)
        .find_map(|clip| classic_of(project, clip));
    lane
}

/// ⛔ **The classic `clip` is material of**, if it is one's: its pattern's own
/// mark, or the mark of the track it sits on — a pattern a marked track plays
/// counts, as `dragout::stays_in` counts it (a file saved before patterns
/// carried the mark). See the module's note.
fn classic_of(project: &Project, clip: &Clip) -> Option<String> {
    clip.content
        .midi_source()
        .and_then(|id| project.midi_source(id))
        .and_then(|source| source.classic.clone())
        .or_else(|| {
            project
                .track(clip.track_id)
                .and_then(|track| track.classic.clone())
        })
}

/// ⛔ **Settles which track a conversion lands on**, adding one if asked.
///
/// ⚠ **The new track's edit goes in FIRST.** `Project::apply` refuses a clip
/// naming a track it does not hold — the check that stops a permanent hole in
/// somebody's arrangement — so the order inside the gesture is not cosmetic.
///
/// ⛔ **`classic`: the classic what lands is material of** (the module's
/// note). A new track is made marked with it; a track of the producer's own
/// that is not marked yet is marked, first in the gesture — so one undo press
/// takes the mark off with the clip.
fn destination(
    project: &Project,
    onto: Beside,
    kind: TrackKind,
    name: &str,
    classic: Option<&str>,
    edits: &mut Vec<Edit>,
) -> Result<TrackId, ConvertRefusal> {
    match onto {
        Beside::Track(id) => {
            let track = project.track(id).ok_or(ConvertRefusal::NoSuchTrack)?;
            if track.kind != kind {
                return Err(ConvertRefusal::NoSuchTrack);
            }
            if let (Some(classic), None) = (classic, &track.classic) {
                let mut marked = track.clone();
                marked.classic = Some(classic.to_owned());
                edits.extend(ops::replace_track(marked).1);
            }
            Ok(id)
        }
        Beside::NewTrack => {
            // ⛔ **Named after the clip**, which is the only name a producer has
            // for it at that moment — the same rule `drop::plan` follows.
            let mut track = crate::track::Track::new(kind, name);
            track.classic = classic.map(str::to_owned);
            let id = track.id;
            edits.extend(ops::add_track(track).1);
            Ok(id)
        }
    }
}

/// How many ticks a span of seconds covers, starting at `from`.
///
/// ⚠ **Measured from where it lands**, because a tempo map means the same number
/// of seconds is a different number of ticks in different bars. ▶ The same
/// function `drop::plan` uses for a dropped `.mid`, for the same reason.
fn ticks_for(project: &Project, from: u64, seconds: f64) -> u64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    let at = project.seconds_at(from);
    crate::timeline::tick_at(at + seconds, project.ppq(), project.tempo_map()).saturating_sub(from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::Track;
    use crate::AuthorId;

    fn a_project() -> (Project, TrackId, TrackId) {
        let mut project = Project::new(AuthorId::new(), "Convert", 0);
        let audio = Track::new(TrackKind::Audio, "Vox");
        let midi = Track::new(TrackKind::Midi, "Keys");
        let (audio_id, midi_id) = (audio.id, midi.id);
        for track in [audio, midi] {
            match project.commit(ops::add_track(track), 0) {
                Ok(_) => {}
                Err(error) => panic!("a track is addable: {error}"),
            }
        }
        (project, audio_id, midi_id)
    }

    /// Puts an audio clip on the audio track and answers its id.
    ///
    /// ⚠ **Through `import_audio`, which adds the SOURCE too.** `Project::apply`
    /// refuses a clip pointing at a source it does not hold — the check that
    /// stops a permanent hole in somebody's arrangement — and a fixture that
    /// hand-built the clip alone was refused by it, correctly.
    fn with_audio_clip(project: &mut Project, track: TrackId) -> ClipId {
        let gesture = ops::import_audio(a_source(), track, 960, 1_920, "Take");
        let id = match gesture.1.iter().find_map(|edit| match edit.target {
            Target::Clip { id } => Some(id),
            _ => None,
        }) {
            Some(id) => id,
            None => panic!("import_audio makes a clip"),
        };
        match project.commit(gesture, 0) {
            Ok(_) => {}
            Err(error) => panic!("a clip is addable: {error}"),
        }
        id
    }

    fn heard(start: f64, duration: f64, key: u8) -> Heard {
        Heard {
            start,
            duration,
            key,
            velocity: 100,
        }
    }

    #[test]
    fn an_audio_clip_becomes_a_pattern_beside_it() {
        let (mut project, audio, midi) = a_project();
        let clip = with_audio_clip(&mut project, audio);

        let gesture = audio_to_midi(&project, clip, &[heard(0.0, 0.5, 60)], Beside::Track(midi))
            .expect("an audio clip converts");
        project.commit(gesture, 0).expect("it applies");

        // ⛔ **Beside, not over.** The audio clip is still there.
        assert!(project.clip(clip).is_some(), "the source clip was consumed");
        let landed = project.clips_on(midi);
        assert_eq!(landed.len(), 1);
        assert_eq!(landed[0].start_tick, 960, "it did not land at the source");
    }

    #[test]
    fn the_notes_land_on_the_projects_grid() {
        let (mut project, audio, midi) = a_project();
        let clip = with_audio_clip(&mut project, audio);
        let ppq = u64::from(project.ppq());

        let gesture = audio_to_midi(&project, clip, &[heard(0.0, 1.0, 60)], Beside::Track(midi))
            .expect("converts");
        project.commit(gesture, 0).expect("it applies");

        let source = project.midi_sources().next().expect("a pattern");
        let note = source.notes.values().next().expect("a note");
        // ⚠ 120 BPM is two quarters a second, so one second is 2 × ppq.
        assert_eq!(note.length_ticks, ppq * 2);
        assert_eq!(note.pitch, 60);
    }

    #[test]
    fn a_clip_with_nothing_readable_in_it_is_refused_rather_than_emptied() {
        // ⛔ FR-054. An empty pattern on a new track is a producer wondering
        // what they did wrong.
        let (mut project, audio, midi) = a_project();
        let clip = with_audio_clip(&mut project, audio);
        assert_eq!(
            audio_to_midi(&project, clip, &[], Beside::Track(midi)),
            Err(ConvertRefusal::Nothing)
        );
    }

    #[test]
    fn a_midi_clip_is_not_converted_to_midi() {
        let (mut project, audio, midi) = a_project();
        let source = MidiSource::empty("Keys", 1_920);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("a source is addable");
        let gesture = ops::place_pattern(midi, source_id, 0, 1_920, "Keys");
        let clip = match gesture.1.first().map(|edit| edit.target) {
            Some(Target::Clip { id }) => id,
            _ => panic!("place_pattern makes a clip"),
        };
        project.commit(gesture, 0).expect("it applies");

        assert_eq!(
            audio_to_midi(&project, clip, &[heard(0.0, 0.5, 60)], Beside::Track(midi)),
            Err(ConvertRefusal::WrongKind)
        );
        // ⚠ And the other direction accepts it.
        assert!(midi_to_audio(&project, clip, a_source(), Beside::Track(audio)).is_ok());
    }

    fn a_source() -> AudioSource {
        AudioSource {
            id: crate::AudioSourceId::new(),
            name: "Rendered".to_owned(),
            path: None,
            embedded: true,
            channels: 2,
            sample_rate: 48_000,
            frames: 96_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        }
    }

    /// A pattern clip named "Pattern" on the MIDI track, and its id.
    fn with_midi_clip(project: &mut Project, track: TrackId) -> ClipId {
        let source = MidiSource::empty("Pattern", 1_920);
        let source_id = source.id;
        match project.commit(ops::add_midi_source(source), 0) {
            Ok(_) => {}
            Err(error) => panic!("a source is addable: {error}"),
        }
        let gesture = ops::place_pattern(track, source_id, 480, 1_920, "Pattern");
        let id = match gesture.1.first().map(|edit| edit.target) {
            Some(Target::Clip { id }) => id,
            _ => panic!("place_pattern makes a clip"),
        };
        match project.commit(gesture, 0) {
            Ok(_) => {}
            Err(error) => panic!("a clip is addable: {error}"),
        }
        id
    }

    #[test]
    fn a_render_lands_on_an_audio_track_and_keeps_the_clips_own_length() {
        // ⚠ **Not the render's length.** The render is longer by its release
        // tail, and a clip that covered the tail leaves a gap of silence.
        let (mut project, audio, midi) = a_project();
        let source = MidiSource::empty("Keys", 1_920);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("addable");
        let gesture = ops::place_pattern(midi, source_id, 480, 1_920, "Keys");
        let clip = match gesture.1.first().map(|edit| edit.target) {
            Some(Target::Clip { id }) => id,
            _ => panic!("place_pattern makes a clip"),
        };
        project.commit(gesture, 0).expect("it applies");

        let converted =
            midi_to_audio(&project, clip, a_source(), Beside::Track(audio)).expect("converts");
        project.commit(converted, 0).expect("it applies");

        let landed = project.clips_on(audio);
        assert_eq!(landed.len(), 1);
        assert_eq!(landed[0].start_tick, 480);
        assert_eq!(landed[0].length_ticks, 1_920);
        // ⛔ And the MIDI clip is still there.
        assert!(project.clip(clip).is_some());
    }

    #[test]
    fn a_conversion_is_one_undo_press() {
        let (mut project, audio, midi) = a_project();
        let clip = with_audio_clip(&mut project, audio);
        let before = project.log().len();

        let gesture = audio_to_midi(
            &project,
            clip,
            &[heard(0.0, 0.25, 60), heard(0.5, 0.25, 64)],
            Beside::Track(midi),
        )
        .expect("converts");
        project.commit(gesture, 0).expect("it applies");

        assert_eq!(
            project.log().len(),
            before + 1,
            "a conversion cost more than one undo press"
        );
    }

    /// ⛔⛔ **A CONVERSION WITH NOWHERE TO GO MAKES ITS OWN TRACK, IN THE SAME
    /// GESTURE.**
    ///
    /// ⚠ **And it is still ONE undo press.** A page that added the track with a
    /// separate command would leave a producer who pressed undo once holding an
    /// empty track they never asked for — which is the failure `Beside` exists
    /// to make unrepresentable.
    #[test]
    fn a_new_track_arrives_inside_the_same_gesture() {
        let (mut project, audio, midi) = a_project();
        let clip = with_audio_clip(&mut project, audio);
        let before = project.tracks().len();
        let log = project.log().len();

        let gesture = audio_to_midi(&project, clip, &[heard(0.0, 0.5, 60)], Beside::NewTrack)
            .expect("empty space accepts a conversion");
        project.commit(gesture, 0).expect("it applies");

        assert_eq!(project.tracks().len(), before + 1, "no track was added");
        assert_eq!(
            project.log().len(),
            log + 1,
            "the new track cost a second undo press"
        );
        let tracks = project.tracks();
        let made = tracks
            .iter()
            .find(|track| track.kind == TrackKind::Midi && track.id != midi)
            .expect("a MIDI track");
        assert_eq!(made.name, "Take", "a new track is named after the clip");
    }

    /// ⚠ The same for the other direction, and the kind is the other one.
    #[test]
    fn a_render_with_nowhere_to_go_makes_an_audio_track() {
        let (mut project, _, midi) = a_project();
        let clip = with_midi_clip(&mut project, midi);
        let tracks = project.tracks().len();

        let gesture = midi_to_audio(&project, clip, a_source(), Beside::NewTrack)
            .expect("empty space accepts a render");
        project.commit(gesture, 0).expect("it applies");

        assert_eq!(project.tracks().len(), tracks + 1);
        assert!(
            project
                .tracks()
                .iter()
                .any(|track| track.kind == TrackKind::Audio && track.name == "Pattern"),
            "a new audio track named after the clip"
        );
    }

    /// The classic every test below converts.
    const CLASSIC: &str = "Ode to Joy";

    /// A pattern clip on `track`, its pattern marked as [`CLASSIC`]'s when
    /// `marked`, and its id.
    fn with_pattern(project: &mut Project, track: TrackId, marked: bool) -> ClipId {
        let mut source = MidiSource::empty("Melody", 1_920);
        if marked {
            source.classic = Some(CLASSIC.to_owned());
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("a source is addable");
        let gesture = ops::place_pattern(track, source_id, 480, 1_920, "Melody");
        let Some(Target::Clip { id }) = gesture.1.first().map(|edit| edit.target) else {
            panic!("place_pattern makes a clip")
        };
        project.commit(gesture, 0).expect("it applies");
        id
    }

    /// A track of `kind`, marked as [`CLASSIC`]'s when `marked`, and its id.
    fn with_track(project: &mut Project, kind: TrackKind, marked: bool) -> TrackId {
        let mut track = Track::new(kind, if marked { "melody" } else { "Mine" });
        if marked {
            track.classic = Some(CLASSIC.to_owned());
        }
        let id = track.id;
        project
            .commit(ops::add_track(track), 0)
            .expect("a track is addable");
        id
    }

    /// The classic `track` is marked with.
    fn mark(project: &Project, track: TrackId) -> Option<&str> {
        project
            .track(track)
            .and_then(|track| track.classic.as_deref())
    }

    /// The track of `kind` a commit added: one `before` did not hold.
    fn added(project: &Project, before: &[TrackId], kind: TrackKind) -> TrackId {
        project
            .tracks()
            .iter()
            .find(|track| track.kind == kind && !before.contains(&track.id))
            .map(|track| track.id)
            .expect("a new track")
    }

    fn ids(project: &Project) -> Vec<TrackId> {
        project.tracks().iter().map(|track| track.id).collect()
    }

    /// ⛔⛔ 425.2's last batch (AR12''): **a classic's notes rendered are still
    /// the classic's.** ▶ *Convert to audio* landed a classic's pattern on a
    /// new track nothing marked — or on one of the producer's own — and its
    /// audio left through that track's handle. ⛔ The track it lands on is
    /// marked with the classic, in the same gesture: one undo press takes the
    /// mark off with the clip.
    #[test]
    fn a_classics_pattern_rendered_lands_on_a_track_marked_with_it() {
        let (mut project, audio, midi) = a_project();
        let clip = with_pattern(&mut project, midi, true);

        let before = ids(&project);
        let gesture = midi_to_audio(&project, clip, a_source(), Beside::NewTrack).expect("renders");
        project.commit(gesture, 0).expect("it applies");
        let made = added(&project, &before, TrackKind::Audio);
        assert_eq!(
            mark(&project, made),
            Some(CLASSIC),
            "⛔ a classic's melody rendered onto an unmarked new track"
        );

        let log = project.log().len();
        let gesture =
            midi_to_audio(&project, clip, a_source(), Beside::Track(audio)).expect("renders");
        project.commit(gesture, 0).expect("it applies");
        assert_eq!(
            mark(&project, audio),
            Some(CLASSIC),
            "⛔ a classic's melody rendered onto the producer's own track, which stayed unmarked"
        );
        assert_eq!(project.log().len(), log + 1, "one undo press");
        let mut history = crate::history::History::from_log(project.log().operations());
        let author = project.author();
        history
            .undo(&mut project, author, 0)
            .expect("an undo")
            .expect("one step");
        assert_eq!(mark(&project, audio), None, "the mark undone with the clip");

        let before = ids(&project);
        let gesture =
            midi_to_audio_replacing(&project, clip, a_source(), Beside::NewTrack).expect("bounces");
        project.commit(gesture, 0).expect("it applies");
        let bounced = added(&project, &before, TrackKind::Audio);
        assert_eq!(
            mark(&project, bounced),
            Some(CLASSIC),
            "⛔ a classic's melody bounced in place of its notes, onto an unmarked track"
        );
    }

    /// ⛔ The same for a pattern a classic's own track plays — a file saved
    /// before patterns carried the mark.
    #[test]
    fn a_classics_track_rendered_lands_on_a_track_marked_with_it() {
        let (mut project, _, _) = a_project();
        let melody = with_track(&mut project, TrackKind::Midi, true);
        let clip = with_pattern(&mut project, melody, false);
        let before = ids(&project);
        let gesture = midi_to_audio(&project, clip, a_source(), Beside::NewTrack).expect("renders");
        project.commit(gesture, 0).expect("it applies");
        let made = added(&project, &before, TrackKind::Audio);
        assert_eq!(
            mark(&project, made),
            Some(CLASSIC),
            "⛔ a classic's track rendered onto an unmarked new track"
        );
    }

    /// ⛔⛔ 425.2's last batch (AR12''): **the notes heard in a classic's audio
    /// are the classic's.** ▶ *Convert to MIDI* of an audio clip on a classic's
    /// track made a pattern nothing marked, and it left as MIDI. ⛔ The pattern
    /// carries the classic's title, wherever it lands.
    #[test]
    fn a_classics_audio_heard_as_notes_is_a_pattern_marked_with_it() {
        let (mut project, _, midi) = a_project();
        let rendered_on = with_track(&mut project, TrackKind::Audio, true);
        let clip = with_audio_clip(&mut project, rendered_on);
        let gesture = audio_to_midi(&project, clip, &[heard(0.0, 0.5, 60)], Beside::Track(midi))
            .expect("hears it");
        project.commit(gesture, 0).expect("it applies");
        let landed = project.clips_on(midi);
        let pattern = landed
            .first()
            .and_then(|clip| clip.content.midi_source())
            .and_then(|id| project.midi_source(id))
            .expect("a pattern landed");
        assert_eq!(
            pattern.classic.as_deref(),
            Some(CLASSIC),
            "⛔ the notes heard in a classic's audio made an unmarked pattern"
        );
    }

    /// ⚠ A clip that is nobody's classic converts as it always did: nothing
    /// marked.
    #[test]
    fn a_plain_clip_converted_marks_nothing() {
        let (mut project, audio, midi) = a_project();
        let clip = with_pattern(&mut project, midi, false);
        let gesture =
            midi_to_audio(&project, clip, a_source(), Beside::Track(audio)).expect("renders");
        project.commit(gesture, 0).expect("it applies");
        assert_eq!(mark(&project, audio), None);
        let take = with_audio_clip(&mut project, audio);
        let gesture = audio_to_midi(&project, take, &[heard(0.0, 0.5, 60)], Beside::NewTrack)
            .expect("hears it");
        project.commit(gesture, 0).expect("it applies");
        assert!(project
            .midi_sources()
            .all(|source| source.classic.is_none()));
        assert!(project.tracks().iter().all(|track| track.classic.is_none()));
    }

    /// ⛔⛔ 425.2's last batch (AR12''): **the bulk *Bounce* lands a classic's
    /// clips on a lane marked with it** — the lane made before the clips are
    /// planned, so no clip's plan writes the track a second time.
    #[test]
    fn a_bounce_lane_for_a_classics_clips_is_marked_with_it() {
        let (mut project, _, midi) = a_project();
        let plain = with_pattern(&mut project, midi, false);
        let marked = with_pattern(&mut project, midi, true);
        assert_eq!(bounce_lane(&project, midi, &[plain]).classic, None);
        let lane = bounce_lane(&project, midi, &[plain, marked]);
        assert_eq!(lane.kind, TrackKind::Audio);
        assert_eq!(
            lane.name, "Keys",
            "named after the track the notes came from"
        );
        assert_eq!(
            lane.classic.as_deref(),
            Some(CLASSIC),
            "⛔ a classic's pattern bounced onto an unmarked lane"
        );
        let melody = with_track(&mut project, TrackKind::Midi, true);
        let clip = with_pattern(&mut project, melody, false);
        assert_eq!(
            bounce_lane(&project, melody, &[clip]).classic.as_deref(),
            Some(CLASSIC),
            "⛔ a classic's track bounced onto an unmarked lane"
        );
    }

    #[test]
    fn a_clip_that_has_gone_is_refused() {
        let (project, _, midi) = a_project();
        assert_eq!(
            audio_to_midi(
                &project,
                ClipId::new(),
                &[heard(0.0, 0.5, 60)],
                Beside::Track(midi)
            ),
            Err(ConvertRefusal::NoSuchClip)
        );
    }

    #[test]
    fn notes_go_on_a_midi_track_and_audio_on_an_audio_one() {
        let (mut project, audio, midi) = a_project();
        let clip = with_audio_clip(&mut project, audio);
        // ⛔ Notes onto the AUDIO track is nowhere to put them.
        assert_eq!(
            audio_to_midi(&project, clip, &[heard(0.0, 0.5, 60)], Beside::Track(audio)),
            Err(ConvertRefusal::NoSuchTrack)
        );
        let _ = midi;
    }
}
