//! A clip — one placement of a source on a track.
//!
//! ⛔ **A clip references its content; it never owns it.** Both kinds. See
//! [`crate::source`] for why, and `prd.md` § 2.4b for the version of that
//! argument that has to survive this session.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{AudioSourceId, ClipId, MidiSourceId, TrackId};

/// How an audio clip is fitted to the tempo map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum StretchMode {
    /// Play the samples at their own rate. ⚠ The default, because it is the only
    /// mode that cannot introduce an artefact the producer did not ask for.
    #[default]
    Off,
    /// Resample — pitch follows tempo, like a tape machine.
    Repitch,
    /// Preserve pitch while following tempo.
    Stretch,
}

/// A point tying a position in the samples to a position on the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct WarpMarker {
    /// Where it sits in the source, in frames.
    #[ts(type = "number")]
    pub source_frame: u64,
    /// Where that lands on the grid, in ticks.
    #[ts(type = "number")]
    pub tick: u64,
}

/// ⛔⛔ **ONE PITCH MOVE ON AN AUDIO CLIP** — TASK-412, PRD FR-120.
///
/// A span of the clip's material moved up or down by semitones and cents with its formants kept
/// (TD-PSOLA from a YIN track, `wavelyne_studio::pitch`). ⛔ **Non-destructive, like everything
/// in the audio editor:** the move is a field on the PLACEMENT and the file on disk is never
/// touched. What is heard is a *rendition* — the source with every move laid over it, worked out
/// off the audio thread and kept on disk as a cache (`wavelyne_app::rendition`) — so undo is one
/// press and a peer in a room, holding the same samples, works out the same audio from the same
/// numbers.
///
/// ⚠ **In the SOURCE file's own frames**, not ticks: a trim, a split or a tempo change moves the
/// clip's window over its material, and a move written in ticks would slide off the word it was
/// put on. ⚠ Whole semitones and whole cents, so the content stays `Eq` and a move is the same
/// number on every machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PitchMove {
    /// The span's first frame, in the source file's frames.
    #[ts(type = "number")]
    pub start_frame: u64,
    /// One past its last.
    #[ts(type = "number")]
    pub end_frame: u64,
    /// Up or down by semitones, −[`MAX_PITCH_SEMITONES`]…[`MAX_PITCH_SEMITONES`].
    pub semitones: i8,
    /// Then by cents, −[`MAX_PITCH_CENTS`]…[`MAX_PITCH_CENTS`].
    pub cents: i8,
}

/// The furthest a pitch move goes, in semitones either way — an octave.
pub const MAX_PITCH_SEMITONES: i8 = 12;
/// The furthest its fine tuning goes, in cents either way — half a semitone.
pub const MAX_PITCH_CENTS: i8 = 50;
/// ⛔ **The most moves one clip may carry.** A `.wavelyne` is untrusted input, and every move is
/// an offline render's worth of work when the clip's rendition is made.
pub const MAX_PITCH_MOVES: usize = 256;

impl PitchMove {
    /// Whether it moves anything: a span with something in it and a move that is not zero.
    #[must_use]
    pub const fn moves(&self) -> bool {
        self.start_frame < self.end_frame && (self.semitones != 0 || self.cents != 0)
    }
}

/// The shape of a fade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum FadeCurve {
    /// A straight line. ⚠ Correct for a crossfade between correlated material.
    #[default]
    Linear,
    /// Constant power — correct for a crossfade between unrelated material.
    EqualPower,
    /// Slow in, fast out.
    Exponential,
    /// Fast in, slow out.
    Logarithmic,
}

/// One fade at one end of a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Fade {
    /// How long it lasts, in ticks. Zero means no fade.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// Its shape.
    pub curve: FadeCurve,
}

