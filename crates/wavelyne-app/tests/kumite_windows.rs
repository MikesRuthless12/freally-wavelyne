//! ⛔⛔ **A BATTLE IS A SET OF WINDOWS, AND ARRIVAL ORDER CANNOT CHANGE IT** —
//! TASK-114, § F-01.
//!
//! # ⛔⛔ THE GATE THE PLAN NAMES, AND WHY IT IS THE ONE THAT MATTERS
//!
//! ▶ *"Gate it by running the same operation set through three sessions in three
//! different arrival orders and comparing the resulting content — any guard that
//! consults local turn state or a wall clock goes red, which is the divergence
//! made visible."*
//!
//! ⚠ **That is not a restatement of the unit tests.** `kumite.rs`'s own tests ask
//! whether the predicate is right; this asks whether it is **pure**, which is a
//! different question and the one that costs a producer their song. A guard that
//! read `Instant::now()`, or a "whose turn is it now" counter that advanced as
//! operations arrived, passes every unit test in this repository and fails here.
//!
//! ⛔ **The assertion is the CONTENT**, not a count of refusals. A rule that
//! refused everything would make three empty projects agree perfectly.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use wavelyne_app::session::Session;
use wavelyne_project::clip::{Clip, ClipContent, Fade};
use wavelyne_project::id::{AuthorId, ClipId, MidiSourceId, TrackId};
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::PPQ;
use wavelyne_project::source::MidiSource;
use wavelyne_project::template::Template;

