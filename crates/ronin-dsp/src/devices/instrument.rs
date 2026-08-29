//! `Crucible` — the front panel for the modelled synthesis engines.
//!
//! ⛔ **A THIN HOST OVER AN IMPORTED CRATE, AND IT AUTHORS NO DSP.**
//! `docs/product-roadmap.md` TASK-077: *"Ronin lifts this crate ONCE and gets
//! every factory instrument in it … there is no Ronin instrument-DSP work and
//! there must never be."* Every sound this device makes is `ronin-synth`'s, so
//! that a preset made in Freally MIDI Master sounds the same here.
//!
//! ## ⚠ Two honest limits, both forced by something outside this file
//!
//! 1. **Thirteen engines, not thirty-seven.** The build spec describes
//!    `Crucible` as the panel for 37 engines over 975 instruments — that is
//!    Freally MIDI Master's Phase 4.8, which has not landed. TASK-077 says what
//!    to do: *"import what exists and do not wait … what must never happen is
//!    Ronin authoring the missing ones itself to get ahead."* The panel binds
//!    what the crate has, so re-importing widens it with no change here.
//! 2. ▶ **It renders in STEREO, and it did not until the graph could.** The
//!    engine has always produced a proper stereo pair — its own delay and
//!    reverb are stereo — and the first version of this device summed the two
//!    at half because every node in the render graph had one buffer. That is
//!    fixed: the pair now reaches the mix as a pair, which is most of what
//!    makes these instruments sound like instruments rather than like a mono
//!    recording of one.

use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice};
use crate::devices::{Params, Smoothed};
use crate::level;

use ronin_synth::engine::SynthEngine;
use ronin_synth::engine_kind::EngineKind;

/// ⛔ **How many synthesis engines the imported crate has.**
///
/// ⚠ **Read from the crate rather than written down**, so it widens by itself
/// when the upstream does — and so nothing in this product can claim a number
/// the import does not have. `registry`'s own test asserts `Crucible`'s
/// selector reaches exactly this many.
#[must_use]
pub fn engine_count() -> usize {
    EngineKind::ALL.len()
}

