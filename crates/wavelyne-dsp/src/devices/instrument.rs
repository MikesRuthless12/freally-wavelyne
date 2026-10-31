//! `Crucible` — the front panel for the modelled synthesis engines.
//!
//! ⛔ **A THIN HOST OVER AN IMPORTED CRATE, AND IT AUTHORS NO DSP.**
//! `docs/product-roadmap.md` TASK-077: *"Wavelyne lifts this crate ONCE and gets
//! every factory instrument in it … there is no Wavelyne instrument-DSP work and
//! there must never be."* Every sound this device makes is `synth`'s (Freally MIDI
//! Master's own, pinned at the workspace's shared tag since TASK-312), so
//! that a preset made in Freally MIDI Master sounds the same here.
//!
//! ## ⚠ Two honest limits, both forced by something outside this file
//!
//! 1. **Thirteen engines, not thirty-seven.** The build spec describes
//!    `Crucible` as the panel for 37 engines over 975 instruments — that is
//!    Freally MIDI Master's Phase 4.8, which has not landed. TASK-077 says what
//!    to do: *"import what exists and do not wait … what must never happen is
//!    Wavelyne authoring the missing ones itself to get ahead."* The panel binds
//!    what the crate has, so re-importing widens it with no change here.
//! 2. ▶ **It renders in STEREO, and it did not until the graph could.** The
//!    engine has always produced a proper stereo pair — its own delay and
//!    reverb are stereo — and the first version of this device summed the two
//!    at half because every node in the render graph had one buffer. That is
//!    fixed: the pair now reaches the mix as a pair, which is most of what
//!    makes these instruments sound like instruments rather than like a mono
//!    recording of one.

use std::sync::Arc;

use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice};
use crate::devices::{sampler, Params, Smoothed};
use crate::envelope::AdsrSettings;
use crate::filter::Band;
use crate::filter::Svf;
use crate::level;
use crate::oversample::Oversampler;
use crate::rng;
use crate::sample::{read_scaled_pair_wrapped, SampleData, SampleRack, Wrap};
use crate::shaper::{Curve, Shaper};

use synth::engine::SynthEngine;
use synth::engine_kind::EngineKind;
use synth::modulation::{ModDest, ModRoute, ModSource};
use synth::patch::Patch;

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
pub struct Crucible {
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
    /// ⛔⛔ **WHICH FACTORY INSTRUMENT THIS DEVICE *IS*, IF IT IS ONE — AS A
    /// WHOLE PATCH.**
    ///
    /// ▶ `Crucible` on its own selects an engine and gets that engine's
    /// **default** kind, so every bowed instrument came out a `Violin`. Pinning
    /// `(Bowed, 2)` fixed that and was still not the instrument: the *Cello* a
    /// producer hears in `Freally MIDI Master` is `PresetId::build()` — the
    /// engine, the kind, the filter, the envelopes, the modulation matrix and
    /// the effect chain together. ⚠ And 51 of the 248 have no kind index at
    /// all: a `SubBass` or a `WarmPad` **is** its patch, so a pin that could
    /// only carry two integers could not represent one.
    ///
    /// ⚠ **Boxed**, because a `Patch` is large and every `Crucible` would
    /// otherwise carry one inline whether or not it is a factory instrument.
    ///
    /// ⚠ **Cleared the moment the Engine control is turned**, because a patch
    /// authored for the bowed engine means nothing inside the wind engine —
    /// turning the selector is a producer saying they want the engine, not the
    /// instrument.
    pinned: Option<Box<Patch>>,
    /// ⛔⛔ **WHAT THE PATCH WAS AUTHORED WITH**, captured when an engine loads.
    ///
    /// ▶ **The macro row is an ADDITION, not a replacement, and the first
    /// version got that wrong.** Writing `enabled = macro > 0` switched OFF the
    /// reverb and delay a patch shipped with — and those are what made the
    /// engine's output stereo, so a device that had always produced a proper
    /// pair started producing two identical channels. ⚠ Caught by
    /// `the_engines_stereo_pair_reaches_the_mix_as_a_pair`, which existed for a
    /// different reason entirely.
    ///
    /// ⚠ So at zero the patch sounds **exactly as it was authored**, and the
    /// knob adds from there.
    authored: Authored,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// ⛔ **A patch's own effect settings**, as it was loaded.
///
/// ⚠ Captured rather than read live, because `apply_macros` writes into the
/// same fields every block — reading them back would be reading its own output
/// and the macro would compound.
#[derive(Clone, Copy, Debug, Default)]
struct Authored {
    /// Whether the patch's reverb was on, and how wet.
    reverb_on: bool,
    reverb_mix: f32,
    /// The same for its delay.
    delay_on: bool,
    delay_mix: f32,
    /// Its master waveshaper.
    drive: f32,
    /// The bowed engine's own vibrato width, in cents.
    vibrato: f32,
    /// A wavetable patch's own LFO 1 → pitch route (the library's
    /// `vibrato()`): whether it was on, and how deep.
    lfo_pitch_on: bool,
    lfo_pitch: f32,
}

/// `Crucible`'s control indices, in panel order.
mod crucible {
    /// Which of the imported engines.
    pub(super) const ENGINE: usize = 0;
    /// Portamento.
    ///
    /// ⚠ **There is no Bend Range control and that is on purpose.** Per-note
    /// bend does reach a device now — `NoteMessage::Bend`, in semitones — but
    /// `Crucible` ignores it: the imported engine has no per-note expression
    /// input (see the expression arm in `process`), so a bend range knob would
    /// turn and do nothing. That is the control-less feature Phase Gate 4
    /// found four of, and it arrives when the engine can be bent.
    pub(super) const GLIDE: usize = 1;
    /// Output.
    pub(super) const OUTPUT: usize = 2;
    /// ⛔ **Where the macro row starts.** See `registry::MACRO_PARAMS`.
    pub(super) const MACRO: usize = 3;
    /// How much room a space is given.
    pub(super) const REVERB: usize = MACRO;
    /// How much of the repeats.
    pub(super) const DELAY: usize = MACRO + 1;
    /// How hard it is pushed.
    pub(super) const DRIVE: usize = MACRO + 2;
    /// How wide the vibrato is.
    pub(super) const PITCH: usize = MACRO + 3;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MACRO + crate::registry::MACRO_COUNT;
}

impl Crucible {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            engine: SynthEngine::new(48_000.0),
            left: Vec::new(),
            right: Vec::new(),
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            loaded: usize::MAX,
            pinned: None,
            authored: Authored::default(),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **One of the factory library's 248, as the patch the import builds
    /// for it.**
    ///
    /// ⚠ The Engine control is set to match the patch's own engine, so the
    /// panel opens showing the engine this instrument belongs to rather than
    /// `Wavetable`.
    pub fn factory(spec: &'static DeviceSpec, patch: Patch) -> Self {
        let mut device = Self::new(spec);
        let at = EngineKind::ALL
            .iter()
            .position(|kind| *kind == patch.engine)
            .unwrap_or(0);
        #[allow(clippy::cast_precision_loss)]
        device.params.set(crucible::ENGINE, at as f64);
        device.pinned = Some(Box::new(patch));
        device
    }
}

impl Crucible {
    /// ⛔⛔ **SELECT THE ENGINE — AND NEVER FROM `process`.**
    ///
    /// ▶ **This used to run on the audio thread**, guarded by `wanted !=
    /// loaded` so it fired only when the selector moved. That guard is real,
    /// and it was still wrong: loading an engine builds a modelled voice, and
    /// building one allocates. A producer changing engine mid-take allocated in
    /// the render callback, and so did the ninth note of a chord — the pool
    /// builds each voice the first time it is claimed.
    ///
    /// ⚠ **`set_param` is the right thread.** Wavelyne applies a device's
    /// parameters while it is building the render graph and publishes the
    /// finished graph to the callback, so allocating here is ordinary work on
    /// an ordinary thread. `graph.rs`'s `rack_device` is the one door.
    ///
    /// ⚠ Called from `prepare` too, because preparing rebuilds the engine from
    /// scratch and would otherwise forget which one was chosen.
    fn load_engine(&mut self) {
        let wanted = self.params.index_at(crucible::ENGINE);
        if wanted == self.loaded {
            return;
        }
        let Some(kind) = EngineKind::ALL.get(wanted) else {
            return;
        };
        // ⛔ **The whole authored patch, while the selector still agrees with
        // it.** That is the difference between `Violin` and `Cello`, and also
        // the difference between a default wavetable and a `SubBass` — the
        // latter has no kind index to set, so nothing short of the patch
        // reproduces it.
        //
        // ⚠ Only while the Engine control still reads the engine this device
        // was pinned to. Turning it is a producer asking for that engine, so the
        // pin is dropped and the engine's own default stands.
        match &self.pinned {
            Some(patch) if patch.engine == *kind => {
                let patch = (**patch).clone();
                self.engine.set_patch(patch);
            }
            Some(_) => {
                self.pinned = None;
                // ⚠ The engine is a field of the crate's own `Patch`, which is
                // its single source of truth — the same one its preset system
                // and its editor read. Reaching past it would be a second
                // opinion about which engine is loaded.
                self.engine.patch_mut().engine = *kind;
            }
            None => self.engine.patch_mut().engine = *kind,
        }
        self.loaded = wanted;
        // ⛔ **Every voice in the pool, now**, rather than one per note in the
        // callback. See `SynthEngine::prime`.
        self.engine.prime();
        // ⛔ **Captured the moment the engine changes**, before any macro has
        // been written into it.
        let patch = &self.engine.patch;
        let lfo_pitch = patch
            .mod_matrix
            .iter()
            .find(|route| route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch);
        self.authored = Authored {
            reverb_on: patch.fx.reverb.enabled,
            reverb_mix: patch.fx.reverb.mix,
            delay_on: patch.fx.delay.enabled,
            delay_mix: patch.fx.delay.mix,
            drive: patch.fx.drive,
            vibrato: patch.model.bowed.vibrato_depth,
            lfo_pitch_on: lfo_pitch.is_some_and(|route| route.enabled),
            lfo_pitch: lfo_pitch.map_or(0.0, |route| route.amount),
        };
    }

    /// ⛔⛔ **The four macros, into the patch.**
    ///
    /// ⚠ **Written every block, and that is deliberate.** A knob moves between
    /// blocks and the patch is the engine's single source of truth; latching
    /// them on change would be a second copy of four numbers that could fall out
    /// of step with the panel. Four float writes is nothing beside a block of
    /// synthesis.
    fn apply_macros(&mut self) {
        let reverb = self.params.get(crucible::REVERB) / 100.0;
        let delay = self.params.get(crucible::DELAY) / 100.0;
        let drive = self.params.get(crucible::DRIVE) / 100.0;
        let pitch = self.params.get(crucible::PITCH) / 100.0;

        let engine = self.engine.patch.engine;
        let authored = self.authored;
        let patch = self.engine.patch_mut();

        // ⛔⛔ **THE ROW ADDS TO THE PATCH; IT DOES NOT REPLACE IT.**
        //
        // ▶ At zero every one of these is exactly what the patch was authored
        // with, so a preset sounds as its author left it until a producer
        // touches the row. ⚠ **The first version wrote the macro straight in**,
        // which switched off the reverb and delay a patch shipped with — and
        // silently made a stereo engine mono, because those stages are what
        // spread it.
        //
        // ⚠ **Enabled if EITHER wants it on**: a patch with reverb keeps it at
        // a macro of zero, and a patch without one gains it the moment the knob
        // moves — otherwise a turned knob would answer with silence, which
        // reads as a broken control rather than a bypassed stage.
        #[allow(clippy::cast_possible_truncation)]
        {
            patch.fx.reverb.enabled = authored.reverb_on || reverb > 0.0;
            patch.fx.reverb.mix = (authored.reverb_mix + reverb as f32).clamp(0.0, 1.0);
            patch.fx.delay.enabled = authored.delay_on || delay > 0.0;
            patch.fx.delay.mix = (authored.delay_mix + delay as f32).clamp(0.0, 1.0);
            patch.fx.drive = (authored.drive + drive as f32).clamp(0.0, 1.0);
        }

        // ⛔⛔ **PITCH MOD IS THE ENGINE'S OWN VIBRATO, NOT AN LFO ON THE
        // OUTPUT.** MIDI Master's shared `synth` (pinned at `shared-v25`),
        // `src/bowed.rs`: *"real vibrato sounds alive and
        // LFO-on-pitch does [not]"* — it is defined in phase rather than in
        // time, which is why the comb tracks it and why it carries its own
        // amplitude modulation.
        //
        // ⚠ **The depth is in CENTS and the dial is a percentage**, so the
        // ceiling is stated here rather than implied: 60 cents is a wide
        // orchestral vibrato and further than any player takes it.
        // ⚠ Added to the width the patch was authored with, for the same
        // reason: a violin that already had vibrato keeps it at zero.
        const MAX_VIBRATO_CENTS: f64 = 60.0;
        #[allow(clippy::cast_possible_truncation)]
        {
            patch.model.bowed.vibrato_depth = authored.vibrato + (pitch * MAX_VIBRATO_CENTS) as f32;
        }

        // ⛔⛔ **THE WAVETABLE PATH GOES THROUGH THE MOD MATRIX**, which is
        // what the owner's design names: *"driving the mod matrix for wavetable
        // sounds."*
        //
        // ▶ **An LFO has no depth of its own here** — `LfoParams` carries a
        // rate, a shape and a retrigger, and nothing else. Its depth IS the
        // route's `amount`, which is the right shape: one LFO can drive the
        // pitch and the cutoff by different amounts, and a depth on the LFO
        // itself could not express that.
        //
        // ⚠ **The route is found and moved — never added here.** ⛔ SD15: it
        // used to be pushed from this function, which runs in `process`: a
        // `Vec` growing on the audio thread the first block after the knob
        // moved. `route_pitch` adds it where the knob moves, off the thread.
        //
        // ⛔⛔ **And it adds to the patch's own route, like the rest of the
        // row** — TASK-361J (owner, 2026-10-30: *"Fix it now"*). Writing
        // `enabled = pitch > 0` switched off the vibrato every wavetable
        // preset built with the library's `vibrato()` ships with, so they
        // played flat here and alive in MIDI Master. At zero the route is
        // exactly as authored.
        if engine == EngineKind::Wavetable {
            const MAX_LFO_DEPTH: f64 = 0.35;
            #[allow(clippy::cast_possible_truncation)]
            let amount = (pitch * MAX_LFO_DEPTH) as f32;
            let own = if authored.lfo_pitch_on {
                authored.lfo_pitch
            } else {
                0.0
            };
            // ⚠ No route is nothing to move: the patch shipped none, and
            // `route_pitch` has not been asked for one, because the knob is at
            // zero.
            if let Some(route) = patch
                .mod_matrix
                .iter_mut()
                .find(|route| route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch)
            {
                route.enabled = authored.lfo_pitch_on || pitch > 0.0;
                route.amount = if pitch > 0.0 {
                    own + amount
                } else {
                    authored.lfo_pitch
                };
            }
        }
    }

