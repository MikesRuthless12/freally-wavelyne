//! ⛔⛔ **THE SEAM THAT MAKES A CLIP CONVERSION HAPPEN** — TASK-099A.
//!
//! ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
//! that contains an instrument within the arrangement view when the audio/midi
//! clip is right clicked."*
//!
//! ⚠ **Three crates own three parts of this, and none of them owns two:**
//!
//! | | |
//! |---|---|
//! | `freally-extract` | **hears** the audio — onsets, the grid and every part's notes, no model |
//! | `wavelyne-project` | **plans** the change — one `Gesture`, landing beside the source |
//! | here | **reads and renders**, because both need a disk and a device registry |
//!
//! # ⛔⛔ "WHATEVER MAKES SOUND", NOT "THE INSTRUMENT"
//!
//! ▶ **Owner, 2026-09-03:** *"if there is an audio clip attached to it instead
//! of just an instrument, like with ableton, you can have an audio file attached
//! to the midi, then that should be able to render audio too, not just
//! instruments."*
//!
//! ⛔ **So the rule is the track's INSTRUMENT SLOT, whatever is in it.** A
//! sampler with a file loaded and a modelled synth are the same case: the chain
//! grammar `Note* Instrument? Audio*` means there is at most one, and it is the
//! thing the notes reach. ⚠ A render that walked the chain looking for a *synth*
//! would refuse `Wavelyne Sampler`, `Wavelyne Multisampler`, `Wavelyne Drum Sampler` and `Wavelyne Drum Machine` — which is the case a
//! producer most often means by *"turn this into audio"*.
//!
//! ⚠ **It falls back to `preview::MIDI_DEFAULT_INSTRUMENT` only when the slot is
//! EMPTY, and it says which it used** — a render that silently chose a different
//! sound from the one on the track is a bug the producer cannot see.

use wavelyne_project::convert::Heard;
use wavelyne_project::track::{Domain, Track};
use wavelyne_project::{ClipId, Project, TrackId};

/// What a render used to make its sound, so the product can say so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Voice {
    /// ⛔ The track's own instrument, named.
    Track(String),
    /// ⚠ **The slot was empty**, so the default was used — and the producer is
    /// told, because a silent substitution is a bug they cannot see.
    Default(String),
}

impl Voice {
    /// Which device made the sound.
    #[must_use]
    pub fn type_id(&self) -> &str {
        match self {
            Self::Track(id) | Self::Default(id) => id,
        }
    }
}

/// ⛔ **The instrument in this track's slot, if there is one that can sound.**
///
/// ⚠ **The DEVICE, not its name** — see [`built`] for why the difference
/// matters. `Note* Instrument? Audio*` means there is at most one.
///
/// ⛔⛔ **AND A SWITCHED-OFF INSTRUMENT IS NOT ONE.** The first draft matched on
/// `domain == Instrument` alone, so a synth the producer had switched off with
/// its own purple dot — or put inside a group they had switched off — was built
/// and played anyway, while the effects loop three functions below skipped
/// exactly those. **Two halves of one render disagreeing about the same
/// question**, and the changelog claiming the opposite in eighteen languages.
/// ▶ Found by `/code-review`.
#[must_use]
pub fn instrument_of(track: &Track) -> Option<&wavelyne_project::track::Device> {
    track
        .chain
        .devices
        .iter()
        .find(|device| device.domain == Domain::Instrument && audible(track, device))
}

/// ⛔ **Whether this device is switched on, itself and by its group.**
///
/// ⚠ **One function, asked by the instrument and by every effect**, because the
/// two used to answer it differently. `groups::silenced_by_group` is the one
/// place the group half lives.
#[must_use]
pub fn audible(track: &Track, device: &wavelyne_project::track::Device) -> bool {
    device.enabled && !wavelyne_project::groups::silenced_by_group(track, device)
}

/// ⛔ **Which device a MIDI clip on this track would sound through.**
///
/// ⚠ **`Device.domain == Instrument` is exactly the question already answered**
/// — see the module note on why it is the slot rather than a search for a synth.
#[must_use]
pub fn voice_for(track: &Track) -> Voice {
    match instrument_of(track) {
        Some(device) => match &device.kind {
            wavelyne_project::track::DeviceKind::Stock { type_id } => {
                Voice::Track(type_id.clone())
            }
            // ⚠ **A hosted plugin cannot be rendered offline here**, so the
            // honest answer is the default and a producer who is told which was
            // used knows why their VST is not on it. ▶ Rendering through a
            // sandbox is TASK-088D's path and it belongs to the engine.
            _ => Voice::Default(crate::preview::MIDI_DEFAULT_INSTRUMENT.to_owned()),
        },
        None => Voice::Default(crate::preview::MIDI_DEFAULT_INSTRUMENT.to_owned()),
    }
}

/// ⛔ **Which part of a conversion is running.**
///
/// ⚠ **An identifier, not a sentence.** The page owns the wording and ships it
/// in eighteen languages; a English string crossing the seam would be one the
/// catalogues never see. ▶ The same rule `kind_name` follows for track kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Reading the clip's samples off the disk.
    Reading,
    /// Finding the notes in them.
    Hearing,
    /// Playing a pattern through its instrument.
    Rendering,
    /// Writing the result where the project can find it.
    Writing,
    /// ⛔ Moving a span's pitch, formants kept — a clip's rendition (TASK-412).
    Shifting,
    /// ⛔ Stretching a clip without moving its pitch — its rendition (TASK-413).
    Stretching,
}

impl Step {
    /// ⛔⛔ **THE CODE THIS STEP CROSSES THE METER SNAPSHOT AS.**
    ///
    /// ⚠ **One function rather than a number written down twice.** The steps and
    /// `wavelyne_audio::meter::convert_state` are two enumerations that have to
    /// agree for the bar to mean anything, and
    /// `every_step_has_its_own_wire_code` is what holds them together.
    #[must_use]
    pub const fn code(self) -> u32 {
        use wavelyne_audio::meter::convert_state as wire;
        match self {
            Self::Reading => wire::READING,
            Self::Hearing => wire::HEARING,
            Self::Rendering => wire::RENDERING,
            Self::Writing => wire::WRITING,
            Self::Shifting => wire::SHIFTING,
            Self::Stretching => wire::STRETCHING,
        }
    }

    /// Every step there is, so a gate can walk them.
    ///
    /// ⚠ **A constant rather than a derive.** A step added without being added
    /// here is caught by `every_step_has_its_own_wire_code`, which counts.
    pub const ALL: [Self; 6] = [
        Self::Reading,
        Self::Hearing,
        Self::Rendering,
        Self::Writing,
        Self::Shifting,
        Self::Stretching,
    ];
}

/// ⛔⛔ **WHAT A CONVERSION IS DOING, AND IT IS ALWAYS A NUMBER.**
///
/// ▶ TASK-099A: *"One undo step for the whole conversion, and determinate
/// progress."* ⚠ **Never an indeterminate spinner** — the same rule TASK-092
/// states for the indexing bar, and for the same reason: a producer watching a
/// spinner cannot tell a slow conversion from a stuck one.
///
/// ⚠ **`total` is set before the work starts.** The frame count of the clip is
/// known from the project before a byte is read, so the bar is honest from its
/// first frame instead of growing its own denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Converting {
    /// Which part is running.
    pub step: Step,
    /// How much of it is done.
    #[ts(type = "number")]
    pub done: u64,
    /// How much there is. ⛔ Never zero — see [`Converting::start`].
    #[ts(type = "number")]
    pub total: u64,
}

impl Converting {
    /// ⛔ **Begin a step over a known amount of work.**
    ///
    /// ⚠ **A total of zero becomes one.** A step with nothing in it is finished
    /// the moment it starts, and `0 / 0` drawn as an empty bar looks stuck.
    #[must_use]
    pub const fn start(step: Step, total: u64) -> Self {
        Self {
            step,
            done: 0,
            total: if total == 0 { 1 } else { total },
        }
    }

    /// How far through this step is, as an absolute figure.
    pub const fn reached(&mut self, done: u64) {
        self.done = if done > self.total { self.total } else { done };
    }

    /// This step is over.
    pub const fn finish(&mut self) {
        self.done = self.total;
    }

    /// ⛔ **How far through, 0…1.**
    #[must_use]
    pub fn progress(&self) -> f64 {
        if self.total == 0 {
            return 1.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.done as f64 / self.total as f64
        }
    }
}

/// ⛔ **What a finished conversion has to say for itself.**
///
/// ▶ **FR-054: it will be imperfect and must SAY so.** A transcription that
/// found four notes out of eleven onsets is not a failure and is not a success
/// — it is a result a producer has to be told about, and [`Self::unpitched`] is
/// how they are told.
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Converted {
    /// What the clip it came from is called.
    pub name: String,
    /// How many notes were heard. ⚠ Zero for a render.
    pub notes: u32,
    /// ⛔ **How many onsets could not be given a pitch** — FR-054. ⚠ A drum
    /// loop is all of these, which is why the conversion refuses one outright.
    pub unpitched: u32,
    /// ⛔ **Which instrument made the sound**, for a render.
    pub voice: Option<String>,
    /// ⛔⛔ **WHETHER THAT WAS THE FALLBACK RATHER THAN THE TRACK'S OWN.**
    ///
    /// ⚠ A render that silently chose a different sound from the one on the
    /// track is a bug the producer cannot see. This is what makes it visible.
    pub voice_is_default: bool,
    /// The audio effects it went through, in chain order.
    pub effects: Vec<String>,
    /// The seam after the change, so one round trip lights Undo and redraws.
    pub seam: crate::SeamState,
}

/// ⛔ **Why a clip's samples could not be found.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadRefusal {
    /// There is no such clip.
    NoSuchClip,
    /// ⛔ It is a pattern, not a recording.
    WrongKind,
    /// ⚠ **The source has no file behind it** — moved, or embedded. A project
    /// still opens with one of these in it, which is why this is an answer
    /// rather than an assumption.
    NoFile,
}

