//! ⛔⛔ **A PART DRAGGED FROM MIDI MASTER'S SONG MODE PLAYS HERE WHAT MIDI
//! MASTER RENDERS, TO THE BIT** — TASK-400B, the render test TASK-387A named
//! and TASK-398A carried: *"a part dropped from MIDI Master's own Song Mode
//! drag reads the same here as MIDI Master's render of it, to the factory's
//! tolerance."* The factory's tolerance is the bit
//! (`wavelyne-dsp`'s `the_factory_sounds_the_same.rs`), and so is this.
//!
//! ## MIDI Master's half is MIDI Master's own code, at the pinned tag
//!
//! Linked as a library for this test alone (`wavelyne-app`'s
//! dev-dependencies), never copied:
//!
//! - **the file** — `engine::midi::song_to_smf_with_carriers`, the writer its
//!   Song Mode drag calls (`plugin/src/bridge.rs`, `song_smf`), with a session
//!   blob on the conductor and one part carrier per part, each built as
//!   `plugin/src/reference.rs::carriers_in` builds a factory preset's:
//!   `{"preset": <format_id>, "library": SHARED_TAG}`;
//! - **its render of a part** — the part's notes as its renderers read them
//!   (`Song::flatten_parts`, resolved at `EXPORT_PASS`; each edge on the frame
//!   `part_to_stereo`'s own arithmetic gives it, the releases first) played on
//!   `synth::SynthEngine`, set to `parse_id(address).build()` and primed.
//!
//! ## Wavelyne's half is the product's own road
//!
//! The file goes through `drop::landing_for` and `drop::plan_landed` and is
//! committed; each part is then rendered by `bounce::render`, soloed — the
//! export's road, and the transport's: `Playback::plan_notes`, the mixer's
//! graph, the device built from its type id and its saved controls.
//!
//! ## Why it can be the bit
//!
//! Wavelyne Modelled Synth is a wrapper on the same `SynthEngine`, whose `process` is sample
//! by sample and keeps nothing per call (the tone control's coefficients are
//! rebuilt only when they change), so where a block is cut moves no sample; at
//! its defaults Wavelyne Modelled Synth's output stage multiplies by exactly 1 and its macro
//! row adds nothing. What lies between the device and the file is the track's
//! strip at its defaults: the fader at unity, ×1 exactly, and the pan law at
//! centre, `wavelyne_audio::mixer::pan_gains(0.0)` — constant power, −3.01 dB
//! (`mixer.rs`: *"A TRACK places, a bus tilts"*). It is applied to MIDI
//! Master's render as the graph applies it, and the two are then compared bit
//! for bit.
//!
//! ⛔⛔ **It found two orders the transport did not keep** (fixed in
//! `playback.rs`, `on_one_subtick_releases_go_first_and_a_chord_strikes_from_the_bottom`):
//! a pattern's notes are held by random id, so a whole-bar chord played again
//! could strike before the previous bar's release, which then let it go at
//! once; and a chord reached the voices in id order, so a pad with its own
//! randomness per voice played another chord than MIDI Master renders.
//!
//! ## Left out, each on purpose and measured (2026-11-04)
//!
//! - **MIDI Master's part controls** (`part_fx::apply_sound`). Its live and
//!   offline renders run the patch through the part's controls, whose sends
//!   are seeded from the preset when it is assigned — but each effect's
//!   `enabled` is then set from its mix, so a preset shipping a delay or a
//!   reverb switched off with a mix above zero plays WITH it there. All three
//!   presets here do (the pad and the piano their delay, the sub bass its delay
//!   and its reverb). The carrier names the preset, not the part's controls, so
//!   that is MIDI Master's to answer, not Wavelyne's to guess.
//! - **The lane's mix and the strip's pan law**, which are mixers rather than
//!   the part's sound: MIDI Master's `part_fx::mix_gains` at 0 dB and centre is
//!   0.99999994 a side; Wavelyne's strip is −3.01 dB at centre.
//! - **Voice seeding.** MIDI Master's offline stem seeds its voices from the
//!   clip's seed (`seed_voices`); its live playing does not, and neither does
//!   Wavelyne Modelled Synth, so this is the live render. All three presets draw on their
//!   voices' randomness, so a seeded render is another take of the same sound.

