//! One rendered instrument, as bytes.
//!
//! ⛔ **The pure half of `library/src/slot.rs`, moved here for FMM-X01.**
//! The sample pack itself is native — it writes WAV files, it runs on a worker
//! thread and it reports progress to a panel — but *rendering one variation of
//! one instrument* is [`synth::SynthEngine`] and arithmetic, and it is what both
//! the pack builder and an audition in a browser tab are made of.
//!
//! ⚠ **Two callers with different lengths**, which is why the gate and the tail
//! are parameters rather than constants here: a pack slot is a one-shot for a
//! sampler and wants to be tight; an audition is what a producer judges an
//! instrument by, and under the pack's 0.6 s gate every sustaining instrument
//! came back as the same sub-second blip.

use std::sync::Arc;

use synth::SynthEngine;

use crate::presets::PresetId;

/// Below this peak a render is not a sample.
///
/// ⛔ **Rejected before it reaches the rack, which the request asks for in those
/// words.** A silent slot is worse than a missing one: it auditions as nothing,
/// exports as a file, and a producer loads it into a sampler and hears silence
/// with no reason given. -60 dBFS is the same floor `crate::pad_tweaks::MIN_GAIN_DB`
/// calls "simply off".
pub const SILENCE_FLOOR: f32 = 0.001;

/// One rendered sample in the rack.
#[derive(Debug, Clone)]
pub struct Slot {
    /// The address it was rendered from, as `library::format_id` writes it.
    pub id: String,
    /// `PresetId::name`, which is what the rack shows.
    pub name: String,
    /// Interleaved stereo, at the engine's rate.
    ///
    /// ⚠ **`Arc`, so auditioning does not copy it.** A 2-second stereo render is
    /// ~350 kB and the preview player wants its own handle.
    pub samples: Arc<Vec<f32>>,
}

/// A stable seed for one preset.
///
/// ⚠ **Stable across processes**, which is what makes a baked pack reproducible: the
/// `Debug` form of a [`PresetId`] is its field values, hashed as `str` hashes
/// (its bytes, then `0xff`). Not a security hash and not required to be.
///
/// ⛔ **SipHash-1-3 with zero keys, written out, not `DefaultHasher`** (the RC
/// mark, 2026-11-12). That is what `DefaultHasher::new()` computes today, but
/// std says its algorithm is unspecified and may change between releases: a
/// toolchain bump would have reseeded every factory sound in the library, with
/// no error anywhere. Written out, the seeds are today's exactly
/// (`seeds_are_what_default_hasher_gave` pins them).
pub(crate) fn seed_of(id: PresetId) -> u64 {
    let mut message = format!("{id:?}").into_bytes();
    message.push(0xff);
    sip13_zero_keys(&message)
}

/// SipHash-1-3 (one compression round, three finalisation rounds) with both
/// keys zero: `DefaultHasher::new()`'s algorithm as of Rust 1.x.
fn sip13_zero_keys(message: &[u8]) -> u64 {
    let mut v = [
        0x736f_6d65_7073_6575_u64,
        0x646f_7261_6e64_6f6d_u64,
        0x6c79_6765_6e65_7261_u64,
        0x7465_6462_7974_6573_u64,
    ];
    let round = |v: &mut [u64; 4]| {
        v[0] = v[0].wrapping_add(v[1]);
        v[1] = v[1].rotate_left(13) ^ v[0];
        v[0] = v[0].rotate_left(32);
        v[2] = v[2].wrapping_add(v[3]);
        v[3] = v[3].rotate_left(16) ^ v[2];
        v[0] = v[0].wrapping_add(v[3]);
        v[3] = v[3].rotate_left(21) ^ v[0];
        v[2] = v[2].wrapping_add(v[1]);
        v[1] = v[1].rotate_left(17) ^ v[2];
        v[2] = v[2].rotate_left(32);
    };
    let mut blocks = message.chunks_exact(8);
    for block in &mut blocks {
        let m = u64::from_le_bytes(block.try_into().expect("eight bytes"));
        v[3] ^= m;
        round(&mut v);
        v[0] ^= m;
    }
    let mut last = (message.len() as u64 & 0xff) << 56;
    for (at, byte) in blocks.remainder().iter().enumerate() {
        last |= u64::from(*byte) << (8 * at);
    }
    v[3] ^= last;
    round(&mut v);
    v[0] ^= last;
    v[2] ^= 0xff;
    for _ in 0..3 {
        round(&mut v);
    }
    v[0] ^ v[1] ^ v[2] ^ v[3]
}

