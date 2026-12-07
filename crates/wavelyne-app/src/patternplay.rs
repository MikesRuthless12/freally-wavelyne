//! ⛔⛔ **PATTERN MODE: HEAR THE OPEN PATTERN LOOP WITHOUT PLACING IT** —
//! TASK-387C, FL Studio's PAT/SONG switch (the follow-on the owner's TASK-387B
//! asks for, 2026-10-31).
//!
//! ▶ *"A Pattern / Song switch beside the transport. In Pattern mode, Play
//! loops the open pattern: every row's part on its own track's instrument and
//! chain, the mixer's faders, mutes and solos as in the song, at the project's
//! tempo. The arrangement isn't touched. … The engine plays the pattern's parts
//! through the tracks' own devices (the graph, never a second preview voice), so
//! what you hear is what Place pattern will play. Undo, rooms and export are
//! untouched: pattern mode is a way of listening, not an edit."*
//!
//! # ⛔ One scheduler, handed a different arrangement
//!
//! ⚠ **Nothing here plays a note.** Pattern mode is a [`Project`] built to be
//! listened to — `Project::listening_copy`: the song's tracks, and as clips the
//! pattern exactly as *Place pattern* would put it at bar 1
//! ([`crate::patternrack::placements`], through `place`'s own builders), with the
//! loop brace on over the pattern's length. The live worker (`main.rs`'s
//! `start_playback`), the transport's loop (`timing::timing_of`) and the
//! lookahead (`mixer::arrangement_index`) read [`Listening::heard`] where they
//! read the song — so the pattern goes through `Playback`, the note rings, the
//! tracks' channels, their instruments and chains, and the mixer as the song
//! does. ▶ A second preview voice would be a second answer to how a part sounds,
//! and it would be wrong the first time a chain, a kit's choke or a drum map
//! said otherwise.
//!
//! # ⛔ Never written into anything
//!
//! The copy has no log: undo, the journal, the room and the save never see it,
//! and an export renders the song (`bounce` is handed the session's project).
//! ⚠ **It is rebuilt after every edit** ([`Listening::refresh`], from
//! `reproject`, the one path from the model to the engine) — so a step toggled
//! while the pattern plays is heard on the next pass: the worker pushes notes a
//! beat ahead, and what it has not pushed yet it reads from the new copy.
//!
//! # ⚠ What pattern mode leaves out, and why
//!
//! - **Tracks not in the pattern are silent** — FL's behaviour: they have no
//!   clips in the copy. Their channels, sends and buses still run.
//! - **The song's automation does not play** (`Track::to_listen`): it belongs
//!   to the song's timeline, and a loop on its own is at no place on it. The
//!   faders stand where the mixer holds them.
//! - **The lookahead sees one pass**, not the loop's next: an `Wavelyne Smart Gate` or a
//!   `Wavelyne Range Avoid` near the pattern's end does not see its start coming round.
//! - **Recording is refused** while the switch says *Pattern* (`main.rs`): a
//!   take is an edit to the song, at a place on the song's timeline.

use serde::Serialize;
use ts_rs::TS;

use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::id::PatternId;
use wavelyne_project::pattern::Pattern;
use wavelyne_project::Project;

use crate::patternrack::{placements, shape_of};

/// ⛔ **What Play plays** — the switch's two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The arrangement — today's transport.
    #[default]
    Song,
    /// The open pattern, looping.
    Pattern,
}

impl Mode {
    /// The word the page sends and reads.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Song => "song",
            Self::Pattern => "pattern",
        }
    }

    /// ⚠ Anything but `pattern` is the song — the default, and what Play has
    /// always done.
    #[must_use]
    pub fn from_word(word: &str) -> Self {
        if word == "pattern" {
            Self::Pattern
        } else {
            Self::Song
        }
    }
}

/// ⛔ **What the switch says, as the page draws it** — `transport_listen`'s and
/// `transport_listening`'s answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ListeningState {
    /// `song` or `pattern`.
    pub mode: String,
    /// ⛔ **The pattern Play loops**, in pattern mode — the one the rack draws
    /// its playhead in. `None` in song mode, and in a project with no patterns.
    pub pattern: Option<String>,
    /// ⚠ Where the loop wraps, in ticks — the pattern's length. Zero in song
    /// mode.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// ⛔ **Where the switch just put the playhead**, in subticks — the
    /// pattern's start, or back where the song was — so the space bar's return
    /// point moves with it. ⚠ Only in `transport_listen`'s answer, and only
    /// when the playhead moved; `None` in every read.
    #[ts(type = "number | null")]
    pub moved_to: Option<u64>,
}