use std::collections::BTreeMap;

use engine::midi::{part_carrier, part_track_name, read_part_carriers, song_to_smf_with_carriers};
use engine::pattern::{
    Lane, LaneTrack, Note, Part, Pattern, PatternRef, Scale, Section, SectionKind, Song,
    EXPORT_PASS, PPQ,
};
use freally_library::library::{format_id, parse_id};
use synth::SynthEngine;

use wavelyne_app::bounce;
use wavelyne_app::drop::{self, DropLanded, Onto};
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_app::smf_import::LIBRARY_TAG;
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::track::{DeviceKind, Track};
use wavelyne_project::{AuthorId, Project};

// ⚠ An integration test links every dependency of its package.
use freally_extract as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// ⛔ **The library tag MIDI Master's plugin writes in a part carrier** —
/// `plugin/src/reference.rs::SHARED_TAG` at `shared-v31`. ⚠ Copied, because
/// the plugin is not a library Wavelyne links: a move to another tag fails
/// [`each_part_lands_on_its_exact_preset_because_the_carrier_names_this_build_s_library`]
/// until this is read again at that tag.
///
/// ▶ **Read again at `shared-v28` (`24b1ebef`), 2026-11-12: it still says
/// `shared-v27`.** MIDI Master cut the tag without moving its plugin's
/// constant, so a song its v28 build drags names a library this build calls
/// another's, and every part lands on its signature sound. The test is red on
/// that until MIDI Master's plugin names `shared-v28`; this copies what the
/// plugin writes, never what it should.
///
/// ▶ **Read again at `shared-v31` (`2d9cb4d2`), 2026-11-15: it says
/// `shared-v31`** — MIDI Master's `3393f885` moved it with the tag, and every
/// shared crate here moved to `shared-v31` with it.
///
/// ▶ **Read again at `shared-v34` (`b1d56d62`), 2026-12-04: it says `shared-v33`**, one tag
/// behind, as at v28; and at `shared-v35` (`618447ce`): `shared-v35`. So every shared crate here
/// moved to `shared-v35`, the one of the two whose plugin names its own library.
const PLUGIN_SHARED_TAG: &str = "shared-v35";

/// The rate a project renders at (`Project::new` opens at 48 kHz).
const RATE: u32 = 48_000;
/// ⚠ 25 frames a tick at 48 kHz, so every note of the song lands on a whole
/// frame in both apps' arithmetic.
const BPM: f32 = 120.0;
/// One second past the song, so the releases, the delays and the rooms ring out.
const TAIL: usize = 48_000;
/// A bar of 4/4 at MIDI Master's resolution (960, as Wavelyne's).
const BAR: u32 = PPQ * 4;

/// One part of the song, and the preset MIDI Master assigned it.
#[derive(Clone, Copy, Debug)]
struct Picked {
    part: Part,
    lane: Lane,
    /// The factory instrument, by Wavelyne's id.
    instrument: &'static str,
    /// Genre, variation, articulation and tone — MIDI Master's `format_id`'s
    /// last four fields.
    fields: (usize, usize, usize, usize),
}

/// ⛔ **A wavetable pad in another genre, variation and tone; a grand played
/// Staccato in a Dark tone (`repedal` off, a modelled engine); and a sub
/// bass's signature, the wavetable preset `0.0.0.0` names.**
const PICKED: [Picked; 3] = [
    Picked {
        part: Part::Chords,
        lane: Lane::Chords,
        instrument: "factory.warmpad",
        fields: (5, 9, 0, 3),
    },
    Picked {
        part: Part::Melody,
        lane: Lane::Melody,
        instrument: "factory.grandpiano",
        fields: (7, 2, 2, 1),
    },
    Picked {
        part: Part::Bass,
        lane: Lane::Bass,
        instrument: "factory.subbass",
        fields: (0, 0, 0, 0),
    },
];

impl Picked {
    /// ⛔ **MIDI Master's address for the preset** — its own `format_id`,
    /// through its own parser.
    fn address(self) -> String {
        self.address_of(self.fields)
    }

