//! `kitgen` — synthesizes the preview one-shot kits.
//!
//! Every drum is generated from oscillators and filtered noise, and the four
//! melodic pads are rendered by MIDI Master's own synthesizer from each kit's
//! genre defaults (TASK-234), so the kits that ship are CC0 by construction:
//! there is no recorded material anywhere in them and no third-party licence to
//! honour (PRD § 15 Q5).
//!
//! Output is deterministic for a given seed. The generated kits are committed,
//! so a rebuild that produced different audio would show up as a permanent
//! spurious diff.
//!
//! ```text
//! kitgen [OUTPUT_DIR]     default: crates/midi-master/data/kits (from the workspace root)
//! ```

mod extra;
mod voices;
mod wav;

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use freally_library::audition::{NoteEvent, NoteRenderer, Toner};
use freally_library::library::format_id;
use freally_library::presets::genre_defaults::default_for;
use freally_library::presets::{Genre, PresetId, Role};
use serde_json::json;

/// The seed every kit is generated from. Changing it regenerates every sample.
const KIT_SEED: u64 = 0x5052_4556_4945_5721; // "PREVIEW!"

struct Voice {
    /// File stem, and the pad's id.
    name: &'static str,
    /// The engine lane this pad plays.
    lane: &'static str,
    samples: Vec<f32>,
    /// Pads in the same choke group cut each other off, as a real hi-hat does.
    choke_group: Option<u8>,
    /// The MIDI note this sample was synthesized at, for pads that carry pitch.
    ///
    /// `None` for percussion, which has no pitch to transpose from. Without it
    /// the sampler has no way to play an 808 line in the session's key — every
    /// note would sound at the pitch the sample happens to be, and a bassline
    /// would come out monotone.
    root_note: Option<u8>,
}

/// A kit family: one set of recipes heard through one studio.
///
/// ⛔ **Families, not one kit per genre, and the reason is musical rather than
/// budgetary.** The sample character that separates records is family-level —
/// drill and trap share a lineage and differ in tuning and tightness; boom-bap
/// and country differ from both in the same way. Twenty near-identical kits
/// would be twenty things to keep in tune with each other for a difference
/// nobody could name.
///
/// ⚠ **Every family carries every lane.** `ALL_LANES` is what the pad guard
/// checks, so a family that skipped `cowbell` because "country has no cowbell"
/// would generate silence the moment a model authored one.
struct Family {
    /// The id a model names in `kit.preview`.
    id: &'static str,
    name: &'static str,
    /// ⛔ **Its own seed, so the noise-based voices genuinely differ.** Two
    /// families sharing a seed would have bit-identical hats and snares with
    /// only the tone shaping between them, which is a preset rather than a kit.
    seed: u64,
    /// Where the top ends — see [`voices::shape`].
    brightness_hz: f32,
    drive: f32,
    body_hz: f32,
    /// The taxonomy genre whose approved defaults voice the melodic pads.
    genre: Genre,
    /// The kit's tuning, as a tape-speed ratio over every drum hit: above 1 is
    /// higher and tighter, below 1 lower and longer.
    ///
    /// ⛔ TASK-235: three families (trap, country, pop) have no room shaping,
    /// so before this their kicks, toms, cowbells and seven more lanes were the
    /// same file, byte for byte. Each family has its own tuning now, at least
    /// 5 % from any other.
    tune: f32,
    /// The sub's root, in Hz, and how long it rings.
    sub_hz: f32,
    sub_len: f32,
    sub_drive: f32,
}