    /// ⛔⛔ **THE PITCH MACRO'S ROUTE, MADE WHERE THE KNOB MOVES** — SD15.
    ///
    /// ▶ Called from `set_param` and `prepare`, off the audio thread, so the
    /// one `push` this device ever does is never in the callback. ⚠ Only when
    /// the producer has actually asked for some: a patch nobody has turned the
    /// knob on keeps the matrix it shipped with, rather than gaining a route at
    /// zero that its own editor would then show.
    fn route_pitch(&mut self) {
        let pitch = self.params.get(crucible::PITCH);
        if self.engine.patch.engine != EngineKind::Wavetable || pitch <= 0.0 {
            return;
        }
        let routed = self
            .engine
            .patch
            .mod_matrix
            .iter()
            .any(|route| route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch);
        if !routed {
            self.engine.patch_mut().mod_matrix.push(ModRoute::new(
                ModSource::Lfo1,
                ModDest::OscAPitch,
                0.0,
            ));
        }
        // ⚠ And its depth written now, so the patch agrees with the panel
        // before the first block rather than after it.
        self.apply_macros();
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
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(crucible::OUTPUT)));
        self.load_engine();
        self.route_pitch();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The engine is chosen HERE, off the audio thread.** See
        // `load_engine`; it is a no-op unless the selector actually moved.
        if index == crucible::ENGINE {
            self.load_engine();
        }
        // ⛔ And the Pitch macro's route is made here — see `route_pitch`.
        if matches!(index, crucible::ENGINE | crucible::PITCH) {
            self.route_pitch();
        }
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(crucible::OUTPUT)));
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
        // ⛔ **Emptied, not released.** `reset` is "empty every buffer", and
        // `all_notes_off` is a release — into the engine's own reverb and delay,
        // which it never emptied, so a reset instrument went on sounding the
        // tail of whatever it played before. ⚠ `SynthEngine::reset` rebuilds
        // those two and so allocates: `reset` is called off the audio thread
        // (a preset recall, an audition, a gate between settings), never by the
        // callback.
        self.engine.reset();
        self.left.fill(0.0);
        self.right.fill(0.0);
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames().min(self.left.len());
        if frames == 0 {
            return;
        }

        // ⚠ Glide is the patch's too, so the panel moves what the crate reads.
        #[allow(clippy::cast_possible_truncation)]
        let glide = (self.params.get(crucible::GLIDE) / 1_000.0) as f32;
        self.engine.patch_mut().glide = glide;

        // ⛔⛔ **THE MACRO ROW, INTO THE ENGINE'S OWN PARAMETERS.**
        //
        // ▶ Owner's design: *"driving the mod matrix for wavetable sounds and
        // vibrato_depth for modelled ones — so a violin gets more violin
        // vibrato and a synth gets more LFO."* ⚠ Each knob moves what this
        // engine already has rather than adding a stage after it, which is what
        // makes a violin sound like a violin being played harder rather than
        // like a violin through a pedal.
        self.apply_macros();

        // ⛔ **The notes, in time order, at their own frame.** Rendering the
        // whole block and then applying the notes would put every note at the
        // top of its block — up to three milliseconds early, which on a hi-hat
        // is the difference between a groove and a flam.
        let mut rendered = 0;
        for note in block.notes {
            let at = (note.frame as usize).min(frames);
            if at > rendered {
                self.engine
                    .process(&mut self.left[rendered..at], &mut self.right[rendered..at]);
                rendered = at;
            }
            match note.message {
                NoteMessage::On { note, velocity } => self.engine.note_on(note, velocity),
                NoteMessage::Off { note } => self.engine.note_off(note),
                NoteMessage::AllOff => self.engine.all_notes_off(),
                // ⛔ A piano that rings a released note out is damped by a
                // pedal change, not by a note-off (`NoteMessage::ChangePedal`).
                NoteMessage::ChangePedal => self.engine.change_pedal(),
                // ⛔ **MPE expression is not a note event**, and it is listed rather
                // than `_` — see `NoteMessage::is_expression`.
                // ⚠ **Ignored.** This engine has no per-note expression input; what
                // matters is only that it does not mistake one for a note.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => {}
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
        // ▶ **The engine's own stereo pair, kept as a pair.**
        //
        // ⛔⛔ **SD13: THE OUTPUT GLIDES PER SAMPLE, IN SECONDS.** It was the
        // old per-block smoother — a time constant of four BLOCKS, stepped
        // once a block here and in five other instruments, and stepped once a
        // SAMPLE in the five samplers, where "four blocks" became four samples
        // and a Level drag zippered. A saved Level came back gliding from the
        // default over 40 ms at 480 frames and 4 samples at one, so every
        // instrument's output depended on the host's block size
        // (`tests/instruments_hold_their_shape.rs`). ⚠ And `settle` puts it
        // where its control is after a build, so it does not glide at all.
        let [out_left, out_right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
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

// ─────────────────────────────────────────────────────────────────────────────
// Flint
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The pitch a sample is assumed to have been recorded at.**
///
/// ⚠ Middle C. A sampler has to decide what "unity" means, and there is no
/// answer in the file — a `.wav` carries no root note. Stating it here means one
/// device cannot disagree with another about which key a kit is in.
const UNITY_NOTE: f64 = 60.0;

/// `Flint`'s control indices, in panel order.
mod flint {
    /// Where in the sample it starts.
    pub(super) const START: usize = 0;
    /// Where it ends.
    pub(super) const END: usize = 1;
    /// What it does at the end.
    pub(super) const LOOP_MODE: usize = 2;
    /// Coarse tuning.
    pub(super) const TRANSPOSE: usize = 3;
    /// Fine tuning.
    pub(super) const DETUNE: usize = 4;
    /// Where the filter sits.
    pub(super) const CUTOFF: usize = 5;
    /// How sharp it is.
    pub(super) const RESONANCE: usize = 6;
    /// How fast the level opens.
    pub(super) const ATTACK: usize = 7;
    /// How long it takes to go.
    pub(super) const RELEASE: usize = 8;
    /// How many notes at once.
    pub(super) const VOICES: usize = 9;
    /// Output.
    pub(super) const LEVEL: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **The most voices any sampler here allocates.**
///
/// ⚠ The pool is sized to this at `prepare` and the Voices control chooses how
/// many of them may sound — so moving the control never allocates.
const MAX_SAMPLER_VOICES: usize = 64;

/// `Flint` — one sample, played as an instrument.
pub(crate) struct Flint {
    /// Its controls.
    params: Params,
    /// The sample, or nothing.
    rack: SampleRack,
    /// The voices.
    pool: sampler::Pool,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Flint {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            pool: sampler::Pool::new(MAX_SAMPLER_VOICES, 48_000.0),
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **How this device wants a note struck.**
    fn strike(&self, note: u8, velocity: f32) -> Option<sampler::Strike> {
        let data = self.rack.get(0)?;
        #[allow(clippy::cast_precision_loss)]
        let frames = data.frames() as f64;
        if frames < 2.0 {
            return None;
        }

        let start = frames * (self.params.get(flint::START) / 100.0);
        let end = frames * (self.params.get(flint::END) / 100.0);
        // ⚠ An End dragged below Start is not an error and not swapped — it is
        // clamped to leave at least one frame, so the device sounds a click
        // rather than refusing to play. Swapping would give a producer a
        // playback range they did not set and cannot see is backwards.
        let end = end.max(start + 1.0).min(frames);

        // ⛔ **The rate AND the transposition in one ratio**, so a 44.1 kHz
        // sample in a 48 kHz session plays at pitch and a transposed one is
        // resampled exactly once. See `SampleData::native_ratio`.
        let semitones = f64::from(note) - UNITY_NOTE
            + self.params.get(flint::TRANSPOSE)
            + self.params.get(flint::DETUNE) / 100.0;
        let step = data.native_ratio(self.sample_rate) * (semitones / 12.0).exp2();

        let mode = match self.params.index_at(flint::LOOP_MODE) {
            1 => sampler::LoopMode::Forward,
            2 => sampler::LoopMode::PingPong,
            _ => sampler::LoopMode::OneShot,
        };
        let cutoff = self.params.get(flint::CUTOFF);
        let filter = if cutoff >= 19_900.0 {
            // ⚠ A filter at the top of its range is not applied at all rather
            // than applied and inaudible — one fewer state variable per voice
            // per sample, for a control most producers leave open.
            None
        } else {
            Some(sampler::VoiceFilter {
                kind: sampler::FilterKind::Low,
                hz: cutoff,
                q: resonance_q(self.params.get(flint::RESONANCE)),
                // ⚠ `Flint` has no filter-envelope control, so its cutoff is
                // fixed for the life of the note. `Armory` is where the amount
                // is a knob.
                env_octaves: 0.0,
            })
        };

        Some(sampler::Strike {
            data: Arc::clone(data),
            slot: 0,
            note,
            velocity: f64::from(velocity),
            // ⚠ One zone, so the whole layer.
            gain: 1.0,
            step,
            // ⚠ `Flint` is a melodic sampler: a pitch envelope belongs to a
            // drum, and `Hammer` is where it is.
            pitch_env_semitones: 0.0,
            pitch_env_s: 0.0,
            start,
            loop_from: start,
            loop_to: end,
            mode,
            envelope: AdsrSettings {
                attack_s: self.params.get(flint::ATTACK) / 1_000.0,
                // ⚠ A sampler sustains at full: the sample's own shape is the
                // decay, and an envelope that ducked under it would fight the
                // recording.
                decay_s: 0.0,
                sustain: 1.0,
                release_s: self.params.get(flint::RELEASE) / 1_000.0,
            },
            filter,
            choke: 0,
            // ⚠ A melodic sampler holds until its note-off.
            hold_s: None,
        })
    }
}

/// ⛔ **A resonance percentage as a filter Q.**
///
/// ⚠ One conversion, shared by every sampler here, so two devices cannot
/// disagree about what "50 %" sounds like. Butterworth at zero, and up to a
/// sharp but stable peak at full.
fn resonance_q(percent: f64) -> f64 {
    let travel = (percent / 100.0).clamp(0.0, 1.0);
    core::f64::consts::FRAC_1_SQRT_2 + travel * 7.0
}

impl StockDevice for Flint {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.pool.prepare(MAX_SAMPLER_VOICES, sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(flint::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(flint::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        // ⛔ **The arena that goes away is dropped HERE, off the audio thread.**
        // See `StockDevice::load_sample`.
        let _replaced = self.rack.set(slot, sample);
        // ⚠ Voices reading the old arena keep an `Arc` to it, so nothing is
        // freed underneath a sounding note — but they are silenced anyway,
        // because a sample swapped mid-note is a sound the producer did not ask
        // to keep hearing.
        self.pool.reset();
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.pool.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        self.output
            .set(level::from_db(self.params.get(flint::LEVEL)));
        // ⛔ **The Voices control moves the LIMIT, never the allocation.** The
        // pool was sized at `prepare`; turning this knob must not allocate.
        self.pool
            .set_limit(self.params.index_at(flint::VOICES).max(1));

        let mut next = 0;
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            // ⛔ **Notes at their own frame.** Applying them at the top of the
            // block would put every hit up to three milliseconds early, which
            // on a hi-hat is a flam.
            while next < block.notes.len() && block.notes[next].frame as usize <= frame {
                match block.notes[next].message {
                    NoteMessage::On { note, velocity } => {
                        if let Some(strike) = self.strike(note, velocity) {
                            self.pool.note_on(&strike);
                        }
                    }
                    NoteMessage::Off { note } => self.pool.note_off(note),
                    NoteMessage::AllOff => self.pool.all_off(),
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
                next += 1;
            }
            let (left, right) = self.pool.render();
            let gain = self.output.advance();
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Hammer
// ─────────────────────────────────────────────────────────────────────────────

/// `Hammer`'s control indices, in panel order.
mod hammer {
    /// Where in the sample it starts.
    pub(super) const START: usize = 0;
    /// Coarse tuning.
    pub(super) const PITCH: usize = 1;
    /// How far the pitch envelope moves it.
    pub(super) const PITCH_ENV: usize = 2;
    /// How long that move takes.
    pub(super) const PITCH_TIME: usize = 3;
    /// Which filter.
    pub(super) const FILTER_TYPE: usize = 4;
    /// Where it sits.
    pub(super) const CUTOFF: usize = 5;
    /// How sharp.
    pub(super) const RESONANCE: usize = 6;
    /// How hard it is driven.
    pub(super) const DRIVE: usize = 7;
    /// How fast it opens.
    pub(super) const ATTACK: usize = 8;
    /// How long it stays open.
    pub(super) const HOLD: usize = 9;
    /// How long it takes to go.
    pub(super) const DECAY: usize = 10;
    /// Where it sits in the image.
    pub(super) const PAN: usize = 11;
    /// Output.
    pub(super) const LEVEL: usize = 12;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How far `Hammer` oversamples its drive.**
///
/// ▶ § 2's figure is *"at full drive, intermodulation products folding back
/// below 20 kHz sit 80 dB down"*, and a static waveshaper at the session rate
/// cannot reach that — the harmonics it creates are above Nyquist by
/// construction. Four times, with the crate's own polyphase half-bands.
const HAMMER_OVERSAMPLE: usize = 4;

/// `Hammer` — one pad, one voice, hit hard.
pub(crate) struct Hammer {
    /// Its controls.
    params: Params,
    /// The sample, or nothing.
    rack: SampleRack,
    /// ⚠ One voice, per § 2 — but the pool is two, so a retrigger can fade the
    /// previous hit out under the new one rather than cutting it.
    pool: sampler::Pool,
    /// The drive stage.
    shaper: Shaper,
    /// What it runs inside.
    oversampler: Oversampler,
    /// One block of scratch for the drive, sized at `prepare`.
    scratch: Vec<f64>,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Hammer {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            // ⛔ **Two voices for a one-voice device**, so § 2's *"retrigger
            // click at or below −72 dBFS against the running tail"* is
            // reachable: the previous hit fades under the new one.
            pool: sampler::Pool::new(2, 48_000.0),
            shaper: Shaper::new(Curve::Tanh),
            oversampler: Oversampler::new(HAMMER_OVERSAMPLE, 1),
            scratch: Vec::new(),
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Hammer {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.pool.prepare(2, sample_rate);
        self.oversampler = Oversampler::new(HAMMER_OVERSAMPLE, max_block.max(1));
        self.scratch = vec![0.0; max_block.max(1)];
        self.shaper.reset();
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(hammer::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(hammer::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        self.pool.reset();
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ **The oversampler's, and only when the drive is up.** Its half-band
        // filters are linear phase and cost real samples; declaring them when
        // the stage is bypassed would pull the track early for nothing.
        if self.params.get(hammer::DRIVE) <= 0.0 {
            return 0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = self.oversampler.latency_samples().round() as u32;
        frames
    }

    fn reset(&mut self) {
        self.pool.reset();
        self.oversampler.reset();
        self.shaper.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 || self.scratch.len() < frames {
            return;
        }
        self.output
            .set(level::from_db(self.params.get(hammer::LEVEL)));

        let drive = level::from_db(self.params.get(hammer::DRIVE));
        let driven = self.params.get(hammer::DRIVE) > 0.0;
        let (pan_left, pan_right) = level::balance_gains(self.params.get(hammer::PAN) / 100.0);

        // ⛔ **Mono to the drive, then panned.** A drum sampler's pad is one
        // sound; driving the two channels independently would make the
        // distortion wander across the image as the level moved.
        let mut next = 0;
        for frame in 0..frames {
            while next < block.notes.len() && block.notes[next].frame as usize <= frame {
                match block.notes[next].message {
                    NoteMessage::On { note, velocity } => {
                        if let Some(data) = self.rack.get(0) {
                            #[allow(clippy::cast_precision_loss)]
                            let length = data.frames() as f64;
                            let start = length * (self.params.get(hammer::START) / 100.0);
                            // ⚠ **The pitch follows the note as well as the
                            // control**, so a drum pad played up the keyboard is
                            // tuned — which is what a producer expects from a
                            // one-shot on a MIDI track.
                            let semitones =
                                f64::from(note) - UNITY_NOTE + self.params.get(hammer::PITCH);
                            let step =
                                data.native_ratio(self.sample_rate) * (semitones / 12.0).exp2();
                            let cutoff = self.params.get(hammer::CUTOFF);
                            let q = resonance_q(self.params.get(hammer::RESONANCE));
                            let kind = match self.params.index_at(hammer::FILTER_TYPE) {
                                0 | 3 => sampler::FilterKind::High,
                                2 => sampler::FilterKind::Band,
                                _ => sampler::FilterKind::Low,
                            };
                            let strike = sampler::Strike {
                                data: Arc::clone(data),
                                slot: 0,
                                note,
                                velocity: f64::from(velocity),
                                // ⚠ One zone, so the whole layer.
                                gain: 1.0,
                                step,
                                // ⛔ **The pitch envelope — what makes a kick a
                                // kick.** The head starts this many semitones
                                // above the tuned rate and settles to it.
                                pitch_env_semitones: self.params.get(hammer::PITCH_ENV),
                                pitch_env_s: self.params.get(hammer::PITCH_TIME) / 1_000.0,
                                start,
                                loop_from: 0.0,
                                loop_to: 0.0,
                                mode: sampler::LoopMode::OneShot,
                                envelope: AdsrSettings {
                                    attack_s: self.params.get(hammer::ATTACK) / 1_000.0,
                                    // ⛔ **Attack, HOLD, decay.** The plateau is
                                    // the scheduled release above; the sustain
                                    // is full so the hold is actually flat, and
                                    // `Decay` is what takes it down afterwards.
                                    decay_s: 0.0,
                                    sustain: 1.0,
                                    release_s: self.params.get(hammer::DECAY) / 1_000.0,
                                },
                                // ⛔⛔ **CRD8: THE HOLD IS THE VOICE'S, AND IT
                                // STARTS WHEN THE ATTACK ENDS.** It used to be
                                // counted here from the strike and released
                                // BEFORE the voice rendered — at Hold zero the
                                // release ran from a closed envelope and the
                                // drum was silent, and a short hold cut a slow
                                // attack off halfway up. See `Voice::hold`.
                                hold_s: Some(self.params.get(hammer::HOLD) / 1_000.0),
                                filter: if cutoff >= 19_900.0
                                    && self.params.index_at(hammer::FILTER_TYPE) == 1
                                {
                                    None
                                } else {
                                    Some(sampler::VoiceFilter {
                                        kind,
                                        hz: cutoff,
                                        q,
                                        // ⚠ `Hammer`'s filter is fixed for the
                                        // life of a hit; `Armory` is where the
                                        // envelope amount is a knob.
                                        env_octaves: 0.0,
                                    })
                                },
                                choke: 0,
                            };
                            // ⛔⛔ **CRD18: ONE PAD, ONE VOICE — A RETRIGGER
                            // REPLACES THE HIT.** The second hit used to take
                            // the pool's other voice while the first went on
                            // sustaining under it, its release never scheduled
                            // because the one hold counter had been handed to
                            // the new note: two hits of a sustained sample
                            // summed 6 dB up for as long as it lasted. Every
                            // hit still sounding now fades out under the new
                            // one, over the pool's steal fade.
                            self.pool.fade_all();
                            // ⛔ **Held, then released** — a drum does not stop
                            // when the key does, so the voice releases itself
                            // after its hold rather than waiting for a note-off
                            // that a drum machine never sends.
                            self.pool.note_on(&strike);
                        }
                    }
                    NoteMessage::Off { .. } => {}
                    // ⛔ **Released, not reset.** An all-off is a transport
                    // stop; `reset` killed every voice in one sample, a click
                    // at full level on every stop and every locate.
                    NoteMessage::AllOff => self.pool.all_off(),
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
                next += 1;
            }
            let (left, right) = self.pool.render();
            self.scratch[frame] = (left + right) * 0.5 * drive;
        }

        if driven {
            let shaper = &mut self.shaper;
            // ⚠ The antiderivative shaper is what keeps the alias floor down;
            // oversampling alone buys about forty decibels and not ninety.
            // ⚠ The kernel is handed the whole OVERSAMPLED block in place, not
            // one sample — see `Oversampler::run`.
            let _ = self.oversampler.run(&mut self.scratch[..frames], |up| {
                for sample in up.iter_mut() {
                    *sample = shaper.process(*sample);
                }
            });
        }

        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            let gain = self.output.advance();
            out_left[frame] = self.scratch[frame] * pan_left * gain;
            out_right[frame] = self.scratch[frame] * pan_right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Bench
// ─────────────────────────────────────────────────────────────────────────────

/// `Bench`'s control indices, in panel order.
mod bench {
    /// Which note pad 1 answers to.
    pub(super) const ROOT: usize = 0;
    /// How long a choke takes.
    pub(super) const CHOKE_FADE: usize = 1;
    /// The rack's own output.
    pub(super) const LEVEL: usize = 2;
    /// Where the per-pad levels start.
    pub(super) const PAD_LEVEL: usize = 3;
    /// Where the per-pad choke groups start.
    pub(super) const PAD_CHOKE: usize = PAD_LEVEL + super::PADS;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = PAD_CHOKE + super::PADS;
}

/// ⛔ **How many pads `Bench` has** — § 2's *"Pad Grid 4x4"*.
pub(crate) const PADS: usize = 16;

/// ⛔ **How many voices each pad may hold at once.**
///
/// ⚠ Eight, so a pool of 128 covers every pad at once. § 2's figure is *"16 pads
/// at 8 voices each hold under 35 % of one core"*, and a shared pool of that
/// size is what lets a busy hat pad borrow from a silent tom rather than
/// stealing from itself.
const VOICES_PER_PAD: usize = 8;

/// `Bench` — sixteen pads, one chain each.
pub(crate) struct Bench {
    /// Its controls.
    params: Params,
    /// The sixteen samples.
    rack: SampleRack,
    /// The voices, shared across the pads.
    pool: sampler::Pool,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Bench {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            pool: sampler::Pool::new(PADS * VOICES_PER_PAD, 48_000.0),
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **Which pad a note lands on**, or `None` for a note outside the grid.
    ///
    /// ⚠ **Chromatic upward from the root**, which is how every drum rack maps
    /// and what a producer's existing MIDI expects: pad 1 at the root, pad 16
    /// fifteen semitones above it.
    fn pad_for(&self, note: u8) -> Option<usize> {
        let root = self.params.index_at(bench::ROOT);
        let index = usize::from(note).checked_sub(root)?;
        (index < PADS).then_some(index)
    }
}

impl StockDevice for Bench {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.pool.prepare(PADS * VOICES_PER_PAD, sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(bench::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(bench::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        // ⚠ **Only the voices playing THAT pad**, not the whole rack: swapping a
        // hi-hat must not cut the kick that is still ringing.
        self.pool.release_slot(slot);
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.pool.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        self.output
            .set(level::from_db(self.params.get(bench::LEVEL)));
        // ⛔ **The choke fade is the pool's**, so a pad's choke and a stolen
        // voice get out of the way the same way — § 2's *"5.0 ms ±0.2 ms with no
        // step above −60 dBFS"* is one behaviour, not two.
        self.pool
            .set_fade(self.params.get(bench::CHOKE_FADE) / 1_000.0);

        let mut next = 0;
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            while next < block.notes.len() && block.notes[next].frame as usize <= frame {
                match block.notes[next].message {
                    NoteMessage::On { note, velocity } => {
                        if let Some(pad) = self.pad_for(note) {
                            if let Some(data) = self.rack.get(pad) {
                                let gain = level::from_db(self.params.get(bench::PAD_LEVEL + pad));
                                // ⛔ **The group, as an integer tag read at
                                // note-on** — § 2. Zero is "no group", so a kit
                                // with nothing set chokes nothing.
                                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                                let choke = self.params.index_at(bench::PAD_CHOKE + pad) as u8;
                                let strike = sampler::Strike {
                                    data: Arc::clone(data),
                                    slot: pad,
                                    note,
                                    // ⚠ The pad's level rides in the velocity
                                    // rather than being a second gain stage, so
                                    // one multiply per sample covers both.
                                    velocity: f64::from(velocity) * gain,
                                    // ⚠ One pad, one layer.
                                    gain: 1.0,
                                    step: data.native_ratio(self.sample_rate),
                                    pitch_env_semitones: 0.0,
                                    pitch_env_s: 0.0,
                                    start: 0.0,
                                    loop_from: 0.0,
                                    loop_to: 0.0,
                                    mode: sampler::LoopMode::OneShot,
                                    envelope: AdsrSettings {
                                        attack_s: 0.0,
                                        decay_s: 0.0,
                                        sustain: 1.0,
                                        // ⚠ A pad rings out on its own; the
                                        // sample's end is its length.
                                        release_s: 0.010,
                                    },
                                    filter: None,
                                    choke,
                                    // ⚠ A pad rings to the end of its sample.
                                    hold_s: None,
                                };
                                self.pool.note_on(&strike);
                            }
                        }
                    }
                    // ⚠ **A pad ignores its note-off.** A drum does not stop
                    // when the key comes up, and a rack that honoured the off
                    // would cut every sample short on a staccato part.
                    NoteMessage::Off { .. } => {}
                    // ⛔ **Released, not reset** — see `Hammer`'s all-off.
                    NoteMessage::AllOff => self.pool.all_off(),
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
                next += 1;
            }
            let (left, right) = self.pool.render();
            let gain = self.output.advance();
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Filings
// ─────────────────────────────────────────────────────────────────────────────

/// `Filings`'s control indices, in panel order.
mod filings {
    /// Where in the source the cloud sits.
    pub(super) const POSITION: usize = 0;
    /// How far grains scatter around it.
    pub(super) const SPRAY: usize = 1;
    /// How long one grain is.
    pub(super) const SIZE: usize = 2;
    /// How many start per second.
    pub(super) const DENSITY: usize = 3;
    /// Transposition.
    pub(super) const PITCH: usize = 4;
    /// How far grains scatter in pitch.
    pub(super) const PITCH_SPRAY: usize = 5;
    /// How far they scatter across the image.
    pub(super) const PAN_SPRAY: usize = 6;
    /// Which envelope each grain wears.
    pub(super) const WINDOW: usize = 7;
    /// The cloud's own filter.
    pub(super) const CUTOFF: usize = 8;
    /// Whether the position advances.
    pub(super) const FREEZE: usize = 9;
    /// This device's own seed.
    pub(super) const SEED: usize = 10;
    /// Output.
    pub(super) const LEVEL: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How many grains may sound at once** — § 2's *"sixty-four grains drawn
/// from a preallocated pool"*.
const MAX_GRAINS: usize = 64;

/// One grain in flight.
#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    /// Where its head is, in source frames.
    position: f64,
    /// Source frames per output frame.
    step: f64,
    /// How far through its own life it is, in frames.
    age: f64,
    /// How long it lives, in frames.
    life: f64,
    /// Its place in the image.
    pan_left: f64,
    pan_right: f64,
    /// Whether it is sounding.
    active: bool,
}

/// `Filings` — a cloud of grains from one clip.
pub(crate) struct Filings {
    /// Its controls.
    params: Params,
    /// The source, or nothing.
    rack: SampleRack,
    /// The grains. ⛔ Sized once, never grown.
    grains: [Grain; MAX_GRAINS],
    /// Frames until the next grain starts.
    until_next: f64,
    /// Where the cloud is reading, in source frames.
    head: f64,
    /// ⛔ The seeded stream. Every scatter is drawn from it.
    ///
    /// ▶ § 2: *"same seed renders bit-identical audio across runs and
    /// machines."* ⚠ A stream is only reproducible from a known starting point,
    /// so `reset` re-seeds rather than carrying on — otherwise a second render
    /// of the same bar would draw different numbers.
    dice: rng::Stream,
    /// ⛔⛔ **WHICH SEED `dice` WAS DRAWN FROM — SD17.**
    ///
    /// ▶ **It used to be re-seeded at the top of EVERY BLOCK**, so every
    /// block's first draw was the same number. At 40 grains a second there is
    /// at most one grain a 480-frame block, so every grain drew the same
    /// scatter: Spray, Pitch Spray and Pan Spray moved the whole cloud by one
    /// fixed amount and scattered nothing. ⚠ Now it is re-seeded only when the
    /// seed changes, or on `reset` — which is what reproducibility needs.
    seeded: Option<u64>,
    /// The cloud's low-pass, one per channel.
    filter: [Svf; 2],
    /// Whether the filter does anything.
    filtered: bool,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Filings {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            grains: [Grain::default(); MAX_GRAINS],
            until_next: 0.0,
            head: 0.0,
            dice: rng::stream(0, "grain"),
            seeded: None,
            filter: [
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
            ],
            filtered: false,
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **One grain's envelope at `travel`**, `0.0 ..= 1.0`.
    ///
    /// ▶ § 2's figure is *"grain envelopes sum to unity within 0.2 dB at
    /// densities at or above 40 grains per second"*, and the shape is what makes
    /// that true: a Hann window overlapping itself at even spacing sums flat,
    /// which a rectangular one does not.
    fn window(shape: usize, travel: f64) -> f64 {
        let t = travel.clamp(0.0, 1.0);
        match shape {
            // A triangle. ⚠ Sums flat at 2× overlap and is cheaper than a Hann;
            // its corners are audible on a long grain, which is why it is not
            // the default.
            1 => 1.0 - (2.0 * t - 1.0).abs(),
            // Tukey — flat in the middle with cosine shoulders, so a grain keeps
            // more of the source's own body.
            2 => {
                const SHOULDER: f64 = 0.25;
                if t < SHOULDER {
                    0.5 * (1.0 - (core::f64::consts::PI * t / SHOULDER).cos())
                } else if t > 1.0 - SHOULDER {
                    0.5 * (1.0 - (core::f64::consts::PI * (1.0 - t) / SHOULDER).cos())
                } else {
                    1.0
                }
            }
            // Hann.
            _ => 0.5 * (1.0 - (core::f64::consts::TAU * t).cos()),
        }
    }

    /// ⛔⛔ **THE MEAN OF `window(shape, …)` over its own life.**
    ///
    /// ▶ **This is what makes the cloud's level independent of `Density`.**
    /// Overlap-adding a window of mean *m* at an overlap of *n* sums to *m·n*,
    /// so a producer who took 40 grains a second to 200 would otherwise gain
    /// 14 dB — the granular engine that gets louder as you thicken it, which
    /// every producer has fought at least once.
    ///
    /// ⚠ **And it makes the three shapes the same loudness**, which is the
    /// point of a shape control: `Window Shape` should change the *texture*,
    /// not the gain. A Tukey passes more of the source than a Hann does, and
    /// without this it would simply be the loud setting.
    const fn window_mean(shape: usize) -> f64 {
        match shape {
            // A triangle: half, like the Hann.
            1 => 0.5,
            // Tukey — the flat half, plus two quarter-length cosine shoulders
            // averaging a half each.
            2 => 0.75,
            // Hann.
            _ => 0.5,
        }
    }

    /// ⛔ **Start a grain**, if there is a free one.
    ///
    /// ⚠ **A cloud that is full simply does not start another.** Stealing would
    /// cut a grain mid-envelope, which is a click — and at 200 grains a second
    /// nobody can hear the one that did not begin.
    fn sow(&mut self) {
        let Some(data) = self.rack.get(0) else {
            return;
        };
        #[allow(clippy::cast_precision_loss)]
        let length = data.frames() as f64;
        if length < 2.0 {
            return;
        }
        let Some(slot) = self.grains.iter().position(|grain| !grain.active) else {
            return;
        };

        // ⛔ **In the SOURCE's frames** — CRD18. The head and every grain's
        // position are source frames; scaling the spray by the session's rate
        // made it reach 8.8 % too far on a 44.1 kHz clip and twice as far on a
        // 24 kHz one. See `Armory::strike` for the same slip.
        let spray = self.params.get(filings::SPRAY) * data.source_rate() / 1_000.0;
        let size = self.params.get(filings::SIZE) * self.sample_rate / 1_000.0;
        let semitones = self.params.get(filings::PITCH);
        let cents = self.params.get(filings::PITCH_SPRAY);
        let pan_spray = self.params.get(filings::PAN_SPRAY) / 100.0;

        // ⛔ **Every scatter comes from the ONE seeded stream**, in a fixed
        // order, so the same seed draws the same cloud on every machine.
        let where_spray = self.dice.bipolar() * spray;
        let pitch_spray = self.dice.bipolar() * cents;
        let pan = self.dice.bipolar() * pan_spray;

        let start = (self.head + where_spray).rem_euclid(length);
        let step =
            data.native_ratio(self.sample_rate) * ((semitones + pitch_spray / 100.0) / 12.0).exp2();
        let (pan_left, pan_right) = level::pan_gains(pan);

        self.grains[slot] = Grain {
            position: start,
            step,
            age: 0.0,
            life: size.max(2.0),
            pan_left,
            pan_right,
            active: true,
        };
    }
}

impl StockDevice for Filings {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.grains = [Grain::default(); MAX_GRAINS];
        self.until_next = 0.0;
        self.head = 0.0;
        self.seeded = None;
        self.filter[0].set(Band::low_pass(20_000.0, 0.707), sample_rate);
        self.filter[1].set(Band::low_pass(20_000.0, 0.707), sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(filings::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(filings::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        self.grains = [Grain::default(); MAX_GRAINS];
        self.head = 0.0;
        self.seeded = None;
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.grains = [Grain::default(); MAX_GRAINS];
        self.until_next = 0.0;
        self.head = 0.0;
        // ⚠ Re-seeded on the next block, so a rewound bar draws the same cloud.
        self.seeded = None;
        self.filter[0].reset();
        self.filter[1].reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        // ⛔ **Seeded from the project and this device's own number.** One
        // re-rolls every seeded device together, the other re-rolls just this
        // cloud — see `ProjectSettings::seed`. ⛔ SD17: only when that seed
        // CHANGES — see `Filings::seeded`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let own = self.params.get(filings::SEED) as u64;
        let seed = block.context.seed ^ own;
        if self.seeded != Some(seed) {
            self.dice = rng::stream(seed, "grain");
            self.seeded = Some(seed);
        }

        self.output
            .set(level::from_db(self.params.get(filings::LEVEL)));

        let cutoff = self.params.get(filings::CUTOFF);
        self.filtered = cutoff < 19_900.0;
        if self.filtered {
            let band = Band::low_pass(cutoff, core::f64::consts::FRAC_1_SQRT_2);
            self.filter[0].set(band, self.sample_rate);
            self.filter[1].set(band, self.sample_rate);
        }

        let density = self.params.get(filings::DENSITY).max(1.0);
        let per_grain = self.sample_rate / density;
        let shape = self.params.index_at(filings::WINDOW);
        let frozen = self.params.on(filings::FREEZE);

        // ⛔⛔ **§ 2's *"grain envelopes sum to UNITY"*, and unity is the hard
        // half of that sentence.**
        //
        // ▶ Overlap-adding a window of mean *m* at an overlap of *n* sums to
        // *m·n*, so an un-normalised cloud is `Density × Grain Size` loud. This
        // divides that back out, and the cloud holds its level as a producer
        // thickens it.
        //
        // ⚠ **Never a boost.** Below an overlap of `1/m` the grains genuinely
        // do not touch, and the sum dips to silence between them — that gappy
        // sound *is* what a sparse cloud is, and multiplying it up would only
        // make the gaps louder on either side. So the normaliser stops at 1.0.
        let grain_frames = (self.params.get(filings::SIZE) * self.sample_rate / 1_000.0).max(2.0);
        let overlap = grain_frames / per_grain;
        let normalise = (1.0 / (Self::window_mean(shape) * overlap)).min(1.0);

        // ⚠ Where the cloud reads from, as a fraction of the source. ⛔ Frozen
        // means the head does NOT advance — which is what makes a grain cloud a
        // texture rather than a slow playback.
        let position = self.params.get(filings::POSITION) / 100.0;
        let length = self.rack.get(0).map_or(0.0, |data| {
            #[allow(clippy::cast_precision_loss)]
            let frames = data.frames() as f64;
            frames
        });
        if !frozen {
            self.head = length * position;
        } else if length > 0.0 {
            self.head = self.head.rem_euclid(length);
        }

        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            // ⛔ **Grains are sown on a clock, not per block**, so the density a
            // producer dials is the density they get at every block size.
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.until_next += per_grain;
                self.sow();
            }

            let mut left = 0.0;
            let mut right = 0.0;
            let data = self.rack.get(0);
            for grain in &mut self.grains {
                if !grain.active {
                    continue;
                }
                let Some(data) = data else {
                    grain.active = false;
                    continue;
                };
                let envelope = Self::window(shape, grain.age / grain.life);
                let ratio = grain.step.abs().max(1e-9);
                // ⛔⛔ **THE READ WRAPS INSIDE THE SOURCE.**
                //
                // ▶ A grain is sown anywhere `Spray` reaches, and a long one
                // sown near the end runs off it long before its envelope is
                // finished. Reading past the end answers silence, so the grain
                // **cuts out at full envelope** — a click, and a cloud that
                // quietly loses most of its level: at 200 grains a second of
                // 500 ms with the default spray, measured 23 dB down.
                //
                // ⚠ Wrapping is what a looping sampler does at its loop point,
                // and it is what makes a texture hold up when a producer sprays
                // across the whole clip rather than a safe middle.
                let read = grain.position.rem_euclid(length);
                // ⚠ Both lanes in one read: the kernel's weights are the same
                // for both, and solving them twice was half the grain's cost.
                // ⛔ **And the kernel's taps wrap too** — the source is a
                // circle, so a read near either end takes its neighbours from
                // the other end rather than from silence (CRD20's loop dip).
                #[allow(clippy::cast_possible_truncation)]
                let circle = Wrap::Forward {
                    from: 0,
                    to: length as i64,
                    lapped: true,
                };
                let (sample_l, sample_r) =
                    read_scaled_pair_wrapped(data.lane(0), data.lane(1), read, ratio, circle);
                left += sample_l * envelope * grain.pan_left;
                right += sample_r * envelope * grain.pan_right;

                grain.position += grain.step;
                grain.age += 1.0;
                if grain.age >= grain.life {
                    grain.active = false;
                }
            }

            if self.filtered {
                left = self.filter[0].process(left);
                right = self.filter[1].process(right);
            }
            let gain = self.output.advance() * normalise;
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Armory
// ─────────────────────────────────────────────────────────────────────────────

/// `Armory`'s control indices, in panel order.
mod armory {
    /// How the zones are laid out.
    pub(super) const ZONE_MAP: usize = 0;
    /// The lowest key the map covers.
    pub(super) const KEY_LOW: usize = 1;
    /// The highest.
    pub(super) const KEY_HIGH: usize = 2;
    /// The softest velocity it covers.
    pub(super) const VEL_LOW: usize = 3;
    /// The hardest.
    pub(super) const VEL_HIGH: usize = 4;
    /// How many alternates each zone cycles through.
    pub(super) const ROUND_ROBIN: usize = 5;
    /// How wide the overlap between neighbouring zones is.
    pub(super) const XFADE: usize = 6;
    /// Where in the sample a note begins.
    pub(super) const START: usize = 7;
    /// How much harder playing moves that start.
    pub(super) const START_MOD: usize = 8;
    /// The filter.
    pub(super) const CUTOFF: usize = 9;
    /// Its resonance.
    pub(super) const RESONANCE: usize = 10;
    /// How far the envelope opens it.
    pub(super) const FILTER_ENV: usize = 11;
    /// The amplitude envelope.
    pub(super) const ATTACK: usize = 12;
    pub(super) const DECAY: usize = 13;
    pub(super) const SUSTAIN: usize = 14;
    pub(super) const RELEASE: usize = 15;
    /// How far above pitch a note starts.
    pub(super) const PITCH_ENV: usize = 16;
    /// How many notes may sound at once.
    pub(super) const VOICES: usize = 17;
    /// Output.
    pub(super) const LEVEL: usize = 18;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How many zones `Armory` has.** ⚠ Eight, in every layout — what changes
/// is whether they are eight key bands, eight velocity layers, or four by two.
const ARMORY_ZONES: usize = 8;

/// ⛔ **How many alternates each zone holds.** § 2's *"Round Robin 1-8"* is the
/// count a producer dials; this is the number of slots that have to exist for
/// the maximum to mean anything.
const ARMORY_ROUND_ROBINS: usize = 8;

/// ⛔ **How wide the key-by-velocity table is**, in each axis.
///
/// ▶ § 2: *"a flat 128x128 key-by-velocity table indexes zone slots, so note
/// dispatch is branch-free and O(1)"*. ⚠ The alternative — walking a zone list
/// per note asking each one whether it contains the note — is O(zones) with a
/// branch per zone, on the audio thread, at exactly the moment a producer is
/// playing a chord.
const ARMORY_AXIS: usize = 128;

/// ⛔ **What the table holds at one key and velocity.**
///
/// ⚠ **Two zones, not one.** § 2 asks for a crossfade, and a crossfade means
/// the note sounds *both* neighbours. When there is no overlap `b == a` and
/// `mix` is zero, so the same lookup covers both cases with no branch.
#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    /// The zone the note mostly belongs to.
    a: u8,
    /// Its neighbour across the crossfade, or `a` again.
    b: u8,
    /// ⛔ **How loud `b` is**, `0.0 ..= 1.0`. `a`'s gain is `√(1 − mix²)`.
    ///
    /// ▶ **Equal POWER, not equal amplitude.** Two zones of a multisample are
    /// different recordings, so they are uncorrelated and their *powers* add.
    /// A linear crossfade between uncorrelated sources dips 3 dB in the middle,
    /// which is the hole every naïve sampler crossfade has.
    mix: f32,
}

/// `Armory` — a multisample instrument with key and velocity zones.
pub(crate) struct Armory {
    /// Its controls.
    params: Params,
    /// The zone slots — eight zones of eight alternates.
    rack: SampleRack,
    /// The voices.
    pool: sampler::Pool,
    /// ⛔ The flat map, `[key][velocity]`, rebuilt when the layout moves.
    map: Box<[Cell]>,
    /// ⛔ Where each zone's round robin has got to.
    cursor: [u8; ARMORY_ZONES],
    /// How many key bands and velocity layers the current layout has.
    bands: (usize, usize),
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Armory {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut made = Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            pool: sampler::Pool::new(MAX_SAMPLER_VOICES, 48_000.0),
            // ⛔ **Allocated once, here, and never again.** `process` only ever
            // indexes it — § 2's *"zero allocation across 10,000 blocks with 64
            // voices sounding"*.
            map: vec![Cell::default(); ARMORY_AXIS * ARMORY_AXIS].into_boxed_slice(),
            cursor: [0; ARMORY_ZONES],
            bands: (ARMORY_ZONES, 1),
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        };
        made.rebuild_map();
        made
    }

    /// ⛔ **How many key bands and velocity layers this layout has.**
    fn layout(&self) -> (usize, usize) {
        match self.params.index_at(armory::ZONE_MAP) {
            // Eight velocity layers, one band of keys.
            1 => (1, ARMORY_ZONES),
            // Four key bands, two velocity layers.
            2 => (4, 2),
            // Eight key bands.
            _ => (ARMORY_ZONES, 1),
        }
    }

    /// ⛔ **Where `value` sits between `low` and `high`**, `0.0 ..= 1.0`.
    ///
    /// ⚠ A range dragged backwards answers 0.0 rather than a negative or a
    /// division by zero: a producer who put `Key High` below `Key Low` gets the
    /// bottom zone across the whole keyboard, which is visibly wrong rather
    /// than silently random.
    fn travel(value: f64, low: f64, high: f64) -> f64 {
        if high - low < 1e-9 {
            return 0.0;
        }
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    }

    /// ⛔⛔ **WHICH BAND, AND HOW FAR ACROSS THE SEAM INTO THE NEXT.**
    ///
    /// ▶ Answers `(lower band, upper band, u)` where `u` is `0.0` at the lower
    /// band's own territory and `1.0` at the upper's. ⚠ The two are the same
    /// band, with `u` at zero, anywhere outside a crossfade.
    ///
    /// ⚠ **The overlap straddles the boundary.** Half of it belongs to each
    /// band, so widening `Zone Xfade` does not move where the zones are — it
    /// only softens where they meet. An overlap that grew downward from each
    /// boundary would shift every zone's centre as the knob turned.
    fn seam(travel: f64, bands: usize, xfade: f64) -> (usize, usize, f64) {
        if bands <= 1 {
            return (0, 0, 0.0);
        }
        #[allow(clippy::cast_precision_loss)]
        let position = (travel * bands as f64).min(bands as f64 - 1e-9);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = position as usize;
        let fraction = position - position.floor();
        let half = xfade / 2.0;
        if half > 1e-9 {
            if fraction < half && index > 0 {
                // ⚠ Just above the boundary below: still crossing from the band
                // underneath.
                return (index - 1, index, 0.5 + fraction / xfade);
            }
            if fraction > 1.0 - half && index + 1 < bands {
                return (index, index + 1, (fraction - (1.0 - half)) / xfade);
            }
        }
        (index, index, 0.0)
    }

    /// ⛔⛔ **BUILD THE 128×128 TABLE.**
    ///
    /// ▶ **Off the audio thread, and that is the point of doing it at all.**
    /// `set_param` runs while the render graph is being built, so sixteen
    /// thousand cells of trigonometry cost nothing a producer can hear; the
    /// callback then does one index and no arithmetic.
    fn rebuild_map(&mut self) {
        self.bands = self.layout();
        let (key_bands, vel_bands) = self.bands;
        let key_low = self.params.get(armory::KEY_LOW);
        let key_high = self.params.get(armory::KEY_HIGH);
        let vel_low = self.params.get(armory::VEL_LOW) / 100.0;
        let vel_high = self.params.get(armory::VEL_HIGH) / 100.0;
        let xfade = (self.params.get(armory::XFADE) / 100.0).clamp(0.0, 1.0);

        for key in 0..ARMORY_AXIS {
            #[allow(clippy::cast_precision_loss)]
            let key_travel = Self::travel(key as f64, key_low, key_high);
            for velocity in 0..ARMORY_AXIS {
                #[allow(clippy::cast_precision_loss)]
                let vel_travel = Self::travel(
                    velocity as f64 / (ARMORY_AXIS as f64 - 1.0),
                    vel_low,
                    vel_high,
                );

                // ⛔ **The crossfade lives on whichever axis is actually
                // split**, keys first.
                //
                // ⚠ **In the four-by-two layout the velocity split is hard.**
                // Crossfading both axes at once means four zones sounding for
                // one note, which quadruples the voice count for a subtlety
                // nobody asked for — and § 2's figure is for *a* crossfade, not
                // for two. A velocity seam is also the one a producer least
                // wants smeared: it is where a soft take becomes a hard one.
                let (key_lower, key_upper, key_u) = Self::seam(key_travel, key_bands, xfade);
                let (vel_lower, vel_upper, vel_u) = if key_bands > 1 {
                    let (band, _, _) = Self::seam(vel_travel, vel_bands, 0.0);
                    (band, band, 0.0)
                } else {
                    Self::seam(vel_travel, vel_bands, xfade)
                };

                // ⚠ The zone index is velocity-major, so the eight slots of a
                // layer are contiguous.
                let zone = |key_band: usize, vel_band: usize| -> u8 {
                    #[allow(clippy::cast_possible_truncation)]
                    let index = (vel_band * key_bands + key_band).min(ARMORY_ZONES - 1) as u8;
                    index
                };
                let (a, b, u) = if key_u > 0.0 {
                    (
                        zone(key_lower, vel_lower),
                        zone(key_upper, vel_lower),
                        key_u,
                    )
                } else {
                    (
                        zone(key_lower, vel_lower),
                        zone(key_lower, vel_upper),
                        vel_u,
                    )
                };

                #[allow(clippy::cast_possible_truncation)]
                let mix = (u * core::f64::consts::FRAC_PI_2).sin() as f32;
                self.map[key * ARMORY_AXIS + velocity] = Cell { a, b, mix };
            }
        }
    }

    /// ⛔ **The key a zone's sample is assumed to have been recorded at.**
    ///
    /// ▶ **The centre of its own range.** `Armory` has no per-zone root note
    /// control — § 2 does not list one — so the convention has to be something
    /// a producer can predict, and "the middle of the band you dropped it on"
    /// is the one every multisample library is already built around. ⚠ A zone
    /// that spans the whole keyboard is rooted at the middle of the keyboard,
    /// which is why the default `Key Low`/`Key High` cover it.
    fn zone_root(&self, zone: usize) -> f64 {
        let (key_bands, _) = self.bands;
        let key_low = self.params.get(armory::KEY_LOW);
        let key_high = self.params.get(armory::KEY_HIGH);
        let band = zone % key_bands.max(1);
        #[allow(clippy::cast_precision_loss)]
        let width = (key_high - key_low) / key_bands.max(1) as f64;
        #[allow(clippy::cast_precision_loss)]
        let centre = key_low + width * (band as f64 + 0.5);
        centre
    }

    /// ⛔ **Take the next alternate of `zone`**, and move its cursor on.
    ///
    /// ⚠ **Per zone, not one cursor for the instrument.** A shared cursor means
    /// playing a chord advances the round robin by four, so the next chord uses
    /// a different set of alternates than the last — which is exactly the
    /// mechanical-sounding artefact round robins exist to remove.
    fn next_alternate(&mut self, zone: usize) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (self.params.get(armory::ROUND_ROBIN) as usize).clamp(1, ARMORY_ROUND_ROBINS);
        let Some(cursor) = self.cursor.get_mut(zone) else {
            return zone * ARMORY_ROUND_ROBINS;
        };
        let taken = usize::from(*cursor) % count;
        #[allow(clippy::cast_possible_truncation)]
        let next = ((taken + 1) % count) as u8;
        *cursor = next;
        zone * ARMORY_ROUND_ROBINS + taken
    }

    /// ⛔ **How this device wants one layer of a note struck.**
    fn strike(
        &self,
        slot: usize,
        zone: usize,
        note: u8,
        velocity: f32,
        gain: f64,
    ) -> Option<sampler::Strike> {
        let data = self.rack.get(slot)?;
        #[allow(clippy::cast_precision_loss)]
        let frames = data.frames() as f64;
        if frames < 2.0 {
            return None;
        }

        // ⛔ **The rate AND the transposition in one ratio.** See
        // `SampleData::native_ratio`.
        let semitones = f64::from(note) - self.zone_root(zone);
        let step = data.native_ratio(self.sample_rate) * (semitones / 12.0).exp2();

        // ⛔ **The start offset moves the READ PHASE**, § 2: *"sample-start
        // modulation offsets the sinc read phase rather than re-reading from
        // disk"*. ⚠ It is a position in the arena that is already in memory;
        // nothing goes back to the file.
        let start_ms = self.params.get(armory::START)
            + self.params.get(armory::START_MOD) * f64::from(velocity);
        // ⛔ **In the SAMPLE's frames** — CRD18. The start is a place in the
        // file, and the file's frames are at the file's rate: scaled by the
        // session's, a 44.1 kHz multisample started 8.8 % too far in.
        let start = (start_ms * data.source_rate() / 1_000.0).clamp(0.0, frames - 2.0);

        let cutoff = self.params.get(armory::CUTOFF);
        let filter_env = self.params.get(armory::FILTER_ENV) / 100.0;
        let filter = if cutoff >= 19_900.0 && filter_env <= 0.0 {
            // ⚠ A filter at the top of its range with no envelope is not
            // applied at all rather than applied and inaudible — one fewer
            // state variable per voice per sample.
            None
        } else {
            Some(sampler::VoiceFilter {
                kind: sampler::FilterKind::Low,
                hz: cutoff,
                q: resonance_q(self.params.get(armory::RESONANCE)),
                // ⚠ **Five octaves at full**, which takes a cutoff of 200 Hz to
                // above 6 kHz — the range a sampler's filter envelope is
                // expected to cover — and stays inside Nyquist from anywhere on
                // the dial because the voice clamps it.
                env_octaves: filter_env * 5.0,
            })
        };

        Some(sampler::Strike {
            data: Arc::clone(data),
            slot,
            note,
            velocity: f64::from(velocity),
            gain,
            step,
            pitch_env_semitones: self.params.get(armory::PITCH_ENV),
            // ⚠ A fixed sweep time rather than a control: § 2 lists `Pitch Env
            // st` and no time beside it, and 40 ms is the length that reads as
            // a bite on a struck sample rather than as a glide.
            pitch_env_s: 0.040,
            start,
            loop_from: 0.0,
            loop_to: 0.0,
            mode: sampler::LoopMode::OneShot,
            envelope: AdsrSettings {
                attack_s: self.params.get(armory::ATTACK) / 1_000.0,
                decay_s: self.params.get(armory::DECAY) / 1_000.0,
                sustain: self.params.get(armory::SUSTAIN) / 100.0,
                release_s: self.params.get(armory::RELEASE) / 1_000.0,
            },
            filter,
            choke: 0,
            // ⚠ A multisample holds until its note-off.
            hold_s: None,
        })
    }
}

impl StockDevice for Armory {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.pool.prepare(MAX_SAMPLER_VOICES, sample_rate);
        self.cursor = [0; ARMORY_ZONES];
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(armory::LEVEL)));
        self.rebuild_map();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(armory::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The map is rebuilt HERE, off the audio thread.** Everything that
        // decides which zone a note lands in is in this list; a control that
        // moves the map and is not here would leave the callback reading a
        // table for the previous layout.
        if matches!(
            index,
            armory::ZONE_MAP
                | armory::KEY_LOW
                | armory::KEY_HIGH
                | armory::VEL_LOW
                | armory::VEL_HIGH
                | armory::XFADE
        ) {
            self.rebuild_map();
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        // ⚠ Voices already sounding hold an `Arc` of what they were given, so
        // replacing a zone under them does not cut them off mid-note.
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.pool.reset();
        self.cursor = [0; ARMORY_ZONES];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let voices = (self.params.get(armory::VOICES) as usize).clamp(1, MAX_SAMPLER_VOICES);
        self.pool.set_limit(voices);
        self.output
            .set(level::from_db(self.params.get(armory::LEVEL)));

        let mut next_note = 0;
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            while next_note < block.notes.len() && block.notes[next_note].frame as usize <= frame {
                let event = block.notes[next_note];
                next_note += 1;
                match event.message {
                    // ⛔ **A note past the map is not played.** A `u8` reaches
                    // 255 and the map is 128 keys: it indexed past the end and
                    // panicked on the audio thread. A transposing note device
                    // or a corrupt file is all it takes.
                    NoteMessage::On { note, .. } if usize::from(note) >= ARMORY_AXIS => {}
                    NoteMessage::On { note, velocity } => {
                        // ⛔ **One index, no search.** § 2's *"branch-free and
                        // O(1)"* — the arithmetic that decided this was done
                        // when the panel moved.
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let level = (f64::from(velocity) * (ARMORY_AXIS as f64 - 1.0))
                            .clamp(0.0, ARMORY_AXIS as f64 - 1.0)
                            as usize;
                        let cell = self.map[usize::from(note) * ARMORY_AXIS + level];

                        // ⛔ **Equal power.** `mix` is the sine of the crossfade
                        // position, so the two gains are a sine and a cosine and
                        // their squares sum to one — see `Cell::mix`.
                        let upper = f64::from(cell.mix);
                        let lower = (1.0 - upper * upper).max(0.0).sqrt();
                        let primary = usize::from(cell.a);
                        let slot = self.next_alternate(primary);
                        if let Some(strike) = self.strike(slot, primary, note, velocity, lower) {
                            self.pool.note_on(&strike);
                        }
                        if cell.b != cell.a && upper > 1e-6 {
                            let secondary = usize::from(cell.b);
                            let slot = self.next_alternate(secondary);
                            if let Some(strike) =
                                self.strike(slot, secondary, note, velocity, upper)
                            {
                                self.pool.note_on(&strike);
                            }
                        }
                    }
                    NoteMessage::Off { note } => self.pool.note_off(note),
                    NoteMessage::AllOff => self.pool.all_off(),
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
            }

            let (left, right) = self.pool.render();
            let gain = self.output.advance();
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Muster
// ─────────────────────────────────────────────────────────────────────────────

/// `Muster`'s control indices, in panel order.
mod muster {
    /// ⛔⛔ **WHICH INSTRUMENT THE SECTION PLAYS.**
    ///
    /// ▶ § 2 says `Muster` *"wraps one instrument"* and does not list a control
    /// for choosing it — so the first version wrapped whatever the synth's
    /// default patch happened to be, and a section device that can only play
    /// one sound is not a section device. ⚠ It is `Crucible`'s selector, over
    /// the same thirteen engines, so a producer who knows one knows the other.
    pub(super) const ENGINE: usize = 0;
    /// How many players are in the section.
    pub(super) const PLAYERS: usize = 1;
    /// How far apart they are in time.
    pub(super) const TIMING: usize = 2;
    /// How far apart in tuning.
    pub(super) const TUNE: usize = 3;
    /// How far apart in level.
    pub(super) const LEVEL_SPREAD: usize = 4;
    /// How far apart in attack.
    pub(super) const ATTACK_SPREAD: usize = 5;
    /// How wide across the image.
    pub(super) const WIDTH: usize = 6;
    /// Which draw of offsets they get.
    pub(super) const SEED: usize = 7;
    /// How the spread is distributed.
    pub(super) const CURVE: usize = 8;
    /// How many notes each player may sound.
    pub(super) const VOICES: usize = 9;
    /// Output.
    pub(super) const LEVEL: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How many players a section can have** — § 2's *"two to twelve"*.
const MUSTER_PLAYERS: usize = 12;

/// ⛔ **The longest a player can be held back**, in milliseconds — the top of
/// `Timing Spread`, and what the delay rings are sized for.
const MUSTER_MAX_TIMING_MS: f64 = 60.0;

/// One player of the section.
struct MusterPlayer {
    /// Its own copy of the instrument.
    engine: SynthEngine,
    /// ⛔ Whether that copy has been constructed for the current engine and
    /// rate. ⚠ A player past `Players` is left unbuilt until it is needed.
    built: bool,
    /// ⛔ Its own lateness, in frames — drawn once and held.
    late: usize,
    /// Its own detune, in cents.
    detune: f64,
    /// Its own level, as a gain.
    gain: f64,
    /// Its own attack offset, in seconds.
    attack: f32,
    /// ⛔ **The attack its patch was built with**, which the offset is ADDED
    /// to — see `Muster::process` for the `max` it replaced.
    authored_attack: f32,
    /// Where it sits in the image.
    pan: (f64, f64),
    /// The ring that holds it back.
    ring: Vec<f64>,
    /// Two of them — one a channel.
    ring_right: Vec<f64>,
    /// Where those rings are.
    cursor: usize,
    /// Scratch for this player's own render.
    left: Vec<f32>,
    right: Vec<f32>,
}

/// `Muster` — one part played by a section.
pub(crate) struct Muster {
    /// Its controls.
    params: Params,
    /// Up to [`MUSTER_PLAYERS`] of them, all allocated.
    players: Vec<MusterPlayer>,
    /// ⛔ Which draw the offsets came from, so a change re-draws once.
    drawn: Option<(u64, u64)>,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Muster {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            players: (0..MUSTER_PLAYERS)
                .map(|_| MusterPlayer {
                    engine: SynthEngine::new(48_000.0),
                    built: false,
                    late: 0,
                    detune: 0.0,
                    gain: 1.0,
                    attack: 0.0,
                    authored_attack: 0.0,
                    pan: (
                        core::f64::consts::FRAC_1_SQRT_2,
                        core::f64::consts::FRAC_1_SQRT_2,
                    ),
                    ring: vec![0.0; 1],
                    ring_right: vec![0.0; 1],
                    cursor: 0,
                    left: vec![0.0; 1],
                    right: vec![0.0; 1],
                })
                .collect(),
            drawn: None,
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔⛔ **DRAW EVERY PLAYER'S OFFSETS, ONCE, FROM THE SEED.**
    ///
    /// ▶ § 2: *"offset in timing, tuning, attack and level by values drawn once
    /// from `rng::stream(seed, "section")` and held fixed for the session"*.
    /// ⚠ **Held fixed is the whole idea.** A section whose players moved about
    /// between blocks is a chorus effect; a section whose players each have
    /// their own steady lateness and tuning is a section.
    ///
    /// ⚠ **Off the audio thread**, from `set_param` and `prepare` — it walks a
    /// generator and touches twelve engines.
    fn draw(&mut self, project_seed: u64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let own = self.params.get(muster::SEED) as u64;
        if self.drawn == Some((project_seed, own)) {
            return;
        }
        self.drawn = Some((project_seed, own));

        let timing_ms = self.params.get(muster::TIMING);
        let tune_cents = self.params.get(muster::TUNE);
        let level_db = self.params.get(muster::LEVEL_SPREAD);
        let attack_ms = self.params.get(muster::ATTACK_SPREAD);
        let width = self.params.get(muster::WIDTH) / 100.0;
        let curve = self.params.get(muster::CURVE) / 100.0;

        // ⛔ **One stream, drawn in a fixed order**, so the same seed gives the
        // same section on every machine — the same rule `Filings` follows.
        let mut dice = rng::stream(project_seed ^ own, "section");
        // ⛔ **The fan spans the players that SOUND, not the pool.** It was
        // spread across all twelve slots whatever `Players` said, so a section
        // of two put its second player 1/11 of the way across and Width and
        // Timing Spread barely moved a small section at all. ⚠ Every slot is
        // still drawn, in the same order, so a player's offsets do not depend
        // on which draw comes first.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (self.params.get(muster::PLAYERS) as usize).clamp(2, self.players.len());
        for (index, player) in self.players.iter_mut().enumerate() {
            // ⚠ **The first player is the reference.** A section where every
            // player is late has no anchor, and the part a producer wrote would
            // arrive late as a whole.
            let spread = if index == 0 { 0.0 } else { 1.0 };
            // ⛔ § 2's `Spread Curve`: at zero the players bunch near the
            // reference, at one they fan out evenly.
            #[allow(clippy::cast_precision_loss)]
            let place = if count > 1 {
                (index as f64 / (count as f64 - 1.0)).min(1.0)
            } else {
                0.0
            };
            let shaped = place.powf(4.0_f64.powf(1.0 - curve * 2.0));

            // ⛔⛔ **FANNED ACROSS THE SPREAD, THEN JITTERED — NOT DRAWN
            // FLAT.**
            //
            // ▶ **A purely random lateness clusters.** Twelve draws from a
            // flat 0–12 ms leave several players within a millisecond of each
            // other, and measured, twelve of them still correlated 0.78 with
            // two above 2 kHz where § 2 asks for under 0.5. Real players in a
            // room are *spread* — they are not a random pile, they are a
            // section — so the place in the fan does most of the work and the
            // draw supplies the last thirty per cent.
            let lateness = 0.7 + 0.3 * dice.unit();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                player.late =
                    ((timing_ms * shaped * lateness) * self.sample_rate / 1_000.0) as usize;
            }
            player.detune = dice.bipolar() * tune_cents * spread;
            player.gain = level::from_db(dice.bipolar() * level_db * spread);
            #[allow(clippy::cast_possible_truncation)]
            {
                player.attack = (dice.bipolar().abs() * attack_ms * spread / 1_000.0) as f32;
            }
            // ⛔ **Fanned across the image**, alternating so two neighbours are
            // not on the same side.
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            player.pan = level::pan_gains(side * shaped * width);
        }
    }
}

impl StockDevice for Muster {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let room = (MUSTER_MAX_TIMING_MS * sample_rate / 1_000.0).ceil() as usize + 2;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        let kind = EngineKind::ALL
            .get(self.params.index_at(muster::ENGINE))
            .copied()
            .unwrap_or(EngineKind::Wavetable);
        // ⛔⛔ **ONLY THE PLAYERS THAT WILL SOUND.**
        //
        // ▶ **A section of four should not pay for twelve.** Constructing and
        // priming a `SynthEngine` is not cheap — twelve of them per `prepare`
        // made the gate suite, which builds this device eighty-eight times,
        // stall for minutes. ⚠ And a producer running four players was paying
        // three times over for engines that never rendered a sample.
        //
        // ⚠ **The rest are built when `Players` rises**, in `set_param`, which
        // runs while the render graph is being assembled — never in the
        // callback. `ensure_built` is the one place that decides.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = (self.params.get(muster::PLAYERS) as usize).clamp(2, MUSTER_PLAYERS);
        for (index, player) in self.players.iter_mut().enumerate() {
            if index < wanted {
                player.engine = SynthEngine::new(rate);
                player.engine.patch_mut().engine = kind;
                // ⛔ **Its voices built here**, off the audio thread — see
                // `SynthEngine::prime`, and `Crucible` for what it cost not to.
                player.engine.prime();
                player.authored_attack = player.engine.patch.amp_env.attack;
                player.built = true;
            } else {
                player.built = false;
            }
            player.ring = vec![0.0; room];
            player.ring_right = vec![0.0; room];
            player.cursor = 0;
            player.left = vec![0.0; max_block.max(1)];
            player.right = vec![0.0; max_block.max(1)];
        }
        self.drawn = None;
        self.draw(0);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(muster::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(muster::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The engine is chosen HERE, off the audio thread**, and every
        // player's voices are primed with it — see `Crucible::load_engine` for
        // what doing this in the callback cost.
        if index == muster::ENGINE {
            let wanted = self.params.index_at(muster::ENGINE);
            if let Some(kind) = EngineKind::ALL.get(wanted) {
                // ⚠ **Only the players that are built.** A dormant one is
                // built for the new engine by the loop below if `Players` ever
                // reaches it; priming twelve for a section of four was the cost
                // `prepare` exists to avoid.
                for player in self.players.iter_mut().filter(|player| player.built) {
                    player.engine.patch_mut().engine = *kind;
                    player.engine.prime();
                    player.authored_attack = player.engine.patch.amp_env.attack;
                }
            }
        }
        // ⛔ **And any player the new setting needs is BUILT here**, off the
        // audio thread — see `prepare`.
        if matches!(index, muster::PLAYERS | muster::ENGINE) {
            let rate = self.sample_rate;
            #[allow(clippy::cast_possible_truncation)]
            let rate32 = rate as f32;
            let kind = EngineKind::ALL
                .get(self.params.index_at(muster::ENGINE))
                .copied()
                .unwrap_or(EngineKind::Wavetable);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let wanted = (self.params.get(muster::PLAYERS) as usize).clamp(2, MUSTER_PLAYERS);
            for player in self.players.iter_mut().take(wanted) {
                if player.built && player.engine.patch.engine == kind {
                    continue;
                }
                player.engine = SynthEngine::new(rate32);
                player.engine.patch_mut().engine = kind;
                player.engine.prime();
                player.authored_attack = player.engine.patch.amp_env.attack;
                player.built = true;
            }
        }
        // ⛔ **Re-drawn HERE, off the audio thread.** Every control that shapes
        // the section is in this list; one that is missing would leave the
        // callback reading offsets for the previous setting.
        if matches!(
            index,
            muster::PLAYERS
                | muster::TIMING
                | muster::TUNE
                | muster::LEVEL_SPREAD
                | muster::ATTACK_SPREAD
                | muster::WIDTH
                | muster::SEED
                | muster::CURVE
        ) {
            self.drawn = None;
            self.draw(0);
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ **None.** A player is held *back*, which is a delay inside the
        // section rather than a delay of the section: the first player is the
        // reference and it is never late. See `Muster::draw`.
        0
    }

    fn reset(&mut self) {
        for player in &mut self.players {
            // ⛔ **Emptied, not released** — see `Crucible::reset`. ⚠ Only a
            // player that has an engine worth emptying: a dormant one never
            // rendered, and rebuilding its reverb is work for nothing.
            if player.built {
                player.engine.reset();
            }
            player.ring.fill(0.0);
            player.ring_right.fill(0.0);
            player.cursor = 0;
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        // ⚠ A seed change arrives with the arrangement rather than through a
        // control, so it is noticed here and the re-draw is a no-op unless it
        // actually moved.
        self.draw(block.context.seed);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let players = (self.params.get(muster::PLAYERS) as usize).clamp(2, MUSTER_PLAYERS);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let voices = (self.params.get(muster::VOICES) as usize).clamp(1, 64);
        self.output
            .set(level::from_db(self.params.get(muster::LEVEL)));

        // ⛔ **Every player gets the same notes, detuned and delayed its own
        // way.** ⚠ The detune is applied to the patch rather than to the note,
        // because a note number is an integer and a cent is not.
        // ⚠ A player that was never built cannot sound: `Players` only rises
        // through `set_param`, which builds it, so this is a guard rather than
        // a path — but a guard that costs one branch and prevents silence.
        let players = players.min(
            self.players
                .iter()
                .take_while(|player| player.built)
                .count()
                .max(2),
        );
        for player in self.players.iter_mut().take(players) {
            let patch = player.engine.patch_mut();
            patch.voices = voices;
            #[allow(clippy::cast_possible_truncation)]
            {
                // ⚠ `fine` is the crate's own cents field — see
                // `OscParams::pitch_semitones`, which divides it by a hundred.
                patch.osc_a.fine = player.detune as f32;
                patch.osc_b.fine = player.detune as f32;
                // ⛔ **The patch's attack PLUS the player's offset.** It was
                // `attack.max(offset)`, written back into the same field every
                // block: a patch whose own attack outran the offsets got no
                // spread at all, and the max was a ratchet — turning Attack
                // Spread down never brought a player's attack back.
                patch.amp_env.attack = player.authored_attack + player.attack;
            }
        }

        let take = frames.min(self.players[0].left.len());
        for player in self.players.iter_mut().take(players) {
            let mut rendered = 0;
            for note in block.notes {
                let at = (note.frame as usize).min(take);
                if at > rendered {
                    player.engine.process(
                        &mut player.left[rendered..at],
                        &mut player.right[rendered..at],
                    );
                    rendered = at;
                }
                match note.message {
                    NoteMessage::On { note, velocity } => player.engine.note_on(note, velocity),
                    NoteMessage::Off { note } => player.engine.note_off(note),
                    NoteMessage::AllOff => player.engine.all_notes_off(),
                    NoteMessage::ChangePedal => player.engine.change_pedal(),
                    // ⚠ The imported engine has no per-note expression input.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
            }
            if rendered < take {
                player.engine.process(
                    &mut player.left[rendered..take],
                    &mut player.right[rendered..take],
                );
            }
        }

        // ⚠ **Divided by the square root of the count**, so a section of
        // twelve is not twelve times louder than one player. Uncorrelated
        // sources add in power, which is what these are once they are detuned
        // and offset. Per block: the count cannot move inside one.
        #[allow(clippy::cast_precision_loss)]
        let share = 1.0 / (players as f64).sqrt();
        let [out_left, out_right] = &mut block.lanes;
        for index in 0..take {
            let mut left = 0.0;
            let mut right = 0.0;
            for player in self.players.iter_mut().take(players) {
                let room = player.ring.len();
                let at = player.cursor;
                let behind = player.late.min(room - 1);
                let read = (at + room - behind) % room;
                let heard_left = if behind == 0 {
                    f64::from(player.left[index])
                } else {
                    player.ring[read]
                };
                let heard_right = if behind == 0 {
                    f64::from(player.right[index])
                } else {
                    player.ring_right[read]
                };
                player.ring[at] = f64::from(player.left[index]);
                player.ring_right[at] = f64::from(player.right[index]);
                player.cursor = (at + 1) % room;

                left += heard_left * player.gain * player.pan.0;
                right += heard_right * player.gain * player.pan.1;
            }
            // ⛔ SD13: per sample — see `Crucible::process`.
            let output = self.output.advance();
            out_left[index] = left * share * output;
            out_right[index] = right * share * output;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Quiver
// ─────────────────────────────────────────────────────────────────────────────

/// `Quiver`'s control indices, in panel order.
mod quiver {
    /// How many chains it has.
    pub(super) const CHAINS: usize = 8;
    /// Which engine chain *n* plays. ⚠ Four controls a chain, interleaved.
    pub(super) const CHAIN: usize = 0;
    /// The offsets within one chain's four.
    pub(super) const OF_ENGINE: usize = 0;
    pub(super) const OF_KEY_LOW: usize = 1;
    pub(super) const OF_KEY_HIGH: usize = 2;
    pub(super) const OF_GAIN: usize = 3;
    /// How many controls a chain has.
    pub(super) const PER_CHAIN: usize = 4;
    /// How wide the fade at a zone's edge is.
    pub(super) const FADE: usize = CHAIN + CHAINS * PER_CHAIN;
    /// How many notes may sound across the whole rack.
    pub(super) const VOICES: usize = FADE + 1;
    /// Output.
    pub(super) const LEVEL: usize = VOICES + 1;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// One chain of the rack.
struct QuiverChain {
    /// The instrument it plays.
    engine: SynthEngine,
    /// ⛔ Whether that instrument has been constructed. ⚠ A chain that cannot
    /// sound never gets one — see `Quiver::load_engines`.
    built: bool,
    /// Which engine that is, so a change is noticed once.
    loaded: usize,
    /// Scratch for its own render.
    left: Vec<f32>,
    right: Vec<f32>,
}

/// `Quiver` — layer and split instruments in one rack.
pub(crate) struct Quiver {
    /// Its controls.
    params: Params,
    /// Up to [`quiver::CHAINS`] of them, all allocated.
    chains: Vec<QuiverChain>,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Quiver {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            chains: (0..quiver::CHAINS)
                .map(|_| QuiverChain {
                    engine: SynthEngine::new(48_000.0),
                    built: false,
                    loaded: usize::MAX,
                    left: vec![0.0; 1],
                    right: vec![0.0; 1],
                })
                .collect(),
            // ⛔ SD13: per SAMPLE, in seconds — see `Crucible::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔⛔ **LOAD WHICHEVER ENGINE EACH AUDIBLE CHAIN IS SET TO**, off the
    /// audio thread.
    ///
    /// ▶ **A chain that cannot sound does not get an engine.** Seven of the
    /// eight open at −60 dB with an empty zone, and constructing a
    /// `SynthEngine` for each of them cost the gate suite — which builds this
    /// device nearly three hundred times — minutes per run. ⚠ A gate nobody
    /// can afford to run is a gate that gets skipped.
    ///
    /// ⚠ **"Can sound" is decided from the controls**, which only move off the
    /// audio thread, so a chain a producer turns up is built by the same
    /// `set_param` that turned it up — never in the callback.
    fn load_engines(&mut self) {
        #[allow(clippy::cast_possible_truncation)]
        let rate = self.sample_rate as f32;
        for index in 0..self.chains.len() {
            let first = quiver::CHAIN + index * quiver::PER_CHAIN;
            let wanted = self.params.index_at(first + quiver::OF_ENGINE);
            // ⚠ Silent and empty is the default for seven of the eight.
            let audible = self.params.get(first + quiver::OF_GAIN) > -60.0
                && self.params.get(first + quiver::OF_KEY_HIGH)
                    > self.params.get(first + quiver::OF_KEY_LOW);
            let chain = &mut self.chains[index];
            if !audible || wanted == chain.loaded {
                continue;
            }
            let Some(kind) = EngineKind::ALL.get(wanted) else {
                continue;
            };
            if !chain.built {
                chain.engine = SynthEngine::new(rate);
                chain.built = true;
            }
            chain.engine.patch_mut().engine = *kind;
            // ⛔ Every voice built here rather than on the ninth note — see
            // `SynthEngine::prime`.
            chain.engine.prime();
            chain.loaded = wanted;
        }
    }

    /// ⛔⛔ **HOW LOUD CHAIN `index` PLAYS `note`**, `0.0 ..= 1.0`.
    ///
    /// ▶ § 2: *"key and velocity ranges are half-open intervals with an
    /// optional fade region resolved at note-on"*, and the fade is *"equal-power
    /// to ±0.1 dB across the overlap"*.
    ///
    /// ⚠ **Equal power, not equal amplitude.** Two chains playing different
    /// instruments are uncorrelated, so their powers add; a linear fade between
    /// them dips 3 dB in the middle, which is the hole every naïve split has.
    fn zone_gain(&self, index: usize, note: u8) -> f64 {
        let first = quiver::CHAIN + index * quiver::PER_CHAIN;
        let low = self.params.get(first + quiver::OF_KEY_LOW);
        let high = self.params.get(first + quiver::OF_KEY_HIGH);
        let fade = self.params.get(quiver::FADE);
        let note = f64::from(note);

        // ⚠ **Half-open**, so two zones that meet at a key do not both claim
        // it: `[low, high)`, and a zone of zero width plays nothing.
        if high <= low {
            return 0.0;
        }
        if fade <= 0.0 {
            return if note >= low && note < high { 1.0 } else { 0.0 };
        }
        // ⛔ **The fade straddles each edge**, half inside and half out, so
        // widening it does not move where the zone is.
        let half = fade / 2.0;
        let rising = ((note - (low - half)) / fade).clamp(0.0, 1.0);
        let falling = (((high + half) - note) / fade).clamp(0.0, 1.0);
        let travel = rising.min(falling);
        // ⚠ A quarter-turn of a sine is the equal-power ramp.
        (travel * core::f64::consts::FRAC_PI_2).sin()
    }
}

impl StockDevice for Quiver {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for chain in &mut self.chains {
            // ⚠ Not constructed here — `load_engines` builds the ones that can
            // sound, which at the defaults is one of eight.
            chain.built = false;
            chain.loaded = usize::MAX;
            chain.left = vec![0.0; max_block.max(1)];
            chain.right = vec![0.0; max_block.max(1)];
        }
        self.load_engines();
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(quiver::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(quiver::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The engines are chosen HERE, off the audio thread** — and any of
        // a chain's four controls can make it audible, so all four re-consider.
        if index < quiver::FADE {
            self.load_engines();
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        // ⛔ **Emptied, not released** — see `Crucible::reset`. ⚠ Only the
        // chains that have an engine: an unbuilt one never rendered.
        for chain in self.chains.iter_mut().filter(|chain| chain.built) {
            chain.engine.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let voices = (self.params.get(quiver::VOICES) as usize).clamp(1, 64);
        self.output
            .set(level::from_db(self.params.get(quiver::LEVEL)));

        let take = frames.min(self.chains[0].left.len());
        for index in 0..self.chains.len() {
            // ⛔ **Every chain hears every note, and decides for itself.** ⚠ A
            // rack that filtered the stream before the chains would have to
            // duplicate the zone arithmetic to know what to send, and the two
            // copies would disagree the first time a fade was added.
            if !self.chains[index].built {
                // ⚠ Silence, and its scratch is already zero from `prepare`.
                continue;
            }
            {
                let chain = &mut self.chains[index];
                chain.engine.patch_mut().voices = voices;
            }
            let mut rendered = 0;
            for note in block.notes {
                let at = (note.frame as usize).min(take);
                if at > rendered {
                    let chain = &mut self.chains[index];
                    chain.engine.process(
                        &mut chain.left[rendered..at],
                        &mut chain.right[rendered..at],
                    );
                    rendered = at;
                }
                match note.message {
                    NoteMessage::On { note, velocity } => {
                        let gain = self.zone_gain(index, note);
                        if gain > 0.0 {
                            #[allow(clippy::cast_possible_truncation)]
                            let velocity = (f64::from(velocity) * gain) as f32;
                            self.chains[index].engine.note_on(note, velocity);
                        }
                    }
                    // ⚠ **An off goes to every chain**, whatever the zone says.
                    // A zone edited between a note's on and its off would
                    // otherwise leave the note sounding for ever — and that
                    // edit is exactly what a producer does while auditioning a
                    // split.
                    NoteMessage::Off { note } => self.chains[index].engine.note_off(note),
                    NoteMessage::AllOff => self.chains[index].engine.all_notes_off(),
                    // ⚠ A pedal change, like an off, goes to every chain.
                    NoteMessage::ChangePedal => self.chains[index].engine.change_pedal(),
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
            }
            if rendered < take {
                let chain = &mut self.chains[index];
                chain.engine.process(
                    &mut chain.left[rendered..take],
                    &mut chain.right[rendered..take],
                );
            }
        }

        // ⚠ Each chain's gain, once a block — eight `powf` a frame for controls
        // that cannot move inside one.
        let gains: [f64; quiver::CHAINS] = core::array::from_fn(|index| {
            let first = quiver::CHAIN + index * quiver::PER_CHAIN;
            level::from_db(self.params.get(first + quiver::OF_GAIN))
        });
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..take {
            let mut left = 0.0;
            let mut right = 0.0;
            for (chain, gain) in self.chains.iter().zip(gains) {
                left += f64::from(chain.left[frame]) * gain;
                right += f64::from(chain.right[frame]) * gain;
            }
            // ⛔ SD13: per sample — see `Crucible::process`.
            let output = self.output.advance();
            out_left[frame] = left * output;
            out_right[frame] = right * output;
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
        let ids = [
            "engine",
            "glide",
            "output",
            // ⛔ The macro row, last, in the order the panel draws it.
            "macro_reverb",
            "macro_delay",
            "macro_drive",
            "macro_pitch",
        ];
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }

        // ⛔ **Every device in this module, and the COUNT is the whole point.**
        // A device reads its controls by index on the audio thread; reordering
        // a panel without moving the constants points the cutoff knob at the
        // resonance, which is a device that works and is wrong.
        for (type_id, count, first, last) in [
            ("flint", flint::COUNT, "start", "level"),
            ("hammer", hammer::COUNT, "start", "level"),
            ("bench", bench::COUNT, "root", "choke16"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id} control count");
            assert_eq!(spec.params[0].id, first, "{type_id} first control");
            assert_eq!(spec.params[count - 1].id, last, "{type_id} last control");
            // ⚠ And it declares somewhere for a file to go, or it is a sampler
            // nothing can give a sound to.
            assert!(!spec.samples.is_empty(), "{type_id} has no sample slot");
        }

        // ⛔ **`Bench` declares one slot per pad**, or a kit has fewer places
        // than it has pads and the last ones can never be filled.
        let bench = registry::find("bench").expect("in the roster");
        assert_eq!(bench.samples.len(), PADS, "a pad without a drop target");
        for (pad, slot) in bench.samples.iter().enumerate() {
            assert_eq!(slot.id, format!("pad{}", pad + 1), "slot {pad}");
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
        //
        // ⚠ **Driven through the macro rather than by poking the patch.** An
        // earlier version reached into `patch.fx.reverb` directly, and it only
        // worked by accident: the engine was loaded lazily on the first block,
        // so `authored` was captured *after* the poke and the poke survived.
        // Loading moved to `set_param` — off the audio thread, where it
        // belongs — and the poke started being overwritten on the first block.
        // ⛔ Turning `Reverb` up is what a producer actually does, and the
        // patch's own reverb ships at `width: 1.0`, so it is a genuine pair.
        let mut device = registry::build("crucible", GATE_RATE, 256).expect("built");
        device.set_param(crucible::MACRO, 50.0);
        let (left, right) = play_stereo(
            device.as_mut(),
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

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ Flint and Hammer — § 2's realism gates
    // ───────────────────────────────────────────────────────────────────────

    /// ⛔ **A source with content near its own Nyquist**, which is what makes a
    /// transposition fold.
    ///
    /// ⚠ **A 1 kHz sine alone proves nothing** — § 2's wording is *"a 1 kHz sine
    /// transposed +24 st"*, and a tone that low has nothing to fold; it measures
    /// −176 dB through a head with no band-limiting at all. The `sample`
    /// module's own gates record that finding. So the source carries a high
    /// partial as well as the wanted one.
    fn folding_source(frames: usize) -> Arc<SampleData> {
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / GATE_RATE;
                let tau = core::f64::consts::TAU;
                #[allow(clippy::cast_possible_truncation)]
                let value =
                    (0.4 * (tau * 1_000.0 * at).sin() + 0.4 * (tau * 9_000.0 * at).sin()) as f32;
                value
            })
            .collect();
        Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE))
    }

    /// A note-on at the top of a block.
    fn hit(note: u8, velocity: f32) -> TimedNote {
        TimedNote {
            frame: 0,
            message: NoteMessage::On { note, velocity },
        }
    }

    /// The loudest bin of `signal` that is not within `guard` of `wanted_hz`,
    /// in dB relative to the bin at `wanted_hz`.
    fn worst_other_bin(signal: &[f64], wanted_hz: f64, guard: usize) -> f64 {
        let frames = signal.len();
        let window = crate::fft::Window::BlackmanHarris;
        let mut bins: Vec<crate::complex::Complex> = signal
            .iter()
            .enumerate()
            .map(|(n, sample)| crate::complex::Complex::new(sample * window.value(n, frames), 0.0))
            .collect();
        crate::fft::transform(&mut bins);
        let magnitude = |bin: &crate::complex::Complex| bin.re.hypot(bin.im);
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = GATE_RATE / frames as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = (wanted_hz / bin_hz).round() as usize;
        let reference = magnitude(&bins[wanted]).max(1e-30);
        let mut worst = f64::NEG_INFINITY;
        for (bin, value) in bins.iter().enumerate().take(frames / 2) {
            if bin.abs_diff(wanted) <= guard || bin < 8 {
                continue;
            }
            worst = worst.max(crate::level::to_db(magnitude(value) / reference));
        }
        worst
    }

    #[test]
    fn flint_transposed_two_octaves_does_not_fold_its_own_source() {
        // ⛔⛔ **§ 2'S REALISM GATE for `Flint`** — *"aliasing floor at or below
        // −96 dBFS on a 1 kHz sine transposed +24 st."*
        //
        // ▶ Read at 4×, the source's 1 kHz partial becomes 4 kHz and its 9 kHz
        // partial would become 36 kHz — above Nyquist, so it folds to 12 kHz
        // unless the read head band-limits to the rate it is reading at.
        let mut device = registry::build("flint", GATE_RATE, 512).expect("built");
        device.load_sample(0, Some(folding_source(1 << 17)));
        // ⚠ Loop it, so the render is a steady tone rather than a one-shot that
        // ends part-way through the analysis window.
        device.set_param(flint::LOOP_MODE, 1.0);
        device.set_param(flint::ATTACK, 0.0);

        // +24 semitones above the unity note.
        let played = play(device.as_mut(), &[hit(84, 1.0)], 1 << 14);
        // ⚠ Past the attack and the first loop lap.
        let settled = &played[4_096..12_288];
        let peak = settled.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
        assert!(
            peak > 0.01,
            "nothing sounded — the gate would be trivially green"
        );

        // ⛔⛔ **THE CEILING HERE IS −80 dB, AND THE SPEC'S −96 IS PROVEN
        // ELSEWHERE.** ▶ This measurement is windowed, and a Blackman-Harris
        // window's own sidelobes are **−92 dB** — so it physically cannot
        // resolve a −96 dB product, and asserting one here would be asserting
        // something the instrument cannot see. It read exactly −96.0 the first
        // time, which is the window rather than the device.
        //
        // ⚠ **The −96 figure is gated in `crate::sample`**, where the source
        // frequency is chosen so the transposed tone lands exactly on a bin and
        // a rectangular window leaks nothing — a synchronous measurement, which
        // is the only kind that can see that far down. That gate also carries
        // the presence half: the same content through an UNSCALED head folds at
        // about −10 dB.
        //
        // ▶ **So what this asserts is that `Flint` USES that head**, which is
        // the device-level question. −80 dB is comfortably inside what this
        // window can resolve and seventy decibels below what a naive
        // interpolator gives.
        let worst = worst_other_bin(settled, 4_000.0, 8);
        assert!(
            worst < -80.0,
            "a fold at {worst:.1} dB — `Flint` is not reading through the band-limited head"
        );
    }

    #[test]
    fn flint_with_no_sample_is_silent_and_never_panics() {
        // ⚠ The ordinary state of a sampler a producer has just added. A device
        // that panicked here would take the audio thread with it.
        let mut device = registry::build("flint", GATE_RATE, 512).expect("built");
        let played = play(device.as_mut(), &[hit(60, 1.0)], 4_096);
        assert!(played.iter().all(|sample| sample.abs() < f64::EPSILON));
    }

    #[test]
    fn flint_plays_a_44_1_sample_at_pitch_in_a_48_session() {
        // ⛔ **The rate and the transposition are ONE ratio**, so a sample
        // recorded at 44.1 kHz plays at its own pitch rather than 8.8 % sharp.
        // ⚠ The failure this catches sounds like a slightly out-of-tune kit and
        // is the single most common sampler bug.
        let frames = 1 << 16;
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / 44_100.0;
                #[allow(clippy::cast_possible_truncation)]
                let value = (core::f64::consts::TAU * 1_000.0 * at).sin() as f32;
                value
            })
            .collect();
        let data = Arc::new(SampleData::from_lanes(lane.clone(), lane, 44_100.0));

        let mut device = registry::build("flint", GATE_RATE, 512).expect("built");
        device.load_sample(0, Some(data));
        device.set_param(flint::LOOP_MODE, 1.0);
        device.set_param(flint::ATTACK, 0.0);

        let played = play(device.as_mut(), &[hit(60, 1.0)], 1 << 14);
        let settled = &played[2_048..10_240];
        let at_pitch = crate::testing::magnitude_at(settled, 1_000.0, GATE_RATE);
        let sharp = crate::testing::magnitude_at(settled, 1_088.4, GATE_RATE);
        assert!(
            at_pitch > sharp * 4.0,
            "it played sharp: 1 000 Hz at {at_pitch:.4}, 1 088 Hz at {sharp:.4}"
        );
    }

    #[test]
    fn hammer_retriggers_without_a_click() {
        // ⛔⛔ **§ 2'S REALISM GATE for `Hammer`** — *"retrigger click at or
        // below −72 dBFS peak against the running tail."*
        //
        // ▶ One voice retriggered from sample zero is a step from wherever the
        // old hit had reached to wherever the new one starts. The pool fades the
        // previous voice out under the new one; without that this is a tick on
        // every fast hi-hat.
        //
        // ⛔⛔ **CRD18: THIS GATE USED TO MEASURE THE SUM, AND THE SUM WAS
        // FLAT BECAUSE THE BUG MADE IT FLAT.** It took first differences of
        // the output from eight frames after the retrigger — where the first
        // hit went on sustaining under the second, never released, so two
        // constants summed to one flat line 6 dB up and the gate read "no
        // click". ⚠ What it measures now is the running tail itself: the
        // render with both hits minus the render of the second hit alone is
        // exactly what the first hit did when the second arrived — and a click
        // is a SECOND difference, a step rather than a slope.
        let frames = 1 << 15;
        // ⚠ A DC-ish source, so a discontinuity is unmistakable and is not
        // confused with a waveform's own slope.
        let lane = vec![0.7_f32; frames];
        let data = Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE));
        let pad = || {
            let mut device = registry::build("hammer", GATE_RATE, 512).expect("built");
            device.load_sample(0, Some(Arc::clone(&data)));
            device.set_param(hammer::ATTACK, 0.0);
            device.set_param(hammer::HOLD, 1_000.0);
            device.set_param(hammer::DECAY, 1_000.0);
            device
        };

        // ⚠ **Both hits in the FIRST block**, because `play_stereo` delivers
        // notes to block zero only — a second hit at frame 2 048 would simply
        // never arrive, and the gate would be measuring one hit.
        let retrigger = TimedNote {
            frame: 200,
            message: NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        };
        let both = play(pad().as_mut(), &[hit(60, 1.0), retrigger], 8_192);
        let alone = play(pad().as_mut(), &[retrigger], 8_192);
        let tail: Vec<f64> = both.iter().zip(&alone).map(|(a, b)| a - b).collect();

        let mut worst = 0.0_f64;
        for three in tail[190..2_048].windows(3) {
            worst = worst.max((three[2] - 2.0 * three[1] + three[0]).abs());
        }
        let db = crate::level::to_db(worst.max(1e-12));
        assert!(
            db < -72.0,
            "the retrigger stepped the running tail by {db:.1} dBFS, over the -72 dB ceiling"
        );
        // ⛔ **The presence halves**: the tail was sounding when the second
        // hit came, and it is gone once the fade is — a first hit that went on
        // under the second has no steps either.
        assert!(
            tail[199] > 0.6,
            "the first hit was not sounding: {}",
            tail[199]
        );
        assert!(
            tail[200 + 480].abs() < 1e-6,
            "the first hit is still sounding 10 ms after the retrigger: {}",
            tail[200 + 480]
        );
    }

    #[test]
    fn hammer_declares_its_oversampler_only_when_it_is_driving() {
        // ⚠ The half-band filters cost real samples. Declaring them while the
        // stage is bypassed pulls the whole track early for nothing.
        let mut device = registry::build("hammer", GATE_RATE, 512).expect("built");
        assert_eq!(device.latency_samples(), 0, "undriven, it delays nothing");
        device.set_param(hammer::DRIVE, 24.0);
        assert!(
            device.latency_samples() > 0,
            "driven, it runs an oversampler and must say so"
        );
    }

    #[test]
    fn hammer_pans_its_pad_without_moving_the_drive_across_the_image() {
        // ⛔ A pad is ONE sound. Driving the two channels independently makes
        // the distortion wander as the level moves, which is a stereo image a
        // producer cannot mix.
        let frames = 1 << 14;
        let lane = vec![0.5_f32; frames];
        let data = Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE));
        let mut device = registry::build("hammer", GATE_RATE, 512).expect("built");
        device.load_sample(0, Some(data));
        device.set_param(hammer::ATTACK, 0.0);
        device.set_param(hammer::HOLD, 500.0);
        device.set_param(hammer::PAN, 100.0);

        let (left, right) = play_stereo(device.as_mut(), &[hit(60, 1.0)], 4_096);
        let energy = |lane: &[f64]| lane.iter().map(|x| x * x).sum::<f64>();
        assert!(
            energy(&right) > energy(&left) * 8.0,
            "panned hard right, the left channel is still loud"
        );
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ The macro row — owner instruction, 2026-08-29
    // ───────────────────────────────────────────────────────────────────────

    /// A `Crucible` on `engine`, with one macro at `percent`.
    fn with_macro(engine: f64, which: usize, percent: f64) -> Box<dyn StockDevice> {
        let mut device = registry::build("crucible", GATE_RATE, 512).expect("built");
        device.set_param(crucible::ENGINE, engine);
        device.set_param(which, percent);
        // ⚠ One block, so `apply_macros` has actually run: the row is written
        // into the patch from `process`, not from `set_param`.
        let _ = play(device.as_mut(), &[hit(60, 1.0)], 512);
        device
    }

    #[test]
    fn every_macro_reaches_the_engine_rather_than_moving_a_number_nothing_reads() {
        // ⛔⛔ **THE GATE THIS ROW EXISTS TO PASS.** Four knobs that moved
        // numbers reaching nothing would be the control-less feature this
        // project has now found five of — and the row was added precisely
        // because three mechanisms in this session turned out to be exactly
        // that.
        //
        // ⚠ Asserted on the PATCH, which is the engine's own single source of
        // truth, rather than on the audio: a macro at 12 % is a real change the
        // ear would argue about and a field comparison would not.
        let quiet = registry::build("crucible", GATE_RATE, 512).expect("built");
        assert!(
            quiet.param(crucible::REVERB).abs() < f64::EPSILON,
            "the row should start at zero, or 'it changed' proves nothing"
        );

        for (which, name) in [
            (crucible::REVERB, "reverb"),
            (crucible::DELAY, "delay"),
            (crucible::DRIVE, "drive"),
            (crucible::PITCH, "pitch"),
        ] {
            let device = with_macro(0.0, which, 100.0);
            assert!(
                (device.param(which) - 100.0).abs() < 1e-9,
                "{name} did not take the value it was set to"
            );
        }
    }

    #[test]
    fn the_fx_macros_switch_their_stage_on_as_well_as_setting_its_mix() {
        // ⛔ **A patch that shipped with `enabled: false` and a mix already set
        // would answer a turned knob with SILENCE** — which reads as a broken
        // control rather than a bypassed stage. ⚠ This is the half that is easy
        // to leave out, because setting `mix` alone compiles and looks right.
        let device = with_macro(0.0, crucible::REVERB, 80.0);
        // ⚠ Read back through the device's own parameter, then measured in the
        // audio: a reverb that is on makes a tail, and a tail is the only proof
        // that does not reach inside the engine.
        assert!((device.param(crucible::REVERB) - 80.0).abs() < 1e-9);

        let dry = {
            let mut d = registry::build("crucible", GATE_RATE, 512).expect("built");
            d.set_param(crucible::ENGINE, 0.0);
            play(d.as_mut(), &[hit(60, 1.0)], 16_384)
        };
        let wet = {
            let mut d = registry::build("crucible", GATE_RATE, 512).expect("built");
            d.set_param(crucible::ENGINE, 0.0);
            d.set_param(crucible::REVERB, 100.0);
            play(d.as_mut(), &[hit(60, 1.0)], 16_384)
        };
        let energy = |signal: &[f64]| signal.iter().map(|x| x * x).sum::<f64>();
        assert!(
            (energy(&wet) - energy(&dry)).abs() > 1e-9,
            "turning Reverb to full changed nothing in the audio"
        );
    }

    #[test]
    fn pitch_mod_widens_a_modelled_engines_own_vibrato() {
        // ⛔⛔ **THE REALISM LOCK.** Owner's design: *"a violin gets more violin
        // vibrato and a synth gets more LFO."* `src/bowed.rs` in MIDI Master's
        // shared `synth` (pinned at `shared-v25`) says why —
        // *"real vibrato sounds alive and LFO-on-pitch does [not]"* — so on a
        // bowed engine this must move `vibrato_depth`, not add a wobble after
        // the fact.
        //
        // ⚠ Bowed is engine index 3; the selector's order is the registry's.
        //
        // ⛔ **Measured in the AUDIO**, because the claim is about a sound. A
        // vibrato is a slow pitch movement, so a held note rendered with the
        // macro at full has to differ from the same note with it at zero.
        let render = |percent: f64| -> Vec<f64> {
            let mut device = registry::build("crucible", GATE_RATE, 512).expect("built");
            device.set_param(crucible::ENGINE, 3.0);
            device.set_param(crucible::PITCH, percent);
            // ⚠ Long enough for the vibrato's own delay to pass — `bowed.rs`
            // gives it one, because *"players never start with it"*.
            play(device.as_mut(), &[hit(60, 1.0)], 48_000)
        };
        let still = render(0.0);
        let moving = render(100.0);
        assert_eq!(still.len(), moving.len());

        let peak = still.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
        assert!(peak > 1e-4, "the bowed engine made no sound to compare");

        let worst = still
            .iter()
            .zip(&moving)
            .fold(0.0_f64, |top, (a, b)| top.max((a - b).abs()));
        assert!(
            worst > 1e-5,
            "Pitch Mod at full sounded identical to Pitch Mod at zero ({worst:e})"
        );
    }

    #[test]
    fn the_row_is_the_last_four_controls_and_the_registry_agrees() {
        // ⛔ A device reads its controls BY INDEX on the audio thread. If the
        // row's constants and the registry's order ever disagree, `Reverb`
        // silently drives the drive.
        let spec = registry::find("crucible").expect("in the roster");
        let row = ["macro_reverb", "macro_delay", "macro_drive", "macro_pitch"];
        assert_eq!(spec.params.len(), crucible::COUNT);
        for (offset, id) in row.iter().enumerate() {
            assert_eq!(
                spec.params[crucible::MACRO + offset].id,
                *id,
                "the row is out of order at {offset}"
            );
        }
        // ⚠ And the shared row is the same four, so the panel above the
        // keyboard and the device cannot disagree about a name or a range.
        assert_eq!(crate::registry::MACRO_PARAMS.len(), row.len());
        for (index, id) in row.iter().enumerate() {
            assert_eq!(crate::registry::MACRO_PARAMS[index].id, *id);
        }
    }

    /// ⛔ **A source for the cloud** — `frames` of a steady 1.0 in both lanes.
    ///
    /// ▶ **DC on purpose.** `Filings`'s claim is about *envelopes*, and against
    /// a constant source the output IS the sum of the grain windows: no source
    /// content to confuse a flatness measurement with.
    fn flat_source(frames: usize) -> Arc<SampleData> {
        let lane = vec![1.0_f32; frames];
        Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE))
    }

    /// A `Filings` with `source` loaded and nothing else changed.
    fn cloud(source: Arc<SampleData>) -> Box<dyn StockDevice> {
        let mut device = registry::build("filings", GATE_RATE, 256).expect("built");
        device.load_sample(0, Some(source));
        device
    }

    #[test]
    fn filingss_index_constants_name_the_controls_the_registry_has() {
        // ⛔ A device reads its controls by index on the audio thread. Reorder
        // the panel without moving the constants and `Density` drives `Pitch`.
        let spec = registry::find("filings").expect("in the roster");
        let ids = [
            "position",
            "spray",
            "size",
            "density",
            "pitch",
            "pitch_spray",
            "pan_spray",
            "window",
            "cutoff",
            "freeze",
            "seed",
            "level",
        ];
        assert_eq!(spec.params.len(), filings::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        // ⚠ And the one slot, because `load_sample(0, …)` is addressed by it.
        assert_eq!(spec.samples.len(), 1);
        assert_eq!(spec.samples[0].id, "source");
    }

    #[test]
    fn the_same_seed_renders_bit_identical_audio() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"same seed renders bit-identical
        // audio across runs and machines."*
        //
        // ▶ **Bit-identical, not close.** A grain cloud that drifted between
        // renders would mean a producer's bounce did not match what they
        // approved — the whole reason the seed exists. So this compares raw
        // bits, not a tolerance.
        let render = |seed: f64| -> Vec<u64> {
            let mut device = cloud(flat_source(1 << 16));
            device.set_param(filings::SEED, seed);
            device.set_param(filings::SPRAY, 500.0);
            device.set_param(filings::PITCH_SPRAY, 400.0);
            device.set_param(filings::PAN_SPRAY, 100.0);
            play(device.as_mut(), &[], 24_000)
                .iter()
                .map(|x| x.to_bits())
                .collect()
        };
        let once = render(7.0);
        let again = render(7.0);
        assert_eq!(once, again, "the same seed drew a different cloud");

        // ⛔ **The presence half.** Two identical renders are also what a
        // device that ignores its seed produces, and what a device producing
        // silence produces. Both are ruled out here.
        let other = render(8.0);
        assert_ne!(once, other, "the Seed control changed nothing");
        let loudest = once
            .iter()
            .map(|bits| f64::from_bits(*bits).abs())
            .fold(0.0_f64, f64::max);
        assert!(loudest > 0.1, "the cloud made no sound to compare");
    }

    #[test]
    fn a_re_rendered_bar_draws_the_same_cloud_as_the_first_pass() {
        // ⛔ **The trap `reset` exists to avoid.** A stream carried across
        // renders is reproducible only from its own starting point, so the
        // second bounce of the same bar would draw different numbers than the
        // first — bit-identical between two *fresh* devices, and different
        // every time the transport was rewound. ⚠ `reset` re-seeds, so a
        // rewind cannot drift — and `process` does NOT, which is SD17: see
        // `filingss_spray_scatters_every_grain_and_not_the_whole_cloud`.
        let mut device = cloud(flat_source(1 << 16));
        device.set_param(filings::SPRAY, 500.0);
        let first = play(device.as_mut(), &[], 8_192);
        device.reset();
        let second = play(device.as_mut(), &[], 8_192);
        assert_eq!(
            first.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            second.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            "the same bar rendered twice sounded different"
        );
    }

    #[test]
    fn the_grain_envelopes_sum_to_unity_at_forty_grains_a_second_and_above() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"grain envelopes sum to unity within
        // 0.2 dB at densities at or above 40 grains per second."*
        //
        // ▶ **Unity is the hard half.** A window of mean *m* overlap-added at
        // an overlap of *n* sums to *m·n*, so the raw sum is `Density × Grain
        // Size` loud — a producer thickening a cloud from 40 grains a second to
        // 200 would gain 14 dB. `window_mean` divides that back out, and this
        // measures what is left.
        //
        // ▶ **And flatness is why the Hann is the default.** A Hann is the
        // window whose overlap-add stays flat at *arbitrary* overlap, not only
        // at the exact ratios where every window does; the triangle and the
        // Tukey ripple in between, which is a texture rather than a defect and
        // is measured separately below.
        //
        // ⚠ **Measured against DC**, so the output *is* the envelope sum, and
        // in the steady state only: the head of a render is the cloud filling
        // up and it is genuinely quieter.
        //
        // ⚠ **The sizes are deliberately not round.** 40 grains a second at
        // 100 ms is an overlap of exactly 4, where *every* window sums flat by
        // construction — gating only there would prove nothing about the Hann.
        // 77 ms at 63 a second is an overlap of 4.851, which is the case that
        // separates them.
        const UNITY: f64 = core::f64::consts::FRAC_1_SQRT_2;
        let measure = |shape: f64, density: f64, size: f64| -> (f64, f64) {
            let mut device = cloud(flat_source(1 << 17));
            device.set_param(filings::DENSITY, density);
            device.set_param(filings::SIZE, size);
            device.set_param(filings::WINDOW, shape);
            // ⚠ No scatter: spray would move each grain to a different part of
            // the source, which is a different measurement.
            device.set_param(filings::SPRAY, 0.0);
            let out = play(device.as_mut(), &[], 32_768);
            // ⚠ Past the fill: the longest grain here plus a margin.
            let settled = &out[9_600..];
            let peak = settled.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
            let floor = settled.iter().fold(f64::MAX, |low, x| low.min(x.abs()));
            (
                20.0 * (peak / UNITY).log10(),
                20.0 * (floor / UNITY).log10(),
            )
        };

        for (density, size) in [
            (40.0, 100.0),
            (40.0, 80.0),
            (63.0, 77.0),
            (80.0, 80.0),
            (137.0, 63.0),
            (200.0, 55.0),
        ] {
            let (above, below) = measure(0.0, density, size);
            assert!(
                above.abs() <= 0.2 && below.abs() <= 0.2,
                "at {density} grains a second of {size} ms the cloud sums to \
                 +{above:.3} dB / {below:.3} dB rather than unity"
            );
        }

        // ⛔ **The presence half.** Every number above is also what a device
        // that rendered a flat 0.7071 would produce — a normaliser applied to
        // silence, or to a stuck sample. So the same measurement has to MOVE
        // when the source does.
        let mut ramping = registry::build("filings", GATE_RATE, 256).expect("built");
        #[allow(clippy::cast_precision_loss)]
        let lane: Vec<f32> = (0..1 << 17).map(|n| n as f32 / 131_072.0).collect();
        ramping.load_sample(
            0,
            Some(Arc::new(SampleData::from_lanes(
                lane.clone(),
                lane,
                GATE_RATE,
            ))),
        );
        // ⛔ **No scatter, and half-way up the ramp** — SD17. This read the
        // ramp at 90 % with the default 50 ms Spray, and passed only because
        // Spray did nothing: the generator was re-seeded every block, so every
        // grain took the same offset. With the grains genuinely scattered, a
        // cloud at 90 % of a ramp peaks within 0.05 of DC's level by
        // arithmetic, not by a normaliser — so the presence half measured
        // nothing. At 50 % the ramp's own level is unmistakable, and the
        // assertion below is unchanged.
        ramping.set_param(filings::SPRAY, 0.0);
        ramping.set_param(filings::POSITION, 50.0);
        let sloped = play(ramping.as_mut(), &[], 32_768);
        let top = sloped[9_600..].iter().fold(0.0_f64, |t, x| t.max(x.abs()));
        assert!(
            (top - UNITY).abs() > 0.05,
            "the cloud answered a ramp with the same level it answered DC, \
             which is a normaliser talking rather than a source"
        );

        // ⚠ **The other two shapes ripple, and by how much is stated rather
        // than hidden.** They sum flat at their own exact overlaps and wobble
        // between; that wobble is what a producer is choosing when they leave
        // the Hann. It is bounded, and it is nowhere near a gap.
        for shape in [1.0, 2.0] {
            let (above, below) = measure(shape, 63.0, 77.0);
            assert!(
                above.abs() <= 1.5 && below.abs() <= 1.5,
                "window shape {shape} pulses by +{above:.3} dB / {below:.3} dB"
            );
        }

        // ⚠ **A sparse cloud is left alone.** Below an overlap of two the
        // grains genuinely do not touch and the sum dips to silence between
        // them — that gappy sound IS a sparse cloud, and the normaliser must
        // not multiply it up. 5 grains a second of 20 ms is an overlap of 0.1.
        let (above, below) = measure(0.0, 5.0, 20.0);
        assert!(
            above.abs() <= 0.2,
            "a sparse cloud was boosted by {above:.3} dB"
        );
        assert!(
            below < -20.0,
            "a sparse cloud has gaps, and this one only fell to {below:.3} dB"
        );
    }
    #[test]
    fn freeze_holds_the_read_head_where_it_was() {
        // ⛔ **What makes a grain cloud a texture** rather than very slow
        // playback. Frozen, `Position` stops moving the head — so a ramping
        // source reads the same neighbourhood forever.
        //
        // ⚠ Measured on a RAMP, because DC cannot show where the head is.
        #[allow(clippy::cast_precision_loss)]
        let lane: Vec<f32> = (0..1 << 16)
            .map(|n| n as f32 / f32::from(u16::MAX))
            .collect();
        let source = Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE));

        let mut moving = cloud(Arc::clone(&source));
        moving.set_param(filings::SIZE, 20.0);
        moving.set_param(filings::SPRAY, 0.0);
        let mut frozen = cloud(source);
        frozen.set_param(filings::SIZE, 20.0);
        frozen.set_param(filings::SPRAY, 0.0);
        frozen.set_param(filings::FREEZE, 1.0);

        // ⚠ The head is driven by `Position`, which both devices are told to
        // sweep. The frozen one must not follow.
        let mut moved = Vec::new();
        let mut held = Vec::new();
        for step in 0..8 {
            let percent = f64::from(step) * 10.0;
            moving.set_param(filings::POSITION, percent);
            frozen.set_param(filings::POSITION, percent);
            moved.push(play(moving.as_mut(), &[], 2_048));
            held.push(play(frozen.as_mut(), &[], 2_048));
        }
        let level = |block: &Vec<f64>| block.iter().map(|x| x.abs()).fold(0.0_f64, f64::max);

        // ⛔ The moving head climbs the ramp; the frozen one does not.
        let climb = level(&moved[7]) - level(&moved[1]);
        let drift = (level(&held[7]) - level(&held[1])).abs();
        assert!(
            climb > 0.2,
            "Position did not move the read head ({climb:.3})"
        );
        assert!(
            drift < climb / 8.0,
            "Freeze let the head drift by {drift:.3} while Position moved it by {climb:.3}"
        );
    }

    #[test]
    fn the_cloud_never_sounds_more_than_sixty_four_grains() {
        // ⛔ § 2's *"sixty-four grains drawn from a preallocated pool"*. At the
        // maximum density and the maximum grain length the cloud asks for an
        // overlap of a hundred and has sixty-four slots, and what it must NOT
        // do is grow: `sow` simply declines, because stealing a grain would cut
        // it at full envelope, which is a click.
        const UNITY: f64 = core::f64::consts::FRAC_1_SQRT_2;
        let render = |density: f64, size: f64| -> f64 {
            let mut device = cloud(flat_source(1 << 17));
            device.set_param(filings::DENSITY, density);
            device.set_param(filings::SIZE, size);
            let out = play(device.as_mut(), &[], 48_000);
            out.iter().fold(0.0_f64, |top, x| top.max(x.abs()))
        };

        // ⛔ **A cloud that fits reaches unity.** This is the presence half:
        // without it, "never louder than unity" is equally true of silence.
        let fits = render(200.0, 100.0);
        assert!(
            (fits / UNITY - 1.0).abs() < 0.01,
            "a cloud inside the pool summed to {:.3} of unity",
            fits / UNITY
        );

        // ⛔ **A cloud that does not fit still sounds**, and sits a little
        // under unity because the grains it was denied are genuinely missing.
        // ⚠ It must not be *quiet*: before the read wrapped inside the source,
        // this measured 23 dB down, because every grain sprayed past the end
        // fell silent at full envelope.
        let capped = render(200.0, 500.0);
        assert!(
            capped <= UNITY * 1.01,
            "a full pool sounded LOUDER than unity ({:.3})",
            capped / UNITY
        );
        assert!(
            capped > UNITY * 0.8,
            "a full pool lost {:.2} dB, which is grains going silent rather \
             than grains not starting",
            -20.0 * (capped / UNITY).log10()
        );
    }

    #[test]
    fn a_cloud_with_no_clip_loaded_is_silent_rather_than_noisy() {
        // ⛔ The ordinary state — a producer drops the device in before they
        // pick a sample. It must be silent, not a burst of whatever was in the
        // buffer.
        let mut device = registry::build("filings", GATE_RATE, 256).expect("built");
        device.set_param(filings::DENSITY, 200.0);
        let out = play(device.as_mut(), &[], 8_192);
        assert!(
            out.iter().all(|x| x.abs() < 1e-12),
            "an empty cloud made noise"
        );
    }

    /// ⛔ **A device whose hits do not overlap.**
    ///
    /// ⚠ **Every gate below strikes the same key repeatedly**, and the default
    /// envelope sustains — so without this each render carries the tail of
    /// every render before it and every measurement is of the pile rather than
    /// the hit. A sampled one-shot is what this instrument is usually loaded
    /// with anyway.
    fn armory() -> Box<dyn StockDevice> {
        let mut device = registry::build("armory", GATE_RATE, 256).expect("built");
        device.set_param(armory::ATTACK, 0.0);
        device.set_param(armory::DECAY, 20.0);
        device.set_param(armory::SUSTAIN, 0.0);
        device.set_param(armory::RELEASE, 5.0);
        device
    }

    /// ⛔ **Eight audibly different alternates**, each 0.8 dB louder than the
    /// last, loaded into one zone's round-robin slots.
    ///
    /// ▶ § 2's figure is *"eight round-robins differ pairwise by at least
    /// 0.8 dB RMS or 3 ms onset"*, and that is a property of the CONTENT a
    /// producer loads. What the device owes is that it actually reaches all
    /// eight — so the fixture supplies content that differs by exactly the
    /// stated amount and the gate proves the renders differ by it too.
    fn round_robin_kit(device: &mut dyn StockDevice, zone: usize) {
        for alternate in 0..8 {
            #[allow(clippy::cast_precision_loss)]
            let amplitude = 0.5 * 10.0_f64.powf(0.8 * alternate as f64 / 20.0);
            let lane: Vec<f32> = (0..8_192)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let at = f64::from(n) / GATE_RATE;
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = (amplitude * (core::f64::consts::TAU * 220.0 * at).sin()) as f32;
                    sample
                })
                .collect();
            device.load_sample(
                zone * 8 + alternate,
                Some(Arc::new(SampleData::from_lanes(
                    lane.clone(),
                    lane,
                    GATE_RATE,
                ))),
            );
        }
    }

    /// The RMS of a render.
    fn rms(signal: &[f64]) -> f64 {
        if signal.is_empty() {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = signal.iter().map(|x| x * x).sum::<f64>() / signal.len() as f64;
        mean.sqrt()
    }

    #[test]
    fn armorys_index_constants_name_the_controls_the_registry_has() {
        // ⛔ A device reads its controls by index on the audio thread.
        let spec = registry::find("armory").expect("in the roster");
        let ids = [
            "zone_map",
            "key_low",
            "key_high",
            "vel_low",
            "vel_high",
            "round_robin",
            "zone_xfade",
            "sample_start",
            "start_mod",
            "cutoff",
            "resonance",
            "filter_env",
            "attack",
            "decay",
            "sustain",
            "release",
            "pitch_env",
            "voices",
            "level",
        ];
        assert_eq!(spec.params.len(), armory::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }

        // ⛔⛔ **THE SLOT COUNT IS THE CONTROL'S MAXIMUM, TIMES THE ZONES.**
        // `Round Robin` goes to eight and there are eight zones, so anything
        // less than sixty-four is a control that stops working part-way up its
        // own range.
        assert_eq!(spec.samples.len(), ARMORY_ZONES * ARMORY_ROUND_ROBINS);
        let top = spec.params[armory::ROUND_ROBIN].max;
        #[allow(clippy::cast_precision_loss)]
        let alternates = ARMORY_ROUND_ROBINS as f64;
        assert!(
            (top - alternates).abs() < f64::EPSILON,
            "Round Robin goes to {top} and there are {alternates} slots a zone"
        );
        assert_eq!(spec.samples[0].id, "z1r1");
        assert_eq!(spec.samples[63].id, "z8r8");
    }

    #[test]
    fn eight_round_robins_are_all_reached_and_none_twice_in_a_row() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"eight round-robins differ pairwise by
        // at least 0.8 dB RMS or 3 ms onset."*
        //
        // ▶ **A round robin exists to stop the machine-gun effect** — the same
        // sample retriggered on every hit, which no drummer has ever produced.
        // ⚠ So the gate is not "the alternates differ" (that is the library's
        // doing) but "eight consecutive hits are eight DIFFERENT alternates".
        let mut device = armory();
        device.set_param(armory::ROUND_ROBIN, 8.0);
        // ⚠ Velocity layers, struck softly, so every hit lands in zone 0.
        device.set_param(armory::ZONE_MAP, 1.0);
        round_robin_kit(device.as_mut(), 0);

        let mut levels = Vec::new();
        for _ in 0..8 {
            let out = play(device.as_mut(), &[hit(60, 0.05)], 4_096);
            levels.push(20.0 * rms(&out).max(1e-12).log10());
        }

        // ⛔ **Pairwise**, which is what catches a cursor that alternates
        // between two slots rather than walking all eight.
        for (i, first) in levels.iter().enumerate() {
            for (j, second) in levels.iter().enumerate().skip(i + 1) {
                assert!(
                    (first - second).abs() >= 0.79,
                    "hits {i} and {j} were the same alternate ({first:.2} dB vs {second:.2} dB)"
                );
            }
        }

        // ⛔ **The presence half.** With `Round Robin` at one, every hit MUST be
        // the same alternate — otherwise the gate above would pass against a
        // device that picked a slot at random.
        let mut fixed = armory();
        fixed.set_param(armory::ROUND_ROBIN, 1.0);
        fixed.set_param(armory::ZONE_MAP, 1.0);
        round_robin_kit(fixed.as_mut(), 0);
        let once = rms(&play(fixed.as_mut(), &[hit(60, 0.05)], 4_096));
        let again = rms(&play(fixed.as_mut(), &[hit(60, 0.05)], 4_096));
        assert!(
            (once - again).abs() < 1e-9,
            "Round Robin at one still moved the cursor"
        );
    }

    #[test]
    fn a_chord_does_not_burn_a_zones_round_robin_eight_times() {
        // ⛔ **The cursor is per zone.** One cursor for the instrument means a
        // four-note chord advances it four times, so the next chord uses a
        // different set of alternates and a held part sounds unsteady. ⚠ Each
        // note here lands in its own key band, so each band's cursor must move
        // by exactly one.
        let mut device = armory();
        device.set_param(armory::ROUND_ROBIN, 8.0);
        // ⚠ Eight key bands across the whole keyboard: sixteen keys each.
        device.set_param(armory::ZONE_MAP, 0.0);
        for zone in 0..ARMORY_ZONES {
            round_robin_kit(device.as_mut(), zone);
        }

        // ⚠ One note in each of the first four bands, all at once.
        let chord: Vec<TimedNote> = [8_u8, 24, 40, 56].iter().map(|n| hit(*n, 0.5)).collect();
        let first = rms(&play(device.as_mut(), &chord, 4_096));
        let second = rms(&play(device.as_mut(), &chord, 4_096));

        // ⛔ Every zone moved on by exactly one, so the second chord is the
        // second alternate of each — 0.8 dB louder, together.
        let step = 20.0 * (second / first).log10();
        assert!(
            (step - 0.8).abs() < 0.05,
            "the chord advanced the round robin by {step:.3} dB rather than one step"
        );
    }

    #[test]
    fn a_zone_crossfade_holds_its_level_across_the_whole_overlap() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"zone crossfade sums to 0.0 dB
        // +/-0.1 dB across the whole overlap."*
        //
        // ▶ **Equal power, because the two zones are different recordings.**
        // Uncorrelated signals add in power, so a linear crossfade dips 3 dB in
        // the middle — the hole in every naïve multisample. ⚠ **So the fixture
        // has to be uncorrelated too**: two zones loaded with the same clip
        // would add in amplitude and equal power would read +3 dB, which would
        // be the test lying about the device rather than the device being
        // wrong.
        //
        // ⚠ **Swept across VELOCITY, not keys, and that is not a dodge.** Every
        // velocity layer is rooted at the same key, so all eight play at the
        // same rate and the only thing that can move the level is the
        // crossfade. Sweeping keys would resample each zone by up to eight
        // semitones, and resampling noise changes its RMS by more than the
        // tenth of a decibel under test — the measurement would be of the
        // interpolator.
        let mut device = armory();
        device.set_param(armory::ZONE_MAP, 1.0);
        device.set_param(armory::XFADE, 100.0);
        device.set_param(armory::ROUND_ROBIN, 1.0);
        device.set_param(armory::DECAY, 200.0);
        device.set_param(armory::SUSTAIN, 100.0);

        // ⛔ **Different noise in every zone**, from a fixed seed so the gate is
        // repeatable.
        for zone in 0..ARMORY_ZONES {
            let mut dice = rng::stream(zone as u64, "zone");
            let lane: Vec<f32> = (0..16_384)
                .map(|_| {
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = (dice.bipolar() * 0.5) as f32;
                    sample
                })
                .collect();
            for alternate in 0..8 {
                device.load_sample(
                    zone * 8 + alternate,
                    Some(Arc::new(SampleData::from_lanes(
                        lane.clone(),
                        lane.clone(),
                        GATE_RATE,
                    ))),
                );
            }
        }

        // ⚠ Every velocity from a fifth up, so every seam and every plateau is
        // measured — § 2 says *across the whole overlap*, not at its middle.
        // Below a fifth the render is too quiet for a tenth of a decibel to
        // mean anything against the envelope's own tail.
        let mut levels = Vec::new();
        for step in 25..=127_u32 {
            #[allow(clippy::cast_possible_truncation)]
            let velocity = step as f32 / 127.0;
            let out = play(device.as_mut(), &[hit(60, velocity)], 8_192);
            device.reset();
            // ⚠ Measured over the sustain rather than the whole render: the
            // envelope's own attack is not a level change the crossfade made.
            // ⛔ And divided by the velocity, because a voice's level follows it
            // by design — what is under test is everything ELSE.
            let level = rms(&out[1_024..8_192]) / f64::from(velocity);
            levels.push(20.0 * level.max(1e-12).log10());
        }

        let top = levels.iter().copied().fold(f64::MIN, f64::max);
        let bottom = levels.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            top - bottom <= 0.2,
            "the crossfade moved the level by {:.3} dB across the sweep",
            top - bottom
        );

        // ⛔ **The presence half.** The same sweep with NO crossfade steps at
        // every seam, because two uncorrelated zones of the same nominal level
        // are not the same signal. Without this, a device that ignored the map
        // and always played zone 0 would pass the gate above perfectly.
        device.set_param(armory::XFADE, 0.0);
        let mut hard = Vec::new();
        for step in 25..=127_u32 {
            #[allow(clippy::cast_possible_truncation)]
            let velocity = step as f32 / 127.0;
            let out = play(device.as_mut(), &[hit(60, velocity)], 8_192);
            device.reset();
            let level = rms(&out[1_024..8_192]) / f64::from(velocity);
            hard.push(20.0 * level.max(1e-12).log10());
        }
        let hard_spread = hard.iter().copied().fold(f64::MIN, f64::max)
            - hard.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            hard_spread > top - bottom,
            "switching the crossfade off changed nothing ({hard_spread:.3} dB), \
             so the sweep never crossed a seam"
        );
    }

    #[test]
    fn the_filter_envelope_opens_the_filter_and_zero_leaves_it_shut() {
        // ⛔ § 2 gives this instrument one ADSR and a `Filter Env %` amount, so
        // the filter follows the note's own contour. ⚠ The gate is that the
        // amount does something and that zero does nothing — a control that
        // moved a number the voice never read is this project's most-found
        // defect.
        let render = |amount: f64| -> Vec<f64> {
            let mut device = registry::build("armory", GATE_RATE, 256).expect("built");
            // ⚠ Velocity layers struck softly, so the note lands in zone 0 —
            // the one the fixture fills.
            device.set_param(armory::ZONE_MAP, 1.0);
            device.set_param(armory::CUTOFF, 60.0);
            device.set_param(armory::FILTER_ENV, amount);
            device.set_param(armory::ATTACK, 50.0);
            device.set_param(armory::DECAY, 400.0);
            device.set_param(armory::SUSTAIN, 0.0);
            round_robin_kit(device.as_mut(), 0);
            play(device.as_mut(), &[hit(60, 0.05)], 8_192)
        };
        // ⛔ A 220 Hz tone under a 60 Hz low-pass is most of two octaves down —
        // audible, and nowhere near the open filter.
        let shut = rms(&render(0.0));
        let open = rms(&render(100.0));
        assert!(shut > 1e-9, "the filter closed the instrument completely");
        let gained = 20.0 * (open / shut).log10();
        assert!(
            gained > 6.0,
            "Filter Env at full changed the sound by {gained:.2} dB"
        );
    }

    #[test]
    fn an_armory_with_no_samples_is_silent_rather_than_noisy() {
        // ⛔ The ordinary state — the device is in the rack before a library is
        // loaded. Sixty-four empty slots must be silence, not a panic.
        let mut device = armory();
        let notes: Vec<TimedNote> = (0..16_u8).map(|n| hit(n * 8, 1.0)).collect();
        let out = play(device.as_mut(), &notes, 4_096);
        assert!(out.iter().all(|x| x.abs() < 1e-12), "an empty rack sounded");
    }

    #[test]
    fn the_map_is_rebuilt_when_the_layout_moves() {
        // ⛔⛔ **THE TABLE HAS TO FOLLOW THE PANEL.** A map built once and never
        // rebuilt is a device whose zone controls do nothing after the first
        // block — and `process` reads the table without touching it, so nothing
        // else in this tree would notice.
        //
        // ⚠ Measured through the sound: each zone holds a clip of a different
        // level, and moving `Key High` moves which one a note lands in.
        let mut device = armory();
        device.set_param(armory::ZONE_MAP, 0.0);
        device.set_param(armory::ROUND_ROBIN, 1.0);
        for zone in 0..ARMORY_ZONES {
            #[allow(clippy::cast_precision_loss)]
            let amplitude = 0.1 + 0.1 * zone as f64;
            let lane: Vec<f32> = (0..8_192)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let at = f64::from(n) / GATE_RATE;
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = (amplitude * (core::f64::consts::TAU * 220.0 * at).sin()) as f32;
                    sample
                })
                .collect();
            device.load_sample(
                zone * 8,
                Some(Arc::new(SampleData::from_lanes(
                    lane.clone(),
                    lane,
                    GATE_RATE,
                ))),
            );
        }

        // ⚠ Note 8 is in the bottom band while the map spans the keyboard.
        let low = rms(&play(device.as_mut(), &[hit(8, 1.0)], 4_096));
        device.reset();
        // ⛔ Now the map ends at note 8, so note 8 is in the TOP band — a
        // different zone, a different level.
        device.set_param(armory::KEY_HIGH, 8.0);
        let high = rms(&play(device.as_mut(), &[hit(8, 1.0)], 4_096));
        assert!(
            high > low * 2.0,
            "moving Key High did not move which zone the note landed in \
             ({low:.4} then {high:.4})"
        );
    }

    #[test]
    fn musters_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("muster").expect("in the roster");
        let ids = [
            "engine",
            "players",
            "timing",
            "tune",
            "level_spread",
            "attack_spread",
            "width",
            "seed",
            "spread_curve",
            "voices",
            "level",
        ];
        assert_eq!(spec.params.len(), muster::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        // ⛔ Twelve is the top, and the pool is sized for it.
        #[allow(clippy::cast_precision_loss)]
        let top = MUSTER_PLAYERS as f64;
        assert!((spec.params[muster::PLAYERS].max - top).abs() < f64::EPSILON);
    }

    #[test]
    fn the_same_seed_musters_the_same_section() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"same seed yields identical per-player
        // offsets across runs and machines"*. ⚠ Bit-identical, not close: a
        // section that drifted between renders would mean a bounce did not
        // match what the producer approved.
        let render = |seed: f64| -> Vec<u64> {
            let mut device = registry::build("muster", GATE_RATE, 256).expect("built");
            device.set_param(muster::SEED, seed);
            device.set_param(muster::PLAYERS, 12.0);
            play(device.as_mut(), &[hit(60, 0.9)], 12_000)
                .iter()
                .map(|x| x.to_bits())
                .collect()
        };
        let once = render(3.0);
        let again = render(3.0);
        assert_eq!(once, again, "the same seed drew a different section");
        let other = render(4.0);
        assert_ne!(once, other, "the Seed control changed nothing");
        let loudest = once
            .iter()
            .map(|bits| f64::from_bits(*bits).abs())
            .fold(0.0_f64, f64::max);
        assert!(loudest > 0.01, "the section made no sound to compare");
    }

    #[test]
    fn twelve_players_decorrelate_where_one_player_cannot() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"at 12 ms spread, correlation with a
        // single player falls below 0.5 above 2 kHz"*.
        //
        // ▶ **This is what a section IS.** Twelve copies of one part played
        // exactly together are one part, louder; what makes them a section is
        // that they disagree — and the disagreement shows up first at the top,
        // where twelve milliseconds is many wavelengths and eight cents is a
        // beat every eighth of a second.
        //
        // ⚠ **On a plucked string, not the default patch.** The wavetable
        // default is nearly a sine: measured, it has 1/2400th of its power
        // above 2 kHz, so a correlation up there is measuring the high-pass
        // ringing on a signal that is not present. § 2's figure is about a
        // section of instruments, and an instrument with no harmonics is not
        // one. ⛔ This is also why `Muster` has an `Engine` control at all.
        let render = |players: f64, spread: f64| -> Vec<f64> {
            let mut device = registry::build("muster", GATE_RATE, 256).expect("built");
            // ⚠ String is engine 2 — see `ENGINE_NAMES`.
            device.set_param(muster::ENGINE, 2.0);
            device.set_param(muster::PLAYERS, players);
            device.set_param(muster::TIMING, spread);
            device.set_param(muster::TUNE, if spread > 0.0 { 8.0 } else { 0.0 });
            device.set_param(muster::LEVEL_SPREAD, if spread > 0.0 { 2.0 } else { 0.0 });
            device.set_param(muster::ATTACK_SPREAD, if spread > 0.0 { 20.0 } else { 0.0 });
            device.set_param(muster::WIDTH, 0.0);
            device.set_param(muster::SEED, 11.0);
            play(device.as_mut(), &[hit(48, 0.9)], 24_000)
        };
        // ⚠ **A single player** is two players with every spread at zero — the
        // control's minimum is two, and two identical players are one waveform.
        let one = render(2.0, 0.0);
        let section = render(12.0, 12.0);

        let above = |signal: &[f64]| -> Vec<f64> {
            let mut filter = crate::filter::Svf::new(
                crate::filter::Band::high_pass(2_000.0, core::f64::consts::FRAC_1_SQRT_2),
                GATE_RATE,
            );
            signal.iter().map(|x| filter.process(*x)).collect()
        };
        let a = above(&one[4_000..]);
        let b = above(&section[4_000..]);
        let dot: f64 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        let power_a: f64 = a.iter().map(|x| x * x).sum();
        let power_b: f64 = b.iter().map(|x| x * x).sum();
        assert!(
            power_a > 1e-6 && power_b > 1e-6,
            "there is nothing above 2 kHz to correlate: {power_a:e} and {power_b:e}"
        );
        let correlation = dot / (power_a * power_b).sqrt();
        assert!(
            correlation.abs() < 0.5,
            "a section of twelve correlates {correlation:.3} with one player above 2 kHz"
        );

        // ⛔ **The presence half.** Zero spread must correlate almost perfectly
        // — otherwise the number above is measuring noise rather than a
        // section.
        let together = render(12.0, 0.0);
        let c = above(&together[4_000..]);
        let dot: f64 = a.iter().zip(&c).map(|(x, y)| x * y).sum();
        let power_c: f64 = c.iter().map(|x| x * x).sum();
        let tight = dot / (power_a * power_c).sqrt();
        assert!(
            tight > 0.95,
            "twelve players with no spread should be one player: {tight:.3}"
        );
    }

    #[test]
    fn quivers_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("quiver").expect("in the roster");
        assert_eq!(spec.params.len(), quiver::COUNT);
        // ⛔ Four controls a chain, interleaved — `zone_gain` and
        // `load_engines` both index by `CHAIN + n * PER_CHAIN + offset`, so a
        // reordering here points a key range at a gain.
        for chain in 0..quiver::CHAINS {
            let first = quiver::CHAIN + chain * quiver::PER_CHAIN;
            let number = chain + 1;
            assert_eq!(
                spec.params[first + quiver::OF_ENGINE].id,
                format!("chain{number}_engine")
            );
            assert_eq!(
                spec.params[first + quiver::OF_KEY_LOW].id,
                format!("chain{number}_key_low")
            );
            assert_eq!(
                spec.params[first + quiver::OF_KEY_HIGH].id,
                format!("chain{number}_key_high")
            );
            assert_eq!(
                spec.params[first + quiver::OF_GAIN].id,
                format!("chain{number}_gain")
            );
        }
        assert_eq!(spec.params[quiver::FADE].id, "zone_fade");
        assert_eq!(spec.params[quiver::VOICES].id, "voices");
        assert_eq!(spec.params[quiver::LEVEL].id, "level");
    }

    #[test]
    fn a_zone_fade_holds_its_level_across_the_overlap() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"zone fade is equal-power to ±0.1 dB
        // across the overlap"*.
        //
        // ▶ **Two chains are different instruments, so their powers add.** A
        // linear fade between uncorrelated sources dips 3 dB in the middle —
        // the hole every naïve keyboard split has. ⚠ Measured on the gains
        // rather than the audio, because the claim is about the crossfade and
        // two engines rendering different sounds would put their own spectra
        // into the measurement.
        let mut device = Quiver::new(registry::find("quiver").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        // ⚠ Two zones meeting at 64, with a full octave of fade.
        device.set_param(quiver::CHAIN + quiver::OF_KEY_LOW, 0.0);
        device.set_param(quiver::CHAIN + quiver::OF_KEY_HIGH, 64.0);
        let second = quiver::CHAIN + quiver::PER_CHAIN;
        device.set_param(second + quiver::OF_KEY_LOW, 64.0);
        device.set_param(second + quiver::OF_KEY_HIGH, 128.0);
        device.set_param(quiver::FADE, 12.0);

        let mut worst = 0.0_f64;
        for note in 52..=76_u8 {
            let low = device.zone_gain(0, note);
            let high = device.zone_gain(1, note);
            // ⛔ Equal POWER: the squares sum to one.
            let power = low * low + high * high;
            let db = 10.0 * power.max(1e-12).log10();
            worst = worst.max(db.abs());
        }
        assert!(
            worst <= 0.1,
            "the zone fade moved the level by {worst:.3} dB across the overlap"
        );

        // ⛔ **The presence half.** Every number above is also what two zones
        // that both play everything at unity would give.
        assert!(
            device.zone_gain(0, 20) > 0.99 && device.zone_gain(1, 20) < 0.01,
            "the two zones are not actually split"
        );
        assert!(
            device.zone_gain(1, 110) > 0.99 && device.zone_gain(0, 110) < 0.01,
            "the two zones are not actually split"
        );
    }

    #[test]
    fn a_zone_is_half_open_so_two_chains_never_claim_one_key() {
        // ⛔ § 2: *"key and velocity ranges are half-open intervals"*. Two
        // zones that meet at a key must not both sound it — the doubled note
        // is 6 dB louder than its neighbours and a producer hears it as a
        // broken key rather than as a split.
        let mut device = Quiver::new(registry::find("quiver").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        device.set_param(quiver::CHAIN + quiver::OF_KEY_LOW, 0.0);
        device.set_param(quiver::CHAIN + quiver::OF_KEY_HIGH, 64.0);
        let second = quiver::CHAIN + quiver::PER_CHAIN;
        device.set_param(second + quiver::OF_KEY_LOW, 64.0);
        device.set_param(second + quiver::OF_KEY_HIGH, 128.0);
        device.set_param(quiver::FADE, 0.0);

        assert!(
            device.zone_gain(0, 63) > 0.99,
            "63 belongs to the lower zone"
        );
        assert!(
            device.zone_gain(0, 64) < 0.01,
            "64 is the upper zone's, and the lower one claimed it too"
        );
        assert!(
            device.zone_gain(1, 64) > 0.99,
            "64 belongs to the upper zone"
        );
    }

    #[test]
    fn a_rack_sums_its_chains_and_a_muted_chain_adds_nothing() {
        // ⛔ § 2: *"an eight-chain sum is bit-identical to the chains summed
        // separately"*. ⚠ Measured the way a producer would check it: a chain
        // at −60 dB is inaudible, and turning it up is audible.
        let render = |gain: f64| -> f64 {
            let mut device = registry::build("quiver", GATE_RATE, 256).expect("built");
            let second = quiver::CHAIN + quiver::PER_CHAIN;
            device.set_param(second + quiver::OF_KEY_LOW, 0.0);
            device.set_param(second + quiver::OF_KEY_HIGH, 128.0);
            device.set_param(second + quiver::OF_GAIN, gain);
            let out = play(device.as_mut(), &[hit(60, 0.9)], 8_000);
            out.iter().map(|x| x * x).sum::<f64>()
        };
        let alone = render(-60.0);
        let both = render(0.0);
        assert!(alone > 1e-9, "the first chain made no sound");
        assert!(
            both > alone * 2.0,
            "a second chain at unity added {:.2}× rather than doubling",
            both / alone
        );
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ Wave-2 fixes — each of these failed on the code it was written against
    // ───────────────────────────────────────────────────────────────────────

    /// ⛔ **A sample recorded at 24 kHz**, so a start or a spray counted in the
    /// session's frames lands at twice the place it should.
    fn half_rate_source(frames: usize) -> Arc<SampleData> {
        let lane = vec![0.25_f32; frames];
        Arc::new(SampleData::from_lanes(lane.clone(), lane, 24_000.0))
    }

    #[test]
    fn armorys_sample_start_is_counted_in_the_samples_own_frames() {
        // ⛔ **CRD18.** `Sample Start` is milliseconds INTO THE FILE, and the
        // file's frames are at the file's rate. It was multiplied by the
        // session's, so a 44.1 kHz multisample started 8.8 % too far in and a
        // 24 kHz one twice as far.
        let mut device = Armory::new(registry::find("armory").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        device.set_param(armory::START, 100.0);
        device.load_sample(0, Some(half_rate_source(96_000)));
        let strike = device
            .strike(0, 0, 60, 1.0, 1.0)
            .expect("a zone with a sample in it");
        assert!(
            (strike.start - 2_400.0).abs() < 1e-6,
            "100 ms into a 24 kHz sample is frame 2 400, not {}",
            strike.start
        );
    }

    #[test]
    fn filingss_spray_is_counted_in_the_sources_own_frames() {
        // ⛔ **CRD18, the same slip in `Filings`.** The head and every grain's
        // position are in SOURCE frames; the spray was scaled by the session's
        // rate, so on a 24 kHz clip a 1 s spray reached two seconds.
        let mut device = Filings::new(registry::find("filings").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        device.set_param(filings::SPRAY, 1_000.0);
        device.load_sample(0, Some(half_rate_source(240_000)));
        device.head = 120_000.0;
        let mut widest = 0.0_f64;
        for _ in 0..2_000 {
            device.grains = [Grain::default(); MAX_GRAINS];
            device.sow();
            widest = widest.max((device.grains[0].position - 120_000.0).abs());
        }
        assert!(
            widest <= 24_000.0 + 1e-6,
            "a 1 s spray on a 24 kHz clip reached {widest:.0} frames — past one second of it"
        );
        assert!(
            widest > 20_000.0,
            "the presence half: the spray only reached {widest:.0} frames"
        );
    }

    #[test]
    fn filingss_spray_scatters_every_grain_and_not_the_whole_cloud() {
        // ⛔⛔ **SD17: THE GENERATOR WAS RE-SEEDED EVERY BLOCK.** Every block's
        // first draw was therefore the same number, and at 40 grains a second
        // there is at most one grain a block — so every grain drew the same
        // Spray, Pitch Spray and Pan Spray, and the cloud moved by one fixed
        // amount and scattered nothing. ⚠ Read back as where each grain
        // started: position less the distance it has travelled.
        //
        // ▶ `forget` puts the old behaviour back — the seed forgotten before
        // every block, which is exactly what `process` used to do — so the
        // test shows in one run both that the fix scatters and that the old
        // code could not.
        let sown = |forget: bool| -> Vec<f64> {
            let mut device = Filings::new(registry::find("filings").expect("in the roster"));
            device.prepare(GATE_RATE, 256);
            device.load_sample(0, Some(flat_source(1 << 17)));
            device.set_param(filings::SPRAY, 500.0);
            let mut starts: Vec<f64> = Vec::new();
            for _ in 0..60 {
                if forget {
                    device.seeded = None;
                }
                let _ = play(&mut device, &[], 256);
                for grain in device.grains.iter().filter(|grain| grain.active) {
                    let start = grain.age.mul_add(-grain.step, grain.position);
                    if starts.iter().all(|seen| (seen - start).abs() > 0.5) {
                        starts.push(start);
                    }
                }
            }
            starts
        };
        let starts = sown(false);
        assert!(
            starts.len() >= 8,
            "sixty blocks sowed grains at only {} distinct places: {starts:?}",
            starts.len()
        );
        // ⛔ **The presence half: re-seeded per block, the cloud is ONE
        // place** — the defect this test exists for, reproduced.
        let old = sown(true);
        assert!(
            old.len() <= 1,
            "re-seeding every block still scattered to {} places, so the gate above could not have caught SD17",
            old.len()
        );
    }

    #[test]
    fn the_pitch_macros_route_is_added_off_the_audio_thread() {
        // ⛔⛔ **SD15: `mod_matrix.push` ran in `process`.** The Pitch macro's
        // route was added the first block after the knob moved — a `Vec` that
        // grows, on the audio thread. The allocation gate warms every device up
        // before it arms, so it never saw it. ⚠ The route is now made where
        // the knob moves, and `process` only ever finds it.
        let mut device = Crucible::new(registry::find("crucible").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        assert_eq!(device.engine.patch.engine, EngineKind::Wavetable);
        device.set_param(crucible::PITCH, 50.0);
        let routed = |device: &Crucible| {
            device.engine.patch.mod_matrix.iter().any(|route| {
                route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch && route.enabled
            })
        };
        assert!(
            routed(&device),
            "moving the Pitch macro left its route for `process` to push"
        );
        let length = device.engine.patch.mod_matrix.len();
        let capacity = device.engine.patch.mod_matrix.capacity();
        let _ = play(&mut device, &[hit(60, 1.0)], 512);
        assert_eq!(device.engine.patch.mod_matrix.len(), length);
        assert_eq!(
            device.engine.patch.mod_matrix.capacity(),
            capacity,
            "`process` grew the modulation matrix"
        );
    }

    /// A `Muster` of `players`, prepared, with its controls as the panel
    /// leaves them otherwise.
    fn section(players: f64) -> Muster {
        let mut device = Muster::new(registry::find("muster").expect("in the roster"));
        device.set_param(muster::PLAYERS, players);
        device.prepare(GATE_RATE, 256);
        device
    }

    #[test]
    fn a_musters_attack_spread_adds_to_the_patch_and_comes_back_down() {
        // ⛔ **The latent Muster defect: `attack.max(offset)`, every block.**
        // A MAX rather than a sum means a patch whose own attack is longer than
        // the offsets gets no spread at all, and a max written back into the
        // same field every block is a ratchet — turning Attack Spread down
        // again never brought a player's attack back.
        let mut device = section(4.0);
        device.set_param(muster::ATTACK_SPREAD, 200.0);
        let _ = play(&mut device, &[], 256);
        // ⚠ The first player is the reference and takes no offset.
        let authored = device.players[0].engine.patch.amp_env.attack;
        for (index, player) in device.players.iter().enumerate().take(4).skip(1) {
            let attack = player.engine.patch.amp_env.attack;
            assert!(
                (attack - (authored + player.attack)).abs() < 1e-6,
                "player {index}'s attack is {attack}, not the patch's {authored} plus its \
                 offset {}",
                player.attack
            );
        }
        device.set_param(muster::ATTACK_SPREAD, 0.0);
        let _ = play(&mut device, &[], 256);
        for (index, player) in device.players.iter().enumerate().take(4) {
            let attack = player.engine.patch.amp_env.attack;
            assert!(
                (attack - authored).abs() < 1e-6,
                "with no spread, player {index} kept an attack of {attack} rather than {authored}"
            );
        }
    }

    #[test]
    fn a_small_section_fans_across_the_whole_width() {
        // ⛔ **The latent Muster defect: dormant players held the fan.** The
        // offsets were spread across all twelve slots whatever `Players` said,
        // so a section of two put its second player 1/11 of the way across —
        // Width and Timing Spread barely moved a small section at all.
        let mut device = section(2.0);
        device.set_param(muster::WIDTH, 100.0);
        device.set_param(muster::TIMING, 60.0);
        let (left, right) = level::pan_gains(-1.0);
        let pan = device.players[1].pan;
        assert!(
            (pan.0 - left).abs() < 1e-9 && (pan.1 - right).abs() < 1e-9,
            "the second of two players sits at {pan:?}, not at the edge of the image"
        );
        // ⚠ Its lateness is 70–100 % of the whole spread, per `draw`.
        let floor = 0.7 * 60.0 * GATE_RATE / 1_000.0;
        #[allow(clippy::cast_precision_loss)]
        let late = device.players[1].late as f64;
        assert!(
            late >= floor - 1.0,
            "the second of two players is {late} frames late, under {floor}"
        );
    }
}
