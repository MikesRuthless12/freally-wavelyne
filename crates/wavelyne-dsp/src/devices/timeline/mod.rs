//! `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay` — the three devices that know what is
//! coming.
//!
//! ⛔⛔ **THIS IS THE ADVANTAGE, AND IT IS NOT A LONGER BUFFER.**
//!
//! ▶ § 2.1a is explicit about the difference and the gate suite measures it:
//! reading two bars of *audio* ahead is **latency**, and every producer pays for
//! it. Reading the arrangement's *structure* two bars ahead costs **nothing**,
//! because the structure is already known — the chorus is at bar 33 whether or
//! not anybody has played it yet. A plugin cannot do this: no plugin format
//! exposes the host's arrangement, which is why these three devices can only
//! exist inside a DAW that also wrote them.
//!
//! ⚠ So all three declare **zero latency**, and their gate is that changing the
//! *structure* without changing a sample of audio changes what they do. See
//! [`crate::device::Lookahead`], which the engine fills in from the project.
//!
//! ## ⚠ The honest limit
//!
//! [`crate::device::Lookahead`] carries four numbers: how far to the next
//! section, the next note, the next clip, and how loud the next section is. That
//! is what these three read. § 2 also asks `Wavelyne Section Compressor` for the *shape* of the
//! section it is approaching; that is not there, and is not pretended. ▶ `Wavelyne Smart Gate`'s
//! Key Source is, since TASK-627: another track's audio through its side-chain input.

mod ducking_delay;
mod midi_modulator;
mod section_compressor;
mod smart_gate;
#[cfg(test)]
mod test_util;

pub(crate) use ducking_delay::DuckingDelay;
pub(crate) use midi_modulator::MidiModulator;
pub(crate) use section_compressor::SectionCompressor;
pub(crate) use smart_gate::SmartGate;

use crate::device::Context;

/// ⛔⛔ **How far away something `ticks` off at the block's first frame is at
/// frame `index` of it, in beats**, or `None`.
///
/// ▶ **Per sample, and counted down in TICKS.** The context says where the next
/// section, note or clip is when the block starts; every frame after it is
/// that much closer. The ticks are counted down first and only then turned into
/// beats, so frame `index` of a block reads the very bits frame 0 of a block
/// starting there would — which is what makes a device that reads it the same
/// at every host period, rather than a staircase with a step at every block.
///
/// ⚠ One conversion, so the four devices that look ahead cannot disagree about
/// what "two bars out" means.
fn beats_away(
    ticks: Option<u64>,
    index: usize,
    context: &Context,
    sample_rate: f64,
) -> Option<f64> {
    let ppq = f64::from(context.ppq.max(1));
    let ticks_per_sample = ppq * context.tempo_bpm.max(1.0) / 60.0 / sample_rate.max(1.0);
    #[allow(clippy::cast_precision_loss)]
    ticks.map(|ticks| (index as f64).mul_add(-ticks_per_sample, ticks as f64) / ppq)
}

/// ⛔ **A raised cosine from 0 to 1.**
///
/// ⚠ **Not a ramp.** A linear approach arrives at the boundary with its full
/// slope still on, which is heard as a corner; a raised cosine leaves and
/// arrives flat, which is why every approach in this module uses one.
fn approach(travel: f64) -> f64 {
    let travel = travel.clamp(0.0, 1.0);
    0.5 * (1.0 - (core::f64::consts::PI * travel).cos())
}

/// How many beats are in a bar. ⚠ Four, because `Lookahead` counts ticks and the
/// project's meter does not reach a device — said plainly rather than assumed
/// silently.
const BEATS_PER_BAR: f64 = 4.0;

