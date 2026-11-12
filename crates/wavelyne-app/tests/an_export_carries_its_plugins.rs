//! ⛔⛔ **AN EXPORT CARRIES THE SESSION'S PLUGINS** — TASK-368 (TASK-098).
//!
//! ▶ Every bounce, every stem and every master was rendered with `NoVoices`:
//! `bounce` runs on a worker thread and owns no sandbox, so every VST 3 and
//! CLAP on the session was left out of every file a producer exported. ⚠ A song
//! the bundled MIDI Master plays live was silent in its own bounce, and the
//! README said *"Plug-ins … not here"* about every one of them.
//!
//! ⛔ **The plugin here is the same stand-in every hosting gate uses** — a
//! device the engine cannot build, that multiplies by a known number
//! (`a_project_with_a_plugin_makes_a_sound.rs`, `a_hosted_plugin_is_audible.rs`).
//! If the export comes back multiplied, it went through the plugin; that is its
//! signature. ⚠ This one also DELAYS by the latency it declares, as a real
//! look-ahead plugin does, so the export's alignment is measured rather than
//! assumed. The real sandbox, over a real pipe, is `src-tauri`'s
//! `hosting::tests::an_export_runs_its_own_sandbox_and_its_signature_is_in_the_file`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use wavelyne_app::bounce::{self, Plugins};
use wavelyne_app::companion;
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::graph::CHANNELS;
use wavelyne_audio::mixer::{Mixer, NoVoices, Voices};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_project::id::DeviceId;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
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

const RATE: u32 = 48_000;

/// ⚠ A quarter, so the signature cannot be mistaken for a level a piano plays at.
const SIGNATURE: f64 = 0.25;

