//! A single polyphonic voice: two wavetable oscillators, sub, noise, two
//! envelopes, two LFOs, and a stereo filter, tied together by the modulation
//! matrix.

use crate::character_fx::DcBlock;
use crate::envelope::Adsr;
use crate::filter::Svf;
use crate::lfo::Lfo;
use crate::modulation::{ModBus, ModDest, ModSource};
use crate::noise::Noise;
use crate::note::{note_to_hz, semitones_to_ratio};
use crate::oscillator::{OscRender, WtOsc};
use crate::patch::{Patch, SubShape};
use crate::rng::Rng;
use crate::wavetable::WavetableSet;
use core::f32::consts::PI;

/// Live performance context shared by all voices.
#[derive(Copy, Clone)]
pub struct VoiceContext {
    pub mod_wheel: f32,  // 0..1
    pub pitch_bend: f32, // semitones
}

impl Default for VoiceContext {
    fn default() -> Self {
        VoiceContext {
            mod_wheel: 0.0,
            pitch_bend: 0.0,
        }
    }
}

pub struct Voice {
    pub active: bool,
    pub note: u8,
    pub age: u64, // for stealing (lower = older)

    velocity: f32,
    current_note: f32,
    target_note: f32,
    random_const: f32,

    osc_a: WtOsc,
    osc_b: WtOsc,
    sub_phase: f32,
    noise: Noise,
    rng: Rng,
    /// Built lazily for whichever modelled engine the patch selects, and rebuilt
    /// only when the engine changes (never inside `render`).
    model: Option<crate::model_voice::ModelVoice>,
    /// Where the wheel was when this voice was struck, in semitones.
    ///
    /// ⛔⛔ **A MODELLED ENGINE IS TOLD ITS PITCH ONCE, AT `note_on`.** So the
    /// bend has to arrive twice: folded into the struck frequency, and then as
    /// a *relative* ratio for every move after that. Keeping the strike value
    /// here is what makes the second one relative — without it, a wheel held at
    /// +2 when the key went down would bend the note to +4 the moment it
    /// twitched.
    bend_at_strike: f32,
    /// The wheel position the model has already been told about, so an
    /// untouched wheel costs nothing.
    ///
    /// ⛔ **This is the guard that keeps the offline render bit-identical.**
    /// `pack.rs` bakes and gates 2,729,088 presets on level and fingerprint and
    /// never bends; with this equal to `bend_at_strike`, `set_bend` is not
    /// called at all and not one coefficient moves.
    bend_told: f32,
    /// Set by [`Self::silence`] and cleared at the next strike.
    ///
    /// ⛔⛔ **A PANIC HAS TO BE ABLE TO OVERRIDE "LET THE MODEL RING".** The
    /// `env_gain` line below pins the amp envelope at unity for as long as a
    /// modelled engine reports itself active — which is right for a key
    /// release, because a church bell should outlive its envelope — and it is
    /// exactly what made an all-notes-off unable to stop one. Measured: a
    /// second after a panic, `Signature` was still at 100% of its playing
    /// level, `Impact` at 10%, `WorldPerc` at 8%.
    panicking: bool,

