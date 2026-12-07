//! ⛔⛔ **ONE AUDIO FILE PER INSTRUMENT, IN THE KEY IT SOUNDS BEST IN.**
//!
//! ▶ Owner instruction: *"it should just load an audio clip for the one shot,
//! not the whole instrument unless it's added to the arrangement view"*, and
//! *"each individual instrument should have their own audio file in the actual
//! note/key that sounds best — if violin sounds best in c3 then it should be in
//! c3, if tuba sounds good in c5 then it should be in c5"*.
//!
//! ⛔ **Why this exists at all.** Previewing used to build the whole modelled
//! instrument and render it live, on the UI thread. Measured in release at
//! 48 kHz: `Wavelyne Section Player` **8,886 ms**, `Wavelyne Instrument Rack` **5,238 ms**. Clicking ▶ froze the
//! application for nine seconds and clicking again queued another nine — which
//! is what the owner reported as *"the instruments load really slow"* and *"it
//! eventually crashes the app"*. A baked clip is a file read: milliseconds, and
//! no synthesis engine is constructed until the instrument is put on a track.
//!
//! ⛔ **Written into `src-tauri/assets/oneshots/`, and the path matters.**
//! Declaring them as `../assets/oneshots` put a literal **`_up_`** directory in
//! the installed tree — `Freally Wavelyne\_up_\assets\oneshots\` — while the app
//! resolved `assets/oneshots`, so every clip was missing in the *installed*
//! build and present in every dev run. Found by extracting the MSI, not by
//! reading the config.
//!
//! ⚠ **Run at build time**, not on the producer's machine:
//!
//! ```text
//! cargo run --release -p wavelyne-dsp --bin bake-oneshots
//! ```

// ⚠ A binary in this crate links the whole crate's dependency list.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use synth::engine::SynthEngine;
use synth::engine_kind::EngineKind;
use synth::patch::Patch;
use wavelyne_dsp::secretarium::{self, FactoryInstrument, Instrument};

/// ⚠ 44.1 kHz mono 16-bit: a demonstration clip, not a master. Stereo would
/// double the bundle for a difference nobody can hear in a two-second one-shot,
/// and the preview voice widens mono to both sides anyway.
const RATE: f32 = 44_100.0;

/// ⛔ **Every clip peaks at the same place**, so choosing between two
/// instruments is choosing between their sounds and not their gain staging.
/// ⚠ This is also what covers the uncalibrated percussion voices — `Wavelyne Drums` is
/// +34 dBFS raw and `Wavelyne FM Percussion` −26, and a browser that loud is unusable.
const PEAK: f32 = 0.891; // −1 dBFS.

/// ⛔⛔ **HOW LONG EACH INSTRUMENT IS HELD AND LEFT TO RING — THE IMPORT'S
/// ANSWER, NOT A PER-FAMILY ONE.**
///
/// ▶ This was a `match` over ten families: every mallet got the same 0.05/2.95
/// and every string the same 2.0/1.0. The taxonomy carries `render_time()`
/// **per instrument** — a riser gated for three seconds, a kick for fifty
/// milliseconds, a drone for four — authored from the same owner instruction
/// the family table was a first approximation of.
///
/// ⚠ **So the local table is gone rather than kept beside it.** Two answers to
/// "how long is a one-shot" is how the browser's clips and the plugin's stop
/// agreeing, and the family one is strictly the coarser of the two.
///
/// ⛔⛔ **And then the upstream deleted `render_time()`** — `Freally MIDI
/// Master` commit `c93c9d15` (its whole-tree simplify, 2026-09-24) removed it as
/// dead code, because nothing on *its* side called it any more. `taxonomy.rs`
/// is MIDI Master's own (`freally_library::presets`, pinned by tag), so it
/// cannot come back there. ▶ It lives here now, **value for value what the upstream held**, so
/// every one-shot bakes to the same audio it did before the re-import. ⚠ This
/// is the only reader of these numbers; if the upstream ever reintroduces an
/// answer, delete this and call that.
///
/// ⛔ **A piano that rings a released note out plays its whole decay**
/// (`synth::piano::PianoParams::repedal`, Freally MIDI Master 2026-10-12): at
/// the table's 1.3 s rung, the Grand's one-shot stopped with the note still
/// loud. [`trim_tail`] then ends it where it falls under the floor.
fn shape(instrument: &Instrument, patch: &Patch) -> (f32, f32) {
    let (hold, ring) = render_time(instrument.instrument);
    if rings_out(patch) {
        (hold, RING_OUT_TAIL_SECS)
    } else {
        (hold, ring)
    }
}

