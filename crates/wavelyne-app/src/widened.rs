//! ⛔⛔ **AN OLD PROJECT'S LANES ON A WIDENED STOCK CONTROL, READ ACROSS AT EVERY DOOR** — the
//! owner's answer of 2026-11-14 (TASK-620's second table): *"Widen, migrate the lanes: an old
//! project's values and automation lanes rewritten on load so it sounds as it did, proved by a
//! test"*.
//!
//! ▶ The table is `wavelyne_dsp::widened` (every stock control whose travel changed, and the one
//! map across); where a project keeps its lanes is `wavelyne_project`'s
//! [`Project::migrate_lanes`]. This is the seam that hands one to the other — the one crate that
//! has both — and [`read_across`] is what every door a project arrives through calls, once, before
//! anything reads the project:
//!
//! - **a file opened** — `Session::open`, and `Session::open_read_only` for a newer one (in memory
//!   only: it is never saved over its file);
//! - **a room's snapshot** — `Session::adopt_snapshot`, from a peer on an older build;
//! - **a recovery accepted** — `Session::accept_recovery`, whose journal snapshot an older build
//!   may have written (`journal::recover` replays onto it).
//!
//! ⚠ A template and *File ▸ New* build a project at this build's version (`Project::new`), and a
//! template, a chain preset and a recipe line carry no lanes — a device's controls there are in
//! their own units, and load as they are. ⚠ The project is left CLEAN: what was read across is what
//! the file always meant, and closing without saving leaves the file to be read across again, the
//! same way, next time — exactly as a renamed device id is (`wavelyne_dsp::renamed`).

use wavelyne_project::project::LanesRead;
use wavelyne_project::Project;

