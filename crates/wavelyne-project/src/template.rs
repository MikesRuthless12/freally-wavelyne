//! ⛔ **The default session — what `New Project` opens.**
//!
//! **Owner's question, 2026-08-25:** *"Can we save a default arrangement — two
//! audio tracks and two MIDI tracks with custom names, and default plugins on
//! certain tracks — so the whole vocal/drums setup is there before you dig in?"*
//!
//! ⚠ TASK-186's *named* templates and the starter-project browser stay post-1.0.
//! This is the **one** `New Project` opens, and it belongs before 1.0 because FL
//! and Ableton both ship it and a producer who rebuilds the same four tracks
//! every session notices on day one.
//!
//! # ⛔ Never clips and never audio
//!
//! A template that carried somebody's vocal take would put it in **every new
//! session**. [`Template::from_project`] therefore takes the tracks, their
//! names, colours, kinds, routing, groups, device chains, tempo, metre and mixer
//! layout — and nothing else. ⚠ The rule is enforced by construction rather than
//! by a filter somebody has to remember: a `Template` has no field a clip or a
//! source could live in.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{AuthorId, TrackId};
use crate::op::{Edit, OpKind};
use crate::ops;
use crate::project::{
    ApplyError, LoopSpan, Project, ProjectSettings, Scale, TempoCurve, TempoMark, TimeSigMark,
};
use crate::track::{DeviceChain, Track, TrackKind};

/// The session `New Project` opens.
///
/// ⚠ **Its fields are what it is allowed to carry.** See the module note: there
/// is deliberately nowhere here to put a clip or a set of samples.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Template {
    /// What a new project is called before it is saved.
    pub name: String,
    /// The tempo map it starts with.
    pub tempo_map: Vec<TempoMark>,
    /// The time-signature map it starts with.
    pub time_sig_map: Vec<TimeSigMark>,
    /// Where the loop brace starts.
    pub loop_span: LoopSpan,
    /// ⛔ **How far the timeline runs** — TASK-045A.
    ///
    /// ⚠ `serde(default)` and a zero means *"however long a new project opens
    /// at"*. A `default-session.json` written before this field existed must
    /// still open, and FR-010's rule is that a missing field is a missing field
    /// rather than a refusal. See [`Self::open_reporting`].
    #[serde(default)]
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// The project's own settings.
    pub settings: ProjectSettings,
    /// The tracks, in the order they are drawn.
    pub tracks: Vec<TemplateTrack>,
    /// The master chain.
    pub master_chain: DeviceChain,
    /// The master fader, in decibels. ⚠ `serde(default)` — see `length_ticks`.
    #[serde(default)]
    pub master_gain_db: f32,
    /// The master's pan.
    #[serde(default)]
    pub master_pan: f32,
}

/// One track in a [`Template`].
///
/// ⚠ **No `id`.** Ids are minted when the template is opened, because two
/// projects created from one template must not share track identities — a room
/// resolves last-writer-wins **per target**, and two different tracks answering
/// to one id is the collision the whole id scheme exists to prevent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TemplateTrack {
    /// What it carries.
    pub kind: TrackKind,
    /// What the producer called it.
    pub name: String,
    /// Its colour.
    pub color: u32,
    /// How tall it draws.
    pub height: u32,
    /// Its devices. ⚠ Kept even when a plugin is not installed — see
    /// [`Template::open`].
    pub chain: DeviceChain,
    /// Fader position, in decibels.
    pub gain_db: f32,
    /// Pan.
    pub pan: f32,
    /// ⛔ **Its notes are a drum kit's** — the drum grid opens on it and the
    /// stage stands the kit for it. ▶ The owner's screenshot, 2026-10-31: the
    /// factory "Drums" track was a plain MIDI track, and the stage stood a
    /// grand piano for it. ⚠ Defaulted, so a template saved before it reads.
    #[serde(default)]
    pub drum_kit: bool,
    /// Which group it sits in, as an **index into [`Template::tracks`]**.
    ///
    /// ⚠ An index rather than an id, for the same reason there is no `id` field.
    pub parent: Option<usize>,
}

