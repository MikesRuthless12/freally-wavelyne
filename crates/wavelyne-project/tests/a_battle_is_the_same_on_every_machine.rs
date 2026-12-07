//! ⛔⛔ **A KUMITE BATTLE IS THE SAME BATTLE ON EVERY MACHINE IN THE ROOM** —
//! CRB5, RC review of 2026-09-24.
//!
//! ▶ A battle lived in `kumite::Battle`, a table on the ONE machine that pressed
//! Start. ⚠ Everywhere else there was no battle at all: a clip a peer dropped
//! into somebody else's bars was refused on the host and LANDED on every other
//! machine, so the room disagreed about the arrangement for good — and each
//! page that drew turns built its own order from its own roster.
//!
//! ⛔ **The fix:** a battle is project state — `kumite::Arena`, written through
//! `Target::Battle` by `ops::open_battle` — so it reaches every machine the way a
//! fader move does, the turn order is the one the operation carries, and
//! `Sync::admit` reads it on every machine alike.
//!
//! ⛔ **S1, review of 2026-09-25:** anybody may close a running battle (closing
//! only removes a restriction), two opens at once resolve by stamp like any
//! other write, the arena gates only what was written after it opened, and a
//! battle is never saved in the file.

use wavelyne_project::id::{AuthorId, MidiSourceId, TrackId};
use wavelyne_project::kumite::{Arena, Battle};
use wavelyne_project::op::Operation;
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::{ApplyError, Project};
use wavelyne_project::source::MidiSource;
use wavelyne_project::sync::{Permissions, Sync, SyncError, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::Track;
use wavelyne_project::{ops, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// One bar of 4/4.
const BAR: u64 = 3840;

/// One machine in the room: its project, its last-writer-wins table, and who
/// is sitting at it.
struct Machine {
    project: Project,
    sync: Sync,
    me: AuthorId,
    channel: PeerId,
}

impl Machine {
    fn from(base: &Project, channel: &str) -> Self {
        let me = AuthorId::new();
        let mut project = base.clone();
        project.reauthor(me);
        let mut sync = Sync::new();
        for operation in project.log().operations() {
            sync.wrote(operation);
        }
        Self {
            project,
            sync,
            me,
            channel: PeerId::new(channel),
        }
    }

    fn commit(&mut self, gesture: ops::Gesture) -> Operation {
        let operation = match self.project.commit(gesture, 1) {
            Ok(Some(operation)) => operation,
            other => panic!("the local gesture did not land: {other:?}"),
        };
        self.sync.wrote(&operation);
        operation
    }

    /// ⛔ A peer's operation, exactly as `Session::admit` handles it — and with
    /// NO local `Battle`: this machine never pressed Start.
    fn receive(&mut self, operation: &Operation, from: &PeerId) -> Result<(), String> {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        let grants = Grants::default();
        let nobody_pressed_start_here = Battle::default();
        let clock = self.project.log().lamport();
        let verdict = self
            .sync
            .admit(
                &raw,
                from,
                self.me,
                clock,
                Permissions {
                    grants: &grants,
                    tracks: &self.project,
                    battle: &nobody_pressed_start_here,
                    clips: &self.project,
                },
            )
            .map_err(|error: SyncError| format!("refused: {error:?}"))?;
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            self.project
                .accept(&operation)
                .map_err(|error: ApplyError| format!("would not apply: {error:?}"))?;
        }
        Ok(())
    }
}

struct Room {
    ada: Machine,
    kai: Machine,
    zed: Machine,
    track: TrackId,
    notes: MidiSourceId,
}

/// Three machines on one project; Ada will host.
fn a_room() -> Room {
    let mut base = Project::new(AuthorId::new(), "Kumite", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    let notes = MidiSource::empty("Riff", BAR);
    let notes_id = notes.id;
    for gesture in [ops::add_track(track), ops::add_midi_source(notes)] {
        match base.commit(gesture, 0) {
            Ok(Some(_)) => {}
            other => panic!("the base did not build: {other:?}"),
        }
    }
    Room {
        ada: Machine::from(&base, "aaaaaaaaaaaaaaaa"),
        kai: Machine::from(&base, "bbbbbbbbbbbbbbbb"),
        zed: Machine::from(&base, "cccccccccccccccc"),
        track: track_id,
        notes: notes_id,
    }
}

/// Ada, then Kai, one bar each, twice round.
fn arena(room: &Room) -> Arena {
    Arena {
        host: room.ada.me,
        order: vec![room.ada.me, room.kai.me],
        origin: 0,
        ticks_per_turn: BAR,
        rounds: 2,
    }
}

/// Opens the battle on Ada's machine and delivers it to the other two.
fn opened(room: &mut Room) {
    let gesture = ops::open_battle(arena(room));
    let open = room.ada.commit(gesture);
    let from_ada = room.ada.channel.clone();
    for machine in [&mut room.kai, &mut room.zed] {
        if let Err(why) = machine.receive(&open, &from_ada) {
            panic!("the battle itself did not reach a peer: {why}");
        }
    }
}

/// ⛔⛔ **THE BATTLE, AND ITS TURN ORDER, ARE THE SAME ON EVERY MACHINE.**
#[test]
fn every_machine_holds_the_battle_the_host_opened() {
    let mut room = a_room();
    opened(&mut room);
    let expected = arena(&room);
    for machine in [&room.ada, &room.kai, &room.zed] {
        assert_eq!(
            machine.project.battle(),
            Some(&expected),
            "⛔⛔ a machine in the room does not hold the battle the host opened"
        );
    }
}

/// ⛔⛔ **A CLIP IN SOMEBODY ELSE'S BARS IS REFUSED ON A MACHINE THAT NEVER
/// PRESSED START.**
#[test]
fn a_clip_in_somebody_elses_bars_is_refused_everywhere() {
    let mut room = a_room();
    opened(&mut room);

    // ⚠ Kai drops a clip into bar 1, which is Ada's.
    let gesture = ops::place_pattern(room.track, room.notes, 0, BAR, "Steal");
    let stolen = room.kai.commit(gesture);
    let from_kai = room.kai.channel.clone();
    let verdict = room.zed.receive(&stolen, &from_kai);
    assert!(
        verdict
            .as_ref()
            .is_err_and(|why| why.contains("NotYourBars")),
        "⛔⛔ Zed never pressed Start and let Kai's clip land in Ada's bars: \
         {verdict:?}"
    );
    assert_eq!(room.zed.project.clip_count(), 0);

    // ⚠ THE NEGATIVE CONTROL: Kai's own bars, bar 2, land.
    let gesture = ops::place_pattern(room.track, room.notes, BAR, BAR, "Mine");
    let mine = room.kai.commit(gesture);
    if let Err(why) = room.zed.receive(&mine, &from_kai) {
        panic!("⛔ a clip in Kai's own bars was refused: {why}");
    }
    assert_eq!(room.zed.project.clip_count(), 1);
}

/// ⛔⛔ **ANYBODY MAY CLOSE A RUNNING BATTLE, AND THE CLOSE REACHES EVERY
/// MACHINE** — S1, review of 2026-09-25 (item 3).
///
/// ▶ **This test used to assert the opposite, and that was the defect.** Only
/// the host could close, and only an explicit Leave closed it — not quitting,
/// not a crash. ⚠ A host who closed the window left every later room on that
/// project refusing everybody else's clips in those bars, and nobody left in
/// the room could end it or start another. ⛔ Closing only REMOVES a
/// restriction, so it needs no permission: anybody may.
#[test]
fn anybody_may_close_a_running_battle_and_every_machine_agrees() {
    let mut room = a_room();
    opened(&mut room);

    let closed = match room.kai.project.commit(ops::close_battle(), 2) {
        Ok(Some(operation)) => operation,
        other => {
            panic!("⛔⛔ a producer who is not the host could not close the battle: {other:?}")
        }
    };
    room.kai.sync.wrote(&closed);
    let from_kai = room.kai.channel.clone();
    for machine in [&mut room.ada, &mut room.zed] {
        if let Err(why) = machine.receive(&closed, &from_kai) {
            panic!("⛔ the close did not reach a peer: {why}");
        }
    }
    for machine in [&room.ada, &room.kai, &room.zed] {
        assert_eq!(
            machine.project.battle(),
            None,
            "⛔ a machine is still in the battle"
        );
    }
}

/// ⛔⛔ **TWO PRODUCERS PRESSING START AT ONCE END IN ONE BATTLE, THE SAME ON
/// EVERY MACHINE** — S1, review of 2026-09-25 (item 4).
///
/// ▶ Each machine refused the OTHER'S open as *"not the host"* — so Ada's
/// machine ran Ada's arena and Kai's ran Kai's, for good. ⛔ Two opens are two
/// writes to one target, and last-writer-wins decides them like any other.
#[test]
fn two_battles_opened_at_once_resolve_to_one_on_every_machine() {
    for kai_is_newer in [false, true] {
        let mut room = a_room();
        let ada_arena = arena(&room);
        let kai_arena = Arena {
            host: room.kai.me,
            order: vec![room.kai.me, room.ada.me],
            origin: 8 * BAR,
            ticks_per_turn: BAR,
            rounds: 1,
        };
        let (first, second) = if kai_is_newer {
            (&mut room.ada, &mut room.kai)
        } else {
            (&mut room.kai, &mut room.ada)
        };
        let early = first.commit(ops::open_battle(if kai_is_newer {
            ada_arena.clone()
        } else {
            kai_arena.clone()
        }));
        // ⚠ The other machine's clock is further on; neither has seen the
        // other's open.
        second.project.observe(early.lamport + 5);
        let late = second.commit(ops::open_battle(if kai_is_newer {
            kai_arena.clone()
        } else {
            ada_arena.clone()
        }));
        let (from_first, from_second) = (first.channel.clone(), second.channel.clone());
        if let Err(why) = first.receive(&late, &from_second) {
            panic!("⛔⛔ the newer battle was refused where the older one ran: {why}");
        }
        let _ = second.receive(&early, &from_first);
        // ⚠ And a machine that opened nothing, hearing them the other way round.
        let _ = room.zed.receive(&late, &from_second);
        let _ = room.zed.receive(&early, &from_first);

        let winner = if kai_is_newer { &kai_arena } else { &ada_arena };
        for machine in [&room.ada, &room.kai, &room.zed] {
            assert_eq!(
                machine.project.battle(),
                Some(winner),
                "⛔⛔ the room disagrees about which battle is running"
            );
        }
    }
}

/// ⛔⛔ **A CLIP PLACED BEFORE THE BATTLE OPENED LANDS ON EVERY MACHINE** — S1,
/// review of 2026-09-25 (item 4).
///
/// ▶ The arena was applied to every operation that arrived after it, so a clip
/// Kai placed a moment BEFORE Ada pressed Start was refused on every machine
/// the arena had already reached — and kept on Kai's, and on any machine it
/// reached first. ⛔ The battle gates what was written after it opened.
#[test]
fn a_clip_placed_before_the_battle_opened_lands_everywhere() {
    let mut room = a_room();
    // ⚠ Kai drops a clip into what will be Ada's bar, before Start.
    let gesture = ops::place_pattern(room.track, room.notes, 0, BAR, "Early");
    let early = room.kai.commit(gesture);
    // ⚠ Ada's Start is stamped after it, but has not seen it.
    room.ada.project.observe(early.lamport + 5);
    let open = room.ada.commit(ops::open_battle(arena(&room)));
    let (from_ada, from_kai) = (room.ada.channel.clone(), room.kai.channel.clone());

    if let Err(why) = room.ada.receive(&early, &from_kai) {
        panic!("⛔⛔ a clip placed before the battle opened was refused: {why}");
    }
    let _ = room.kai.receive(&open, &from_ada);
    let _ = room.zed.receive(&open, &from_ada);
    let _ = room.zed.receive(&early, &from_kai);
    for machine in [&room.ada, &room.kai, &room.zed] {
        assert_eq!(
            machine.project.clip_count(),
            1,
            "⛔⛔ the room disagrees about a clip placed before the battle"
        );
        assert!(machine.project.battle().is_some());
    }
}

/// ⛔⛔ **A BATTLE IS NOT SAVED IN THE FILE** — S1, review of 2026-09-25
/// (item 3).
///
/// ▶ It was, and `repaired()` kept a valid one — so a project saved mid-battle
/// reopened into it, and every later room on that project refused the other
/// producers' clips in those bars. ⛔ A battle belongs to a room; a room does
/// not survive in a file. ⚠ A joiner's SNAPSHOT still carries it: somebody
/// joining mid-battle must hold the battle the room holds.
#[test]
fn a_battle_is_not_saved_in_the_file_but_travels_in_a_snapshot() {
    let mut room = a_room();
    opened(&mut room);
    assert!(room.ada.project.battle().is_some());

    let bytes = wavelyne_project::file::to_bytes(&room.ada.project, &serde_json::Map::new());
    let Ok(opened) = wavelyne_project::file::from_bytes(&bytes) else {
        panic!("the project did not reopen");
    };
    assert_eq!(
        opened.project.battle(),
        None,
        "⛔⛔ a project reopened into a battle nobody is running"
    );

    let snapshot = wavelyne_project::file::manifest::write_shared(&room.ada.project);
    let Ok(joined) = wavelyne_project::file::manifest::read(&snapshot) else {
        panic!("the snapshot did not read");
    };
    assert_eq!(
        joined.project.battle(),
        Some(&arena(&room)),
        "⛔ a producer joining mid-battle does not hold the room's battle"
    );
}

/// ⛔ **A battle opened "as" somebody else is refused** — the arena names its
/// own writer as host, or it does not land.
#[test]
fn nobody_opens_a_battle_in_somebody_elses_name() {
    let mut room = a_room();
    let forged = arena(&room);
    assert_eq!(forged.host, room.ada.me);
    assert!(
        room.kai
            .project
            .commit(ops::open_battle(forged), 2)
            .is_err(),
        "⛔ Kai opened a battle naming Ada as its host"
    );
}