#[cfg(test)]
mod tests {
    use super::test_util::{device, midi_modulator_notes, midi_modulator_on, performing, reined};
    use super::*;
    use crate::device::{Block, Lookahead, PitchSet, StockDevice, CHANNELS};
    use crate::registry;
    use crate::testing::{render, silence_in_silence_out, sine, GATE_RATE};

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("section_compressor", section_compressor::COUNT, "threshold"),
            ("smart_gate", smart_gate::COUNT, "threshold"),
            ("ducking_delay", ducking_delay::COUNT, "time"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn none_of_the_three_declares_latency() {
        // ⛔⛔ **THE ADVANTAGE, STATED AS A NUMBER.** Reading the arrangement
        // ahead of the playhead costs nothing. A device that declared latency
        // here would have turned the advantage into the cost it exists to
        // avoid — § 2.1a's whole distinction.
        for type_id in ["section_compressor", "smart_gate", "ducking_delay"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["section_compressor", "smart_gate", "ducking_delay"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn with_nothing_ahead_they_are_ordinary_devices() {
        // ⚠ Most of a song has no section boundary within two bars, and the
        // devices have to be usable there — a compressor that only worked near
        // a marker would be one nobody could put on a track.
        let signal = sine(300.0, 0.3, 8_000, GATE_RATE);
        for type_id in ["section_compressor", "smart_gate", "ducking_delay"] {
            let mut device = device(type_id);
            let out = render(device.as_mut(), &signal, 128);
            assert!(
                out.iter().any(|sample| sample.abs() > 1e-4),
                "{type_id} silenced a track with nothing ahead of it"
            );
        }
    }

    /// ⛔ **Render with EVERYTHING coming at frame `at`** — a section, a note
    /// and a clip — the context counting down to it block by block the way
    /// the engine does. ⚠ At 3 000 bpm a tick is exactly a sample, so the
    /// context is exact at every block size and the only thing that can
    /// differ between two block sizes is the device.
    fn render_counting(
        device: &mut dyn StockDevice,
        signal: &[f64],
        at_frame: usize,
        block: usize,
    ) -> Vec<f64> {
        const TEMPO: f64 = 3_000.0;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let take = block.min(signal.len() - at);
            let away = (at <= at_frame).then(|| (at_frame - at) as u64);
            let context = Context {
                sample_rate: GATE_RATE,
                tempo_bpm: TEMPO,
                rolling: true,
                lookahead: Lookahead {
                    next_section_ticks: away,
                    next_note_ticks: away,
                    next_clip_ticks: away,
                    next_section_level_db: away.map(|_| 6.0),
                },
                ..Context::default()
            };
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

    #[test]
    fn what_is_coming_does_not_change_with_the_hosts_block_size() {
        // ⛔⛔ **The block-size gate, with the context NOT empty.** Every other
        // block-size check hands a device a context with nothing coming, so
        // the one path these devices exist for was never held to it. `Wavelyne Smart Gate`
        // read the next note's distance once a block against a reach in
        // milliseconds, so it opened up to a block early — a different
        // moment at every host period; `Wavelyne Section Compressor` moved its threshold target
        // once a block, a staircase under its glide.
        assert_eq!(
            Context::default().ppq,
            960,
            "the 3 000 bpm trick needs 960 ppq"
        );
        let quiet = sine(400.0, 0.002, 40_000, GATE_RATE);
        let hot = sine(400.0, 0.4, 40_000, GATE_RATE);
        /// A device, the controls it is moved to, and what it is fed.
        type Case<'a> = (&'a str, &'a [(usize, f64)], &'a [f64]);
        let cases: [Case<'_>; 3] = [
            (
                "smart_gate",
                &[(smart_gate::THRESHOLD, -20.0), (smart_gate::FLOOR, -60.0)],
                &quiet,
            ),
            (
                "section_compressor",
                &[
                    (section_compressor::THRESHOLD, -6.0),
                    (section_compressor::LANDING, -30.0),
                ],
                &hot,
            ),
            (
                "ducking_delay",
                &[(ducking_delay::ACTION, 1.0), (ducking_delay::MIX, 100.0)],
                &hot,
            ),
        ];
        for (type_id, settings, signal) in cases {
            let run = |block: usize| -> Vec<f64> {
                let mut device = device(type_id);
                for (index, value) in settings {
                    device.set_param(*index, *value);
                }
                render_counting(device.as_mut(), signal, 20_000, block)
            };
            let reference = run(1);
            for block in [480_usize, 441] {
                let worst = run(block)
                    .iter()
                    .zip(&reference)
                    .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
                assert!(
                    worst < 1e-9,
                    "{type_id} in {block}-frame blocks differed from one frame at a time by {worst:.3e} with something coming"
                );
            }
        }

        // ⚠ And `Wavelyne MIDI Modulator`, with a part performing.
        let sounding = [PitchSet::new(), midi_modulator_notes(&[60, 67])];
        let pulse = [
            crate::device::TrackPulse::default(),
            crate::device::TrackPulse {
                velocity: 0.8,
                density: 3,
            },
        ];
        for target in [1.0, 2.0, 3.0] {
            let run = |block: usize| -> Vec<f64> {
                let mut device = midi_modulator_on(target, 100.0, 40.0);
                reined(device.as_mut(), &hot, performing(&sounding, &pulse), block)
            };
            let reference = run(1);
            for block in [480_usize, 441] {
                let worst = run(block)
                    .iter()
                    .zip(&reference)
                    .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
                assert!(
                    worst < 1e-9,
                    "rein (target {target}) in {block}-frame blocks differed from one frame at a time by {worst:.3e}"
                );
            }
        }
    }
}