impl ReadRefusal {
    /// What the seam says.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::NoSuchClip => "that clip is not there any more",
            Self::WrongKind => "that clip is already notes",
            Self::NoFile => "the file behind that clip is not on this machine",
        }
    }
}

/// ⛔ **Everything a read needs, taken from the project in one go.**
///
/// ⚠ **A plan rather than a live borrow**, so the session lock is let go of
/// before the disk is touched. Decoding with it held blocks every other command
/// for the length of the read.
///
/// ⚠ `PartialEq` without `Eq`: it carries the tempo it is heard at ([`HearAt`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ReadPlan {
    /// ⛔ **Where the samples are — from the PROJECT, never from the page.**
    pub path: String,
    /// What the clip is called.
    pub name: String,
    /// Which frame of the file the clip starts at.
    pub source_start_frame: u64,
    /// ⛔ **How many frames the clip covers**, on the project's own tempo map.
    pub frames: u64,
    /// ⚠ Whether the placement plays backwards — TASK-055A.
    pub reversed: bool,
    /// The project's tempo and meter where the clip starts — what it is heard
    /// against ([`hear_mono`]).
    pub at: HearAt,
}

/// ⛔⛔ **WHERE AN AUDIO CLIP'S SAMPLES ARE**, answered by the project.
///
/// # Errors
/// [`ReadRefusal`], one variant per reason.
pub fn reading(project: &Project, clip: ClipId) -> Result<ReadPlan, ReadRefusal> {
    let held = project.clip(clip).ok_or(ReadRefusal::NoSuchClip)?;
    let wavelyne_project::clip::ClipContent::Audio {
        source_id,
        reversed,
        ..
    } = held.content
    else {
        return Err(ReadRefusal::WrongKind);
    };
    let source = project
        .audio_source(source_id)
        .ok_or(ReadRefusal::NoSuchClip)?;
    let path = source.path.clone().ok_or(ReadRefusal::NoFile)?;
    // ⛔⛔ **SEC-F1 — A PATH THAT IS NOT A FILE ON THIS MACHINE IS REFUSED HERE,
    // BEFORE ANYTHING TOUCHES IT.** `AudioSource::path` comes out of a
    // `.wavelyne` file or a peer's operation, and on Windows opening — or even
    // `stat`ing — a UNC path is an SMB request that hands the producer's
    // NetNTLMv2 hash to whoever runs the share. The one rule for "is this a
    // local file" is `peaks::is_local_file`: UNC, device-namespace, verbatim and
    // relative paths all fail it. ⚠ The reader that follows (`Source::open`)
    // asks the same question; this answers it where the plan is made, so no
    // caller can take the path anywhere else first.
    if !wavelyne_explorer::peaks::is_local_file(std::path::Path::new(&path)) {
        return Err(ReadRefusal::NoFile);
    }
    // ⛔⛔ **IA4 — WHERE THE CLIP'S WINDOW REALLY BEGINS.** `source_start_frame`
    // on its own is only half of it: a split, a cut and a left-edge drag move
    // `content_offset_ticks` and leave the frame where it was, so the tail of a
    // split was transcribed from the head of the take — the notes of bars one to
    // four, placed over bars five to eight. `clipwindow::source_start_of` is the
    // one place both halves are added up, and the engine asks it too.
    let source_start_frame = crate::clipwindow::source_start_of(project, held, source.sample_rate);

    // ⚠ **The clip's length in frames, through the tempo map** — the same two
    // steps `drop::plan` takes. A clip four bars long is a different number of
    // frames at 174 BPM than at 120, and this is the one place that arithmetic
    // happens for a conversion.
    let frames = crate::clipwindow::frames_between(
        project,
        held.start_tick,
        held.start_tick.saturating_add(held.length_ticks),
        source.sample_rate,
    );

    Ok(ReadPlan {
        path,
        name: held.name.clone(),
        source_start_frame,
        // ⚠ **Never past the end of the file.** A clip drawn longer than its
        // source — a producer who stretched it — must read what is there.
        frames: frames.min(source.frames.saturating_sub(source_start_frame)),
        reversed,
        at: hear_at(project, held.start_tick),
    })
}

/// ⛔ **The project's tempo and metre at `tick`** — what a file is heard
/// against, a clip's (*Convert to MIDI*) or the intake's: the tempo the map
/// gives there, and the metre `timeline::signature_at` gives — the shared
/// rule the ruler, the transport and `Session::ticks_per_bar` read: the last
/// mark at or before the tick, the first mark's before any, 4/4 with none.
///
/// ▶ This kept a reading of its own — the marks taken as sorted, 4/4 before
/// the first — and the intake carried a second copy of it.
#[must_use]
pub fn hear_at(project: &Project, tick: u64) -> HearAt {
    let metre = wavelyne_project::timeline::signature_at(tick, project.time_sig_map());
    HearAt {
        bpm: wavelyne_project::timeline::tempo_at(tick, project.tempo_map()),
        numerator: metre.numerator,
        denominator: metre.denominator,
    }
}

/// The tempo and meter a clip is heard against: the project's, where the clip
/// starts. ⚠ The tempo breaks the octave tie in the reading and nothing else —
/// a loop at 70 in a 140 project reads at 140, never at a tempo the file is not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HearAt {
    /// The tempo where the clip starts, in beats a minute.
    pub bpm: f64,
    /// Beats per bar.
    pub numerator: u8,
    /// What kind of beat.
    pub denominator: u8,
}

/// ⛔⛔ **WHERE BEAT ONE IS IN `audio`, IN SECONDS FROM ITS TOP** — the beat a
/// split heard at `heard_bpm` counted its ticks from.
///
/// ▶ **Found while TASK-362 was built, and proven** by
/// `a_clip_with_a_lead_in_converts_to_notes_where_it_sounds_them`. The
/// extractor places every note from beat one, and beat one is where the grid it
/// fitted put it: `grid::Grid::offset_seconds` from the top of the file. A file
/// not cut on its bar line is read from its hits alone (`grid::fit_free`), which
/// keeps beat one within half a beat of the top — 0.2 s of silence before a
/// groove at 120 put it 0.2 s in, and 0.3 s put it 0.2 s BEFORE the file starts.
/// The conversion took beat one for the top, so every note of such a clip
/// landed a fifth of a second early, or late; the intake's parts did the same.
///
/// ⚠ **`AudioSplit` does not carry it** (`shared-v25`), so the grid is fitted
/// again here from the same hits by the same two readings `split_with` makes
/// with `free_tempo` on, as both callers ask — pure functions of the samples, so
/// the same grid. ⛔ Believed only when its tempo is the split's to the bit: a
/// later tag that reads differently gets the old answer, never a wrong one.
/// ▶ The extractor reporting its beat one beside its tempo would retire this.
///
/// ⛔ **Zero for a loop read as whole bars** (`grid::fit`): that reading's
/// premise is a file cut on its bar line, beat one at its top, and its phase —
/// inside half a sixteenth — is the detector's own lag and the loop's feel, not
/// a lead-in; a loop dropped on a bar line converts onto the bar lines exactly
/// as it did. ⚠ Zero too when nothing was measured: the project's tempo, from
/// the top.
#[must_use]
pub fn beat_one(audio: &freally_extract::DecodedAudio, at: HearAt, heard_bpm: f32) -> f64 {
    use freally_extract::{grid, onsets};
    let rate = audio.sample_rate;
    if rate == 0 || audio.samples.is_empty() {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let seconds = audio.samples.len() as f32 / rate as f32;
    // ⚠ The tempo `split_with` was handed, cast as both callers cast it.
    #[allow(clippy::cast_possible_truncation)]
    let session_bpm = at.bpm as f32;
    let hits = onsets::detect(&onsets::analyse(&audio.samples, rate));
    if grid::fit(&hits, seconds, session_bpm, at.numerator, at.denominator).measured {
        return 0.0;
    }
    grid::fit_free(&hits, seconds, session_bpm, at.numerator, at.denominator)
        .filter(|free| free.bpm.to_bits() == heard_bpm.to_bits())
        .map_or(0.0, |free| f64::from(free.offset_seconds))
}

/// ⛔ **The same as [`hear`], for samples that are already mono.**
///
/// ⚠ Split out so the caller can reverse the fold before transcribing: what a
/// reversed clip plays is what has to be heard.
///
/// ⛔⛔ **Heard by the extractor every Freally product shares** (`freally-extract`;
/// owner, 2026-10-25: *"use whichever extractor is better"*): its onsets, its
/// grid read from the hits, and each part's notes — every pitched part's notes
/// here, together, and a drum part's hits counted as unpitched (a clip
/// conversion lands one pitched pattern).
///
/// ⛔⛔ **Each note from BEAT ONE, where the grid put it ([`beat_one`]), not from
/// the top of the clip** — or a clip with a lead-in lands its notes off the
/// sound by however far in that is.
#[must_use]
pub fn hear_mono(mono: &[f32], sample_rate: f64, at: HearAt) -> (Vec<Heard>, usize) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let audio = freally_extract::DecodedAudio {
        samples: mono.to_vec(),
        sample_rate: sample_rate.round().max(0.0) as u32,
    };
    #[allow(clippy::cast_possible_truncation)]
    let Ok(split) = freally_extract::split_with(
        &audio,
        "wavelyne",
        at.bpm as f32,
        at.numerator,
        at.denominator,
        freally_extract::SplitOptions {
            countermelody: true,
            free_tempo: true,
        },
    ) else {
        // no audio, or nothing in it read as notes: nothing heard
        return (Vec::new(), 0);
    };
    let one = beat_one(&audio, at, split.bpm);
    let mut notes: Vec<Heard> = Vec::new();
    let mut unpitched = 0_usize;
    for part in &split.parts {
        if part.part == freally_extract::Part::Drums {
            unpitched += part.notes as usize;
            continue;
        }
        let seconds_per_tick = 60.0 / f64::from(split.bpm) / f64::from(part.pattern.ppq.max(1));
        for lane in &part.pattern.lanes {
            notes.extend(lane.notes.iter().map(|note| Heard {
                // ⚠ Never before the clip: a beat one ahead of the file holds
                // no note that sounds before it.
                start: (one + f64::from(note.start_tick) * seconds_per_tick).max(0.0),
                duration: f64::from(note.len_ticks) * seconds_per_tick,
                key: note.pitch,
                velocity: note.vel.max(1),
            }));
        }
    }
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.key.cmp(&b.key)));
    (notes, unpitched)
}