impl Template {
    /// ⛔ **Wavelyne's built-in default** — *Reset to the factory default*.
    ///
    /// ⚠ Two audio tracks and two MIDI tracks, which is the shape the owner
    /// described: a vocal/drums setup already there before you dig in. It is
    /// deliberately plain — a factory default full of opinions is one every
    /// producer has to undo.
    #[must_use]
    pub fn factory() -> Self {
        Self {
            name: "Untitled".to_owned(),
            tempo_map: vec![TempoMark {
                tick: 0,
                bpm: 120.0,
                curve: TempoCurve::Instant,
            }],
            time_sig_map: vec![TimeSigMark {
                tick: 0,
                numerator: 4,
                denominator: 4,
            }],
            loop_span: LoopSpan::default(),
            // ⚠ Zero, which `open` reads as "whatever a new project opens at".
            // Naming a tick count here would fix the factory default's length
            // at one tempo's worth of five minutes.
            length_ticks: 0,
            settings: ProjectSettings {
                // ⚠ **A MODE, not a tick count** — see `ProjectSettings::snap`.
                // It was `snap_ticks: 240`, which is a sixteenth at 960 PPQ in
                // 4/4 and nothing at all in 7/8; the factory default is the
                // adaptive grid, which is what a producer who has not chosen
                // has asked for.
                snap: "adaptive".to_owned(),
                metronome: false,
                //  C major, which is what a producer who has not chosen has
                // asked for: nothing greyed out. See `Scale`.
                scale: Scale::default(),
                // ⛔ **OFF.** ▶ B5-9 is a writing aid a producer turns ON when
                // they want it. A factory project that enforced a key nobody
                // chose would refuse the first accidental somebody played and
                // look like a broken keyboard.
                scale_lock: false,
                // ⛔ **Zero, and it is a real seed rather than "unset".** Every
                // factory project starting at the same seed is the correct
                // default: two producers who have chosen nothing get the same
                // sound, and a re-roll is the deliberate act that changes it.
                seed: 0,
                // ⚠ TASK-866: every strip whole, as the mixer has always opened.
                mixer_view: "full".to_owned(),
                // ⚠ TASK-869: the master's effects play.
                master_effects_off: false,
            },
            tracks: vec![
                plain(TrackKind::Audio, "Vocal", 0x00C8_5A5A),
                plain(TrackKind::Audio, "Guitar", 0x00C8_9B5A),
                TemplateTrack {
                    drum_kit: true,
                    ..plain(TrackKind::Midi, "Drums", 0x005A_9BC8)
                },
                plain(TrackKind::Midi, "Keys", 0x008B_5AC8),
            ],
            master_chain: DeviceChain::default(),
            master_gain_db: 0.0,
            master_pan: 0.0,
        }
    }

    /// ⛔ **Saves the current project as the default** — without its music.
    ///
    /// Takes the arrangement's *shape* and leaves every clip and every source
    /// behind. See the module note for why that is not negotiable.
    #[must_use]
    pub fn from_project(project: &Project) -> Self {
        let order: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();

        let tracks = project
            .tracks()
            .iter()
            .map(|track| TemplateTrack {
                kind: track.kind,
                name: track.name.clone(),
                color: track.color,
                height: track.height,
                chain: track.chain.clone(),
                gain_db: track.gain_db,
                pan: track.pan,
                drum_kit: track.drum_kit,
                parent: track
                    .parent_id
                    .and_then(|parent| order.iter().position(|id| *id == parent)),
            })
            .collect();

        Self {
            name: project.name().to_owned(),
            tempo_map: project.tempo_map().to_vec(),
            time_sig_map: project.time_sig_map().to_vec(),
            loop_span: project.loop_span(),
            length_ticks: project.length_ticks(),
            settings: project.settings().clone(),
            tracks,
            master_chain: project.master_chain().clone(),
            master_gain_db: project.master_gain_db(),
            master_pan: project.master_pan(),
        }
    }

