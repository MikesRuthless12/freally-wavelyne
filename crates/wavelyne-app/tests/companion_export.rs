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

use serde_json::json;
use wavelyne_app::companion;
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_app::score::lessons::Played;
use wavelyne_app::score::{Bridge, Desk};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::template::Template;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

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
        pan: 0,
        fine: 0,
        channel: 0,
        expression: Default::default(),
        group: 0,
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
        // ⚠ Wired the way the session is, so the mixer this export copies
        // names the live worker's slots — which the export must NOT trust
        // (CRAPP3). It holds no banks: the export builds its own.
        let mut playback = Playback::new(RATE);
        playback.reproject(&project);
        projection.wire_streams(&project, &mut mixer, &playback);

        Self {
            project,
            mixer,
            projection,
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
        // ⛔ No worker, no banks and no rate: the export builds its own streams
        // (CRAPP3/CRAPP4) and renders at the rate `settings` chose (IA6).
        let done = companion::export(
            &self.project,
            &self.mixer,
            &self.projection,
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

// ── ⛔⛔ What the companion export writes — the defects the review found ────

/// The one `.wav` in the folder's root: the mix.
fn the_mix_in(folder: &std::path::Path) -> std::path::PathBuf {
    let mixes: Vec<String> = files_in(folder)
        .into_iter()
        .filter(|name| name.ends_with(".wav"))
        .collect();
    let [only] = mixes.as_slice() else {
        panic!("expected one mix in the folder, found {mixes:?}");
    };
    folder.join(only)
}

fn bytes_of(path: &std::path::Path) -> Vec<u8> {
    match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("{} could not be read: {error}", path.display()),
    }
}

/// ⛔⛔ **CRAPP2 — A MUTED TRACK IS NOT IN THE MIX.**
///
/// ▶ The mix was rendered from the copy with every mute cleared — the copy
/// that exists so a muted part's STEM is not silent. So the file a producer
/// sends as *the mix* had every part they had muted playing in it.
///
/// ⚠ **Byte-for-byte against the one part left audible**: with the second part
/// muted, the mix IS the first part through the master chain, and so is the
/// first part's stem.
#[test]
fn a_muted_track_is_not_in_the_mix() {
    let into = temp("muted-mix");
    let mut rig = Rig::new(2);
    let second = rig.project.tracks()[1].id;
    let Some(channel) = rig.projection.channel_of(second) else {
        panic!("the second track has no channel");
    };
    match rig.mixer.get_mut(channel) {
        Some(strip) => strip.mute = true,
        None => panic!("the second track has no channel to mute"),
    }
    rig.export(&into);

    let mix = bytes_of(&the_mix_in(&into));
    let stems = files_in(&into.join("stems"));
    let first = bytes_of(&into.join("stems").join(&stems[0]));
    let muted = bytes_of(&into.join("stems").join(&stems[1]));
    assert_ne!(
        first, muted,
        "the fixture's two parts are identical, so this proves nothing"
    );
    // ⚠ Where they part, so a failure says which frame rather than "somewhere".
    let parted = mix.iter().zip(&first).position(|(a, b)| a != b).map(|at| {
        let near = at.saturating_sub(4)..(at + 8).min(mix.len());
        (at, mix[near.clone()].to_vec(), first[near].to_vec())
    });
    let differing = mix.iter().zip(&first).filter(|(a, b)| a != b).count();
    assert!(
        mix == first,
        "⛔ the mix is not the one audible part — the muted part is in the mix \
         (first differing byte and the bytes around it in each: {parted:?}; {differing} bytes differ)"
    );

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔ **CRAPP2 — THE MIX IS THE SESSION AS IT PLAYS, ITS SOLOS TOO** (review
/// 425.2). The note beside the mix said it rendered *"with nothing soloed"*;
/// the render solos nothing of its own (`solo: None`) and leaves the session's
/// solos as they are — the drag's mix says the same (`dragout`: *"mutes and
/// solos and all"*). Pinned, so the note and the file agree: a session playing
/// one part soloed exports that part as its mix, the stems every part.
#[test]
fn the_mix_keeps_the_sessions_solo_as_it_plays() {
    let into = temp("soloed-mix");
    let mut rig = Rig::new(2);
    let first = rig.project.tracks()[0].id;
    let Some(channel) = rig.projection.channel_of(first) else {
        panic!("the first track has no channel");
    };
    rig.mixer
        .press_solo(channel, wavelyne_audio::mixer::SoloMode::Exclusive);
    rig.export(&into);

    let mix = bytes_of(&the_mix_in(&into));
    let stems = files_in(&into.join("stems"));
    assert_eq!(
        stems.len(),
        2,
        "a stem of every part, soloed or not: {stems:?}"
    );
    let soloed = bytes_of(&into.join("stems").join(&stems[0]));
    let other = bytes_of(&into.join("stems").join(&stems[1]));
    assert_ne!(soloed, other, "the fixture's two parts are identical");
    assert!(
        mix == soloed,
        "the mix is not the session as it plays: its solo was not kept"
    );
    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔⛔ **IA6 — THE EXPORT IS RENDERED AT THE RATE THE PRODUCER CHOSE.**
///
/// ▶ `ExportSettings::sample_rate` had no reader: Settings ▸ Export offered
/// 44.1 to 192 kHz and every file came out at whatever the interface ran at.
#[test]
fn the_export_is_rendered_at_the_chosen_rate() {
    let into = temp("rate");
    let mut rig = Rig::new(1);
    let settings = wavelyne_app::exporting::ExportSettings {
        sample_rate: 96_000,
        tail_seconds: 0.0,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    rig.export_with(&into, &settings);

    let mix = bytes_of(&the_mix_in(&into));
    let rate = u32::from_le_bytes([mix[24], mix[25], mix[26], mix[27]]);
    assert_eq!(
        rate, 96_000,
        "⛔ the producer chose 96 kHz and the file says {rate}"
    );
    // ⚠ And the audio is that long at that rate — one bar at 120 BPM is two
    // seconds, and a header that lied about 48 kHz samples would be half.
    let Some(data) = mix.windows(4).position(|window| window == b"data") else {
        panic!("the mix has no data chunk");
    };
    let size = u32::from_le_bytes([mix[data + 4], mix[data + 5], mix[data + 6], mix[data + 7]]);
    // 24-bit stereo is six bytes a frame.
    let frames = size / 6;
    assert!(
        frames.abs_diff(192_000) <= 2,
        "two seconds at 96 kHz is 192 000 frames and the mix holds {frames}"
    );

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔ **IA7 — THE README DESCRIBES THE TEMPO MAP THAT WAS WRITTEN.** It said
/// *"by tick and bar"* over a file that lists tick and seconds.
#[test]
fn the_readme_describes_the_tempo_map_it_wrote() {
    let into = temp("readme-tempo");
    let mut rig = Rig::new(1);
    rig.export(&into);
    let Ok(readme) = std::fs::read_to_string(into.join("README.txt")) else {
        panic!("no README to read");
    };
    let Some(line) = readme.lines().find(|line| line.contains("tempo-map.txt")) else {
        panic!("the README does not mention the tempo map");
    };
    assert!(
        line.contains("seconds") && !line.contains("bar"),
        "⛔ the README says `{line}` over a file listed by tick and seconds"
    );
    let _ = std::fs::remove_dir_all(&into);
}

/// Every note in one exported `.mid`, as (start in seconds, key).
fn notes_in(path: &std::path::Path) -> Vec<(f64, u8)> {
    let midi = match wavelyne_explorer::smf::read(&bytes_of(path)) {
        Ok(midi) => midi,
        Err(error) => panic!("{} is not a MIDI file: {error:?}", path.display()),
    };
    midi.notes
        .iter()
        .map(|note| (note.start, note.key))
        .collect()
}

/// ⛔⛔ **SP2 — THE MIDI FILE HOLDS WHAT THE CLIP PLAYS.**
///
/// ▶ `notes_of` placed a note as `start + note − offset` with a saturating
/// subtraction, ignored the transposition and exported muted clips — so a
/// collaborator's MIDI had the notes the producer trimmed away, BEFORE the
/// clip, at the wrong pitch.
#[test]
fn a_trimmed_and_transposed_clip_exports_the_notes_it_plays() {
    let into = temp("midi-placed");
    let mut rig = Rig::new(1);
    let track = rig.project.tracks()[0].id;
    let clip = rig.project.clips_on(track)[0].id;
    // Trim the first beat off, and move the part up a tone.
    let trim = ops::trim_clip(&rig.project, clip, 960, 2_880, 960);
    commit(&mut rig.project, trim, 20);
    commit(&mut rig.project, ops::transpose_clip(clip, 2), 21);
    rig.export(&into);

    let parts = files_in(&into.join("midi"));
    let notes = notes_in(&into.join("midi").join(&parts[0]));
    assert_eq!(
        notes.len(),
        3,
        "⛔ the trimmed-away note was exported: {notes:?}"
    );
    assert!(
        notes.iter().all(|(start, _)| *start >= 0.5 - 1e-6),
        "⛔ a note was exported before the clip starts: {notes:?}"
    );
    assert!(
        notes.iter().all(|(_, key)| *key == 50),
        "⛔ the placement's transposition was not exported: {notes:?}"
    );

    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔ **SP2 — A MUTED CLIP IS NOT IN THE MIDI**, for the reason it is not in
/// the audio: it is silent in the session.
#[test]
fn a_muted_clip_is_not_exported_as_midi() {
    let into = temp("midi-muted");
    let mut rig = Rig::new(1);
    let track = rig.project.tracks()[0].id;
    let clip = rig.project.clips_on(track)[0].id;
    commit(&mut rig.project, ops::set_clip_muted(clip, true), 20);
    rig.export(&into);
    let parts = files_in(&into.join("midi"));
    let notes = notes_in(&into.join("midi").join(&parts[0]));
    assert!(notes.is_empty(), "⛔ a muted clip was exported: {notes:?}");
    let _ = std::fs::remove_dir_all(&into);
}

// ── ⛔⛔ The export review, 2026-09-25 — R2's gates ───────────────────────────

/// ⛔⛔ **Review item 7 — AN MP3 ABOVE 48 kHz IS WRITTEN, AT 48 kHz.**
///
/// ▶ IA6 made exports render at the chosen rate, and MPEG-1 Layer III stops at
/// 48 kHz: `rusty_mp3` refuses anything above it. So an MP3 export at 96 kHz
/// rendered the whole song and then failed at the encoder — every time, after
/// the wait. ⚠ The header's own sampling-rate index is what a player reads, so
/// that is what is asserted.
#[test]
fn an_mp3_above_48_khz_is_written_at_48_khz() {
    let into = temp("mp3-96k");
    let mut rig = Rig::new(1);
    let settings = wavelyne_app::exporting::ExportSettings {
        format: "mp3".to_owned(),
        sample_rate: 96_000,
        tail_seconds: 0.0,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    let (report, _) = rig.export_with(&into, &settings);
    assert!(report.master, "the mix was not written");

    let mixes: Vec<String> = files_in(&into)
        .into_iter()
        .filter(|name| name.ends_with(".mp3"))
        .collect();
    let [mix] = mixes.as_slice() else {
        panic!("expected one MP3 mix in the folder, found {mixes:?}");
    };
    let bytes = bytes_of(&into.join(mix));
    assert!(bytes.len() > 4, "the MP3 is empty");
    assert_eq!(bytes[0], 0xFF, "no frame sync");
    assert_eq!(bytes[1] & 0xE0, 0xE0, "no frame sync");
    // Bits 4–3 of the second byte: 0b11 is MPEG-1.
    assert_eq!((bytes[1] >> 3) & 0b11, 0b11, "not an MPEG-1 frame");
    // Bits 3–2 of the third byte: MPEG-1's 0b01 is 48 kHz.
    assert_eq!(
        (bytes[2] >> 2) & 0b11,
        0b01,
        "⛔ the MP3's frame header does not say 48 kHz"
    );

    let _ = std::fs::remove_dir_all(&into);
}

/// The left lane of a 24-bit stereo WAV, as floats.
fn left_of_wav(bytes: &[u8]) -> Vec<f32> {
    let Some(data) = bytes.windows(4).position(|window| window == b"data") else {
        panic!("the file has no data chunk");
    };
    let start = data + 8;
    bytes[start..]
        .chunks_exact(6)
        .map(|frame| {
            let value = i32::from_le_bytes([0, frame[0], frame[1], frame[2]]) >> 8;
            #[allow(clippy::cast_precision_loss)]
            let sample = value as f32 / 8_388_607.0;
            sample
        })
        .collect()
}

/// How often a signal crosses zero, per second of it.
fn crossings_per_second(samples: &[f32], rate: u32) -> f64 {
    let crossings = samples
        .windows(2)
        .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
        .count();
    #[allow(clippy::cast_precision_loss)]
    let seconds = samples.len() as f64 / f64::from(rate);
    #[allow(clippy::cast_precision_loss)]
    let per = crossings as f64 / seconds;
    per
}

/// ⛔⛔ **Weak-test review — THE DEVICES RUN AT THE RATE THE EXPORT IS AT.**
///
/// ▶ `the_export_is_rendered_at_the_chosen_rate` checks the header and the
/// length. A header saying 96 kHz over an instrument that still believed it was
/// at 48 would be a file an octave up — right length, right header. ⚠ So the
/// same part is rendered at both rates and its PITCH compared: a signal crosses
/// zero as often per second at any rate it is correctly sampled at.
#[test]
fn the_instrument_plays_at_the_same_pitch_at_every_export_rate() {
    let at_48 = temp("pitch-48");
    let at_96 = temp("pitch-96");
    let mut rig = Rig::new(1);
    for (into, rate) in [(&at_48, 48_000), (&at_96, 96_000)] {
        let settings = wavelyne_app::exporting::ExportSettings {
            sample_rate: rate,
            tail_seconds: 0.0,
            ..wavelyne_app::exporting::ExportSettings::default()
        };
        rig.export_with(into, &settings);
    }
    let low = crossings_per_second(&left_of_wav(&bytes_of(&the_mix_in(&at_48))), 48_000);
    let high = crossings_per_second(&left_of_wav(&bytes_of(&the_mix_in(&at_96))), 96_000);
    assert!(
        low > 50.0,
        "the fixture is too quiet to have a pitch: {low}"
    );
    let ratio = high / low;
    assert!(
        (0.9..1.1).contains(&ratio),
        "⛔ the 96 kHz export crosses zero {high:.0} times a second against {low:.0} at 48 kHz — \
         the devices are not running at the rate being rendered"
    );

    let _ = std::fs::remove_dir_all(&at_48);
    let _ = std::fs::remove_dir_all(&at_96);
}

/// ⛔⛔ **Review item 16 — DITHER REACHES A FLAC ASKED FOR AS FLOAT.**
///
/// ▶ FLAC stores integers, so 32-bit float is written at 24 bits — bits ARE
/// thrown away, and the encoder dithers there when told to. ⛔ But
/// `ExportSettings::dither_applies` asked the depth on the PICKER, said no, and
/// the encoder was never told: the switch did nothing for that combination.
#[test]
fn dither_reaches_a_flac_asked_for_as_float() {
    let plain = temp("flac-float-plain");
    let dithered = temp("flac-float-dithered");
    let mut rig = Rig::new(1);
    let settings = |dither: bool| wavelyne_app::exporting::ExportSettings {
        format: "flac".to_owned(),
        depth: 32,
        dither,
        tail_seconds: 0.0,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    rig.export_with(&plain, &settings(false));
    rig.export_with(&dithered, &settings(true));
    let stem = |folder: &std::path::Path| -> Vec<u8> {
        let stems = files_in(&folder.join("stems"));
        let Some(first) = stems.first() else {
            panic!("no stem in {}", folder.display());
        };
        bytes_of(&folder.join("stems").join(first))
    };
    assert_ne!(
        stem(&plain),
        stem(&dithered),
        "⛔ dither was asked for on a FLAC written at 24 bits and changed nothing"
    );

    let _ = std::fs::remove_dir_all(&plain);
    let _ = std::fs::remove_dir_all(&dithered);
}

/// ⛔⛔ **Review item 9 — AN EXPORT THE RENDER WOULD REFUSE IS REFUSED BEFORE
/// ANYTHING IS WRITTEN.**
///
/// ▶ The companion export made its folder and then asked the render, which
/// refused — a producer was left an empty `*.wavelyne.export` folder. The
/// refusal comes first now. ⚠ Since TASK-422 every file is written as it
/// renders, so a long song is no longer refused (an eleven-minute one exports
/// whole: `a_song_past_ten_minutes_exports_whole`) and the refusals left up
/// front are an arrangement with nothing in it — this — and a WAV or an AIFF
/// past what its 32-bit header can measure (review 425.2:
/// `a_wav_past_four_gigabytes_is_refused_before_the_render`).
#[test]
fn an_export_the_render_would_refuse_is_refused_before_anything_is_written() {
    let into = temp("nothing-to-render");
    let mut project = Project::new(AuthorId::nil(), "Epic", 0);
    let track = Track::new(TrackKind::Midi, "Drone");
    commit(&mut project, ops::add_track(track), 1);
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);

    let refused = companion::export(
        &project,
        &mixer,
        &projection,
        &into,
        &wavelyne_app::exporting::ExportSettings::default(),
        &|_| {},
    );
    let said = match refused {
        Err(error) => error.to_string(),
        Ok(report) => panic!("an empty arrangement was exported: {report:?}"),
    };
    assert!(
        said.contains("nothing to render"),
        "the refusal does not say why: {said}"
    );
    assert!(
        !into.exists(),
        "⛔ the export refused AFTER making its folder — {} was left behind",
        into.display()
    );
}

/// ⛔⛔ **THE DITHER SWITCH, OFF, MEANS NO DITHER** — found by review item 16's
/// per-file seed, 2026-09-25.
///
/// ▶ `write_stem` passed `settings.dither_applies()` — *"would dither DO
/// anything at this depth"* — as the encoder's `dither`, and never asked
/// `settings.dither`. So every 16- and 24-bit export was dithered whether the
/// producer ticked the switch or not, and it defaults to OFF. ⚠ It hid because
/// every file used the same noise: the mix and a stem of the same audio still
/// matched byte for byte. Seeded per file, they stopped matching — and this is
/// the gate that says why.
#[test]
fn the_dither_switch_off_means_no_dither() {
    let settings = |dither: bool| wavelyne_app::exporting::ExportSettings {
        depth: 16,
        dither,
        tail_seconds: 0.0,
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    let stem = |folder: &std::path::Path| -> Vec<u8> {
        let stems = files_in(&folder.join("stems"));
        let Some(first) = stems.first() else {
            panic!("no stem in {}", folder.display());
        };
        bytes_of(&folder.join("stems").join(first))
    };
    let mut rig = Rig::new(1);
    // ⚠ Two folders, so two paths, so — dithered — two different noises.
    let (plain_a, plain_b) = (temp("no-dither-a"), temp("no-dither-b"));
    rig.export_with(&plain_a, &settings(false));
    rig.export_with(&plain_b, &settings(false));
    assert_eq!(
        stem(&plain_a),
        stem(&plain_b),
        "⛔ the dither switch was OFF and the file carries dither anyway"
    );
    // ⚠ And the switch ON does change the file — the negative control.
    let (loud_a, loud_b) = (temp("dither-a"), temp("dither-b"));
    rig.export_with(&loud_a, &settings(true));
    rig.export_with(&loud_b, &settings(true));
    assert_ne!(stem(&loud_a), stem(&plain_a), "dither ON changed nothing");

    for folder in [plain_a, plain_b, loud_a, loud_b] {
        let _ = std::fs::remove_dir_all(&folder);
    }
}

/// ⛔⛔ **A CLASSIC'S MELODY NEVER LEAVES AS MIDI — ONLY ITS CHORDS DO** —
/// FR-118, TASK-408, review 425.2.
///
/// ▶ The app's own words (`score` › `classic`) say *"A classic's melody can't
/// be dragged or exported: only its chords can"*, and Freally Handscore — the
/// source — locked its MIDI Export with the guards its drag asks
/// (`may_leave`). Wavelyne's drag refused a marked track; its companion
/// export wrote every MIDI track it had, the classic's melody, counter and
/// bass among them, and the type-1 file holding them all. ⛔ A classic opened
/// as a project and exported: no MIDI of a marked part — on its own or in the
/// combined file — the chords' written, and what stayed said in the README.
#[test]
fn a_classics_kept_parts_are_left_out_of_the_midi_and_said() {
    use wavelyne_app::exporting::{ExportSettings, Writes};

    let into = temp("classic");
    let desk = temp("classic-desk");
    let bridge = Bridge::with_desk(Desk::at(
        Some(desk.join("Freally Wavelyne")),
        None,
        Box::new(Played::default()),
    ));
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let body = json!({ "id": 1, "command": "classic_load", "args": { "id": "ode-to-joy" } });
    let answer = bridge.handle(
        body.to_string().as_bytes(),
        &mut session,
        &Observed::default(),
        1_000,
    );
    let reply = serde_json::to_value(&answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    assert!(
        reply.get("error").is_none(),
        "classic_load refused: {reply}"
    );

    let project = session.project().clone();
    let kept: Vec<String> = project
        .tracks()
        .into_iter()
        .filter(|track| track.classic.is_some())
        .map(|track| track.name.clone())
        .collect();
    assert!(!kept.is_empty(), "the classic marked none of its parts");
    assert!(
        project
            .tracks()
            .into_iter()
            .any(|track| track.name == "chords" && track.classic.is_none()),
        "the classic's chords are unmarked"
    );

    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    // ⚠ MIDI alone: the audio a classic's melody may leave as is the owner's
    // call, and nothing here renders.
    let settings = ExportSettings {
        writes: Writes {
            master: false,
            stems: false,
            midi: true,
        },
        ..ExportSettings::default()
    };
    let report = companion::export(&project, &mixer, &projection, &into, &settings, &|_| {})
        .unwrap_or_else(|error| panic!("the companion export refused: {error}"));

    // ⛔ No file of its own for a kept part; the chords' is written.
    let midi = files_in(&into.join("midi"));
    for name in &kept {
        assert!(
            !midi
                .iter()
                .any(|file| file.ends_with(&format!("-{name}.mid"))),
            "⛔ the classic's {name} left as MIDI: {midi:?}"
        );
    }
    assert!(
        midi.iter().any(|file| file.ends_with("-chords.mid")),
        "the classic's chords were not written: {midi:?}"
    );

    // ⛔ Nor inside the type-1 file that holds every part.
    let combined = files_in(&into)
        .into_iter()
        .find(|name| name.ends_with(".mid"))
        .unwrap_or_else(|| panic!("no combined file: {:?}", files_in(&into)));
    let song = wavelyne_explorer::smf::read_song(&bytes_of(&into.join(&combined)))
        .unwrap_or_else(|error| panic!("{combined} is not a MIDI file: {error:?}"));
    let parts: Vec<String> = song
        .tracks
        .iter()
        .filter_map(|track| track.name.clone())
        .collect();
    for name in &kept {
        assert!(
            !parts.contains(name),
            "⛔ the classic's {name} left inside {combined}: {parts:?}"
        );
    }
    assert!(
        parts.contains(&"chords".to_owned()),
        "the chords are missing from {combined}: {parts:?}"
    );

    // ⛔ And it says so, as it says a muted part was rendered.
    let readme = String::from_utf8(bytes_of(&into.join("README.txt"))).unwrap_or_default();
    for name in &kept {
        assert!(
            readme.contains(&format!("    - {name}\n")),
            "⛔ the README does not say the classic's {name} stayed in Wavelyne:\n{readme}"
        );
    }
    assert_eq!(
        usize::try_from(report.midi).unwrap_or(usize::MAX),
        midi.len(),
        "the report counts a part it did not write"
    );
    assert_eq!(
        report.kept_in_app, kept,
        "the report does not name what stayed in Wavelyne"
    );

    let _ = std::fs::remove_dir_all(&into);
    let _ = std::fs::remove_dir_all(&desk);
}

/// ⛔⛔ **AND THE LOCK FOLLOWS THE MATERIAL** — the 425.2 follow-up (AR12).
///
/// ▶ A classic's clip MOVED to a track of the producer's own
/// (`ops::move_clips_to`) left as that track's MIDI: the mark was on the
/// classic's tracks, and nothing marked the notes. ⛔ The patterns a classic
/// lands are marked too, and the export asks the drag's own rule
/// (`dragout::stays_in`), so the track playing the moved melody is left out of
/// the MIDI — on its own and in the combined file — and named.
#[test]
fn a_classics_clip_moved_to_another_track_is_left_out_of_the_midi_too() {
    use wavelyne_app::exporting::{ExportSettings, Writes};
    use wavelyne_project::track::TrackKind;

    let into = temp("classic-moved");
    let desk = temp("classic-moved-desk");
    let bridge = Bridge::with_desk(Desk::at(
        Some(desk.join("Freally Wavelyne")),
        None,
        Box::new(Played::default()),
    ));
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let body = json!({ "id": 1, "command": "classic_load", "args": { "id": "ode-to-joy" } });
    let answer = bridge.handle(
        body.to_string().as_bytes(),
        &mut session,
        &Observed::default(),
        1_000,
    );
    let reply = serde_json::to_value(&answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    assert!(
        reply.get("error").is_none(),
        "classic_load refused: {reply}"
    );
    let melody = session
        .project()
        .tracks()
        .into_iter()
        .find(|track| track.name == "melody")
        .map(|track| track.id)
        .unwrap_or_else(|| panic!("the classic has a melody"));
    session
        .commit(ops::add_new_track(TrackKind::Midi, "Lead"), 2)
        .unwrap_or_else(|error| panic!("a track: {error}"));
    let lead = session
        .project()
        .tracks()
        .into_iter()
        .find(|track| track.name == "Lead")
        .map(|track| track.id)
        .unwrap_or_else(|| panic!("the lead is in the project"));
    let moves: Vec<_> = session
        .project()
        .clips_on(melody)
        .iter()
        .map(|clip| (clip.id, lead, clip.start_tick))
        .collect();
    let moved = ops::move_clips_to(session.project(), &moves);
    session
        .commit(moved, 3)
        .unwrap_or_else(|error| panic!("moved: {error}"));

    let project = session.project().clone();
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    let settings = ExportSettings {
        writes: Writes {
            master: false,
            stems: false,
            midi: true,
        },
        ..ExportSettings::default()
    };
    let report = companion::export(&project, &mixer, &projection, &into, &settings, &|_| {})
        .unwrap_or_else(|error| panic!("the companion export refused: {error}"));

    let midi = files_in(&into.join("midi"));
    assert!(
        !midi.iter().any(|file| file.ends_with("-Lead.mid")),
        "⛔ the classic's moved melody left as the lead's MIDI: {midi:?}"
    );
    assert!(
        midi.iter().any(|file| file.ends_with("-chords.mid")),
        "the classic's chords were not written: {midi:?}"
    );
    let combined = files_in(&into)
        .into_iter()
        .find(|name| name.ends_with(".mid"))
        .unwrap_or_else(|| panic!("no combined file: {:?}", files_in(&into)));
    let song = wavelyne_explorer::smf::read_song(&bytes_of(&into.join(&combined)))
        .unwrap_or_else(|error| panic!("{combined} is not a MIDI file: {error:?}"));
    assert!(
        !song
            .tracks
            .iter()
            .any(|track| track.name.as_deref() == Some("Lead")),
        "⛔ the classic's moved melody left inside {combined}"
    );
    assert!(
        report.kept_in_app.contains(&"Lead".to_owned()),
        "⛔ the report does not name the lead as kept in Wavelyne: {:?}",
        report.kept_in_app
    );

    let _ = std::fs::remove_dir_all(&into);
    let _ = std::fs::remove_dir_all(&desk);
}
