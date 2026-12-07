//! Test helpers shared by more than one file's tests in `timeline`.

use super::midi_modulator;
use crate::device::{Block, Context, Lookahead, PitchSet, StockDevice, CHANNELS};
use crate::registry;
use crate::testing::GATE_RATE;

/// One of the three, prepared at the gate rate.
pub(super) fn device(type_id: &str) -> Box<dyn StockDevice> {
    registry::build(type_id, GATE_RATE, 512).expect("built")
}

/// ⛔ **Run a signal through a device with a chosen look-ahead.**
///
/// ▶ **This helper IS the gate suite's advantage check.** § 4 distinguishes
/// a timeline device from a look-ahead buffer by *changing the structure
/// without changing a sample of audio* — which is exactly what varying the
/// `Lookahead` while holding the signal does.
pub(super) fn render_with(
    device: &mut dyn StockDevice,
    signal: &[f64],
    lookahead: Lookahead,
) -> Vec<f64> {
    let context = Context {
        sample_rate: GATE_RATE,
        tempo_bpm: 120.0,
        rolling: true,
        lookahead,
        ..Context::default()
    };
    let block = 128;
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut out = Vec::with_capacity(signal.len());
    let mut at = 0;
    while at < signal.len() {
        let take = block.min(signal.len() - at);
        scratch[..take].copy_from_slice(&signal[at..at + take]);
        scratch[block..block + take].copy_from_slice(&signal[at..at + take]);
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        }
        out.extend_from_slice(&scratch[..take]);
        at += take;
    }
    out
}

/// ⛔ A context whose channel 1 is sounding `notes` at `velocity`.
pub(super) fn performing<'a>(
    sounding: &'a [PitchSet],
    pulse: &'a [crate::device::TrackPulse],
) -> Context<'a> {
    Context {
        sample_rate: GATE_RATE,
        tempo_bpm: 120.0,
        rolling: true,
        sounding,
        sounding_soon: sounding,
        sounding_ahead: sounding,
        pulse,
        ..Context::default()
    }
}

/// A set holding every pitch in `notes`.
pub(super) fn midi_modulator_notes(notes: &[u8]) -> PitchSet {
    let mut set = PitchSet::new();
    for note in notes {
        set.insert(*note);
    }
    set
}

/// ⛔ Render `signal` through `device` with that performance.
pub(super) fn reined(
    device: &mut dyn StockDevice,
    signal: &[f64],
    context: Context<'_>,
    block: usize,
) -> Vec<f64> {
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut out = Vec::with_capacity(signal.len());
    let mut at = 0;
    while at < signal.len() {
        let take = block.min(signal.len() - at);
        scratch.fill(0.0);
        {
            let (head, rest) = scratch.split_at_mut(block);
            head[..take].copy_from_slice(&signal[at..at + take]);
            rest[..take].copy_from_slice(&signal[at..at + take]);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        }
        out.extend_from_slice(&scratch[..take]);
        at += take;
    }
    out
}

/// An `Wavelyne MIDI Modulator` asking for `velocity` of the part on channel one, driving
/// `target_a` alone, with every other depth at zero.
pub(super) fn midi_modulator_on(
    target_a: f64,
    velocity_depth: f64,
    glide_ms: f64,
) -> Box<dyn StockDevice> {
    let mut device = registry::build("midi_modulator", GATE_RATE, 512).expect("built");
    device.set_param(midi_modulator::SOURCE, 1.0);
    device.set_param(midi_modulator::VELOCITY, velocity_depth);
    device.set_param(midi_modulator::PITCH, 0.0);
    device.set_param(midi_modulator::DENSITY, 0.0);
    device.set_param(midi_modulator::CURVE, 50.0);
    device.set_param(midi_modulator::GLIDE, glide_ms);
    device.set_param(midi_modulator::TARGET_A, target_a);
    device.set_param(midi_modulator::TARGET_B, 0.0);
    device.set_param(midi_modulator::MIX, 100.0);
    device
}
