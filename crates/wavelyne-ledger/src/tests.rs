//! ⛔⛔ **THE SPLIT SHEET IS A DOCUMENT PEOPLE SIGN** — TASK-115's gates.
//!
//! ⚠ Every case here is arithmetic that could be confidently wrong, which is the
//! failure mode this feature has and the only one that matters: a sheet that is
//! *approximately* right is worse than one that says it has not been derived.

use std::collections::BTreeMap;

use wavelyne_project::clip::{Clip, ClipContent, Fade};
use wavelyne_project::id::{AuthorId, ClipId, DeviceId, MidiSourceId, NoteId, OpId, TrackId};
use wavelyne_project::op::{Edit, NoteField, OpKind, Operation, ProjectField, Target, Value};
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceChain, DeviceKind, Domain, Track, TrackKind};

use super::*;

// ── Fixtures ────────────────────────────────────────────────────────────────

fn op(author: AuthorId, lamport: u64, edits: Vec<Edit>) -> Operation {
    Operation {
        id: OpId::new(),
        author,
        lamport,
        kind: OpKind::EditTrack,
        edits,
        timestamp: 1_000 + lamport as i64,
        undoes: None,
        mended: Vec::new(),
    }
}

/// ⚠ An undo of `target`, by `author`. ▶ A **normal operation** carrying
/// `undoes` — which is the entire undo model and the whole difficulty here.
fn undo(author: AuthorId, lamport: u64, target: OpId) -> Operation {
    Operation {
        id: OpId::new(),
        author,
        lamport,
        kind: OpKind::EditTrack,
        edits: Vec::new(),
        timestamp: 1_000 + lamport as i64,
        undoes: Some(target),
        mended: Vec::new(),
    }
}

fn a_note(author: AuthorId) -> Note {
    Note {
        id: NoteId::new(),
        start_tick: 0,
        length_ticks: 240,
        pitch: 60,
        velocity: 100,
        release_velocity: 64,
        // ⚠ B5-2/B5-3: a fixture note plays every time, at the
        // velocity it was written at — see `ops::note`.
        chance: 100,
        velocity_deviation: 0,
        pan: 0,
        fine: 0,
        channel: 0,
        expression: Default::default(),
        group: 0,
        author,
    }
}

/// ⚠ One note **added** — `before: Absent` is what separates writing a note from
/// nudging somebody else's, and the derivation reads exactly that.
fn wrote_a_note(author: AuthorId) -> Edit {
    Edit {
        target: Target::Note {
            source: MidiSourceId::new(),
            id: NoteId::new(),
        },
        before: Value::Absent,
        after: Value::Note(Box::new(a_note(author))),
    }
}

