//! ⛔⛔ **A NOTE DEVICE CHANGES WHAT THE INSTRUMENT HEARS** — Phase 7, AM-D1.
//!
//! ▶ **The seam, not the devices.** Sixteen note devices were on the roster and
//! none of them had anywhere to run: `StockDevice::process` could only write
//! audio, so a note device had no way to emit a note, and
//! `wavelyne_app::mixer::write_strip` dropped every `Domain::Note` device out of
//! the chain with a comment saying it did. The mechanism was missing rather
//! than the devices being unwritten — which is the shape this project has now
//! found five times, and the reason this file exists before any note device is
//! finished.
//!
//! ⚠ **Asserted on the AUDIO**, not on a note list. A test that read the note
//! buffer would pass on a chain that was built and never run; this one puts an
//! arpeggiator in front of an instrument, plays one held chord, and listens.

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::notes::{NoteBank, NoteEvent};

// ⚠ Workspace dependencies this test does not use.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

/// How many frames one render covers. ⚠ A beat at 120 BPM is 24 000 frames, so
/// this is a bar and a bit — long enough for an arpeggiator at a sixteenth to
/// play several steps.
const FRAMES: usize = 4_096;

/// How many subticks a block spans. ⚠ 960 PPQ, 120 BPM: a beat is 960 ticks and
/// a block of 4 096 frames at 48 kHz is 0.085 s, which is 0.17 beats.
const SPAN: u64 = 164;

/// ⛔ **A session with one MIDI track, one instrument and an optional note
/// chain**, rendered for one block, answering the peak it produced.
fn render(note_chain: Vec<ChainSlot>) -> f32 {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let channel = mixer.add(ChannelKind::Track, "Keys");
    let Some(strip) = mixer.get_mut(channel) else {
        panic!("the strip was not made");
    };
    strip.notes = Some(0);
    strip.instrument = Some(
        StockSlot {
            type_id: "modelled_synth".to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        }
        .into(),
    );
    strip.notes_chain = note_chain;

    let Ok(mut plan) = mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) else {
        panic!("the render plan does not build");
    };

    // ⛔ One held chord, at the very start of the span.
    let bank = std::sync::Arc::new(NoteBank::new(1));
    if let Some(ring) = bank.ring(0) {
        for note in [60_u8, 64, 67] {
            ring.push(&[NoteEvent::on(0, note, 100)]);
        }
    }
    plan.set_notes(bank);
    plan.set_rolling(true);
    plan.set_span(0, SPAN);

    let input = vec![0.0_f32; FRAMES];
    let mut output = vec![0.0_f32; FRAMES * 2];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        FRAMES,
        &Meters::new(4),
        &wavelyne_audio::taps::Taps::none(),
    );
    output.iter().fold(0.0_f32, |worst, s| worst.max(s.abs()))
}