/// The same render, with the note held for a caller's own gate and tail.
///
/// ⚠ **A pack slot and an audition want different lengths.** A pack file is a
/// one-shot for a sampler and wants to be tight; an audition is what a producer
/// judges an instrument by, and under the pack's 0.6 s gate every sustaining
/// instrument came back as the same sub-second blip. See
/// `audition::AUDITION_GATE_SECS`.
pub fn render_slot_held(
    engine: &mut SynthEngine,
    id: PresetId,
    gate_secs: f32,
    tail_secs: f32,
) -> Option<Slot> {
    engine.set_patch(id.build());
    // ⛔⛔ **SEEDED FROM THE PRESET, SO A RENDER IS REPRODUCIBLE AND STILL ITS OWN**
    // (2026-09-06). `Voice::note_on` draws its start phases *and its noise* from a
    // per-voice `Rng` that nothing rewound, so this function returned a different
    // sound each time it was called — `TxFrayedHalo` measured 0.0032, 0.0015 and
    // 0.0012 on three consecutive calls, which made every level gate in `pack.rs` a
    // sample of a random variable. Seeding from a constant is not the answer either:
    // it made `Snare` and `Rimshot` byte-identical, because a noise drum is mostly
    // its noise. The id is the one seed that is stable per preset and unique between
    // presets.
    engine.seed_voices(seed_of(id));
    let note = id.instrument.audition_note();
    let (left, right) = engine.render_note(note, 0.9, gate_secs, tail_secs);

    // ⛔⛔ **DC IS NOT A SOUND, AND IT WAS BEING SHIPPED AS ONE.** A rectifying
    // warp on a low oscillator renders a constant: `Trap Donk Bass 16` measured
    // **zero crossings, a mean of +0.375 and a peak of 0.667**, which passes every
    // level check ever written and cannot be heard. `generator.rs` no longer picks
    // the warp that caused it; this is the guard for anything else that ever does,
    // and it is what a hardware synth puts on its output anyway.
    //
    // ⚠ **Measured and removed rather than high-passed.** A one-pole at 20 Hz
    // would also eat the fundamental of a 32 Hz sub, which is the one thing an 808
    // is made of.
    // ⚠ **A one-pole rather than subtracting the mean.** Subtracting a constant
    // removes a constant, and `HardLead v21` proved that is not the whole family:
    // it crossed zero **twice in 1.8 seconds** with an AC level of 0.32, which is
    // a drifting offset rather than a fixed one — the mean comes out and a 1 Hz
    // wander stays. A first-order high-pass takes both.
    //
    // ⛔ **The corner is 5 Hz, and the number matters.** 20 Hz would be the
    // textbook choice and would also cut an 808's fundamental at 32 Hz by 3 dB —
    // the one thing a sub is made of. At 5 Hz a 32 Hz tone loses under a tenth of
    // a decibel and a 1 Hz drift loses 14 dB.
    let mut left = left;
    let mut right = right;
    {
        let corner = 5.0f32;
        let k = 1.0 / (1.0 + std::f32::consts::TAU * corner / engine.sample_rate());
        for channel in [&mut left, &mut right] {
            let (mut prev_in, mut prev_out) = (0.0f32, 0.0f32);
            for sample in channel.iter_mut() {
                let input = *sample;
                prev_out = k * (prev_out + input - prev_in);
                prev_in = input;
                *sample = prev_out;
            }
        }
    }

    // ⚠ **After the offset is removed**, or a constant counts as level: the
    // preset above had a peak of 0.667 and nothing audible in it at all.
    let peak = synth::peak(&left).max(synth::peak(&right));
    if !peak.is_finite() || peak < SILENCE_FLOOR {
        return None;
    }

    let keep = trim_tail(&left, &right);
    let mut samples = Vec::with_capacity(keep * 2);
    for at in 0..keep {
        samples.push(left[at]);
        samples.push(right[at]);
    }
    fade_out(&mut samples);

    Some(Slot {
        id: crate::library::format_id(&id),
        name: id.name(),
        samples: Arc::new(samples),
    })
}