    /// MIDI Master's address for another preset of the same instrument.
    fn address_of(
        self,
        (genre, variation, articulation, tone): (usize, usize, usize, usize),
    ) -> String {
        let Some(row) = wavelyne_dsp::secretarium::find(self.instrument) else {
            panic!("⛔ the factory has no {}", self.instrument);
        };
        let text = format!(
            "{}.{genre}.{variation}.{articulation}.{tone}",
            freally_library::presets::index_of_instrument(row.instrument)
        );
        let Some(preset) = parse_id(&text) else {
            panic!("⛔ MIDI Master's parser refused {text}");
        };
        assert_eq!(format_id(&preset), text, "⛔ not MIDI Master's spelling");
        text
    }

    /// ⛔ **Wavelyne's id for the same preset** — the signature's own id, or
    /// `factory.<instrument>@<genre>.<variation>.<articulation>.<tone>`.
    fn type_id(self) -> String {
        let (genre, variation, articulation, tone) = self.fields;
        if self.fields == (0, 0, 0, 0) {
            self.instrument.to_owned()
        } else {
            format!(
                "{}@{genre}.{variation}.{articulation}.{tone}",
                self.instrument
            )
        }
    }

    /// The track MIDI Master's writer names the part's (`part_track_name`).
    fn track(self) -> &'static str {
        part_track_name(self.part)
    }

    fn is_signature(self) -> bool {
        self.fields == (0, 0, 0, 0)
    }
}

// ── The song, built by hand on MIDI Master's own types ──────────────────────

fn note(start_tick: u32, len_ticks: u32, pitch: u8, vel: u8) -> Note {
    Note {
        start_tick,
        len_ticks,
        pitch,
        vel,
        model_vel: None,
        slide_to_pitch: None,
        slide_ms: None,
        slide_overlap_ticks: None,
        timing_locked: false,
        articulation: None,
        reversed: false,
        chance: None,
        vel_range: None,
    }
}

/// One part's one-bar clip, under `<track>-<section>`.
fn clip(picked: Picked, section: &str, notes: Vec<Note>) -> (String, Pattern) {
    let id = format!("{}-{section}", picked.track());
    let pattern = Pattern {
        id: id.clone(),
        part: picked.part,
        artist_id: "lofi".to_owned(),
        seed: 0x5EED,
        song_seed: 0x5EED,
        bars: 1,
        bpm: BPM,
        time_sig_num: 4,
        time_sig_den: 4,
        key_root: 0,
        scale: Scale::Major,
        lanes: vec![LaneTrack {
            lane: picked.lane,
            notes,
        }],
        ppq: PPQ,
        mood: None,
        loop_region: None,
        clip_region: None,
    };
    (id, pattern)
}

/// A section playing every part's clip for it.
fn section(kind: SectionKind, start_bar: u32, bars: u16, name: &str) -> Section {
    Section {
        kind,
        start_bar,
        bars,
        patterns: PICKED
            .iter()
            .map(|picked| {
                let reference = PatternRef {
                    pattern_id: format!("{}-{name}", picked.track()),
                    bars: None,
                    fade: None,
                };
                (picked.part, reference)
            })
            .collect(),
        drop_out_beats: 0,
        decay: false,
        markers: Vec::new(),
    }
}

