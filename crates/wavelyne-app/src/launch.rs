//! ⛔⛔ **THE CLIP LAUNCHER: CLIPS LAUNCHED ON THE BEAT, SCENES IN ROWS** —
//! TASK-437S (FL Studio's performance mode and a session view, by function;
//! the owner, 2026-11-04: *build them all now*).
//!
//! A track can be told to play one clip, looping, from the next bar line (or
//! beat, or at once) — instead of its arrangement; one playing clip per track.
//! A **scene** is a row: a clip per track, launched together on one boundary
//! (a track with no clip in the row stops). Any track can stop, every track can
//! stop at once, and *Back to the arrangement* hands every track back to its
//! timeline.
//!
//! # ⛔ A launch is a performance, not an operation
//!
//! TASK-177 left the question open; the answer is no. A launch is never in the
//! log, the undo history, the room or the save — the log would fill with a
//! performance. **What IS project state is the scenes** (`Project::scenes`,
//! [`ProjectField::Scenes`]): which clip sits in which slot, and what a scene
//! does after its bars, saved and undone like any other edit
//! ([`scene_gesture`]).
//!
//! # ⛔ One scheduler, handed a different arrangement — pattern mode's way
//!
//! Nothing here plays a sample or a note. A [`Performance`] is the song with
//! every launched track's clips replaced (`Project::performance_copy`): the
//! launched clip copied end to end from its boundary, the arrangement's own
//! clips cut at it. The live worker, the note planner, the automation pass, the
//! transport's loop and the lookahead read it where they read the song
//! (`patternplay::Listening::heard`) — so a launched clip is heard through its
//! track's instrument and chain exactly as the arrangement would play it, and
//! the audio thread is handed nothing new: no allocation, lock or wait was
//! added to it.
//!
//! # ⚠ Why a launch lands a beat ahead while the transport rolls
//!
//! The worker pushes notes one beat ahead of the playhead (`main.rs`'s
//! `plan_pass`), so a boundary inside that beat would find the old clip's notes
//! already pushed. ⛔ So a boundary is the first grid line at least a beat past
//! the playhead ([`boundary`]): a launch pressed in a bar's last beat takes the
//! bar after. The audio streams of a launched track are re-read from the
//! playhead (`Playback::refresh`), so its buffered audio cannot play past the
//! boundary either. Stopped, a launch lands on the grid line at or after the
//! playhead.
//!
//! # ⛔ A comped clip plays its comp (TASK-437S, the second round)
//!
//! An audio clip whose span the track's comp chooses over is launched as the
//! timeline plays that span: every take lane's clip inside it and the comp's
//! choices between them ride along with each copy ([`comped`]), and the
//! launched track's own comp is cut where it is launched. ⚠ A clip whose span
//! the comp says nothing about plays alone, as it is — the take in the slot.
//!
//! # ⛔ Follow actions (TASK-437S, the second round)
//!
//! A scene can say what happens once it has played 1 to 64 bars: nothing, the
//! next scene, the previous one, the first, any other (drawn from a seeded
//! generator, so a test is deterministic), or every track stops — taken on the
//! launch grid (`Quantize`) at or after those bars. ⚠ Laid by the playback
//! worker a beat before it is needed ([`Performance::advance`]), one step at a
//! time, as a launch is: never a chain laid out to the end of the song.
//! Launching a scene starts its follow; *Stop every track* and *Back to the
//! arrangement* end it; a single clip launched or stopped leaves it running.
//!
//! # ⛔ Recording the performance (TASK-437S, the second round)
//!
//! With *Record the performance* on, every launch, stop and scene launch while
//! the transport rolls is noted with its boundary tick ([`Take`]); at Stop, or
//! when the toggle goes off, what the launcher laid over the ticks the playhead
//! crossed is written onto the **current arrangement** ([`take_gesture`]) — the
//! very clips the copy played, at the very ticks: linked to their patterns and
//! samples, the last copy trimmed where its segment was cut short, a comped
//! clip's take lanes and choices with it — as **ONE operation, one undo**.
//! ⛔ **What was there is replaced, as a take replaces** (`ops::record_over`'s
//! rule): every clip on a recorded track inside a launched or stopped span is
//! trimmed, split, or — covered whole — removed; its material is untouched and
//! the one undo puts it back. ⚠ A locked track is left as it was, and said.
//! ⚠ A stop lands the take and hands every track back to its arrangement,
//! which now holds it — Play again plays what was recorded.
//!
//! # ⚠ What it leaves out, said rather than implied
//!
//! - **Timeline-anchored.** A launch is placed at a tick: locate back before
//!   it and the track plays its arrangement until it is reached again; with the
//!   loop brace on, the launcher plays inside the loop as the timeline does.
//! - **Export renders the song** (the current arrangement), never a
//!   performance — as pattern mode's copy is never exported. Record the
//!   performance first.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::arrangements;
use wavelyne_project::clip::{Clip, ClipContent, Fade};
use wavelyne_project::op::{Edit, OpKind, ProjectField, Target, TrackField, Value};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::{FollowAction, Scene, MAX_FOLLOW_BARS, MIN_FOLLOW_BARS};
use wavelyne_project::takes::{self, CompRegion};
use wavelyne_project::timeline::{signature_at, ticks_per_bar};
use wavelyne_project::{ClipId, Project, TrackId, TrackKind};

/// ⛔ **The most copies one launch lays end to end.** A one-beat clip is 1 024
/// bars of 4/4 — far past any set — and a hostile one-tick clip cannot become a
/// million.
pub const MAX_COPIES: usize = 4_096;

/// ⛔ **The most clips one launched span lays** — a comped clip lays every
/// take lane's clip inside its span with each copy, so its copies are
/// [`MAX_COPIES`] or this many clips, whichever comes first.
pub const MAX_PIECES: usize = 16_384;

/// ⛔ **The most follow actions one pass of the worker lays** — a bound, so a
/// stalled worker coming back to a set of one-bar follows cannot spin.
const MAX_FOLLOWS_PER_PASS: usize = 16;

/// ⛔ **Where a launch lands.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quantize {
    /// The next bar line — the default, as every launcher's is.
    #[default]
    Bar,
    /// The next beat.
    Beat,
    /// At once (a beat ahead while rolling — see the module note).
    Off,
}

impl Quantize {
    /// The word the page sends and reads.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Beat => "beat",
            Self::Off => "off",
        }
    }

    /// ⚠ Anything unknown is a bar.
    #[must_use]
    pub fn from_word(word: &str) -> Self {
        match word {
            "beat" => Self::Beat,
            "off" => Self::Off,
            _ => Self::Bar,
        }
    }
}

/// ⛔⛔ **THE TICK A LAUNCH LANDS ON** — the first `quantize` grid line at or
/// after `tick + lead`, the bars as the ruler draws them
/// (`smf_import::bar_line_at_or_after`), the beats inside them.
///
/// `lead` is a beat while the transport rolls (see the module note), nothing
/// while it is stopped.
#[must_use]
pub fn boundary(project: &Project, tick: u64, quantize: Quantize, lead: u64) -> u64 {
    let earliest = tick.saturating_add(lead);
    let ppq = project.ppq();
    let metres = project.time_sig_map();
    let next_bar = crate::smf_import::bar_line_at_or_after(earliest, ppq, metres);
    match quantize {
        Quantize::Off => earliest,
        Quantize::Bar => next_bar,
        Quantize::Beat => {
            let signature = signature_at(earliest, metres);
            let per_bar = ticks_per_bar(signature, ppq);
            let per_beat = (per_bar / u64::from(signature.numerator.max(1))).max(1);
            let bar_start = if next_bar == earliest {
                earliest
            } else {
                next_bar.saturating_sub(per_bar)
            };
            let beats = earliest.saturating_sub(bar_start).div_ceil(per_beat);
            bar_start
                .saturating_add(beats.saturating_mul(per_beat))
                .min(next_bar)
        }
    }
}

/// ⛔ **`bars` bars after `from`**, each as long as the ruler's bar it starts
/// in.
fn bars_after(project: &Project, from: u64, bars: u32) -> u64 {
    let ppq = project.ppq();
    let metres = project.time_sig_map();
    let mut at = from;
    for _ in 0..bars {
        at = at.saturating_add(ticks_per_bar(signature_at(at, metres), ppq).max(1));
    }
    at
}

/// ⛔⛔ **WHEN A SCENE LAUNCHED AT `at` TAKES ITS FOLLOW ACTION** — its bars
/// after `at`, then the launch grid's next line at or after them.
#[must_use]
pub fn follow_tick(project: &Project, at: u64, bars: u32, quantize: Quantize) -> u64 {
    let bars = bars.clamp(MIN_FOLLOW_BARS, MAX_FOLLOW_BARS);
    boundary(project, bars_after(project, at, bars), quantize, 0)
}

/// ⛔ **What a track plays from a tick on.**
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plays {
    /// Its arrangement.
    Song,
    /// One clip, looping.
    Clip(ClipId),
    /// Nothing — it was stopped.
    Silence,
}

impl Plays {
    const fn word(&self) -> &'static str {
        match self {
            Self::Song => "song",
            Self::Clip(_) => "clip",
            Self::Silence => "silence",
        }
    }

    fn clip(&self) -> Option<String> {
        match self {
            Self::Clip(id) => Some(id.to_string()),
            Self::Song | Self::Silence => None,
        }
    }
}

/// One change of what a track plays, at a tick.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    from: u64,
    plays: Plays,
}

/// ⛔ **From `from` on, `plays`** — and anything the list said from then or
/// later is replaced: the newest press wins.
fn note(list: &mut Vec<Change>, from: u64, plays: Plays) {
    list.retain(|change| change.from < from);
    list.push(Change { from, plays });
}

/// ⛔ **The scene whose follow action is still to be laid**, and where it was
/// launched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending {
    scene: usize,
    at: u64,
}

/// ⛔⛔ **ONE RECORDED PERFORMANCE, BEING NOTED** — every change the launcher
/// made while *Record the performance* was on and the transport rolled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    /// The earliest tick the playhead stood on while it was noted.
    from: u64,
    /// The furthest.
    reached: u64,
    /// ⚠ Whether the worker has seen the transport roll under it — so a take
    /// begun on Play is not closed by the pass before the engine says it rolls.
    rolled: bool,
    /// Per track, every change since it began (and the one in force then),
    /// ⚠ never pruned.
    tracks: BTreeMap<TrackId, Vec<Change>>,
}

/// ⛔⛔ **THE LAUNCHER'S STATE, AND THE COPY IT PLAYS** — held for the life of
/// the app beside pattern mode's switch (`patternplay::Listening`), never in
/// the project.
#[derive(Debug, Default)]
pub struct Performance {
    /// Per track, what it plays from each tick on, ascending. ⚠ A track not
    /// here plays its arrangement.
    tracks: BTreeMap<TrackId, Vec<Change>>,
    quantize: Quantize,
    /// The song with the launched tracks' clips replaced, or `None` while
    /// nothing is launched.
    copy: Option<Project>,
    /// ⛔ The scene whose follow action is still to be laid.
    pending: Option<Pending>,
    /// ⛔ R2-11 (488.2): the scenes as they stood when [`Self::pending`] was last
    /// placed, so a row deleted or put back above it moves it with its row
    /// ([`Self::follow_rows`]). Empty while nothing is pending.
    seen: Vec<Scene>,
    /// The state *any* draws from. ⚠ Zero: not seeded yet — seeded from the
    /// clock at its first draw ([`Self::reseed`] in a test).
    seed: u64,
    /// ⛔ Whether launches are recorded into the arrangement.
    recording: bool,
    /// ⛔ The take being noted, while recording.
    take: Option<Take>,
    /// What the last take wrote, for the launcher to say.
    report: Option<TakeReport>,
    /// How many takes have been reported, so the page can tell a new report
    /// from one it was already shown.
    reports: u32,
}