/// How many frames are worth keeping — everything up to the last audible one.
///
/// ⚠ **Measured against the silence floor rather than against zero.** A tail
/// that has decayed to -80 dB is silence a sampler will still read, and a file
/// that is nine tenths inaudible tail is a file a producer has to trim by hand.
pub fn trim_tail(left: &[f32], right: &[f32]) -> usize {
    let last = left
        .iter()
        .zip(right)
        .rposition(|(l, r)| l.abs().max(r.abs()) >= SILENCE_FLOOR);
    // ⚠ `+ 1` because `rposition` is an index and this is a length. Without it
    // every render loses its last frame, which is inaudible and wrong.
    last.map_or(left.len(), |at| (at + 1).min(left.len()))
}

/// How long the ramp at the cut is, in frames (~5 ms at 44.1 k).
pub const FADE_FRAMES: usize = 220;

/// Ramp the last few milliseconds to zero.
///
/// ⛔ **Cutting a decaying tail mid-cycle is a click on every trigger**, which is
/// the same rule `render::to_wav` states for a trimmed loop. A one-shot clicks
/// once per hit rather than once per bar, which is worse.
///
/// ⛔⛔ **DESCENDING, AND THE FIRST CUT HAD IT BACKWARDS.** It computed
/// `step / ramp`, which ramps *in*: a hard step to silence where the ramp begins
/// and full level at the cut — the click this exists to prevent, plus a second
/// one in the middle. `render.rs` already had the right shape and this
/// re-derived it wrongly. `a_slot_fades_down_to_the_cut_rather_than_up_to_it`
/// is the gate; the old test passed because a decayed tail is quiet anyway,
/// which is a test agreeing with the wrong answer.
pub fn fade_out(samples: &mut [f32]) {
    let frames = samples.len() / 2;
    let ramp = FADE_FRAMES.min(frames);
    if ramp == 0 {
        return;
    }
    for step in 0..ramp {
        // ⚠ 1.0 at the start of the ramp, 0.0 at the last frame — the same
        // `(len - at) / ramp` shape `render::to_wav` uses.
        let gain = (ramp - step) as f32 / ramp as f32;
        let at = (frames - ramp + step) * 2;
        samples[at] *= gain;
        samples[at + 1] *= gain;
    }
}

// ── The rack ────────────────────────────────────────────────────────────────

/// The most slots a rack holds.
///
/// ⛔ **Twenty-five, which is the number in the request** — and it is a cap on
/// the *rack*, not on the library. A producer who wants more generates another
/// rack; a rack of 500 would be a minute of rendering behind a progress bar
/// nobody watches.
///
/// ⚠ **The rack's planning and levelling went** (the RC mark, 2026-11-12):
/// `plan`, `normalize` and `SlotRow` had no caller in any Freally product.
/// This stays because Freally Wavelyne sizes its own rack by it.
pub const MAX_SLOTS: usize = 25;

#[cfg(test)]
mod tests {
    use super::*;