use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// ⚠ Four bars of 4/4 at the default PPQ, which is what a new project opens in.
const BAR: u64 = 4 * PPQ as u64;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("wavelyne-kumite-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// ⚠ **One pattern, in the file itself, before anybody opens it.**
///
/// ⛔ **Not fixture convenience — correctness of the gate.** A clip naming a
/// `MidiSourceId` the receiver has never seen is refused by `apply` with *"points
/// at a source that is not in this project"*, long before the turn check runs.
/// ▶ Every case below would then be green for a reason that has nothing to do
/// with a battle, which is the shape recorded in
/// `[[lesson-a-green-from-an-unverified-fixture]]`.
const PATTERN: &str = "11111111-2222-3333-4444-555555555555";

fn pattern_id() -> MidiSourceId {
    match MidiSourceId::parse(PATTERN) {
        Some(id) => id,
        None => panic!("the fixture pattern id is not a uuid"),
    }
}

fn shared_project(dir: &Path) -> PathBuf {
    let path = dir.join("battle.wavelyne");
    let mut maker = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    if maker
        .commit(
            ops::add_midi_source(MidiSource {
                id: pattern_id(),
                name: "round".to_owned(),
                length_ticks: BAR,
                notes: std::collections::BTreeMap::new(),
                cc_lanes: Vec::new(),
                swing: 0,
                classic: None,
            }),
            0,
        )
        .is_err()
    {
        panic!("the fixture pattern did not commit");
    }
    match maker.save_as(&path, 0) {
        Ok(()) => path,
        Err(error) => panic!("the shared project could not be written: {error}"),
    }
}

fn session_on(path: &Path, dir: &Path, author: AuthorId) -> Session {
    let mut session = Session::new(author, &Template::factory(), 0, Some(dir.join("journals")));
    if let Err(error) = session.open(path, 0) {
        panic!("the shared project could not be opened: {error}");
    }
    session.set_sharing(true);
    session
}

fn first_track(session: &Session) -> TrackId {
    match session.project().tracks().first() {
        Some(track) => track.id,
        None => panic!("the factory template has no tracks"),
    }
}

/// ⚠ **The content, as one comparable value.** ▶ Clip identity, position and
/// length — which is exactly what a turn window governs.
fn content(session: &Session, track: TrackId) -> BTreeMap<String, (u64, u64)> {
    session
        .project()
        .clips_on(track)
        .into_iter()
        .map(|clip| (clip.id.to_string(), (clip.start_tick, clip.length_ticks)))
        .collect()
}

fn ada() -> PeerId {
    PeerId::new("adachannel0000")
}

fn kai() -> PeerId {
    PeerId::new("kaichannel0000")
}

/// ⚠ The channel of the machine that opens the battle — not in the order: a
/// host may referee a battle between two others.
fn referee() -> PeerId {
    PeerId::new("refchannel0000")
}

/// ⛔ A battle: two producers, two rounds, one bar a turn, from bar 1.
///
/// ▶ ada owns bars 1 and 3; kai owns bars 2 and 4.
///
/// ⛔⛔ **OPENED AS THE ROOM OPENS ONE NOW** — CRB5, RC review of 2026-09-24.
/// ▶ The battle is project state written by an operation, seating AUTHORS: each
/// channel introduces itself first (`Session::introduce`, what the `author`
/// relay kind carries), exactly as a first operation would bind it.
fn open(session: &mut Session, ada_is: AuthorId, kai_is: AuthorId) {
    for (channel, author) in [(ada(), ada_is), (kai(), kai_is)] {
        if let Err(error) = session.introduce(&channel, author) {
            panic!("the fixture introduction was refused: {error}");
        }
    }
    if let Err(error) = session.open_battle(&[ada(), kai()], &referee(), 0, 1, 2, 0) {
        panic!("⛔ THE GATE IS BLIND — the battle did not start: {error}");
    }
}

/// ⚠ One MIDI clip, at `at`, `length` long. ▶ A literal rather than a builder
/// so `start_tick` and `length_ticks` are visibly the two numbers under test.
fn a_clip(track: TrackId, at: u64, length: u64) -> Clip {
    Clip {
        id: ClipId::new(),
        track_id: track,
        start_tick: at,
        length_ticks: length,
        content_offset_ticks: 0,
        loop_enabled: false,
        fade_in: Fade::default(),
        fade_out: Fade::default(),
        gain_db: 0.0,
        color: None,
        name: "round".to_owned(),
        muted: false,
        gain_points: Vec::new(),
        dc_offset: 0.0,
        take_lane: 0,
        lyric_snapshot: None,
        content: ClipContent::Midi {
            source_id: pattern_id(),
            transpose_semis: 0,
        },
    }
}

/// Mints one clip placed at `at`, from this session, and takes it off the wire.
fn place(session: &mut Session, track: TrackId, at: u64) -> String {
    send(session, a_clip(track, at, BAR))
}

fn send(session: &mut Session, clip: Clip) -> String {
    if session.commit(ops::add_clip(clip), 0).is_err() {
        panic!("the fixture clip did not commit");
    }
    match session.drain_outbox().into_iter().next() {
        Some(raw) => raw,
        None => panic!("the fixture clip did not reach the outbox"),
    }
}

/// ⛔⛔ **THE PLAN'S GATE: THREE ARRIVAL ORDERS, ONE RESULT.**
#[test]
fn the_same_operations_in_any_order_reach_the_same_project() {
    let dir = scratch("orders");
    let path = shared_project(&dir);

    // ▶ Four legitimate placements, one per window, minted once.
    let (ada_is, kai_is) = (AuthorId::new(), AuthorId::new());
    let mut ada_side = session_on(&path, &dir.join("ada"), ada_is);
    let mut kai_side = session_on(&path, &dir.join("kai"), kai_is);
    let track = first_track(&ada_side);

    let wire = [
        (ada(), place(&mut ada_side, track, 0)),
        (kai(), place(&mut kai_side, track, BAR)),
        (ada(), place(&mut ada_side, track, 2 * BAR)),
        (kai(), place(&mut kai_side, track, 3 * BAR)),
    ];

    // ⚠ **Three genuinely different orders**, and every one of them is an
    // arrival a real transport can produce: interleaved, kai's channel first,
    // ada's channel first.
    //
    // ⛔⛔ **EACH CHANNEL'S OWN OPERATIONS STAY IN ORDER, AND THAT IS NOT A
    // WEAKENING.** ▶ `Kind::Op` rides an **ordered** data channel, and a
    // Lamport clock never runs backwards for one node — so a channel delivering
    // its own writes out of sequence is not a case that exists, and
    // `SyncError::StampReused` now refuses it as a forgery. ⚠ Reversing the whole
    // list, as this once did, reversed *ada relative to ada*, which tested the
    // transport being broken rather than the turn check being pure.
    //
    // ▶ What is still varied is what matters: how the two channels interleave,
    // which is exactly what latency decides and what a wall-clock guard would
    // get wrong.
    let orders: [Vec<usize>; 3] = [vec![0, 1, 2, 3], vec![1, 3, 0, 2], vec![0, 2, 1, 3]];
    let mut results = Vec::new();

    for (which, order) in orders.iter().enumerate() {
        let mut watcher = session_on(&path, &dir.join(format!("watch{which}")), AuthorId::new());
        open(&mut watcher, ada_is, kai_is);
        for index in order {
            let (from, raw) = &wire[*index];
            if let Err(error) = watcher.admit(from, raw) {
                panic!(
                    "⛔⛔ a placement inside its own window was refused in order \
                     {which}: {error}"
                );
            }
        }
        results.push(content(&watcher, track));
    }

    // ⛔ **The measurement.** ▶ Any guard that consulted a wall clock or a
    // local "whose turn is it" counter produces three different maps here.
    assert_eq!(
        results[0], results[1],
        "⛔⛔ forwards and backwards reached DIFFERENT projects — the turn check \
         is not a pure function of the operation"
    );
    assert_eq!(
        results[0], results[2],
        "⛔⛔ interleaved reached a different project again"
    );
    // ⚠ **And it is not three empty ones.** A rule that refused everything would
    // satisfy both assertions above perfectly.
    assert_eq!(
        results[0].len(),
        4,
        "⛔ THE GATE IS BLIND — the four placements did not land at all"
    );
}

/// ⛔⛔ **A PLACEMENT IN SOMEBODY ELSE'S BARS IS REFUSED.**
#[test]
fn a_clip_dropped_in_another_producers_turn_does_not_land() {
    let dir = scratch("not-yours");
    let path = shared_project(&dir);
    let kai_is = AuthorId::new();
    let mut kai_side = session_on(&path, &dir.join("kai"), kai_is);
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    open(&mut host, AuthorId::new(), kai_is);

    // ▶ kai places a clip in bar 1, which is ada's.
    let raw = place(&mut kai_side, track, 0);
    let said = host.admit(&kai(), &raw);
    assert!(
        said.is_err(),
        "⛔⛔ a clip landed in somebody else's turn — the battle is decoration, \
         got {said:?}"
    );
    assert!(
        content(&host, track).is_empty(),
        "⛔⛔ the refusal was a message, not an enforcement — the project moved"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** ▶ Without it, a rule that refused every clip
/// would pass the case above and make the battle unplayable.
#[test]
fn the_same_clip_one_bar_later_is_accepted() {
    let dir = scratch("yours");
    let path = shared_project(&dir);
    let kai_is = AuthorId::new();
    let mut kai_side = session_on(&path, &dir.join("kai"), kai_is);
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    open(&mut host, AuthorId::new(), kai_is);

    // ▶ The identical gesture, in bar 2, which IS kai's.
    let raw = place(&mut kai_side, track, BAR);
    if let Err(error) = host.admit(&kai(), &raw) {
        panic!("⛔⛔ a clip inside the sender's OWN turn was refused: {error}");
    }
    assert_eq!(content(&host, track).len(), 1);
}

/// ⛔⛔ **ONE LONG CLIP CANNOT COVER THE WHOLE BATTLE.**
///
/// ⚠ **The obvious way to win.** ▶ A check that tested only `start_tick` would
/// let a producer place one four-bar clip in their own first bar and own the
/// arena. The span has to be walked, not sampled.
#[test]
fn a_clip_that_straddles_into_another_turn_is_refused() {
    let dir = scratch("straddle");
    let path = shared_project(&dir);
    let ada_is = AuthorId::new();
    let mut ada_side = session_on(&path, &dir.join("ada"), ada_is);
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    open(&mut host, ada_is, AuthorId::new());

    // ▶ Starts in ada's bar 1 and runs four bars, over everybody.
    let raw = send(&mut ada_side, a_clip(track, 0, 4 * BAR));

    let said = host.admit(&ada(), &raw);
    assert!(
        said.is_err(),
        "⛔⛔ one long clip covered every turn in the battle, got {said:?}"
    );
    assert!(content(&host, track).is_empty());
}

/// ⛔ **OUTSIDE THE ARENA IS FREE FOR EVERYBODY.**
///
/// ⚠ A battle claims a stretch of the timeline, not the song. ▶ A predicate that
/// answered "nobody owns this, so nobody may write it" would freeze the rest of
/// the project for everybody the moment a battle opened — and that failure looks
/// exactly like the application being broken.
#[test]
fn a_clip_past_the_last_turn_belongs_to_anybody() {
    let dir = scratch("outside");
    let path = shared_project(&dir);
    let kai_is = AuthorId::new();
    let mut kai_side = session_on(&path, &dir.join("kai"), kai_is);
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    open(&mut host, AuthorId::new(), kai_is);

    // ▶ Bar 9, well past the two rounds of two one-bar turns.
    let raw = place(&mut kai_side, track, 8 * BAR);
    if let Err(error) = host.admit(&kai(), &raw) {
        panic!("⛔⛔ a battle froze the rest of the timeline: {error}");
    }
    assert_eq!(content(&host, track).len(), 1);
}

/// ⛔ **AND WITH NO BATTLE, NOTHING IS GATED AT ALL.**
#[test]
fn a_room_with_no_battle_behaves_as_it_always_did() {
    let dir = scratch("no-battle");
    let path = shared_project(&dir);
    let mut kai_side = session_on(&path, &dir.join("kai"), AuthorId::new());
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    // ⚠ No `open()` here — that is the whole case.
    let raw = place(&mut kai_side, track, 0);
    if let Err(error) = host.admit(&kai(), &raw) {
        panic!("⛔⛔ a room that never opened a battle refused a clip: {error}");
    }
    assert_eq!(content(&host, track).len(), 1);
}

/// ⛔ **ENDING A BATTLE GIVES THE TIMELINE BACK.**
///
/// ⚠ Otherwise the arena is frozen for the rest of the session and the only
/// recovery is to close the room.
#[test]
fn stopping_a_battle_frees_the_bars_again() {
    let dir = scratch("stop");
    let path = shared_project(&dir);
    let kai_is = AuthorId::new();
    let mut kai_side = session_on(&path, &dir.join("kai"), kai_is);
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    open(&mut host, AuthorId::new(), kai_is);
    let refused = place(&mut kai_side, track, 0);
    assert!(
        host.admit(&kai(), &refused).is_err(),
        "⛔ THE GATE IS BLIND"
    );

    if let Err(error) = host.close_battle(0) {
        panic!("the battle's own host could not end it: {error}");
    }

    let raw = place(&mut kai_side, track, 0);
    if let Err(error) = host.admit(&kai(), &raw) {
        panic!("⛔⛔ the battle ended and the bars stayed locked: {error}");
    }
}

/// ⛔⛔ **A BAR IS NOT ALWAYS 3840 TICKS, AND THE WINDOWS ARE IN TICKS.**
///
/// ⚠ **The bug this pins was silent and arithmetic.** `ticks_per_bar` computed
/// `4 / denominator` — **integer** division — so every denominator above 4
/// truncated to zero, and a `.max(1)` rounded it back up. ▶ A 6/8 project got
/// `6 × 1 × 960 = 5760` ticks for a bar that is **2880**: every turn window was
/// exactly twice as long as the panel said, and the windows are what
/// `Sync::admit` enforces.
///
/// ⛔ **Nothing else in the tree could see it.** `kumite.rs`'s own tests pass
/// ticks in directly — correctly, because the conversion is deliberately outside
/// the predicate — so the only place the metre is read had no gate at all.
#[test]
fn a_turn_window_is_one_bar_in_the_projects_own_metre() {
    let dir = scratch("metre");
    let path = shared_project(&dir);
    let mut host = session_on(&path, &dir, AuthorId::new());

    // ▶ 6/8: a bar is 6 × (4/8) × 960 = 2880 ticks, not 5760.
    if host
        .commit(
            ops::set_time_sig_map(vec![wavelyne_project::project::TimeSigMark {
                tick: 0,
                numerator: 6,
                denominator: 8,
            }]),
            0,
        )
        .is_err()
    {
        panic!("the fixture metre did not commit");
    }

    open_one_round(&mut host);
    let schedule = host.schedule();
    assert_eq!(
        schedule[0].to_tick - schedule[0].from_tick,
        2880,
        "⛔⛔ a one-bar turn in 6/8 is not one bar — every window in the battle          is the wrong length, and the windows are what is enforced"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** ▶ 4/4 must still be 3840, or a "fix" that
/// simply returned 2880 for everything would pass the case above.
#[test]
fn four_four_is_still_three_thousand_eight_hundred_and_forty() {
    let dir = scratch("metre-control");
    let path = shared_project(&dir);
    let mut host = session_on(&path, &dir, AuthorId::new());

    open_one_round(&mut host);
    let schedule = host.schedule();
    assert_eq!(schedule[0].to_tick - schedule[0].from_tick, BAR);
}

/// ⚠ One round of one-bar turns between two introduced channels.
fn open_one_round(host: &mut Session) {
    for channel in [ada(), kai()] {
        if let Err(error) = host.introduce(&channel, AuthorId::new()) {
            panic!("the fixture introduction was refused: {error}");
        }
    }
    if let Err(error) = host.open_battle(&[ada(), kai()], &referee(), 0, 1, 1, 0) {
        panic!("⛔ the battle did not start: {error}");
    }
}

/// ⛔⛔ **A PEER CANNOT SAY WHERE A CLIP THEY ARE DELETING ALREADY IS.**
///
/// ▶ **The worst defect this feature had, and one message reached it.**
/// `spans_of` took the window for a removal out of `edit.before` — on the
/// reasoning that the operation's own bytes carry the clip, so the check needs
/// no local state. ⚠ That is true of `after`, which is exactly what
/// `Project::apply` writes. ⛔ It is **false of `before`**: `Project::check`
/// validates only `after`, `apply` writes only `after`, and nothing anywhere
/// cross-checks `before`. It is attacker fiction.
///
/// ⛔⛔ **So a peer deleted any clip in anybody's turn** by claiming, in
/// `before`, that it sat inside their own window. No strike, no error, and the
/// victim's work simply gone.
///
/// # ⚠ THE OPERATION IS MINTED BY THE PRODUCT, THEN ONE FIELD IS CHANGED
///
/// ⛔ **A hand-written JSON operation was tried first and it was worthless.** It
/// came back `SyncError::Malformed` — refused at the parse, having never reached
/// the turn check at all — so the test passed with the vulnerability fully
/// present. ▶ This mints a **real** delete through `ops::remove_clips` and
/// falsifies exactly one number, which is what the attacker would actually do.
#[test]
fn a_forged_before_cannot_delete_a_clip_in_somebody_elses_turn() {
    let dir = scratch("forged-before");
    let path = shared_project(&dir);
    let (ada_is, kai_is) = (AuthorId::new(), AuthorId::new());
    let mut ada_side = session_on(&path, &dir.join("ada"), ada_is);
    let mut kai_side = session_on(&path, &dir.join("kai"), kai_is);
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    open(&mut host, ada_is, kai_is);

    // ▶ ada legitimately places a clip in HER window, bar 1.
    let hers = a_clip(track, 0, BAR);
    let id = hers.id;
    let placed = send(&mut ada_side, hers);
    if let Err(error) = host.admit(&ada(), &placed) {
        panic!("⛔ THE GATE IS BLIND — ada could not place in her own bar: {error}");
    }
    assert_eq!(content(&host, track).len(), 1);

    // ⚠ kai's machine has it too, so kai can mint a REAL delete of it.
    if kai_side.admit(&ada(), &placed).is_err() {
        panic!("⛔ THE GATE IS BLIND — kai's session never received the clip");
    }
    if kai_side.commit(ops::remove_clips(&[id]), 0).is_err() {
        panic!("the fixture delete did not commit");
    }
    let real = match kai_side.drain_outbox().into_iter().next() {
        Some(raw) => raw,
        None => panic!("the fixture delete did not reach the outbox"),
    };

    // ⛔ **The lie, and it is one number.** kai says ada's clip sits at bar 2,
    // which is kai's own window.
    let mut forged: serde_json::Value = match serde_json::from_str(&real) {
        Ok(value) => value,
        Err(error) => panic!("the minted delete is not JSON: {error}"),
    };
    let mut lied = false;
    if let Some(edits) = forged["edits"].as_array_mut() {
        for edit in edits {
            if edit["before"]["v"]["startTick"].is_number() {
                edit["before"]["v"]["startTick"] = serde_json::json!(BAR);
                lied = true;
            }
        }
    }
    assert!(
        lied,
        "⛔ THE GATE IS BLIND — the minted delete carries no `before.startTick` \
         to falsify, so this test can no longer reach the defect it names"
    );

    let said = host.admit(&kai(), &forged.to_string());
    assert!(
        said.is_err(),
        "⛔⛔ A FORGED `before` DELETED SOMEBODY ELSE'S CLIP — every clip in \
         every turn is deletable from any channel, got {said:?}"
    );
    assert_eq!(
        content(&host, track).len(),
        1,
        "⛔⛔ the refusal was a message, not an enforcement — the clip is gone"
    );
}

/// ⛔⛔ **AND NOT BY SAYING THE CLIP WAS NEVER THERE.** Gemini's review
/// (2026-12-01), S-1: the window for a clip edit was asked of this machine only
/// when `before` named a clip. An edit whose `before` says *absent* and whose
/// `after` is the victim's clip, moved into the sender's own bar, named only
/// the sender's window, so it was theirs, and `Project::apply`, which writes
/// `after` whatever `before` says, took the clip. Where a clip this machine
/// knows actually is counts, whatever the operation claims.
#[test]
fn a_before_that_says_absent_cannot_take_a_clip_from_somebody_elses_turn() {
    let dir = scratch("absent-before");
    let path = shared_project(&dir);
    let (ada_is, kai_is) = (AuthorId::new(), AuthorId::new());
    let mut ada_side = session_on(&path, &dir.join("ada"), ada_is);
    let mut kai_side = session_on(&path, &dir.join("kai"), kai_is);
    let mut host = session_on(&path, &dir.join("host"), AuthorId::new());
    let track = first_track(&host);

    open(&mut host, ada_is, kai_is);

    let hers = a_clip(track, 0, BAR);
    let id = hers.id;
    let placed = send(&mut ada_side, hers);
    if let Err(error) = host.admit(&ada(), &placed) {
        panic!("⛔ THE GATE IS BLIND — ada could not place in her own bar: {error}");
    }
    if kai_side.admit(&ada(), &placed).is_err() {
        panic!("⛔ THE GATE IS BLIND — kai's session never received the clip");
    }
    if kai_side.commit(ops::remove_clips(&[id]), 0).is_err() {
        panic!("the fixture delete did not commit");
    }
    let real = match kai_side.drain_outbox().into_iter().next() {
        Some(raw) => raw,
        None => panic!("the fixture delete did not reach the outbox"),
    };

    // ⛔ **The lie:** the clip was never there (`before` is the delete's own
    // `after`, absent), and here it is again, in kai's own bar.
    let mut forged: serde_json::Value = match serde_json::from_str(&real) {
        Ok(value) => value,
        Err(error) => panic!("the minted delete is not JSON: {error}"),
    };
    let mut lied = false;
    if let Some(edits) = forged["edits"].as_array_mut() {
        for edit in edits {
            if edit["before"]["v"]["startTick"].is_number() {
                let mut moved = edit["before"].clone();
                moved["v"]["startTick"] = serde_json::json!(BAR);
                edit["before"] = edit["after"].clone();
                edit["after"] = moved;
                lied = true;
            }
        }
    }
    let before = content(&host, track);
    assert!(
        lied,
        "⛔ THE GATE IS BLIND — the minted delete carries no clip in `before` to hide"
    );

    let said = host.admit(&kai(), &forged.to_string());
    assert!(
        said.is_err(),
        "⛔⛔ A `before` OF ABSENT TOOK SOMEBODY ELSE'S CLIP, got {said:?}"
    );
    assert_eq!(
        content(&host, track),
        before,
        "⛔⛔ the refusal was a message, not an enforcement — the clip moved"
    );
}