/// ⛔ **Song Mode's shape**: a two-bar verse over one-bar clips — each played
/// twice, so the pad's whole-bar chord is struck again on the tick it lets go —
/// and a one-bar hook whose pad re-strikes on the half bar; every note on the
/// grid, at several velocities.
fn song() -> Song {
    let [chords, melody, bass] = PICKED;
    let half = BAR / 2;
    let quarter = PPQ;
    let patterns: BTreeMap<String, Pattern> = [
        clip(
            chords,
            "verse",
            vec![
                note(0, BAR, 60, 90),
                note(0, BAR, 64, 90),
                note(0, BAR, 67, 90),
            ],
        ),
        clip(
            chords,
            "hook",
            vec![
                note(0, half, 65, 96),
                note(0, half, 69, 96),
                note(0, half, 72, 96),
                note(half, half, 65, 84),
                note(half, half, 69, 84),
                note(half, half, 72, 84),
            ],
        ),
        clip(
            melody,
            "verse",
            vec![
                note(0, 720, 72, 100),
                note(quarter, 720, 74, 80),
                note(quarter * 2, 720, 76, 90),
                note(quarter * 3, 720, 79, 110),
            ],
        ),
        clip(
            melody,
            "hook",
            vec![
                note(0, 1_440, 77, 104),
                note(1_440, 480, 76, 72),
                note(half, half, 74, 96),
            ],
        ),
        clip(
            bass,
            "verse",
            vec![note(0, 1_800, 36, 110), note(half, 1_800, 43, 100)],
        ),
        clip(bass, "hook", vec![note(0, BAR, 41, 112)]),
    ]
    .into_iter()
    .collect();
    Song {
        id: "drag".to_owned(),
        artist_id: "lofi".to_owned(),
        seed: 0x5EED,
        bpm: BPM,
        key_root: 0,
        scale: Scale::Major,
        sections: vec![
            section(SectionKind::Verse, 0, 2, "verse"),
            section(SectionKind::Hook, 2, 1, "hook"),
        ],
        time_sig_num: 4,
        time_sig_den: 4,
        patterns,
        ppq: PPQ,
    }
}

/// How long the song is, in frames: three bars of 4/4 at 120 BPM, six seconds.
const SONG_FRAMES: usize = 288_000;

// ── The drag ────────────────────────────────────────────────────────────────

/// ⛔ **Each part's carrier, as `carriers_in` builds a factory preset's** —
/// `serde_json::json!({ "preset": address, "library": SHARED_TAG })`.
fn carriers(library: &str) -> BTreeMap<Part, String> {
    PICKED
        .iter()
        .map(|picked| {
            let json = serde_json::json!({ "preset": picked.address(), "library": library });
            (picked.part, json.to_string())
        })
        .collect()
}

/// What the conductor's `FF 7F` carries in a real drag: the session document.
const SESSION: &[u8] = br#"{"song":"drag","parts":3}"#;

/// ⛔ **The `.mid` MIDI Master's Song Mode drag writes**, by its own writer.
fn drag(library: &str) -> Vec<u8> {
    song_to_smf_with_carriers(&song(), Some(SESSION), &carriers(library))
}

/// The drag dropped onto an empty project and committed, through the file.
///
/// ⚠ **A folder per call**: the tests run in parallel.
fn dropped(library: &str) -> (Project, DropLanded) {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "wavelyne-midi-master-drag-{}-{call}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("Song.mid");
    if let Err(error) = std::fs::write(&path, drag(library)) {
        panic!("the drag did not write: {error}");
    }
    let landing = drop::landing_for(&path);
    let _ = std::fs::remove_dir_all(&dir);
    let landing = match landing {
        Ok(landing) => landing,
        Err(error) => panic!("⛔ the dragged song did not read: {error}"),
    };
    let mut project = Project::new(AuthorId::nil(), "Drag", 0);
    let planned = match drop::plan_landed(&project, &[landing], Onto::NewTrack, 0) {
        Ok(planned) => planned,
        Err(refusal) => panic!("⛔ the drop was refused: {}", refusal.message()),
    };
    match project.commit(planned.gesture, 1) {
        Ok(Some(_)) => {}
        other => panic!("⛔ the drop did not commit: {other:?}"),
    }
    (project, planned.landed)
}

fn named<'a>(project: &'a Project, name: &str) -> &'a Track {
    match project
        .tracks()
        .into_iter()
        .find(|track| track.name == name)
    {
        Some(track) => track,
        None => panic!("⛔ no track is called {name}"),
    }
}

fn instrument_of(track: &Track) -> String {
    match track.chain.devices.first().map(|device| &device.kind) {
        Some(DeviceKind::Stock { type_id }) => type_id.clone(),
        other => panic!("⛔ {} has no stock instrument: {other:?}", track.name),
    }
}

// ── The two renders ─────────────────────────────────────────────────────────