/// ⛔ **What a clip points at.** Neither variant owns its content.
///
/// ⚠ The two variants are deliberately the same shape: an id plus the per-
/// placement settings. Anything that belongs to *this placement* lives here;
/// anything that belongs to *the material* lives in the source. Getting that
/// line wrong is what makes a "pattern" stop being a pattern — a transpose
/// stored on the source would transpose all thirty-two placements at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
// ⛔ `rename_all` renames the VARIANTS; a struct variant's FIELDS need
// `rename_all_fields` as well. Without it `sourceId` went out as `source_id`
// and every peer written against the documented wire format would have
// dropped it. Caught by `the_wire_tag_for_clip_content_is_stable` — which is
// exactly what that test is for.
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ClipContent {
    /// Samples.
    Audio {
        /// The set of samples this placement plays.
        source_id: AudioSourceId,
        /// Where in those samples the clip starts.
        #[ts(type = "number")]
        source_start_frame: u64,
        /// How it is fitted to the tempo map.
        stretch: StretchMode,
        /// Per-placement transposition, in semitones.
        transpose_semis: i8,
        /// Grid ties, for `Stretch` and `Repitch`.
        warp_markers: Vec<WarpMarker>,
        /// ⛔ **Plays backwards** — TASK-055A.
        ///
        /// ⛔ **Non-destructive, like everything in the audio editor.** It is a
        /// flag on the placement, never a rewrite of the file on disk: a
        /// producer's sample library is not ours to edit, and reversing a clip
        /// must be one press of undo rather than a lost original.
        ///
        /// ⚠ `serde(default)` so a `.wavelyne` written before this field opens.
        #[serde(default)]
        reversed: bool,
        /// ⛔ **Brought to a peak of 0 dBFS on playback** — TASK-055A.
        ///
        /// ⚠ A flag rather than a baked-in gain, for the same reason: the file
        /// is untouched and the number is recomputed from the source. ⚠ It
        /// stacks with [`Clip::gain_db`] and the envelope rather than replacing
        /// them — three different controls that every DAW conflates at least
        /// two of.
        #[serde(default)]
        normalized: bool,
        /// ⛔⛔ **Spans of the material moved in pitch, formants kept** — TASK-412. Laid in
        /// order, each over what the earlier ones left: where two overlap, the later wins (see
        /// [`PitchMove`]).
        ///
        /// ⚠ Not written when empty, and `serde(default)`, so a `.wavelyne` written before it,
        /// and every clip that has never been moved, is the same bytes it always was.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<PitchMove>>", optional)]
        pitch_moves: Vec<PitchMove>,
    },
    /// A pattern.
    ///
    /// ⛔ **`source_id`, not `notes`.** This is the whole of TASK-037A. Editing
    /// the source changes every placement of it, which is what a pattern is.
    Midi {
        /// The pattern this placement plays.
        source_id: MidiSourceId,
        /// Per-placement transposition, in semitones. ⚠ **On the placement, not
        /// on the pattern** — otherwise transposing one copy transposes all of
        /// them, which is the bug this design exists to make unrepresentable.
        transpose_semis: i8,
    },
    /// ⛔ **A blank audio clip — somewhere a take is going to go.**
    ///
    /// ▶ **Owner instruction, 2026-08-29:** *"it can also allow me to draw in a
    /// blank audio clip that i can use to fill with a recording in a loop so
    /// that you don't go over that loop point or the end of the audio clip when
    /// recording."* A producer draws the span first and records into it; the
    /// take is bounded by the clip rather than the clip being whatever the take
    /// happened to be.
    ///
    /// ⛔ **It is a THIRD state and not a missing source, and that distinction
    /// is load-bearing.** [`crate::source::AudioSource`] already models *"the
    /// file has moved"* — `path: None`, drawn as missing, offering to relocate.
    /// Reusing that for *"nothing has been recorded here yet"* would make an
    /// empty clip a producer deliberately drew look identical to a clip whose
    /// audio they had lost, and the interface would have to guess which
    /// sentence to show.
    ///
    /// ⚠ **It carries no id at all**, because there is nothing yet to point at.
    /// Its start and its length are [`Clip`]'s, like every other clip's, which
    /// is what makes it drag, trim, snap and undo with no new code.
    ///
    /// ⚠ **Recording into it replaces the content with [`Self::Audio`]**, so a
    /// blank clip is a state a clip passes through rather than a kind of clip
    /// that persists after a take lands.
    Blank,
}

impl ClipContent {
    /// The audio source this points at, if it is audio.
    #[must_use]
    pub const fn audio_source(&self) -> Option<AudioSourceId> {
        match self {
            Self::Audio { source_id, .. } => Some(*source_id),
            Self::Midi { .. } | Self::Blank => None,
        }
    }

    /// The pattern this points at, if it is MIDI.
    #[must_use]
    pub const fn midi_source(&self) -> Option<MidiSourceId> {
        match self {
            Self::Midi { source_id, .. } => Some(*source_id),
            Self::Audio { .. } | Self::Blank => None,
        }
    }

    /// The per-placement transposition.
    ///
    /// ⚠ Zero for a blank clip: there is nothing to transpose, and answering
    /// zero is what every caller already does with a clip that is not pitched.
    #[must_use]
    pub const fn transpose_semis(&self) -> i8 {
        match self {
            Self::Audio {
                transpose_semis, ..
            }
            | Self::Midi {
                transpose_semis, ..
            } => *transpose_semis,
            Self::Blank => 0,
        }
    }

