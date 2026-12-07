//! ⛔⛔ **TASK-367's GATE: WHAT A DRAG OUT OF THE ARRANGEMENT HANDS OVER.**
//!
//! ▶ A track, several tracks or the whole arrangement dragged out of Wavelyne,
//! as MIDI (a `.mid` per part, or one type-1) or as audio with the mix kept.
//! This drives `wavelyne_app::dragout` — what `src-tauri`'s `drag_prepare`
//! renders on its thread — writes every file into a folder the way
//! `freally_drag::spill` spools it, and reads back **the files**: the MIDI
//! through Wavelyne's own reader, the audio sample by sample against a bounce
//! of the same tracks.
//!
//! ⚠ **What this cannot see is the drop.** The native drag source — OLE on
//! Windows, Cocoa on macOS, GTK on Linux — is `freally-drag`'s, tested there;
//! a file landing in Explorer or another DAW is a `Live-To-Do.md` row.

use std::path::{Path, PathBuf};

use wavelyne_app::bounce::{self, Reading};
use wavelyne_app::dragout::{self, DragError, Files, Session, Subject};
use wavelyne_app::exporting::{self, ExportSettings};
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::{Mixer, NoVoices, SoloMode};
use wavelyne_explorer::smf;
use wavelyne_project::project::{Project, TempoCurve, TempoMark};
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId, TrackId};

// ⚠ An integration test binary links the whole crate's dependency list.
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
use wavelyne_dsp as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// The rate every render here runs at — `ExportSettings::default`'s.
const RATE: u32 = 48_000;

/// The song's first tempo, and the one it drops to at bar 3.
const FIRST_BPM: f64 = 140.0;
const LATER_BPM: f64 = 70.0;

