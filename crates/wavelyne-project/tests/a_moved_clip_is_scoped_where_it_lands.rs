//! ⛔⛔ **A CLIP EDIT IS SCOPED BY THE TRACK IT LEAVES *AND* THE TRACK IT LANDS
//! ON** — CRPA7, RC review of 2026-09-24.
//!
//! ▶ `takeover::track_of` resolved a `Target::Clip` through this machine's own
//! lookup — the track the clip sits on NOW. ⚠ A move is a whole-clip write whose
//! `after` carries a different `track_id`, so:
//!
//! - ⛔ **a clip dragged INTO a handed-over track by somebody else** was scoped by
//!   the track it left, and landed on the holder's track unchallenged;
//! - ⛔ **a holder confined to their track dragged a clip OUT to one they do not
//!   hold** — scoped by the track they held, so it was `Held`;
//! - ⛔ **a holder could not add a clip at all**: a new clip is one this machine
//!   has never seen, so the lookup answered nothing and the edit was
//!   `Unscopable` — the grant made its own track read-only to its holder.
//!
//! ▶ A whole-clip write now names BOTH tracks: the one in its `after` and, when
//! this machine knows the clip, the one it sits on now. Every one of them has
//! to pass.

use std::collections::BTreeMap;

use wavelyne_project::clip::{Clip, ClipContent, Fade};
use wavelyne_project::id::{AuthorId, ClipId, MidiSourceId, TrackId};
use wavelyne_project::op::{Edit, OpKind, Operation, Target, Value};
use wavelyne_project::peer::PeerId;
use wavelyne_project::takeover::{Grants, TrackLookup, Verdict};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// ⚠ A two-line map instead of an arrangement — what `TrackLookup` is for.
struct Placed(BTreeMap<ClipId, TrackId>);

impl TrackLookup for Placed {
    fn track_of_clip(&self, clip: ClipId) -> Option<TrackId> {
        self.0.get(&clip).copied()
    }
}

fn a_clip(id: ClipId, track: TrackId) -> Clip {
    Clip {
        id,
        track_id: track,
        start_tick: 0,
        length_ticks: 3840,
        content_offset_ticks: 0,
        loop_enabled: false,
        fade_in: Fade::default(),
        fade_out: Fade::default(),
        gain_db: 0.0,
        color: None,
        name: "Take".to_owned(),
        muted: false,
        gain_points: Vec::new(),
        dc_offset: 0.0,
        take_lane: 0,
        lyric_snapshot: None,
        content: ClipContent::Midi {
            source_id: MidiSourceId::new(),
            transpose_semis: 0,
        },
    }
}

fn writing(clip: Clip) -> Operation {
    Operation::new(
        AuthorId::new(),
        10,
        OpKind::MoveClips,
        vec![Edit::new(
            Target::Clip { id: clip.id },
            Value::Absent,
            Value::Clip(Box::new(clip)),
        )],
        0,
    )
}

fn holder() -> PeerId {
    PeerId::new("aaaaaaaaaaaaaaaa")
}

fn stranger() -> PeerId {
    PeerId::new("bbbbbbbbbbbbbbbb")
}

/// ⛔⛔ **THE HOLDER CAN ADD A CLIP TO THE TRACK THEY WERE HANDED.**
#[test]
fn a_holder_may_place_a_new_clip_on_their_own_track() {
    let bass = TrackId::new();
    let mut grants = Grants::default();
    grants.give(bass, holder());

    let fresh = writing(a_clip(ClipId::new(), bass));
    assert_eq!(
        grants.verdict(&fresh, &holder(), 10, &Placed(BTreeMap::new())),
        Verdict::Held,
        "⛔⛔ a new clip on the holder's own track was refused — the grant made \
         the track it hands over read-only to the person it was handed to"
    );
}

/// ⛔⛔ **NOBODY ELSE CAN DROP A CLIP INTO A HANDED-OVER TRACK.**
#[test]
fn a_clip_moved_into_a_held_track_by_anybody_else_is_refused() {
    let (bass, drums) = (TrackId::new(), TrackId::new());
    let mut grants = Grants::default();
    grants.give(bass, holder());

    let id = ClipId::new();
    let lookup = Placed(BTreeMap::from([(id, drums)]));
    // ⚠ The clip sits on Drums, which nobody holds, and lands on Bass.
    let moved = writing(a_clip(id, bass));
    assert_eq!(
        grants.verdict(&moved, &stranger(), 10, &lookup),
        Verdict::Outside,
        "⛔⛔ a clip was dropped onto a handed-over track by somebody who does not \
         hold it — scoped by the track it LEFT"
    );
}

/// ⛔ **A CONFINED HOLDER CANNOT DRAG A CLIP OUT OF THEIR SCOPE.**
#[test]
fn a_holder_cannot_move_a_clip_out_to_a_track_they_do_not_hold() {
    let (bass, drums) = (TrackId::new(), TrackId::new());
    let mut grants = Grants::default();
    grants.give(bass, holder());

    let id = ClipId::new();
    let lookup = Placed(BTreeMap::from([(id, bass)]));
    let moved = writing(a_clip(id, drums));
    assert_eq!(
        grants.verdict(&moved, &holder(), 10, &lookup),
        Verdict::Outside,
        "⛔ a holder wrote a track they do not hold by dragging a clip onto it"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** A move entirely between free tracks is free.
#[test]
fn a_move_between_free_tracks_is_still_free() {
    let (bass, drums, keys) = (TrackId::new(), TrackId::new(), TrackId::new());
    let mut grants = Grants::default();
    grants.give(bass, holder());

    let id = ClipId::new();
    let lookup = Placed(BTreeMap::from([(id, drums)]));
    let moved = writing(a_clip(id, keys));
    assert_eq!(
        grants.verdict(&moved, &stranger(), 10, &lookup),
        Verdict::Free
    );
}

/// ⛔ **THE OWNER LOCK'S QUESTION HAS THE SAME ANSWER** — `Grants::tracks_of_edit`.
///
/// ▶ The application refuses its own producer's gesture into a track they
/// handed away, and it asked `track_of_edit`, which takes a TARGET: for a clip
/// dragged from Drums into the handed-over Bass it answered Drums alone. ⚠ The
/// edit-taking twin answers both, and the lock refuses if ANY is held.
#[test]
fn the_owner_lock_sees_both_tracks_of_a_move() {
    let (bass, drums) = (TrackId::new(), TrackId::new());
    let grants = Grants::default();
    let id = ClipId::new();
    let lookup = Placed(BTreeMap::from([(id, drums)]));
    let moved = writing(a_clip(id, bass));

    let mut tracks = grants.tracks_of_edit(&moved.edits[0], &lookup);
    tracks.sort();
    let mut expected = vec![bass, drums];
    expected.sort();
    assert_eq!(
        tracks, expected,
        "⛔⛔ the owner lock would scope a move by one track only"
    );
    assert_eq!(
        grants.track_of_edit(&moved.edits[0].target, &lookup),
        Some(drums),
        "⚠ the target-only answer, for contrast: the track the clip LEAVES"
    );
}