fn note(start_tick: u64, length_ticks: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
        velocity: 100,
        release_velocity: 64,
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

/// ⚠ `match` rather than `expect`: an integration test's free helper is
/// neither a `#[test]` fn nor a `#[cfg(test)]` module.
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

fn device(kind: DeviceKind, domain: Domain, latency: u32) -> Device {
    Device {
        id: DeviceId::new(),
        kind,
        domain,
        enabled: true,
        params: Vec::new(),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: latency,
        samples: Vec::new(),
    }
}

/// ⛔ **A session with `tracks` piano parts, the FIRST of them through a VST 3**
/// — `Nova`, after the piano, recording `latency` as a real plugin's file does.
struct Song {
    project: Project,
    mixer: Mixer,
    projection: Projection,
    /// The hosted device's id — what the plan asks the supplier for.
    plugin: DeviceId,
}

impl Song {
    fn new(tracks: usize, latency: u32) -> Self {
        let mut project = Project::new(AuthorId::nil(), "Hosted", 0);
        let ppq = u64::from(project.ppq());
        let length = ppq * 4;
        let mut plugin = None;
        for index in 0..tracks {
            let name = if index == 0 {
                "Keys".to_owned()
            } else {
                format!("Part {}", index + 1)
            };
            let track = Track::new(TrackKind::Midi, name.clone());
            let id = track.id;
            commit(&mut project, ops::add_track(track), 1);
            let pitch = 48 + u8::try_from(index).unwrap_or(0) * 7;
            let mut source = MidiSource::empty(name, length);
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
            let piano = device(
                DeviceKind::Stock {
                    type_id: "factory.grandpiano".to_owned(),
                },
                Domain::Instrument,
                0,
            );
            let Some(found) = project.track(id) else {
                panic!("the track vanished after it was added");
            };
            match wavelyne_project::chain::add_device(found, piano, 0) {
                Ok(gesture) => commit(&mut project, gesture, 4),
                Err(refusal) => panic!("the chain refused an instrument: {refusal:?}"),
            }
            if index == 0 {
                let nova = device(
                    DeviceKind::Vst3 {
                        identity: PluginIdentity {
                            uid: "com.example.nova".to_owned(),
                            name: "Nova".to_owned(),
                            vendor: "Example".to_owned(),
                            version: "1.0".to_owned(),
                        },
                    },
                    Domain::Audio,
                    latency,
                );
                plugin = Some(nova.id);
                let Some(found) = project.track(id) else {
                    panic!("the track vanished after its piano was added");
                };
                match wavelyne_project::chain::add_device(found, nova, 1) {
                    Ok(gesture) => commit(&mut project, gesture, 5),
                    Err(refusal) => panic!("the chain refused the plugin: {refusal:?}"),
                }
            }
        }
        let Some(plugin) = plugin else {
            panic!("a song needs at least one track");
        };
        Self::wired(project, plugin)
    }

    /// ⛔ **One audio clip — a constant tone at one second, for half a second —
    /// through `Nova`**, which records `latency`. ⚠ The shape
    /// `a_latent_device_does_not_make_the_export_late` measures: a clip is
    /// placed by frame and read from a file, so where it lands is exact.
    fn a_tone(latency: u32) -> (Self, std::path::PathBuf) {
        let mut project = Project::new(AuthorId::nil(), "Tone", 0);
        let track = Track::new(TrackKind::Audio, "Tone");
        let id = track.id;
        commit(&mut project, ops::add_track(track), 1);
        let frames = RATE * 8;
        let path = std::env::temp_dir().join(format!(
            "wavelyne-export-hosted-tone-{}.wav",
            std::process::id()
        ));
        // ⚠ A mono 32-bit float WAV of 0.5, written by hand like the bounce
        // gates' own `constant_wav`.
        let data = frames * 4;
        let mut bytes = Vec::with_capacity(44 + data as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&3_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&RATE.to_le_bytes());
        bytes.extend_from_slice(&(RATE * 4).to_le_bytes());
        bytes.extend_from_slice(&4_u16.to_le_bytes());
        bytes.extend_from_slice(&32_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        for _ in 0..frames {
            bytes.extend_from_slice(&0.5_f32.to_le_bytes());
        }
        if let Err(error) = std::fs::write(&path, bytes) {
            panic!("the tone could not be written: {error}");
        }
        let source = wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: "Tone".to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: RATE,
            frames: u64::from(frames),
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        // ⚠ Beat three — one second in at 120 BPM — for a beat.
        commit(
            &mut project,
            ops::import_audio(source, id, 1_920, 960, "Tone"),
            2,
        );
        let nova = device(
            DeviceKind::Vst3 {
                identity: PluginIdentity {
                    uid: "com.example.nova".to_owned(),
                    name: "Nova".to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1.0".to_owned(),
                },
            },
            Domain::Audio,
            latency,
        );
        let plugin = nova.id;
        let Some(found) = project.track(id) else {
            panic!("the track vanished after it was added");
        };
        match wavelyne_project::chain::add_device(found, nova, 0) {
            Ok(gesture) => commit(&mut project, gesture, 3),
            Err(refusal) => panic!("the chain refused the plugin: {refusal:?}"),
        }
        (Self::wired(project, plugin), path)
    }

    /// The project, wired the way the application wires it.
    fn wired(project: Project, plugin: DeviceId) -> Self {
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let mut playback = Playback::new(RATE);
        playback.reproject(&project);
        projection.wire_streams(&project, &mut mixer, &playback);
        Self {
            project,
            mixer,
            projection,
            plugin,
        }
    }

    /// The mix, with whatever `plugins` supplies.
    fn mix(&self, plugins: &mut dyn Plugins) -> Vec<f32> {
        match bounce::render_hosted(
            &self.project,
            &self.mixer,
            &self.projection,
            RATE,
            None,
            bounce::Reading::Audible,
            RATE as usize / 4,
            plugins,
            wavelyne_app::exporting::silent(),
        ) {
            Ok(samples) => samples,
            Err(error) => panic!("the mix did not render: {error}"),
        }
    }
}

/// ⛔ **The stand-in plugin**: its signature is a gain of [`SIGNATURE`], and it
/// is as late as it says it is.
struct Nova {
    gain: f64,
    latency: u32,
    /// One delay line per channel, `latency` frames long.
    lines: Vec<VecDeque<f64>>,
    /// Frames it processed, shared with the supplier that made it.
    processed: Arc<AtomicUsize>,
}

impl ForeignDevice for Nova {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[wavelyne_dsp::device::TimedNote],
        _events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        _context: wavelyne_dsp::device::Context,
    ) {
        // ⚠ Planar, `CHANNELS · frames` — the shape the rack hands a device.
        let frames = samples.len() / CHANNELS;
        for (lane, line) in self.lines.iter_mut().enumerate() {
            for frame in 0..frames {
                let at = lane * frames + frame;
                line.push_back(samples[at] * self.gain);
                samples[at] = line.pop_front().unwrap_or(0.0);
            }
        }
        self.processed.fetch_add(frames, Ordering::Relaxed);
    }

    fn latency_samples(&self) -> u32 {
        self.latency
    }

    fn name(&self) -> &str {
        "Nova"
    }
}

/// ⛔ **A machine that has the plugin**, counting what the export asked of it.
struct Installed {
    key: [u8; 16],
    gain: f64,
    latency: u32,
    processed: Arc<AtomicUsize>,
    taken: usize,
    rewinds: usize,
}

impl Installed {
    fn new(plugin: DeviceId, gain: f64, latency: u32) -> Self {
        Self {
            key: plugin.to_bytes(),
            gain,
            latency,
            processed: Arc::new(AtomicUsize::new(0)),
            taken: 0,
            rewinds: 0,
        }
    }

    fn processed(&self) -> usize {
        self.processed.load(Ordering::Relaxed)
    }
}

impl Voices for Installed {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        if key != self.key {
            return None;
        }
        self.taken += 1;
        let length = self.latency as usize;
        Some(Box::new(Nova {
            gain: self.gain,
            latency: self.latency,
            lines: (0..CHANNELS)
                .map(|_| std::iter::repeat_n(0.0, length).collect())
                .collect(),
            processed: Arc::clone(&self.processed),
        }))
    }
}