    /// ⛔ **Whether this clip is waiting for a take.**
    ///
    /// ⚠ Named rather than matched at each call site: *"is it blank"* is asked
    /// by the renderer, the arrangement view, the recorder and the editor
    /// router, and four `matches!` are four places to get it wrong when a fifth
    /// variant arrives.
    #[must_use]
    pub const fn is_blank(&self) -> bool {
        matches!(self, Self::Blank)
    }
}

/// ⛔ **One point on a clip's gain envelope** — TASK-055A.
///
/// ⚠ **Gain as a fraction, not decibels.** Silence is what *"silence a
/// selection"* writes, and silence in decibels is negative infinity — a value
/// no file format round-trips and no interpolation can pass through. Zero to one
/// is exact at both ends.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct GainPoint {
    /// Where it sits, in ticks from the start of the clip.
    #[ts(type = "number")]
    pub tick: u64,
    /// The gain there, 0.0 to 1.0. ⚠ Zero is silence.
    pub gain: f32,
}

/// ⛔⛔ **A CLIP'S GAIN ENVELOPE, KEPT ON ITS MATERIAL WHILE THE CLIP'S START
/// MOVES INTO IT OR OUT OF IT** — CRPA13, RC review of 2026-09-24.
///
/// `from_offset` and `to_offset` are the clip's `content_offset_ticks` before
/// and after the edit. The material under clip tick `t` is at source tick
/// `offset + t`, so a point at `t` belongs at `t + from_offset - to_offset`.
///
/// ⚠ **Points that fall before the new start are dropped, and one is
/// interpolated AT the new start** — with the rule playback reads an envelope
/// by (linear between points, flat outside them) — so the level where the clip
/// now begins is exactly the level that material had. ⚠ A start moved OUT of
/// the material (a left edge dragged back) only shifts: the level before the
/// first point is that point's, which is what it already was.
#[must_use]
pub fn rebased_envelope(points: &[GainPoint], from_offset: u64, to_offset: u64) -> Vec<GainPoint> {
    if to_offset <= from_offset {
        let later = from_offset - to_offset;
        return points
            .iter()
            .map(|point| GainPoint {
                tick: point.tick.saturating_add(later),
                gain: point.gain,
            })
            .collect();
    }
    let moved = to_offset - from_offset;
    let mut out: Vec<GainPoint> = Vec::with_capacity(points.len() + 1);
    let dropped = points.iter().any(|point| point.tick < moved);
    let lands_on_the_edge = points.iter().any(|point| point.tick == moved);
    if dropped && !lands_on_the_edge {
        out.push(GainPoint {
            tick: 0,
            gain: envelope_level(points, moved),
        });
    }
    out.extend(
        points
            .iter()
            .filter(|point| point.tick >= moved)
            .map(|point| GainPoint {
                tick: point.tick - moved,
                gain: point.gain,
            }),
    );
    out
}

/// The envelope's level at a tick into the clip — linear between points, flat
/// outside them, unity when there are none. ⚠ The rule
/// `wavelyne_app::playback`'s `envelope_at` reads by, so a rebase cannot
/// disagree with what is heard.
fn envelope_level(points: &[GainPoint], at: u64) -> f32 {
    let Some(first) = points.first() else {
        return 1.0;
    };
    if at <= first.tick {
        return first.gain;
    }
    let mut previous = *first;
    for point in points.iter().skip(1) {
        if at <= point.tick {
            let span = point.tick.saturating_sub(previous.tick);
            if span == 0 {
                return point.gain;
            }
            #[allow(clippy::cast_precision_loss)]
            let progress = (at - previous.tick) as f32 / span as f32;
            return previous.gain + (point.gain - previous.gain) * progress;
        }
        previous = *point;
    }
    previous.gain
}