/// ⛔⛔ **HEAR AN AUDIO CLIP AS NOTES** — the analysis half, on real samples.
///
/// ⚠ **Mono-folded here**, because how to fold is a question about the material
/// and the extractor should not have an opinion about it.
#[must_use]
pub fn hear(samples: &[f32], channels: u16, sample_rate: f64, at: HearAt) -> (Vec<Heard>, usize) {
    hear_mono(&fold(samples, channels), sample_rate, at)
}

/// ⛔ **Interleaved to mono, by averaging.**
///
/// ⚠ **Averaged rather than taking the left channel.** A doubled guitar panned
/// hard has half its notes on one side, and a left-channel fold would transcribe
/// half a performance.
#[must_use]
pub fn fold(samples: &[f32], channels: u16) -> Vec<f32> {
    let channels = usize::from(channels.max(1));
    if channels == 1 {
        return samples.to_vec();
    }
    samples
        .chunks(channels)
        .map(|frame| {
            #[allow(clippy::cast_precision_loss)]
            {
                frame.iter().sum::<f32>() / frame.len() as f32
            }
        })
        .collect()
}

/// ⛔ **Why a render could not happen**, in the producer's terms.
///
/// ⚠ **Never `None`.** A render that answered *"no"* with no reason is a
/// producer pressing the same menu item three times — and the five reasons below
/// want five different sentences, one of which is *"load a sample into it"*.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderRefusal {
    /// There is no such clip, or no such track.
    NotThere,
    /// ⛔ The clip holds audio already.
    WrongKind,
    /// ⚠ **A pattern with no notes in it.** Silence is not audio a producer
    /// wants beside their clip.
    Empty,
    /// ⛔⛔ **The instrument is a sampler with nothing in it to play.**
    ///
    /// ▶ TASK-099A: *"A sampler with NOTHING loaded is not an empty slot: it is
    /// a device that cannot sound yet, and the honest answer is the refusal it
    /// already gives, not a silent substitution of a piano."*
    NeedsSample(String),
    /// ⚠ The device is named in the project but not in this build.
    NotBuilt(String),
}

impl RenderRefusal {
    /// What the seam says. ⚠ A sentence, like every other command error.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::NotThere => "that clip is not there any more".to_owned(),
            Self::WrongKind => "that clip is already audio".to_owned(),
            Self::Empty => "there are no notes in that clip to render".to_owned(),
            Self::NeedsSample(id) => {
                format!("{id} has no sample loaded, so there is nothing for it to play")
            }
            Self::NotBuilt(id) => format!("{id} is not in this build of Wavelyne"),
        }
    }
}

/// ⛔ **What a render produced, and everything it went through.**
#[derive(Clone, Debug, PartialEq)]
pub struct RenderedClip {
    /// Interleaved stereo.
    pub samples: Vec<f32>,
    /// ⛔ **Which instrument made the sound**, so the product can say so.
    pub voice: Voice,
    /// ⚠ **The audio effects it went through, in chain order.** Named rather
    /// than counted: *"through Wavelyne Modelled Synth, Ravine and Wavelyne Room"* is a sentence a
    /// producer can check against their own rack.
    pub effects: Vec<String>,
}

/// ⛔ **Whether a device needs a file loaded before it can sound.**
///
/// ⚠ **Asked of the REGISTRY, not of the project.** `preview::auditionable`
/// answers the same question for the browser's play button, from the same
/// place — a second rule here would be a second answer to *"can this sound?"*.
///
/// ⛔⛔ **A TYPE THAT NEEDS ONE, NOT A DEVICE WITHOUT ONE.** [`render`]
/// refuses such a device only when none of its slots holds a decoded file
/// (F2-13, M3's closeout round two). ▶ This said *"nothing in this build loads
/// one"* — true until TASK-380D put files on the slots — and every sampler was
/// refused by type, an Wavelyne Sampler playing a file included. ⚠ Refusing by name is
/// still the honest answer for an empty one; rendering it would hand back two
/// seconds of silence with no way to tell why.
///
/// ⚠ **A device that takes a file but has sounds of its own does not need
/// one** — the drum machine (`drum_machine`, TASK-380), whose kits are built in. Its
/// spec says so the way every self-sounding device does: it can demonstrate
/// itself (`DeviceSpec::audition`).
#[must_use]
pub fn needs_sample(type_id: &str) -> bool {
    wavelyne_dsp::registry::ALL.iter().any(|spec| {
        spec.type_id == type_id
            && spec.category == wavelyne_dsp::device::Category::Instrument
            && !spec.samples.is_empty()
            && spec.audition.is_none()
    })
}

/// ⛔⛔ **RENDER A MIDI CLIP THROUGH ITS TRACK'S OWN VOICE AND ITS EFFECTS.**
///
/// ⚠ **The tail is rendered and then the clip keeps its own length** — see
/// `convert::midi_to_audio`. The release is real sound and must be rendered, or
/// every converted clip ends with a click. ▶ It is also the headroom
/// [`wavelyne_dsp::audition::through`] shifts into when it takes a device's
/// declared latency off the front.
///
/// ⛔⛔ **THE AUDIO EFFECTS AFTER THE INSTRUMENT ARE PART OF THE SOUND.**
/// TASK-099A: *"a render that took the instrument's raw output and dropped the
/// reverb the producer put on it would not be a render of what they hear."*
///
/// ⚠ **The mixer strip is NOT.** Fader, pan, sends and the master chain are
/// applied when the new clip plays — on this same track — so rendering them in
/// would apply them twice, and a producer who rendered at −6 dB would find
/// themselves at −12.
///
/// ⛔ **A disabled device is skipped, and so is one in a switched-off group** —
/// through `groups::silenced_by_group`, which is the one place that question is
/// answered.
///
/// ⛔⛔ **EVERY DEVICE AS THE LIVE RACK HANDS IT OVER** (F2-13, M3's closeout
/// round two): its controls, its own data — a drum machine's pads, a
/// `Wavelyne Modelled Synth`'s drawn envelopes — and its files, warmed here if no plan has
/// yet (`samples::warmed_slots`). ▶ It was built from its controls alone: a
/// drum machine converted with the default kit, a drawn envelope at the
/// device's starting shape, and `clips_to_audio` then deletes the MIDI.
/// ⛔ **Never under the session's lock**: it reads files and renders whole
/// clips; the callers render a copy taken with the lock given back.
///
/// # Errors
/// [`RenderRefusal`], one variant per reason.
pub fn render(
    project: &Project,
    clip: ClipId,
    track_id: TrackId,
    sample_rate: f64,
) -> Result<RenderedClip, RenderRefusal> {
    let track = project.track(track_id).ok_or(RenderRefusal::NotThere)?;

    // ⛔⛔ **WHAT THE CLIP IS, BEFORE WHAT THE TRACK HOLDS.** The first draft
    // asked `needs_sample` first, so right-clicking an **audio** clip on a track
    // carrying `Wavelyne Sampler` answered *"flint has no sample loaded"* — a sentence about
    // the instrument, in answer to a question about the clip. ⚠ The gate for the
    // wrong kind used a track with no instrument, so it passed either way.
    // ▶ Found by `/code-review`.
    let clip = project.clip(clip).ok_or(RenderRefusal::NotThere)?;
    let wavelyne_project::clip::ClipContent::Midi { source_id, .. } = clip.content else {
        return Err(RenderRefusal::WrongKind);
    };

    let voice = voice_for(track);
    // ⚠ **The track's own instrument when it has one**, so its settings, its
    // data and its files are the ones rendered; `None` for the fallback,
    // which the track does not hold.
    let stock = match voice {
        Voice::Track(_) => instrument_of(track),
        Voice::Default(_) => None,
    };
    let samples = stock.map_or_else(Vec::new, |held| crate::samples::warmed_slots(project, held));
    if needs_sample(voice.type_id()) && samples.iter().all(Option::is_none) {
        return Err(RenderRefusal::NeedsSample(voice.type_id().to_owned()));
    }
    project
        .midi_source(source_id)
        .ok_or(RenderRefusal::NotThere)?;

    let start_seconds = project.seconds_at(clip.start_tick);
    let notes = sequenced(project, clip, sample_rate);
    if notes.is_empty() {
        return Err(RenderRefusal::Empty);
    }
    render_notes(
        project,
        clip,
        track,
        Instrument {
            voice,
            held: stock,
            samples: &samples,
        },
        &notes,
        start_seconds,
        sample_rate,
    )
}

/// ⛔ **The instrument a render plays through** — its voice, the device the
/// track holds for it (`None` for the fallback) and that device's files.
struct Instrument<'a> {
    voice: Voice,
    held: Option<&'a wavelyne_project::track::Device>,
    samples: &'a [Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>],
}