/// ⛔⛔ **THE SWITCH, AND THE COPY PATTERN MODE PLAYS.**
///
/// ⚠ **Held for the life of the app, never in the project** — *"the switch
/// remembered for the session"*: a window reloaded, a detached one opened, an
/// undo, a peer's edit or another project opened all find it where it was left,
/// and nothing about it is saved, sent or undone.
#[derive(Debug, Default)]
pub struct Listening {
    mode: Mode,
    /// ⚠ The pattern last asked for — kept through *Song*, so pressing
    /// *Pattern* again needs no pattern named.
    pattern: Option<PatternId>,
    /// ⛔ The copy Play plays in pattern mode — `None` in song mode.
    copy: Option<Heard>,
    /// ⚠ Where the song's playhead stood when pattern mode began, in subticks
    /// — where *Song* puts it back.
    song_at: u64,
    /// ⛔⛔ **THE CLIP LAUNCHER** — TASK-437S (`crate::launch`): in song mode,
    /// what Play plays is the song with every launched track's clips replaced.
    performance: crate::launch::Performance,
}

/// The copy, and what it is a copy of.
#[derive(Debug)]
struct Heard {
    project: Project,
    /// ⚠ The pattern it plays, after the fallback — see [`playing`].
    pattern: Option<PatternId>,
    /// The loop's end, in ticks.
    length_ticks: u64,
}

impl Listening {
    /// ⛔⛔ **Throws the switch** — and says where the playhead goes, in
    /// subticks, when it must move.
    ///
    /// - **Song → Pattern**: the song's playhead is remembered and the
    ///   playhead goes to the pattern's start — a playhead past the loop's end
    ///   would play straight on (the transport wraps only inside a loop).
    /// - **Pattern → Song**: back where the song was.
    /// - **Another pattern, in pattern mode**: the playhead stays where it is
    ///   when it is inside the new one — FL's seamless switch between patterns
    ///   of one length — and goes to its start when it is not.
    ///
    /// ⚠ `pattern` `None` keeps the one last asked for.
    pub fn set(
        &mut self,
        project: &Project,
        mode: Mode,
        pattern: Option<PatternId>,
        playhead: u64,
    ) -> Option<u64> {
        let was = self.mode;
        // ⚠ The pattern that was playing, before the switch — a new one is
        // judged against its own length.
        let before = self.copy.as_ref().and_then(|heard| heard.pattern);
        if pattern.is_some() {
            self.pattern = pattern;
        }
        self.mode = mode;
        self.rebuild(project);
        match (was, mode) {
            (Mode::Song, Mode::Pattern) => {
                self.song_at = playhead;
                Some(0)
            }
            (Mode::Pattern, Mode::Song) => Some(self.song_at),
            (Mode::Pattern, Mode::Pattern) => {
                let now = self.copy.as_ref().and_then(|heard| heard.pattern);
                let outside = self
                    .copy
                    .as_ref()
                    .is_some_and(|heard| playhead >= subticks_of(heard.length_ticks));
                (now != before && outside).then_some(0)
            }
            (Mode::Song, Mode::Song) => None,
        }
    }