/// One placement of a source on a track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Clip {
    /// Its identity.
    pub id: ClipId,
    /// The track it sits on.
    ///
    /// ⚠ Carried on the clip rather than implied by which track's list it is
    /// in, because clips live in one flat map on the project — see
    /// [`crate::Project::clips`] for why.
    pub track_id: TrackId,
    /// Where it starts on the timeline, in ticks.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it plays for, in ticks.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// How far into the source the clip begins, in ticks.
    ///
    /// ⚠ This is what a trim from the left changes. Moving `start_tick` without
    /// moving this drags the material along with the clip, which is a move
    /// rather than a trim.
    #[ts(type = "number")]
    pub content_offset_ticks: u64,
    /// Whether the content repeats to fill `length_ticks`.
    pub loop_enabled: bool,
    /// The fade in.
    pub fade_in: Fade,
    /// The fade out.
    pub fade_out: Fade,
    /// Clip gain, in decibels.
    pub gain_db: f32,
    /// Its colour, as `0x00RRGGBB`. ⚠ `None` inherits the track's.
    pub color: Option<u32>,
    /// What the producer calls it.
    pub name: String,
    /// Whether it is muted.
    pub muted: bool,
    /// ⛔ **The clip's own gain envelope** — TASK-055A, FR-021's audio editor.
    ///
    /// ⛔ **A THIRD thing, distinct from the clip's fixed [`Self::gain_db`] and
    /// from the track's automation.** Every DAW conflates at least two of them;
    /// keeping them apart is what lets a producer duck one word of a vocal
    /// without touching the clip's level or writing automation the mix will
    /// fight later.
    ///
    /// ⚠ **In ticks from the start of the CLIP**, not the source and not the
    /// timeline — so it moves with the clip when the clip is MOVED.
    ///
    /// ⛔⛔ **It does NOT survive a change of start against the material on its
    /// own, and this line used to say it did** — CRPA13, RC review of
    /// 2026-09-24. ▶ A trim from the left, the right half of a split, a blade
    /// stroke and the tail `clear_span` keeps all move the clip's start INTO its
    /// material and advance `content_offset_ticks` to match; the envelope's
    /// ticks were left alone, so a duck drawn under one word slid onto the next.
    /// ⚠ Every builder that moves the start against the material now rebases
    /// the envelope with [`rebased_envelope`] — points before the new start are
    /// dropped and one is interpolated AT it, so the level there is exactly what
    /// it was.
    ///
    /// ⚠ Empty means unity everywhere. `serde(default)` so an older `.wavelyne`
    /// opens.
    #[serde(default)]
    pub gain_points: Vec<GainPoint>,
    /// ⛔ **The DC offset to subtract on playback** — TASK-055A.
    ///
    /// ⛔ **A MEASURED number, not a flag.** Removing DC means subtracting the
    /// file's mean sample value, and that mean can only come from reading the
    /// file. Storing the measurement rather than a `bool` keeps the audio
    /// thread from computing one, and makes the removal *reproducible*: the
    /// same clip subtracts the same constant on every machine that opens the
    /// project, whether or not the samples are still on that disk.
    ///
    /// ⚠ It lives here beside [`Self::gain_db`] and [`Self::gain_points`]
    /// rather than on the content, because it is the fourth thing done to this
    /// placement's level — and because [`ClipContent`] is `Eq`, which a float
    /// would take away from it.
    ///
    /// ⚠ Zero is "no removal", which is what an older `.wavelyne` defaults to —
    /// so a file written before this field opens and sounds as it did.
    #[serde(default)]
    pub dc_offset: f32,
    /// ⛔ **Which take lane it sits on** — TASK-059, FR-021.
    ///
    /// ⛔ **A take is a clip on a numbered row of its track**, not a copy of
    /// anything. Recording the same bars again stacks a new lane rather than
    /// replacing what was there, and the comp — `Track::comp` — says which lane
    /// is heard where. Nothing is destroyed and nothing is duplicated.
    ///
    /// ⚠ Zero is the ordinary case: a clip on the track's first row, which is
    /// what every clip in a session that has never been comped is.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    pub take_lane: u32,
    /// ⛔⛔ **THE WORDS THIS TAKE WAS CUT AGAINST** — TASK-118, FR-025, § F-14.
    ///
    /// ⛔ **§ F-14 calls this `Take.lyricSnapshot`, and there is no `Take`
    /// struct in this crate.** ▶ A take *is* a clip on a numbered
    /// [`Self::take_lane`] — see `takes.rs` — so the faithful place for it is
    /// here. ⚠ **That is a translation of the spec, not a transcription of it**,
    /// and it is said out loud because the alternative reading (invent a `Take`
    /// struct) would have been a second model of a thing this crate already has.
    ///
    /// ⚠ **And it makes § F-14's headline claim free.** *"The words for a take
    /// are stored with the take, so a comp carries its own lyrics"* — a comp is
    /// a list of choices over take lanes ([`crate::takes::comp_at`]), so once
    /// each take carries its own snapshot the comp carries the right words per
    /// region with nothing else written.
    ///
    /// ⛔ **A `LyricTrackId`, not a `String`.** A foreign or unparsed id cannot
    /// be stored, and `None` is a first-class *"this take was not cut against
    /// any words"* rather than an empty string that could mean either.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    pub lyric_snapshot: Option<crate::id::LyricTrackId>,
    /// What it points at.
    pub content: ClipContent,
}