impl Plugins for Installed {
    fn rewind(&mut self) {
        self.rewinds += 1;
    }

    fn absent(&self, key: [u8; 16]) -> Option<String> {
        (key != self.key).then(|| "not the plugin under test".to_owned())
    }
}

/// ⛔ **A machine that does not have it** — the missing-plugin placeholder.
struct NotHere;

impl Voices for NotHere {
    fn take(&mut self, _key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        None
    }
}

impl Plugins for NotHere {
    fn rewind(&mut self) {}

    fn absent(&self, _key: [u8; 16]) -> Option<String> {
        Some("not on this machine".to_owned())
    }
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0_f32, |worst, sample| worst.max(sample.abs()))
}

/// ⛔⛔ **THE ONE THAT MATTERS: THE PLUGIN'S SIGNATURE IS IN THE EXPORT.**
///
/// ▶ Red before TASK-368: the bounce built every plan with `NoVoices`, the
/// plugin was a placeholder, and the export came out at the piano's own level.
#[test]
fn the_plugins_signature_is_in_the_export() {
    let song = Song::new(1, 0);
    let bare = song.mix(&mut NoVoices);
    let mut nova = Installed::new(song.plugin, SIGNATURE, 0);
    let through = song.mix(&mut nova);

    // ⚠ The presence half: a silent piano would make the ratio meaningless.
    let (bare_peak, through_peak) = (peak(&bare), peak(&through));
    assert!(
        bare_peak > 0.01,
        "the piano was silent, so this proves nothing: {bare_peak}"
    );
    assert!(
        nova.processed() > 0,
        "⛔ the plugin never processed a block of the export — the bounce left it out"
    );
    #[allow(clippy::cast_possible_truncation)]
    let expected = bare_peak * SIGNATURE as f32;
    assert!(
        (through_peak - expected).abs() < bare_peak * 0.02,
        "⛔ the export does not carry the plugin's signature: {bare_peak} came out as \
         {through_peak}, and through the plugin it is {expected}"
    );
    assert_eq!(
        through.len(),
        bare.len(),
        "the plugin changed the export's length"
    );
}

/// ⛔⛔ **A LATE PLUGIN IS COUNTED: THE EXPORT STILL STARTS ON THE SONG'S FIRST
/// FRAME, AND IS THE SAME LENGTH.**
///
/// ⚠ The plugin delays by the 480 frames it declares, as a look-ahead limiter
/// does; the render drops what the graph's compensation adds, so a clip placed
/// at one second is heard at one second, through the plugin or not.
///
/// ⚠ **The project records no delay for it**, so the render without the plugin
/// is the song with no plugin at all. A placeholder that records one counts it
/// in the levelling and delays nothing on its own track (`Mixer::to_graph`), so
/// that track would come out early by it — a different question from this one.
#[test]
fn a_late_plugin_still_starts_on_the_songs_first_frame() {
    let (song, path) = Song::a_tone(0);
    let bare = song.mix(&mut NoVoices);
    let mut nova = Installed::new(song.plugin, 1.0, 480);
    let through = song.mix(&mut nova);
    let _ = std::fs::remove_file(&path);

    assert!(
        nova.processed() > 0,
        "⛔ the plugin never processed a block, so its delay was never in the export"
    );
    assert_eq!(
        through.len(),
        bare.len(),
        "a late plugin changed the export's length"
    );
    for (what, render) in [("without the plugin", &bare), ("through it", &through)] {
        let left: Vec<f32> = render.chunks(2).map(|frame| frame[0]).collect();
        let first = left.iter().position(|sample| sample.abs() > 1e-3);
        let last = left.iter().rposition(|sample| sample.abs() > 1e-3);
        let (Some(first), Some(last)) = (first, last) else {
            panic!("⛔ the clip was never heard {what}");
        };
        assert!(
            first.abs_diff(48_000) <= 1,
            "⛔ the clip placed at 1.0 s starts at frame {first} {what} — the export is off the \
             grid by the plugin's delay"
        );
        assert!(
            last.abs_diff(71_999) <= 1,
            "the clip placed to end at 1.5 s ends at frame {last} {what}"
        );
    }
}