/// The tail of a piano that rings a released note out — Freally MIDI Master's
/// `audition::RING_OUT_TAIL_SECS`, value for value: its recorded grand rings
/// for 7.7 s.
const RING_OUT_TAIL_SECS: f32 = 6.5;

/// ⚠ The engine as well as the flag, as Freally MIDI Master asks: a Pizzicato
/// piano is a harp — the articulation changes its engine and leaves the flag.
fn rings_out(patch: &Patch) -> bool {
    patch.model.piano.repedal && patch.engine == EngineKind::Piano
}

/// `(hold, ring)` in seconds, per instrument — the table `factory::taxonomy`
/// carried until upstream `c93c9d15`.
fn render_time(instrument: FactoryInstrument) -> (f32, f32) {
    use FactoryInstrument::*;
    match instrument {
        Kick | Snare | Clap | Rimshot | Shaker | HiHat => (0.05, 0.95),
        OpenHat | Tom | Cowbell | Percussion => (0.15, 1.35),
        Cymbal | Impact => (0.1, 2.9),
        Riser | Downlifter | Sweep => (3.0, 1.0),
        Drone | Atmosphere | Texture | DronePad | EvolvingPad => (4.0, 2.0),
        Pluck | PluckBass | PluckLead | Kalimba | Glockenspiel | MusicBox => (0.3, 1.7),
        Bell | Chime | Vibraphone | Marimba | Steelpan => (0.5, 2.5),
        WarmPad | StringPad | ChoirPad | GlassPad | Strings | Choir => (2.5, 2.0),
        _ => (1.2, 1.3),
    }
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/assets/oneshots");
    if let Err(why) = fs::create_dir_all(&root) {
        eprintln!("⛔ cannot create {}: {why}", root.display());
        std::process::exit(1);
    }

    let all = secretarium::all();
    let started = Instant::now();

    // ⛔⛔ **ACROSS EVERY CORE**, because `ci:local` runs this on every pass.
    //
    // ▶ Owner instruction, 2026-09-02: *"optimize my local ci runner and my
    // cargo tests for optimal runtime"*. ⚠ Measured first: **168 seconds**
    // serially for 248 instruments, on a machine with 32 cores — and it is a
    // gate, so every `npm run ci:local` paid all of it.
    //
    // ⚠ **Each instrument renders into its own buffer and writes its own file.**
    // Nothing is shared, so this is `testing::in_parallel` — the same
    // work-stealing cursor the gate suite uses, for the same reason: the roster
    // is uneven, and static chunks leave one lane holding the expensive voices
    // while the rest idle.
    let baked = wavelyne_dsp::testing::in_parallel(&all, |instrument| {
        let t = Instant::now();
        let samples = render(instrument);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let path = root.join(format!("{}.wav", instrument.id));
        match write_wav(&path, &samples) {
            Ok(n) => Some((n, ms, instrument.name)),
            Err(why) => {
                eprintln!("⛔ cannot write {}: {why}", path.display());
                std::process::exit(1);
            }
        }
    });

    let bytes: u64 = baked.iter().map(|(n, _, _)| n).sum();
    // ⚠ The slowest is still reported — it is how a voice that has become
    // expensive gets noticed — but it is now the slowest *render*, not the
    // slowest position in a queue.
    let slowest = baked.iter().fold((0.0f64, ""), |worst, (_, ms, name)| {
        if *ms > worst.0 {
            (*ms, name)
        } else {
            worst
        }
    });

    let secs = started.elapsed().as_secs_f64();
    println!("baked {} one-shots in {secs:.1}s", all.len());
    println!(
        "  {:.1} MB total, {:.0} kB average",
        bytes as f64 / 1_048_576.0,
        bytes as f64 / all.len() as f64 / 1024.0
    );
    println!("  slowest to render: {} at {:.0} ms", slowest.1, slowest.0);
}