impl Performance {
    /// Where a launch lands.
    #[must_use]
    pub const fn quantize(&self) -> Quantize {
        self.quantize
    }

    /// Sets where a launch lands.
    pub fn set_quantize(&mut self, quantize: Quantize) {
        self.quantize = quantize;
    }

    /// Whether any track plays anything but its arrangement.
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.tracks.is_empty()
    }

    /// ⛔ **From `from` on, `track` plays `plays`** — noted in the take too,
    /// while one is being recorded.
    fn change(&mut self, track: TrackId, from: u64, plays: Plays) {
        if let Some(take) = &mut self.take {
            note(take.tracks.entry(track).or_default(), from, plays.clone());
        }
        note(self.tracks.entry(track).or_default(), from, plays);
    }

    /// ⛔ **Launches `clip` on `track` at `at`.**
    pub fn launch(&mut self, track: TrackId, clip: ClipId, at: u64) {
        self.change(track, at, Plays::Clip(clip));
    }

    /// ⛔ **Stops `track` at `at`.**
    pub fn stop(&mut self, track: TrackId, at: u64) {
        self.change(track, at, Plays::Silence);
    }

    /// ⛔ **Every launchable track stops at `at`** — and a scene's follow
    /// action with it.
    pub fn stop_all(&mut self, project: &Project, at: u64) {
        self.pending = None;
        for track in launchable(project) {
            self.stop(track.id, at);
        }
    }

    /// ⛔ **Every track plays its arrangement again from `at`** — and a
    /// scene's follow action ends.
    pub fn back_to_song(&mut self, at: u64) {
        self.pending = None;
        let tracks: Vec<TrackId> = self.tracks.keys().copied().collect();
        for track in tracks {
            self.change(track, at, Plays::Song);
        }
    }

    /// ⛔⛔ **LAUNCHES A SCENE — ONE ROW, ONE BOUNDARY.** Every launchable track
    /// whose slot holds a clip launches it; every other one stops. ⛔ Its
    /// follow action is the one now running.
    ///
    /// # Errors
    /// A scene that is not there.
    pub fn launch_scene(&mut self, project: &Project, scene: usize, at: u64) -> Result<(), String> {
        let found = project
            .scenes()
            .get(scene)
            .ok_or_else(|| "that scene is not in this project".to_owned())?;
        self.row(project, found, at);
        self.pending = Some(Pending { scene, at });
        project.scenes().clone_into(&mut self.seen);
        Ok(())
    }

    /// ⛔⛔ **R2-11 (488.2): THE FOLLOW STILL TO BE LAID MOVES WITH ITS ROW.** It holds its scene
    /// by row number, so a row deleted above it (or one an undo puts back) handed it to
    /// whichever scene took that number — its bars, its action, its *next*. ⚠ The scene is
    /// looked for in every row, nearest to where it stood first; one found nowhere was itself
    /// deleted, and its follow ends with it (its clips play on, as a clip launched alone does).
    /// Asked by [`Self::rebuild`] after every edit, and by [`Self::advance`] before it lays
    /// anything.
    ///
    /// ⛔ VB-2 (488.2): every row, not one either side. ▶ An edit changes one row, but *Undo to
    /// here* undoes several steps and reprojects once (and a peer's edit can land between a
    /// commit and its reprojection): two rows put back above the playing scene moved it two
    /// rows, it was found nowhere, and its follow silently ended.
    fn follow_rows(&mut self, now: &[Scene]) {
        if let Some(pending) = self.pending {
            if self.seen.len() != now.len() {
                let at = pending.scene;
                let moved = self.seen.get(at).and_then(|was| {
                    (0..=at.max(now.len()))
                        .flat_map(|step| {
                            [
                                at.checked_sub(step),
                                at.checked_add(step).filter(|_| step > 0),
                            ]
                        })
                        .flatten()
                        .find(|row| now.get(*row) == Some(was))
                });
                self.pending = moved.map(|scene| Pending { scene, ..pending });
            }
        }
        if self.pending.is_some() {
            now.clone_into(&mut self.seen);
        } else {
            self.seen.clear();
        }
    }

    /// One scene's row, launched at `at`.
    fn row(&mut self, project: &Project, scene: &Scene, at: u64) {
        for track in launchable(project) {
            match slot_of(project, scene, track.id) {
                Some(clip) => self.launch(track.id, clip.id, at),
                None => self.stop(track.id, at),
            }
        }
    }

    /// ⛔ **Seeds what *any* draws** — so a test is deterministic.
    pub fn reseed(&mut self, seed: u64) {
        self.seed = seed.max(1);
    }

    /// One draw (`SplitMix64`).
    fn draw(&mut self) -> u64 {
        if self.seed == 0 {
            self.seed = clock_seed();
        }
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.seed;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// ⛔ **Another scene than `current`**, drawn — or `current` when it is the
    /// only one.
    fn any_other(&mut self, current: usize, count: usize) -> usize {
        let others = u64::try_from(count.saturating_sub(1)).unwrap_or(u64::MAX);
        if others == 0 {
            return current;
        }
        let pick = usize::try_from(self.draw() % others).unwrap_or(0);
        if pick >= current {
            pick + 1
        } else {
            pick
        }
    }

    /// ⛔⛔ **THE FOLLOW ACTIONS THAT ARE DUE, LAID** — the playback worker's,
    /// each pass while the transport rolls. A scene's follow is laid on its tick
    /// ([`follow_tick`]) once the playhead is within two `lead`s of it — the
    /// notes go one ahead (see the module note) — and the scene it launches is
    /// the one whose follow is next. ⚠ One found late (a stalled worker) lands
    /// on the next boundary from the playhead instead. Answers the tracks whose
    /// material changed, for their audio to be read again.
    pub fn advance(&mut self, project: &Project, playhead: u64, lead: u64) -> Vec<TrackId> {
        // ⛔ R2-11: the follow is its scene's, wherever an edit moved its row.
        self.follow_rows(project.scenes());
        let mut laid = false;
        for _ in 0..MAX_FOLLOWS_PER_PASS {
            let Some(pending) = self.pending else {
                break;
            };
            let count = project.scenes().len();
            let Some(scene) = project.scenes().get(pending.scene) else {
                self.pending = None;
                break;
            };
            if scene.follow == FollowAction::None {
                break;
            }
            let due = follow_tick(project, pending.at, scene.follow_bars, self.quantize);
            if due > playhead.saturating_add(lead.saturating_mul(2)) {
                break;
            }
            let at = if due >= playhead.saturating_add(lead) {
                due
            } else {
                boundary(project, playhead, self.quantize, lead)
            };
            let next = match scene.follow {
                FollowAction::None => break,
                FollowAction::Stop => {
                    self.stop_all(project, at);
                    laid = true;
                    break;
                }
                FollowAction::Next => (pending.scene + 1) % count,
                FollowAction::Previous => (pending.scene + count - 1) % count,
                FollowAction::First => 0,
                FollowAction::Any => self.any_other(pending.scene, count),
            };
            if let Some(target) = project.scenes().get(next) {
                self.row(project, target, at);
            }
            self.pending = Some(Pending { scene: next, at });
            laid = true;
        }
        if laid {
            launchable(project).map(|track| track.id).collect()
        } else {
            Vec::new()
        }
    }

    /// ⛔ **Turns *Record the performance* on or off.** ⚠ Off does not land
    /// the take: [`Self::end_take`] does, so the caller can commit it.
    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
    }

    /// Whether *Record the performance* is on.
    #[must_use]
    pub const fn is_recording(&self) -> bool {
        self.recording
    }

    /// ⛔⛔ **BEGINS NOTING A TAKE AT `at`** — when the transport starts
    /// rolling (or a launch is pressed while it rolls) with the toggle on. ⚠
    /// Nothing while the toggle is off or a take is already open. What every
    /// track is told to play then is in it from the start.
    pub fn begin_take(&mut self, at: u64) {
        if !self.recording || self.take.is_some() {
            return;
        }
        self.report = None;
        self.take = Some(Take {
            from: at,
            reached: at,
            rolled: false,
            tracks: self.tracks.clone(),
        });
    }

    /// ⛔ **Closes the take**, ending at `playhead` or the furthest tick it
    /// reached — what Stop and the toggle going off land.
    pub fn end_take(&mut self, playhead: u64) -> Option<(Take, u64)> {
        let take = self.take.take()?;
        let end = take.reached.max(playhead);
        Some((take, end))
    }

    /// ⛔ **The worker's watch over an open take**: while the transport rolls,
    /// the span the playhead crosses; once it has rolled and stopped on its own
    /// (a marker that stops it, a lesson's cue), the take closed there.
    pub fn watch(&mut self, playhead: u64, rolling: bool) -> Option<(Take, u64)> {
        let take = self.take.as_mut()?;
        if rolling {
            take.rolled = true;
            take.from = take.from.min(playhead);
            take.reached = take.reached.max(playhead);
            return None;
        }
        if take.rolled {
            return self.end_take(playhead);
        }
        None
    }

    /// Whether the worker has anything to do here: a take to watch or a
    /// follow action to lay.
    #[must_use]
    pub const fn wants_pass(&self) -> bool {
        self.take.is_some() || self.pending.is_some()
    }

    /// ⛔ **Every track back on its arrangement** — after a take landed at
    /// Stop: the arrangement now holds what was played, and Play again plays
    /// it.
    pub fn release(&mut self) {
        self.tracks.clear();
        self.pending = None;
        self.copy = None;
    }

    /// ⛔ **What the last take wrote**, kept for the launcher to say.
    pub fn reported(&mut self, landing: &Landing, problem: Option<String>) {
        self.reports = self.reports.wrapping_add(1);
        self.report = Some(TakeReport {
            serial: self.reports,
            clips: landing.clips,
            locked: landing.locked.clone(),
            problem,
        });
    }

    /// ⛔ **Forgets what the playhead has passed**: every change before the
    /// one in force at `playhead`, and a track back on its arrangement for good.
    /// ⚠ A take being recorded keeps all of it.
    pub fn prune(&mut self, playhead: u64) {
        self.tracks.retain(|_, list| {
            let in_force = list.iter().rposition(|change| change.from <= playhead);
            if let Some(at) = in_force {
                *list = list.split_off(at);
            }
            !(list.len() == 1 && list[0].plays == Plays::Song && list[0].from <= playhead)
        });
    }

    /// ⛔ **Rebuilds the copy from the project as it now is** — after every
    /// launch and every edit (`Listening::refresh`, from `reproject`).
    pub fn rebuild(&mut self, project: &Project) {
        // ⛔ R2-11: a scene edit (or its undo) may have moved the pending follow's row.
        self.follow_rows(project.scenes());
        self.tracks
            .retain(|track, _| project.track(*track).is_some());
        if self.tracks.is_empty() {
            self.copy = None;
            return;
        }
        let mut overrides: BTreeMap<TrackId, Vec<Clip>> = BTreeMap::new();
        let mut comps: BTreeMap<TrackId, Vec<CompRegion>> = BTreeMap::new();
        for (track, list) in &self.tracks {
            let laid = laid_for(project, *track, list);
            if let Some(comp) = comp_of(project, *track, &laid) {
                comps.insert(*track, comp);
            }
            overrides.insert(*track, laid.clips);
        }
        self.copy = Some(project.performance_copy(&overrides, &comps));
    }

    /// ⛔⛔ **WHAT PLAY PLAYS**: the copy while anything is launched, the song
    /// otherwise.
    #[must_use]
    pub fn heard<'a>(&'a self, song: &'a Project) -> &'a Project {
        self.copy.as_ref().unwrap_or(song)
    }

    /// ⛔ **What the launcher draws**, at `playhead` (ticks): each track's
    /// playing clip and what is queued, and every scene's slots.
    #[must_use]
    pub fn view(&self, project: &Project, playhead: u64, rolling: bool) -> LaunchView {
        let tracks: Vec<&wavelyne_project::Track> = launchable(project).collect();
        let lanes = tracks
            .iter()
            .map(|track| {
                let list = self.tracks.get(&track.id);
                let now = list
                    .and_then(|list| list.iter().rev().find(|change| change.from <= playhead))
                    .map_or(Plays::Song, |change| change.plays.clone());
                let next = list.and_then(|list| list.iter().find(|change| change.from > playhead));
                TrackLaunch {
                    track: track.id.to_string(),
                    name: track.name.clone(),
                    color: track.color,
                    kind: crate::mixer::kind_name(track.kind).to_owned(),
                    playing: now.word().to_owned(),
                    clip: now.clip(),
                    queued: next.map(|change| Queued {
                        plays: change.plays.word().to_owned(),
                        clip: change.plays.clip(),
                        at: change.from,
                    }),
                }
            })
            .collect();
        let scenes = project
            .scenes()
            .iter()
            .map(|scene| SceneView {
                name: scene.name.clone(),
                follow: scene.follow,
                follow_bars: scene.follow_bars,
                slots: tracks
                    .iter()
                    .map(|track| {
                        let clip = slot_of(project, scene, track.id);
                        SlotView {
                            track: track.id.to_string(),
                            clip: clip.map(|found| found.id.to_string()),
                            name: clip.map(|found| found.name.clone()),
                            color: clip.and_then(|found| found.color),
                        }
                    })
                    .collect(),
            })
            .collect();
        LaunchView {
            quantize: self.quantize.word().to_owned(),
            active: self.is_active(),
            rolling,
            playhead,
            recording: self.recording,
            taking: self.take.is_some(),
            last_take: self.report.clone(),
            tracks: lanes,
            scenes,
        }
    }
}