/// ⛔⛔ **EVERY FILE OF THE EXPORT — THE MIX AND EVERY STEM — RUNS THROUGH THE
/// PLUGINS, AND EACH STARTS FROM A REWOUND ONE.**
///
/// ▶ The companion export renders the mix, then one stem per track, through
/// the same instances. Without a rewind before each, stem two started with
/// whatever stem one's tail left ringing in the plugin.
#[test]
fn every_file_of_the_export_runs_through_the_plugins_rewound() {
    let song = Song::new(2, 0);
    let into = std::env::temp_dir().join(format!("wavelyne-export-hosted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&into);
    let mut nova = Installed::new(song.plugin, SIGNATURE, 0);
    let report = match companion::export_hosted(
        &song.project,
        &song.mixer,
        &song.projection,
        &into,
        &wavelyne_app::exporting::ExportSettings::default(),
        &mut nova,
        &|_| {},
    ) {
        Ok(report) => report,
        Err(error) => panic!("the export refused: {error}"),
    };
    assert!(report.master, "the default export writes the mix");
    assert_eq!(report.stems, 2);

    // ⛔ The mix and both stems: three renders, three rewinds.
    assert_eq!(
        nova.rewinds, 3,
        "⛔ {} renders were rewound for a mix and two stems — a stem starts with the last \
         file's tail in the plugin",
        nova.rewinds
    );
    assert!(
        nova.taken >= 3,
        "⛔ the plugin was handed to {} plans for three files",
        nova.taken
    );
    assert!(
        nova.processed() > 0,
        "⛔ the plugin never processed a block"
    );

    let Ok(readme) = std::fs::read_to_string(into.join("README.txt")) else {
        panic!("no README to read");
    };
    assert!(
        readme.contains("every VST 3 and CLAP on the session is rendered"),
        "the README does not say the plugins are in the audio:\n{readme}"
    );
    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔ **A PLUGIN THE EXPORT COULD NOT RUN IS NAMED, AND THE EXPORT STILL
/// RENDERS** — the missing-plugin placeholder.
#[test]
fn a_plugin_the_export_could_not_run_is_named_and_the_export_still_renders() {
    let song = Song::new(1, 0);
    let into =
        std::env::temp_dir().join(format!("wavelyne-export-missing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&into);
    let report = match companion::export_hosted(
        &song.project,
        &song.mixer,
        &song.projection,
        &into,
        &wavelyne_app::exporting::ExportSettings::default(),
        &mut NotHere,
        &|_| {},
    ) {
        Ok(report) => report,
        Err(error) => panic!("a missing plugin stopped the export: {error}"),
    };
    assert!(report.master && report.stems == 1, "{report:?}");
    let Ok(readme) = std::fs::read_to_string(into.join("README.txt")) else {
        panic!("no README to read");
    };
    assert!(
        readme.contains("Nova, on Keys: not on this machine"),
        "the README does not name the plugin it rendered without:\n{readme}"
    );
    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔⛔ **THE EXPORT RENDERS THROUGH THE DOOR THAT TAKES THE PLUGINS.**
///
/// ⚠ `bounce::render` still exists — `NoVoices`, for the gates and MixSir's
/// card — and the last time a defaulting door existed, the export called it
/// (`Mixer::to_graph`, found by `/simplify`). So the companion export is READ:
/// every render in it is `render_hosted`, handed the plugins it was given.
#[test]
fn the_companion_export_renders_through_the_door_that_takes_the_plugins() {
    let whole = match std::fs::read_to_string("src/companion.rs") {
        Ok(text) => text,
        Err(error) => panic!("companion.rs is where it was: {error}"),
    };
    let production = whole
        .find("#[cfg(test)]")
        .map_or(&whole[..], |at| &whole[..at]);
    let code: String = production
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    // ⚠ Since TASK-422 every file of the export is written as it renders:
    // `render_streaming` is the same door, streamed, and takes the plugins too.
    let hosted = code.matches("bounce::render_hosted(").count()
        + code.matches("bounce::render_streaming(").count();
    assert!(
        hosted >= 2,
        "the companion export no longer renders through `render_hosted` or `render_streaming` ({hosted} calls), so \
         this gate checks nothing"
    );
    assert!(
        !code.contains("bounce::render("),
        "⛔ the companion export calls `bounce::render`, which renders every plugin as a \
         placeholder — the export is silent of the producer's plugins again"
    );
    assert_eq!(
        code.matches("&mut *plugins,").count(),
        hosted,
        "a render in the companion export is not handed the plugins the export was given"
    );
}