fn note(start_tick: u64, length_ticks: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
        velocity: 100,
        release_velocity: 64,
        // ⚠ A fixture note plays every time, at the velocity it was written at.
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

/// One part as the song holds it: which track, the pitch it plays, and the
/// bar its one-bar clip of quarter notes starts on.
struct Part {
    id: TrackId,
    pitch: u8,
    bar: u64,
}

/// ⛔ **A song with a tempo change in it**, so a file whose notes are right in
/// ticks and wrong in time cannot pass: 140 BPM, dropping to 70 at bar 3.
///
/// - **Part 1**, a piano, quarter notes through bar 1;
/// - **Part 2**, a piano, quarter notes through bar 3 — after the change;
/// - **Empty**, a MIDI track with no clip at all.
struct Rig {
    project: Project,
    mixer: Mixer,
    projection: Projection,
    parts: Vec<Part>,
    empty: TrackId,
}

impl Rig {
    fn new() -> Self {
        Self::named("Cold Iron")
    }

    /// [`Rig::new`], the project called `name`.
    fn named(name: &str) -> Self {
        let mut project = Project::new(AuthorId::nil(), name, 0);
        let ppq = u64::from(project.ppq());
        let bar = ppq * 4;
        commit(
            &mut project,
            ops::set_tempo_map(vec![
                TempoMark {
                    tick: 0,
                    bpm: FIRST_BPM,
                    curve: TempoCurve::Instant,
                },
                TempoMark {
                    tick: 2 * bar,
                    bpm: LATER_BPM,
                    curve: TempoCurve::Instant,
                },
            ]),
            1,
        );

        let mut parts = Vec::new();
        for (index, (pitch, at)) in [(48_u8, 0_u64), (60, 2)].into_iter().enumerate() {
            let name = format!("Part {}", index + 1);
            let track = Track::new(TrackKind::Midi, name.clone());
            let id = track.id;
            commit(&mut project, ops::add_track(track), 2);

            let mut source = MidiSource::empty(name, bar);
            for beat in 0..4 {
                let one = note(beat * ppq, ppq / 2, pitch);
                source.notes.insert(one.id, one);
            }
            let source_id = source.id;
            commit(&mut project, ops::add_midi_source(source), 3);
            commit(
                &mut project,
                ops::place_pattern(id, source_id, at * bar, bar, "Verse"),
                4,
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
                Ok(gesture) => commit(&mut project, gesture, 5),
                Err(refusal) => panic!("the chain refused an instrument: {refusal:?}"),
            }
            parts.push(Part { id, pitch, bar: at });
        }

        let empty = Track::new(TrackKind::Midi, "Empty");
        let empty_id = empty.id;
        commit(&mut project, ops::add_track(empty), 6);

        let mut rig = Self {
            project,
            mixer: Mixer::new(),
            projection: Projection::new(),
            parts,
            empty: empty_id,
        };
        rig.reproject();
        rig
    }

    /// ⚠ The mixer the session would hold after an edit, wired as the session
    /// wires it.
    fn reproject(&mut self) {
        self.mixer = Mixer::new();
        self.projection = Projection::new();
        self.projection.apply(&self.project, &mut self.mixer);
        let mut playback = Playback::new(RATE);
        playback.reproject(&self.project);
        self.projection
            .wire_streams(&self.project, &mut self.mixer, &playback);
    }

    fn edit(&mut self, gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>)) {
        commit(&mut self.project, gesture, 7);
        self.reproject();
    }

    fn session(&self) -> Session<'_> {
        Session {
            project: &self.project,
            mixer: &self.mixer,
            projection: &self.projection,
        }
    }

    fn midi(&self, subject: &Subject) -> Files {
        match dragout::midi(&self.project, subject) {
            Ok(files) => files,
            Err(error) => panic!("the MIDI drag refused: {error}"),
        }
    }

    fn audio(&self, subject: &Subject) -> Files {
        let done = dragout::audio(
            self.session(),
            subject,
            &ExportSettings::default(),
            &mut NoVoices,
            &|_, _| true,
        );
        match done {
            Ok(files) => files,
            Err(error) => panic!("the audio drag refused: {error}"),
        }
    }

    /// ⛔ **The same tracks, bounced** — what a dragged stem has to equal.
    ///
    /// `soloed` are pressed together on a copy with every mute cleared, the way
    /// a picked part is rendered; `None` is the session as it plays.
    fn bounce(&self, soloed: Option<&[TrackId]>) -> Vec<f32> {
        let mut mixer = self.mixer.clone();
        if let Some(tracks) = soloed {
            mixer.clear_mutes();
            mixer.clear_solos();
            for track in tracks {
                let Some(channel) = self.projection.channel_of(*track) else {
                    panic!("a track has no channel");
                };
                mixer.press_solo(channel, SoloMode::Add);
            }
        }
        let tail = ExportSettings::default().tail_frames(RATE);
        match bounce::render(
            &self.project,
            &mixer,
            &self.projection,
            RATE,
            None,
            Reading::Audible,
            tail,
            exporting::silent(),
        ) {
            Ok(samples) => samples,
            Err(error) => panic!("the bounce refused: {error}"),
        }
    }

    fn ppq(&self) -> u64 {
        u64::from(self.project.ppq())
    }
}

/// A folder nobody else is using.
fn temp(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "wavelyne-dragout-{name}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    path
}

/// ⛔ **A spool this gate wrote: its paths, and its folder gone when it is
/// dropped** — A1-11. ▶ Every call left a folder in `%TEMP%` for good.
struct Spooled {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}

impl std::ops::Deref for Spooled {
    type Target = [PathBuf];

    fn deref(&self) -> &[PathBuf] {
        &self.paths
    }
}