/// ⛔ **Rendered at the instrument's own note**, from `natural_note`.
fn render(instrument: &Instrument) -> Vec<f32> {
    let patch = secretarium::patch_for(instrument);
    let (gate, tail) = shape(instrument, &patch);
    let mut engine = SynthEngine::new(RATE);
    engine.set_patch(patch);
    engine.prime();
    let (left, right) = engine.render_note(instrument.note, 0.85, gate, tail);

    // ⚠ Summed to mono *before* normalising, or the peak would be measured on a
    // signal that is not the one being written.
    let mut mono: Vec<f32> = left
        .iter()
        .zip(&right)
        .map(|(l, r)| (l + r) * 0.5)
        .collect();

    let peak = mono.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 1e-9 {
        let gain = PEAK / peak;
        for s in &mut mono {
            *s *= gain;
        }
    }
    trim_tail(mono)
}

/// ⛔ **Cut the silence off the end.** ⚠ A tail budget is a guess about the
/// longest case; writing the guess out for every instrument means a woodblock
/// carries a second and a half of digital silence, and the bundle carries it
/// once per instrument. Cut where the sound has genuinely gone — 60 dB down —
/// and keep a short fade so the cut is not a click.
fn trim_tail(mut samples: Vec<f32>) -> Vec<f32> {
    const FLOOR: f32 = 0.001; // −60 dBFS.
    let last = samples
        .iter()
        .rposition(|s| s.abs() > FLOOR)
        .unwrap_or(samples.len().saturating_sub(1));
    let end = (last + (RATE * 0.01) as usize).min(samples.len());
    samples.truncate(end);
    let fade = (RATE * 0.005) as usize;
    let len = samples.len();
    for (i, s) in samples
        .iter_mut()
        .skip(len.saturating_sub(fade))
        .enumerate()
    {
        let t = 1.0 - (i as f32 / fade as f32);
        *s *= t.clamp(0.0, 1.0);
    }
    samples
}

/// A 44-byte canonical header and 16-bit little-endian samples.
fn write_wav(path: &std::path::Path, samples: &[f32]) -> std::io::Result<u64> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&(RATE as u32 * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut file = fs::File::create(path)?;
    file.write_all(&out)?;
    Ok(out.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instrument(id: &str) -> &'static Instrument {
        secretarium::find(id).unwrap_or_else(|| panic!("⛔ no {id}"))
    }

    #[test]
    fn a_piano_that_rings_out_gets_the_whole_decay_and_nothing_else_does() {
        // ⛔ Freally MIDI Master, 2026-10-12: the one-shot of a piano that
        // rings a released note out stopped at four seconds with the note
        // still 24 dB up. Its tail is the ring-out's; every other instrument's
        // is the table's.
        let grand = instrument("factory.grandpiano");
        let (_, tail) = shape(grand, &secretarium::patch_for(grand));
        assert!((tail - RING_OUT_TAIL_SECS).abs() < f32::EPSILON);
        for id in ["factory.violin", "factory.warmpad"] {
            let other = instrument(id);
            assert_eq!(
                shape(other, &secretarium::patch_for(other)),
                render_time(other.instrument),
                "{id}"
            );
        }
    }

    #[test]
    fn the_grands_one_shot_is_not_cut_off_while_it_rings() {
        let grand = instrument("factory.grandpiano");
        let samples = render(grand);
        #[allow(clippy::cast_precision_loss)]
        let seconds = samples.len() as f32 / RATE;
        // ⚠ The table's 1.2 s held and 1.3 s rung would end it at 2.5 s.
        assert!(
            seconds > 4.0,
            "⛔ the Grand's one-shot ends at {seconds:.2} s, cut off while it rings"
        );
    }
}
