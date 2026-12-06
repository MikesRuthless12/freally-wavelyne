//! ⛔⛔ **ALL 197 HAVE TO BE PLAYABLE ON A TRACK, NOT ONLY AUDIBLE IN A BROWSER.**
//!
//! ▶ Owner: *"go ahead and finish wiring all 197 so i can play them"*.
//!
//! ⛔ **What was wrong, in two layers.** The browser listed 197 Secretarium
//! instruments and `device_add` could not build one of them — the ids were not
//! in the plugin index, so *Add* on `Violin` answered *"no scanned plugin has
//! the id bowed.0"*. And underneath that, `Wavelyne Modelled Synth` selected only an
//! **engine**, so it got that engine's default kind and `Violin`, `Cello` and
//! `Double Bass` would have been three ids for one sound.
//!
//! ⚠ **This renders each one and listens.** A device that builds and outputs
//! silence is the shape this project produces most often; building is not the
//! property that matters.

use wavelyne_dsp::audition;
use wavelyne_dsp::device::Audition;
use wavelyne_dsp::secretarium;

// ⚠ An integration test binary links the whole crate's dependency list.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use wavelyne_tune as _;

const RATE: f64 = 48_000.0;

/// ⛔⛔ **HOW MANY INSTRUMENTS ARE RENDERED AT ONCE.**
///
/// ▶ Owner instruction, 2026-09-02: *"optimize my local ci runner and my cargo
/// tests for optimal runtime to ensure that my tests only take as long as they
/// need to, and do it without sharding"*.
///
/// ⚠ **Measured before it was changed** (the roadmap's own rule): this file was
/// **383 seconds** on a 32-core machine, and all of it was one test rendering
/// 248 instruments one after another. libtest runs *tests* in parallel and there
/// were two, so 31 cores sat idle for six minutes.
///
/// ⛔ **`std::thread::scope`, not a dependency.** The work is embarrassingly
/// parallel — each instrument builds its own device and renders into its own
/// buffer, sharing nothing — so a scoped thread per chunk needs no `rayon`, no
/// new entry in the dependency graph and no `cargo deny` conversation.
///
/// ⚠ **This is not sharding.** Sharding splits a suite across *runs* and hides
/// what any one run covers; this renders the same 248 instruments in the same
/// test and asserts on all of them. Nothing is skipped and nothing is deferred.
fn lanes() -> usize {
    std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get)
}

/// Render one of them the way the browser's preview would.
fn render(type_id: &str, note: u8, hold_ms: u32, tail_ms: u32) -> audition::Rendered {
    let mut device = wavelyne_dsp::registry::build(type_id, RATE, 512)
        .unwrap_or_else(|| panic!("⛔ {type_id} could not be built at all"));
    audition::render_device(
        device.as_mut(),
        Audition {
            note,
            velocity: 100,
            hold_ms,
            tail_ms,
        },
        RATE,
    )
}

#[test]
fn every_one_of_them_builds_and_makes_a_sound() {
    let all = secretarium::all();
    // ⛔⛔ **ALL 1,648, COUNTED SHELF BY SHELF** — TASK-382, FR-102: *"every
    // instrument loads and sounds"*. ▶ This gate was written for 197 and said
    // `>= 190`, so it went on passing whatever the browser lost above that.
    // The browser now shows every one of the 1,648 — the 248 and the four
    // Factory Expansions' 350 each — and this is the render under each row.
    // ⚠ Per shelf, because four shelves summing to 1,400 is also one pack of
    // 1,400 and three empty ones.
    let on = |shelf: secretarium::Collection| all.iter().filter(|i| i.collection == shelf).count();
    assert_eq!(
        on(secretarium::Collection::Factory),
        248,
        "⛔ the Factory shelf"
    );
    for shelf in [
        secretarium::Collection::Expansion,
        secretarium::Collection::Expansion2,
        secretarium::Collection::Expansion3,
        secretarium::Collection::Expansion4,
    ] {
        assert_eq!(on(shelf), 350, "⛔ the {shelf:?} shelf");
    }
    assert_eq!(
        all.len(),
        1_648,
        "⛔ the catalogue is not the 1,648 the browser lists"
    );

    // ⛔ **Rendered across every core**, in chunks, and the findings gathered
    // afterwards — see [`lanes`] for why and for what this is not.
    let lanes = lanes().min(all.len().max(1));
    let per_lane = all.len().div_ceil(lanes);
    let mut silent: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = all
            .chunks(per_lane)
            .map(|chunk| {
                scope.spawn(move || {
                    let mut found = Vec::new();
                    for instrument in chunk {
                        // ⚠ Held briefly and left to ring: a struck voice says
                        // everything in its tail, and a bowed one needs the bow
                        // to have started.
                        let rendered = render(&instrument.id, instrument.note, 100, 150);
                        // ⛔ **Finite as well as audible** (TASK-382). A `NaN`
                        // is not silence — `raw_peak` folds it away with
                        // `f32::max` — and it is what crashes a host later, at
                        // a meter or a WAV writer.
                        if !rendered.samples.iter().all(|s| s.is_finite()) {
                            found.push(format!(
                                "{} ({}) — NOT A NUMBER",
                                instrument.name, instrument.id
                            ));
                        } else if rendered.raw_peak <= 1e-4 {
                            found.push(format!("{} ({})", instrument.name, instrument.id));
                        }
                    }
                    found
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a render lane panicked"))
            .collect()
    });
    // ⚠ **Sorted, so the failure message is stable.** Without it the order
    // depends on which lane finished first, and two runs of the same broken tree
    // print two different lists.
    silent.sort();

    assert!(
        silent.is_empty(),
        "⛔ {} of {} factory instruments render SILENCE (or not a number) on a track:\n  {}",
        silent.len(),
        all.len(),
        silent.join("\n  ")
    );
}

#[test]
fn two_instruments_from_one_engine_do_not_sound_the_same() {
    // ⛔⛔ **THE DEFECT THE PINNED KIND EXISTS FOR.**
    //
    // ▶ Setting only `patch.engine` gives that engine's *default* kind, so
    // every bowed instrument was a `Violin`. ⚠ The gate above passes happily on
    // that — all three make *a* noise. This is the one that says they are
    // different noises.
    //
    // ⚠ **Rendered at the same note**, or a difference could just be pitch.
    let all = secretarium::all();
    let id_of = |name: &str| {
        all.iter()
            .find(|i| i.name == name)
            .unwrap_or_else(|| panic!("{name} is not in the catalogue"))
            .id
            .clone()
    };

    let violin = render(&id_of("Violin"), 60, 400, 300).samples;
    let cello = render(&id_of("Cello"), 60, 400, 300).samples;
    let bass = render(&id_of("Double Bass"), 60, 400, 300).samples;

    let differs = |a: &[f32], b: &[f32]| a.iter().zip(b).any(|(x, y)| (x - y).abs() > 1e-4);
    assert!(
        differs(&violin, &cello),
        "⛔ Violin and Cello render identical samples — the kind inside the \
         engine is not being set, so every bowed instrument is a Violin"
    );
    assert!(
        differs(&cello, &bass),
        "⛔ Cello and Double Bass render identical samples"
    );

    // ⚠ And across engines too, so a `Grand Piano` is not a `Flute`.
    let piano = render(&id_of("Grand Piano"), 60, 400, 300).samples;
    let flute = render(&id_of("Flute"), 60, 400, 300).samples;
    assert!(
        differs(&piano, &flute),
        "⛔ Grand Piano and Flute are one sound"
    );
}