    amp_env: Adsr,
    mod_env: Adsr,
    lfo1: Lfo,
    lfo2: Lfo,
    filt_l: Svf,
    filt_r: Svf,
    /// ⛔⛔ **THE OSCILLATOR'S DC, REMOVED WHERE IT IS MADE.**
    ///
    /// ▶ Found 2026-09-05 by measuring the baked one-shots: *Current Pad* sat at
    /// **−0.262**, thirteen more of the 1,648 were within 0.1 of it, and 94 were
    /// past 0.05. ⛔ **All fourteen of the worst are `WarpMode::Bend` below
    /// 0.5** — checked one by one, not inferred from the first.
    ///
    /// ⚠ **And across every wave, not only the symmetric ones**: SINE, TRIANGLE,
    /// SAW, SQUARE, DIGITAL, VOX and HARMONIC are all in that fourteen. Bend is
    /// a *phase skew* — at `warp_amt: 0.25` the pivot lands at 0.255, so the
    /// first half of the table is read in a quarter of the cycle and the second
    /// half in three quarters. Whatever the shape, one part of it now lasts
    /// three times as long as the other, and the mean walks off zero **by
    /// construction**. ▶ This is not a bug in Bend; it is what a duty-cycle warp
    /// does, and it is why hardware puts a blocker after the oscillator.
    ///
    /// ⛔ **A lowpass does not remove it.** `Svf` in `LowPass` has unity gain at
    /// DC, so the offset walks straight through the filter and into the amp.
    /// Hence: after the filter, before the amp.
    ///
    /// ⚠ **The 10 Hz corner is transparent, and that is measured rather than
    /// asserted.** The one-pole's magnitude response at 44.1 kHz:
    ///
    /// | 20 Hz | 27.5 Hz (A0) | 41.2 Hz (low E) | 55 Hz | 110 Hz |
    /// |---|---|---|---|---|
    /// | −0.96 dB | −0.53 dB | −0.24 dB | −0.14 dB | −0.03 dB |
    ///
    /// So the lowest note on a piano loses half a decibel and a bass guitar's
    /// bottom string loses a quarter of one. ▶ `blocking_dc_does_not_cost_the
    /// _note_its_level` is the gate that keeps it that way.
    filt_dc_l: DcBlock,
    filt_dc_r: DcBlock,
    /// The seed this voice was built with, so [`Self::forget`] can rewind to it.
    ///
    /// ⛔ **Without it `reset` did not reset.** `note_on` draws from `rng` for
    /// `random_const` and for every oscillator's start phase, so each render began
    /// its voices at a different phase — and for a wide unison that decides how much
    /// they cancel. The same preset measured 0.0032, 0.0015 and 0.0012 on three
    /// consecutive renders of one engine.
    seed: u64,

    sample_rate: f32,
    bus: ModBus,
}