/// A seed from the clock, never zero.
fn clock_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |since| {
            since.as_secs() ^ u64::from(since.subsec_nanos()).rotate_left(32)
        })
        | 1
}

/// ⛔ **The clip in `scene`'s slot for `track`**, wherever it is parked — or
/// `None` for an empty slot, or one whose clip is gone (inert, the S1 rule), ⛔
/// or one its track cannot play (R2-9: a file's scene, inert the same way).
fn slot_of<'a>(project: &'a Project, scene: &Scene, track: TrackId) -> Option<&'a Clip> {
    let held = project.track(track)?;
    scene
        .slots
        .iter()
        .find(|(id, _)| *id == track)
        .and_then(|(_, clip)| *clip)
        .and_then(|id| arrangements::find_clip(project, id))
        .filter(|clip| fits(held, clip))
}

/// ⛔⛔ **WHETHER `track` CAN PLAY `clip`** — R2-9 (488.2), TASK-049's rule: an audio clip
/// (or a blank one, which a take is recorded into) on an audio track, a pattern on a MIDI
/// track. ⚠ Any track's clip of the right kind may be launched on another of that kind.
fn fits(track: &wavelyne_project::Track, clip: &Clip) -> bool {
    match clip.content {
        ClipContent::Audio { .. } | ClipContent::Blank => track.kind == TrackKind::Audio,
        ClipContent::Midi { .. } => track.kind == TrackKind::Midi,
    }
}

/// ⛔ **The clip the timeline plays on `track` at `tick`** — what a scene captured from the
/// arrangement holds. ⛔ R2-2 (488.2): never merely the first clip under the tick, which of two
/// stacked takes was whichever id sorted first (a shadow take nobody chose, F-13) and could be a
/// muted clip over the one heard. ▶ An audio track: the planner's own answer
/// ([`crate::playback::heard_take`]: the comp's lane, else the lowest, never a muted clip). A
/// MIDI track plays every unmuted clip under the tick: the lowest lane's, as the main lane is.
fn heard_at<'a>(
    project: &'a Project,
    track: &wavelyne_project::Track,
    tick: u64,
) -> Option<&'a Clip> {
    if track.kind == TrackKind::Audio {
        return crate::playback::heard_take(project, track.id, tick).1;
    }
    project
        .clips_between(track.id, tick, tick.saturating_add(1))
        .into_iter()
        .filter(|clip| !clip.muted)
        .min_by_key(|clip| clip.take_lane)
}

/// The tracks a clip can play on, in the order they are drawn.
fn launchable(project: &Project) -> impl Iterator<Item = &wavelyne_project::Track> {
    project
        .tracks()
        .into_iter()
        .filter(|track| plays_clips(track))
}

/// Whether a clip can play on `track` — an audio or a MIDI track.
const fn plays_clips(track: &wavelyne_project::Track) -> bool {
    matches!(track.kind, TrackKind::Audio | TrackKind::Midi)
}

/// ⛔ **What the launcher lays on one track**: the clips, the comp regions a
/// comped clip carries, and the spans it overrides (launched or stopped).
#[derive(Debug, Default)]
struct Laid {
    clips: Vec<Clip>,
    comp: Vec<CompRegion>,
    spans: Vec<(u64, u64)>,
}

/// ⛔ **Each change's span**, `[from, to)`: the arrangement up to the first
/// change, then each change up to the next, the last up to `end`.
fn segments(list: &[Change], end: u64) -> Vec<(u64, u64, Plays)> {
    let mut out = Vec::with_capacity(list.len() + 1);
    let mut from = 0;
    let mut plays = Plays::Song;
    for change in list {
        if change.from > from {
            out.push((from, change.from, plays));
        }
        from = change.from;
        plays = change.plays.clone();
    }
    if end > from {
        out.push((from, end, plays));
    }
    out
}

/// ⛔⛔ **WHAT ONE TRACK PLAYS IN THE COPY** — its arrangement up to the first
/// change, then each change's material up to the next.
fn laid_for(project: &Project, track: TrackId, list: &[Change]) -> Laid {
    let mut laid = Laid::default();
    for (from, to, plays) in segments(list, project.max_length_ticks()) {
        lay(project, track, &plays, from, to, &mut laid);
    }
    laid
}

/// ⛔⛔ **WHAT A TAKE WRITES ON ONE TRACK** — what the copy played there
/// inside `[from, to)`, and nothing of its arrangement: each launched clip laid
/// from its own boundary (so its copies fall where they were heard), then cut
/// to the window.
fn laid_between(project: &Project, track: TrackId, list: &[Change], from: u64, to: u64) -> Laid {
    let mut laid = Laid::default();
    for (start, stop, plays) in segments(list, to) {
        if plays == Plays::Song {
            continue;
        }
        let (low, high) = (start.max(from), stop.min(to));
        if high <= low {
            continue;
        }
        let mut whole = Laid::default();
        lay(project, track, &plays, start, high, &mut whole);
        laid.clips.extend(
            whole
                .clips
                .iter()
                .filter_map(|clip| ops::window_of(clip, low, high)),
        );
        laid.comp.extend(
            whole
                .comp
                .iter()
                .filter_map(|region| within(region, low, high)),
        );
        laid.spans.push((low, high));
    }
    laid
}

/// One span of what a track plays, `[from, to)`.
fn lay(project: &Project, track: TrackId, plays: &Plays, from: u64, to: u64, laid: &mut Laid) {
    if to <= from {
        return;
    }
    match plays {
        Plays::Silence => laid.spans.push((from, to)),
        Plays::Song => {
            for clip in project.clips_between(track, from, to) {
                if let Some(cut) = ops::window_of(clip, from, to) {
                    laid.clips.push(cut);
                }
            }
        }
        Plays::Clip(id) => {
            laid.spans.push((from, to));
            // ⛔ R2-9 (488.2): one its track cannot play is silence there, never laid on it — so
            // neither the copy nor a recorded take ever puts audio on a MIDI track.
            let Some(clip) = arrangements::find_clip(project, *id)
                .filter(|clip| project.track(track).is_some_and(|held| fits(held, clip)))
            else {
                return;
            };
            let length = clip.length_ticks.max(1);
            let comp = comped(project, clip);
            let per_copy = comp.as_ref().map_or(1, |(pool, _)| pool.len().max(1));
            let copies = MAX_COPIES.min(MAX_PIECES / per_copy).max(1);
            let mut at = from;
            for _ in 0..copies {
                if at >= to {
                    break;
                }
                let end = at.saturating_add(length).min(to);
                match &comp {
                    None => {
                        let mut copy = clip.clone();
                        copy.id = ClipId::new();
                        copy.track_id = track;
                        copy.start_tick = at;
                        copy.take_lane = 0;
                        if end < at.saturating_add(length) {
                            copy.length_ticks = end - at;
                            copy.fade_out = Fade::default();
                        }
                        laid.clips.push(copy);
                    }
                    Some((pool, regions)) => {
                        // ⛔ The span the timeline plays, the length of this copy.
                        let (own_from, own_to) = (clip.start_tick, clip.start_tick + (end - at));
                        for member in pool {
                            if let Some(mut cut) = ops::window_of(member, own_from, own_to) {
                                cut.track_id = track;
                                cut.start_tick = cut.start_tick - own_from + at;
                                laid.clips.push(cut);
                            }
                        }
                        laid.comp.extend(regions.iter().filter_map(|region| {
                            within(region, own_from, own_to).map(|inside| CompRegion {
                                from_tick: inside.from_tick - own_from + at,
                                to_tick: inside.to_tick - own_from + at,
                                lane: inside.lane,
                            })
                        }));
                    }
                }
                at = at.saturating_add(length);
            }
        }
    }
}

/// ⛔⛔ **A COMPED CLIP'S MATERIAL** — for an audio clip whose span its
/// track's comp chooses over: every take lane's clip inside that span (from
/// the arrangement it belongs to, the timeline or a parked one) and the comp's
/// regions over it. `None` for a clip the comp says nothing about — it plays
/// alone, as it is.
fn comped<'a>(project: &'a Project, clip: &'a Clip) -> Option<(Vec<&'a Clip>, Vec<CompRegion>)> {
    if !matches!(clip.content, ClipContent::Audio { .. }) {
        return None;
    }
    let track = project.track(clip.track_id)?;
    let (from, to) = (clip.start_tick, clip.end_tick());
    let regions: Vec<CompRegion> = track
        .comp
        .iter()
        .filter(|region| region.from_tick < to && region.to_tick > from)
        .copied()
        .collect();
    if regions.is_empty() {
        return None;
    }
    let is_take = |each: &&Clip| {
        each.track_id == clip.track_id
            && each.start_tick < to
            && each.end_tick() > from
            && matches!(each.content, ClipContent::Audio { .. })
    };
    let pool: Vec<&Clip> = if project.clip(clip.id).is_some() {
        project
            .clips_between(clip.track_id, from, to)
            .into_iter()
            .filter(is_take)
            .collect()
    } else {
        project
            .arrangements()
            .iter()
            .find(|each| each.clips.iter().any(|parked| parked.id == clip.id))
            .map(|each| each.clips.iter().filter(is_take).collect())
            .unwrap_or_default()
    };
    Some((pool, regions))
}