    /// Opens the template as a new project.
    ///
    /// ⛔ **Every field arrives as an `Operation`, like everything else.** A
    /// template that wrote straight into the model would be the one place in the
    /// product where state appeared without a log entry — and undo, the journal
    /// and the ledger would all disagree about how the session started.
    ///
    /// ⛔ **Authored by nobody**, via [`Project::commit_as`] with
    /// [`AuthorId::nil`]. ⚠ **This is the fix for a real bug**: a brand-new
    /// session used to offer *Undo Add track* four times before the producer had
    /// touched anything, so pressing `Ctrl`+`Z` on a fresh project deleted a
    /// track the template had put there — which reads as the application losing
    /// your work rather than as undo working. Undo is per author, so a nil
    /// author is the mechanism already in the tree rather than a new flag.
    ///
    /// ⚠ **A template naming a plugin that is not installed still opens.** The
    /// chain is carried across untouched and the missing device becomes the
    /// named placeholder from TASK-073. A default session that refuses to load
    /// because a plugin moved is a DAW that will not start.
    ///
    /// ⚠ A field that will not apply is **skipped**, not fatal — see
    /// [`Self::open_reporting`]. A damaged `default-session.json` must not stop
    /// Wavelyne starting.
    #[must_use]
    pub fn open(&self, author: AuthorId, created_at: i64) -> Project {
        self.open_reporting(author, created_at).0
    }

    /// [`Self::open`], and what it could not apply.
    ///
    /// ⚠ **Separate so the errors are not silently dropped.** They used to be —
    /// three `let _ =` calls — and the failure mode was a producer's own default
    /// session opening with a track quietly missing.
    #[must_use]
    pub fn open_reporting(&self, author: AuthorId, created_at: i64) -> (Project, Vec<ApplyError>) {
        let mut project = Project::new(author, self.name.clone(), created_at);
        let mut refused = Vec::new();

        // ⚠ The header first: a track cannot name a group that is not there
        // yet, and the tempo map is what the scheduler reads for everything.
        let mut header: Vec<(OpKind, Vec<Edit>)> = Vec::new();
        if !self.tempo_map.is_empty() {
            header.push(ops::set_tempo_map(self.tempo_map.clone()));
        }
        if !self.time_sig_map.is_empty() {
            header.push(ops::set_time_sig_map(self.time_sig_map.clone()));
        }
        header.push(ops::set_settings(self.settings.clone()));
        if !self.master_chain.devices.is_empty() {
            header.push(ops::set_master_chain(self.master_chain.clone()));
        }
        if self.loop_span.enabled || self.loop_span.end > 0 {
            header.push(ops::set_loop(
                self.loop_span.start,
                self.loop_span.end,
                self.loop_span.enabled,
            ));
        }
        // ⚠ Only when the template names one. A zero means "whatever a new
        // project opens at", and committing a zero would be refused as shorter
        // than a bar — which `open_reporting` would then report as a damaged
        // template on every launch.
        if self.length_ticks > 0 {
            header.push(ops::set_length(self.length_ticks));
        }
        // ⚠ Committed unconditionally rather than "only when not unity", so a
        // producer whose default session sits at −3 dB gets −3 dB. A gesture
        // that changes nothing is not recorded anyway — `commit` says so.
        header.push(ops::set_master_gain(self.master_gain_db));
        header.push(ops::set_master_pan(self.master_pan));

        for gesture in header {
            if let Err(error) = project.commit_as(AuthorId::nil(), gesture, created_at) {
                refused.push(error);
            }
        }

        for (track, _) in self.tracks_with_ids() {
            if let Err(error) =
                project.commit_as(AuthorId::nil(), ops::add_track(track), created_at)
            {
                refused.push(error);
            }
        }

        (project, refused)
    }