impl Clip {
    /// The tick one past the end of this clip.
    ///
    /// ⚠ Saturating, for the reason [`crate::source::Note::end_tick`] is.
    #[must_use]
    pub const fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.length_ticks)
    }

    /// Whether this clip covers the given tick.
    #[must_use]
    pub const fn covers(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn midi_clip(source: MidiSourceId) -> Clip {
        Clip {
            id: ClipId::new(),
            track_id: TrackId::new(),
            start_tick: 3840,
            length_ticks: 3840,
            content_offset_ticks: 0,
            loop_enabled: true,
            fade_in: Fade::default(),
            fade_out: Fade::default(),
            gain_db: 0.0,
            color: None,
            name: "Verse drums".to_owned(),
            muted: false,
            gain_points: Vec::new(),
            dc_offset: 0.0,
            take_lane: 0,
            lyric_snapshot: None,
            content: ClipContent::Midi {
                source_id: source,
                transpose_semis: 0,
            },
        }
    }

    #[test]
    fn thirty_two_placements_of_one_pattern_share_one_source() {
        // ⛔ The acceptance criterion for TASK-037A, stated as a test. Under the
        // old inline-notes model each of these would carry its own copy and no
        // edit could ever reach the other thirty-one.
        let source = MidiSourceId::new();
        let placements: Vec<Clip> = (0..32).map(|_| midi_clip(source)).collect();

        assert_eq!(placements.len(), 32);
        for clip in &placements {
            assert_eq!(clip.content.midi_source(), Some(source));
        }
        // ⚠ And they are still thirty-two distinct clips.
        let mut ids: Vec<_> = placements.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 32);
    }

    #[test]
    fn transposition_belongs_to_the_placement_not_to_the_pattern() {
        // ⛔ The line that makes a pattern a pattern. If this moved onto
        // `MidiSource`, transposing one placement would transpose all of them.
        let source = MidiSourceId::new();
        let mut a = midi_clip(source);
        let b = midi_clip(source);

        a.content = ClipContent::Midi {
            source_id: source,
            transpose_semis: 5,
        };

        assert_eq!(a.content.transpose_semis(), 5);
        assert_eq!(b.content.transpose_semis(), 0);
        assert_eq!(a.content.midi_source(), b.content.midi_source());
    }

    #[test]
    fn a_midi_clip_points_at_no_audio_and_an_audio_clip_at_no_pattern() {
        let midi = ClipContent::Midi {
            source_id: MidiSourceId::new(),
            transpose_semis: 0,
        };
        let audio = ClipContent::Audio {
            source_id: AudioSourceId::new(),
            source_start_frame: 0,
            stretch: StretchMode::Off,
            transpose_semis: 0,
            warp_markers: Vec::new(),
            reversed: false,
            normalized: false,
            pitch_moves: Vec::new(),
        };
        assert!(midi.audio_source().is_none());
        assert!(midi.midi_source().is_some());
        assert!(audio.midi_source().is_none());
        assert!(audio.audio_source().is_some());
    }

    #[test]
    fn a_clip_covers_its_own_span_and_not_the_tick_after_it() {
        let clip = midi_clip(MidiSourceId::new());
        assert!(!clip.covers(3839));
        assert!(clip.covers(3840));
        assert!(clip.covers(7679));
        // ⚠ Half-open. Two clips butted end to end must not both claim one tick.
        assert!(!clip.covers(7680));
    }

    #[test]
    fn the_wire_tag_for_clip_content_is_stable() {
        // ⛔ The wire format IS the collaboration protocol (Phase 9). A rename
        // of the Rust variant must not silently change what a peer receives.
        let midi = ClipContent::Midi {
            source_id: MidiSourceId::nil(),
            transpose_semis: -3,
        };
        let json = serde_json::to_string(&midi).unwrap();
        assert!(json.contains("\"kind\":\"midi\""), "{json}");
        assert!(json.contains("\"sourceId\""), "{json}");
        assert!(json.contains("\"transposeSemis\":-3"), "{json}");
        // ⛔ And no `notes` field, ever.
        assert!(!json.contains("notes"), "{json}");
    }
}
