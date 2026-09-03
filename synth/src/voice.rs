//! A single polyphonic voice: two wavetable oscillators, sub, noise, two
//! envelopes, two LFOs, and a stereo filter, tied together by the modulation
//! matrix.

use crate::envelope::Adsr;
use crate::filter::Svf;
use crate::lfo::Lfo;
use crate::modulation::{ModBus, ModDest, ModSource};
use crate::noise::Noise;
use crate::note::note_to_hz;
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

    amp_env: Adsr,
    mod_env: Adsr,
    lfo1: Lfo,
    lfo2: Lfo,
    filt_l: Svf,
    filt_r: Svf,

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
            model: None,
            amp_env: Adsr::new(sample_rate),
            mod_env: Adsr::new(sample_rate),
            lfo1: Lfo::new(sample_rate),
            lfo2: Lfo::new(sample_rate),
            filt_l: Svf::default(),
            filt_r: Svf::default(),
            sample_rate,
            bus: ModBus::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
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

    pub fn note_on(&mut self, note: u8, velocity: f32, patch: &Patch, age: u64, glide: bool) {
        self.note = note;
        self.velocity = velocity;
        self.age = age;
        self.target_note = note as f32;
        if !glide || !self.active {
            self.current_note = note as f32;
        }
        self.active = true;
        self.random_const = self.rng.bipolar();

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
                let freq = note_to_hz(note as f32 + patch.osc_a.pitch_semitones());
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
        if !self.amp_env.is_active() && !model_ringing {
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

        // --- Amp ---
        // Modelled engines already apply their own velocity response and decay
        // envelope, so the ADSR acts only as a gentle gate over the top; applying
        // it at full strength would flatten the physics we just modelled.
        let vel_gain = if patch.engine.is_modelled() {
            1.0
        } else {
            0.25 + 0.75 * self.velocity
        };
        let env_gain = if patch.engine.is_modelled() {
            // Follow the envelope while the key is held, but never force the
            // ringing tail to zero faster than the model decays.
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