/// `Crucible` — the panel for the modelled engines.
pub(crate) struct Crucible {
    /// Its controls.
    params: Params,
    /// ⛔ The imported crate. Every sound is its.
    engine: SynthEngine,
    /// Left and right, before they are summed.
    left: Vec<f32>,
    /// The right side of the same block.
    right: Vec<f32>,
    /// Output, smoothed.
    output: Smoothed,
    /// Which engine is loaded, so a change is noticed once rather than per
    /// block.
    loaded: usize,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Crucible`'s control indices, in panel order.
mod crucible {
    /// Which of the imported engines.
    pub(super) const ENGINE: usize = 0;
    /// Portamento.
    ///
    /// ⚠ **There is no Bend Range control and that is on purpose.** Nothing
    /// delivers pitch bend to a device yet — `NoteMessage` carries note-ons,
    /// note-offs and an all-off — so a bend range knob would turn and do
    /// nothing. That is the control-less feature Phase Gate 4 found four of,
    /// and it arrives with the message that gives it something to scale.
    pub(super) const GLIDE: usize = 1;
    /// Output.
    pub(super) const OUTPUT: usize = 2;
}

impl Crucible {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            engine: SynthEngine::new(48_000.0),
            left: Vec::new(),
            right: Vec::new(),
            output: Smoothed::new(1.0, 4.0),
            loaded: usize::MAX,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Crucible {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.engine = SynthEngine::new(rate);
        self.left = vec![0.0; max_block.max(1)];
        self.right = vec![0.0; max_block.max(1)];
        self.loaded = usize::MAX;
        self.output
            .jump(level::from_db(self.params.get(crucible::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ An instrument generates rather than delays: there is no input for
        // it to be late against.
        0
    }

    fn reset(&mut self) {
        self.engine.all_notes_off();
        self.left.fill(0.0);
        self.right.fill(0.0);
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames().min(self.left.len());
        if frames == 0 {
            return;
        }

        // ⚠ The engine is loaded when the selector moves, not per block: it
        // rebuilds voice state, and doing it every block would be a device that
        // never sounds.
        let wanted = self.params.index_at(crucible::ENGINE);
        if wanted != self.loaded {
            if let Some(kind) = EngineKind::ALL.get(wanted) {
                // ⚠ The engine is a field of the crate's own `Patch`, which is
                // its single source of truth — the same one its preset system
                // and its editor read. Reaching past it would be a second
                // opinion about which engine is loaded.
                self.engine.patch_mut().engine = *kind;
                self.loaded = wanted;
            }
        }
        // ⚠ Glide is the patch's too, so the panel moves what the crate reads.
        #[allow(clippy::cast_possible_truncation)]
        let glide = (self.params.get(crucible::GLIDE) / 1_000.0) as f32;
        self.engine.patch_mut().glide = glide;

        // ⛔ **The notes, in time order, at their own frame.** Rendering the
        // whole block and then applying the notes would put every note at the
        // top of its block — up to three milliseconds early, which on a hi-hat
        // is the difference between a groove and a flam.
        let mut rendered = 0;
        for note in block.notes {
            let at = (note.frame as usize).min(frames);
            if at > rendered {
                let count = at - rendered;
                self.engine
                    .process(&mut self.left[rendered..at], &mut self.right[rendered..at]);
                let _ = count;
                rendered = at;
            }
            match note.message {
                NoteMessage::On { note, velocity } => self.engine.note_on(note, velocity),
                NoteMessage::Off { note } => self.engine.note_off(note),
                NoteMessage::AllOff => self.engine.all_notes_off(),
            }
        }
        if rendered < frames {
            self.engine.process(
                &mut self.left[rendered..frames],
                &mut self.right[rendered..frames],
            );
        }

        self.output
            .set(level::from_db(self.params.get(crucible::OUTPUT)));
        let output = self.output.advance();
        // ▶ **The engine's own stereo pair, kept as a pair.**
        let [out_left, out_right] = &mut block.lanes;
        for index in 0..frames {
            out_left[index] = f64::from(self.left[index]) * output;
            out_right[index] = f64::from(self.right[index]) * output;
        }
        // ⚠ Anything past what the engine rendered is silence rather than
        // whatever the buffer held: a short final block is ordinary.
        for lane in [out_left, out_right] {
            for sample in lane.iter_mut().skip(frames) {
                *sample = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, TimedNote};
    use crate::registry;
    use crate::testing::GATE_RATE;

    /// Render `frames` through `device`, with `notes` in the first block.
    ///
    /// ⚠ Answers the LEFT channel; `play_stereo` answers both.
    fn play(device: &mut dyn StockDevice, notes: &[TimedNote], frames: usize) -> Vec<f64> {
        play_stereo(device, notes, frames).0
    }

    /// The same, keeping both channels.
    fn play_stereo(
        device: &mut dyn StockDevice,
        notes: &[TimedNote],
        frames: usize,
    ) -> (Vec<f64>, Vec<f64>) {
        let block = 256;
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let mut scratch = vec![0.0_f64; block * crate::device::CHANNELS];
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        let mut at = 0;
        let mut first = true;
        while at < frames {
            let take = block.min(frames - at);
            scratch.fill(0.0);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: if first { notes } else { &[] },
                    context,
                };
                device.process(&mut frame);
            }
            left.extend_from_slice(&scratch[..take]);
            right.extend_from_slice(&scratch[block..block + take]);
            at += take;
            first = false;
        }
        (left, right)
    }

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("crucible").expect("in the roster");
        let ids = ["engine", "glide", "output"];
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
    }

    #[test]
    fn the_engine_selector_reaches_every_engine_the_import_has() {
        // ⛔ TASK-192's warning, as a gate: "a panel that only exposes what a
        // wavetable needs makes the other 36 unreachable." The selector's
        // range is the imported crate's own count, so it cannot be short.
        let spec = registry::find("crucible").expect("in the roster");
        let engine = &spec.params[crucible::ENGINE];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reachable = (engine.max - engine.min).round() as usize + 1;
        assert_eq!(
            reachable,
            engine_count(),
            "the panel reaches {reachable} of {} engines",
            engine_count()
        );
        assert_eq!(engine.choices.len(), engine_count());
    }

    #[test]
    fn a_note_makes_a_sound_and_silence_makes_none() {
        // ⛔ **"What calls this?"** at the largest scale in the product: 33k
        // lines of imported DSP that never render a note would be the
        // mechanism-with-no-caller defect at its most expensive.
        let mut device = registry::build("crucible", GATE_RATE, 256).expect("built");

        let quiet = play(device.as_mut(), &[], 4_096);
        assert!(
            quiet.iter().all(|sample| sample.abs() < 1e-9),
            "it made a sound out of nothing"
        );

        let played = play(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::On {
                    note: 60,
                    velocity: 0.8,
                },
            }],
            16_384,
        );
        let peak = played.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(peak > 0.001, "a note rendered silence: {peak}");
        assert!(played.iter().all(|s| s.is_finite()), "it rendered a NaN");
    }

    #[test]
    fn a_note_lands_on_its_own_frame_rather_than_at_the_top_of_the_block() {
        // ⛔ The reason the block is split at each note. A note placed 200
        // frames in must leave the first 200 silent — otherwise every note in
        // the product is up to a block early, which on a hi-hat is a flam.
        let mut device = registry::build("crucible", GATE_RATE, 256).expect("built");
        let played = play(
            device.as_mut(),
            &[TimedNote {
                frame: 200,
                message: NoteMessage::On {
                    note: 64,
                    velocity: 1.0,
                },
            }],
            2_048,
        );
        let before = played[..200].iter().fold(0.0_f64, |a, s| a.max(s.abs()));
        let after = played[256..].iter().fold(0.0_f64, |a, s| a.max(s.abs()));
        assert!(before < 1e-9, "it sounded before its note: {before}");
        assert!(after > 0.001, "it never sounded: {after}");
    }

    #[test]
    fn all_notes_off_stops_the_voices_and_leaves_the_tail_to_decay() {
        // ⚠ The playhead moved and a sounding note has no `off` coming — the
        // stuck note every DAW has shipped at least once.
        //
        // ⛔ **But "everything stops" does not mean "the output is zero", and
        // the first version of this test assumed it did.** The engine's master
        // delay and reverb are downstream of its voices, so what is left after
        // an all-off is a DECAYING TAIL — which is right, and is what a real
        // instrument does when you lift your hands. Demanding silence would
        // have meant flushing a reverb on every seek, which is a click.
        let mut device = registry::build("crucible", GATE_RATE, 256).expect("built");
        let sounding = play(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::On {
                    note: 60,
                    velocity: 1.0,
                },
            }],
            8_192,
        );
        let held = sounding.iter().fold(0.0_f64, |a, s| a.max(s.abs()));

        play(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            }],
            16_384,
        );
        let early = play(device.as_mut(), &[], 8_192);
        let late = play(device.as_mut(), &[], 8_192);
        let early_peak = early.iter().fold(0.0_f64, |a, s| a.max(s.abs()));
        let late_peak = late.iter().fold(0.0_f64, |a, s| a.max(s.abs()));

        // The voices are gone: what remains is far below what was sounding.
        assert!(
            early_peak < held * 0.02,
            "the voices did not stop: {held} became {early_peak}"
        );
        // And it is still falling rather than sustaining.
        assert!(
            late_peak < early_peak,
            "the tail is not decaying: {early_peak} then {late_peak}"
        );
    }

    #[test]
    fn the_engines_stereo_pair_reaches_the_mix_as_a_pair() {
        // ⛔ **The thing summing to mono threw away**, and the reason the
        // stereo graph was worth doing: the engine's delay and reverb are
        // stereo, so the two channels differ. A device that summed them — or
        // that copied one to both — would answer identically here.
        // ⚠ **The init patch is mono-identical**, because its reverb and delay
        // are off — so the first version of this test compared two identical
        // signals and would have passed against a device that summed them.
        // Switching the reverb on is what makes the pair a pair; it has a
        // `width` and that width is the thing being carried.
        let spec = registry::find("crucible").expect("in the roster");
        let mut device = Crucible::new(spec);
        device.prepare(GATE_RATE, 256);
        device.engine.patch_mut().fx.reverb.enabled = true;
        device.engine.patch_mut().fx.reverb.mix = 0.5;
        device.engine.patch_mut().fx.reverb.width = 1.0;
        let (left, right) = play_stereo(
            &mut device,
            &[TimedNote {
                frame: 0,
                message: NoteMessage::On {
                    note: 60,
                    velocity: 1.0,
                },
            }],
            48_000,
        );
        let difference: f64 = left
            .iter()
            .zip(&right)
            .map(|(l, r)| (l - r).abs())
            .sum::<f64>()
            / left.len() as f64;
        assert!(
            difference > 1e-5,
            "the two channels are the same signal: mean difference {difference}"
        );
    }

    #[test]
    fn every_engine_renders_something_and_none_renders_a_nan() {
        // ⛔ Thirteen engines, each asked for a note. An engine that was
        // reachable from the panel and silent — or worse, a NaN — would be
        // found by a producer rather than by a test.
        for index in 0..engine_count() {
            let mut device = registry::build("crucible", GATE_RATE, 256).expect("built");
            device.set_param(crucible::ENGINE, index as f64);
            let played = play(
                device.as_mut(),
                &[TimedNote {
                    frame: 0,
                    message: NoteMessage::On {
                        note: 60,
                        velocity: 1.0,
                    },
                }],
                16_384,
            );
            let name = EngineKind::ALL[index].name();
            assert!(
                played.iter().all(|s| s.is_finite()),
                "{name} rendered a NaN"
            );
            let peak = played.iter().fold(0.0_f64, |a, s| a.max(s.abs()));
            assert!(peak > 0.0001, "{name} rendered silence: {peak}");
            assert!(
                peak <= 4.0,
                "{name} rendered {peak}, which is far over full scale"
            );
        }
    }
}