impl Drop for Spooled {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// ⛔ **Write the files where a drop target will read them**, the way
/// `freally_drag::spill` does — the name joined to the folder, the bytes as
/// they are — and answer the paths. ⚠ It refuses a name `spill` would refuse,
/// so a name that would fail the real spool fails here first.
fn spool(files: &[(String, Vec<u8>)]) -> Spooled {
    // ⚠ The guard first, so a name refused below still takes its folder away.
    let mut spooled = Spooled {
        dir: temp("spool"),
        paths: Vec::new(),
    };
    if let Err(error) = std::fs::create_dir_all(&spooled.dir) {
        panic!("could not make the spool: {error}");
    }
    for (name, bytes) in files {
        assert!(plain(name), "{name:?} is not a plain file name");
        let path = spooled.dir.join(name);
        if let Err(error) = std::fs::write(&path, bytes) {
            panic!("could not write {name}: {error}");
        }
        spooled.paths.push(path);
    }
    spooled
}

/// `freally_drag::is_plain_name`'s rule, as a drop target needs it.
///
/// ⛔ **Its device rule too** — A1-7: `is_plain_name` refuses every name whose
/// stem Windows opens as a device, `COM0` and `LPT¹` among them, and this copy
/// left the rule out, so a drag the real spool refuses passed here.
fn plain(name: &str) -> bool {
    const RESERVED: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    !name.is_empty()
        && !name.starts_with(' ')
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || RESERVED.contains(&c))
        && !device(name)
}

/// `freally_drag`'s `is_windows_device`, word for word in effect: the stem
/// before the first dot, its trailing spaces off, against the reserved names.
fn device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut chars = stem.chars();
    let family: String = chars.by_ref().take(3).collect();
    let rest: Vec<char> = chars.collect();
    (family == "COM" || family == "LPT") && matches!(rest.as_slice(), ['0'..='9' | '¹' | '²' | '³'])
}

fn read(path: &Path) -> Vec<u8> {
    match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("could not read {}: {error}", path.display()),
    }
}

fn names(files: &[(String, Vec<u8>)]) -> Vec<&str> {
    files.iter().map(|(name, _)| name.as_str()).collect()
}

// ── MIDI ──────────────────────────────────────────────────────────────────

/// Where a tick of this song falls, in seconds: 140 BPM to bar 3, 70 after.
fn seconds_at(rig: &Rig, tick: u64) -> f64 {
    let change = 8 * rig.ppq();
    let beats = |ticks: u64| ticks as f64 / rig.ppq() as f64;
    if tick <= change {
        beats(tick) * 60.0 / FIRST_BPM
    } else {
        beats(change) * 60.0 / FIRST_BPM + beats(tick - change) * 60.0 / LATER_BPM
    }
}

/// ⛔ **A file's notes, read back by Wavelyne's own reader, against the part's
/// own** — the pitch, and every start in seconds, which is the tempo map.
fn assert_holds(rig: &Rig, bytes: &[u8], parts: &[&Part]) {
    let read = match smf::read(bytes) {
        Ok(read) => read,
        Err(error) => panic!("the dragged file is not MIDI Wavelyne reads: {error:?}"),
    };
    let mut expected: Vec<(f64, u8)> = parts
        .iter()
        .flat_map(|part| {
            (0..4).map(move |beat| {
                let tick = part.bar * 4 * rig.ppq() + beat * rig.ppq();
                (seconds_at(rig, tick), part.pitch)
            })
        })
        .collect();
    expected.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let got: Vec<(f64, u8)> = read.notes.iter().map(|n| (n.start, n.key)).collect();
    assert_eq!(
        got.len(),
        expected.len(),
        "every note, and no others: {got:?}"
    );
    for ((at, key), (want_at, want_key)) in got.iter().zip(&expected) {
        assert_eq!(key, want_key, "the notes come back at their pitch");
        assert!(
            (at - want_at).abs() < 1e-3,
            "a note at {at:.4} s should be at {want_at:.4} s — the tempo map is in the file"
        );
    }
}

/// `MThd`'s format and track count, and every track's name, out of the bytes.
fn chunks(bytes: &[u8]) -> (u16, u16, Vec<String>) {
    assert_eq!(&bytes[..4], b"MThd", "a Standard MIDI File");
    let format = u16::from_be_bytes([bytes[8], bytes[9]]);
    let count = u16::from_be_bytes([bytes[10], bytes[11]]);
    let mut at = 14;
    let mut named = Vec::new();
    while at + 8 <= bytes.len() {
        let length =
            u32::from_be_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]])
                as usize;
        let body = &bytes[at + 8..at + 8 + length];
        if let Some(found) = body.windows(2).position(|pair| pair == [0xFF, 0x03]) {
            let size = usize::from(body[found + 2]);
            named.push(String::from_utf8_lossy(&body[found + 3..found + 3 + size]).into_owned());
        }
        at += 8 + length;
    }
    (format, count, named)
}