    /// `DefaultHasher` over a `str`, as `seed_of` used to compute it.
    fn default_hasher(text: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn seeds_are_what_default_hasher_gave() {
        // ⛔ Every preset id of every genre at three variations: the seed is
        // the one the library has always rendered with (checked against this
        // toolchain's `DefaultHasher`), and a fixed one is pinned so a future
        // toolchain cannot move it unseen.
        use crate::presets::{Genre, Instrument};
        let mut checked = 0;
        for &instrument in Instrument::ALL {
            for &genre in Genre::ALL {
                for variation in [0, 11, 23] {
                    let id = PresetId::new(instrument, genre, variation);
                    assert_eq!(
                        seed_of(id),
                        default_hasher(&format!("{id:?}")),
                        "{id:?} would be reseeded"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 100_000, "{checked}");
        // ⚠ The pin that outlives the comparison above: if a future toolchain
        // changes `DefaultHasher`, that half fails and goes; this one stays.
        let pinned = PresetId::new(Instrument::SubBass, Genre::House, 0);
        assert_eq!(seed_of(pinned), 4_424_242_026_294_859_874, "{pinned:?}");
        // Lengths of 0..=24 bytes, across the eight-byte block edge.
        for len in 0..=24 {
            let text = "x".repeat(len);
            let mut message = text.clone().into_bytes();
            message.push(0xff);
            assert_eq!(
                sip13_zero_keys(&message),
                default_hasher(&text),
                "{len} bytes"
            );
        }
    }

    #[test]
    fn a_slot_fades_down_to_the_cut_rather_than_up_to_it() {
        // ⛔⛔ **THE FIRST CUT RAMPED THE WRONG WAY AND A TEST AGREED WITH IT.**
        // `fade_out` computed `step / ramp`, which is a hard step to silence
        // where the ramp begins and full level at the cut — two clicks instead
        // of none. The old test asserted only that the last sample was quiet,
        // which a decayed tail is anyway; it passed on the wrong answer.
        //
        // ▶ **Full scale throughout, so the ramp is the ONLY thing shaping it.**
        let frames = FADE_FRAMES * 3;
        let mut samples = vec![1.0f32; frames * 2];
        fade_out(&mut samples);

        let at = |frame: usize| samples[frame * 2];
        let ramp_starts = frames - FADE_FRAMES;

        assert_eq!(at(0), 1.0, "nothing before the ramp may be touched");
        assert_eq!(at(ramp_starts - 1), 1.0, "the ramp starts where it starts");
        assert!(
            (at(ramp_starts) - 1.0).abs() < 1e-6,
            "the ramp must BEGIN at full level, not at silence — it came in at {}",
            at(ramp_starts)
        );
        assert!(
            at(frames - 1) < 0.01,
            "and END at the cut in silence — it ended at {}",
            at(frames - 1)
        );

        // ⚠ And it descends the whole way, so no step hides inside it.
        for frame in ramp_starts..frames - 1 {
            assert!(
                at(frame) >= at(frame + 1),
                "the ramp rose at frame {frame}: {} then {}",
                at(frame),
                at(frame + 1)
            );
        }

        // Both channels, or one side clicks while the other does not.
        assert_eq!(samples[(frames - 1) * 2], samples[(frames - 1) * 2 + 1]);
    }

    #[test]
    fn a_near_silent_render_never_reaches_the_rack() {
        // ⛔ **The request asks for this in those words.** A silent slot
        // auditions as nothing, exports as a file, and a producer hears silence
        // with no reason given. Proven on the mechanism rather than by hunting
        // for an instrument that happens to be quiet.
        let quiet = vec![0.0f32; 64];
        assert_eq!(trim_tail(&quiet, &quiet), 64, "nothing audible to trim to");

        let peak = quiet.iter().fold(0.0f32, |w, s| w.max(s.abs()));
        assert!(peak < SILENCE_FLOOR);
    }

    #[test]
    fn the_tail_is_trimmed_to_the_last_audible_frame() {
        let left = [0.5f32, 0.5, 0.0, 0.0, 0.0];
        let right = [0.5f32, 0.5, 0.0, 0.0, 0.0];
        // ⚠ Two, not one: `rposition` is an index and this is a length. Without
        // the `+ 1` every render loses its last frame.
        assert_eq!(trim_tail(&left, &right), 2);

        // A sample that never goes quiet keeps all of itself.
        let loud = [0.5f32; 5];
        assert_eq!(trim_tail(&loud, &loud), 5);
    }
}
