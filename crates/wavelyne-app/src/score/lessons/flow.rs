//! ⛔⛔ **RAP & FLOW'S FLOW TAKE: A TAKE RAPPED OVER THE WORKING SONG, HEARD**
//! — TASK-402 and TASK-405 (Freally Handscore's FR-161, its
//! `lessons_flow_take_start`/`_status`/`_stop` at 7949472, its
//! `bridge/lesson_mode.rs`).
//!
//! ⛔ **Decided 2026-11-04 (the lessons-integration gaps, item 3), with the code
//! in front of us**: the flow takes are answered **as Handscore answered them,
//! through live listening** — TASK-405's lesson ears (`super::Ears`, Wavelyne's
//! own input, `ListenKind::Syllables`) — and not by recording a take:
//!
//! - **Nothing is recorded.** The syllables' onsets are heard as they arrive and
//!   kept as ticks of the song, never a sound (FR-165; the privacy promise
//!   TASK-405 makes for every lesson). A take through Wavelyne's record path
//!   would write a WAV for a lesson's scratch project, which has no folder.
//! - **M4's *Rap it* cannot stand in for it.** The Lyric Lane's flow grid times
//!   a take recorded *on the lyric sheet's own track* (`lyrics::rap_plan`), and
//!   a lesson's words hang on its song's melody — a MIDI track, which takes no
//!   vocal, and whose notes a tapped take would change.
//! - **The same timing as Rap it's**: `song::craft::rapped`, Handscore's own —
//!   each placed syllable matched to the nearest onset within its reach
//!   (`craft::pocket_against`, which *Rap it* uses too), the pocket it was rapped
//!   in, and each syllable's offset in its flow-grid cell.
//!
//! The take's onsets are then kept for the making step's Check, **once**: a
//! pocket target judges them (`make::make_check`) and lets them go. A take is
//! offered only in Rap & Flow with its Listen switch on (Handscore's Live
//! Listening decisions 11 and 12).

use std::time::Instant;

use wavelyne_score::follow::heard::{is_onset, Detection};
use wavelyne_score::listen::ListenKind;
// The lessons' ticks a quarter note — a `SongDoc`'s, which its placed
// syllables are read in (MIDI Master's).
use wavelyne_score::model::PPQ as SONG_PPQ;
use wavelyne_score::song::craft;
use serde_json::{json, Value};

use super::{none, Ears, Lesson};
use crate::score::wire::BridgeError;

/// Rap & Flow: the course whose Listen switch the flow take answers to.
const RAP: &str = "rap";

/// The most onsets a take keeps: sixteen a bar for 512 bars (Handscore's).
const MAX_ONSETS: usize = 16 * 512;

/// ⛔ **A take rapped over the learner's song**: ⛔ only its syllables' onsets,
/// as ticks of the song — never a sound — and the last take's only until a
/// making step checks them (FR-165).
#[derive(Debug, Default)]
pub(super) struct Rapping {
    /// A take under way: the onsets heard so far.
    taking: Option<Vec<u32>>,
    /// Its end asked for: when its last syllables are in and it is timed.
    settle: Option<Instant>,
    /// The last take's onsets, until checked.
    last: Option<Vec<u32>>,
}

impl Rapping {
    /// ⛔ **The last take's onsets, let go** — what a pocket target judges, once.
    pub(super) fn checked(&mut self) -> Option<Vec<u32>> {
        self.last.take()
    }
}

/// A tick of the project's on the song's own clock.
fn on_song(tick: u32, ppq: u32) -> u32 {
    u32::try_from(crate::smf_import::rescale(u64::from(tick), ppq, SONG_PPQ)).unwrap_or(u32::MAX)
}

/// A tick of the song's on the project's clock.
fn on_project(tick: u32, ppq: u32) -> u64 {
    crate::smf_import::rescale(u64::from(tick), SONG_PPQ, ppq)
}

/// ⛔ **What the ears heard since the last call, onto `into`**: each onset's
/// tick on the song's clock — a syllable's, or anything else that began —
/// never its sound. Those heard while the transport stood still (no tick) are
/// let go.
fn onsets(ears: &mut Option<Box<dyn Ears>>, ppq: u32, into: &mut Vec<u32>) {
    let Some(ears) = ears.as_mut() else {
        return;
    };
    let mut heard: Vec<Detection> = Vec::new();
    ears.drain(0, &mut heard);
    for d in heard {
        if into.len() >= MAX_ONSETS {
            break;
        }
        if let (true, Some(tick)) = (is_onset(d.detected), d.tick) {
            into.push(on_song(tick, ppq));
        }
    }
}