/// ⛔⛔ **THE NOTES A CONVERSION RENDERS — WHAT THE CLIP PLAYS, WHERE IT PLAYS
/// IT** — SP2, IA3.
///
/// ▶ This placed every note of the pattern from the clip's start and read no
/// further: it ignored the content offset (a clip trimmed from the left rendered
/// the notes the producer had cut away), the transposition (a clip moved up a
/// fifth rendered at the pattern's pitch), the clip's end (a note running past
/// it rendered in full) and the kit's muted lanes (a hat the producer had
/// silenced came back in the audio). ⛔ And `clips_to_audio` then DELETES the
/// MIDI, so every one of those was a permanent change to the song.
///
/// ⚠ **Through `clipwindow::notes_in_window`**, the one placement rule. ⚠ The
/// clip's own mute is not asked: a conversion renders the material, and the
/// mute is the placement's — see `notes_in_window`.
fn sequenced(
    project: &Project,
    clip: &wavelyne_project::clip::Clip,
    sample_rate: f64,
) -> Vec<wavelyne_dsp::audition::SequencedNote> {
    const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
    // ⛔ **A muted lane of the kit is silent**, exactly as `playback` plays it —
    // on the TRANSPOSED pitch, because that is the voice that would sound. ⛔
    // TASK-380A: and a soloed one silences the rest (`kit_plays`).
    // ⛔ R4-9: only while the track is a kit (`clipwindow::kit_lanes`).
    let lanes: &[wavelyne_project::track::DrumLane] = project
        .track(clip.track_id)
        .map_or(&[], crate::clipwindow::kit_lanes);
    let mut placed: Vec<crate::clipwindow::PlacedNote<'_>> =
        crate::clipwindow::notes_in_window(project, clip)
            .filter(|placed| wavelyne_project::track::kit_plays(lanes, placed.pitch))
            // ⛔⛔ **B5-2's CHANCE DECIDES WHETHER A NOTE IS RENDERED AT ALL.**
            //
            // ▶ A render that ignored it put every note in the file at full
            // written velocity — and `clips_to_audio` then **deletes the MIDI**,
            // so the producer's chance and deviation settings were gone AND the
            // audio did not reflect them. ⚠ `Note::plays_at`'s own doc names *"a
            // bounce must be reproducible"* as a design driver.
            //
            // ⚠ **Pass zero, and the note's absolute timeline subtick** — the
            // same coordinate `playback` uses on its first pass, so the file
            // matches what a producer hears when they press play from the top.
            .filter(|placed| placed.note.plays_at(placed.on_tick.saturating_mul(PER), 0))
            .collect();
    placed.sort_by_key(|placed| (placed.on_tick, placed.pitch));

    let start_seconds = project.seconds_at(clip.start_tick);
    placed
        .iter()
        .map(|placed| {
            let at = project.seconds_at(placed.on_tick);
            let end = project.seconds_at(placed.off_tick);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            wavelyne_dsp::audition::SequencedNote {
                frame: ((at - start_seconds).max(0.0) * sample_rate).round() as usize,
                frames: (((end - at).max(0.001)) * sample_rate).round() as usize,
                note: placed.pitch,
                // ⛔ **B5-3's deviation too**, from the same coordinate.
                velocity: placed.note.struck_at(placed.on_tick.saturating_mul(PER), 0),
                // ⛔ **TASK-398C: and the step's own pan and fine pitch** — a
                // conversion DELETES the MIDI, so a render that left them out
                // would lose them for good.
                pan: placed.note.pan,
                fine: placed.note.fine,
            }
        })
        .collect()
}

/// ⛔ **The notes, through the track's voice and its effects** — the second
/// half of [`render`].
fn render_notes(
    project: &Project,
    clip: &wavelyne_project::clip::Clip,
    track: &Track,
    instrument: Instrument<'_>,
    notes: &[wavelyne_dsp::audition::SequencedNote],
    start_seconds: f64,
    sample_rate: f64,
) -> Result<RenderedClip, RenderRefusal> {
    // ⚠ **The producer's own settings**, not the device's defaults — the same
    // steps `GraphBuilder::rack_device` takes, because a render through a
    // filter at its default cutoff is not a render of what they hear.
    let Instrument {
        voice,
        held,
        samples: files,
    } = instrument;
    let mut device = built(held, voice.type_id(), sample_rate, files)
        .ok_or_else(|| RenderRefusal::NotBuilt(voice.type_id().to_owned()))?;

    let music_seconds =
        project.seconds_at(clip.start_tick.saturating_add(clip.length_ticks)) - start_seconds;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let music_frames = (music_seconds.max(0.0) * sample_rate).round() as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let tail_frames = (TAIL_SECONDS * sample_rate).round() as usize;

    let rendered = wavelyne_dsp::audition::render_sequence(
        device.as_mut(),
        notes,
        music_frames,
        tail_frames,
        sample_rate,
    );
    let mut samples = rendered.samples;

    // ⛔⛔ **WHERE IN THE PROJECT THIS IS**, so a tempo-synced effect is told the
    // truth. ▶ Without it every render ran its delays and LFOs at 120 BPM — see
    // `audition::through`.
    let placed = wavelyne_dsp::audition::Placed {
        tempo_bpm: wavelyne_project::timeline::tempo_at(clip.start_tick, project.tempo_map()),
        ppq: project.ppq(),
        playhead_ticks: clip.start_tick,
    };

    // ⛔ **Everything after the instrument, in chain order.** See the note above.
    //
    // ⛔⛔ **BY DOMAIN, NOT BY POSITION AFTER THE INSTRUMENT.** The first draft
    // was `.skip_while(|held| held.domain != Instrument).skip(1)`, which on a
    // track with **no** instrument exhausts the iterator and yields nothing — so
    // a MIDI track with a reverb and an empty slot rendered bone dry through the
    // fallback piano, with `effects` empty and nothing on screen to say the
    // reverb had been dropped. ⚠ The two gates both pushed an instrument first,
    // so neither could see it. ▶ Found by `/code-review`.
    //
    // ⚠ `Note* Instrument? Audio*` means an audio device is after the instrument
    // by construction; asking what a device **is** answers the same question
    // without depending on one being there.
    let mut effects = Vec::new();
    for held in &track.chain.devices {
        if held.domain != Domain::Audio || !audible(track, held) {
            continue;
        }
        let wavelyne_project::track::DeviceKind::Stock { type_id } = &held.kind else {
            // ⚠ **A hosted plugin is passed over rather than refused.** It
            // cannot be rendered without a sandbox, and refusing the whole
            // conversion because a producer has one VST on the track would make
            // the feature unreachable on most real tracks. ▶ Nothing adds it to
            // `effects`, so the sentence the product shows lists what was
            // applied and a producer can see their plugin is not in it.
            continue;
        };
        let Some(mut effect) = built(Some(held), type_id, sample_rate, &[]) else {
            continue;
        };
        wavelyne_dsp::audition::through(effect.as_mut(), &mut samples, sample_rate, placed);
        effects.push(type_id.clone());
    }

    Ok(RenderedClip {
        samples,
        voice,
        effects,
    })
}

/// ⛔ **One built device, with the producer's own control positions on it.**
///
/// ⛔⛔ **`held` IS THE DEVICE, NOT ITS TYPE.** The first draft took a `type_id`
/// and looked the settings up by searching the chain for it — which is the same
/// answer only while a track holds **at most one** device of each kind. ▶ Two
/// `Wavelyne Room` reverbs on one track, set differently, would both have been rendered
/// with the first one's settings, and nothing on screen would have said so.
/// Found by the simplification pass, not by a gate.
///
/// ⚠ **`None` for the fallback**, which the track does not hold: it is built at
/// its defaults, which is the only thing it can be.
///
/// ⛔⛔ **ITS OWN DATA AND ITS FILES TOO** (F2-13), in the live rack's order
/// (`graph::rack_keyed`): controls, data, files, then settled. ▶ It was the
/// controls alone — a drum machine's shaped pads and an `Wavelyne Modelled Synth`'s drawn
/// envelopes never reached the render, nor a sampler's file.
///
/// ⚠ `pub(crate)`: an instrument's picture (`noteview`) is the same device, built the same way.
pub(crate) fn built(
    held: Option<&wavelyne_project::track::Device>,
    type_id: &str,
    sample_rate: f64,
    files: &[Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>],
) -> Option<Box<dyn wavelyne_dsp::device::StockDevice>> {
    // ⛔ **CRD16 — `build_with`, so the saved controls are where the render
    // STARTS.** Setting them after a plain `build` left every smoothed control
    // gliding in from its default over the first few milliseconds — a converted
    // clip that opened with its Mix and Makeup sweeping to where the producer
    // had them. `build_with` applies them and settles the smoothing.
    let params: Vec<(usize, f64)> = held
        .map(|held| held.params.iter().copied().enumerate().collect())
        .unwrap_or_default();
    let mut device = wavelyne_dsp::registry::build_with(type_id, &params, sample_rate, 512)?;
    // ⛔ M12's TASK-629: who it is, as the rack hands it — so a strip seeded
    // per instance renders as the same channel the session played.
    if let Some(held) = held {
        device.set_identity(held.id.to_bytes());
    }
    // ⚠ A block the device cannot read is refused by it, which keeps its
    // starting shapes — as the rack does.
    if let Some(state) = held
        .map(|held| held.state.as_slice())
        .filter(|state| !state.is_empty())
    {
        let _ = device.load_state(state);
    }
    for (slot, file) in files.iter().enumerate() {
        if file.is_some() {
            device.load_sample(slot, file.clone());
        }
    }
    device.settle();
    Some(device)
}