/// The families, and which records each one is for.
///
/// ⚠ Every model's `kit.preview` must name one of these — `datasetc` refuses a
/// name that is not here, because a typo used to mean silently playing trap.
const FAMILIES: &[Family] = &[
    Family {
        id: "trap-default",
        tune: 1.00,
        genre: Genre::Trap,
        name: "Trap Default",
        seed: KIT_SEED,
        brightness_hz: 20_000.0,
        drive: 1.0,
        body_hz: 0.0,
        sub_hz: 41.2,
        sub_len: 1.4,
        sub_drive: 2.2,
    },
    Family {
        // Drier and tighter than trap, and the sub slides further — the whole
        // point of the drill 808 is that it moves.
        id: "drill-default",
        tune: 0.94,
        genre: Genre::Drill,
        name: "Drill Default",
        seed: KIT_SEED ^ 0x11,
        brightness_hz: 15_000.0,
        drive: 1.4,
        body_hz: 90.0,
        sub_hz: 38.9,
        sub_len: 1.7,
        sub_drive: 2.6,
    },
    Family {
        // Distorted on purpose. Rage is the loudest thing in this list.
        id: "rage-default",
        tune: 1.03,
        genre: Genre::Trap,
        name: "Rage Default",
        seed: KIT_SEED ^ 0x22,
        brightness_hz: 18_000.0,
        drive: 3.2,
        body_hz: 70.0,
        sub_hz: 43.7,
        sub_len: 1.2,
        sub_drive: 4.0,
    },
    Family {
        // Soft, warm and slightly dull — plugg is a lullaby with 808s under it.
        id: "plugg-default",
        tune: 0.81,
        genre: Genre::Trap,
        name: "Plugg Default",
        seed: KIT_SEED ^ 0x33,
        brightness_hz: 11_000.0,
        drive: 1.0,
        body_hz: 120.0,
        // D#1. It was 40 Hz, half a semitone from any note (2026-11-12).
        sub_hz: 38.9,
        sub_len: 1.6,
        sub_drive: 1.6,
    },
    Family {
        // ⚠ 8 kHz is not a guess: the SP-1200 sampled at 26 kHz, so there is
        // nothing above ~8 kHz on a record made on one. That ceiling IS the
        // boom-bap drum sound, more than any single sample choice.
        id: "boom-bap-default",
        tune: 1.12,
        genre: Genre::HipHop,
        name: "Boom Bap Default",
        seed: KIT_SEED ^ 0x44,
        brightness_hz: 8_000.0,
        drive: 1.9,
        body_hz: 110.0,
        sub_hz: 49.0,
        sub_len: 0.8,
        sub_drive: 1.8,
    },
    Family {
        // Acoustic and open: nothing driven, full top, and a real ride.
        id: "country-default",
        tune: 1.18,
        genre: Genre::Blues,
        name: "Country Default",
        seed: KIT_SEED ^ 0x55,
        brightness_hz: 20_000.0,
        drive: 1.0,
        body_hz: 0.0,
        sub_hz: 55.0,
        sub_len: 0.7,
        sub_drive: 1.0,
    },
    Family {
        // Smooth and rounded. R&B keeps the air but never bites.
        id: "rnb-default",
        tune: 1.07,
        genre: Genre::Rnb,
        name: "R&B Default",
        seed: KIT_SEED ^ 0x66,
        brightness_hz: 16_000.0,
        drive: 1.0,
        body_hz: 100.0,
        sub_hz: 46.2,
        sub_len: 1.1,
        sub_drive: 1.3,
    },
    Family {
        // Bright and punchy — jerk and west-coast club records are all transient.
        id: "club-default",
        tune: 1.24,
        genre: Genre::Breakbeat,
        name: "Club Default",
        seed: KIT_SEED ^ 0x77,
        brightness_hz: 20_000.0,
        drive: 1.6,
        body_hz: 80.0,
        // G1. It was 48 Hz, a third of a semitone flat of it (2026-11-12).
        sub_hz: 49.0,
        sub_len: 0.9,
        sub_drive: 2.0,
    },
    Family {
        // Lo-fi and crushed, cowbell forward. Phonk is a cassette.
        id: "phonk-default",
        tune: 0.87,
        genre: Genre::Phonk,
        name: "Phonk Default",
        seed: KIT_SEED ^ 0x88,
        brightness_hz: 9_500.0,
        drive: 3.6,
        body_hz: 95.0,
        sub_hz: 41.2,
        sub_len: 1.3,
        sub_drive: 3.4,
    },
    Family {
        // Fast and tight: everything short, nothing woolly.
        id: "dnb-default",
        tune: 1.45,
        genre: Genre::DrumAndBass,
        name: "Drum & Bass Default",
        seed: KIT_SEED ^ 0x99,
        brightness_hz: 18_000.0,
        drive: 1.5,
        body_hz: 60.0,
        sub_hz: 36.7,
        sub_len: 2.0,
        sub_drive: 1.7,
    },
    Family {
        // Clean and polished, nothing driven at all.
        id: "pop-default",
        tune: 0.74,
        genre: Genre::Pop,
        name: "Pop Default",
        seed: KIT_SEED ^ 0xAA,
        brightness_hz: 19_000.0,
        drive: 1.0,
        body_hz: 0.0,
        sub_hz: 55.0,
        sub_len: 0.9,
        sub_drive: 1.2,
    },
];