#[test]
fn one_track_drags_as_its_own_midi_file_with_the_tempo_in_it() {
    let rig = Rig::new();
    let second = &rig.parts[1];
    let files = rig.midi(&Subject::Tracks(vec![second.id]));

    assert_eq!(
        names(&files.files),
        ["Part 2.mid"],
        "one file, named for the part"
    );
    assert!(
        files.alternative.is_empty(),
        "one part has one layout, so Ctrl has nothing to choose between"
    );
    let paths = spool(&files.files);
    // ⛔ Part 2 sits AFTER the tempo change, so a file written in ticks with
    // the wrong tempo map puts every note in the wrong place.
    assert_holds(&rig, &read(&paths[0]), &[second]);
}

#[test]
fn several_tracks_drag_as_a_file_per_part_and_ctrl_holds_one_type_one() {
    let rig = Rig::new();
    // ⚠ Picked in the other order: they land in the order the arrangement shows.
    let files = rig.midi(&Subject::Tracks(vec![rig.parts[1].id, rig.parts[0].id]));

    assert_eq!(
        names(&files.files),
        ["01-Part 1.mid", "02-Part 2.mid"],
        "a .mid per part, numbered in the arrangement's order"
    );
    let paths = spool(&files.files);
    assert_holds(&rig, &read(&paths[0]), &[&rig.parts[0]]);
    assert_holds(&rig, &read(&paths[1]), &[&rig.parts[1]]);

    assert_eq!(names(&files.alternative), ["Cold Iron.mid"]);
    let whole = spool(&files.alternative);
    let bytes = read(&whole[0]);
    let (format, count, named) = chunks(&bytes);
    assert_eq!(format, 1, "type 1, which keeps every part on its own track");
    assert_eq!(count, 3, "the tempo track, and one per part");
    assert_eq!(
        named,
        ["Part 1", "Part 2"],
        "each part's track carries its name"
    );
    assert_holds(&rig, &bytes, &[&rig.parts[0], &rig.parts[1]]);
}

#[test]
fn the_arrangement_drags_every_part_that_holds_notes() {
    let rig = Rig::new();
    let files = rig.midi(&Subject::Arrangement);
    assert_eq!(
        names(&files.files),
        ["01-Part 1.mid", "02-Part 2.mid"],
        "every part with notes; a track with none would be an empty clip"
    );
    let paths = spool(&files.files);
    assert_holds(&rig, &read(&paths[1]), &[&rig.parts[1]]);
    assert_eq!(names(&files.alternative), ["Cold Iron.mid"]);
    let whole = spool(&files.alternative);
    assert_holds(&rig, &read(&whole[0]), &[&rig.parts[0], &rig.parts[1]]);
}

#[test]
fn a_track_with_no_notes_is_refused_rather_than_handed_over_empty() {
    let rig = Rig::new();
    match dragout::midi(&rig.project, &Subject::Tracks(vec![rig.empty])) {
        Err(DragError::NoNotes) => {}
        other => panic!("an empty track dragged as MIDI answered {other:?}"),
    }
    match dragout::midi(&rig.project, &Subject::Tracks(vec![TrackId::new()])) {
        Err(DragError::NoSuchTrack) => {}
        other => panic!("a track that is not in the project answered {other:?}"),
    }
    match dragout::midi(&rig.project, &Subject::Tracks(Vec::new())) {
        Err(DragError::Nothing) => {}
        other => panic!("nothing picked answered {other:?}"),
    }
}

// ── Audio ─────────────────────────────────────────────────────────────────