    /// ⛔ **Rebuilds the copy from the project as it now is** — after every
    /// edit, from `reproject`. ⚠ Nothing in song mode.
    ///
    /// ⚠ **Rebuilt whole, every time**, rather than diffed against the last:
    /// it is every one of the song's tracks — their chains without any
    /// device's own data, and without their lanes or comps (R5A-5) — and the
    /// pattern's few parts: the size of the song's mixer and of the pattern,
    /// never of its arrangement, which is the bulk of a song. A diff that
    /// missed one kind of change (a relinked sample, a kit's map) would be a
    /// pattern playing what the project no longer says.
    ///
    /// ⛔⛔ **R5B-1 — AND IT SAYS WHERE THE PLAYHEAD GOES, IN SUBTICKS, WHEN
    /// THE LOOP NOW ENDS BEHIND IT**, as [`Self::set`] does. ▶ A commit can
    /// shorten the loop under a rolling playhead — the pattern set from two
    /// bars to one with the playhead in bar 2, an undo of a lengthen, the
    /// playing pattern deleted (the copy falls back to a shorter first one), a
    /// project opened in pattern mode — and the transport wraps only a
    /// playhead INSIDE its loop: it ran on into silence until Stop, and the
    /// notes it held were never released. ⚠ Wrapped by the new length, as
    /// [`Self::locate`] wraps, so the beat carries on where it was in the bar;
    /// `None` while the playhead is inside, and in song mode. `playhead` is
    /// where the transport is headed (`Controls::heading`), so a locate the
    /// switch has just asked for is not undone.
    #[must_use = "a playhead past the loop's end never wraps: locate it"]
    pub fn refresh(&mut self, project: &Project, playhead: u64) -> Option<u64> {
        // ⛔ TASK-437S: the launcher's copy, from the project as it now is.
        self.performance.prune(playhead / SUBTICKS_PER_TICK);
        self.performance.rebuild(project);
        self.rebuild(project);
        let length = subticks_of(self.copy.as_ref()?.length_ticks);
        (playhead >= length).then_some(playhead % length)
    }

    /// The copy, rebuilt — [`Self::refresh`]'s and [`Self::set`]'s.
    fn rebuild(&mut self, project: &Project) {
        self.copy = match self.mode {
            Mode::Song => None,
            Mode::Pattern => {
                let found = playing(project, self.pattern);
                let length_ticks = found.map_or_else(
                    || shape_of(project, &Pattern::new(String::new())).length_ticks,
                    |pattern| shape_of(project, pattern).length_ticks,
                );
                let clips = found.map_or_else(Vec::new, |pattern| placements(project, pattern, 0));
                Some(Heard {
                    project: project.listening_copy(clips, length_ticks),
                    pattern: found.map(|pattern| pattern.id),
                    length_ticks,
                })
            }
        };
    }

    /// ⛔⛔ **WHAT PLAY PLAYS**: the copy in pattern mode; in song mode the
    /// launcher's performance while a clip is launched (TASK-437S), the song
    /// otherwise.
    #[must_use]
    pub fn heard<'a>(&'a self, song: &'a Project) -> &'a Project {
        self.copy
            .as_ref()
            .map_or_else(|| self.performance.heard(song), |heard| &heard.project)
    }

    /// ⛔ **The clip launcher** — TASK-437S.
    #[must_use]
    pub const fn performance(&self) -> &crate::launch::Performance {
        &self.performance
    }

    /// ⛔ **The clip launcher, to launch on** — TASK-437S. ⚠ The caller
    /// rebuilds it ([`crate::launch::Performance::rebuild`]) under the same
    /// lock.
    pub fn performance_mut(&mut self) -> &mut crate::launch::Performance {
        &mut self.performance
    }

    /// Which side the switch is on.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// ⛔ **A locate, in pattern mode, lands inside the pattern** — wrapped by
    /// its length, so a click on the ruler past the pattern's end, or the
    /// space bar's return to where a song pass began, plays the pattern rather
    /// than silence that never wraps. ⚠ Unchanged in song mode.
    #[must_use]
    pub fn locate(&self, subticks: u64) -> u64 {
        self.copy
            .as_ref()
            .map_or(subticks, |heard| subticks % subticks_of(heard.length_ticks))
    }

    /// What the page draws.
    #[must_use]
    pub fn state(&self) -> ListeningState {
        ListeningState {
            mode: self.mode.word().to_owned(),
            pattern: self
                .copy
                .as_ref()
                .and_then(|heard| heard.pattern)
                .map(|id| id.to_string()),
            length_ticks: self.copy.as_ref().map_or(0, |heard| heard.length_ticks),
            moved_to: None,
        }
    }
}

/// ⚠ **The pattern a copy plays**: the one asked for while it exists, else the
/// project's first — the one the rack opens when its own is gone — else none,
/// and then a bar of silence loops, as FL's pattern mode with no pattern plays.
fn playing(project: &Project, pattern: Option<PatternId>) -> Option<&Pattern> {
    pattern
        .and_then(|id| project.pattern(id))
        .or_else(|| project.patterns().first())
}