/// A drum hit played back at `ratio` times its speed, as a tape machine would:
/// pitch and length move together. Linear interpolation is enough for a ratio
/// this close to one.
fn retuned(samples: &[f32], ratio: f32) -> Vec<f32> {
    if (ratio - 1.0).abs() < f32::EPSILON {
        return samples.to_vec();
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let len = (samples.len() as f32 / ratio) as usize;
    (0..len)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let at = i as f32 * ratio;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let j = at as usize;
            let frac = at - j as f32;
            let a = samples.get(j).copied().unwrap_or(0.0);
            let b = samples.get(j + 1).copied().unwrap_or(0.0);
            a + (b - a) * frac
        })
        .collect()
}

/// Every percussion voice for a family, shaped by its tone.
fn shaped(family: &Family, mut samples: Vec<f32>) -> Vec<f32> {
    voices::shape(
        &mut samples,
        family.brightness_hz,
        family.drive,
        family.body_hz,
    );
    samples
}

/// The preset a melodic lane is rendered from, and how long its note is held:
/// the genre's approved default for the part (TASK-234), at its signature.
///
/// ⛔⛔ **Never a kitgen oscillator voice again.** Mike, 2026-09-30: *"the
/// "Freally Default" instruments sound like crap"*. The lead, bell, bass and
/// keys pads were a Karplus–Strong pluck, an additive bell, a saw bass and an FM
/// tine; they are now the factory instruments he approved for the genre.
fn melodic(genre: Genre, lane: &str) -> Option<(PresetId, f64)> {
    // The holds are the old voices' lengths, so a pad lasts as long as it did.
    let (role, hold) = match lane {
        "melody" => (Role::Melody, 1.1),
        "counter" => (Role::Counter, 1.8),
        "bass" => (Role::Bass, 1.3),
        "chords" => (Role::Chords, 2.4),
        _ => return None,
    };
    let instrument = default_for(genre, role)?;
    Some((PresetId::new(instrument, genre, 0), hold))
}

/// One note of `preset` at `root`, rendered offline at the kit's rate, mono,
/// its tail trimmed where it falls silent and its peak at the old pads' level.
fn rendered(preset: PresetId, root: u8, hold: f64) -> Vec<f32> {
    let mut renderer = NoteRenderer::new(wav::SAMPLE_RATE as f32);
    let note = NoteEvent {
        at: 0.0,
        hold,
        pitch: root,
        velocity: 100,
    };
    let out = renderer.render(Toner::Preset(preset), &[note], &[], 1.5);
    let mut mono: Vec<f32> = out
        .left
        .iter()
        .zip(&out.right)
        .map(|(l, r)| 0.5 * (l + r))
        .collect();
    let peak = mono.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    assert!(peak > 1e-3, "{} renders silent", preset.name());
    // ⚠ Trimmed at -60 dB under the peak, so a pad carries no seconds of silence.
    let floor = peak * 1e-3;
    let end = mono
        .iter()
        .rposition(|s| s.abs() > floor)
        .map_or(mono.len(), |at| at + 1);
    mono.truncate(end);
    voices::declick(&mut mono);
    voices::normalize(&mut mono, 0.72);
    mono
}

/// The MIDI note a pitched pad rendered at `hz` sounds: what its root is.
///
/// ⛔ **Never one note for every kit** (found by the app leg, 2026-11-12): the
/// 808 and the sub-low were written as E1 whatever frequency they were rendered
/// at, so nine of the eleven default kits played their 808 out of tune.
fn note_of(hz: f32) -> u8 {
    (69.0 + 12.0 * (hz / 440.0).log2()).round() as u8
}

