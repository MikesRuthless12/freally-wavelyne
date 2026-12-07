//! One part of an intro's note list, played by one of MIDI Master's own instruments, to a WAV.
//!
//! ```text
//! cargo run --release -p freally-library --example intro_part -- \
//!     <music.json> <track id> "<instrument>" "<genre>" <variation> <articulation> <out.wav>
//! ```
//!
//! THE FREALLY INTRO (the owner, 2026-11-17: *"midi master needs a lot better violin than that
//! … it did not sound like MIDI Master's violin at all"*): the parts of `Freally Bugs/intro-kit`'s
//! `music.json` that are MIDI Master's own sound are rendered here, by the app's engine and
//! library, the same `PresetId` a producer picks in the browser; `mix-stems.mjs` mixes them.
//! The instrument and genre are the browser's names (`Instrument::name`, `Genre::name`);
//! the articulation is `Sustain`, `Legato`, `Staccato` or `Pizzicato`.

use std::io::Write;

use freally_library::presets::{Articulation, Genre, Instrument, PresetId};
use synth::SynthEngine;

const RATE: u32 = 48_000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [music, track, instrument, genre, variation, articulation, out] = &args[..] else {
        eprintln!("intro_part <music.json> <track id> <instrument> <genre> <variation> <articulation> <out.wav>");
        std::process::exit(2);
    };
    let music: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(music).expect("music.json")).expect("JSON");
    let bpm = music["bpm"].as_f64().expect("bpm");
    let lead_in = music["leadInMs"].as_f64().expect("leadInMs") / 1000.0;
    let end_beat = music["endBeat"].as_f64().expect("endBeat");
    let notes = music["tracks"]
        .as_array()
        .expect("tracks")
        .iter()
        .find(|t| t["id"] == track.as_str())
        .unwrap_or_else(|| panic!("no track {track}"))["notes"]
        .as_array()
        .expect("notes")
        .clone();

    let instrument = *Instrument::ALL
        .iter()
        .find(|i| i.name() == instrument)
        .unwrap_or_else(|| panic!("no instrument {instrument}"));
    let genre = *Genre::ALL
        .iter()
        .find(|g| g.name() == genre)
        .unwrap_or_else(|| panic!("no genre {genre}"));
    let articulation = match articulation.as_str() {
        "Sustain" => Articulation::Sustain,
        "Legato" => Articulation::Legato,
        "Staccato" => Articulation::Staccato,
        "Pizzicato" => Articulation::Pizzicato,
        other => panic!("no articulation {other}"),
    };
    let id = PresetId::new(instrument, genre, variation.parse().expect("variation"))
        .with_articulation(articulation);
    eprintln!("{track}: {} notes on {}", notes.len(), id.name());

    let mut engine = SynthEngine::new(RATE as f32);
    engine.set_patch(id.build());
    engine.seed_voices(id.seed());
    let beat = 60.0 / bpm;
    let at = |b: f64| ((lead_in + b * beat) * f64::from(RATE)).round() as usize;
    // every note's start and end, in frames, in time order
    let mut events: Vec<(usize, bool, u8, f32)> = Vec::new();
    for note in &notes {
        let start = note["beat"].as_f64().expect("beat");
        let len = note["len"].as_f64().expect("len");
        let pitch = note["pitch"].as_u64().expect("pitch") as u8;
        let velocity = note["vel"].as_f64().expect("vel") as f32 / 127.0;
        events.push((at(start), true, pitch, velocity));
        events.push((at(start + len), false, pitch, 0.0));
    }
    // an end before a start at the same frame, so a repeated note is struck again
    events.sort_by_key(|&(frame, on, _, _)| (frame, on));
    let total = at(end_beat) + RATE as usize;
    let (mut left, mut right) = (vec![0.0f32; total], vec![0.0f32; total]);
    let mut pos = 0;
    let mut run_to = |frame: usize, engine: &mut SynthEngine| {
        while pos < frame {
            let end = (pos + 128).min(frame);
            engine.process(&mut left[pos..end], &mut right[pos..end]);
            pos = end;
        }
    };
    for (frame, on, pitch, velocity) in events {
        run_to(frame.min(total), &mut engine);
        if on {
            engine.note_on(pitch, velocity);
        } else {
            engine.note_off(pitch);
        }
    }
    run_to(total, &mut engine);

    let mut wav = Vec::with_capacity(44 + total * 4);
    let data = (total * 4) as u32;
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data.to_le_bytes());
    let peak = left
        .iter()
        .chain(&right)
        .fold(0.0f32, |m, v| m.max(v.abs()))
        .max(1e-6);
    let scale = if peak > 0.98 { 0.98 / peak } else { 1.0 };
    for (l, r) in left.iter().zip(&right) {
        for v in [l, r] {
            wav.extend_from_slice(
                &(((v * scale).clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes(),
            );
        }
    }
    std::fs::File::create(out)
        .and_then(|mut file| file.write_all(&wav))
        .expect("the WAV");
    eprintln!("wrote {out}: peak {peak:.3}");
}