    /// The tracks this template would create, with the ids they would get.
    ///
    /// ⛔ **The single place a `TemplateTrack` becomes a `Track`.** [`Self::open`]
    /// and [`Self::edits`] both read it, so a test that asserts over the edits is
    /// asserting over the real path rather than over a reimplementation of it —
    /// ⚠ which is what it used to be, and it dropped five of the eight fields.
    ///
    /// ⚠ **Ids are minted here, not stored**, because two projects created from
    /// one template must not share track identities: last-writer-wins resolves
    /// per target, and two different tracks answering to one id is the collision
    /// the whole id scheme exists to prevent.
    fn tracks_with_ids(&self) -> Vec<(Track, usize)> {
        let ids: Vec<TrackId> = self.tracks.iter().map(|_| TrackId::new()).collect();

        self.tracks
            .iter()
            .enumerate()
            .map(|(index, wanted)| {
                let mut track = Track::new(wanted.kind, wanted.name.clone());
                track.id = ids[index];
                track.color = wanted.color;
                track.height = wanted.height;
                track.chain = wanted.chain.clone();
                track.gain_db = wanted.gain_db;
                track.pan = wanted.pan;
                track.drum_kit = wanted.drum_kit;
                track.parent_id = wanted.parent.and_then(|parent| ids.get(parent).copied());
                // ⛔ Never armed and never monitoring, whatever the template
                // says. A new session that opens with an input live in front of
                // the monitors feeds back before anybody has touched anything.
                track.armed = false;
                track.monitor = false;
                (track, index)
            })
            .collect()
    }

    /// Every edit this template would produce, for a caller that wants to
    /// inspect them before committing.
    ///
    /// ⚠ Used by the test that proves a template carries no clip. It reads
    /// [`Self::tracks_with_ids`], which is the same function [`Self::open`]
    /// reads — so the guarantee is over the real path.
    #[must_use]
    pub fn edits(&self) -> Vec<Edit> {
        self.tracks_with_ids()
            .into_iter()
            .flat_map(|(track, _)| ops::add_track(track).1)
            .collect()
    }
}

impl Default for Template {
    fn default() -> Self {
        Self::factory()
    }
}