fn a_device(id: DeviceId) -> Device {
    Device {
        id,
        kind: DeviceKind::Stock {
            type_id: "gain".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

fn a_track(id: TrackId, devices: Vec<Device>) -> Track {
    let mut track = Track::new(TrackKind::Audio, "Bass");
    track.id = id;
    track.chain = DeviceChain { devices };
    track
}

/// ⚠ A device added the way the product actually adds one: a **whole replacement
/// track** through `ops::replace_track`, with no `AddDevice` kind anywhere.
fn added_a_device(track: TrackId, before: Vec<Device>, after: Vec<Device>) -> Edit {
    Edit {
        target: Target::Track { id: track },
        before: Value::Track(Box::new(a_track(track, before))),
        after: Value::Track(Box::new(a_track(track, after))),
    }
}

fn placed_a_clip(track: TrackId) -> Edit {
    Edit {
        target: Target::Clip { id: ClipId::new() },
        before: Value::Absent,
        after: Value::Clip(Box::new(Clip {
            id: ClipId::new(),
            track_id: track,
            start_tick: 0,
            length_ticks: 3840,
            content_offset_ticks: 0,
            loop_enabled: false,
            fade_in: Fade::default(),
            fade_out: Fade::default(),
            gain_db: 0.0,
            color: None,
            name: "take".to_owned(),
            muted: false,
            gain_points: Vec::new(),
            dc_offset: 0.0,
            take_lane: 0,
            lyric_snapshot: None,
            content: ClipContent::Midi {
                source_id: MidiSourceId::new(),
                transpose_semis: 0,
            },
        })),
    }
}

/// ⛔⛔ **THE SECOND, INDEPENDENT RECORD OF WHO WROTE A NOTE.**
///
/// ▶ `source.rs` puts an `author` on **every note** and says the ledger reads it
/// *"after the log has been compacted"*. ⚠ So two genuinely independent records
/// of authorship exist in this product, and **nothing has ever checked they
/// agree** — a compaction that dropped or rewrote authorship would silently
/// change a document people sign, and every test in the tree would stay green.
///
/// ▶ This is the notes-per-author map read from the notes themselves. `derive`
/// answers the same question from the log; `the_two_records_of_authorship_agree`
/// asserts the two maps are equal.
/// ⚠ **In the tests, not in the library.** ▶ It exists to feed one assertion
/// and had no other caller; a public API kept alive by its own gate is the shape
/// this crate is an apology for.
fn notes_by_author<'a>(
    sources: impl Iterator<Item = &'a wavelyne_project::source::MidiSource>,
) -> BTreeMap<AuthorId, u32> {
    let mut counts: BTreeMap<AuthorId, u32> = BTreeMap::new();
    for source in sources {
        for note in source.notes.values() {
            *counts.entry(note.author).or_default() += 1;
        }
    }
    counts
}

fn share_of(sheet: &SplitSheet, author: AuthorId) -> Option<&Contribution> {
    sheet.contributions.iter().find(|row| row.author == author)
}

// ── The undone set ──────────────────────────────────────────────────────────

/// ⛔⛔ **THE HIGHEST-VALUE GATE IN THE TASK, AND IT GOES RED ON THE NAIVE
/// IMPLEMENTATION.**
///
/// ▶ An undo is a **normal operation appended to the log** — *"the alternative,
/// popping the log, was rejected"*. ⚠ So a derivation that counted edits credits
/// this producer for eight notes they took back, and reports it in a document
/// people sign. ⛔ Worse, it credits them **twice**: once for the original and
/// once for the undo.
#[test]
fn work_that_was_undone_is_not_credited() {
    let ada = AuthorId::new();
    let kept = op(ada, 1, (0..3).map(|_| wrote_a_note(ada)).collect());
    let taken_back = op(ada, 2, (0..8).map(|_| wrote_a_note(ada)).collect());
    let log = vec![kept, taken_back.clone(), undo(ada, 3, taken_back.id)];

    let sheet = derive(&log);
    let row = match share_of(&sheet, ada) {
        Some(row) => row,
        None => panic!("⛔ THE GATE IS BLIND — the author is not on the sheet at all"),
    };

    assert_eq!(
        row.notes, 3,
        "⛔⛔ eight notes the producer TOOK BACK were credited in a document \
         people sign"
    );
    // ⛔ And the undo itself is not work: one standing operation, not two, not
    // three. A count of three would mean the undo was credited as authorship.
    assert_eq!(
        row.operations, 1,
        "⛔⛔ the undo operation was counted as work of its own"
    );
    assert_eq!(sheet.total_operations, 1);
}

/// ⚠ **THE NEGATIVE CONTROL, IN THE SAME FILE.** ▶ Without it a derivation
/// returning zero for everything passes the case above perfectly.
#[test]
fn work_that_still_stands_is_credited_in_full() {
    let ada = AuthorId::new();
    let log = vec![
        op(ada, 1, (0..3).map(|_| wrote_a_note(ada)).collect()),
        op(ada, 2, (0..8).map(|_| wrote_a_note(ada)).collect()),
    ];

    let sheet = derive(&log);
    let row = match share_of(&sheet, ada) {
        Some(row) => row,
        None => panic!("⛔ nobody on the sheet"),
    };
    assert_eq!(
        row.notes, 11,
        "⛔⛔ the derivation under-counts work nobody took back"
    );
    assert_eq!(row.operations, 2);
}

/// ⛔⛔ **A REDO PUTS THE WORK BACK, AND THE SHEET HAS TO KNOW.**
///
/// ▶ *"A redo is an operation that reverses the undo."* ⚠ So reversal is
/// **transitive**: a derivation that asked `undone.contains(id)` once would leave
/// the redone work uncredited for ever, and the producer's share would shrink
/// every time they pressed `Ctrl+Z` and then `Ctrl+Shift+Z`.
#[test]
fn work_that_was_undone_and_then_redone_is_credited_again() {
    let ada = AuthorId::new();
    let work = op(ada, 1, (0..5).map(|_| wrote_a_note(ada)).collect());
    let taking_back = undo(ada, 2, work.id);
    let putting_back = undo(ada, 3, taking_back.id);
    let log = vec![work.clone(), taking_back, putting_back];

    let sheet = derive(&log);
    let row = match share_of(&sheet, ada) {
        Some(row) => row,
        None => panic!("⛔⛔ a redone author vanished from the sheet entirely"),
    };
    assert_eq!(
        row.notes, 5,
        "⛔⛔ work that was undone and REDONE is still missing from the sheet"
    );
}

// ── The three places a naive derivation reads zero ───────────────────────────

/// ⛔⛔ **`devicesAdded` IS NOT AN `OpKind`.**
///
/// ▶ `chain::add_device` builds a whole replacement `Track` and goes through
/// `ops::replace_track` as `OpKind::EditTrack`. ⚠ A derivation looking for an
/// `AddDevice` kind reads **zero devices for the whole project**, for every
/// producer, and nothing else in the tree goes red.
#[test]
fn a_device_added_through_a_track_replacement_is_counted() {
    let ada = AuthorId::new();
    let track = TrackId::new();
    let first = DeviceId::new();
    let second = DeviceId::new();

    let log = vec![op(
        ada,
        1,
        vec![added_a_device(
            track,
            vec![a_device(first)],
            vec![a_device(first), a_device(second)],
        )],
    )];

    let row = match share_of(&derive(&log), ada) {
        Some(row) => row.clone(),
        None => panic!("⛔ nobody on the sheet"),
    };
    assert_eq!(
        row.devices, 1,
        "⛔⛔ every device in the project is invisible to the Split Sheet"
    );
    assert_eq!(
        row.parts,
        vec![track],
        "⛔ the track they worked on is missing"
    );
}

/// ⛔⛔ **THE MASTER BUS IS A SECOND, SEPARATE PATH.**
///
/// ▶ `ops::set_master_chain` writes `Target::ProjectField { MasterChain }` with a
/// `Value::Chain`, and the track diff never sees it. ⚠ Without this arm every
/// master-bus device is invisible — and the master bus is where a mix engineer
/// does most of their work.
#[test]
fn a_device_added_to_the_master_bus_is_counted() {
    let kai = AuthorId::new();
    let device = DeviceId::new();
    let log = vec![op(
        kai,
        1,
        vec![Edit {
            target: Target::ProjectField {
                field: ProjectField::MasterChain,
            },
            before: Value::Chain(Box::new(DeviceChain {
                devices: Vec::new(),
            })),
            after: Value::Chain(Box::new(DeviceChain {
                devices: vec![a_device(device)],
            })),
        }],
    )];

    let row = match share_of(&derive(&log), kai) {
        Some(row) => row.clone(),
        None => panic!("⛔ nobody on the sheet"),
    };
    assert_eq!(
        row.devices, 1,
        "⛔⛔ the master bus does not exist as far as the Split Sheet is concerned"
    );
}

/// ⚠ **A SET DIFFERENCE, NOT A LENGTH SUBTRACTION.**
///
/// ▶ Swapping one device for another leaves the chain the same length. A count
/// that subtracted lengths would credit **zero** for a real addition — and
/// credit a negative number for a removal, which saturates to something absurd.
#[test]
fn swapping_one_device_for_another_still_credits_the_addition() {
    let ada = AuthorId::new();
    let track = TrackId::new();
    let old = DeviceId::new();
    let new = DeviceId::new();

    let log = vec![op(
        ada,
        1,
        vec![added_a_device(
            track,
            vec![a_device(old)],
            vec![a_device(new)],
        )],
    )];

    let row = match share_of(&derive(&log), ada) {
        Some(row) => row.clone(),
        None => panic!("⛔ nobody on the sheet"),
    };
    assert_eq!(row.devices, 1, "⛔⛔ a swap credited nothing");
}

/// ⛔ **REMOVING A DEVICE CREDITS NOTHING, AND DOES NOT UNDERFLOW.**
#[test]
fn removing_a_device_is_not_a_contribution() {
    let ada = AuthorId::new();
    let track = TrackId::new();
    let device = DeviceId::new();
    let log = vec![op(
        ada,
        1,
        vec![added_a_device(track, vec![a_device(device)], Vec::new())],
    )];
    let row = match share_of(&derive(&log), ada) {
        Some(row) => row.clone(),
        None => panic!("⛔ nobody on the sheet"),
    };
    assert_eq!(row.devices, 0);
}

/// ⛔ **A WHOLE PATTERN ARRIVES WITH ITS NOTES INSIDE IT.**
///
/// ▶ A producer importing a MIDI file writes hundreds of notes in **one**
/// operation, and there is no `Target::Note` anywhere in it. ⚠ A derivation that
/// only counted note targets credits them nothing for an afternoon's work.
#[test]
fn notes_inside_a_whole_pattern_are_counted() {
    let ada = AuthorId::new();
    let mut notes = BTreeMap::new();
    for _ in 0..12 {
        let note = a_note(ada);
        notes.insert(note.id, note);
    }
    let source = MidiSource {
        id: MidiSourceId::new(),
        name: "imported".to_owned(),
        length_ticks: 3840,
        notes,
        cc_lanes: Vec::new(),
        swing: 0,
        classic: None,
    };

    let log = vec![op(
        ada,
        1,
        vec![Edit {
            target: Target::MidiSource { id: source.id },
            before: Value::Absent,
            after: Value::MidiSource(Box::new(source)),
        }],
    )];

    let row = match share_of(&derive(&log), ada) {
        Some(row) => row.clone(),
        None => panic!("⛔ nobody on the sheet"),
    };
    assert_eq!(
        row.notes, 12,
        "⛔⛔ an imported pattern credited its author nothing"
    );
}

// ── The two independent records ─────────────────────────────────────────────

/// ⛔⛔ **A GATE NOBODY HAS EVER WRITTEN.**
///
/// ▶ `source.rs` puts an `author` on **every note** and says the ledger reads it
/// *"after the log has been compacted"*. ⚠ So this product has **two genuinely
/// independent records of who wrote a note** — the operation log, and the notes
/// themselves — and until now nothing checked they agree.
///
/// ⛔ A compaction that dropped or rewrote note authorship would silently change
/// a document people sign, and every other test in this repository would stay
/// green.
#[test]
fn the_two_records_of_authorship_agree() {
    let ada = AuthorId::new();
    let kai = AuthorId::new();

    // ▶ Two patterns, built the way the log would have built them.
    let mut hers = BTreeMap::new();
    for _ in 0..7 {
        let note = a_note(ada);
        hers.insert(note.id, note);
    }
    let mut his = BTreeMap::new();
    for _ in 0..4 {
        let note = a_note(kai);
        his.insert(note.id, note);
    }
    let ada_source = MidiSource {
        id: MidiSourceId::new(),
        name: "hers".to_owned(),
        length_ticks: 3840,
        notes: hers,
        cc_lanes: Vec::new(),
        swing: 0,
        classic: None,
    };
    let kai_source = MidiSource {
        id: MidiSourceId::new(),
        name: "his".to_owned(),
        length_ticks: 3840,
        notes: his,
        cc_lanes: Vec::new(),
        swing: 0,
        classic: None,
    };

    let log = vec![
        op(
            ada,
            1,
            vec![Edit {
                target: Target::MidiSource { id: ada_source.id },
                before: Value::Absent,
                after: Value::MidiSource(Box::new(ada_source.clone())),
            }],
        ),
        op(
            kai,
            2,
            vec![Edit {
                target: Target::MidiSource { id: kai_source.id },
                before: Value::Absent,
                after: Value::MidiSource(Box::new(kai_source.clone())),
            }],
        ),
    ];

    // ▶ Record one: derived from the log.
    let from_the_log: BTreeMap<AuthorId, u32> = derive(&log)
        .contributions
        .into_iter()
        .filter(|row| row.notes > 0)
        .map(|row| (row.author, row.notes))
        .collect();

    // ▶ Record two: read from the notes' own `author` fields.
    let from_the_notes = notes_by_author([&ada_source, &kai_source].into_iter());

    assert_eq!(
        from_the_log, from_the_notes,
        "⛔⛔ THE TWO RECORDS OF AUTHORSHIP DISAGREE — one of them is wrong and \
         the Split Sheet reports whichever it happens to read"
    );
    // ⚠ And not two empty maps, which would satisfy the comparison perfectly.
    assert_eq!(from_the_log.get(&ada), Some(&7));
    assert_eq!(from_the_log.get(&kai), Some(&4));
}

// ── The shape of the sheet ──────────────────────────────────────────────────

/// ⛔ **The denominator is STANDING operations**, so it agrees with the
/// numerators above it. ⚠ A total that counted the whole log would make every
/// share too small the moment anybody pressed undo, and the shares would not sum
/// to 100 %.
#[test]
fn the_total_is_what_the_shares_are_fractions_of() {
    let ada = AuthorId::new();
    let kai = AuthorId::new();
    let doomed = op(kai, 3, vec![placed_a_clip(TrackId::new())]);
    let log = vec![
        op(ada, 1, vec![placed_a_clip(TrackId::new())]),
        op(ada, 2, vec![placed_a_clip(TrackId::new())]),
        doomed.clone(),
        undo(kai, 4, doomed.id),
    ];

    let sheet = derive(&log);
    let counted: u32 = sheet.contributions.iter().map(|row| row.operations).sum();
    assert_eq!(
        counted, sheet.total_operations,
        "⛔⛔ the shares do not sum to the denominator — every percentage on the \
         sheet is wrong"
    );
    assert_eq!(sheet.total_operations, 2);
    // ⛔ And kai, whose only work was undone, is not on the sheet claiming a share.
    assert!(share_of(&sheet, kai).is_none());
}

/// ⚠ **Deterministic order**, or a signed document reorders itself between two
/// runs over identical input.
#[test]
fn the_same_log_always_produces_the_same_sheet() {
    let ada = AuthorId::new();
    let kai = AuthorId::new();
    let log = vec![
        op(ada, 1, vec![placed_a_clip(TrackId::new())]),
        op(kai, 2, vec![placed_a_clip(TrackId::new())]),
        op(ada, 3, vec![placed_a_clip(TrackId::new())]),
    ];
    assert_eq!(derive(&log), derive(&log));
    // ▶ And most work first: ada has two, kai has one.
    assert_eq!(derive(&log).contributions[0].author, ada);
}

/// ⛔ **AN EMPTY LOG IS *NOBODY*, AND THAT IS NOW THE ONLY THING IT CAN MEAN.**
///
/// ⚠ There was a `derived` flag here separating *not yet* from *nobody*, and it
/// mattered while `split_sheet` answered a placeholder. ▶ Since the derivation
/// always runs there is no *not yet* case left, and a flag that cannot vary reads
/// as a live safeguard while protecting nothing — see the note in `lib.rs`.
#[test]
fn a_derived_sheet_over_an_empty_log_is_empty() {
    let sheet = derive(&[]);
    assert!(sheet.contributions.is_empty());
    assert_eq!(sheet.total_operations, 0);
}

/// ⚠ **A nudged note is not a written one.** ▶ `before: Absent` is the whole
/// distinction, and a derivation that counted every note edit would credit a
/// producer for moving somebody else's melody.
#[test]
fn editing_somebody_elses_note_does_not_credit_a_new_one() {
    let ada = AuthorId::new();
    let kai = AuthorId::new();
    let note = a_note(ada);
    let log = vec![op(
        kai,
        1,
        vec![Edit {
            target: Target::NoteField {
                source: MidiSourceId::new(),
                id: note.id,
                field: NoteField::Pitch,
            },
            before: Value::Int(60),
            after: Value::Int(62),
        }],
    )];

    let row = match share_of(&derive(&log), kai) {
        Some(row) => row.clone(),
        None => panic!("⛔ nobody on the sheet"),
    };
    assert_eq!(
        row.notes, 0,
        "⛔⛔ nudging somebody else's note was credited as writing one"
    );
    // ⚠ But the operation still counts: they did do something.
    assert_eq!(row.operations, 1);
}

/// ⛔⛔ **A PEER CANNOT DELETE SOMEBODY ELSE'S CREDIT WITH ONE JSON FIELD.**
///
/// ▶ `Operation::undoes` is a **wire field the sender chose**, and nothing
/// validates it — not `Sync::admit`, not `Project::check`. ⚠ Every operation a
/// room broadcasts carries its `id`, and so does a snapshot, so the ids are
/// there for the taking.
///
/// ⛔ So a peer sent operations with one trivial real edit and `undoes:
/// <victim's OpId>`, and each one **removed that work from the sheet on every
/// machine** — driving the victim's share to zero and their own to 100 %, in a
/// document people sign, with no strike and no error anywhere.
///
/// ⚠ `History::observe` was never exposed to this: it keys every stack by
/// `operation.author`, so a foreign `undoes` only ever pops the sender's own.
/// ▶ This is that invariant, asserted where the ledger can see it.
#[test]
fn one_author_cannot_undo_anothers_work_out_of_the_sheet() {
    let ada = AuthorId::new();
    let kai = AuthorId::new();

    let hers = op(ada, 1, (0..6).map(|_| wrote_a_note(ada)).collect());
    // ⛔ kai's operation claims to undo ada's.
    let mut theft = op(kai, 2, vec![placed_a_clip(TrackId::new())]);
    theft.undoes = Some(hers.id);
    let log = vec![hers, theft];

    let sheet = derive(&log);
    let row = match share_of(&sheet, ada) {
        Some(row) => row.clone(),
        None => panic!(
            "⛔⛔ A PEER ERASED ANOTHER AUTHOR FROM THE SPLIT SHEET with one JSON \
             field"
        ),
    };
    assert_eq!(
        row.notes, 6,
        "⛔⛔ ada's work was cancelled by somebody else's `undoes`"
    );
    // ⚠ And kai is credited for their own real edit — the forged `undoes` is
    // ignored, not treated as making kai's operation an undo of nothing.
    let theirs = match share_of(&sheet, kai) {
        Some(row) => row.clone(),
        None => panic!("⛔ kai's own work vanished too, which is the other extreme"),
    };
    assert_eq!(theirs.clips, 1);
    assert_eq!(sheet.total_operations, 2);
}

/// ⚠ **THE NEGATIVE CONTROL.** ▶ Without it, a rule that ignored *every* `undoes`
/// would pass the case above and re-credit all the work anybody ever took back —
/// which is the defect `work_that_was_undone_is_not_credited` exists to catch.
#[test]
fn an_author_undoing_their_own_work_still_takes_it_back() {
    let ada = AuthorId::new();
    let work = op(ada, 1, (0..6).map(|_| wrote_a_note(ada)).collect());
    let log = vec![work.clone(), undo(ada, 2, work.id)];

    assert!(
        share_of(&derive(&log), ada).is_none(),
        "⛔⛔ an author's own undo stopped working — every undo is now ignored"
    );
}

// ── Nobody's work — CRPA17 ──────────────────────────────────────────────────

/// ⛔⛔ **THE TEMPLATE IS NOBODY, AND NOBODY IS NOT ON THE SHEET.**
///
/// ▶ `Template::open` commits a new session's tracks, tempo, metre, settings
/// and master through `Project::commit_as(AuthorId::nil(), ..)` — *"authored by
/// nobody"*, so a fresh project does not offer to undo tracks nobody made. ⚠
/// The Split Sheet counted them anyway: a row for `00000000-…` holding the
/// scaffolding of every session, and — in a short session — the LARGEST share,
/// in a document people sign. ⛔ It also swelled `total_operations`, so every
/// real author's share was a fraction of work nobody did.
#[test]
fn template_scaffolding_authored_by_nobody_is_not_on_the_sheet() {
    let ada = AuthorId::new();
    let nobody = AuthorId::nil();
    let log = vec![
        op(nobody, 1, vec![placed_a_clip(TrackId::new())]),
        op(nobody, 2, vec![placed_a_clip(TrackId::new())]),
        op(nobody, 3, vec![placed_a_clip(TrackId::new())]),
        op(ada, 4, vec![wrote_a_note(ada)]),
    ];

    let sheet = derive(&log);
    assert!(
        share_of(&sheet, nobody).is_none(),
        "⛔⛔ the template's scaffolding is credited as somebody's work"
    );
    assert_eq!(
        sheet.total_operations, 1,
        "⛔⛔ nobody's operations swelled the denominator every share is a \
         fraction of"
    );
    let Some(row) = share_of(&sheet, ada) else {
        panic!("⛔ the real author vanished from the sheet");
    };
    assert_eq!(row.operations, 1);
}

/// ⛔⛔ **ONE DRAG IS ONE OPERATION ON THE SHEET, EVEN WHEN IT IS TWO ENTRIES
/// IN THE LOG** — S1, review of 2026-09-25.
///
/// ▶ A peer's fader drag keeps ONE id for every frame. A frame that arrives
/// after an edit of this producer's cannot merge into the entry before it, so
/// this machine's log holds the drag twice under the same id. ⚠ The sheet
/// counted log entries, so the same drag was two operations here and one on
/// the machine that made it — two machines signing different shares.
#[test]
fn a_repeated_operation_id_is_counted_once() {
    let ada = AuthorId::new();
    let kai = AuthorId::new();
    let track = TrackId::new();
    let fader = |to: f64| Edit {
        target: Target::TrackField {
            id: track,
            field: wavelyne_project::op::TrackField::GainDb,
        },
        before: Value::Real(0.0),
        after: Value::Real(to),
    };
    let first_frame = op(kai, 1, vec![fader(-3.0)]);
    let mut later_frame = first_frame.clone();
    later_frame.lamport = 3;
    later_frame.edits = vec![fader(-9.0)];
    let log = vec![
        first_frame,
        op(ada, 2, vec![wrote_a_note(ada)]),
        later_frame,
    ];

    let sheet = derive(&log);
    let Some(row) = share_of(&sheet, kai) else {
        panic!("⛔ the peer vanished from the sheet");
    };
    assert_eq!(
        row.operations, 1,
        "⛔⛔ one drag was credited as {} operations",
        row.operations
    );
    assert_eq!(
        sheet.total_operations, 2,
        "⛔ the repeated id swelled the denominator"
    );
}