/// ⚠ A loop's length in subticks — the transport's unit. At least one.
fn subticks_of(ticks: u64) -> u64 {
    ticks.saturating_mul(SUBTICKS_PER_TICK).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::NewNote;
    use crate::patternrack::{gesture, PatternRackEdit};
    use wavelyne_project::history::History;
    use wavelyne_project::op::Operation;
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AuthorId, TrackId};

    const BAR: u64 = 3_840;

    /// Commits a rack gesture, or says why not.
    fn rack(project: &mut Project, edit: &PatternRackEdit, at: i64) -> Operation {
        let made = gesture(project, AuthorId::nil(), edit).expect("the rack takes it");
        project.commit(made, at).expect("commits").expect("applies")
    }

    /// A song of two MIDI tracks, `Keys` in a one-bar pattern with a C on the
    /// downbeat, `Bass` in none; answers the project, the pattern and both.
    fn a_song() -> (Project, PatternId, TrackId, TrackId) {
        let mut project = Project::new(AuthorId::nil(), "Song", 0);
        let keys = Track::new(TrackKind::Midi, "Keys");
        let bass = Track::new(TrackKind::Midi, "Bass");
        let (k, b) = (keys.id, bass.id);
        project
            .commit(ops::add_track(keys), 1)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::add_track(bass), 2)
            .expect("commits")
            .expect("applies");
        rack(
            &mut project,
            &PatternRackEdit::AddPattern {
                name: "Verse".to_owned(),
                like: None,
            },
            3,
        );
        let verse = project.patterns()[0].id;
        // ⚠ A new pattern with nothing open takes every MIDI track: keep Keys.
        rack(
            &mut project,
            &PatternRackEdit::RemoveRow {
                pattern: verse.to_string(),
                track: b.to_string(),
            },
            4,
        );
        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: k.to_string(),
                add: vec![NewNote {
                    start_tick: 0,
                    length_ticks: 240,
                    pitch: 60,
                    velocity: 100,
                }],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            5,
        );
        (project, verse, k, b)
    }

    /// ⛔⛔ **THE SWITCH IS REMEMBERED FOR THE SESSION** — TASK-387C's Verify.
    ///
    /// ▶ Edits, an undo and another project opened all leave it where it was;
    /// only the switch moves it.
    #[test]
    fn the_switch_is_remembered_through_edits_undo_and_another_project() {
        let (mut project, verse, keys, _) = a_song();
        let mut listening = Listening::default();
        assert_eq!(listening.mode(), Mode::Song, "it opens on the song");
        let _ = listening.set(&project, Mode::Pattern, Some(verse), 0);

        // An edit, then its undo: still pattern mode, still this pattern.
        let edit = rack(
            &mut project,
            &PatternRackEdit::SetRowNote {
                pattern: verse.to_string(),
                track: keys.to_string(),
                note: 62,
            },
            10,
        );
        let _ = listening.refresh(&project, 0);
        let mut history = History::from_log(project.log().operations());
        history.observe(&edit);
        history
            .undo(&mut project, edit.author, 11)
            .expect("the undo is taken")
            .expect("there was something to undo");
        let _ = listening.refresh(&project, 0);
        let state = listening.state();
        assert_eq!(state.mode, "pattern");
        assert_eq!(state.pattern, Some(verse.to_string()));
        assert_eq!(state.length_ticks, BAR, "a one-bar pattern loops a bar");

        // ⚠ Another project: the switch stays on Pattern, and plays that
        // project's first pattern (none here: a bar of silence).
        let other = Project::new(AuthorId::nil(), "Other", 20);
        let _ = listening.refresh(&other, 0);
        let state = listening.state();
        assert_eq!(
            state.mode, "pattern",
            "⛔ opening a project threw the switch"
        );
        assert_eq!(state.pattern, None);
        assert_eq!(listening.heard(&other).clip_count(), 0);
        assert!(listening.heard(&other).loop_span().enabled);

        // Only the switch moves it.
        let _ = listening.set(&other, Mode::Song, None, 0);
        assert_eq!(listening.state().mode, "song");
    }

    /// ⛔ **Song → Pattern → Song puts the playhead back where the song was**,
    /// and a locate in pattern mode lands inside the pattern.
    #[test]
    fn the_playhead_goes_to_the_pattern_and_back_to_the_song() {
        let (project, verse, _, _) = a_song();
        let mut listening = Listening::default();
        let song_at = 7 * BAR * SUBTICKS_PER_TICK;
        assert_eq!(
            listening.set(&project, Mode::Pattern, Some(verse), song_at),
            Some(0),
            "pattern mode starts at the pattern's start"
        );
        assert_eq!(
            listening.locate(BAR * SUBTICKS_PER_TICK + 480 * SUBTICKS_PER_TICK),
            480 * SUBTICKS_PER_TICK,
            "⛔ a locate past the pattern's end plays straight on, never wraps"
        );
        assert_eq!(
            listening.set(&project, Mode::Song, None, 960 * SUBTICKS_PER_TICK),
            Some(song_at),
            "the song's playhead comes back"
        );
        assert_eq!(
            listening.locate(song_at),
            song_at,
            "song mode locates as it did"
        );
    }

    /// ⛔⛔ **R5B-1 — A LOOP SHORTENED UNDER THE PLAYHEAD BRINGS IT BACK
    /// INSIDE**, on the same beat of the bar; one still inside stays put, and
    /// song mode never moves it.
    #[test]
    fn a_loop_shortened_under_the_playhead_brings_it_back_inside() {
        let (mut project, verse, _, _) = a_song();
        let mut listening = Listening::default();
        let _ = listening.set(&project, Mode::Pattern, Some(verse), 0);
        let _ = rack(
            &mut project,
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 2,
                grid: 16,
            },
            10,
        );
        let in_bar_two = (BAR + 960) * SUBTICKS_PER_TICK;
        assert_eq!(
            listening.refresh(&project, in_bar_two),
            None,
            "inside the two-bar loop, the playhead stays"
        );
        let _ = rack(
            &mut project,
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 1,
                grid: 16,
            },
            11,
        );
        assert_eq!(
            listening.refresh(&project, in_bar_two),
            Some(960 * SUBTICKS_PER_TICK),
            "⛔⛔ the loop shrank to a bar behind a playhead in bar 2, and it was left \
             there to run on into silence"
        );
        let _ = listening.set(&project, Mode::Song, None, in_bar_two);
        assert_eq!(listening.refresh(&project, in_bar_two), None);
    }

    /// ⛔⛔ **THE ARRANGEMENT IS NOT TOUCHED, AND IS NOT HEARD** — the copy holds
    /// the pattern at bar 1 and nothing of the song's own clips.
    #[test]
    fn the_copy_plays_the_pattern_and_leaves_the_song_alone() {
        let (mut project, verse, keys, bass) = a_song();
        // The song's own material: a part on Bass, and Keys at bar 3.
        let part = wavelyne_project::source::MidiSource::empty("Song part", BAR);
        let source = part.id;
        project
            .commit(ops::add_midi_source(part), 30)
            .expect("commits")
            .expect("applies");
        for (track, at) in [(bass, 0), (keys, 2 * BAR)] {
            project
                .commit(ops::place_pattern(track, source, at, BAR, "Song part"), 31)
                .expect("commits")
                .expect("applies");
        }
        let before = project.clone();

        let mut listening = Listening::default();
        let _ = listening.set(&project, Mode::Pattern, Some(verse), 0);
        let heard = listening.heard(&project);
        assert_eq!(project, before, "⛔ pattern mode wrote into the song");
        assert_eq!(
            heard.clips_on(bass).len(),
            0,
            "a track not in the pattern is silent"
        );
        let on_keys = heard.clips_on(keys);
        assert_eq!(
            on_keys.len(),
            1,
            "the row's part, and none of the song's clips"
        );
        assert_eq!(on_keys[0].start_tick, 0);
        assert_eq!(on_keys[0].length_ticks, BAR);
        assert_eq!(
            on_keys[0].content.midi_source(),
            project.pattern(verse).and_then(|found| found.rows[0].part),
            "a reference to the row's part, as Place pattern makes"
        );
        let span = heard.loop_span();
        assert!(span.enabled && span.start == 0 && span.end == BAR);
        assert_eq!(
            crate::timing::timing_of(heard).loop_region.map(|region| (
                region.start,
                region.end,
                region.enabled
            )),
            Some((0, BAR, true)),
            "the transport loops the pattern"
        );
        assert_eq!(
            heard.tracks().len(),
            project.tracks().len(),
            "every track keeps its stream"
        );
    }
}