fn plain(kind: TrackKind, name: &str, color: u32) -> TemplateTrack {
    TemplateTrack {
        kind,
        name: name.to_owned(),
        color,
        height: crate::track::DEFAULT_TRACK_HEIGHT,
        chain: DeviceChain::default(),
        gain_db: 0.0,
        pan: 0.0,
        drum_kit: false,
        parent: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::ClipContent;
    use crate::id::MidiSourceId;
    use crate::source::MidiSource;
    use crate::Value;

    fn a_working_session() -> Project {
        let author = AuthorId::new();
        let mut project = Project::new(author, "My song", 0);

        let track = Track::new(TrackKind::Midi, "Drums");
        let track_id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();
        project
            .commit(ops::set_track_gain(track_id, -3.0), 2)
            .unwrap()
            .unwrap();

        let pattern = MidiSource::empty("Verse", 3840);
        let pattern_id = pattern.id;
        project
            .commit(ops::add_midi_source(pattern), 3)
            .unwrap()
            .unwrap();
        project
            .commit(
                ops::place_pattern(track_id, pattern_id, 0, 3840, "Verse 1"),
                4,
            )
            .unwrap()
            .unwrap();
        project.commit(ops::set_tempo(142.0), 5).unwrap().unwrap();
        project
    }

    #[test]
    fn the_factory_default_is_two_audio_and_two_midi_tracks() {
        // ⚠ The shape the owner described: a vocal/drums setup already there.
        let template = Template::factory();
        let audio = template
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Audio)
            .count();
        let midi = template
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Midi)
            .count();
        assert_eq!((audio, midi), (2, 2));
    }

    /// ⛔⛔ **THE FACTORY "DRUMS" TRACK IS A DRUM TRACK** — the owner's screenshot, 2026-10-31:
    /// the stage stood a grand piano for it, because it was a plain MIDI track.
    #[test]
    fn the_factory_drums_track_opens_as_a_drum_kit() {
        let project = Template::factory().open(AuthorId::new(), 0);
        let tracks = project.tracks();
        let drums = tracks
            .iter()
            .find(|track| track.name == "Drums")
            .expect("the factory has a Drums track");
        assert!(
            drums.drum_kit,
            "⛔⛔ the factory Drums track opened as a plain MIDI track, so the stage stood a piano"
        );
        assert!(
            tracks
                .iter()
                .filter(|track| track.name != "Drums")
                .all(|track| !track.drum_kit),
            "⛔ another factory track was flagged a drum kit"
        );
    }

    /// ⛔ A saved default keeps a drum track's flag, and one saved before the flag reads `false`.
    #[test]
    fn a_saved_default_keeps_its_drum_tracks() {
        let mut project = Template::factory().open(AuthorId::new(), 0);
        let saved = Template::from_project(&project);
        assert!(
            saved.tracks.iter().any(|track| track.drum_kit),
            "⛔⛔ saving the default dropped the Drums track's flag"
        );
        let mut old = serde_json::to_value(&saved).expect("a template serialises");
        for track in old["tracks"].as_array_mut().expect("tracks") {
            track.as_object_mut().expect("a track").remove("drumKit");
        }
        let read: Template = serde_json::from_value(old).expect("an old template still reads");
        assert!(read.tracks.iter().all(|track| !track.drum_kit));
        project = read.open(AuthorId::new(), 0);
        assert!(project.tracks().iter().all(|track| !track.drum_kit));
    }

    #[test]
    fn a_template_never_carries_a_clip_or_any_audio() {
        // ⛔ The rule that would put somebody's vocal take in every new session.
        // ⚠ Asserted over the *edits*, because that is the whole of what a
        // template can do to a project — a filter that missed a case would show
        // up here rather than on somebody's next take.
        let session = a_working_session();
        assert_eq!(session.clip_count(), 1);
        assert_eq!(session.midi_sources().count(), 1);

        let template = Template::from_project(&session);
        for edit in template.edits() {
            assert!(
                !matches!(
                    edit.after,
                    Value::Clip(_) | Value::MidiSource(_) | Value::AudioSource(_) | Value::Note(_)
                ),
                "a template produced {:?}",
                edit.after
            );
        }

        let fresh = template.open(AuthorId::new(), 0);
        assert_eq!(fresh.clip_count(), 0);
        assert_eq!(fresh.midi_sources().count(), 0);
        assert_eq!(fresh.audio_sources().count(), 0);
    }

    #[test]
    fn a_template_carries_every_field_it_stores() {
        // ⛔ **The bug this test exists for.** `ProjectField` covered five
        // scalars and nothing else, so no operation could change the tempo map,
        // the metre, the settings or the master chain — and `open` silently
        // dropped all four. `Template::factory()`s own snap grid never
        // reached a new project, and the round-trip test passed anyway because
        // it only ever compared the template with itself.
        let mut template = Template::factory();
        template.tempo_map = vec![
            TempoMark {
                tick: 0,
                bpm: 96.0,
                curve: TempoCurve::Instant,
            },
            TempoMark {
                tick: 3840 * 8,
                bpm: 174.0,
                curve: TempoCurve::Linear,
            },
        ];
        template.time_sig_map = vec![TimeSigMark {
            tick: 0,
            numerator: 7,
            denominator: 8,
        }];
        template.settings = ProjectSettings {
            snap: "sixteenth".to_owned(),
            metronome: true,
            scale: Scale {
                root: 9,
                kind: crate::project::ScaleKind::Minor,
            },
            // ⚠ B5-9's lock ON, so a template that carries one is exercised.
            scale_lock: true,
            seed: 0xDEAD_BEEF,
            // ⚠ TASK-866: the view that is not the default, so it is carried.
            mixer_view: "simple".to_owned(),
            // ⚠ TASK-869: held off, which is not the default, so it is carried.
            master_effects_off: true,
        };
        template.master_chain = DeviceChain {
            devices: vec![crate::track::Device {
                id: crate::id::DeviceId::new(),
                kind: crate::track::DeviceKind::Stock {
                    type_id: "limiter".to_owned(),
                },
                domain: crate::track::Domain::Audio,
                enabled: true,
                state: Vec::new(),
                params: Vec::new(),
                samples: Vec::new(),
                group: None,
                preset_name: None,
                latency_samples: 0,
            }],
        };

        let (project, refused) = template.open_reporting(AuthorId::new(), 0);
        assert!(refused.is_empty(), "a template was refused: {refused:?}");

        assert_eq!(project.tempo_map(), template.tempo_map.as_slice());
        assert_eq!(project.time_sig_map(), template.time_sig_map.as_slice());
        assert_eq!(project.settings(), &template.settings);
        assert_eq!(project.master_chain(), &template.master_chain);
        assert_eq!(project.track_count(), 4);
    }

    #[test]
    fn the_factory_defaults_own_snap_grid_reaches_a_new_project() {
        // ⚠ The concrete symptom, named so a regression is obvious.
        let project = Template::factory().open(AuthorId::new(), 0);
        assert_eq!(project.settings().snap, "adaptive");
    }

    #[test]
    fn a_template_field_that_will_not_apply_is_reported_rather_than_swallowed() {
        // ⛔ The errors used to be three `let _ =` calls, and the failure mode
        // was a producer's own default session opening with a track quietly
        // missing.
        let mut template = Template::factory();
        template.tracks[0].name = "x".repeat(crate::op::MAX_NAME_LEN + 1);

        let (project, refused) = template.open_reporting(AuthorId::new(), 0);
        assert_eq!(refused.len(), 1, "{refused:?}");
        // ⚠ And the rest of the session still opened.
        assert_eq!(project.track_count(), 3);
    }

    #[test]
    fn a_template_carries_the_shape_of_the_arrangement() {
        let session = a_working_session();
        let template = Template::from_project(&session);
        let fresh = template.open(AuthorId::new(), 100);

        assert_eq!(fresh.track_count(), 1);
        assert_eq!(fresh.tracks()[0].name, "Drums");
        assert_eq!(fresh.tracks()[0].kind, TrackKind::Midi);
        assert!((fresh.tracks()[0].gain_db - (-3.0)).abs() < f32::EPSILON);
        assert!((fresh.tempo() - 142.0).abs() < f64::EPSILON);
    }

    #[test]
    fn two_projects_from_one_template_share_no_track_identity() {
        // ⛔ Two different tracks answering to one id is the collision the whole
        // id scheme exists to prevent — and a template is exactly where it would
        // arrive, because the same shape is opened over and over.
        let template = Template::factory();
        let a = template.open(AuthorId::new(), 0);
        let b = template.open(AuthorId::new(), 0);

        let theirs: Vec<TrackId> = b.tracks().iter().map(|t| t.id).collect();
        for track in a.tracks() {
            assert!(
                !theirs.contains(&track.id),
                "two sessions share {}",
                track.id
            );
        }
    }

    #[test]
    fn every_track_a_template_opens_arrives_as_an_operation() {
        // ⛔ Otherwise a template would be the one place state appears without a
        // log entry, and undo, the journal and the ledger would disagree about
        // how the session started.
        let project = Template::factory().open(AuthorId::new(), 0);
        assert_eq!(project.track_count(), 4);
        assert!(project.log().len() >= 4);
        assert_eq!(
            project
                .log()
                .operations()
                .iter()
                .filter(|op| op.kind == crate::OpKind::AddTrack)
                .count(),
            4
        );
    }

    #[test]
    fn a_template_never_opens_with_an_armed_or_monitoring_track() {
        // ⛔ A new session that opens with an input live in front of the
        // monitors feeds back before anybody has touched anything.
        let mut template = Template::factory();
        template.tracks[0].name = "Vocal".to_owned();
        let project = template.open(AuthorId::new(), 0);
        for track in project.tracks() {
            assert!(!track.armed, "{} opened armed", track.name);
            assert!(!track.monitor, "{} opened monitoring", track.name);
        }
    }

    #[test]
    fn a_template_naming_a_plugin_that_is_not_installed_still_opens() {
        // ⚠ TASK-041A, verbatim: a default session that refuses to load because
        // a plugin moved is a DAW that will not start. The chain is carried
        // across untouched and the missing device becomes a placeholder later.
        use crate::track::{Device, DeviceKind, Domain, PluginIdentity};

        let mut template = Template::factory();
        template.tracks[2].chain = DeviceChain {
            devices: vec![Device {
                id: crate::id::DeviceId::new(),
                kind: DeviceKind::Vst3 {
                    identity: PluginIdentity {
                        uid: "not-installed-anywhere".to_owned(),
                        name: "Some Compressor".to_owned(),
                        vendor: "Somebody".to_owned(),
                        version: "2.1".to_owned(),
                    },
                },
                domain: Domain::Audio,
                enabled: true,
                state: vec![1, 2, 3],
                params: Vec::new(),
                samples: Vec::new(),
                group: None,
                preset_name: Some("Vocal bus".to_owned()),
                latency_samples: 64,
            }],
        };

        let project = template.open(AuthorId::new(), 0);
        assert_eq!(project.track_count(), 4);

        let carried = &project.tracks()[2].chain;
        assert_eq!(carried.devices.len(), 1);
        assert_eq!(carried.devices[0].state, vec![1, 2, 3]);
        assert_eq!(carried.devices[0].preset_name.as_deref(), Some("Vocal bus"));
    }

    #[test]
    fn a_template_round_trips_through_its_own_serialisation() {
        // ⚠ It is written to disk beside the preferences, so the shape has to
        // survive a save like everything else.
        let template = Template::from_project(&a_working_session());
        let text = serde_json::to_string(&template).unwrap();
        let back: Template = serde_json::from_str(&text).unwrap();
        assert_eq!(back, template);
    }

    #[test]
    fn a_group_survives_as_a_group() {
        // ⚠ The reason `parent` is an index: a template has no ids to point at.
        let mut session = Project::new(AuthorId::new(), "Grouped", 0);
        let group = Track::new(TrackKind::Group, "Drum bus");
        let group_id = group.id;
        session.commit(ops::add_track(group), 1).unwrap().unwrap();

        let mut child = Track::new(TrackKind::Audio, "Kick");
        child.parent_id = Some(group_id);
        session.commit(ops::add_track(child), 2).unwrap().unwrap();

        let template = Template::from_project(&session);
        assert_eq!(template.tracks[1].parent, Some(0));

        let fresh = template.open(AuthorId::new(), 0);
        let tracks = fresh.tracks();
        assert_eq!(tracks[1].parent_id, Some(tracks[0].id));
    }

    #[test]
    fn a_pattern_in_the_session_is_not_a_pattern_in_the_template() {
        // ⚠ Belt and braces on the "never audio" rule: a `MidiSource` is
        // material, and material is music.
        let session = a_working_session();
        let template = Template::from_project(&session);
        let text = serde_json::to_string(&template).unwrap();
        assert!(!text.contains("Verse"), "{text}");
        assert!(!text.contains("midiSources"), "{text}");
        let _ = MidiSourceId::new();
        let _ = ClipContent::Midi {
            source_id: MidiSourceId::nil(),
            transpose_semis: 0,
        };
    }
}