/// ⛔ **A dragged `.wav` read back** — its rate, and every sample as `f32`.
///
/// ⚠ Read from the bytes, not trusted from the writer: a header that says
/// 48 kHz over samples at another rate is a file a DAW plays at the wrong pitch.
fn wav(bytes: &[u8]) -> (u32, Vec<f32>) {
    assert_eq!(&bytes[..4], b"RIFF", "a RIFF file");
    assert_eq!(&bytes[8..12], b"WAVE", "a WAVE file");
    let le16 = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let le32 =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let (mut rate, mut bits, mut channels, mut samples) = (0, 0, 0, None);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let length = le32(at + 4) as usize;
        let body = at + 8;
        match &bytes[at..at + 4] {
            b"fmt " => {
                channels = le16(body + 2);
                rate = le32(body + 4);
                bits = le16(body + 14);
            }
            b"data" => {
                let data = &bytes[body..body + length];
                samples = Some(match bits {
                    16 => data
                        .chunks_exact(2)
                        .map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32_768.0)
                        .collect::<Vec<f32>>(),
                    24 => data
                        .chunks_exact(3)
                        .map(|s| {
                            (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0
                        })
                        .collect(),
                    32 => data
                        .chunks_exact(4)
                        .map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
                        .collect(),
                    other => panic!("a {other}-bit WAV is not one Wavelyne writes"),
                });
            }
            _ => {}
        }
        at = body + length + (length & 1);
    }
    assert_eq!(channels, 2, "stereo, as every bounce is");
    let Some(samples) = samples else {
        panic!("the WAV has no data chunk");
    };
    (rate, samples)
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |worst: f32, s| worst.max(s.abs()))
}

/// ⛔ **The dragged audio is the bounce**, sample for sample, to within what
/// 24 bits can hold — and neither is silence, or two empty files would agree.
fn assert_same_audio(got: &[f32], want: &[f32], what: &str) {
    assert!(
        peak(want) > 0.01,
        "{what}: the bounce it is held to is silence"
    );
    assert_eq!(
        got.len(),
        want.len(),
        "{what}: as long as the bounce, frame for frame"
    );
    let worst = got
        .iter()
        .zip(want)
        .map(|(a, b)| (a - b.clamp(-1.0, 1.0)).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        worst < 1e-4,
        "{what}: a sample is {worst} away from the bounce"
    );
}

/// The one file of a set, spooled, read back.
fn heard(files: &[(String, Vec<u8>)], index: usize) -> Vec<f32> {
    let paths = spool(files);
    let (rate, samples) = wav(&read(&paths[index]));
    assert_eq!(rate, RATE, "at the rate Settings ▸ Export chose");
    samples
}

#[test]
fn one_track_drags_as_its_stem_with_the_mix_kept() {
    let mut rig = Rig::new();
    let first = rig.parts[0].id;
    let at_unity = rig.bounce(Some(&[first]));
    // ⛔ **The fader is part of the mix**, so a dragged stem that ignored it
    // would come out twelve decibels too loud.
    rig.edit(ops::set_track_gain(first, -12.0));

    let files = rig.audio(&Subject::Tracks(vec![first]));
    assert_eq!(
        names(&files.files),
        ["Part 1.wav"],
        "one file, named for the track"
    );
    assert!(files.alternative.is_empty(), "one track has one layout");

    let got = heard(&files.files, 0);
    assert_same_audio(&got, &rig.bounce(Some(&[first])), "Part 1's stem");
    let ratio = peak(&got) / peak(&at_unity);
    assert!(
        (ratio - 0.251).abs() < 0.03,
        "the fader's -12 dB is in the file: it is {ratio:.3} of the unity bounce"
    );
}

#[test]
fn a_muted_track_still_drags_its_sound() {
    let mut rig = Rig::new();
    let first = rig.parts[0].id;
    rig.edit(ops::set_track_flag(
        first,
        wavelyne_project::op::TrackField::Muted,
        true,
    ));
    // ⛔ A producer who picks up a muted part is asking for its sound: a
    // silent `.wav` that looks right is the worst answer there is.
    let files = rig.audio(&Subject::Tracks(vec![first]));
    assert_same_audio(
        &heard(&files.files, 0),
        &rig.bounce(Some(&[first])),
        "a muted part",
    );
}