/// ⛔ **How much release is rendered past the clip's end.**
///
/// ⚠ **Two seconds.** A reverb-tailed pad needs it and a plucked bass does not;
/// the cost of being generous is silence at the end of a source nobody hears,
/// and the cost of being mean is a click on every converted clip.
pub const TAIL_SECONDS: f64 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::id::DeviceId;
    use wavelyne_project::ops;
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::{Device, DeviceKind, TrackKind};
    use wavelyne_project::{AuthorId, ClipId};

    fn instrument(type_id: &str) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            domain: Domain::Instrument,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    #[test]
    fn a_track_with_an_instrument_renders_through_it() {
        let mut track = Track::new(TrackKind::Midi, "Keys");
        track.chain.devices.push(instrument("modelled_synth"));
        assert_eq!(voice_for(&track), Voice::Track("modelled_synth".to_owned()));
    }

    #[test]
    fn the_drum_machine_needs_no_file_and_a_sampler_does() {
        // ⛔ TASK-380: the drum machine (`drum_machine`) takes a file on a pad, and its
        // kits are its own — a clip on it renders, as a modelled drum's does.
        assert!(
            !needs_sample("drum_machine"),
            "the drum machine was refused for want of a file"
        );
        for sampler in ["sampler", "multisampler", "drum_sampler", "granular_player"] {
            assert!(needs_sample(sampler), "{sampler} would render silence");
        }
    }

    #[test]
    fn an_empty_slot_falls_back_and_says_it_did() {
        let track = Track::new(TrackKind::Midi, "Keys");
        let voice = voice_for(&track);
        assert!(
            matches!(voice, Voice::Default(_)),
            "an empty slot must say it fell back"
        );
        assert_eq!(voice.type_id(), crate::preview::MIDI_DEFAULT_INSTRUMENT);
    }

    /// ⛔⛔ **A SAMPLER IS AN INSTRUMENT** — the owner's own sentence.
    #[test]
    fn a_sampler_is_the_tracks_voice_like_any_other_instrument() {
        let mut track = Track::new(TrackKind::Midi, "Kit");
        track.chain.devices.push(instrument("sampler"));
        assert_eq!(voice_for(&track), Voice::Track("sampler".to_owned()));
    }

    #[test]
    fn a_hosted_plugin_falls_back_rather_than_pretending() {
        let mut track = Track::new(TrackKind::Midi, "Keys");
        let mut device = instrument("unused");
        device.kind = DeviceKind::Vst3 {
            identity: wavelyne_project::track::PluginIdentity {
                uid: "x".to_owned(),
                name: "Somebody's Synth".to_owned(),
                vendor: "Someone".to_owned(),
                version: "1".to_owned(),
            },
        };
        track.chain.devices.push(device);
        assert!(matches!(voice_for(&track), Voice::Default(_)));
    }

    #[test]
    fn folding_averages_rather_than_taking_one_side() {
        // ⚠ A doubled guitar panned hard has half its notes on one side.
        let interleaved = [1.0_f32, 0.0, 0.0, 1.0];
        assert_eq!(fold(&interleaved, 2), vec![0.5, 0.5]);
        assert_eq!(fold(&[0.25, 0.5], 1), vec![0.25, 0.5]);
        // ⚠ A channel count of zero is answered rather than divided by.
        assert_eq!(fold(&[0.25], 0), vec![0.25]);
    }

    #[test]
    fn a_midi_clip_renders_to_audible_samples() {
        let mut project = Project::new(AuthorId::new(), "Convert", 0);
        let mut track = Track::new(TrackKind::Midi, "Keys");
        track.chain.devices.push(instrument("modelled_synth"));
        let track_id = track.id;
        project
            .commit(ops::add_track(track), 0)
            .expect("a track is addable");

        let mut source = MidiSource::empty("Keys", 960);
        let id = wavelyne_project::NoteId::new();
        source.notes.insert(
            id,
            wavelyne_project::source::Note {
                id,
                start_tick: 0,
                length_ticks: 480,
                pitch: 60,
                velocity: 100,
                release_velocity: 64,
                channel: 0,
                chance: wavelyne_project::source::FULL_CHANCE,
                velocity_deviation: 0,
                pan: 0,
                fine: 0,
                expression: Default::default(),
                group: 0,
                author: project.author(),
            },
        );
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("addable");
        let gesture = ops::place_pattern(track_id, source_id, 0, 960, "Keys");
        let clip = match gesture.1.first().map(|edit| edit.target) {
            Some(wavelyne_project::op::Target::Clip { id }) => id,
            _ => panic!("place_pattern makes a clip"),
        };
        project.commit(gesture, 0).expect("it applies");

        let made = match render(&project, clip, track_id, 48_000.0) {
            Ok(made) => made,
            Err(refusal) => panic!("it renders: {}", refusal.message()),
        };
        assert_eq!(made.voice, Voice::Track("modelled_synth".to_owned()));
        let peak = made.samples.iter().fold(0.0_f32, |top, s| top.max(s.abs()));
        assert!(peak > 0.0, "the render was silent");
        assert!(
            made.effects.is_empty(),
            "there are no effects on that track"
        );
    }

    #[test]
    fn an_empty_pattern_renders_nothing_rather_than_silence() {
        // ⚠ A clip of no notes is not audio a producer wants beside their MIDI.
        let mut project = Project::new(AuthorId::new(), "Convert", 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        project.commit(ops::add_track(track), 0).expect("addable");
        let source = MidiSource::empty("Keys", 960);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("addable");
        let gesture = ops::place_pattern(track_id, source_id, 0, 960, "Keys");
        let clip = match gesture.1.first().map(|edit| edit.target) {
            Some(wavelyne_project::op::Target::Clip { id }) => id,
            _ => panic!("place_pattern makes a clip"),
        };
        project.commit(gesture, 0).expect("it applies");

        assert_eq!(
            render(&project, clip, track_id, 48_000.0),
            Err(RenderRefusal::Empty)
        );
    }

    /// ⛔⛔ **EVERY STEP HAS ITS OWN WIRE CODE, AND NONE OF THEM IS `NONE`.**
    ///
    /// ⚠ **`NONE` means nothing is converting.** A step that encoded as zero
    /// would clear the bar the moment it started, which reads as a conversion
    /// that never ran.
    #[test]
    fn every_step_has_its_own_wire_code() {
        let mut seen: Vec<u32> = Vec::new();
        for step in Step::ALL {
            let code = step.code();
            assert_ne!(
                code,
                wavelyne_audio::meter::convert_state::NONE,
                "{step:?} encodes as NONE, which means 'not converting'"
            );
            assert!(
                !seen.contains(&code),
                "{step:?} shares a code with another step"
            );
            seen.push(code);
        }
        assert_eq!(seen.len(), 6, "a step was added without a wire code");
    }

    /// ⚠ A bar that starts full, or one that divides by zero, is a bar nobody
    /// can read.
    #[test]
    fn a_step_with_nothing_in_it_is_finished_rather_than_stuck() {
        let empty = Converting::start(Step::Reading, 0);
        assert_eq!(empty.total, 1);
        assert!((empty.progress() - 0.0).abs() < f64::EPSILON);

        let mut counted = Converting::start(Step::Reading, 4);
        counted.reached(2);
        assert!((counted.progress() - 0.5).abs() < f64::EPSILON);
        // ⚠ **Past the end is the end.** A decoder that returns more frames
        // than the clip covers must not push the bar past full.
        counted.reached(9);
        assert_eq!(counted.done, 4);
        counted.finish();
        assert!((counted.progress() - 1.0).abs() < f64::EPSILON);
    }

    /// An audio effect for the chain, after the instrument.
    fn effect(type_id: &str) -> Device {
        let mut device = instrument(type_id);
        device.domain = Domain::Audio;
        device
    }

    /// A one-note project on a track built by `build`, and the clip on it.
    fn one_note(build: impl FnOnce(&mut Track)) -> (Project, ClipId, TrackId) {
        one_note_on(60, build)
    }

    /// [`one_note`] at `pitch`.
    fn one_note_on(pitch: u8, build: impl FnOnce(&mut Track)) -> (Project, ClipId, TrackId) {
        let mut project = Project::new(AuthorId::new(), "Convert", 0);
        let mut track = Track::new(TrackKind::Midi, "Keys");
        track.chain.devices.push(instrument("modelled_synth"));
        build(&mut track);
        let track_id = track.id;
        project
            .commit(ops::add_track(track), 0)
            .expect("a track is addable");

        let mut source = MidiSource::empty("Keys", 960);
        let id = wavelyne_project::NoteId::new();
        source.notes.insert(
            id,
            wavelyne_project::source::Note {
                id,
                start_tick: 0,
                length_ticks: 480,
                pitch,
                velocity: 100,
                release_velocity: 64,
                channel: 0,
                chance: wavelyne_project::source::FULL_CHANCE,
                velocity_deviation: 0,
                pan: 0,
                fine: 0,
                expression: Default::default(),
                group: 0,
                author: project.author(),
            },
        );
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("addable");
        let gesture = ops::place_pattern(track_id, source_id, 0, 960, "Keys");
        let clip = match gesture.1.first().map(|edit| edit.target) {
            Some(wavelyne_project::op::Target::Clip { id }) => id,
            _ => panic!("place_pattern makes a clip"),
        };
        project.commit(gesture, 0).expect("it applies");
        (project, clip, track_id)
    }

    /// What `build` renders to.
    fn rendered(build: impl FnOnce(&mut Track)) -> RenderedClip {
        let (project, clip, track_id) = one_note(build);
        match render(&project, clip, track_id, 48_000.0) {
            Ok(made) => made,
            Err(refusal) => panic!("it renders: {}", refusal.message()),
        }
    }

    /// ⛔⛔ **THE EFFECTS ARE IN THE RENDER** — TASK-099A's own sentence:
    /// *"a render that took the instrument's raw output and dropped the reverb
    /// the producer put on it would not be a render of what they hear."*
    ///
    /// ⚠ **Compared against the same project WITHOUT the reverb**, rather than
    /// against a level or a peak. A gate asserting the output is non-silent
    /// passes whether or not the effect ran, which is exactly how a chain that
    /// is never walked stays green.
    #[test]
    fn the_audio_effects_after_the_instrument_are_in_the_render() {
        let dry = rendered(|_| {});
        let wet = rendered(|track| track.chain.devices.push(effect("room")));

        assert!(dry.effects.is_empty());
        assert_eq!(wet.effects, vec!["room".to_owned()]);
        assert_eq!(
            dry.samples.len(),
            wet.samples.len(),
            "an effect must not change how long the render is"
        );
        let worst = dry
            .samples
            .iter()
            .zip(wet.samples.iter())
            .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()));
        assert!(
            worst > 1e-4,
            "the reverb changed nothing — it was not applied"
        );
    }

    /// ⛔ **A switched-off device is not in the render**, which is what the
    /// purple dot on its card means.
    #[test]
    fn a_switched_off_effect_is_not_in_the_render() {
        let dry = rendered(|_| {});
        let off = rendered(|track| {
            let mut device = effect("room");
            device.enabled = false;
            track.chain.devices.push(device);
        });

        assert!(off.effects.is_empty());
        assert_eq!(dry.samples, off.samples);
    }

    /// ⛔⛔ **AND A GROUP'S ONE DOT SWITCHES OFF EVERYTHING IN IT** — the
    /// owner's request, arriving here through `groups::silenced_by_group` rather
    /// than through a second rule this file invented.
    #[test]
    fn an_effect_in_a_switched_off_group_is_not_in_the_render() {
        let dry = rendered(|_| {});
        let off = rendered(|track| {
            let group = wavelyne_project::track::DeviceGroup {
                id: 1,
                name: "Space".to_owned(),
                enabled: false,
                collapsed: false,
            };
            let mut device = effect("room");
            // ⚠ The device itself is still ENABLED. What silences it is the
            // group, and a render reading only `Device.enabled` would put the
            // reverb back on.
            device.group = Some(group.id);
            track.device_groups.push(group);
            track.chain.devices.push(device);
        });

        assert!(off.effects.is_empty());
        assert_eq!(dry.samples, off.samples);
    }

    /// ⚠ **In chain order, both named.** A set would answer *"which effects"*
    /// and not *"in what order"*, and a reverb before a distortion is a
    /// different sound from one after it.
    #[test]
    fn the_effects_are_named_in_the_order_they_ran() {
        let made = rendered(|track| {
            track.chain.devices.push(effect("room"));
            track.chain.devices.push(effect("saturator"));
        });
        assert_eq!(
            made.effects,
            vec!["room".to_owned(), "saturator".to_owned()]
        );
    }

    /// ⛔⛔ **TWO DEVICES OF THE SAME KIND ON ONE TRACK KEEP THEIR OWN SETTINGS.**
    ///
    /// ▶ **The first draft got this wrong and no gate could see it.** `built`
    /// took a `type_id` and searched the chain for it, so the *second* `Wavelyne Room`
    /// was rendered with the *first* one's controls — a producer with two
    /// reverbs set differently would have heard one of them twice, with nothing
    /// on screen to say so. Found by the simplification pass.
    ///
    /// ⚠ **Compared against the same chain with the second at its defaults**,
    /// because a render that is merely non-silent passes either way.
    #[test]
    fn two_devices_of_one_kind_keep_their_own_settings() {
        let plain = rendered(|track| {
            track.chain.devices.push(effect("room"));
            track.chain.devices.push(effect("room"));
        });
        let moved = rendered(|track| {
            track.chain.devices.push(effect("room"));
            let mut second = effect("room");
            // ⚠ Every control at one end of its range, so whichever one this
            // device has, the sound is not the default one.
            second.params = vec![1.0; 16];
            track.chain.devices.push(second);
        });

        assert_eq!(plain.effects, vec!["room".to_owned(), "room".to_owned()]);
        assert_eq!(plain.samples.len(), moved.samples.len());
        let worst = plain
            .samples
            .iter()
            .zip(moved.samples.iter())
            .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()));
        assert!(
            worst > 1e-4,
            "the second Wavelyne Room was rendered with the first one's settings"
        );
    }

    /// ⛔⛔ **A SAMPLER REFUSES BY NAME RATHER THAN RENDERING SILENCE.**
    ///
    /// ▶ TASK-099A: *"A sampler with NOTHING loaded is not an empty slot … the
    /// honest answer is the refusal it already gives, not a silent substitution
    /// of a piano."*
    #[test]
    fn a_sampler_refuses_by_name_rather_than_rendering_silence() {
        let (project, clip, track_id) = one_note(|track| {
            track.chain.devices.clear();
            track.chain.devices.push(instrument("sampler"));
        });
        assert_eq!(
            render(&project, clip, track_id, 48_000.0),
            Err(RenderRefusal::NeedsSample("sampler".to_owned()))
        );
    }

    /// A mono float `.wav` of a 440 Hz tone at half scale, a quarter second.
    fn tone(name: &str) -> std::path::PathBuf {
        const FRAMES: u32 = 12_000;
        let path = std::env::temp_dir().join(format!(
            "wavelyne-convert-{name}-{}.wav",
            std::process::id()
        ));
        let data = FRAMES * 4;
        let mut bytes = Vec::with_capacity(44 + data as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&3_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&48_000_u32.to_le_bytes());
        bytes.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
        bytes.extend_from_slice(&4_u16.to_le_bytes());
        bytes.extend_from_slice(&32_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        for frame in 0..FRAMES {
            #[allow(clippy::cast_possible_truncation)]
            let sample =
                (0.5 * (std::f64::consts::TAU * 440.0 * f64::from(frame) / 48_000.0).sin()) as f32;
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        if let Err(error) = std::fs::write(&path, bytes) {
            panic!("the fixture did not write: {error}");
        }
        path
    }

    /// The project's only instrument's id.
    fn instrument_id(project: &Project, track: TrackId) -> DeviceId {
        project
            .track(track)
            .and_then(instrument_of)
            .map(|device| device.id)
            .expect("an instrument")
    }

    /// `file` put on slot 0 of the track's instrument, through the app's own
    /// door — the decoded audio NOT kept in the cache, as a project opened
    /// from disk finds it.
    fn with_file(project: &mut Project, track: TrackId, file: &std::path::Path) {
        let device = instrument_id(project, track);
        let prepared = crate::samples::prepare(file).unwrap_or_else(|error| panic!("{error}"));
        let gesture = crate::samples::assign_gesture(project, track, device, 0, vec![prepared])
            .unwrap_or_else(|error| panic!("{error}"));
        if project.commit(gesture, 1).is_err() {
            panic!("the file did not land");
        }
    }

    /// How far two renders are apart, at their loudest.
    fn apart(one: &[f32], other: &[f32]) -> f32 {
        one.iter()
            .zip(other)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max)
    }

    /// ⛔⛔ **F2-13 — A SAMPLER WITH A FILE ON IT CONVERTS.** ▶ The conversion
    /// built the instrument from its controls alone and never handed it its
    /// files, and `needs_sample` refused every sampler by type — *"nothing in
    /// this build loads one"*, true until TASK-380D put files on the slots. A
    /// Wavelyne Sampler playing a file was refused as if it had none.
    #[test]
    fn a_sampler_with_a_file_converts_through_it() {
        let file = tone("sampler");
        let (mut project, clip, track_id) = one_note(|track| {
            track.chain.devices.clear();
            track.chain.devices.push(instrument("sampler"));
        });
        with_file(&mut project, track_id, &file);
        let made = render(&project, clip, track_id, 48_000.0);
        let _ = std::fs::remove_file(&file);
        let made = made.unwrap_or_else(|refusal| {
            panic!(
                "⛔ an Wavelyne Sampler with a file was refused: {}",
                refusal.message()
            )
        });
        let loudest = made
            .samples
            .iter()
            .copied()
            .map(f32::abs)
            .fold(0.0, f32::max);
        assert!(
            loudest > 0.01,
            "⛔ the Wavelyne Sampler's file is silent in the render: {loudest}"
        );
    }

    /// ⛔⛔ **F2-13 — A DRUM MACHINE CONVERTS WITH ITS OWN PADS.** ▶ Built
    /// from its controls alone, it converted every clip with the default kit:
    /// a pad the producer had shaped, or pointed at a file, came back as the
    /// kit's own sound — and `clips_to_audio` then deletes the MIDI.
    #[test]
    fn a_drum_machine_converts_with_its_pads_and_their_files() {
        let machine = |track: &mut Track| {
            track.chain.devices.clear();
            track.chain.devices.push(instrument("drum_machine"));
        };
        let kit = {
            let (project, clip, track_id) = one_note_on(36, machine);
            render(&project, clip, track_id, 48_000.0).expect("the kit renders")
        };

        // ⚠ Pad 0 shaped to play the floor kit's snare, not the kick.
        let (mut project, clip, track_id) = one_note_on(36, machine);
        let device = instrument_id(&project, track_id);
        let mut pads = project
            .track(track_id)
            .and_then(instrument_of)
            .and_then(crate::drumpads::pads_of)
            .expect("a drum machine");
        pads.pads.push(wavelyne_dsp::devices::drums::PadJson {
            pad: 0,
            layers: vec![wavelyne_dsp::devices::drums::LayerJson {
                sample: wavelyne_dsp::devices::drums::SampleJson::Own {
                    kit: "floor".to_owned(),
                    sound: "snare".to_owned(),
                },
                gain_db: 0.0,
                pan: 0.0,
                tune: 0.0,
                start_ms: 0.0,
                vel_lo: 1,
                vel_hi: 127,
                edits: wavelyne_dsp::devices::drums::EditsJson::default(),
            }],
            round_robin: false,
            amp: wavelyne_dsp::devices::drums::AmpJson::default(),
            tune: 0.0,
            pitch_amount: 0.0,
            pitch_decay_ms: 100.0,
            filter: wavelyne_dsp::devices::drums::FilterJson::default(),
            pan: 0.0,
        });
        let track = project.track(track_id).cloned().expect("the track");
        let gesture = crate::drumpads::set_pads(&track, device, &pads).expect("the pads");
        project
            .commit(gesture, 1)
            .expect("commits")
            .expect("applies");
        let shaped = render(&project, clip, track_id, 48_000.0).expect("it renders");
        assert!(
            apart(&shaped.samples, &kit.samples) > 0.01,
            "⛔ a pad shaped to play the snare converted as the kit's kick"
        );

        // ⚠ And a file on pad 0.
        let file = tone("pad");
        with_file(&mut project, track_id, &file);
        let filed = render(&project, clip, track_id, 48_000.0);
        let _ = std::fs::remove_file(&file);
        let filed = filed.expect("it renders");
        assert!(
            apart(&filed.samples, &shaped.samples) > 0.01
                && apart(&filed.samples, &kit.samples) > 0.01,
            "⛔ a pad pointed at a file converted without it"
        );
    }

    /// ⛔⛔ **TASK-398C — A STEP'S OWN PAN AND FINE PITCH ARE IN THE
    /// CONVERSION.** ▶ A conversion DELETES the MIDI, so a render that left
    /// them out would lose them for good: a snare panned hard left converts
    /// silent on the right, and one a semitone sharp is not the snare in tune.
    #[test]
    fn a_steps_own_pan_and_fine_pitch_are_in_the_conversion() {
        let machine = |track: &mut Track| {
            track.chain.devices.clear();
            track.chain.devices.push(instrument("drum_machine"));
        };
        let converted = |pan: i8, fine: i8| {
            let (mut project, clip, track_id) = one_note_on(38, machine);
            let Some(wavelyne_project::clip::ClipContent::Midi {
                source_id: source, ..
            }) = project.clip(clip).map(|clip| clip.content.clone())
            else {
                panic!("a pattern is a MIDI clip");
            };
            let note = project
                .midi_source(source)
                .and_then(|held| held.notes.keys().next().copied())
                .expect("the note");
            // ⚠ A value it already holds changes nothing: `Ok(None)`, not a
            // refusal.
            let _ = project
                .commit(ops::set_note_pans(source, &[(note, pan)]), 1)
                .expect("commits");
            let _ = project
                .commit(ops::set_note_fines(source, &[(note, fine)]), 2)
                .expect("commits");
            render(&project, clip, track_id, 48_000.0).expect("it renders")
        };
        let side = |samples: &[f32], lane: usize| {
            samples
                .chunks(2)
                .map(|frame| frame[lane].abs())
                .fold(0.0_f32, f32::max)
        };
        let plain = converted(0, 0);
        let panned = converted(-100, 0);
        assert!(side(&plain.samples, 1) > 0.01, "the snare converted silent");
        assert!(
            side(&panned.samples, 1) < 1e-6,
            "⛔ a step panned hard left converted with {:.4} on the right",
            side(&panned.samples, 1)
        );
        let sharp = converted(0, 100);
        assert!(
            apart(&sharp.samples, &plain.samples) > 0.01,
            "⛔ a step a semitone sharp converted in tune"
        );
    }

    /// ⛔⛔ **F2-13 — A CRUCIBLE CONVERTS WITH THE ENVELOPE DRAWN ON IT.** ▶
    /// Its drawn shapes live in its own data, which the conversion never
    /// handed it: the amp envelope drawn at a quarter converted at the
    /// device's starting shape.
    #[test]
    fn a_drawn_envelope_is_in_the_render() {
        let spec = crate::panel::spec_of("modelled_synth").expect("in the roster");
        let at = |id: &str| spec.index_of(id).expect("a control");
        let quarter = crate::panel::ShapeView::of(&wavelyne_dsp::contour::Shape::dahdsr(
            0.0, 1.0, 0.0, 1.0, 0.25, 50.0,
        ));
        let mut synth = instrument("modelled_synth");
        synth.params = spec.defaults();
        synth.params[at("env_amp_on")] = 1.0;
        let mut holder = Track::new(TrackKind::Midi, "Keys");
        let synth_id = synth.id;
        holder.chain.devices.push(synth.clone());
        let (_, edits) =
            crate::panel::draw_envelope(&holder, synth_id, 0, 0, Some(&quarter)).expect("drawn");
        for edit in edits {
            match (edit.target, edit.after) {
                (
                    wavelyne_project::op::Target::DeviceState { .. },
                    wavelyne_project::op::Value::State(bytes),
                ) => synth.state = bytes,
                (
                    wavelyne_project::op::Target::DeviceParam { index, .. },
                    wavelyne_project::op::Value::Real(value),
                ) => synth.params[index as usize] = value,
                _ => {}
            }
        }
        assert!(!synth.state.is_empty(), "the drawing left no block");
        let mut undrawn = synth.clone();
        undrawn.state.clear();

        let drawn = rendered(|track| track.chain.devices = vec![synth.clone()]);
        let starting = rendered(|track| track.chain.devices = vec![undrawn.clone()]);
        assert!(
            apart(&drawn.samples, &starting.samples) > 0.01,
            "⛔ the drawn amp envelope is not in the render — it converted at the \
             device's starting shape"
        );
    }

    /// ⛔⛔ **A SWITCHED-OFF INSTRUMENT IS NOT IN THE RENDER EITHER.**
    ///
    /// ▶ **Found by `/code-review`.** `voice_for` matched on
    /// `domain == Instrument` alone, so a synth the producer had switched off
    /// with its own purple dot was still built and played — while the effects
    /// loop skipped exactly those. Two halves of one render disagreeing, with
    /// the changelog claiming the opposite in eighteen languages.
    #[test]
    fn a_switched_off_instrument_is_not_the_tracks_voice() {
        let mut track = Track::new(TrackKind::Midi, "Keys");
        let mut device = instrument("modelled_synth");
        device.enabled = false;
        track.chain.devices.push(device);

        let voice = voice_for(&track);
        assert!(
            matches!(voice, Voice::Default(_)),
            "a switched-off synth was rendered anyway"
        );
    }

    /// ⚠ And the group's one dot does it too, on the instrument.
    #[test]
    fn an_instrument_in_a_switched_off_group_is_not_the_tracks_voice() {
        let mut track = Track::new(TrackKind::Midi, "Keys");
        let group = wavelyne_project::track::DeviceGroup {
            id: 1,
            name: "Voice".to_owned(),
            enabled: false,
            collapsed: false,
        };
        let mut device = instrument("modelled_synth");
        device.group = Some(group.id);
        track.device_groups.push(group);
        track.chain.devices.push(device);

        assert!(matches!(voice_for(&track), Voice::Default(_)));
    }

    /// ⛔⛔ **AN EMPTY INSTRUMENT SLOT DOES NOT THROW THE EFFECTS AWAY.**
    ///
    /// ▶ **Found by `/code-review`.** The loop was
    /// `.skip_while(domain != Instrument).skip(1)`, which on a track with no
    /// instrument exhausts the iterator and yields nothing — so the clip
    /// rendered dry through the fallback and `effects` was empty, with nothing
    /// on screen to say the reverb had been dropped. ⚠ Both existing effect
    /// gates push an instrument first, so neither could see it.
    #[test]
    fn a_track_with_no_instrument_still_renders_its_effects() {
        let made = rendered(|track| {
            track.chain.devices.clear();
            track.chain.devices.push(effect("room"));
        });

        assert!(
            matches!(made.voice, Voice::Default(_)),
            "an empty slot must fall back"
        );
        assert_eq!(
            made.effects,
            vec!["room".to_owned()],
            "the reverb was dropped because the slot was empty"
        );
    }

    /// ⛔⛔ **AN AUDIO CLIP IS THE WRONG KIND EVEN ON A SAMPLER TRACK.**
    ///
    /// ▶ **Found by `/code-review`.** `needs_sample` was asked before the clip's
    /// kind, so right-clicking an audio clip on an `Wavelyne Sampler` track answered *"flint
    /// has no sample loaded"* — a sentence about the instrument, in answer to a
    /// question about the clip. ⚠ The existing wrong-kind gate uses a track with
    /// no instrument, so it passed either way.
    #[test]
    fn an_audio_clip_on_a_sampler_track_is_refused_for_being_audio() {
        let mut project = Project::new(AuthorId::new(), "Convert", 0);
        let mut track = Track::new(TrackKind::Audio, "Take");
        track.chain.devices.push(instrument("sampler"));
        let track_id = track.id;
        project.commit(ops::add_track(track), 0).expect("addable");

        let gesture = ops::import_audio(
            wavelyne_project::AudioSource {
                id: wavelyne_project::AudioSourceId::new(),
                name: "Take".to_owned(),
                path: None,
                embedded: false,
                channels: 2,
                sample_rate: 48_000,
                frames: 48_000,
                peaks_chunk: None,
                sha256: [0; 32],
                need: None,
                recorded: false,
            },
            track_id,
            0,
            960,
            "Take",
        );
        let clip = match gesture.1.iter().find_map(|edit| match edit.target {
            wavelyne_project::op::Target::Clip { id } => Some(id),
            _ => None,
        }) {
            Some(id) => id,
            None => panic!("import_audio makes a clip"),
        };
        project.commit(gesture, 0).expect("it applies");

        assert_eq!(
            render(&project, clip, track_id, 48_000.0),
            Err(RenderRefusal::WrongKind),
            "it answered about the sampler instead of about the clip"
        );
    }

    /// ⚠ Every refusal says something different, and none of them is empty.
    #[test]
    fn every_refusal_has_its_own_sentence() {
        let all = [
            RenderRefusal::NotThere,
            RenderRefusal::WrongKind,
            RenderRefusal::Empty,
            RenderRefusal::NeedsSample("sampler".to_owned()),
            RenderRefusal::NotBuilt("nowhere".to_owned()),
        ];
        let mut seen: Vec<String> = Vec::new();
        for refusal in all {
            let message = refusal.message();
            assert!(!message.is_empty());
            assert!(!seen.contains(&message), "two refusals say {message}");
            seen.push(message);
        }
    }

    /// ⚠ An audio clip is refused rather than rendered a second time.
    #[test]
    fn an_audio_clip_is_the_wrong_kind_for_a_render() {
        let mut project = Project::new(AuthorId::new(), "Convert", 0);
        let track = Track::new(TrackKind::Audio, "Take");
        let track_id = track.id;
        project.commit(ops::add_track(track), 0).expect("addable");
        let gesture = ops::import_audio(
            wavelyne_project::AudioSource {
                id: wavelyne_project::AudioSourceId::new(),
                name: "Take".to_owned(),
                path: None,
                embedded: false,
                channels: 2,
                sample_rate: 48_000,
                frames: 48_000,
                peaks_chunk: None,
                sha256: [0; 32],
                need: None,
                recorded: false,
            },
            track_id,
            0,
            960,
            "Take",
        );
        let clip = match gesture.1.iter().find_map(|edit| match edit.target {
            wavelyne_project::op::Target::Clip { id } => Some(id),
            _ => None,
        }) {
            Some(id) => id,
            None => panic!("import_audio makes a clip"),
        };
        project.commit(gesture, 0).expect("it applies");
        assert_eq!(
            render(&project, clip, track_id, 48_000.0),
            Err(RenderRefusal::WrongKind)
        );
    }

    // ── ⛔⛔ A conversion reads and plays what the clip plays ─────────────────

    /// A MIDI clip of `notes` (start, length, pitch) at tick 0 for `length`.
    fn pattern(notes: &[(u64, u64, u8)], length: u64) -> (Project, ClipId, TrackId) {
        let mut project = Project::new(AuthorId::new(), "Convert", 0);
        let track = Track::new(TrackKind::Midi, "Kit");
        let track_id = track.id;
        project.commit(ops::add_track(track), 0).expect("addable");
        let mut source = MidiSource::empty("Kit", 7_680);
        for (at, long, pitch) in notes {
            let note = ops::note(project.author(), *at, *long, *pitch, 100);
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("addable");
        project
            .commit(ops::place_pattern(track_id, source_id, 0, length, "Kit"), 0)
            .expect("it applies");
        let clip = project.clips_on(track_id)[0].id;
        (project, clip, track_id)
    }

    fn sequence_of(project: &Project, clip: ClipId) -> Vec<(usize, usize, u8)> {
        let Some(clip) = project.clip(clip) else {
            panic!("the clip is gone");
        };
        let mut out: Vec<(usize, usize, u8)> = sequenced(project, clip, 48_000.0)
            .iter()
            .map(|note| (note.frame, note.frames, note.note))
            .collect();
        out.sort_unstable();
        out
    }

    /// ⛔⛔ **IA3 — A CONVERSION OF A TRIMMED CLIP RENDERS WHAT IT SHOWS.**
    ///
    /// ▶ The render placed every note of the pattern from the clip's start and
    /// ignored the content offset, so converting a clip trimmed from the left
    /// rendered the notes the producer had cut away — and then deleted the MIDI.
    #[test]
    fn a_trimmed_clip_converts_the_notes_it_shows() {
        let (mut project, clip, _) = pattern(&[(0, 480, 60), (960, 480, 64)], 1_920);
        let trim = ops::trim_clip(&project, clip, 960, 960, 960);
        project.commit(trim, 1).expect("commits").expect("applies");
        assert_eq!(
            sequence_of(&project, clip),
            vec![(0, 12_000, 64)],
            "⛔ the conversion rendered notes the trim had cut away"
        );
    }

    /// ⛔ **IA3 — And at the pitch the PLACEMENT plays**, with a note running
    /// past the clip cut where the clip ends.
    #[test]
    fn a_transposed_clip_converts_at_its_placed_pitch_and_is_cut_at_its_end() {
        let (mut project, clip, _) = pattern(&[(0, 960, 60)], 480);
        project
            .commit(ops::transpose_clip(clip, 3), 1)
            .expect("commits")
            .expect("applies");
        assert_eq!(
            sequence_of(&project, clip),
            vec![(0, 12_000, 63)],
            "⛔ the conversion ignored the transposition or ran past the clip"
        );
    }

    /// ⛔ **SP2 — A MUTED DRUM LANE IS NOT RENDERED**, for the reason it is not
    /// played: the producer silenced that voice of the kit.
    #[test]
    fn a_muted_drum_lane_is_not_converted() {
        let (mut project, clip, track_id) = pattern(&[(0, 480, 36), (0, 480, 42)], 960);
        // ⚠ A kit: its lanes speak only while it is one (R4-9).
        project
            .commit(ops::set_drum_kit(track_id, true), 1)
            .expect("commits")
            .expect("applies");
        project
            .commit(
                ops::set_drum_lane(
                    track_id,
                    wavelyne_project::track::DrumLane {
                        pitch: 42,
                        name: "Hat".to_owned(),
                        muted: true,
                        choke_group: None,
                        soloed: false,
                    },
                ),
                1,
            )
            .expect("commits")
            .expect("applies");
        assert_eq!(
            sequence_of(&project, clip),
            vec![(0, 12_000, 36)],
            "⛔ the muted hat was rendered into the converted audio"
        );
    }

    /// ⛔ **TASK-380A — A SOLOED DRUM LANE IS RENDERED ALONE**, as it plays:
    /// the export asks `kit_plays`, the one question playback asks.
    #[test]
    fn a_soloed_drum_lane_converts_alone() {
        let (mut project, clip, track_id) = pattern(&[(0, 480, 36), (0, 480, 38)], 960);
        // ⚠ A kit: its lanes speak only while it is one (R4-9).
        project
            .commit(ops::set_drum_kit(track_id, true), 1)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::set_drum_lane(track_id, snare_solo()), 1)
            .expect("commits")
            .expect("applies");
        assert_eq!(
            sequence_of(&project, clip),
            vec![(0, 12_000, 38)],
            "⛔ the kick was rendered through the snare's solo"
        );
    }

    /// The snare's lane, soloed.
    fn snare_solo() -> wavelyne_project::track::DrumLane {
        wavelyne_project::track::DrumLane {
            pitch: 38,
            name: String::new(),
            muted: false,
            choke_group: None,
            soloed: true,
        }
    }

    /// ⛔ **R4-9 — A KIT'S LANES ARE RENDERED ONLY WHILE THE TRACK IS A KIT**,
    /// as they play: a solo left in a drum view that is off silences nothing.
    #[test]
    fn a_lane_solo_converts_only_while_the_track_is_a_kit() {
        let (mut project, clip, track_id) = pattern(&[(0, 480, 36), (0, 480, 38)], 960);
        project
            .commit(ops::set_drum_lane(track_id, snare_solo()), 1)
            .expect("commits")
            .expect("applies");
        assert_eq!(
            sequence_of(&project, clip),
            vec![(0, 12_000, 36), (0, 12_000, 38)],
            "⛔ a solo in a drum view that is off was rendered"
        );
    }

    /// An audio clip of a 96 000-frame file at `start` for `length` ticks.
    fn audio_clip(start: u64, length: u64) -> (Project, ClipId) {
        // ⚠ Absolute on every OS, so the local-file guard lets it by.
        let path = std::env::temp_dir()
            .join("wavelyne-convert-take.wav")
            .to_string_lossy()
            .into_owned();
        audio_clip_at(&path, start, length)
    }

    /// [`audio_clip`], with the source's file at `path`.
    fn audio_clip_at(path: &str, start: u64, length: u64) -> (Project, ClipId) {
        let mut project = Project::new(AuthorId::new(), "Read", 0);
        let track = Track::new(TrackKind::Audio, "Vox");
        let track_id = track.id;
        project.commit(ops::add_track(track), 0).expect("addable");
        let source = wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: "Take".to_owned(),
            path: Some(path.to_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 96_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        project
            .commit(
                ops::import_audio(source, track_id, start, length, "Take"),
                0,
            )
            .expect("it applies");
        let clip = project.clips_on(track_id)[0].id;
        (project, clip)
    }

    /// ⛔⛔ **IA4 — A CONVERSION READS FROM WHERE THE CLIP ACTUALLY BEGINS.**
    ///
    /// ▶ `reading` took `source_start_frame` on its own, so the second half of a
    /// split — whose trim lives in `content_offset_ticks` — was transcribed from
    /// the head of the take: the notes of bars one to four, placed over bars
    /// five to eight.
    #[test]
    fn a_split_clip_is_read_from_its_own_half() {
        let (mut project, clip) = audio_clip(0, 3_840);
        let Some(split) = ops::split_clip(&project, clip, 1_920) else {
            panic!("the split was refused");
        };
        project.commit(split, 1).expect("commits").expect("applies");
        let tail = project
            .clips_on(project.clip(clip).expect("clip").track_id)
            .iter()
            .find(|held| held.start_tick == 1_920)
            .map(|held| held.id)
            .expect("the split made a tail");
        let plan = match reading(&project, tail) {
            Ok(plan) => plan,
            Err(refusal) => panic!("the tail could not be read: {}", refusal.message()),
        };
        assert_eq!(
            plan.source_start_frame, 48_000,
            "⛔ the tail of a split is read from the head of the take"
        );
        assert_eq!(plan.frames, 48_000, "the tail reads its own length");
    }

    /// ⛔⛔ **SEC-F1 — A CONVERSION NEVER TOUCHES A PATH ON SOMEBODY ELSE'S
    /// MACHINE.** A `.wavelyne` or a peer's op can name a share; on Windows the
    /// first `open` or `stat` of one sends the producer's NetNTLMv2 hash to its
    /// host. `reading` must refuse it before any I/O — and a device path, a
    /// verbatim UNC and a relative path with it.
    #[test]
    fn a_conversion_refuses_a_path_that_is_not_on_this_machine() {
        for hostile in [
            r"\\attacker.example\share\take.wav",
            r"\\?\UNC\attacker.example\share\take.wav",
            r"\\.\PhysicalDrive0",
            "takes/take.wav",
        ] {
            let (project, clip) = audio_clip_at(hostile, 0, 1_920);
            assert_eq!(
                reading(&project, clip),
                Err(ReadRefusal::NoFile),
                "⛔ {hostile} reached the reader"
            );
        }
    }

    /// ⛔ **The metre a file is heard against is the one the ruler draws** —
    /// `timeline::signature_at`, the shared rule: the last mark at or before
    /// the tick, and before the first mark, the first mark's metre. ▶ This read
    /// 4/4 before a map's first mark while the ruler, the transport and
    /// `Session::ticks_per_bar` drew the mark's own.
    #[test]
    fn the_metre_heard_against_is_the_rulers_before_the_first_mark_too() {
        let mut project = Project::new(AuthorId::new(), "Metre", 0);
        project
            .commit(
                ops::set_time_sig_map(vec![
                    wavelyne_project::project::TimeSigMark {
                        tick: 3_840,
                        numerator: 3,
                        denominator: 4,
                    },
                    wavelyne_project::project::TimeSigMark {
                        tick: 7_680,
                        numerator: 6,
                        denominator: 8,
                    },
                ]),
                0,
            )
            .expect("a sorted map applies")
            .expect("and changes the project");
        let metre = |tick: u64| {
            let at = hear_at(&project, tick);
            (at.numerator, at.denominator)
        };
        assert_eq!(metre(0), (3, 4), "⛔ before the first mark");
        assert_eq!(metre(3_840), (3, 4));
        assert_eq!(metre(7_679), (3, 4));
        assert_eq!(metre(7_680), (6, 8));
    }
}
