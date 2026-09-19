//! ⛔⛔ **§ F-29's GATE: "track count, lengths and tempo map all match the
//! project."**
//!
//! ▶ *"A collaborator without Wavelyne must never be stuck."* This drives the real
//! `wavelyne_app::companion::export` — the function the Tauri command calls — into a
//! temporary folder and then reads back what a producer would actually receive.
//!
//! ⚠ **It reads the FILES, not the return value.** A report saying "12 stems"
//! over a folder holding four is exactly the kind of confident-and-wrong number
//! this project keeps finding, so every count here is taken from `read_dir`.

use std::sync::Arc;

use wavelyne_app::companion;
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::Mixer;
use wavelyne_audio::notes::NoteBank;
use wavelyne_audio::player::PlayerBank;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId};

// ⚠ An integration test binary links the whole crate's dependency list.
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_midiex as _;
use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

const RATE: u32 = 48_000;

fn note(start_tick: u64, length_ticks: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
        velocity: 100,
        release_velocity: 64,
        // ⚠ B5-2/B5-3: a fixture note plays every time, at the
        // velocity it was written at — see `ops::note`.
        chance: 100,
        velocity_deviation: 0,
        channel: 0,
        author: AuthorId::nil(),
    }
}

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

struct Rig {
    project: Project,
    mixer: Mixer,
    projection: Projection,
    playback: Playback,
    players: Arc<PlayerBank>,
    notes: Arc<NoteBank>,
}

impl Rig {
    /// `tracks` MIDI parts, each one bar of quarter notes with an instrument.
    fn new(tracks: usize) -> Self {
        let mut project = Project::new(AuthorId::nil(), "Cold Iron", 0);
        let ppq = u64::from(project.ppq());
        let length = ppq * 4;

        for index in 0..tracks {
            let track = Track::new(TrackKind::Midi, format!("Part {}", index + 1));
            let id = track.id;
            commit(&mut project, ops::add_track(track), 1);

            let pitch = 48 + u8::try_from(index).unwrap_or(0) * 7;
            let mut source = MidiSource::empty(format!("Part {}", index + 1), length);
            for beat in 0..4 {
                let one = note(beat * ppq, ppq * 3 / 4, pitch);
                source.notes.insert(one.id, one);
            }
            let source_id = source.id;
            commit(&mut project, ops::add_midi_source(source), 2);
            commit(
                &mut project,
                ops::place_pattern(id, source_id, 0, length, "Verse"),
                3,
            );

            let Some(track) = project.track(id) else {
                panic!("the track vanished after it was added");
            };
            let instrument = Device {
                id: wavelyne_project::id::DeviceId::new(),
                kind: DeviceKind::Stock {
                    type_id: "factory.grandpiano".to_owned(),
                },
                domain: Domain::Instrument,
                enabled: true,
                params: Vec::new(),
                group: None,
                preset_name: None,
                state: Vec::new(),
                latency_samples: 0,
                samples: Vec::new(),
            };
            match wavelyne_project::chain::add_device(track, instrument, 0) {
                Ok(gesture) => commit(&mut project, gesture, 4),
                Err(refusal) => panic!("the chain refused an instrument: {refusal:?}"),
            }
        }

        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let mut playback = Playback::new(RATE);
        playback.reproject(&project);
        let slots = playback.slots_needed().max(1);
        projection.wire_streams(&project, &mut mixer, &playback);

        Self {
            project,
            mixer,
            projection,
            playback,
            players: Arc::new(PlayerBank::new(slots)),
            notes: Arc::new(NoteBank::new(slots)),
        }
    }

    fn export(&mut self, into: &std::path::Path) -> companion::CompanionReport {
        self.export_watching(into).0
    }

    /// ⛔ **The export, plus every progress frame it reported** — TASK-097A.
    ///
    /// ⚠ Collected rather than ignored, because *"nothing ever produced a
    /// `Bouncing`"* is exactly the state this whole mechanism was in for two
    /// phases: built, unit-tested, and connected to nothing.
    fn export_watching(
        &mut self,
        into: &std::path::Path,
    ) -> (
        companion::CompanionReport,
        Vec<wavelyne_app::exporting::Bouncing>,
    ) {
        self.export_with(into, &wavelyne_app::exporting::ExportSettings::default())
    }