/// ⛔ **Brings a project that just arrived to this build's ranges** — a no-op for one already
/// there.
pub fn read_across(project: &mut Project) -> LanesRead {
    project.migrate_lanes(wavelyne_dsp::widened::VERSION, wavelyne_dsp::widened::remap)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use wavelyne_dsp::device::Taper;
    use wavelyne_dsp::widened::{Widened, VERSION, WIDENED};
    use wavelyne_project::automation::{
        value_at_with, AutomationLane, AutomationPoint, AutomationTarget,
    };
    use wavelyne_project::file::{manifest, ChunkKind, Writer};
    use wavelyne_project::id::{AuthorId, DeviceId, KataId, TrackId};
    use wavelyne_project::kata::{Kata, KataPoint, KataSync, Stamp};
    use wavelyne_project::template::Template;
    use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
    use wavelyne_project::{ops, LANE_RANGES};

    use super::*;
    use crate::session::Session;

    #[test]
    fn the_project_s_lane_version_is_the_table_s() {
        // ⛔ `wavelyne-project` depends on nothing internal, so its number for "lanes at this
        // build's ranges" is its own — and it must be the table's, or a new project would be read
        // across on its next open.
        assert_eq!(LANE_RANGES, VERSION);
    }

    // ── An old project, as v0.17.0 wrote it ───────────────────────────────────────────────

    /// The id a v0.17.0 file saved a device under — before the 2026-11-12 rename.
    fn saved_as(type_id: &'static str) -> &'static str {
        wavelyne_dsp::renamed::RENAMED
            .iter()
            .find(|(_, now)| *now == type_id)
            .map_or(type_id, |(was, _)| *was)
    }

    /// The points every widened lane is drawn with: both ends, between, and bent segments.
    fn drawn() -> Vec<AutomationPoint> {
        [
            (0, 0.0, 0.0),
            (960, 0.3, 2.5),
            (1_920, 0.9, 0.0),
            (2_880, 0.55, -1.5),
            (3_840, 1.0, 0.0),
            (4_800, 0.12, 0.0),
        ]
        .into_iter()
        .map(|(tick, value, curve)| AutomationPoint { tick, value, curve })
        .collect()
    }

    /// One shape, stamped on a widened lane and on two that are not.
    fn shape() -> Kata {
        Kata {
            id: KataId::new(),
            name: "Swell".to_owned(),
            points: vec![
                KataPoint {
                    t: 0.0,
                    v: 0.2,
                    curve: 0.0,
                },
                KataPoint {
                    t: 0.5,
                    v: 1.0,
                    curve: 1.0,
                },
                KataPoint {
                    t: 1.0,
                    v: 0.0,
                    curve: 0.0,
                },
            ],
            length_beats: 4.0,
            sync: KataSync::Beats,
        }
    }

    /// ⚠ Offset and amount past the top on purpose: the old stamp held at the old ceiling.
    const fn stamp(kata: KataId, start_tick: u64, offset: f32, seed: u32) -> Stamp {
        Stamp {
            kata,
            start_tick,
            length_ticks: 3_840,
            amount: 1.0,
            offset,
            variance: 0.3,
            seed,
            reach: None,
        }
    }

    /// A stock device of `type_id`, under the id v0.17.0 saved it as.
    fn device(type_id: &'static str, params: Vec<f64>) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: saved_as(type_id).to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params,
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    /// The Compressor's twelve controls as v0.17.0 saved them — a SHORT list today.
    const COMPRESSOR_SAVED: [f64; 12] = [
        -24.0, 6.0, 3.0, 220.0, 9.0, 2.0, 1.0, 0.0, 80.0, 1.5, 70.0, 4.5,
    ];

    /// What the old project holds, to compare against.
    struct Old {
        project: Project,
        /// Each widened control's lane: the row, the track and the target.
        lanes: Vec<(Widened, TrackId, AutomationTarget)>,
        /// The lanes on the Compressor's Threshold (not widened) and the fader of its track.
        others: Vec<(TrackId, AutomationTarget)>,
        /// The shape, and the Compressor's track.
        kata: KataId,
        compressor: (TrackId, DeviceId),
    }

    /// ⛔ **A project as v0.17.0 left it**: a track per widened device, a lane on every widened
    /// control, one shape stamped on a widened lane AND on two that are not, and a lane drawn twice
    /// so the log holds the first drawing for an undo.
    fn old_project() -> Old {
        let author = AuthorId::new();
        let mut project = Project::new(author, "From v0.17.0", 0);
        let kata = shape();
        let kata_id = kata.id;
        project.commit(ops::set_kata(kata), 1).unwrap();
        let mut lanes = Vec::new();
        let mut others = Vec::new();
        let mut compressor = None;
        let mut types: Vec<&'static str> = WIDENED.iter().map(|row| row.type_id).collect();
        types.dedup();
        for type_id in types {
            let params = if type_id == "compressor" {
                COMPRESSOR_SAVED.to_vec()
            } else {
                Vec::new()
            };
            let held = device(type_id, params);
            let device_id = held.id;
            let mut track = Track::new(TrackKind::Audio, type_id);
            track.chain.devices.push(held);
            let track_id = track.id;
            project.commit(ops::add_track(track), 2).unwrap();
            for row in WIDENED.iter().filter(|row| row.type_id == type_id) {
                let target = AutomationTarget::Device {
                    device: device_id,
                    parameter: row.index,
                };
                // ⚠ Drawn twice: the log keeps the first, flat at a third of the way.
                let first = vec![AutomationPoint {
                    tick: 0,
                    value: 1.0 / 3.0,
                    curve: 0.0,
                }];
                let gesture = ops::set_automation(&project, track_id, target, first);
                project.commit(gesture, 3).unwrap();
                let gesture = ops::set_automation(&project, track_id, target, drawn());
                project.commit(gesture, 4).unwrap();
                lanes.push((*row, track_id, target));
            }
            if type_id == "reverb" {
                let target = AutomationTarget::Device {
                    device: device_id,
                    parameter: 1,
                };
                let gesture =
                    ops::stamp_kata(&project, track_id, target, stamp(kata_id, 4_800, 0.5, 7));
                project.commit(gesture, 5).unwrap();
            }
            if type_id == "compressor" {
                compressor = Some((track_id, device_id));
                // ⚠ The same shape on a control that did not widen, and on the fader.
                for target in [
                    AutomationTarget::Device {
                        device: device_id,
                        parameter: 0,
                    },
                    AutomationTarget::Volume,
                ] {
                    let gesture = ops::set_automation(&project, track_id, target, drawn());
                    project.commit(gesture, 6).unwrap();
                    let gesture =
                        ops::stamp_kata(&project, track_id, target, stamp(kata_id, 960, 0.4, 11));
                    project.commit(gesture, 7).unwrap();
                    others.push((track_id, target));
                }
            }
        }
        Old {
            project,
            lanes,
            others,
            kata: kata_id,
            compressor: compressor.expect("a compressor track"),
        }
    }

    /// ⚠ The manifest a v0.17.0 build wrote: this one's without the key it had not heard of.
    fn as_v0_17_0(project: &Project) -> Vec<u8> {
        let mut value: serde_json::Value =
            serde_json::from_slice(&manifest::write(project, &serde_json::Map::new())).unwrap();
        assert!(value
            .as_object_mut()
            .unwrap()
            .remove("laneRanges")
            .is_some());
        serde_json::to_vec(&value).unwrap()
    }

    /// ⚠ The old project as a v0.17.0 file reads in: its lanes at version 0.
    fn as_read(project: &Project) -> Project {
        let read = manifest::read(&as_v0_17_0(project)).unwrap().project;
        assert_eq!(read.lane_ranges(), 0);
        read
    }

    /// A `.wavelyne` holding `json` as its manifest and nothing else.
    fn file_of(json: Vec<u8>, path: &Path) {
        let mut writer = Writer::new();
        writer.push(ChunkKind::Manifest, 0, json);
        std::fs::write(path, writer.finish()).unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("wavelyne-widened-tests")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn session(journals: Option<PathBuf>) -> Session {
        Session::new(AuthorId::new(), &Template::factory(), 0, journals)
    }

    fn lane(project: &Project, track: TrackId, target: AutomationTarget) -> &AutomationLane {
        project
            .track(track)
            .and_then(|held| held.automation.iter().find(|lane| lane.target == target))
            .expect("the lane is there")
    }

    /// Every tick the lanes are read at: each point, between them, and through the stamps.
    fn ticks() -> impl Iterator<Item = u64> {
        (0..=9_000).step_by(37)
    }

    /// ⛔ **What a lane plays, in the control's own units**, at `tick`.
    fn plays(
        spec: &wavelyne_dsp::device::ParamSpec,
        project: &Project,
        lane: &AutomationLane,
        tick: u64,
    ) -> f64 {
        let travel = value_at_with(lane, project.katas(), tick).expect("automated");
        spec.from_travel(f64::from(travel))
    }

    /// ⛔ The old project's lanes against the opened one's, every widened control at every tick:
    /// through the OLD spec on one side and the new on the other, the same value — a choice the
    /// same choice exactly, a continuous control within float noise.
    fn sounds_as_it_did(old: &Old, opened: &Project) {
        for (row, track, target) in &old.lanes {
            let (was, now) = (
                lane(&old.project, *track, *target),
                lane(opened, *track, *target),
            );
            if row.new.min > row.old.min || row.new.max < row.old.max {
                narrowed_reads_as_it_did(row, &old.project, was, opened, now);
                continue;
            }
            for tick in ticks() {
                let before = plays(&row.old, &old.project, was, tick);
                let after = plays(&row.new, opened, now, tick);
                let name = format!("{}[{}] {} at {tick}", row.type_id, row.index, row.old.id);
                if matches!(row.old.taper, Taper::Stepped) {
                    assert_eq!(
                        before.to_bits(),
                        after.to_bits(),
                        "{name}: choice {before} became {after}"
                    );
                } else {
                    let tolerance = 2e-6 * before.abs().max(row.new.max.abs()).max(1.0);
                    assert!(
                        (before - after).abs() <= tolerance,
                        "{name}: {before} became {after}"
                    );
                }
            }
        }
    }

    /// ⛔ **A narrowed row's lane** (version 2, 2026-12-05: the splits held under 150 Hz or over
    /// 6 kHz, no live patent; version 3, 2026-12-07: a selector's last choices retired, held at
    /// the last one left): every point reads its old value, held at the new end where it was
    /// past it, and every segment whose two ends are both inside the new range plays exactly as it
    /// did. ⚠ A segment that crosses the new end is not split: its far point is held at the end,
    /// so it runs a little differently up to it — the one place a narrowed lane is not exact.
    fn narrowed_reads_as_it_did(
        row: &Widened,
        old: &Project,
        was: &AutomationLane,
        opened: &Project,
        now: &AutomationLane,
    ) {
        let points = drawn();
        let inside = |point: &AutomationPoint| {
            let value = row.old.from_travel(f64::from(point.value));
            (row.new.min..=row.new.max).contains(&value)
        };
        let last = points.last().map_or(0, |point| point.tick);
        for tick in ticks() {
            let before = plays(&row.old, old, was, tick);
            let after = plays(&row.new, opened, now, tick);
            let name = format!("{}[{}] {} at {tick}", row.type_id, row.index, row.old.id);
            assert!(
                (row.new.min..=row.new.max).contains(&after),
                "{name}: {after} is outside the new range"
            );
            let at_point = points.iter().any(|point| point.tick == tick) || tick >= last;
            let in_range = points
                .windows(2)
                .find(|pair| pair[0].tick <= tick && tick <= pair[1].tick)
                .is_some_and(|pair| inside(&pair[0]) && inside(&pair[1]));
            if at_point || in_range {
                let held = before.clamp(row.new.min, row.new.max);
                let tolerance = 2e-6 * held.abs().max(row.new.max.abs()).max(1.0);
                assert!(
                    (held - after).abs() <= tolerance,
                    "{name}: {before} (held {held}) became {after}"
                );
            }
        }
    }

    // ── The tests ─────────────────────────────────────────────────────────────────────────

    #[test]
    fn an_old_project_opens_sounding_as_it_did() {
        // ⛔ The owner's *"so it sounds as it did, proved by a test"*.
        let old = old_project();
        let dir = scratch("opens");
        let path = dir.join("old.wavelyne");
        file_of(as_v0_17_0(&old.project), &path);

        let mut opened = session(None);
        opened.open(&path, 10).unwrap();
        let project = opened.project();
        assert_eq!(project.lane_ranges(), VERSION);
        sounds_as_it_did(&old, project);

        // ⛔ The shape itself is untouched, and so is every lane that did not widen — the fader
        // and the Threshold, stamped with the same shape — to the bit.
        assert_eq!(project.katas(), old.project.katas());
        assert!(project.katas().iter().any(|kata| kata.id == old.kata));
        for (track, target) in &old.others {
            assert_eq!(
                lane(project, *track, *target),
                lane(&old.project, *track, *target)
            );
        }
        // ⛔ And a device's VALUES load as they were saved — the twelve the Compressor had, a
        // short list, every control appended since at its default when the device is built.
        let (track, device) = old.compressor;
        let held = project
            .track(track)
            .and_then(|held| held.chain.devices.iter().find(|each| each.id == device))
            .unwrap();
        assert_eq!(held.params, COMPRESSOR_SAVED);
        assert!(matches!(&held.kind, DeviceKind::Stock { type_id } if type_id == "compressor"));
        // ⚠ Clean: the file means what it always meant, and nothing asks to save it.
        assert!(!opened.summary().dirty);
    }

    #[test]
    fn a_stamp_that_held_at_the_old_ceiling_still_holds_there() {
        // ⛔ The Reverb's Decay stamp runs offset 0.5 + a shape up to 1.0: past the top of the old
        // travel, where it held at 12 s. Read across by its own numbers it would run on towards
        // 100 s; its reach holds it at 12 s, and its shape, shared, is untouched.
        let old = old_project();
        let mut project = as_read(&old.project);
        let moved = read_across(&mut project);
        assert!(
            moved.lanes >= WIDENED.len() && moved.logged > 0,
            "{moved:?}"
        );
        let (row, track, target) = old
            .lanes
            .iter()
            .find(|(row, ..)| row.type_id == "reverb" && row.index == 1)
            .unwrap();
        let read = lane(&project, *track, *target);
        assert_eq!(read.stamps.len(), 1);
        assert!(read.stamps[0].reach.is_some());
        let mut held = 0;
        for tick in 4_800..8_640 {
            let before = plays(
                &row.old,
                &old.project,
                lane(&old.project, *track, *target),
                tick,
            );
            let after = plays(&row.new, &project, read, tick);
            assert!(
                (before - after).abs() < 1e-4 * before.max(1.0),
                "at {tick}: {before} became {after}"
            );
            held += usize::from((before - row.old.max).abs() < 1e-9);
        }
        assert!(
            held > 100,
            "the stamp never reached the old ceiling ({held})"
        );
    }

    #[test]
    fn a_choice_lane_keeps_its_choice() {
        // ⛔ The Guitar Amp's Model, two choices then, twenty-seven now: a lane on "High Gain"
        // stays on "High Gain" (not the eighth amp), and switches where it always did.
        let old = old_project();
        let mut project = as_read(&old.project);
        let _ = read_across(&mut project);
        for (row, track, target) in old
            .lanes
            .iter()
            .filter(|(row, ..)| row.new.choices.len() > row.old.choices.len())
        {
            let (was, now) = (
                lane(&old.project, *track, *target),
                lane(&project, *track, *target),
            );
            for tick in ticks() {
                let before = plays(&row.old, &old.project, was, tick);
                let after = plays(&row.new, &project, now, tick);
                // ⚠ By index: a choice keeps its place, though the Limiter's first three were
                // renamed (their law kept, TASK-624).
                assert_eq!(
                    before.to_bits(),
                    after.to_bits(),
                    "{}[{}] at {tick}: {} became {}",
                    row.type_id,
                    row.index,
                    row.old.choices[before as usize],
                    row.new.choices[after as usize]
                );
            }
        }
        let amp = old
            .lanes
            .iter()
            .find(|(row, ..)| row.type_id == "guitar_amp")
            .unwrap();
        let top = lane(&project, amp.1, amp.2)
            .points
            .iter()
            .map(|point| point.value)
            .fold(0.0, f32::max);
        assert_eq!(
            amp.0.new.from_travel(f64::from(top)),
            1.0,
            "High Gain is still High Gain"
        );
    }

    #[test]
    fn opening_it_twice_migrates_once() {
        let old = old_project();
        let dir = scratch("twice");
        let path = dir.join("old.wavelyne");
        file_of(as_v0_17_0(&old.project), &path);

        // ⛔ Opened, saved, opened again: read across once, never twice.
        let mut first = session(None);
        first.open(&path, 10).unwrap();
        let once = first.project().clone();
        let saved = dir.join("saved.wavelyne");
        first.save_as(&saved, 11).unwrap();
        let mut again = session(None);
        again.open(&saved, 12).unwrap();
        assert_eq!(again.project().lane_ranges(), VERSION);
        for (_, track, target) in &old.lanes {
            assert_eq!(
                lane(again.project(), *track, *target),
                lane(&once, *track, *target)
            );
        }
        sounds_as_it_did(&old, again.project());

        // ⚠ And the old file, opened again unsaved, reads across the same way.
        let mut unsaved = session(None);
        unsaved.open(&path, 13).unwrap();
        for (_, track, target) in &old.lanes {
            assert_eq!(
                lane(unsaved.project(), *track, *target),
                lane(&once, *track, *target)
            );
        }
        // ⚠ A project at this version is not read across at all.
        let mut current = once;
        assert_eq!(read_across(&mut current), LanesRead::default());
    }

    #[test]
    fn a_new_project_is_untouched() {
        // ⛔ Drawn on this build's ranges, saved, opened: every lane exactly as drawn.
        let dir = scratch("new");
        let path = dir.join("new.wavelyne");
        let mut fresh = session(None);
        assert_eq!(fresh.project().lane_ranges(), VERSION);
        let held = device("reverb", Vec::new());
        let target = AutomationTarget::Device {
            device: held.id,
            parameter: 1,
        };
        let mut track = Track::new(TrackKind::Audio, "Reverb");
        track.chain.devices.push(held);
        let track_id = track.id;
        fresh.commit(ops::add_track(track), 1).unwrap();
        let gesture = ops::set_automation(fresh.project(), track_id, target, drawn());
        fresh.commit(gesture, 2).unwrap();
        let drawn_lane = lane(fresh.project(), track_id, target).clone();
        fresh.save_as(&path, 3).unwrap();

        let mut opened = session(None);
        opened.open(&path, 4).unwrap();
        assert_eq!(lane(opened.project(), track_id, target), &drawn_lane);
        assert_eq!(opened.project().lane_ranges(), VERSION);
    }

    #[test]
    fn an_undo_after_opening_puts_back_the_lane_it_had_read_across() {
        // ⛔ Undo is per author, and the author is the same across launches: `Ctrl+Z` straight
        // after the open reverses the last drawing from the session that saved the file. What it
        // puts back is the first drawing — flat at a third of the OLD travel — read across too.
        let old = old_project();
        let dir = scratch("undo");
        let path = dir.join("old.wavelyne");
        file_of(as_v0_17_0(&old.project), &path);
        let author = old.project.log().author();
        let mut opened = Session::new(author, &Template::factory(), 0, None);
        opened.open(&path, 10).unwrap();
        // ⚠ The last thing the old session did was stamp the Compressor's fader; undo back to the
        // first drawing of its Makeup.
        let (row, track, target) = old
            .lanes
            .iter()
            .find(|(row, ..)| row.type_id == "compressor" && row.index == 11)
            .copied()
            .unwrap();
        let mut steps = 0;
        while lane(opened.project(), track, target).points.len() > 1 {
            assert!(
                opened.undo(20 + steps).unwrap().is_some(),
                "nothing left to undo"
            );
            steps += 1;
        }
        let flat = lane(opened.project(), track, target).points[0].value;
        let was = row.old.from_travel(1.0 / 3.0);
        let now = row.new.from_travel(f64::from(flat));
        assert!(
            (was - now).abs() < 1e-4,
            "the undo put back {now} dB where {was} dB was drawn"
        );
    }

    #[test]
    fn a_peer_s_old_snapshot_is_read_across_on_the_way_in() {
        // ⛔ A room's joiner adopts the host's manifest whole: from a v0.17.0 host it is read
        // across like a file.
        let old = old_project();
        let mut guest = session(None);
        let _search = guest.adopt_snapshot(&as_v0_17_0(&old.project)).unwrap();
        assert_eq!(guest.project().lane_ranges(), VERSION);
        sounds_as_it_did(&old, guest.project());
    }

    #[test]
    fn a_recovery_an_older_build_journalled_is_read_across() {
        // ⛔ The journal of a v0.17.0 session that crashed: its snapshot holds the old lanes, and
        // one more track the file never got. Accepted, it is read across like the file.
        let old = old_project();
        let dir = scratch("recovery");
        let journals = dir.join("journals");
        let path = dir.join("old.wavelyne");
        file_of(as_v0_17_0(&old.project), &path);
        let mut crashed = old.project.clone();
        crashed
            .commit(ops::add_track(Track::new(TrackKind::Audio, "Unsaved")), 8)
            .unwrap();
        let crashed = as_read(&crashed);
        {
            let mut journal = wavelyne_project::journal::Journal::open(
                &wavelyne_project::journal::journal_path_in(&journals, &crashed),
            )
            .unwrap();
            journal.snapshot(&crashed).unwrap();
            journal
                .flush(wavelyne_project::journal::FlushReason::Closing)
                .unwrap();
        }
        let mut opened = session(Some(journals));
        opened.open(&path, 10).unwrap();
        assert!(opened.recovery_offer().is_some(), "the crash is offered");
        assert!(opened.accept_recovery());
        assert_eq!(opened.project().lane_ranges(), VERSION);
        assert_eq!(
            opened.project().tracks().len(),
            old.project.tracks().len() + 1
        );
        sounds_as_it_did(&old, opened.project());
    }
}