/// The part of a comp region inside `[from, to)`.
fn within(region: &CompRegion, from: u64, to: u64) -> Option<CompRegion> {
    let (start, end) = (region.from_tick.max(from), region.to_tick.min(to));
    (end > start).then_some(CompRegion {
        from_tick: start,
        to_tick: end,
        lane: region.lane,
    })
}

/// ⛔ **The comp a launched track plays** — its own, cut wherever the launcher
/// overrides it, with the launched copies' own choices in their place. `None`
/// when neither has a region (the track's comp stands, empty).
fn comp_of(project: &Project, track: TrackId, laid: &Laid) -> Option<Vec<CompRegion>> {
    let song = project
        .track(track)
        .map_or(&[][..], |held| held.comp.as_slice());
    if song.is_empty() && laid.comp.is_empty() {
        return None;
    }
    Some(comp_over(song, &laid.spans, &laid.comp))
}

/// `song`'s regions cleared over `spans`, `laid` put in, in order.
fn comp_over(song: &[CompRegion], spans: &[(u64, u64)], laid: &[CompRegion]) -> Vec<CompRegion> {
    let mut out = song.to_vec();
    for (from, to) in merged(spans) {
        out = takes::clear(&out, from, to);
    }
    out.extend_from_slice(laid);
    out.sort_by_key(|region| region.from_tick);
    out
}

/// Spans sorted and joined where they touch.
fn merged(spans: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut sorted = spans.to_vec();
    sorted.sort_unstable();
    let mut out: Vec<(u64, u64)> = Vec::with_capacity(sorted.len());
    for (from, to) in sorted {
        match out.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => out.push((from, to)),
        }
    }
    out
}

/// ⛔ **What a take writes**, before it is committed.
#[derive(Debug)]
pub struct Landing {
    /// The one operation, or `None` when there is nothing to write.
    pub gesture: Option<Gesture>,
    /// How many clips it lays.
    pub clips: u32,
    /// The locked tracks it left as they were, by name.
    pub locked: Vec<String>,
}

/// ⛔⛔ **A RECORDED PERFORMANCE, AS ONE OPERATION ON THE CURRENT
/// ARRANGEMENT** — every recorded track's launched and stopped spans inside the
/// ticks the take crossed (to `end`): what was there cut out, as a take cuts
/// (trimmed, split, or removed when covered whole — the material untouched),
/// and what the launcher played laid in its place at the ticks it played,
/// with a comped clip's choices. ONE operation ([`OpKind::AddClip`]), one
/// undo. ⚠ A locked track is left as it was and named.
#[must_use]
pub fn take_gesture(project: &Project, take: &Take, end: u64) -> Landing {
    let end = end.min(project.max_length_ticks());
    let mut edits = Vec::new();
    let mut clips = 0_usize;
    let mut locked = Vec::new();
    for (id, list) in &take.tracks {
        let Some(track) = project.track(*id) else {
            continue;
        };
        if !plays_clips(track) {
            continue;
        }
        let laid = laid_between(project, *id, list, take.from, end);
        if laid.spans.is_empty() {
            continue;
        }
        if track.locked {
            locked.push(track.name.clone());
            continue;
        }
        edits.extend(carve(project, *id, &laid.spans));
        let comp = comp_over(&track.comp, &laid.spans, &laid.comp);
        clips += laid.clips.len();
        for clip in laid.clips {
            edits.push(ops::edit(
                Target::Clip { id: clip.id },
                Value::Clip(Box::new(clip)),
            ));
        }
        if comp != track.comp {
            edits.push(Edit::new(
                Target::TrackField {
                    id: *id,
                    field: TrackField::Comp,
                },
                Value::Comp(track.comp.clone()),
                Value::Comp(comp),
            ));
        }
    }
    Landing {
        gesture: (!edits.is_empty()).then_some((OpKind::AddClip, edits)),
        clips: u32::try_from(clips).unwrap_or(u32::MAX),
        locked,
    }
}

/// ⛔ **What stands in `spans` on `track`, cut out** — each clip once, so no
/// place is written twice: the pieces outside the spans kept (the first under
/// the clip's own id), a clip with none left removed.
fn carve(project: &Project, track: TrackId, spans: &[(u64, u64)]) -> Vec<Edit> {
    let spans = merged(spans);
    let (Some(first), Some(last)) = (spans.first(), spans.last()) else {
        return Vec::new();
    };
    let mut edits = Vec::new();
    for clip in project.clips_between(track, first.0, last.1) {
        let (start, end) = (clip.start_tick, clip.end_tick());
        if !spans.iter().any(|(from, to)| start < *to && end > *from) {
            continue;
        }
        let mut gaps = Vec::new();
        let mut cursor = start;
        for (from, to) in &spans {
            if *to <= cursor {
                continue;
            }
            if *from >= end {
                break;
            }
            if *from > cursor {
                gaps.push((cursor, *from));
            }
            cursor = cursor.max(*to);
        }
        if cursor < end {
            gaps.push((cursor, end));
        }
        let mut kept: Vec<Clip> = gaps
            .iter()
            .filter_map(|(from, to)| ops::window_of(clip, *from, *to))
            .collect();
        match kept.first_mut() {
            Some(head) => head.id = clip.id,
            None => edits.push(ops::edit(Target::Clip { id: clip.id }, Value::Absent)),
        }
        for piece in kept {
            edits.push(ops::edit(
                Target::Clip { id: piece.id },
                Value::Clip(Box::new(piece)),
            ));
        }
    }
    edits
}

/// ⛔ **What the launcher draws.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LaunchView {
    /// `bar`, `beat` or `off`.
    pub quantize: String,
    /// Whether any track plays anything but its arrangement.
    pub active: bool,
    /// Whether the transport is rolling.
    pub rolling: bool,
    /// Where the playhead was read, in ticks.
    #[ts(type = "number")]
    pub playhead: u64,
    /// ⛔ Whether *Record the performance* is on.
    pub recording: bool,
    /// Whether a take is being noted now.
    pub taking: bool,
    /// What the last take wrote into the arrangement, if one has landed.
    pub last_take: Option<TakeReport>,
    /// Every track a clip can play on, in the order they are drawn.
    pub tracks: Vec<TrackLaunch>,
    /// Every scene, its slots in [`Self::tracks`]' order.
    pub scenes: Vec<SceneView>,
}

/// ⛔ **What one recorded performance wrote.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TakeReport {
    /// Which report this is — a new number for every take.
    pub serial: u32,
    /// How many clips it laid on the arrangement.
    pub clips: u32,
    /// The locked tracks it left as they were.
    pub locked: Vec<String>,
    /// Why it could not be written, in the backend's words.
    pub problem: Option<String>,
}

/// ⛔ **One track's column.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TrackLaunch {
    /// The track's id.
    pub track: String,
    /// Its name.
    pub name: String,
    /// Its colour.
    pub color: u32,
    /// `audio` or `midi`.
    pub kind: String,
    /// What it plays now: `song`, `clip` or `silence`.
    pub playing: String,
    /// The clip it plays now, when `playing` is `clip`.
    pub clip: Option<String>,
    /// What it will play next, and from when.
    pub queued: Option<Queued>,
}

/// ⛔ **What a track will play next.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Queued {
    /// `song`, `clip` or `silence`.
    pub plays: String,
    /// The clip, when `plays` is `clip`.
    pub clip: Option<String>,
    /// From which tick.
    #[ts(type = "number")]
    pub at: u64,
}

/// ⛔ **One scene, as a row.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SceneView {
    /// Its name.
    pub name: String,
    /// ⛔ What it does after its bars.
    pub follow: FollowAction,
    /// After how many bars.
    pub follow_bars: u32,
    /// A slot per track, in [`LaunchView::tracks`]' order.
    pub slots: Vec<SlotView>,
}

/// ⛔ **One slot.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SlotView {
    /// The track's id.
    pub track: String,
    /// The clip in it, if it holds one that is still in the project.
    pub clip: Option<String>,
    /// That clip's name.
    pub name: Option<String>,
    /// That clip's own colour, if it has one.
    pub color: Option<u32>,
}

/// ⛔ **One edit of the scenes**, as the page sends it — each one operation
/// ([`OpKind::EditScenes`]), one undo step.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum SceneEdit {
    /// A new scene at the bottom: empty, or holding the clip under `at` on
    /// every track (a scene captured from the arrangement).
    Add {
        /// Its name.
        name: String,
        /// The tick to capture from, if any.
        #[ts(type = "number | null")]
        at: Option<u64>,
    },
    /// A new name.
    Rename {
        /// Which row.
        scene: u32,
        /// Its new name.
        name: String,
    },
    /// The row deleted.
    Remove {
        /// Which row.
        scene: u32,
    },
    /// One slot filled, or emptied with `clip` `None`.
    SetSlot {
        /// Which row.
        scene: u32,
        /// Which track.
        track: String,
        /// Which clip.
        clip: Option<String>,
    },
    /// ⛔ What the scene does after its bars, and after how many.
    SetFollow {
        /// Which row.
        scene: u32,
        /// What it does.
        follow: FollowAction,
        /// After how many bars, 1–64.
        bars: u32,
    },
}