/// ⛔ **MIDI Master's render of a part**: its notes as its renderers read them,
/// on its engine with its preset — interleaved, `frames` long.
fn midi_master_render(picked: Picked, address: &str, frames: usize) -> Vec<f32> {
    let flat = song().flatten_parts(Some(&[picked.part]));
    let flat = flat.resolved(EXPORT_PASS);
    let Some(preset) = parse_id(address) else {
        panic!("⛔ MIDI Master's parser refused {address}");
    };
    let mut engine = SynthEngine::new(48_000.0);
    engine.set_patch(preset.build());
    engine.prime();

    // ⚠ `part_to_stereo`'s arithmetic, as it is written there.
    let seconds_per_tick = 60.0 / f64::from(flat.bpm) / f64::from(PPQ);
    let rate = f64::from(RATE);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frame_of = |tick: u32| (f64::from(tick) * seconds_per_tick * rate) as usize;
    let mut edges: Vec<(usize, u8, Option<f32>)> = Vec::new();
    for lane in &flat.lanes {
        for each in &lane.notes {
            edges.push((
                frame_of(each.start_tick),
                each.pitch,
                Some(f32::from(each.vel) / 127.0),
            ));
            let off = frame_of(each.start_tick.saturating_add(each.len_ticks));
            edges.push((off.min(frames - 1), each.pitch, None));
        }
    }
    // ⚠ Its order on one frame: the releases first.
    edges.sort_by_key(|&(frame, _, velocity)| (frame, velocity.is_some()));

    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];
    let (mut at, mut next) = (0, 0);
    while at < frames {
        while let Some(&(_, pitch, velocity)) = edges.get(next).filter(|edge| edge.0 <= at) {
            match velocity {
                Some(velocity) => engine.note_on(pitch, velocity),
                None => engine.note_off(pitch),
            }
            next += 1;
        }
        let end = edges.get(next).map_or(frames, |edge| edge.0).min(at + 128);
        engine.process(&mut left[at..end], &mut right[at..end]);
        at = end;
    }
    left.iter()
        .zip(&right)
        .flat_map(|(l, r)| [*l, *r])
        .collect()
}

/// ⛔ **What Wavelyne exports for one track**, soloed — the export's own
/// road, wired the way the application wires it.
fn bounced(project: &Project, track: &Track) -> Vec<f32> {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let mut playback = Playback::new(RATE);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    match bounce::render(
        project,
        &mixer,
        &projection,
        RATE,
        Some(track.id),
        bounce::Reading::Audible,
        TAIL,
        wavelyne_app::exporting::silent(),
    ) {
        Ok(samples) => samples,
        Err(error) => panic!("⛔ {} did not render: {error}", track.name),
    }
}

/// ⛔ **Through the strip at its defaults** — the pan law at centre, applied
/// as the graph applies it (the fader at unity is ×1 exactly).
fn through_the_strip(samples: &[f32]) -> Vec<f32> {
    let (left, right) = wavelyne_audio::mixer::pan_gains(0.0);
    #[allow(clippy::cast_possible_truncation)]
    let placed = |sample: f32, side: f32| (f64::from(sample) * f64::from(side)) as f32;
    samples
        .iter()
        .enumerate()
        .map(|(index, sample)| placed(*sample, if index % 2 == 0 { left } else { right }))
        .collect()
}

/// `None` when the two are the same to the bit; otherwise where and how much.
fn difference(ours: &[f32], theirs: &[f32]) -> Option<String> {
    if ours.len() != theirs.len() {
        return Some(format!("{} samples against {}", ours.len(), theirs.len()));
    }
    let differ = ours
        .iter()
        .zip(theirs)
        .filter(|(a, b)| a.to_bits() != b.to_bits())
        .count();
    let first = ours
        .iter()
        .zip(theirs)
        .position(|(a, b)| a.to_bits() != b.to_bits())?;
    let worst = ours
        .iter()
        .zip(theirs)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    Some(format!(
        "{differ} samples differ, the first at frame {} ({} against {}), the worst by {worst:e}",
        first / 2,
        ours[first],
        theirs[first]
    ))
}

// ── The tests ───────────────────────────────────────────────────────────────