#[test]
fn several_tracks_drag_as_stems_and_ctrl_as_their_mix() {
    let rig = Rig::new();
    let (first, second) = (rig.parts[0].id, rig.parts[1].id);
    let files = rig.audio(&Subject::Tracks(vec![second, first]));

    assert_eq!(
        names(&files.files),
        ["01-Part 1.wav", "02-Part 2.wav"],
        "a stem per track, in the arrangement's order"
    );
    let one = heard(&files.files, 0);
    let two = heard(&files.files, 1);
    assert_same_audio(&one, &rig.bounce(Some(&[first])), "Part 1's stem");
    assert_same_audio(&two, &rig.bounce(Some(&[second])), "Part 2's stem");

    assert_eq!(names(&files.alternative), ["Cold Iron.wav"]);
    let mixed = heard(&files.alternative, 0);
    assert_same_audio(
        &mixed,
        &rig.bounce(Some(&[first, second])),
        "the two, mixed",
    );
    // ⚠ And the mix is the two stems summed — nothing on the master bends it.
    let summed: Vec<f32> = one.iter().zip(&two).map(|(a, b)| a + b).collect();
    assert_same_audio(&mixed, &summed, "the mix against its stems");
}

#[test]
fn the_arrangement_drags_every_track_that_sounds_and_ctrl_drags_the_mix() {
    let mut rig = Rig::new();
    let (first, second) = (rig.parts[0].id, rig.parts[1].id);
    rig.edit(ops::set_track_flag(
        second,
        wavelyne_project::op::TrackField::Muted,
        true,
    ));
    let files = rig.audio(&Subject::Arrangement);

    // ⚠ The empty track is not here: its stem would be a silent file.
    assert_eq!(names(&files.files), ["01-Part 1.wav", "02-Part 2.wav"]);
    assert_same_audio(
        &heard(&files.files, 1),
        &rig.bounce(Some(&[second])),
        "a muted part's stem",
    );

    // ⛔ **The mix is what the session plays**, mutes and all (CRAPP2): Part 2
    // is muted, so the mix is Part 1 alone.
    assert_eq!(names(&files.alternative), ["Cold Iron.wav"]);
    let mix = heard(&files.alternative, 0);
    assert_same_audio(&mix, &rig.bounce(None), "the session's mix");
    assert_same_audio(
        &mix,
        &rig.bounce(Some(&[first])),
        "the mix, with the muted part out",
    );
}

#[test]
fn a_track_with_nothing_to_hear_is_refused() {
    let rig = Rig::new();
    match dragout::audio(
        rig.session(),
        &Subject::Tracks(vec![rig.empty]),
        &ExportSettings::default(),
        &mut NoVoices,
        &|_, _| true,
    ) {
        Err(DragError::NothingToHear) => {}
        other => panic!("an empty track dragged as audio answered {other:?}"),
    }
}

#[test]
fn a_drag_let_go_of_stops_between_renders_and_leaves_nothing_behind() {
    let rig = Rig::new();
    let asked = std::cell::Cell::new(0_u32);
    // ⚠ Wanted for the first render and not after it — the producer let go.
    let step = |_: usize, _: usize| {
        asked.set(asked.get() + 1);
        asked.get() == 1
    };
    match dragout::audio(
        rig.session(),
        &Subject::Arrangement,
        &ExportSettings::default(),
        &mut NoVoices,
        &step,
    ) {
        Err(DragError::Cancelled) => {}
        other => panic!("a render nobody wants any more answered {other:?}"),
    }
    // ⚠ And nothing behind on disk by construction: a drag's audio is encoded
    // in memory (`export::encode`) and only the spool writes it — there is no
    // scratch folder any more to find empty.
}

// ── Closeout 369.2 ────────────────────────────────────────────────────────