/// ⛔ **The gesture one scene edit makes** — the whole list, before and after.
///
/// # Errors
/// A row, a track or a clip that is not there, or a follow outside its bars,
/// as a sentence.
pub fn scene_gesture(project: &Project, edit: &SceneEdit) -> Result<Gesture, String> {
    let before = project.scenes().to_vec();
    let mut after = before.clone();
    let row = |scene: u32, list: &[Scene]| -> Result<usize, String> {
        let at = scene as usize;
        if at < list.len() {
            Ok(at)
        } else {
            Err("that scene is not in this project".to_owned())
        }
    };
    match edit {
        SceneEdit::Add { name, at } => {
            let slots = at.map_or_else(Vec::new, |tick| {
                launchable(project)
                    .filter_map(|track| {
                        heard_at(project, track, tick).map(|clip| (track.id, Some(clip.id)))
                    })
                    .collect()
            });
            after.push(Scene {
                name: name.clone(),
                slots,
                follow: FollowAction::None,
                follow_bars: MIN_FOLLOW_BARS,
            });
        }
        SceneEdit::Rename { scene, name } => {
            let at = row(*scene, &after)?;
            after[at].name.clone_from(name);
        }
        SceneEdit::Remove { scene } => {
            let at = row(*scene, &after)?;
            after.remove(at);
        }
        SceneEdit::SetSlot { scene, track, clip } => {
            let at = row(*scene, &after)?;
            let track = TrackId::parse(track)
                .filter(|id| project.track(*id).is_some())
                .ok_or_else(|| "that track is not in this project".to_owned())?;
            let clip = match clip {
                Some(text) => {
                    let found = ClipId::parse(text)
                        .and_then(|id| arrangements::find_clip(project, id))
                        .ok_or_else(|| "that clip is not in this project".to_owned())?;
                    // ⛔ R2-9 (488.2): a slot holds what its track can play.
                    if !project.track(track).is_some_and(|held| fits(held, found)) {
                        return Err(
                            "a slot holds a clip its track can play: audio on an audio track, \
                             a pattern on a MIDI track"
                                .to_owned(),
                        );
                    }
                    Some(found.id)
                }
                None => None,
            };
            let slots = &mut after[at].slots;
            slots.retain(|(id, _)| *id != track);
            if clip.is_some() {
                slots.push((track, clip));
            }
        }
        SceneEdit::SetFollow {
            scene,
            follow,
            bars,
        } => {
            let at = row(*scene, &after)?;
            if !(MIN_FOLLOW_BARS..=MAX_FOLLOW_BARS).contains(bars) {
                return Err(format!(
                    "a follow action waits {MIN_FOLLOW_BARS} to {MAX_FOLLOW_BARS} bars"
                ));
            }
            after[at].follow = *follow;
            after[at].follow_bars = *bars;
        }
    }
    Ok((
        OpKind::EditScenes,
        vec![Edit::new(
            Target::ProjectField {
                field: ProjectField::Scenes,
            },
            Value::Scenes(before),
            Value::Scenes(after),
        )],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::Playback;
    use wavelyne_audio::midi::Message;
    use wavelyne_audio::notes::{NoteBank, NoteEvent};
    use wavelyne_audio::transport::SUBTICKS_PER_TICK as PER;
    use wavelyne_project::history::History;
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::Track;
    use wavelyne_project::{ops, AuthorId};

    const BAR: u64 = 3_840;
    const BEAT: u64 = 960;

    /// Two MIDI tracks: `Keys` with a C part at bar 1 (two bars long) and a
    /// one-bar E part at bar 9, `Bass` with nothing. Answers the project and
    /// the ids: keys, bass, the C clip, the E clip.
    fn a_set() -> (Project, TrackId, TrackId, ClipId, ClipId) {
        let mut project = Project::new(AuthorId::nil(), "Set", 0);
        let keys = Track::new(TrackKind::Midi, "Keys");
        let bass = Track::new(TrackKind::Midi, "Bass");
        let (k, b) = (keys.id, bass.id);
        for track in [keys, bass] {
            project
                .commit(ops::add_track(track), 1)
                .expect("commits")
                .expect("applies");
        }
        let mut place = |pitch: u8, at: u64, length: u64| -> ClipId {
            let mut part = MidiSource::empty("Part", length);
            let note = ops::note(AuthorId::nil(), 0, 240, pitch, 100);
            part.notes.insert(note.id, note);
            let source = part.id;
            project
                .commit(ops::add_midi_source(part), 2)
                .expect("commits")
                .expect("applies");
            project
                .commit(ops::place_pattern(k, source, at, length, "Part"), 3)
                .expect("commits")
                .expect("applies");
            project
                .clips_between(k, at, at + 1)
                .first()
                .map(|clip| clip.id)
                .expect("placed")
        };
        let c = place(60, 0, 2 * BAR);
        let e = place(64, 8 * BAR, BAR);
        (project, k, b, c, e)
    }

    /// ⛔⛔ **A LAUNCH LANDS ON THE NEXT BAR LINE, A BEAT CLEAR OF THE
    /// PLAYHEAD** — and on the beat, and at once.
    #[test]
    fn a_launch_lands_on_the_quantize_boundary() {
        let (project, ..) = a_set();
        // Rolling: a beat of lead.
        assert_eq!(boundary(&project, BEAT / 2, Quantize::Bar, BEAT), BAR);
        assert_eq!(
            boundary(&project, BAR - BEAT / 2, Quantize::Bar, BEAT),
            2 * BAR,
            "⛔ pressed in a bar's last beat, it takes the next bar"
        );
        assert_eq!(boundary(&project, 100, Quantize::Beat, BEAT), 2 * BEAT);
        assert_eq!(boundary(&project, 100, Quantize::Off, BEAT), 100 + BEAT);
        // Stopped: on the line at or after the playhead.
        assert_eq!(boundary(&project, 0, Quantize::Bar, 0), 0);
        assert_eq!(boundary(&project, 5, Quantize::Bar, 0), BAR);
    }

    /// ⛔ **The bars are the ruler's** — a 3/4 bar is three beats.
    #[test]
    fn a_boundary_follows_the_metre() {
        let (mut project, ..) = a_set();
        project
            .commit(
                ops::set_time_sig_map(vec![wavelyne_project::project::TimeSigMark {
                    tick: 0,
                    numerator: 3,
                    denominator: 4,
                }]),
                9,
            )
            .expect("commits")
            .expect("applies");
        assert_eq!(boundary(&project, 10, Quantize::Bar, 0), 3 * BEAT);
        assert_eq!(
            boundary(&project, 3 * BEAT + 10, Quantize::Beat, 0),
            4 * BEAT
        );
    }

    /// ⛔⛔ **A LAUNCHED CLIP PLAYS FROM ITS BOUNDARY, LOOPING; THE TRACK'S
    /// ARRANGEMENT STOPS THERE; THE SONG IS NOT TOUCHED.**
    #[test]
    fn a_launched_clip_replaces_the_arrangement_from_its_boundary() {
        let (project, keys, bass, c, e) = a_set();
        let before = project.clone();
        let mut performance = Performance::default();
        performance.launch(keys, e, BAR);
        performance.rebuild(&project);
        let heard = performance.heard(&project);
        assert_eq!(project, before, "⛔ a launch wrote into the song");
        let on_keys = heard.clips_between(keys, 0, 4 * BAR);
        let starts: Vec<(u64, u64)> = on_keys
            .iter()
            .map(|clip| (clip.start_tick, clip.length_ticks))
            .collect();
        assert_eq!(
            starts,
            vec![(0, BAR), (BAR, BAR), (2 * BAR, BAR), (3 * BAR, BAR)],
            "the C part cut at the boundary, then the E part bar after bar"
        );
        assert_eq!(
            on_keys[0].content.midi_source(),
            project.clip(c).and_then(|clip| clip.content.midi_source())
        );
        assert!(on_keys[1..].iter().all(|clip| clip.content.midi_source()
            == project
                .clip(e)
                .and_then(|found| found.content.midi_source())));
        assert!(
            heard
                .clips_between(keys, 8 * BAR, 9 * BAR)
                .iter()
                .all(|clip| clip.start_tick == 8 * BAR),
            "the arrangement's own E at bar 9 is gone under the launch, a copy in its place"
        );
        assert_eq!(heard.clips_on(bass).len(), 0);

        // ⚠ Stopped: silence from the stop on.
        performance.stop(keys, 2 * BAR);
        performance.rebuild(&project);
        let heard = performance.heard(&project);
        assert!(heard.clips_between(keys, 2 * BAR, 100 * BAR).is_empty());
        // Back to the arrangement: the song's own clips again from there.
        performance.back_to_song(8 * BAR);
        performance.rebuild(&project);
        let heard = performance.heard(&project);
        assert_eq!(
            heard
                .clips_between(keys, 8 * BAR, 9 * BAR)
                .first()
                .and_then(|clip| clip.content.midi_source()),
            project.clip(e).and_then(|clip| clip.content.midi_source())
        );
        performance.prune(9 * BAR);
        performance.rebuild(&project);
        assert!(
            !performance.is_active(),
            "back on the song, nothing is left"
        );
        assert_eq!(performance.heard(&project), &project);
    }

    /// ⛔⛔ **THE ENGINE STRIKES A LAUNCHED CLIP'S FIRST NOTE ON THE BOUNDARY**
    /// — through the note planner the live worker runs, not a second one.
    #[test]
    fn the_note_planner_strikes_a_launched_clip_on_its_boundary() {
        let (project, keys, _, _, e) = a_set();
        let mut performance = Performance::default();
        let at = boundary(&project, BAR / 2, Quantize::Bar, BEAT);
        assert_eq!(at, BAR);
        performance.launch(keys, e, at);
        performance.rebuild(&project);
        let heard = performance.heard(&project);

        let mut worker = Playback::new(48_000);
        worker.reproject(heard);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        worker.plan_notes(heard, &notes, 0, 3 * BAR * PER - 1);
        let slot = worker.slot_of(keys).expect("keys has a slot") as usize;
        let ring = notes.ring(slot).expect("a ring");
        let mut events = [NoteEvent::off(0, 0); 64];
        let taken = ring.drain_until(u64::MAX, &mut events);
        let strikes = |pitch: u8| -> Vec<u64> {
            events[..taken]
                .iter()
                .filter(
                    |event| matches!(event.message, Message::NoteOn { note, .. } if note == pitch),
                )
                .map(|event| event.at_subtick)
                .collect()
        };
        assert_eq!(
            strikes(60),
            vec![0],
            "the arrangement's C plays until the boundary"
        );
        assert_eq!(
            strikes(64),
            vec![BAR * PER, 2 * BAR * PER],
            "⛔⛔ the launched E struck on the boundary and on every bar after"
        );
    }

    /// ⛔ **A launched track's audio is read again from the playhead; every
    /// other track keeps what it read ahead** (`Playback::refresh`).
    #[test]
    fn a_launch_rereads_only_the_launched_tracks_audio() {
        let (project, keys, bass, _, _) = a_set();
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = wavelyne_audio::player::PlayerBank::new(worker.slots_needed());
        let head = crate::playback::Playhead {
            frame: 0,
            subtick: 0,
            jumps: 0,
            looping: None,
            laps: 0,
            clocks: Vec::new(),
        };
        worker.follow(&project, &bank, None, &head);
        let generation = |track: TrackId| {
            let slot = worker.slot_of(track).expect("a slot") as usize;
            bank.ring(slot).expect("a ring").generation()
        };
        let (keys_was, bass_was) = (generation(keys), generation(bass));
        worker.refresh(&[keys]);
        worker.follow(&project, &bank, None, &head);
        let generation = |track: TrackId| {
            let slot = worker.slot_of(track).expect("a slot") as usize;
            bank.ring(slot).expect("a ring").generation()
        };
        assert_eq!(
            generation(keys),
            keys_was + 1,
            "⛔ the launched track kept stale audio"
        );
        assert_eq!(
            generation(bass),
            bass_was,
            "⛔ a launch re-read another track"
        );
    }

    /// ⛔ **A scene launches its row on one boundary; an empty slot stops.**
    #[test]
    fn a_scene_launches_a_row_and_an_empty_slot_stops() {
        let (mut project, keys, bass, _, e) = a_set();
        let gesture = scene_gesture(
            &project,
            &SceneEdit::Add {
                name: "Drop".to_owned(),
                at: Some(8 * BAR),
            },
        )
        .expect("a scene");
        project
            .commit(gesture, 4)
            .expect("commits")
            .expect("applies");
        assert_eq!(project.scenes()[0].slots, vec![(keys, Some(e))], "captured");
        let mut performance = Performance::default();
        performance
            .launch_scene(&project, 0, 2 * BAR)
            .expect("launches");
        performance.rebuild(&project);
        let view = performance.view(&project, BAR, true);
        let keys_lane = view
            .tracks
            .iter()
            .find(|lane| lane.track == keys.to_string())
            .expect("keys");
        assert_eq!(keys_lane.playing, "song");
        assert_eq!(
            keys_lane.queued,
            Some(Queued {
                plays: "clip".to_owned(),
                clip: Some(e.to_string()),
                at: 2 * BAR
            })
        );
        let bass_lane = view
            .tracks
            .iter()
            .find(|lane| lane.track == bass.to_string())
            .expect("bass");
        assert_eq!(
            bass_lane
                .queued
                .as_ref()
                .map(|queued| queued.plays.as_str()),
            Some("silence")
        );
        let later = performance.view(&project, 2 * BAR, true);
        assert_eq!(
            later.tracks[0].playing, "clip",
            "the queued launch is playing at its boundary"
        );
        assert_eq!(later.scenes[0].slots[0].clip, Some(e.to_string()));
        assert!(performance.launch_scene(&project, 7, 0).is_err());
    }

    /// ⛔ **Every scene edit is one undo step**, and a slot holds only a clip
    /// that is in the project.
    #[test]
    fn a_scene_edit_is_one_undo_step() {
        let (mut project, keys, _, c, _) = a_set();
        let mut history = History::from_log(project.log().operations());
        for edit in [
            SceneEdit::Add {
                name: "Verse".to_owned(),
                at: None,
            },
            SceneEdit::SetSlot {
                scene: 0,
                track: keys.to_string(),
                clip: Some(c.to_string()),
            },
            SceneEdit::Rename {
                scene: 0,
                name: "Intro".to_owned(),
            },
        ] {
            let gesture = scene_gesture(&project, &edit).expect("a gesture");
            let done = project
                .commit(gesture, 5)
                .expect("commits")
                .expect("applies");
            history.observe(&done);
        }
        assert_eq!(project.scenes()[0].name, "Intro");
        history
            .undo(&mut project, AuthorId::nil(), 6)
            .expect("undoes")
            .expect("something to undo");
        assert_eq!(project.scenes()[0].name, "Verse", "one press, one edit");
        assert_eq!(project.scenes()[0].slots, vec![(keys, Some(c))]);
        assert!(scene_gesture(
            &project,
            &SceneEdit::SetSlot {
                scene: 0,
                track: keys.to_string(),
                clip: Some(ClipId::new().to_string()),
            }
        )
        .is_err());
        assert!(scene_gesture(&project, &SceneEdit::Remove { scene: 3 }).is_err());
        // ⚠ Saved and reopened, the scenes are where they were.
        let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
        let opened = wavelyne_project::file::from_bytes(&bytes).expect("opens");
        assert_eq!(opened.project.scenes(), project.scenes());
    }

    // ─────────────────────────────────────────────────────────────────────
    // TASK-437S, the second round: recording, follow actions, comps.
    // ─────────────────────────────────────────────────────────────────────

    /// A one-note part placed on `track` at `at`, `length` long.
    fn part(project: &mut Project, track: TrackId, pitch: u8, at: u64, length: u64) -> ClipId {
        let mut source = MidiSource::empty("Part", length);
        let struck = ops::note(AuthorId::nil(), 0, 240, pitch, 100);
        source.notes.insert(struck.id, struck);
        let id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(track, id, at, length, "Part"), 3)
            .expect("commits")
            .expect("applies");
        project
            .clips_between(track, at, at + 1)
            .into_iter()
            .find(|clip| clip.content.midi_source() == Some(id))
            .map(|clip| clip.id)
            .expect("placed")
    }

    /// ⛔ **Every note the planner strikes on `tracks` before `upto`** — the
    /// live worker's planner, as `the_note_planner_strikes_a_launched_clip_on_its_boundary`
    /// asks it: (the track's place in `tracks`, the pitch, the subtick).
    fn strikes(heard: &Project, tracks: &[TrackId], upto: u64) -> Vec<(usize, u8, u64)> {
        let mut worker = Playback::new(48_000);
        worker.reproject(heard);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        worker.plan_notes(heard, &notes, 0, upto * PER - 1);
        let mut out = Vec::new();
        for (index, track) in tracks.iter().enumerate() {
            let slot = worker.slot_of(*track).expect("a slot") as usize;
            let ring = notes.ring(slot).expect("a ring");
            let mut events = [NoteEvent::off(0, 0); 256];
            let taken = ring.drain_until(u64::MAX, &mut events);
            for event in &events[..taken] {
                if let Message::NoteOn { note, .. } = event.message {
                    out.push((index, note, event.at_subtick));
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// Every clip on `track`: (start, length, content offset), in order.
    fn laid_on(project: &Project, track: TrackId) -> Vec<(u64, u64, u64)> {
        let mut found: Vec<_> = project
            .clips_on(track)
            .iter()
            .map(|clip| {
                (
                    clip.start_tick,
                    clip.length_ticks,
                    clip.content_offset_ticks,
                )
            })
            .collect();
        found.sort_unstable();
        found
    }

    /// ⛔⛔ **A RECORDED PERFORMANCE LANDS ON THE ARRANGEMENT WHERE IT PLAYED,
    /// IN ONE UNDO** — the launched clip on its boundary and every bar after,
    /// linked to its pattern, the last copy cut where the take ended; what stood
    /// under it replaced as a take replaces (trimmed, split); and the planner
    /// strikes every note of the written arrangement where it struck the
    /// performance's.
    #[test]
    fn a_recorded_performance_lands_where_it_played_in_one_undo() {
        let (mut project, keys, bass, c, e) = a_set();
        let long = part(&mut project, bass, 48, 0, 6 * BAR);
        let before = project.clone();
        let mut history = History::from_log(project.log().operations());
        let mut performance = Performance::default();
        performance.set_recording(true);
        performance.begin_take(BAR / 2);
        assert!(
            performance.watch(BAR / 2, true).is_none(),
            "rolling, the take stays open"
        );
        let at = boundary(&project, BAR / 2, Quantize::Bar, BEAT);
        assert_eq!(at, BAR);
        performance.launch(keys, e, at);
        performance.stop(bass, 2 * BAR);
        // ⚠ Past where the take ends: never written.
        performance.back_to_song(4 * BAR);
        let end = 3 * BAR + BAR / 2;
        performance.rebuild(&project);
        let heard = strikes(performance.heard(&project), &[keys, bass], end);

        let (take, until) = performance.end_take(end).expect("a take");
        assert_eq!(until, end);
        let landing = take_gesture(&project, &take, until);
        assert_eq!(landing.clips, 3, "three copies of the E part");
        assert!(landing.locked.is_empty());
        let done = project
            .commit(landing.gesture.expect("something to write"), 9)
            .expect("commits")
            .expect("applies");
        history.observe(&done);

        assert_eq!(
            laid_on(&project, keys),
            vec![
                (0, BAR, 0),
                (BAR, BAR, 0),
                (2 * BAR, BAR, 0),
                (3 * BAR, BAR / 2, 0),
                (8 * BAR, BAR, 0)
            ],
            "⛔⛔ the C part trimmed at the boundary, the E part on it and every bar after, \
             the last cut where the take ended, the arrangement's own E untouched"
        );
        assert_eq!(
            project.clip(c).map(|clip| clip.length_ticks),
            Some(BAR),
            "C kept its id"
        );
        assert!(project.clip(e).is_some());
        let e_part = before.clip(e).and_then(|clip| clip.content.midi_source());
        assert!(
            project
                .clips_between(keys, BAR, end)
                .iter()
                .filter(|clip| clip.id != c)
                .all(|clip| clip.content.midi_source() == e_part),
            "⛔ every copy is linked to the E pattern"
        );
        assert_eq!(
            laid_on(&project, bass),
            vec![(0, 2 * BAR, 0), (end, 6 * BAR - end, end)],
            "⛔ the bass part split around the stop, as a take replaces what it covers"
        );
        assert_eq!(
            project.clip(long).map(|clip| clip.length_ticks),
            Some(2 * BAR)
        );

        // ⛔⛔ The note planner's boundary: the written arrangement strikes what
        // the performance struck, where it struck it.
        let written = strikes(&project, &[keys, bass], end);
        assert_eq!(
            written, heard,
            "⛔⛔ the arrangement plays otherwise than the performance"
        );
        let e_strikes: Vec<u64> = written
            .iter()
            .filter(|(track, pitch, _)| *track == 0 && *pitch == 64)
            .map(|(_, _, at)| *at)
            .collect();
        assert_eq!(e_strikes, vec![BAR * PER, 2 * BAR * PER, 3 * BAR * PER]);

        // ⛔ One undo takes the whole take out.
        history
            .undo(&mut project, AuthorId::nil(), 10)
            .expect("undoes")
            .expect("something to undo");
        assert_eq!(laid_on(&project, keys), laid_on(&before, keys));
        assert_eq!(laid_on(&project, bass), laid_on(&before, bass));
        assert_eq!(
            project.clip(long),
            before.clip(long),
            "⛔ one undo left part of the take"
        );
    }

    /// ⛔ **Nothing is noted while the toggle is off** — and a take with nothing
    /// launched in it writes nothing.
    #[test]
    fn nothing_is_recorded_while_the_toggle_is_off() {
        let (project, keys, _, _, e) = a_set();
        let mut performance = Performance::default();
        performance.begin_take(0);
        assert!(performance.watch(0, true).is_none());
        performance.launch(keys, e, BAR);
        assert!(
            performance.end_take(4 * BAR).is_none(),
            "⛔ a take was noted with the toggle off"
        );
        let mut quiet = Performance::default();
        quiet.set_recording(true);
        quiet.begin_take(0);
        let (take, end) = quiet.end_take(4 * BAR).expect("a take");
        let landing = take_gesture(&project, &take, end);
        assert!(
            landing.gesture.is_none(),
            "⛔ an empty take wrote something"
        );
        assert_eq!(landing.clips, 0);
    }

    /// ⛔ **A transport that stops on its own lands the take where it stopped**
    /// — never before the engine said it rolled — and a locked track is left
    /// as it was, by name.
    #[test]
    fn a_take_lands_where_the_transport_stopped_and_spares_a_locked_track() {
        let (mut project, keys, bass, _, e) = a_set();
        project
            .commit(ops::set_track_locked(bass, true), 5)
            .expect("commits")
            .expect("applies");
        let mut performance = Performance::default();
        performance.set_recording(true);
        performance.begin_take(0);
        assert!(
            performance.watch(0, false).is_none(),
            "⛔ closed before the engine said it rolled"
        );
        assert!(performance.watch(0, true).is_none());
        performance.launch(keys, e, BAR);
        performance.stop(bass, BAR);
        assert!(performance.watch(2 * BAR, true).is_none());
        let (take, end) = performance
            .watch(2 * BAR + 10, false)
            .expect("⛔ a take the transport stopped under was never landed");
        assert_eq!(end, 2 * BAR + 10);
        let landing = take_gesture(&project, &take, end);
        assert_eq!(landing.locked, vec!["Bass".to_owned()]);
        assert_eq!(landing.clips, 2, "a bar of E and the ten ticks after");
        project
            .commit(landing.gesture.expect("the keys' part"), 6)
            .expect("⛔ the locked track refused the whole take")
            .expect("applies");
    }

    /// Scenes, committed as one edit.
    fn with_scenes(project: &mut Project, scenes: Vec<Scene>) {
        let before = project.scenes().to_vec();
        project
            .commit(
                (
                    OpKind::EditScenes,
                    vec![Edit::new(
                        Target::ProjectField {
                            field: ProjectField::Scenes,
                        },
                        Value::Scenes(before),
                        Value::Scenes(scenes),
                    )],
                ),
                7,
            )
            .expect("commits")
            .expect("applies");
    }

    /// A scene with `clip` in `track`'s slot.
    fn row_of(name: &str, track: TrackId, clip: ClipId, follow: FollowAction, bars: u32) -> Scene {
        Scene {
            name: name.to_owned(),
            slots: vec![(track, Some(clip))],
            follow,
            follow_bars: bars,
        }
    }

    /// What `track` plays at `at`.
    fn playing_on(
        performance: &Performance,
        project: &Project,
        track: TrackId,
        at: u64,
    ) -> TrackLaunch {
        performance
            .view(project, at, true)
            .tracks
            .into_iter()
            .find(|lane| lane.track == track.to_string())
            .expect("a lane")
    }

    /// ⛔⛔ **A SCENE FOLLOWS ON AFTER ITS BARS, ON THE LAUNCH GRID** — laid a
    /// beat before it is needed and no sooner, one step at a time; *next* after
    /// the last scene is the first.
    #[test]
    fn a_scene_follows_on_after_its_bars() {
        let (mut project, keys, _, c, e) = a_set();
        with_scenes(
            &mut project,
            vec![
                row_of("A", keys, c, FollowAction::Next, 2),
                row_of("B", keys, e, FollowAction::Next, 1),
            ],
        );
        let mut performance = Performance::default();
        performance
            .launch_scene(&project, 0, BAR)
            .expect("launches");
        assert!(
            performance.advance(&project, 0, BEAT).is_empty(),
            "nothing is due yet"
        );
        assert!(
            performance
                .advance(&project, 3 * BAR - 2 * BEAT - 1, BEAT)
                .is_empty(),
            "laid no earlier than two beats ahead"
        );
        assert!(
            !performance
                .advance(&project, 3 * BAR - 2 * BEAT, BEAT)
                .is_empty(),
            "⛔ A's follow action was never taken"
        );
        assert_eq!(
            playing_on(&performance, &project, keys, 3 * BAR - 1).clip,
            Some(c.to_string())
        );
        assert_eq!(
            playing_on(&performance, &project, keys, 3 * BAR).clip,
            Some(e.to_string()),
            "⛔⛔ B launched two bars after A, on the bar line"
        );
        assert!(
            performance.advance(&project, 3 * BAR, BEAT).is_empty(),
            "laid once"
        );
        assert!(!performance
            .advance(&project, 4 * BAR - BEAT, BEAT)
            .is_empty());
        assert_eq!(
            playing_on(&performance, &project, keys, 4 * BAR).clip,
            Some(c.to_string()),
            "⛔ after the last scene, the first"
        );
    }

    /// ⛔⛔ **R2-11 (488.2): A ROW DELETED ABOVE THE PLAYING SCENE LEAVES ITS FOLLOW ACTION
    /// ITS OWN.** ▶ The follow still to be laid held its scene by its row number, so deleting
    /// a row above it (or undoing a delete) handed the follow to whichever scene now stood
    /// there: its bars, its action, and its *next*.
    #[test]
    fn a_row_deleted_above_the_playing_scene_leaves_its_follow_its_own() {
        let (mut project, keys, _, c, e) = a_set();
        with_scenes(
            &mut project,
            vec![
                row_of("A", keys, e, FollowAction::None, 1),
                row_of("B", keys, e, FollowAction::Next, 1),
                row_of("C", keys, c, FollowAction::Stop, 1),
            ],
        );
        let mut performance = Performance::default();
        performance.launch_scene(&project, 1, 0).expect("B");
        let gesture = scene_gesture(&project, &SceneEdit::Remove { scene: 0 }).expect("a delete");
        project
            .commit(gesture, 8)
            .expect("commits")
            .expect("applies");
        performance.rebuild(&project);
        assert!(
            !performance.advance(&project, BAR - BEAT, BEAT).is_empty(),
            "⛔ B's follow action was never taken"
        );
        assert_eq!(
            playing_on(&performance, &project, keys, BAR).clip,
            Some(c.to_string()),
            "⛔⛔ B's *next* is C — not the scene that took B's row"
        );
        // ⚠ And C's own follow is the one now running: it stops every track.
        performance.advance(&project, 2 * BAR - BEAT, BEAT);
        assert_eq!(
            playing_on(&performance, &project, keys, 2 * BAR).playing,
            "silence"
        );
    }

    /// ⛔⛔ **VB-2 (488.2): SEVERAL ROWS PUT BACK AT ONCE LEAVE THE FOLLOW ITS OWN.** ▶ The
    /// follow still to be laid was looked for only one row either side of where it stood: two
    /// rows deleted above the playing scene and both put back by one *Undo to here* (several
    /// steps, one reprojection) moved it two rows, so it was found nowhere and its follow
    /// silently ended.
    #[test]
    fn several_rows_put_back_at_once_leave_the_follow_its_own() {
        let (mut project, keys, _, c, e) = a_set();
        with_scenes(
            &mut project,
            vec![
                row_of("A", keys, e, FollowAction::None, 1),
                row_of("B", keys, e, FollowAction::None, 1),
                row_of("C", keys, c, FollowAction::Stop, 1),
            ],
        );
        let mut history = History::from_log(project.log().operations());
        let mut performance = Performance::default();
        performance.launch_scene(&project, 2, 0).expect("C");
        // ⚠ A and B deleted, one at a time: C's follow moves with its row to the top.
        for _ in 0..2 {
            let gesture =
                scene_gesture(&project, &SceneEdit::Remove { scene: 0 }).expect("a delete");
            let done = project
                .commit(gesture, 8)
                .expect("commits")
                .expect("applies");
            history.observe(&done);
            performance.rebuild(&project);
        }
        assert_eq!(project.scenes().len(), 1);
        // ⚠ …and both put back by one *Undo to here*: two steps, one reprojection.
        for _ in 0..2 {
            history
                .undo(&mut project, AuthorId::nil(), 9)
                .expect("undoes")
                .expect("something to undo");
        }
        assert_eq!(project.scenes().len(), 3);
        performance.rebuild(&project);
        assert!(
            !performance.advance(&project, BAR - BEAT, BEAT).is_empty(),
            "⛔ C's follow action was lost when the rows above it were put back"
        );
        assert_eq!(
            playing_on(&performance, &project, keys, BAR).playing,
            "silence",
            "⛔ C's own follow (stop) is the one that ran"
        );
    }

    /// ⛔ **Every follow action does what it says**: *previous* before the first
    /// is the last, *first*, *stop* stops every track, *none* plays on; on the
    /// beat grid it lands on a beat; found late, it lands on the next boundary
    /// from the playhead.
    #[test]
    fn every_follow_action_does_what_it_says() {
        let (mut project, keys, bass, c, e) = a_set();
        with_scenes(
            &mut project,
            vec![
                row_of("A", keys, c, FollowAction::Previous, 1),
                row_of("B", keys, e, FollowAction::First, 1),
                row_of("C", keys, c, FollowAction::Stop, 1),
                row_of("D", keys, e, FollowAction::None, 1),
            ],
        );
        let mut performance = Performance::default();
        performance.launch_scene(&project, 1, 0).expect("B");
        performance.advance(&project, BAR - BEAT, BEAT);
        assert_eq!(
            playing_on(&performance, &project, keys, BAR).clip,
            Some(c.to_string()),
            "first: A"
        );
        performance.advance(&project, 2 * BAR - BEAT, BEAT);
        assert_eq!(
            playing_on(&performance, &project, keys, 2 * BAR).clip,
            Some(e.to_string()),
            "previous before the first: the last, D"
        );
        assert!(
            performance
                .advance(&project, 3 * BAR - BEAT, BEAT)
                .is_empty(),
            "⛔ none followed on"
        );

        performance.launch_scene(&project, 2, 4 * BAR).expect("C");
        performance.advance(&project, 5 * BAR - BEAT, BEAT);
        for track in [keys, bass] {
            assert_eq!(
                playing_on(&performance, &project, track, 5 * BAR).playing,
                "silence",
                "⛔ stop left a track playing"
            );
        }
        assert!(
            performance
                .advance(&project, 6 * BAR - BEAT, BEAT)
                .is_empty(),
            "a stop ends it"
        );

        performance.set_quantize(Quantize::Beat);
        performance
            .launch_scene(&project, 0, 8 * BAR + BEAT)
            .expect("A on a beat");
        assert_eq!(
            follow_tick(&project, 8 * BAR + BEAT, 1, Quantize::Beat),
            9 * BAR + BEAT
        );
        performance.advance(&project, 9 * BAR, BEAT);
        assert_eq!(
            playing_on(&performance, &project, keys, 9 * BAR + BEAT).queued,
            None,
            "the follow has landed"
        );
        assert_eq!(
            playing_on(&performance, &project, keys, 9 * BAR + BEAT - 1).clip,
            Some(c.to_string())
        );
        assert_eq!(
            playing_on(&performance, &project, keys, 9 * BAR + BEAT).clip,
            Some(e.to_string()),
            "⛔ on the beat grid, a bar after, on the beat"
        );

        // ⚠ Found late: from where the playhead is, on the grid.
        performance.set_quantize(Quantize::Bar);
        performance.launch_scene(&project, 1, 12 * BAR).expect("B");
        performance.advance(&project, 20 * BAR + 10, BEAT);
        assert_eq!(
            playing_on(&performance, &project, keys, 21 * BAR).clip,
            Some(c.to_string()),
            "⛔ a late follow landed behind the playhead"
        );
        assert_eq!(
            playing_on(&performance, &project, keys, 21 * BAR - 1).clip,
            Some(e.to_string())
        );
    }

    /// ⛔ **Any draws another scene — the same walk from the same seed.**
    #[test]
    fn any_draws_another_scene_the_same_way_from_the_same_seed() {
        let (mut project, keys, _, c, e) = a_set();
        let scenes = (0..4_u32)
            .map(|n| {
                row_of(
                    &format!("S{n}"),
                    keys,
                    if n % 2 == 0 { c } else { e },
                    FollowAction::Any,
                    1,
                )
            })
            .collect();
        with_scenes(&mut project, scenes);
        let walk = |seed: u64| -> Vec<usize> {
            let mut performance = Performance::default();
            performance.reseed(seed);
            performance.launch_scene(&project, 0, 0).expect("launches");
            let mut seen = vec![0];
            for bar in 1..=40_u64 {
                performance.advance(&project, bar * BAR - BEAT, BEAT);
                seen.push(performance.pending.expect("following").scene);
            }
            seen
        };
        let first = walk(7);
        assert_eq!(first, walk(7), "⛔ the same seed drew another walk");
        assert!(
            first.windows(2).all(|pair| pair[0] != pair[1]),
            "⛔ any drew the scene already playing"
        );
        assert!(
            (0..4).all(|scene| first.contains(&scene)),
            "every scene is reachable"
        );
        assert_ne!(first, walk(8), "another seed walks otherwise");
    }

    /// ⛔ **A follow action is saved with its scene, one undo step an edit**;
    /// outside 1 to 64 bars it is refused; the launcher draws it.
    #[test]
    fn a_follow_action_is_saved_with_its_scene_and_undone_in_one_step() {
        let (mut project, ..) = a_set();
        let mut history = History::from_log(project.log().operations());
        for edit in [
            SceneEdit::Add {
                name: "Verse".to_owned(),
                at: None,
            },
            SceneEdit::SetFollow {
                scene: 0,
                follow: FollowAction::Next,
                bars: 8,
            },
            SceneEdit::SetFollow {
                scene: 0,
                follow: FollowAction::Any,
                bars: 64,
            },
        ] {
            let gesture = scene_gesture(&project, &edit).expect("a gesture");
            let done = project
                .commit(gesture, 5)
                .expect("commits")
                .expect("applies");
            history.observe(&done);
        }
        assert_eq!(project.scenes()[0].follow, FollowAction::Any);
        assert_eq!(project.scenes()[0].follow_bars, 64);
        let drawn = Performance::default().view(&project, 0, false);
        assert_eq!(
            (drawn.scenes[0].follow, drawn.scenes[0].follow_bars),
            (FollowAction::Any, 64)
        );
        history
            .undo(&mut project, AuthorId::nil(), 6)
            .expect("undoes")
            .expect("something to undo");
        assert_eq!(
            (project.scenes()[0].follow, project.scenes()[0].follow_bars),
            (FollowAction::Next, 8),
            "⛔ one press, one edit"
        );
        for bars in [0, 65] {
            assert!(
                scene_gesture(
                    &project,
                    &SceneEdit::SetFollow {
                        scene: 0,
                        follow: FollowAction::Stop,
                        bars,
                    }
                )
                .is_err(),
                "⛔ a follow after {bars} bars was taken"
            );
        }
        let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
        let opened = wavelyne_project::file::from_bytes(&bytes).expect("opens");
        assert_eq!(
            opened.project.scenes(),
            project.scenes(),
            "⛔ the follow was not saved"
        );
    }

    /// An audio take on `track`, its own source.
    fn take_on(
        project: &mut Project,
        track: TrackId,
        at: u64,
        length: u64,
        name: &str,
    ) -> (ClipId, wavelyne_project::AudioSourceId) {
        let source = wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: name.to_owned(),
            path: Some(format!("/takes/{name}.wav")),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 48_000 * 60,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        let id = source.id;
        project
            .commit(ops::import_audio(source, track, at, length, name), 2)
            .expect("commits")
            .expect("applies");
        let clip = project
            .clips_on(track)
            .into_iter()
            .find(|clip| clip.content.audio_source() == Some(id))
            .map(|clip| clip.id)
            .expect("placed");
        (clip, id)
    }

    /// The source heard on `track` at `tick` — the planner's own answer.
    fn heard_source(
        project: &Project,
        track: TrackId,
        tick: u64,
    ) -> Option<wavelyne_project::AudioSourceId> {
        crate::playback::heard_take(project, track, tick)
            .1
            .and_then(|clip| clip.content.audio_source())
    }

    /// ⛔⛔ **R2-9 (488.2): A CLIP OF THE WRONG KIND NEVER SITS IN A SLOT, NOR PLAYS, NOR IS
    /// RECORDED THERE.** ▶ *Put the selected clip here* took any clip into any column, so an
    /// audio take sat in a MIDI track's slot, was launched onto the MIDI track's channel, and a
    /// recorded performance wrote an audio clip onto a MIDI track — TASK-049's rule (a pattern
    /// on a MIDI track and nowhere else; audio on an audio track) broken at the model.
    #[test]
    fn a_clip_of_the_wrong_kind_never_sits_in_a_slot_nor_plays() {
        let (mut project, keys, bass, c, _) = a_set();
        let vox = Track::new(TrackKind::Audio, "Vox");
        let v = vox.id;
        project
            .commit(ops::add_track(vox), 4)
            .expect("commits")
            .expect("applies");
        let (take, _) = take_on(&mut project, v, 0, BAR, "take");
        let gesture = scene_gesture(
            &project,
            &SceneEdit::Add {
                name: "Verse".to_owned(),
                at: None,
            },
        )
        .expect("a scene");
        project
            .commit(gesture, 5)
            .expect("commits")
            .expect("applies");
        let put = |project: &Project, track: TrackId, clip: ClipId| {
            scene_gesture(
                project,
                &SceneEdit::SetSlot {
                    scene: 0,
                    track: track.to_string(),
                    clip: Some(clip.to_string()),
                },
            )
        };
        assert!(
            put(&project, keys, take).is_err(),
            "⛔⛔ an audio take was put in a MIDI track's slot"
        );
        assert!(
            put(&project, v, c).is_err(),
            "⛔⛔ a pattern was put in an audio track's slot"
        );
        assert!(put(&project, v, take).is_ok(), "its own kind goes in");
        assert!(
            put(&project, bass, c).is_ok(),
            "another MIDI track's pattern goes in"
        );

        // ⚠ A file's scene that holds one anyway is inert: it draws empty and stops its track.
        project
            .commit(
                (
                    OpKind::EditScenes,
                    vec![ops::edit(
                        Target::ProjectField {
                            field: ProjectField::Scenes,
                        },
                        Value::Scenes(vec![Scene {
                            name: "Bad".to_owned(),
                            slots: vec![(keys, Some(take))],
                            follow: FollowAction::None,
                            follow_bars: MIN_FOLLOW_BARS,
                        }]),
                    )],
                ),
                6,
            )
            .expect("commits")
            .expect("applies");
        let mut performance = Performance::default();
        let view = performance.view(&project, 0, false);
        let slot = &view.scenes[0].slots[0];
        assert_eq!(slot.track, keys.to_string());
        assert_eq!(slot.clip, None, "⛔ the wrong kind drew in the slot");

        // ⛔ And a launch of one (the seam asks only that the clip exists) lays nothing.
        performance.set_recording(true);
        performance.begin_take(0);
        performance.launch(keys, take, BAR);
        performance.rebuild(&project);
        let heard = performance.heard(&project);
        assert!(
            heard
                .clips_between(keys, BAR, 2 * BAR)
                .iter()
                .all(|clip| clip.content.audio_source().is_none()),
            "⛔⛔ an audio take was laid on a MIDI track"
        );
        let (noted, end) = performance.end_take(4 * BAR).expect("a take");
        let landing = take_gesture(&project, &noted, end);
        let wrote_audio_on_keys = landing
            .gesture
            .iter()
            .flat_map(|(_, edits)| edits)
            .any(|edit| {
                matches!(&edit.after, Value::Clip(clip)
                if clip.track_id == keys && clip.content.audio_source().is_some())
            });
        assert!(
            !wrote_audio_on_keys,
            "⛔⛔ the recorded performance wrote an audio clip onto a MIDI track"
        );
    }

    /// ⛔⛔ **R2-2 (488.2): A SCENE CAPTURED FROM THE ARRANGEMENT HOLDS THE TAKE THE
    /// TIMELINE PLAYS THERE.** ▶ It took the first clip `clips_between` found under the
    /// tick, in (start, id) order: of two takes stacked on one span that was whichever id
    /// sorted first — a shadow take nobody chose (F-13), launched onto the main lane — and a
    /// muted clip was captured over the one heard.
    #[test]
    fn a_captured_scene_holds_the_take_the_timeline_plays() {
        let mut project = Project::new(AuthorId::nil(), "Takes", 0);
        let vox = Track::new(TrackKind::Audio, "Vox");
        let v = vox.id;
        project
            .commit(ops::add_track(vox), 1)
            .expect("commits")
            .expect("applies");
        let (one, _) = take_on(&mut project, v, 0, 2 * BAR, "one");
        let (two, _) = take_on(&mut project, v, 0, 2 * BAR, "two");
        // ⚠ The take whose id sorts first goes under, on lane 1: the shadow take.
        let (shadow, main) = if one < two { (one, two) } else { (two, one) };
        project
            .commit(ops::set_take_lane(shadow, 1), 3)
            .expect("commits")
            .expect("applies");
        let heard = crate::playback::heard_take(&project, v, BAR)
            .1
            .map(|clip| clip.id);
        assert_eq!(heard, Some(main), "the timeline plays the lowest lane");
        let gesture = scene_gesture(
            &project,
            &SceneEdit::Add {
                name: "Verse".to_owned(),
                at: Some(BAR),
            },
        )
        .expect("a scene");
        project
            .commit(gesture, 4)
            .expect("commits")
            .expect("applies");
        assert_eq!(
            project.scenes()[0].slots,
            vec![(v, Some(main))],
            "⛔⛔ the capture took a take the timeline does not play"
        );

        // ⚠ And a muted clip is not what is heard: both on the main lane, the first muted.
        for (gesture, at) in [
            (ops::set_take_lane(shadow, 0), 5),
            (ops::set_clip_muted(shadow, true), 6),
        ] {
            project
                .commit(gesture, at)
                .expect("commits")
                .expect("applies");
        }
        let gesture = scene_gesture(
            &project,
            &SceneEdit::Add {
                name: "Muted".to_owned(),
                at: Some(BAR),
            },
        )
        .expect("a scene");
        project
            .commit(gesture, 7)
            .expect("commits")
            .expect("applies");
        assert_eq!(
            project.scenes()[1].slots,
            vec![(v, Some(main))],
            "⛔ the capture took the muted clip over the one heard"
        );
    }

    /// ⛔⛔ **A LAUNCHED COMPED CLIP PLAYS ITS COMP, AS THE TIMELINE DOES** — the
    /// comp's choice of take in each part of the clip's span rides with every
    /// copy; a clip the comp says nothing about plays alone; and a recorded take
    /// writes the same.
    #[test]
    fn a_launched_comped_clip_plays_its_comp() {
        let mut project = Project::new(AuthorId::nil(), "Comp", 0);
        let vox = Track::new(TrackKind::Audio, "Vox");
        let v = vox.id;
        project
            .commit(ops::add_track(vox), 1)
            .expect("commits")
            .expect("applies");
        let (first, first_source) = take_on(&mut project, v, 0, 2 * BAR, "first");
        let (second, second_source) = take_on(&mut project, v, 0, 2 * BAR, "second");
        project
            .commit(ops::set_take_lane(second, 1), 3)
            .expect("commits")
            .expect("applies");
        project
            .commit(
                ops::set_comp(
                    v,
                    vec![
                        CompRegion {
                            from_tick: 0,
                            to_tick: BAR,
                            lane: 0,
                        },
                        CompRegion {
                            from_tick: BAR,
                            to_tick: 2 * BAR,
                            lane: 1,
                        },
                    ],
                ),
                4,
            )
            .expect("commits")
            .expect("applies");
        let (lone, lone_source) = take_on(&mut project, v, 16 * BAR, BAR, "lone");
        assert_eq!(
            heard_source(&project, v, BAR + 10),
            Some(second_source),
            "the timeline's comp"
        );

        let mut performance = Performance::default();
        performance.set_recording(true);
        performance.begin_take(8 * BAR);
        performance.launch(v, first, 8 * BAR);
        performance.launch(v, lone, 12 * BAR);
        performance.rebuild(&project);
        let heard = performance.heard(&project);
        assert_eq!(heard_source(heard, v, 8 * BAR + 10), Some(first_source));
        assert_eq!(
            heard_source(heard, v, 9 * BAR + 10),
            Some(second_source),
            "⛔⛔ the comp chose the second take for the clip's second bar"
        );
        assert_eq!(
            heard_source(heard, v, 10 * BAR + 10),
            Some(first_source),
            "and on every copy"
        );
        assert_eq!(heard_source(heard, v, 11 * BAR + 10), Some(second_source));
        assert_eq!(
            heard_source(heard, v, BAR + 10),
            Some(second_source),
            "the song's comp before it"
        );
        assert_eq!(
            heard_source(heard, v, 13 * BAR + 10),
            Some(lone_source),
            "a clip the comp says nothing about plays alone"
        );

        // Recorded, the arrangement plays it the same.
        let (take, end) = performance.end_take(14 * BAR).expect("a take");
        let landing = take_gesture(&project, &take, end);
        project
            .commit(landing.gesture.expect("something to write"), 8)
            .expect("commits")
            .expect("applies");
        for at in [8, 9, 10, 11, 12, 13].map(|bar| bar * BAR + 10) {
            assert_eq!(
                heard_source(&project, v, at),
                heard_source(performance.heard(&project), v, at),
                "⛔ the written comp plays otherwise at {at}"
            );
        }
        assert_eq!(heard_source(&project, v, 9 * BAR + 10), Some(second_source));
    }
}