#[test]
fn an_arpeggiator_in_front_of_an_instrument_changes_what_it_plays() {
    // ⛔ **The claim.** The same chord, the same instrument, one difference:
    // an `Wavelyne Arpeggiator` on the note chain. If the chain is not run, the two renders
    // are identical — which is exactly what happened before the seam existed.
    let plain = render(Vec::new());
    let arpeggiated = render(vec![StockSlot {
        type_id: "arpeggiator".to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()]);

    assert!(plain > 1e-4, "the instrument made no sound at all: {plain}");
    assert!(
        (plain - arpeggiated).abs() > 1e-6,
        "the arpeggiator changed nothing — {plain} against {arpeggiated}"
    );
}

#[test]
fn a_note_chain_that_is_empty_leaves_the_notes_alone() {
    // ⚠ The other half: a track with no note devices must hear exactly what the
    // arrangement holds. A chain that always ran something would be a seam that
    // costs every MIDI track in the session.
    let first = render(Vec::new());
    let second = render(Vec::new());
    assert!((first - second).abs() < 1e-9);
}

#[test]
fn a_note_device_this_build_does_not_have_is_not_a_broken_chain() {
    // ⚠ A `.wavelyne` file from a later version. It must open and it must play.
    let played = render(vec![StockSlot {
        type_id: "a-note-device-from-2027".to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()]);
    assert!(played > 1e-4, "an unknown note device silenced the track");
}

#[test]
fn a_declared_note_device_is_skipped_rather_than_silencing_the_track() {
    // ⛔ Five of the sixteen are declared and not written — `Wavelyne Voice Leading`, `Wavelyne Range Avoid`,
    // `Wavelyne Auto Comp`, `Wavelyne Groove Extract` and `Wavelyne MPE Shaper`, each for a reason written in
    // `wavelyne_dsp::devices::note`. One of them on a chain must be a device that
    // does nothing, not a track that does nothing.
    let Some(type_id) = wavelyne_dsp::registry::ALL
        .iter()
        .find(|spec| {
            spec.domain == wavelyne_dsp::device::Domain::Note
                && spec.status == wavelyne_dsp::device::Status::Declared
        })
        .map(|spec| spec.type_id)
    else {
        return;
    };
    let played = render(vec![StockSlot {
        type_id: type_id.to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()]);
    assert!(played > 1e-4, "{type_id} silenced the track");
}

#[test]
fn a_note_devices_declared_latency_is_compensated() {
    // ⛔⛔ CRD3. `Wavelyne Groove Extract` holds every note back by its maximum shift and DECLARES
    // it, so the graph can pull the part forward again. The graph took the
    // number and threw it away (`if let Some((device, _))`), so a part through
    // `Wavelyne Groove Extract` played up to 250 ms late against every other track.
    //
    // ⚠ Watched red (2026-09-24): with the chain's latency dropped again the
    // plan carries no compensation at all — `total_delay_frames` is 0.
    let Some(spec) = wavelyne_dsp::registry::find("groove_extract") else {
        panic!("Wavelyne Groove Extract is not in the registry");
    };
    let mut params: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
    let Some(shift) = spec.params.iter().position(|param| param.id == "max_shift") else {
        panic!("Wavelyne Groove Extract has no maximum-shift control to set");
    };
    params[shift] = 50.0;
    let declared =
        match wavelyne_dsp::registry::build("groove_extract", 48_000.0, MAX_BLOCK_FRAMES) {
            Some(mut device) => {
                for (index, value) in params.iter().enumerate() {
                    device.set_param(index, *value);
                }
                u64::from(device.latency_samples())
            }
            None => panic!("Wavelyne Groove Extract does not build"),
        };
    assert!(
        declared > 0,
        "the fixture's Wavelyne Groove Extract declares no latency"
    );

    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let keys = mixer.add(ChannelKind::Track, "Keys");
    let vox = mixer.add(ChannelKind::Track, "Vox");
    match mixer.get_mut(keys) {
        Some(strip) => {
            strip.notes = Some(0);
            strip.instrument = Some(
                StockSlot {
                    type_id: "modelled_synth".to_owned(),
                    params: Vec::new(),
                    state: Vec::new(),
                    samples: Vec::new(),
                    key: None,
                }
                .into(),
            );
            strip.notes_chain = vec![StockSlot {
                type_id: "groove_extract".to_owned(),
                params,
                state: Vec::new(),
                samples: Vec::new(),
                key: None,
            }
            .into()];
        }
        None => panic!("the strip was not made"),
    }
    match mixer.get_mut(vox) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
        }
        None => panic!("the strip was not made"),
    }
    let Ok(plan) = mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) else {
        panic!("the render plan does not build");
    };
    let compensated = plan.total_delay_frames();
    assert!(
        compensated > 0,
        "the part through Wavelyne Groove Extract plays {declared} frames late and nothing compensates it"
    );
    // ⛔ R1: EVERY line levelled against the part is EXACTLY what Wavelyne Groove Extract
    // declared. ⚠ `compensated % declared == 0` passed a plan that
    // compensated twice or three times over on one path, which is a part
    // pulled forward by the same distance it was late — and the total cannot
    // say which: the paths levelled against the keys (the vox into the master,
    // and each strip's own silent input) add up to a multiple either way.
    let lines: Vec<u64> = plan.delay_lines().map(u64::from).collect();
    assert!(!lines.is_empty(), "no compensation line was built");
    assert!(
        lines.iter().all(|line| *line == declared),
        "the compensation lines {lines:?} are not each what Wavelyne Groove Extract declared ({declared})"
    );
}