/// ⛔⛔ **A1-6 — A TEMPO RAMP REACHES THE DRAGGED FILE AS IT PLAYS.** The file
/// carried each mark's `(tick, bpm)` and dropped the curve, so a ramp became a
/// step at its end and every note after the ramp's start landed late in the
/// DAW it was dropped into.
///
/// ⚠ **Within one millisecond** of where the project plays each note — the
/// ramp is written as a step per sixteenth, each the tempo that takes the
/// sixteenth exactly as long as the ramp does, so what is left is the file's
/// own microsecond rounding.
#[test]
fn a_tempo_ramp_reaches_the_dragged_file_as_it_plays() {
    let mut project = Project::new(AuthorId::nil(), "Ramp", 0);
    let ppq = u64::from(project.ppq());
    let bar = ppq * 4;
    // 120 BPM, easing to 60 over four bars, then holding.
    commit(
        &mut project,
        ops::set_tempo_map(vec![
            TempoMark {
                tick: 0,
                bpm: 120.0,
                curve: TempoCurve::Instant,
            },
            TempoMark {
                tick: 4 * bar,
                bpm: 60.0,
                curve: TempoCurve::Linear,
            },
        ]),
        1,
    );
    let track = Track::new(TrackKind::Midi, "Lead");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 2);
    // ⚠ A note every three sixteenths — most of them between the steps.
    let mut source = MidiSource::empty("Lead", 6 * bar);
    let mut starts = Vec::new();
    let mut tick = 0;
    while tick < 6 * bar {
        let one = note(tick, ppq / 8, 60);
        source.notes.insert(one.id, one);
        starts.push(tick);
        tick += ppq * 3 / 4;
    }
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 3);
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, 6 * bar, "Lead"),
        4,
    );

    let files = match dragout::midi(&project, &Subject::Tracks(vec![id])) {
        Ok(files) => files,
        Err(error) => panic!("the MIDI drag refused: {error}"),
    };
    let read = match smf::read(&files.files[0].1) {
        Ok(read) => read,
        Err(error) => panic!("the dragged file is not MIDI Wavelyne reads: {error:?}"),
    };
    assert_eq!(read.notes.len(), starts.len(), "every note, and no others");
    let worst = read
        .notes
        .iter()
        .zip(&starts)
        .map(|(heard, tick)| (heard.start - project.seconds_at(*tick)).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        worst < 0.001,
        "⛔ a note in the dragged file starts {:.1} ms away from where the project plays it",
        worst * 1_000.0
    );
}

/// ⛔⛔ **A1-7 — A PROJECT OR A PART NAMED LIKE A DEVICE STILL DRAGS.** The
/// product's device rule knew `COM1`–`COM9` and `LPT1`–`LPT9`, and the spool's
/// knows `COM0`, `LPT0` and `COM¹`–`COM³` too — so a project called `COM0`
/// made every multi-track drag fail on its Ctrl file's name.
#[test]
fn a_project_or_part_named_like_a_device_still_drags() {
    let mut rig = Rig::named("COM0");
    let (first, second) = (rig.parts[0].id, rig.parts[1].id);
    rig.edit(ops::rename_track(second, "LPT¹"));
    let whole = rig.midi(&Subject::Tracks(vec![first, second]));
    let alone = rig.midi(&Subject::Tracks(vec![second]));
    for (name, _) in whole
        .files
        .iter()
        .chain(&whole.alternative)
        .chain(&alone.files)
    {
        assert!(
            plain(name),
            "⛔ {name:?} is a name the drag's spool refuses"
        );
    }
}

/// ⛔ **A1-11 — the spool this gate writes is gone once it has been read.**
/// Every call left `%TEMP%\wavelyne-dragout-spool-<pid>-<n>` behind.
#[test]
fn the_spool_this_gate_writes_is_gone_once_it_is_read() {
    let rig = Rig::new();
    let files = rig.midi(&Subject::Tracks(vec![rig.parts[0].id]));
    let folder = {
        let paths = spool(&files.files);
        assert!(!read(&paths[0]).is_empty());
        paths[0].parent().map(Path::to_path_buf)
    };
    let Some(folder) = folder else {
        panic!("a spooled file has no folder");
    };
    assert!(
        !folder.exists(),
        "⛔ the spool {} was left behind",
        folder.display()
    );
}