/// ⛔ **`lessons_flow_take_start`**: a flow take begins — the input opened to
/// hear syllables, nothing heard before it kept, and the working song rolled
/// from the bar before its first placed syllable (the song's own bar is the
/// count-in). ⚠ Refused unless a lesson is open with its working song in the
/// scratch (a song tool's step) and Rap & Flow's Listen switch is on.
///
/// # Errors
/// `bridge.badArgs` as above; the ears' own refusal when the input cannot open.
pub(in crate::score) fn flow_take_start(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    const COMMAND: &str = "lessons_flow_take_start";
    none(COMMAND, args)?;
    let refused = || BridgeError::bad_args(COMMAND);
    let song_on = lesson.open(COMMAND)?.song_on;
    let listens = lesson
        .desk
        .ears
        .as_ref()
        .is_some_and(|ears| ears.listens(RAP));
    if !song_on || !listens {
        return Err(refused());
    }
    let project = lesson.session.project();
    let ppq = project.ppq();
    let doc = super::super::grade::song_doc(project).ok_or_else(refused)?;
    let from = craft::Read::of(&doc).map_or(0, |read| {
        let bar = wavelyne_score::model::bar_ticks(read.stage.time_sig).max(1);
        let first = read.placed.iter().map(|p| p.tick).min().unwrap_or(0);
        on_project((first / bar).saturating_sub(1) * bar, ppq)
    });
    if let Some(ears) = lesson.desk.ears.as_mut() {
        ears.open(ListenKind::Syllables)?;
    }
    lesson.desk.keys.arm(false);
    lesson.open(COMMAND)?.rapping = Rapping {
        taking: Some(Vec::new()),
        ..Rapping::default()
    };
    lesson.stop();
    lesson.roll_from(from, true);
    Ok(json!({ "countIn": 0, "stage": Value::Null }))
}

/// ⛔ **`lessons_flow_take_status`** (polled): what was heard taken off the
/// ears — its onsets' ticks alone — and how many so far.
pub(in crate::score) fn flow_take_status(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    none("lessons_flow_take_status", args)?;
    let ppq = lesson.session.project().ppq();
    let desk = &mut *lesson.desk;
    let Some(taking) = desk
        .open
        .as_deref_mut()
        .and_then(|open| open.rapping.taking.as_mut())
    else {
        return Ok(json!({ "state": "idle", "heard": 0 }));
    };
    onsets(&mut desk.ears, ppq, taking);
    Ok(json!({ "state": "rapping", "heard": taking.len() }))
}

/// ⛔ **`lessons_flow_take_stop`**: the take ends — the transport stops. It
/// answers `{ settling: ms }` while its last syllables are still on their way
/// (the input's latency and a moment more); then it times the take against the
/// placed syllables (`{ rapped }`, `song::craft::rapped`, `null` for a song
/// with nothing to time it against), closes the input, and keeps its onsets for
/// the step's Check — and only until then.
///
/// # Errors
/// `bridge.badArgs` with no take under way.
pub(in crate::score) fn flow_take_stop(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    const COMMAND: &str = "lessons_flow_take_stop";
    none(COMMAND, args)?;
    lesson.stop();
    let refused = || BridgeError::bad_args(COMMAND);
    let ppq = lesson.session.project().ppq();
    {
        let desk = &mut *lesson.desk;
        let taking = desk
            .open
            .as_deref_mut()
            .and_then(|open| open.rapping.taking.as_mut())
            .ok_or_else(refused)?;
        onsets(&mut desk.ears, ppq, taking);
    }
    let mut settle = lesson.open(COMMAND)?.rapping.settle.take();
    if let Some(ms) = lesson.settling(&mut settle) {
        lesson.open(COMMAND)?.rapping.settle = settle;
        return Ok(json!({ "settling": ms }));
    }
    let heard = lesson
        .open(COMMAND)?
        .rapping
        .taking
        .take()
        .unwrap_or_default();
    lesson.listen_off();
    let rapped = super::super::grade::song_doc(lesson.session.project())
        .and_then(|doc| craft::rapped(&doc, &heard));
    lesson.open(COMMAND)?.rapping.last = Some(heard);
    Ok(json!({ "rapped": rapped }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_goes_between_the_clocks_and_back() {
        assert_eq!(on_song(960, 960), 960);
        assert_eq!(on_song(480, 480), 960);
        assert_eq!(on_project(960, 480), 480);
        assert_eq!(on_project(on_song(1_234, 960), 960), 1_234);
    }

    #[test]
    fn a_take_checked_is_let_go() {
        let mut rapping = Rapping {
            last: Some(vec![1, 2, 3]),
            ..Rapping::default()
        };
        assert_eq!(rapping.checked(), Some(vec![1, 2, 3]));
        assert_eq!(rapping.checked(), None, "once");
    }
}