    /// ⛔⛔ **The same export, told what the producer chose in Settings.**
    ///
    /// ▶ `ExportSettings` existed, was sanitised, had `chosen_format`,
    /// `dither_applies` and `stem_name` — and **nothing in the product ever
    /// constructed one**. The only export hard-coded 24-bit WAV and its own
    /// numbering. ⚠ The default settings ARE 24-bit WAV, which is why every
    /// case written before this one still passes unchanged.
    fn export_with(
        &mut self,
        into: &std::path::Path,
        settings: &wavelyne_app::exporting::ExportSettings,
    ) -> (
        companion::CompanionReport,
        Vec<wavelyne_app::exporting::Bouncing>,
    ) {
        let seen = std::cell::RefCell::new(Vec::new());
        let done = companion::export(
            &self.project,
            &self.mixer,
            &mut self.playback,
            &self.players,
            &self.notes,
            &self.projection,
            RATE,
            into,
            settings,
            &|progress| seen.borrow_mut().push(progress),
        );
        match done {
            Ok(report) => (report, seen.into_inner()),
            Err(error) => panic!("the companion export refused: {error}"),
        }
    }
}

/// A folder nobody else is using.
fn temp(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("wavelyne-companion-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn files_in(dir: &std::path::Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

#[test]
fn the_folder_holds_a_stem_per_track_a_midi_per_part_and_the_documents() {
    // ⛔ § F-29's own gate: "track count, lengths and tempo map all match."
    let into = temp("shape");
    let mut rig = Rig::new(3);
    let report = rig.export(&into);

    let stems = files_in(&into.join("stems"));
    assert_eq!(stems.len(), 3, "expected a stem per track, found {stems:?}");
    // ⚠ Numbered so a folder listing sorts the way the arrangement reads.
    assert!(
        stems[0].starts_with("01-"),
        "the stems are not numbered: {stems:?}"
    );
    assert!(stems[0].ends_with(".wav"), "a stem is not a WAV: {stems:?}");

    let midi = files_in(&into.join("midi"));
    assert_eq!(
        midi.len(),
        3,
        "expected a MIDI file per part, found {midi:?}"
    );

    let root = files_in(&into);
    assert!(
        root.contains(&"README.txt".to_owned()),
        "no README: {root:?}"
    );
    assert!(
        root.contains(&"tempo-map.txt".to_owned()),
        "no tempo map: {root:?}"
    );
    assert!(
        root.iter().any(|name| name.ends_with(".mid")),
        "the combined type-1 file is missing: {root:?}"
    );

    // ⛔ And the REPORT agrees with the disk. A count that disagrees with what
    // was written is the confident-and-wrong number this file exists to catch.
    assert_eq!(report.stems, 3);
    assert_eq!(report.midi, 3);

    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn every_stem_is_the_same_length_so_they_line_up_at_bar_one() {
    // ⛔ § F-29: "one per track, full length". A collaborator drops them all at
    // bar 1 and expects them to line up; a stem trimmed to its own content would
    // put every part in the wrong place.
    let into = temp("length");
    let mut rig = Rig::new(2);
    rig.export(&into);

    let mut sizes = Vec::new();
    for name in files_in(&into.join("stems")) {
        let path = into.join("stems").join(&name);
        let Ok(meta) = std::fs::metadata(&path) else {
            panic!("{name} was reported but is not on disk");
        };
        assert!(
            meta.len() > 1_000,
            "{name} is {} bytes — too small to be audio",
            meta.len()
        );
        sizes.push(meta.len());
    }
    assert!(sizes.len() >= 2);
    assert!(
        sizes.windows(2).all(|pair| pair[0] == pair[1]),
        "the stems are different lengths: {sizes:?}"
    );

    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn a_muted_track_is_rendered_and_named_rather_than_silently_omitted() {
    // ⛔⛔ § F-29: "Never silently omit a muted or frozen track; render it and
    // label it." ⚠ `audible_with` puts mute BEFORE solo, so the obvious
    // implementation hands over a correctly-named, correctly-lengthed SILENT
    // file — which is omitting it in the worst way, because the file looks right.
    let into = temp("muted");
    let mut rig = Rig::new(2);

    // Mute the first part on the mixer, the way a producer would.
    let first = rig.project.tracks()[0].id;
    let Some(channel) = rig.projection.channel_of(first) else {
        panic!("the first track has no channel");
    };
    // ⚠ Written through the channel directly, the way `mixer.rs`'s own tests do.
    // ⛔ There is deliberately no `set_mute` setter: `Channel::mute` is DERIVED
    // from a project op (`mixer_set_mute` commits `TrackField::Muted` and
    // reprojects), and a public setter beside it would be a seventh way to write
    // a field whose authority is the project.
    match rig.mixer.get_mut(channel) {
        Some(strip) => strip.mute = true,
        None => panic!("the first track has no channel to mute"),
    }

    let report = rig.export(&into);

    // ⛔ The stem still exists...
    let stems = files_in(&into.join("stems"));
    assert_eq!(
        stems.len(),
        2,
        "a muted track was dropped from the export: {stems:?}"
    );

    // ...and the producer is TOLD which parts were muted, in the report and in
    // the README, so nobody is surprised by what a collaborator can hear.
    assert_eq!(
        report.rendered_muted.len(),
        1,
        "the muted part was not reported: {:?}",
        report.rendered_muted
    );
    let Ok(readme) = std::fs::read_to_string(into.join("README.txt")) else {
        panic!("no README to read");
    };
    assert!(
        readme.contains("MUTED PARTS"),
        "the README does not mention the muted part"
    );

    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn the_readme_says_that_plugins_are_missing() {
    // ⛔⛔ THE HONEST PARAGRAPH, GATED. `bounce` passes `NoVoices`, so every stem
    // is rendered without any VST 3 or CLAP on the session. That is a real limit
    // of the export path, and a collaborator receiving a part that does not sound
    // like it did must be told why rather than left to wonder.
    let into = temp("readme");
    let mut rig = Rig::new(1);
    rig.export(&into);

    let Ok(readme) = std::fs::read_to_string(into.join("README.txt")) else {
        panic!("no README to read");
    };
    assert!(
        readme.contains("Plug-ins"),
        "the README does not say that plug-ins are missing"
    );
    assert!(
        readme.contains("WHAT IS NOT HERE"),
        "the README has no section saying what is absent"
    );

    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn the_tempo_map_carries_the_projects_own_tempo() {
    // ⛔ § F-29: "a tempo map". A collaborator lining this up against a grid
    // needs the real figure, not a default.
    let into = temp("tempo");
    let mut rig = Rig::new(1);
    rig.export(&into);

    let Ok(map) = std::fs::read_to_string(into.join("tempo-map.txt")) else {
        panic!("no tempo map to read");
    };
    let expected = rig.project.tempo_map().first().map_or(120.0, |m| m.bpm);
    assert!(
        map.contains(&format!("{expected:.2}")),
        "the tempo map does not carry {expected:.2} BPM:\n{map}"
    );
    assert!(
        map.contains("Time signatures"),
        "the tempo map has no time-signature section"
    );

    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn a_project_name_cannot_escape_the_folder_the_producer_chose() {
    // ⛔⛔ **THE SECURITY REVIEW FOUND THIS, AND THE TEST BELOW COULD NOT.**
    //
    // ▶ `a_track_named_with_slashes_does_not_escape_the_folder` drives *track*
    // names — and it hands `export` an `into` path it built itself. The one line
    // that derived `into` from attacker text lived in `main.rs`, outside its
    // reach: `chosen.join(format!("{}.wavelyne.export", copy.name()))`, with the
    // project name **raw**.
    //
    // ⚠ **The project name is attacker text.** `room_adopt_snapshot` takes a
    // snapshot straight from the page; `Project::shared` clears `path`,
    // `embedded` and `peaks_chunk` but not `name`; and the only constraint
    // anywhere is a 512-byte length cap.
    //
    // ⛔ **On Windows `join` does not merely append.** An absolute or
    // drive-prefixed name REPLACES the folder the producer picked in the native
    // dialog — so `\\host\share\loot` would have opened an SMB session to a
    // machine the attacker names and written the producer's rendered stems onto
    // it. Every shape below is driven, not reasoned about.
    let chosen = temp("folder-escape");

    for hostile in [
        "../../evil",
        "..\\..\\evil",
        "a/b",
        "a\\b",
        "C:\\Windows\\Temp\\loot",
        "\\\\attacker.example\\share\\loot",
        "C:relative",
        "\\Windows\\loot",
        "..",
        ".",
        "",
        "   ",
        "CON",
        "nul",
    ] {
        let project = Project::new(AuthorId::nil(), hostile, 0);
        let folder = companion::folder_in(&chosen, &project);

        // ⛔ **It is INSIDE the chosen folder**, whatever the name said.
        assert_eq!(
            folder.parent(),
            Some(chosen.as_path()),
            "the name {hostile:?} moved the export out of the chosen folder: {folder:?}"
        );

        // ⛔ **And the leaf is ONE component** — not a path that
        // `create_dir_all` would walk.
        let leaf = folder
            .file_name()
            .unwrap_or_else(|| panic!("{hostile:?} produced no leaf at all: {folder:?}"));
        let leaf = leaf.to_string_lossy();
        assert!(
            !leaf.contains('/') && !leaf.contains('\\') && !leaf.contains(".."),
            "the name {hostile:?} left a path in the leaf: {leaf:?}"
        );
        assert!(
            leaf.ends_with(".wavelyne.export"),
            "the name {hostile:?} lost the suffix: {leaf:?}"
        );
        assert_eq!(
            std::path::Path::new(&*leaf).components().count(),
            1,
            "the name {hostile:?} made the leaf more than one component: {leaf:?}"
        );
    }

    // ⚠ **Anti-vacuity: an ordinary name still reads as itself.** A scrub that
    // returned a constant would pass every assertion above.
    let ordinary = Project::new(AuthorId::nil(), "Night Drive", 0);
    let folder = companion::folder_in(&chosen, &ordinary);
    assert_eq!(
        folder
            .file_name()
            .map(|leaf| leaf.to_string_lossy().into_owned()),
        Some("Night Drive.wavelyne.export".to_owned()),
        "a perfectly good project name was mangled"
    );
}

#[test]
fn a_track_named_with_slashes_does_not_escape_the_folder() {
    // ⛔ Track names are free text and travel to somebody else's machine. A part
    // called "../../etc/passwd" must become a file inside `stems/`, not a path.
    let into = temp("names");
    let mut rig = Rig::new(1);
    let first = rig.project.tracks()[0].id;
    commit(
        &mut rig.project,
        ops::rename_track(first, "../../evil: name?"),
        9,
    );
    rig.export(&into);

    let stems = files_in(&into.join("stems"));
    assert_eq!(stems.len(), 1, "the renamed part did not land: {stems:?}");
    assert!(
        !stems[0].contains(".."),
        "a track name escaped into the file name: {stems:?}"
    );
    assert!(
        !stems[0].contains('/') && !stems[0].contains('\\'),
        "a track name became a path: {stems:?}"
    );

    let _ = std::fs::remove_dir_all(&into);
}

// ── ⛔⛔ The progress a long export reports — TASK-097A ─────────────────────

#[test]
fn the_export_reports_progress_and_the_denominator_is_right_from_the_first_frame() {
    // ▶ **The gate for a mechanism that had no producer for two phases.**
    // `Bouncing` existed, its arithmetic was unit-tested on both sides of the
    // seam, and nothing in the product ever built one.
    let mut session = Rig::new(3);
    let folder = temp("progress");
    let (report, seen) = session.export_watching(&folder);

    assert!(
        !seen.is_empty(),
        "the export reported no progress at all — which is the state this whole          mechanism was in when it was found"
    );

    // ⛔ **The denominator is known before the first file.** A bar whose total
    // arrives late reads as a job that keeps getting longer.
    let files = seen[0].files;
    assert!(
        files > 0,
        "the first frame must already know how many files"
    );
    assert!(
        seen.iter().all(|at| at.files == files),
        "the denominator moved during the export: {seen:?}"
    );
    assert!(
        files >= report.stems,
        "every stem written must be counted in the total"
    );

    // ⚠ **1-based, and never past the end.** `0` is how the courier says
    // nothing is running, so a frame that used it would blank the bar mid-job.
    assert!(
        seen.iter().all(|at| at.file >= 1 && at.file <= files),
        "a frame named a file outside 1..={files}: {seen:?}"
    );
    assert!(
        seen.iter().all(wavelyne_app::exporting::Bouncing::running),
        "every reported frame must read as running"
    );

    // ⛔ **It goes forwards.** A bar that went backwards would read as an
    // export that restarted.
    let mut furthest = 0.0_f64;
    for at in &seen {
        let overall = at.overall_fraction();
        assert!(
            overall + 1e-9 >= furthest,
            "the overall figure went backwards at {at:?}"
        );
        furthest = overall;
    }

    // ⚠ **And it reaches the end**, rather than stopping at the last stem and
    // leaving a bar that never fills.
    assert!(
        furthest > 0.99,
        "the export finished at {furthest:.3} of itself"
    );

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_frame_names_the_file_it_is_actually_writing() {
    // ⚠ **The stems come first and the MIDI after**, which is the order the
    // folder is written in — so a frame's `file` climbs monotonically and the
    // stems occupy the first `report.stems` positions.
    let mut session = Rig::new(3);
    let folder = temp("order");
    let (report, seen) = session.export_watching(&folder);

    let mut previous = 0_u32;
    for at in &seen {
        assert!(
            at.file >= previous,
            "the file number went backwards, so the bar would jump back: {seen:?}"
        );
        previous = at.file;
    }
    assert!(
        seen.iter().any(|at| at.file == report.stems),
        "no frame named the last stem"
    );

    let _ = std::fs::remove_dir_all(&folder);
}

// ── SETTINGS ▸ EXPORT, WHICH REACHED NOTHING ─────────────────────────────────

/// The settings a producer would have after choosing everything in the panel.
fn chosen() -> wavelyne_app::exporting::ExportSettings {
    wavelyne_app::exporting::ExportSettings {
        format: "flac".to_owned(),
        depth: 16,
        dither: true,
        writes: wavelyne_app::exporting::Writes {
            master: true,
            stems: true,
            midi: true,
        },
        stem_pattern: "{project} _ {track}".to_owned(),
        normalise: true,
        tail_seconds: 2.0,
        ..wavelyne_app::exporting::ExportSettings::default()
    }
}

/// ⛔⛔ **THE FORMAT AND THE DEPTH REACH THE FILE.**
///
/// ▶ Wiring review, 2026-09-17: ten controls in Settings ▸ Export wrote into
/// `preferences.json` and **nothing read them back**. `ExportSettings` had
/// `sanitised`, `chosen_format`, `dither_applies` and `stem_name`, and the
/// product never constructed one. ⛔ `companion::export` took no settings at all
/// and `write_wav` hard-coded `Format::Wav` / `Depth::Int24` — so a producer who
/// chose FLAC got WAV, every time, with nothing saying so.
///
/// ⚠ The extension is the visible half; the bytes are the real claim, and a
/// FLAC file says `fLaC` in its first four.
#[test]
fn the_chosen_format_is_what_is_actually_written() {
    let into = temp("format");
    let mut rig = Rig::new(2);
    let (report, _) = rig.export_with(&into, &chosen());

    let stems = files_in(&into.join("stems"));
    assert_eq!(stems.len(), 2, "expected a stem per track, found {stems:?}");
    for name in &stems {
        assert!(
            name.ends_with(".flac"),
            "a stem is not the chosen format: {name}"
        );
    }

    let first = into.join("stems").join(&stems[0]);
    let Ok(bytes) = std::fs::read(&first) else {
        panic!("the stem could not be read back: {}", first.display());
    };
    assert_eq!(
        &bytes[0..4],
        b"fLaC",
        "the file is named .flac and is not one"
    );
    assert!(report.stems > 0);

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔⛔ **THE MIX — `Writes::master`, WHICH NOTHING COULD PRODUCE.**
///
/// ▶ `Writes` has meant *master, stems, MIDI* since TASK-097A and `master`
/// defaults to **true**. ⛔ The companion export wrote stems and MIDI and never
/// a mix: the one output the default asks for was the one the product could not
/// make.
#[test]
fn the_mix_itself_is_written_when_it_is_asked_for() {
    let into = temp("master");
    let mut rig = Rig::new(2);
    let (report, _) = rig.export_with(&into, &chosen());

    assert!(report.master, "the report does not claim a mix");
    let root = files_in(&into);
    assert!(
        root.iter().any(|name| name.ends_with(".flac")),
        "no mix in the folder's root: {root:?}"
    );

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔ **And it is NOT written when it is not asked for.**
///
/// ⚠ The negative control. Without it the case above passes against an export
/// that always writes a mix, which is a different defect with the same symptom.
#[test]
fn the_mix_is_absent_when_the_producer_unticked_it() {
    let into = temp("no-master");
    let mut rig = Rig::new(2);
    let settings = wavelyne_app::exporting::ExportSettings {
        writes: wavelyne_app::exporting::Writes {
            master: false,
            stems: true,
            midi: true,
        },
        ..chosen()
    };
    let (report, _) = rig.export_with(&into, &settings);

    assert!(!report.master);
    let root = files_in(&into);
    assert!(
        !root.iter().any(|name| name.ends_with(".flac")),
        "a mix was written for an export that did not ask for one: {root:?}"
    );
    // ⚠ And the stems still are — unticking one box must not empty the folder.
    assert_eq!(files_in(&into.join("stems")).len(), 2);

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔⛔ **EACH *WRITES* CHECKBOX DECIDES WHETHER ITS HALF RUNS.**
///
/// ▶ All three were ignored: every export wrote every track's stem and every
/// MIDI part, whatever the panel said.
#[test]
fn the_writes_checkboxes_decide_what_is_written() {
    let into = temp("writes");
    let mut rig = Rig::new(2);
    let settings = wavelyne_app::exporting::ExportSettings {
        writes: wavelyne_app::exporting::Writes {
            master: true,
            stems: false,
            midi: false,
        },
        ..chosen()
    };
    let (report, seen) = rig.export_with(&into, &settings);

    assert!(report.master, "the mix was asked for and not written");
    assert_eq!(
        report.stems, 0,
        "stems were written for a master-only export"
    );
    assert_eq!(report.midi, 0, "MIDI was written for a master-only export");
    assert!(
        files_in(&into).iter().all(|name| name != "stems"),
        "an empty stems folder was made for an export that writes none"
    );

    // ⛔⛔ **AND THE BAR REACHES THE END.** ⚠ A denominator that counted what an
    // export CAN write rather than what THIS one will leaves the bar stuck below
    // 100 % for the whole job, which reads as a job that never finished.
    let last = seen.last();
    assert!(
        last.is_some_and(|at| at.file == at.files),
        "the last progress frame was {last:?} - the bar never reached its own total"
    );

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔⛔ **THE STEM PATTERN NAMES THE FILE.**
///
/// ▶ `ExportSettings::stem_name` existed, handled `{project}` and `{track}`,
/// stripped the separator from each part — and had **no caller**. The export
/// used its own `NN-track` and the pattern changed nothing.
#[test]
fn the_stem_pattern_names_the_file() {
    let into = temp("pattern");
    let mut rig = Rig::new(2);
    let (_, _) = rig.export_with(&into, &chosen());

    let stems = files_in(&into.join("stems"));
    assert!(
        stems.iter().all(|name| name.contains('_')),
        "the stem pattern did not reach the filename: {stems:?}"
    );
    // ⚠ Still numbered. The number is what keeps a folder in the session's
    // order, and two tracks may legitimately share a name.
    assert!(
        stems[0].starts_with("01-"),
        "the numbering was lost with the pattern: {stems:?}"
    );

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔⛔ **THE TAIL KEEPS THE RENDER RUNNING PAST THE LAST CLIP.**
///
/// ▶ `tail_seconds` — *"how much reverb to let ring past the end"* — had no
/// reader, so every export ended on the song's last frame and cut every reverb
/// and delay tail off mid-ring.
///
/// ⚠ Asserted as a LENGTH, in bytes of a fixed-rate WAV, because that is the
/// thing the setting controls. Whether a reverb is audible in those frames
/// depends on the device chain, which is not what this is about.
#[test]
fn the_tail_lengthens_what_is_rendered() {
    let short = temp("tail-none");
    let long = temp("tail-two");
    let mut rig = Rig::new(1);

    let plain = wavelyne_app::exporting::ExportSettings {
        tail_seconds: 0.0,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    let tailed = wavelyne_app::exporting::ExportSettings {
        tail_seconds: 2.0,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    rig.export_with(&short, &plain);
    rig.export_with(&long, &tailed);

    let bytes = |folder: &std::path::Path| -> u64 {
        let stems = files_in(&folder.join("stems"));
        let Some(first) = stems.first() else {
            panic!("no stem in {}", folder.display());
        };
        match std::fs::metadata(folder.join("stems").join(first)) {
            Ok(meta) => meta.len(),
            Err(error) => panic!("the stem could not be measured: {error}"),
        }
    };

    let plain_size = bytes(&short);
    let tailed_size = bytes(&long);
    assert!(
        tailed_size > plain_size,
        "a two-second tail produced {tailed_size} B against {plain_size} B - the render did not run past the last clip"
    );

    let _ = std::fs::remove_dir_all(&short);
    let _ = std::fs::remove_dir_all(&long);
}

/// ⛔⛔ **NORMALISE CHANGES THE SAMPLES.**
///
/// ▶ The switch is *"whether to bring the result to a target peak"* and had no
/// reader: a producer ticked it and got a byte-identical file.
///
/// ⚠ Asserted on the BYTES of two exports of the same project, because the claim
/// is that the switch changes the audio. A test that only checked the switch was
/// read would pass against a reader that ignored the answer.
#[test]
fn normalise_changes_what_is_written() {
    let plain_dir = temp("norm-off");
    let loud_dir = temp("norm-on");
    let mut rig = Rig::new(1);

    let off = wavelyne_app::exporting::ExportSettings::default();
    let on = wavelyne_app::exporting::ExportSettings {
        normalise: true,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    rig.export_with(&plain_dir, &off);
    rig.export_with(&loud_dir, &on);

    let read = |folder: &std::path::Path| -> Vec<u8> {
        let stems = files_in(&folder.join("stems"));
        let Some(first) = stems.first() else {
            panic!("no stem in {}", folder.display());
        };
        match std::fs::read(folder.join("stems").join(first)) {
            Ok(bytes) => bytes,
            Err(error) => panic!("the stem could not be read: {error}"),
        }
    };

    let quiet = read(&plain_dir);
    let loud = read(&loud_dir);
    assert_eq!(quiet.len(), loud.len(), "normalising changed the LENGTH");
    assert_ne!(
        quiet, loud,
        "normalise produced a byte-identical file - the switch reaches nothing"
    );

    let _ = std::fs::remove_dir_all(&plain_dir);
    let _ = std::fs::remove_dir_all(&loud_dir);
}

/// ⚠ **And the gain itself is the arithmetic it claims**, which the file-level
/// case above cannot see.
#[test]
fn the_normalise_gain_reaches_the_target_and_no_further() {
    let on = wavelyne_app::exporting::ExportSettings {
        normalise: true,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    let off = wavelyne_app::exporting::ExportSettings::default();

    // ⛔ Off is always unity, whatever the peak.
    assert!((off.normalise_gain(0.1) - 1.0).abs() < f32::EPSILON);

    // ⛔ A quiet render is brought UP to the target, which is what normalising
    // means.
    let quiet = on.normalise_gain(0.1);
    assert!((0.1 * quiet - wavelyne_app::exporting::TARGET_PEAK).abs() < 1e-5);

    // ⛔ A hot one is brought DOWN to it, rather than left to clip.
    let hot = on.normalise_gain(1.0);
    assert!((1.0 * hot - wavelyne_app::exporting::TARGET_PEAK).abs() < 1e-5);

    // ⚠ Silence is left alone: a factor over a zero peak is a division, and
    // scaling silence by anything is still silence.
    assert!((on.normalise_gain(0.0) - 1.0).abs() < f32::EPSILON);
    assert!((on.normalise_gain(f32::NAN) - 1.0).abs() < f32::EPSILON);
}