#[test]
fn each_part_lands_on_its_exact_preset_because_the_carrier_names_this_build_s_library() {
    // ⛔ **The file says what MIDI Master meant**, read by MIDI Master's own
    // reader: a carrier on each part's own track, and none on the conductor,
    // whose session blob is told apart by its fifth byte.
    assert_eq!(
        PLUGIN_SHARED_TAG, LIBRARY_TAG,
        "⛔ MIDI Master's plugin names another library than this build's — read its SHARED_TAG at the new tag"
    );
    let wanted: Vec<(String, String)> = PICKED
        .iter()
        .map(|picked| {
            let json = carriers(PLUGIN_SHARED_TAG)
                .remove(&picked.part)
                .unwrap_or_default();
            assert!(
                part_carrier(&json).is_some(),
                "⛔ {}'s carrier is over MIDI Master's bound",
                picked.track()
            );
            (picked.track().to_owned(), json)
        })
        .collect();
    let mut read = read_part_carriers(&drag(PLUGIN_SHARED_TAG));
    read.sort();
    let mut wanted_sorted = wanted;
    wanted_sorted.sort();
    assert_eq!(
        read, wanted_sorted,
        "⛔ the drag does not carry what MIDI Master wrote"
    );

    // ⛔ **Every part on its exact preset, and none named as landing on its
    // signature sound or the default.**
    let (project, landed) = dropped(PLUGIN_SHARED_TAG);
    assert_eq!(landed.tracks, 3, "⛔ a part did not land as a track");
    assert_eq!(
        landed.sections, 2,
        "⛔ the verse and the hook did not land as sections"
    );
    assert!(
        landed.signature_sound.is_empty(),
        "⛔ a part on this build's library was named as landing on its signature sound: {:?}",
        landed.signature_sound
    );
    assert!(
        landed.default_sound.is_empty(),
        "{:?}",
        landed.default_sound
    );
    for picked in PICKED {
        assert_eq!(
            instrument_of(named(&project, picked.track())),
            picked.type_id(),
            "⛔ {} did not land on MIDI Master's preset",
            picked.track()
        );
    }

    // ⛔ **And it is the library tag that makes it exact**: the same drag
    // naming another tag lands every part on its instrument's signature
    // sound, and says so — the same id at two tags may be two sounds.
    let (elsewhere, landed) = dropped("shared-v25");
    for picked in PICKED {
        assert_eq!(
            instrument_of(named(&elsewhere, picked.track())),
            picked.instrument,
            "⛔ a preset from another library was taken as this one's"
        );
        assert!(
            landed
                .signature_sound
                .iter()
                .any(|part| part == picked.track()),
            "⛔ {} landed on its signature sound and was not named: {:?}",
            picked.track(),
            landed.signature_sound
        );
    }
}

#[test]
fn each_part_plays_what_midi_master_renders_to_the_bit() {
    let (project, _) = dropped(PLUGIN_SHARED_TAG);
    assert_eq!(
        project.tempo_map().len(),
        1,
        "⛔ the song's one tempo did not land as one mark"
    );

    let mut wrong = Vec::new();
    for picked in PICKED {
        let track = named(&project, picked.track());
        let ours = bounced(&project, track);
        assert_eq!(
            ours.len(),
            (SONG_FRAMES + TAIL) * 2,
            "⛔ {} is not the song's length and its tail",
            picked.track()
        );
        assert!(
            ours.iter().any(|sample| sample.abs() > 1e-3),
            "⛔ {} rendered silence",
            picked.track()
        );
        let frames = ours.len() / 2;
        let theirs = through_the_strip(&midi_master_render(picked, &picked.address(), frames));
        if let Some(how) = difference(&ours, &theirs) {
            wrong.push(format!("{} ({}): {how}", picked.track(), picked.type_id()));
        }

        // ⛔ **And not its instrument's signature sound**, or a drop that
        // landed every variant on its signature would pass wherever the two
        // happened to agree.
        if !picked.is_signature() {
            let signature = through_the_strip(&midi_master_render(
                picked,
                &picked.address_of((0, 0, 0, 0)),
                frames,
            ));
            assert!(
                difference(&ours, &signature).is_some(),
                "⛔ {} plays its instrument's signature sound, not its preset",
                picked.track()
            );
        }
    }
    assert!(
        wrong.is_empty(),
        "⛔ a part dragged from MIDI Master does not play what MIDI Master renders:\n  {}",
        wrong.join("\n  ")
    );
}
