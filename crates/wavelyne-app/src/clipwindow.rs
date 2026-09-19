//! ⛔⛔ **WHERE A CLIP'S WINDOW OVER ITS SOURCE BEGINS — ONE ANSWER.**
//!
//! # ⛔ The defect this module exists to close
//!
//! An audio clip carries **two** fields that both mean "start further into the
//! material", and until 2026-09-17 the engine read one of them and every edit
//! wrote the other.
//!
//! - [`Clip::content_offset_ticks`] is the general one. Its own documentation
//!   says *"this is what a trim from the left changes"*, and `ops::trim_clip`,
//!   `ops::tail_of`, `clear_span` and `record_over` all write it, whatever the
//!   clip holds.
//! - `ClipContent::Audio::source_start_frame` is the sample-accurate one, in the
//!   **file's own frames**. It is written when a clip is created, by a bounce,
//!   and by the slip edit (`AudioEditorEdit::MoveStart`) — and by nothing else.
//!
//! ⛔ `Playback::piece_of` read only the second. So **splitting an audio clip
//! produced two clips that both played from the same place**: cut an eight-bar
//! take at bar five and bars one to four sounded again over bars five to eight,
//! while the take's real ending became unreachable. The same path is `ops::cut`,
//! `clear_span`, recording over a take, and dragging a clip's left edge — which
//! moved the audio along instead of trimming it.
//!
//! ⚠ **`tail_of`'s own doc comment asserted the opposite**: *"the material moves
//! with the edge … or the tail replays the clip's opening"*. It was right about
//! what had to happen and wrong about whether it did, because no test ever
//! looked at where the tail actually read from. The MIDI half was fine
//! throughout — `plan_notes` subtracts `content_offset_ticks` — which is why a
//! split felt correct in the piano roll and wrong in the arrangement.
//!
//! # ⚠ Why the fix is here and not in `ops`
//!
//! ▶ **`ops` cannot convert ticks to frames.** It would need the tempo map
//! *and* the source file's sample rate at the moment the edit is built, and it
//! would then have to keep two fields in step for ever — which is the second
//! place that knows the shape, and the thing every gate in this project exists
//! to prevent. ⛔ So the edits go on writing the one field the model documents,
//! and the **two readers** — the engine and the audio editor's waveform — ask
//! this module the same question and get the same answer.

use wavelyne_project::clip::{Clip, ClipContent};
use wavelyne_project::Project;

/// The frames between two ticks, at a given sample rate.
///
/// ⚠ Through the tempo map, so a rate written mid-clip is honoured. Clamped at
/// zero: `to_tick` before `from_tick` is a caller's mistake, not a negative
/// number of frames.
#[must_use]
pub fn frames_between(project: &Project, from_tick: u64, to_tick: u64, rate: u32) -> u64 {
    let map = project.tempo_map();
    let ppq = project.ppq();
    let span = wavelyne_project::timeline::seconds_at(to_tick, ppq, map)
        - wavelyne_project::timeline::seconds_at(from_tick, ppq, map);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let frames = (span.max(0.0) * f64::from(rate)) as u64;
    frames
}

/// ⛔ **The frame in the source file this clip's material begins at**, with both
/// halves of the answer folded together.
///
/// `rate` is the **source file's** sample rate, because that is the unit
/// `source_start_frame` is already in — the caller converts to the session's
/// rate afterwards if it needs to, exactly as it did before.
///
/// ⛔ **Measured BACKWARD from the clip's start, not forward from it.** The
/// material this skips was laid down *before* where the clip now begins, so the
/// tempo that governs its length is the tempo over `[start − offset, start)`.
/// ⚠ Measuring `[start, start + offset)` instead gives the same answer at a
/// constant tempo and the wrong one across a tempo change — which is precisely
/// the session where a producer would never think to look.
///
/// ⚠ **Saturating, for a clip dragged left of its own window origin.** Trim four
/// bars off the front and then drag the clip to bar one and the origin would be
/// before the start of the song. There is no right answer once the original
/// placement is gone; under-skipping is the safe half, because it plays material
/// the producer has heard rather than silence past the end of the file.
///
/// ⚠ Returns `0` for a clip that holds notes. A MIDI clip's offset is honoured
/// in **ticks** by `plan_notes`, and converting it to frames here would be a
/// second, wrong answer to a question that already has a right one.
#[must_use]
pub fn source_start_of(project: &Project, clip: &Clip, rate: u32) -> u64 {
    let ClipContent::Audio {
        source_start_frame, ..
    } = clip.content
    else {
        return 0;
    };
    let origin = clip.start_tick.saturating_sub(clip.content_offset_ticks);
    source_start_frame.saturating_add(frames_between(project, origin, clip.start_tick, rate))
}