impl Voice {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        Voice {
            active: false,
            note: 0,
            age: 0,
            velocity: 0.0,
            current_note: 60.0,
            target_note: 60.0,
            random_const: 0.0,
            osc_a: WtOsc::default(),
            osc_b: WtOsc::default(),
            sub_phase: 0.0,
            noise: Noise::default(),
            rng: Rng::new(seed),
            seed,
            model: None,
            bend_at_strike: 0.0,
            bend_told: 0.0,
            panicking: false,
            amp_env: Adsr::new(sample_rate),
            mod_env: Adsr::new(sample_rate),
            lfo1: Lfo::new(sample_rate),
            lfo2: Lfo::new(sample_rate),
            filt_l: Svf::default(),
            filt_r: Svf::default(),
            filt_dc_l: DcBlock::new(sample_rate),
            filt_dc_r: DcBlock::new(sample_rate),
            sample_rate,
            bus: ModBus::default(),
        }
    }

    /// Forget everything the previous note left in this voice.
    ///
    /// ⛔⛔ **THE DC BLOCKERS WERE SURVIVING `SynthEngine::reset`, AND THEY HOLD
    /// UNBOUNDED STATE** (found 2026-09-06). That function rebuilt the delay and the
    /// reverb and then only cleared `active` on each voice, while `filt_dc_l` and
    /// `filt_dc_r` were rebuilt solely in [`Self::set_sample_rate`] — so a blocker
    /// carried the tail of one sound into the start of the next. Measured on the same
    /// preset with the same code, the only difference being one preceding render:
    /// `TxFrayedHalo` 0.0032 → 0.0015, `TxFrozenCloud` 0.0114 → 0.0029.
    ///
    /// ⚠ **A producer feels this, not just a test.** Clicking down the browser
    /// auditions each preset through the residue of the one before it.
    ///
    /// ⚠ **Deliberately narrow.** This clears the state that measurably carried;
    /// the oscillators re-seed their phases in `note_on` and the envelopes restart
    /// there. If anything else is ever shown to survive, it belongs here too.
    pub fn forget(&mut self) {
        self.active = false;
        self.filt_dc_l = DcBlock::new(self.sample_rate);
        self.filt_dc_r = DcBlock::new(self.sample_rate);
    }

    /// Start this voice's randomness from `seed`.
    ///
    /// ⛔⛔ **THE RNG IS THE NOISE SOURCE AS WELL AS THE START PHASE**, so this is
    /// what decides whether two renders are the same sound. Seeding every voice from
    /// one constant made `Snare` and `Rimshot` identical files — a noise-driven drum
    /// is mostly its noise. Seeding from the *preset* instead gives both properties
    /// the gates need: the same preset renders reproducibly, and two different presets
    /// do not collide.
    ///
    /// ⚠ **Each voice in the pool gets its own stream**, or a chord would play the
    /// same noise four times and a wide unison would stack identical phases.
    pub fn seed_from(&mut self, seed: u64) {
        self.seed = seed;
        self.rng = Rng::new(seed);
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        // ⚠ **The corner is defined in Hz**, so the coefficient has to be
        // recomputed or a session opened at 96 kHz blocks at 5 Hz instead of 10.
        self.filt_dc_l = DcBlock::new(sr);
        self.filt_dc_r = DcBlock::new(sr);
        self.amp_env.set_sample_rate(sr);
        self.mod_env.set_sample_rate(sr);
        self.lfo1.set_sample_rate(sr);
        self.lfo2.set_sample_rate(sr);
    }

    /// ⛔⛔ **MAKE THIS VOICE READY FOR `patch`'s ENGINE WITHOUT SOUNDING IT.**
    ///
    /// ▶ `note_on` builds the modelled voice on demand, and on demand means
    /// *in the render callback*. A pool of sixteen voices allocates the first
    /// time each one is claimed, so a producer playing a ninth note allocates
    /// on the audio thread — invisible in a test that only ever plays one.
    ///
    /// ⚠ Call it whenever the engine is selected, from wherever selecting
    /// happens; in Ronin that is `Crucible::set_param`, which runs on the
    /// thread that builds the render graph.
    pub fn prime(&mut self, patch: &Patch) {
        if !patch.engine.is_modelled() {
            return;
        }
        let needs_build = self
            .model
            .as_ref()
            .map_or(true, |m| m.engine() != patch.engine);
        if needs_build {
            self.model = crate::model_voice::ModelVoice::new(patch.engine, self.sample_rate);
        }
        if let Some(model) = &mut self.model {
            model.prime(&patch.model, &mut self.rng);
        }
    }

    pub fn note_on(
        &mut self,
        note: u8,
        velocity: f32,
        patch: &Patch,
        age: u64,
        glide: bool,
        bend_semitones: f32,
    ) {
        self.note = note;
        self.velocity = velocity;
        self.age = age;
        self.target_note = note as f32;
        if !glide || !self.active {
            self.current_note = note as f32;
        }
        self.active = true;
        self.random_const = self.rng.bipolar();
        // ⚠ Struck here, so every later move is measured from here. Equal to
        // `bend_told`, so a still wheel never reaches `set_bend`.
        self.bend_at_strike = bend_semitones;
        self.bend_told = bend_semitones;
        self.panicking = false;

        self.osc_a
            .reset_phases(&mut self.rng, patch.osc_a.phase_free);
        self.osc_b
            .reset_phases(&mut self.rng, patch.osc_b.phase_free);
        self.sub_phase = 0.0;
        self.filt_l.reset();
        self.filt_r.reset();

        // Build (or rebuild) the modelled voice if the patch selects one. This is
        // the only place it allocates, and only when the engine actually changes.
        if patch.engine.is_modelled() {
            let needs_build = self
                .model
                .as_ref()
                .map_or(true, |m| m.engine() != patch.engine);
            if needs_build {
                self.model = crate::model_voice::ModelVoice::new(patch.engine, self.sample_rate);
            }
            if let Some(model) = &mut self.model {
                // ⛔⛔ **THE WHEEL IS FOLDED IN HERE, NOT ONLY IN `render`.** A
                // modelled engine derives its whole apparatus — mode
                // frequencies, delay lengths, filter tracking — from the pitch
                // it is handed once. Striking it at the nominal note and
                // bending afterwards would build the instrument in the wrong
                // key and then transpose it, which is a different sound; and
                // for the one engine that cannot retune (Impact) it would mean
                // no bend at all.
                let freq = note_to_hz(note as f32 + patch.osc_a.pitch_semitones() + bend_semitones);
                model.note_on(freq, velocity, &patch.model, &mut self.rng);
            }
        }

        self.amp_env.set_params(
            patch.amp_env.attack,
            patch.amp_env.decay,
            patch.amp_env.sustain,
            patch.amp_env.release,
        );
        self.mod_env.set_params(
            patch.mod_env.attack,
            patch.mod_env.decay,
            patch.mod_env.sustain,
            patch.mod_env.release,
        );
        self.amp_env.note_on();
        self.mod_env.note_on();
        if patch.lfo1.retrig {
            self.lfo1.retrigger(0.0);
        }
        if patch.lfo2.retrig {
            self.lfo2.retrigger(0.0);
        }
    }

    pub fn note_off(&mut self) {
        self.amp_env.note_off();
        self.mod_env.note_off();
        if let Some(model) = &mut self.model {
            model.note_off();
        }
    }

    /// Sounding with its key still down — not released and ringing on.
    pub fn is_held(&self) -> bool {
        self.active && self.amp_env.is_held()
    }

    /// See `PianoParams::repedal`.
    pub fn change_pedal(&mut self) {
        if let Some(model) = &mut self.model {
            model.change_pedal();
        }
    }

    /// Stop this voice, whatever it is playing — the panic path.
    ///
    /// ⛔⛔ **A KEY COMING UP AND A PANIC ARE DIFFERENT QUESTIONS, AND ANSWERING
    /// BOTH WITH `note_off` LEFT A GONG RINGING THROUGH AN ALL-NOTES-OFF.** A
    /// modelled instrument with no damper is *right* to ignore a key release —
    /// nobody stops a tower bell by letting go of the rope — but a panic has to
    /// land. See `ModelVoice::silence`.
    pub fn silence(&mut self) {
        // ⛔ **This is what makes the panic land on EVERY engine, not just the
        // one that can refuse a note-off.** See the field, and `env_gain` in
        // `render`: while it is set, a modelled voice fades on the patch's own
        // amp release like any other, instead of being held at unity for as
        // long as its model says it is ringing.
        self.panicking = true;
        self.amp_env.note_off();
        self.mod_env.note_off();
        if let Some(model) = &mut self.model {
            model.silence();
        }
    }

    pub fn is_finished(&self) -> bool {
        !self.amp_env.is_active()
    }

    /// Render one stereo sample.
    pub fn render(&mut self, patch: &Patch, wts: &WavetableSet, ctx: &VoiceContext) -> (f32, f32) {
        if !self.active {
            return (0.0, 0.0);
        }

        // --- Glide ---
        if (self.current_note - self.target_note).abs() > 1e-4 {
            let rate = if patch.glide > 1e-4 {
                1.0 / (patch.glide * self.sample_rate)
            } else {
                1.0
            };
            self.current_note += (self.target_note - self.current_note) * rate.min(1.0);
        }

        // --- Modulation sources ---
        let amp_env_v = self.amp_env.process();
        let mod_env_v = self.mod_env.process();
        let lfo1_v = self
            .lfo1
            .process(patch.lfo1.rate_hz, patch.lfo1.shape, &mut self.rng);
        let lfo2_v = self
            .lfo2
            .process(patch.lfo2.rate_hz, patch.lfo2.shape, &mut self.rng);

        // A modelled engine carries its own decay — a church bell rings for
        // seconds after the key is released — so the voice must outlive the amp
        // envelope and only retire once the model itself has gone quiet.
        let model_ringing = self
            .model
            .as_ref()
            .map_or(false, |m| patch.engine.is_modelled() && m.is_active());
        // ⚠ **A panicked voice retires with its envelope, not with its
        // model.** Otherwise stopping everything frees no polyphony: the voice
        // is silent (`env_gain` follows the envelope once `panicking` is set)
        // and still held for as long as its bank rings. Nothing audible is cut
        // — the envelope is already at zero by the time this fires.
        if !self.amp_env.is_active() && (!model_ringing || self.panicking) {
            self.active = false;
            return (0.0, 0.0);
        }

        let source_val = |s: ModSource| -> f32 {
            match s {
                ModSource::AmpEnv => amp_env_v,
                ModSource::ModEnv => mod_env_v,
                ModSource::Lfo1 => lfo1_v,
                ModSource::Lfo2 => lfo2_v,
                ModSource::Velocity => self.velocity,
                ModSource::ModWheel => ctx.mod_wheel,
                ModSource::KeyTrack => ((self.current_note - 60.0) / 36.0).clamp(-1.0, 1.0),
                ModSource::Random => self.random_const,
                ModSource::Macro1 => patch.macros[0],
                ModSource::Macro2 => patch.macros[1],
                ModSource::Macro3 => patch.macros[2],
                ModSource::Macro4 => patch.macros[3],
            }
        };

        // --- Accumulate modulation bus ---
        self.bus.clear();
        for route in &patch.mod_matrix {
            if !route.enabled || route.amount.abs() < 1e-6 {
                continue;
            }
            self.bus
                .add(route.dest, source_val(route.source) * route.amount);
        }

        // --- Base pitch ---
        let base_note = self.current_note + ctx.pitch_bend;

        let mut out_l = 0.0f32;
        let mut out_r = 0.0f32;

        if patch.engine.is_modelled() {
            // A modelled engine synthesizes the whole tone itself, so it stands in
            // for the oscillator section. Everything downstream — filter, amp
            // envelope, modulation, FX — still applies, which is what lets a
            // church bell or a bowed cello be shaped like any other patch.
            if let Some(model) = &mut self.model {
                // ⛔⛔ **AND IT IS TOLD ABOUT THE WHEEL, WHICH IT NEVER USED TO
                // BE.** `base_note` above is the whole bend implementation for
                // the wavetable path, and the modelled branch below reads none
                // of it: `render` takes no pitch. So a bell, a guitar, a horn,
                // a voice and a piano all ignored the pitch wheel completely —
                // twelve of the thirteen engines, on a control the product
                // draws above the keyboard.
                //
                // ⚠ **Only when it has moved.** An untouched wheel does not
                // reach `set_bend` at all, which is what keeps `pack.rs`'s
                // 2,729,088 baked presets bit-identical.
                if ctx.pitch_bend != self.bend_told {
                    self.bend_told = ctx.pitch_bend;
                    // Relative to the pitch the voice was struck at, because
                    // that is what the engine's stored base already is.
                    model.set_bend(semitones_to_ratio(ctx.pitch_bend - self.bend_at_strike));
                }
                let s = model.render(&patch.model);
                out_l += s;
                out_r += s;
            }
        } else {
            if patch.osc_a.enabled {
                let (l, r) = self.render_osc(true, patch, wts, base_note);
                out_l += l;
                out_r += r;
            }
            if patch.osc_b.enabled {
                let (l, r) = self.render_osc(false, patch, wts, base_note);
                out_l += l;
                out_r += r;
            }
        }

        // --- Sub oscillator ---
        if patch.sub.enabled {
            let sub_note = base_note + patch.sub.octave as f32 * 12.0;
            let freq = note_to_hz(sub_note);
            let inc = freq / self.sample_rate;
            let s = sub_shape(self.sub_phase, patch.sub.shape);
            self.sub_phase = (self.sub_phase + inc).fract();
            let lvl = (patch.sub.level + self.bus.get(ModDest::SubLevel)).clamp(0.0, 2.0);
            out_l += s * lvl;
            out_r += s * lvl;
        }

        // --- Noise ---
        if patch.noise.enabled {
            let n = self.noise.render(&mut self.rng, patch.noise.color);
            let lvl = (patch.noise.level + self.bus.get(ModDest::NoiseLevel)).clamp(0.0, 2.0);
            out_l += n * lvl;
            out_r += n * lvl;
        }

        // --- Filter ---
        if patch.filter.enabled {
            let mut cutoff = patch.filter.cutoff;
            // Key tracking
            cutoff *= 2.0f32.powf(patch.filter.key_track * (self.current_note - 60.0) / 12.0);
            // Dedicated mod-env sweep
            cutoff *= 2.0f32.powf(patch.filter.env_amount * mod_env_v);
            // Matrix contribution (in octaves, scaled).
            cutoff *= 2.0f32.powf(self.bus.get(ModDest::FilterCutoff) * 8.0);
            cutoff = cutoff.clamp(20.0, self.sample_rate * 0.49);
            let res = (patch.filter.res + self.bus.get(ModDest::FilterRes)).clamp(0.0, 1.0);
            out_l = self.filt_l.process(
                out_l,
                cutoff,
                res,
                patch.filter.drive,
                self.sample_rate,
                patch.filter.mode,
            );
            out_r = self.filt_r.process(
                out_r,
                cutoff,
                res,
                patch.filter.drive,
                self.sample_rate,
                patch.filter.mode,
            );
        }

        // ⛔⛔ **DC OUT, BEFORE THE AMP** — see `filt_dc_l`.
        //
        // ⚠ **Before the envelope, not after, and the order is the whole point.**
        // After the gain the offset would be *multiplied by the envelope*, so a
        // blocker there would be chasing a moving target and would turn every
        // note-on into a thump it then had to settle. Removing it here means the
        // envelope shapes a wave that already averages zero.
        //
        // ⚠ **Every engine, not only the wavetable one.** A modelled voice that
        // developed an offset would be just as wrong, and one arm is cheaper to
        // reason about than a rule about which engines are trusted.
        out_l = self.filt_dc_l.process(out_l);
        out_r = self.filt_dc_r.process(out_r);

        // --- Amp ---
        // Modelled engines already apply their own velocity response and decay
        // envelope, so the ADSR acts only as a gentle gate over the top; applying
        // it at full strength would flatten the physics we just modelled.
        let vel_gain = if patch.engine.is_modelled() {
            1.0
        } else {
            0.25 + 0.75 * self.velocity
        };
        let env_gain = if patch.engine.is_modelled() && !self.panicking {
            // Follow the envelope while the key is held, but never force the
            // ringing tail to zero faster than the model decays.
            //
            // ⛔ **Unless a panic asked for silence.** Then the envelope wins:
            // a producer who stops everything is not asking to wait out a
            // gong. See `Self::panicking`.
            amp_env_v.max(if model_ringing { 1.0 } else { 0.0 })
        } else {
            amp_env_v
        };
        let trem = (1.0 + self.bus.get(ModDest::Volume)).clamp(0.0, 2.0);
        let gain = env_gain * vel_gain * trem;
        (out_l * gain, out_r * gain)
    }

    fn render_osc(
        &mut self,
        is_a: bool,
        patch: &Patch,
        wts: &WavetableSet,
        base_note: f32,
    ) -> (f32, f32) {
        let op = if is_a { &patch.osc_a } else { &patch.osc_b };
        let (pitch_dest, frame_dest, level_dest, warp_dest) = if is_a {
            (
                ModDest::OscAPitch,
                ModDest::OscAFrame,
                ModDest::OscALevel,
                ModDest::WarpA,
            )
        } else {
            (
                ModDest::OscBPitch,
                ModDest::OscBFrame,
                ModDest::OscBLevel,
                ModDest::WarpB,
            )
        };

        let note = base_note + op.pitch_semitones() + self.bus.get(pitch_dest) * 12.0;
        let freq = note_to_hz(note);
        let wt = wts.get(op.wavetable);
        let frame_pos = ((op.wt_pos + self.bus.get(frame_dest)).clamp(0.0, 1.0))
            * (wt.num_frames.saturating_sub(1)) as f32;
        let level = (op.level + self.bus.get(level_dest)).clamp(0.0, 2.0);
        let warp_amt = (op.warp_amt + self.bus.get(warp_dest)).clamp(0.0, 1.0);

        let render = OscRender {
            freq,
            sample_rate: self.sample_rate,
            frame_pos,
            unison: op.unison,
            detune_cents: op.unison_detune,
            stereo_spread: op.unison_spread,
            warp: op.warp,
            warp_amt,
            level,
            pan: op.pan,
        };
        let osc = if is_a {
            &mut self.osc_a
        } else {
            &mut self.osc_b
        };
        osc.render(wt, &render)
    }
}

/// Naive sub-oscillator shapes. Sub sits an octave or two below the note, so the
/// modest aliasing of the non-sine shapes is inaudible.
#[inline]
fn sub_shape(phase: f32, shape: SubShape) -> f32 {
    match shape {
        SubShape::Sine => (2.0 * PI * phase).sin(),
        SubShape::Triangle => 4.0 * (phase - 0.5).abs() - 1.0,
        SubShape::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        SubShape::Saw => 1.0 - 2.0 * phase,
    }
}