fn build_kit(family: &Family) -> Vec<Voice> {
    let seed = family.seed;
    let mut kit = build_trap_kit_at(seed, family);
    for voice in &mut kit {
        if let Some((preset, hold)) = melodic(family.genre, voice.lane) {
            voice.samples = rendered(preset, voice.root_note.unwrap_or(60), hold);
            continue;
        }
        // ⚠ The pitched voices are left alone. Shaping is a *drum* room; running
        // a lead or a chord pad through boom-bap's 8 kHz ceiling would not read
        // as an era, it would read as a broken instrument.
        // ⚠ `subLow` joins the list for the same reason `sub` is on it: it is
        // the 808's clean sine layer, and a room's high shelf applied to it
        // would take the fundamental it exists to preserve.
        if matches!(
            voice.lane,
            "melody" | "counter" | "bass" | "chords" | "sub" | "subLow"
        ) {
            continue;
        }
        let tuned = retuned(&voice.samples, family.tune);
        voice.samples = shaped(family, tuned);
    }
    kit
}

fn build_trap_kit_at(seed: u64, family: &Family) -> Vec<Voice> {
    vec![
        Voice {
            name: "kick",
            lane: "kick",
            samples: voices::kick(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            // At the family's own `sub_hz`, written at that note (`note_of`).
            name: "808",
            // The lane is `sub` since TASK-140 — it is the pitched sliding
            // sub-bass, not the bass drum. The *file* stays `808.wav` because
            // that is what the sound is called, whichever machine it came from.
            lane: "sub",
            samples: voices::eight_o_eight(family.sub_hz, family.sub_len, family.sub_drive),
            choke_group: Some(2),
            root_note: Some(note_of(family.sub_hz)),
        },
        Voice {
            name: "snare",
            lane: "snare",
            samples: voices::snare(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "clap",
            lane: "clap",
            samples: voices::clap(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "closed-hat",
            lane: "closedHat",
            samples: voices::closed_hat(seed),
            choke_group: Some(1),
            root_note: None,
        },
        Voice {
            name: "open-hat",
            lane: "openHat",
            samples: voices::open_hat(seed),
            choke_group: Some(1),
            root_note: None,
        },
        Voice {
            name: "rim",
            lane: "rim",
            samples: voices::rim(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "perc",
            lane: "perc",
            samples: voices::perc(seed),
            choke_group: None,
            root_note: None,
        },
        // ── The percussion lanes (TASK-140) ──────────────────────────────
        //
        // ⛔ **Without these the new lanes are silent, and every test still
        // passes.** `drums.rs` gained eight lanes; `uk-drill` writes
        // `woodblock`, `country-train` and `west-coast-club` write
        // `tambourine`, and `trap` has been asking for `snap` since it
        // shipped. `Kit::pad_for` answers `None` for a lane with no pad and
        // the trigger is simply skipped — which is the readout-that-lies
        // failure this project keeps recording.
        //
        // ⚠ **These are defaults.** A sample dropped on a lane replaces the
        // one below it and this must not sound underneath — see TASK-22.
        Voice {
            name: "off-snare",
            lane: "offSnare",
            samples: voices::off_snare(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "snap",
            lane: "snap",
            samples: voices::snap(seed),
            choke_group: None,
            root_note: None,
        },
        // ⚠ The cymbals share choke group 3 rather than the hats' group 1: a
        // ride and a crash ring into each other on a real kit, but neither is
        // closed by a hi-hat pedal and choking them with the hats would cut
        // every cymbal the moment a closed hat lands — which, on a 16th hat
        // stream, is always.
        Voice {
            name: "ride",
            lane: "ride",
            samples: voices::ride(seed),
            choke_group: Some(3),
            root_note: None,
        },
        Voice {
            name: "crash",
            lane: "crash",
            samples: voices::crash(seed),
            choke_group: Some(3),
            root_note: None,
        },
        Voice {
            name: "tom",
            lane: "tom",
            samples: voices::tom(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "shaker",
            lane: "shaker",
            samples: voices::shaker(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "tambourine",
            lane: "tambourine",
            samples: voices::tambourine(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "cowbell",
            lane: "cowbell",
            samples: voices::cowbell(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "woodblock",
            lane: "woodblock",
            samples: voices::woodblock(seed),
            choke_group: None,
            root_note: None,
        },
        // ── The lanes TASK-043A added ────────────────────────────────────
        //
        // ⛔ **All sixteen, because `every_lane_the_drum_generator_writes_has_
        // a_pad_to_play_it` walks `ALL_LANES` and a lane with no pad is
        // silence.** That test is the reason this block exists at all: TASK-140
        // added eight lanes without pads and every one of them generated
        // nothing while the suite stayed green.
        //
        // ⚠ **Defaults, as the block above says.** A sample dropped on a lane
        // replaces the one here and this must not sound underneath.
        Voice {
            name: "sub-kick",
            lane: "subKick",
            samples: extra::sub_kick(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "ghost-snare",
            lane: "ghostSnare",
            samples: extra::ghost_snare(seed),
            choke_group: None,
            root_note: None,
        },
        // ⚠ **The pedal hat joins the hats' choke group, and the other two
        // hat voices are why.** A real hi-hat is one instrument: closing it
        // with the foot has to cut an open hat, and an open hat has to cut it.
        Voice {
            name: "pedal-hat",
            lane: "pedalHat",
            samples: extra::pedal_hat(seed),
            choke_group: Some(1),
            root_note: None,
        },
        // The bell is part of the ride, so it shares the cymbals' group.
        Voice {
            name: "ride-bell",
            lane: "rideBell",
            samples: extra::ride_bell(seed),
            choke_group: Some(3),
            root_note: None,
        },
        Voice {
            name: "tom-high",
            lane: "tomHigh",
            samples: extra::tom_high(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "tom-low",
            lane: "tomLow",
            samples: extra::tom_low(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "perc-2",
            lane: "perc2",
            samples: extra::perc2(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "clave",
            lane: "clave",
            samples: extra::clave(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "conga",
            lane: "conga",
            samples: extra::conga(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "bongo",
            lane: "bongo",
            samples: extra::bongo(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "timbale",
            lane: "timbale",
            samples: extra::timbale(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "triangle",
            lane: "triangle",
            samples: extra::triangle(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "riser",
            lane: "riser",
            samples: extra::riser(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "impact",
            lane: "impact",
            samples: extra::impact(seed),
            choke_group: None,
            root_note: None,
        },
        Voice {
            name: "reverse",
            lane: "reverse",
            samples: extra::reverse(seed),
            choke_group: None,
            root_note: None,
        },
        // ⛔ **Pitched, so it sits with the pads below rather than the drums
        // above.** `subLow` is the clean sine under the distorted 808 and it
        // follows the session key; a drum pad with no root would play it at one
        // fixed frequency whatever the song was in.
        Voice {
            name: "sub-low",
            lane: "subLow",
            samples: extra::sub_low(family.sub_hz, family.sub_len),
            choke_group: None,
            root_note: Some(note_of(family.sub_hz)),
        },
        // ── The pitched pads (TASK-131) ──────────────────────────────────
        //
        // ⛔ **Without these four the melodic generators are silent**, because
        // `Kit::pad_for` answers `None` for a lane the kit has no pad for and
        // the trigger is simply skipped. A producer pressing Play on a melody
        // heard nothing and had no way to tell a silent kit from a broken
        // generator.
        //
        // ⚠ **Each root sits in the middle of that part's authored register**,
        // not at a tidy C, because the sampler transposes one sample and a
        // two-octave stretch thins it out. Melody is authored around C5–C7
        // (research ch. 2 §1 "bells C5–C7"), chords around C3–C5, and a bassline
        // around C1–G2 — so the roots below are the centre of each of those.
        //
        // ⚠ **Each is choke-free.** A melody holds while the next note starts;
        // choking it would cut every legato line into staccato.
        Voice {
            // C6 — the middle of the 72–96 lead register.
            name: "lead",
            lane: "melody",
            samples: Vec::new(), // rendered from the genre's default in `build_kit`
            choke_group: None,
            root_note: Some(84),
        },
        Voice {
            // C5 — the counter sits an octave under the lead as often as over it.
            name: "bell",
            lane: "counter",
            samples: Vec::new(), // rendered from the genre's default in `build_kit`
            choke_group: None,
            root_note: Some(72),
        },
        Voice {
            // C2 — the middle of the 24–43 bass register.
            name: "bass",
            lane: "bass",
            samples: Vec::new(), // rendered from the genre's default in `build_kit`
            choke_group: None,
            root_note: Some(36),
        },
        Voice {
            // C4 — the middle of the 48–72 chord voicing register.
            name: "keys",
            lane: "chords",
            samples: Vec::new(), // rendered from the genre's default in `build_kit`
            choke_group: None,
            root_note: Some(60),
        },
    ]
}

fn write_kit(out_dir: &Path, family: &Family, voices: Vec<Voice>) -> std::io::Result<()> {
    let (id, name, seed) = (family.id, family.name, family.seed);
    let dir = out_dir.join(id);
    fs::create_dir_all(&dir)?;

    let mut pads = Vec::new();
    for (index, voice) in voices.iter().enumerate() {
        let file = format!("{}.wav", voice.name);
        let path = dir.join(&file);
        wav::write_wav(BufWriter::new(File::create(&path)?), &voice.samples)?;

        let seconds = voice.samples.len() as f32 / wav::SAMPLE_RATE as f32;
        println!(
            "  {file:<16} {:>7.3}s  {:>7} samples",
            seconds,
            voice.samples.len()
        );

        let mut pad = json!({
            "padIndex": index,
            "id": voice.name,
            "lane": voice.lane,
            "file": file,
            "gainDb": 0.0,
            "pitchSemis": 0,
            "pan": 0.0,
            "chokeGroup": voice.choke_group,
            "rootNote": voice.root_note,
        });
        // ⛔ TASK-234: a melodic pad names the factory preset it was rendered
        // from, so a gate can prove no kit ships an oscillator voice.
        if let Some((preset, _)) = melodic(family.genre, voice.lane) {
            pad["preset"] = json!(format_id(&preset));
        }
        pads.push(pad);
    }

    let manifest = json!({
        "id": id,
        "name": name,
        "sampleRate": wav::SAMPLE_RATE,
        "bitDepth": 24,
        "generatedBy": "kitgen",
        "seed": seed.to_string(),
        "license": "CC0-1.0",
        "notice": "Every sample here is synthesized by crates/midi-master/kitgen: the drums from \
    oscillators and filtered noise, the melodic pads by the app's own synthesizer \
    from factory instruments. No recorded material is used, so the kit carries no \
    third-party rights. Regenerate with `cargo run --release -p kitgen`.",
        "pads": pads,
    });

    let manifest_path = dir.join("kit.json");
    fs::write(
        &manifest_path,
        format!("{}\n", serde_json::to_string_pretty(&manifest)?),
    )?;
    println!("  {:<16} manifest", "kit.json");

    Ok(())
}

fn main() -> ExitCode {
    let out_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "crates/midi-master/data/kits".to_string()),
    );

    for family in FAMILIES {
        println!("\n{} -> {}", family.id, out_dir.join(family.id).display());
        if let Err(error) = write_kit(&out_dir, family, build_kit(family)) {
            eprintln!("kitgen: {}: {error}", family.id);
            return ExitCode::FAILURE;
        }
    }

    println!(
        "\nok: {} kits written. Audition before committing — these are the sounds a \
new user hears first.",
        FAMILIES.len()
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The MIDI note nearest `hz`, and how far off it `hz` is, in cents.
    fn nearest(hz: f32) -> (u8, f32) {
        let exact = 69.0 + 12.0 * (hz / 440.0).log2();
        (exact.round() as u8, (exact - exact.round()) * 100.0)
    }

    /// ⛔ Found by the app leg (2026-11-12), by measuring bounced 808 notes:
    /// every kit's 808 and sub-low were written as E1 (`root_note: Some(28)`)
    /// whatever frequency they were rendered at, so nine of the eleven default
    /// kits played their 808 out of tune — boom bap a minor third sharp, pop a
    /// fourth. A pitched pad plays in tune only if its root is the note its
    /// sample sounds, and that sample is on a note.
    #[test]
    fn every_kits_808_is_written_at_the_note_it_is_rendered_at() {
        for family in FAMILIES {
            let (note, cents) = nearest(family.sub_hz);
            assert!(
                cents.abs() <= 5.0,
                "{}: its 808 is rendered at {} Hz, {cents:.0} cents off any note",
                family.id,
                family.sub_hz
            );
            for voice in build_kit(family)
                .iter()
                .filter(|voice| voice.lane == "sub" || voice.lane == "subLow")
            {
                assert_eq!(
                    voice.root_note,
                    Some(note),
                    "{}: its {} is written at the wrong note",
                    family.id,
                    voice.name
                );
            }
        }
    }
}
