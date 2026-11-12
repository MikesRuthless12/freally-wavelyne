//! ⛔⛔ **FREALLY HANDSCORE'S VOICE LAYER, AS `Wavelyne Modelled Synth`'S PER-VOICE PATH** —
//! TASK-378 (Handscore's PRD FR-090; its owner's instruction 108: *"the
//! envelopes run on Handscore's own per-voice layer"*).
//!
//! ▶ **What it is.** The shared synth's `SynthEngine` sums its voices before
//! anything outside can touch them, so nothing can shape ONE voice. This is a
//! second pool of the very same `synth::voice::Voice`, on the same patch and the
//! same wavetables, run here so each voice can be shaped by its own envelopes:
//!
//! - **amp** — its level;
//! - **filter** — a two-pole low-pass on the voice, closing up to ten octaves
//!   below 20 kHz;
//! - **pitch** — up to ±24 semitones, told the voice at the control rate;
//! - **pan** — its place in the field, at constant power.
//!
//! Then the engine's own effects in the engine's own order — Pitch Mod, echo,
//! room, the patch's gain, heat, the EQ — so a shaped note sits in the same
//! room as an unshaped one.
//!
//! ⛔ **With every envelope off it IS the engine, bit for bit** —
//! `with_every_envelope_off_it_is_the_engine_bit_for_bit` below, on four
//! factory instruments. That is the proof it is not a sound of its own: it is
//! `Wavelyne Modelled Synth` with hands on each voice.
//!
//! ## ⚠ What changed on the way in, and why
//!
//! - **The Granular envelope stayed behind** (see `crate::contour`).
//! - ⛔ **Pitch Mod joined the chain.** Handscore's strips never ran it; a
//!   patch here may, and a layer without it would make a note sound different
//!   the moment an envelope was switched on.
//! - ⛔ **The track's wheels reach it** (TASK-381): the pitch wheel's bend is
//!   added to the pitch envelope's, and the mod wheel is the voice's own. Mod
//!   wheel and pressure on the Pitch macro need nothing here: they are written
//!   into the patch (`ModelledSynth::apply_macros`), which both paths read.
//!
//! ⛔ **The audio thread allocates nothing here**: every voice is built and
//! primed in [`VoiceLayer::new`] or [`VoiceLayer::prime`], both off it, and
//! every envelope's run is a handful of numbers.

use synth::engine::VOICE_POOL;
use synth::engine_kind::EngineKind;
use synth::fx::{waveshape, Reverb, StereoDelay};
use synth::patch::{EqParams, Patch};
use synth::pitch_fx::PitchFx;
use synth::resonator::Biquad;
use synth::voice::{Voice, VoiceContext};
use synth::wavetable::WavetableSet;

use crate::contour::{EnvRun, Envelope, Strike, Trigger};

/// How many envelopes a voice has: amp, filter, pitch, pan.
pub use crate::contour::ENVELOPES;
/// The amp envelope's place.
pub const AMP: usize = 0;
/// The filter envelope's.
pub const FILTER: usize = 1;
/// The pitch envelope's.
pub const PITCH: usize = 2;
/// The pan envelope's.
pub const PAN: usize = 3;

/// ⛔ How often a voice's filter, pan and bend follow their envelopes, in
/// samples — ⚠ the bend too: a voice retunes its model at each new bend (a
/// string's is dear), and told one every sample the busiest song overran its
/// blocks in Handscore (its `@perf.audio`).
const CONTROL: u32 = 16;
/// The pitch envelope's reach, in semitones each way at full depth.
const PITCH_RANGE: f32 = 24.0;
/// The filter envelope's reach, in octaves below 20 kHz at full depth.
const FILTER_OCTAVES: f32 = 10.0;
/// Below this the layer's output is silence (−120 dB).
const QUIET: f32 = 1e-6;
/// How long a layer with no voice sounding stays below [`QUIET`] before it
/// stops: longer than the shared echo's longest line (4 s).
pub const TAIL_SECONDS: f32 = 4.5;

/// A two-pole low-pass on one channel (a state-variable filter, Butterworth Q).
#[derive(Clone, Copy, Debug, Default)]
struct LowPass {
    ic1: f32,
    ic2: f32,
    /// The coefficients, and the cutoff they were worked out for: again only
    /// when it moves (every [`CONTROL`] samples at most).
    coefficients: [f32; 3],
    for_g: Option<f32>,
}

impl LowPass {
    fn process(&mut self, x: f32, g: f32) -> f32 {
        if self.for_g != Some(g) {
            let k = std::f32::consts::SQRT_2;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            self.coefficients = [a1, a2, g * a2];
            self.for_g = Some(g);
        }
        let [a1, a2, a3] = self.coefficients;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        v2
    }
}

/// What shapes one voice: its envelopes' runs, its filter, its pan, its bend.
#[derive(Clone, Copy, Debug, Default)]
struct Shaped {
    /// Amp, filter, pitch, pan.
    runs: [Option<EnvRun>; ENVELOPES],
    low: [LowPass; 2],
    /// The filter's coefficient, the pan's gains and the bend told the voice,
    /// followed every [`CONTROL`] samples.
    g: f32,
    pan: (f32, f32),
    bend: f32,
    countdown: u32,
    /// The last values, for the control.
    values: [f32; ENVELOPES],
    /// The velocity its note was struck with (a per-bar restart keeps it).
    velocity: f32,
}

/// ⛔ **One `Wavelyne Modelled Synth`'s voice layer.**
pub struct VoiceLayer {
    voices: Vec<Voice>,
    /// The engine its voices were built and primed for (see [`Self::plays`]).
    engine: EngineKind,
    shaped: Vec<Shaped>,
    age: u64,
    /// The latest voice struck (a legato envelope goes on from it).
    latest: Option<usize>,
    pitch_fx: PitchFx,
    delay: StereoDelay,
    reverb: Reverb,
    eq: [[Biquad; 3]; 2],
    eq_for: Option<(EqParams, u32)>,
    sample_rate: f32,
    /// Whether it sounds, or may yet: from a note struck until every voice has
    /// stopped and every tail has died away.
    used: bool,
    /// Samples in a row with no voice sounding and nothing out above
    /// [`QUIET`], and how many of them mean every tail has gone.
    quiet: usize,
    tail: usize,
}

impl VoiceLayer {
    /// ⛔ **Not the audio thread**: every voice built and primed for `patch`
    /// at `sample_rate`.
    #[must_use]
    pub fn new(sample_rate: f32, patch: &Patch) -> Self {
        let voices = (0..VOICE_POOL)
            .map(|i| {
                let mut v = Voice::new(
                    sample_rate,
                    0xE5E1_0000 ^ (i as u64).wrapping_mul(0x9E37_79B9),
                );
                v.prime(patch);
                v
            })
            .collect();
        Self {
            voices,
            engine: patch.engine,
            shaped: vec![Shaped::default(); VOICE_POOL],
            age: 0,
            latest: None,
            pitch_fx: PitchFx::new(sample_rate),
            delay: StereoDelay::new(sample_rate),
            reverb: Reverb::new(sample_rate),
            eq: Default::default(),
            eq_for: None,
            sample_rate,
            used: false,
            quiet: 0,
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            tail: (TAIL_SECONDS * sample_rate) as usize,
        }
    }

    /// ⛔ **Not the audio thread**: every voice built for `patch`'s engine — a
    /// `Wavelyne Modelled Synth` whose Engine control moved calls this where it loads the
    /// engine.
    pub fn prime(&mut self, patch: &Patch) {
        for voice in &mut self.voices {
            voice.prime(patch);
        }
        self.engine = patch.engine;
    }

    /// Every voice's randomness from `seed`, as `SynthEngine::seed_voices`
    /// makes it — so a layer and an engine seeded alike are the same sound.
    pub fn seed_voices(&mut self, seed: u64) {
        for (i, v) in self.voices.iter_mut().enumerate() {
            v.seed_from(seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        }
    }

    /// Whether it sounds, or may yet.
    #[must_use]
    pub fn used(&self) -> bool {
        self.used
    }

    /// ⛔ **Whether it may strike notes on `patch`**: one of the engine its
    /// voices were built for. A voice struck on another engine's patch builds
    /// that engine's model — an allocation on the audio thread.
    #[must_use]
    pub fn plays(&self, patch: &Patch) -> bool {
        patch.engine == self.engine
    }

    /// **Audio thread.** A key struck: a voice (a free one, else the oldest
    /// let go, else the oldest), its envelopes started — or, legato, going on
    /// from the held note's. `wheel` is the pitch wheel's bend, in semitones.
    pub fn note_on(
        &mut self,
        note: u8,
        velocity: f32,
        patch: &Patch,
        envs: &[Envelope; ENVELOPES],
        bpm: f64,
        wheel: f32,
    ) {
        self.used = true;
        self.quiet = 0;
        // A pianist changes the pedal at the next note (the shared engine's
        // rule, on a piano).
        self.change_pedal(patch);
        self.age += 1;
        let budget = patch.voices.clamp(1, VOICE_POOL);
        let free = (0..budget).find(|&i| !self.voices[i].active);
        let oldest = |held: bool| {
            (0..budget)
                .filter(|&i| held || !self.voices[i].is_held())
                .min_by_key(|&i| self.voices[i].age)
        };
        let i = free
            .or_else(|| oldest(false))
            .or_else(|| oldest(true))
            .unwrap_or(0);
        let strike = Strike {
            note,
            velocity,
            sample_rate: self.sample_rate,
            bpm,
        };
        let held = self.latest.filter(|&l| l != i && self.voices[l].is_held());
        let mut shaped = Shaped {
            countdown: 0,
            velocity,
            ..Shaped::default()
        };
        for (k, env) in envs.iter().enumerate() {
            if !env.on {
                continue;
            }
            let legato = env.trigger == Trigger::Legato;
            shaped.runs[k] = Some(match held.and_then(|l| self.shaped[l].runs[k]) {
                Some(other) if legato => EnvRun::legato(env, &strike, &other),
                _ => EnvRun::start(env, &strike),
            });
        }
        self.shaped[i] = shaped;
        self.latest = Some(i);
        let bend = Self::bend(envs, &mut self.shaped[i], false);
        self.voices[i].note_on(
            note,
            velocity,
            patch,
            self.age,
            patch.glide > 1e-4,
            bend + wheel,
        );
    }

    /// **Audio thread.** A key let go: its voices and their envelopes
    /// released.
    pub fn note_off(&mut self, note: u8, envs: &[Envelope; ENVELOPES]) {
        for (v, s) in self.voices.iter_mut().zip(&mut self.shaped) {
            if v.active && v.note == note {
                v.note_off();
                for (run, env) in s.runs.iter_mut().zip(envs) {
                    if let Some(run) = run {
                        run.release(env);
                    }
                }
            }
        }
    }

    /// **Audio thread.** The pedal changed (`NoteMessage::ChangePedal`).
    pub fn change_pedal(&mut self, patch: &Patch) {
        if patch.model.piano.repedal && patch.engine == EngineKind::Piano {
            for v in self.voices.iter_mut().filter(|v| v.active) {
                v.change_pedal();
            }
        }
    }

    /// **Audio thread.** A bar line: every envelope playing per bar from the
    /// top, on each voice whose key is still down, at the velocity its note
    /// was struck with. ⚠ A voice let go is left to ring its release out:
    /// started again, its tail would fall from the shape's start.
    pub fn bar(&mut self, envs: &[Envelope; ENVELOPES], bpm: f64) {
        for (v, s) in self.voices.iter().zip(&mut self.shaped) {
            if !v.is_held() {
                continue;
            }
            for (k, env) in envs.iter().enumerate() {
                if env.on && env.trigger == Trigger::Bar {
                    let strike = Strike {
                        note: v.note,
                        velocity: s.velocity,
                        sample_rate: self.sample_rate,
                        bpm,
                    };
                    s.runs[k] = Some(EnvRun::start(env, &strike));
                }
            }
        }
    }

    /// The pitch envelope's bend now, in semitones (stepped when `step`).
    fn bend(envs: &[Envelope; ENVELOPES], s: &mut Shaped, step: bool) -> f32 {
        let env = &envs[PITCH];
        match (&mut s.runs[PITCH], env.on) {
            (Some(run), true) => {
                if step {
                    s.values[PITCH] = run.step(env);
                }
                s.values[PITCH] * env.depth * PITCH_RANGE
            }
            _ => 0.0,
        }
    }

    /// **Audio thread.** Render into `left`/`right` (written, not added):
    /// every voice shaped by its envelopes, then the patch's effects as the
    /// shared engine runs them. `wheel` is the pitch wheel's bend in
    /// semitones, `mod_wheel` the mod wheel, 0 to 1.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        patch: &Patch,
        wts: &WavetableSet,
        envs: &[Envelope; ENVELOPES],
        wheel: f32,
        mod_wheel: f32,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let eq = patch.fx.eq;
        let flat = eq.is_flat();
        let rate_bits = self.sample_rate.to_bits();
        if !flat && self.eq_for != Some((eq, rate_bits)) {
            let e = eq.clamped();
            for channel in &mut self.eq {
                channel[0].low_shelf(e.low_hz, e.low_db, self.sample_rate);
                channel[1].peaking(e.mid_hz, e.mid_q, e.mid_db, self.sample_rate);
                channel[2].high_shelf(e.high_hz, e.high_db, self.sample_rate);
            }
            self.eq_for = Some((eq, rate_bits));
        }
        let nyquist_g = |octaves: f32, rate: f32| {
            let hz = (20_000.0 * 2f32.powf(-octaves)).clamp(20.0, rate * 0.45);
            (std::f32::consts::PI * hz / rate).tan()
        };
        for (l_out, r_out) in left.iter_mut().zip(right.iter_mut()) {
            let (mut sum_l, mut sum_r) = (0.0f32, 0.0f32);
            let mut sounding = false;
            for (v, s) in self.voices.iter_mut().zip(&mut self.shaped) {
                if !v.active {
                    continue;
                }
                sounding = true;
                // The envelopes, a sample on.
                for (k, env) in envs.iter().enumerate() {
                    if k == PITCH {
                        continue; // the pitch's, stepped by `bend` below
                    }
                    if let Some(run) = &mut s.runs[k] {
                        s.values[k] = run.step(env);
                    }
                }
                // The pitch envelope a sample on; its bend told the voice at
                // the control rate.
                let bend = Self::bend(envs, s, true);
                if s.countdown == 0 {
                    s.countdown = CONTROL;
                    s.bend = bend;
                    if envs[FILTER].on && s.runs[FILTER].is_some() {
                        let depth = envs[FILTER].depth;
                        let closed = if depth >= 0.0 {
                            (1.0 - s.values[FILTER]) * depth
                        } else {
                            s.values[FILTER] * -depth
                        };
                        s.g = nyquist_g(closed * FILTER_OCTAVES, self.sample_rate);
                    }
                    if envs[PAN].on && s.runs[PAN].is_some() {
                        let pan = (s.values[PAN] * envs[PAN].depth).clamp(-1.0, 1.0);
                        let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
                        s.pan = (
                            std::f32::consts::SQRT_2 * angle.cos(),
                            std::f32::consts::SQRT_2 * angle.sin(),
                        );
                    }
                }
                s.countdown -= 1;
                let ctx = VoiceContext {
                    mod_wheel,
                    pitch_bend: s.bend + wheel,
                };
                let (mut l, mut r) = v.render(patch, wts, &ctx);
                if envs[FILTER].on && s.runs[FILTER].is_some() {
                    l = s.low[0].process(l, s.g);
                    r = s.low[1].process(r, s.g);
                }
                if envs[PAN].on && s.runs[PAN].is_some() {
                    l *= s.pan.0;
                    r *= s.pan.1;
                }
                if let (Some(run), true) = (&s.runs[AMP], envs[AMP].on) {
                    let gain = s.values[AMP] * envs[AMP].depth.abs();
                    l *= gain;
                    r *= gain;
                    if run.done(&envs[AMP]) {
                        // The amp envelope has run its course: the voice is
                        // let go of.
                        v.silence();
                    }
                }
                sum_l += l;
                sum_r += r;
            }
            // ⛔ The engine's own chain, in the engine's own order.
            let (pl, pr) = self.pitch_fx.process(sum_l, sum_r, patch.fx.pitch_fx);
            let (dl, dr) = self.delay.process(pl, pr, &patch.fx.delay);
            let (rl, rr) = self.reverb.process(dl, dr, &patch.fx.reverb);
            let gain = patch.master_gain;
            let (hl, hr) = (
                waveshape(rl * gain, patch.fx.drive),
                waveshape(rr * gain, patch.fx.drive),
            );
            if flat {
                *l_out = hl;
                *r_out = hr;
            } else {
                *l_out = self.eq[0].iter_mut().fold(hl, |x, band| band.process(x));
                *r_out = self.eq[1].iter_mut().fold(hr, |x, band| band.process(x));
            }
            if sounding || l_out.abs() >= QUIET || r_out.abs() >= QUIET {
                self.quiet = 0;
            } else {
                self.quiet += 1;
            }
        }
        // ⚠ Gone quiet for good — no voice sounding and every tail died away:
        // the layer stops running until a note is struck on it again.
        if self.quiet >= self.tail {
            self.used = false;
        }
    }

    /// **Audio thread.** Everything stops (the panic): every voice silenced.
    pub fn silence(&mut self) {
        for v in self.voices.iter_mut().filter(|v| v.active) {
            v.silence();
        }
    }

    /// ⛔ **Not the audio thread**: emptied, as `SynthEngine::reset` empties
    /// the engine — every voice forgotten, the effects rebuilt (which
    /// allocates, as the engine's reset does).
    pub fn reset(&mut self) {
        for v in &mut self.voices {
            v.forget();
        }
        self.shaped.fill(Shaped::default());
        self.latest = None;
        self.pitch_fx = PitchFx::new(self.sample_rate);
        self.delay = StereoDelay::new(self.sample_rate);
        self.reverb = Reverb::new(self.sample_rate);
        for channel in &mut self.eq {
            for band in channel {
                band.reset();
            }
        }
        self.used = false;
        self.quiet = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contour::Shape;
    use synth::engine::SynthEngine;

    const RATE: f32 = 48_000.0;

    /// A factory instrument's patch, by the first name that contains `has`.
    fn patch(has: &str) -> Patch {
        let all = crate::secretarium::all();
        let found = all
            .iter()
            .find(|i| i.name.contains(has))
            .unwrap_or_else(|| panic!("no instrument called {has}"));
        crate::secretarium::patch_for(found)
    }

    /// ⛔⛔ **WITH EVERY ENVELOPE OFF IT IS THE ENGINE, BIT FOR BIT** — the
    /// proof the layer adds hands, not a sound. Eight notes held a second and
    /// let go, voices seeded alike, on a wavetable pad, a piano, a plucked
    /// string and a bowed one.
    #[test]
    fn with_every_envelope_off_it_is_the_engine_bit_for_bit() {
        let chord = [48u8, 55, 60, 64, 67, 71, 74, 79];
        for name in ["Warm Pad", "Grand Piano", "Nylon Guitar", "Cello"] {
            let patch = patch(name);
            let mut engine = SynthEngine::new(RATE);
            engine.set_patch(patch.clone());
            engine.prime();
            engine.seed_voices(0x1234);
            let wts = WavetableSet::factory();
            let mut layer = VoiceLayer::new(RATE, &patch);
            layer.seed_voices(0x1234);
            let off = [Envelope::default(); ENVELOPES];
            for &k in &chord {
                engine.note_on(k, 0.8);
                layer.note_on(k, 0.8, &patch, &off, 120.0, 0.0);
            }
            let n = 96_000;
            let (mut el, mut er) = (vec![0.0f32; n], vec![0.0f32; n]);
            let (mut ll, mut lr) = (vec![0.0f32; n], vec![0.0f32; n]);
            let mut at = 0;
            while at < n {
                let end = (at + 128).min(n);
                if at == 48_000 {
                    for &k in &chord {
                        engine.note_off(k);
                        layer.note_off(k, &off);
                    }
                }
                engine.process(&mut el[at..end], &mut er[at..end]);
                layer.render(
                    &patch,
                    &wts,
                    &off,
                    0.0,
                    0.0,
                    &mut ll[at..end],
                    &mut lr[at..end],
                );
                at = end;
            }
            assert!(el.iter().any(|v| v.abs() > 0.01), "{name} made no sound");
            let same = el
                .iter()
                .zip(&ll)
                .chain(er.iter().zip(&lr))
                .all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(
                same,
                "{name}: the layer with every envelope off is not the engine"
            );
        }
    }

    /// ⛔ A layer gone quiet for good stops, and not before every tail has had
    /// its time (Handscore's).
    #[test]
    fn a_layer_gone_quiet_stops_and_not_before_its_tails() {
        let patch = patch("Grand Piano");
        let wts = WavetableSet::factory();
        let mut layer = VoiceLayer::new(RATE, &patch);
        let mut envs = [Envelope::default(); ENVELOPES];
        envs[AMP].on = true;
        envs[AMP].a = Shape::dahdsr(0.0, 5.0, 0.0, 50.0, 0.5, 10.0);
        envs[AMP].b = envs[AMP].a;
        assert!(!layer.used(), "untouched");
        layer.note_on(60, 0.8, &patch, &envs, 120.0, 0.0);
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        let mut blocks = 0usize;
        while layer.used() && blocks < 60 * 48_000 / 512 {
            if blocks == 10 {
                layer.note_off(60, &envs);
            }
            layer.render(&patch, &wts, &envs, 0.0, 0.0, &mut l, &mut r);
            blocks += 1;
        }
        assert!(!layer.used(), "it stopped");
        #[allow(clippy::cast_precision_loss)]
        let seconds = (blocks * 512) as f32 / RATE;
        assert!(seconds >= TAIL_SECONDS, "not before its tails: {seconds} s");
    }

    /// ⛔ Handscore's D9: a bar line starts a per-bar envelope again at the
    /// velocity its note was struck with, and leaves a voice already let go to
    /// ring its release out.
    #[test]
    fn a_bar_keeps_the_velocity_and_lets_a_release_ring_out() {
        let patch = patch("Grand Piano");
        let wts = WavetableSet::factory();
        let mut layer = VoiceLayer::new(RATE, &patch);
        let mut envs = [Envelope::default(); ENVELOPES];
        envs[AMP].on = true;
        envs[AMP].velocity = 1.0;
        envs[AMP].trigger = Trigger::Bar;
        envs[AMP].a = Shape::dahdsr(0.0, 0.0, 0.0, 0.0, 1.0, 500.0);
        envs[AMP].b = envs[AMP].a;
        layer.note_on(60, 0.5, &patch, &envs, 120.0, 0.0);
        let held = layer.latest.expect("a voice");
        layer.note_on(64, 0.8, &patch, &envs, 120.0, 0.0);
        let released = layer.latest.expect("a voice");
        layer.note_off(64, &envs);
        let (mut l, mut r) = (vec![0.0; 64], vec![0.0; 64]);
        layer.render(&patch, &wts, &envs, 0.0, 0.0, &mut l, &mut r);
        let mut falling = layer.shaped[released].runs[AMP].expect("its amp envelope");
        layer.bar(&envs, 120.0);
        let mut again = layer.shaped[held].runs[AMP].expect("started again");
        let top = (0..8).map(|_| again.step(&envs[AMP])).last();
        assert_eq!(top, Some(0.5));
        let mut after = layer.shaped[released].runs[AMP].expect("still running");
        for _ in 0..64 {
            assert_eq!(
                after.step(&envs[AMP]).to_bits(),
                falling.step(&envs[AMP]).to_bits()
            );
        }
    }

    /// ⛔ A moving pitch envelope's bend is told its voice at the control rate,
    /// not every sample (Handscore's: told one a sample, the distortion guitar
    /// with every envelope on overran its blocks).
    #[test]
    fn a_moving_bend_is_told_its_voice_at_the_control_rate() {
        let patch = patch("Nylon Guitar");
        let wts = WavetableSet::factory();
        let mut layer = VoiceLayer::new(RATE, &patch);
        let mut envs = [Envelope::default(); ENVELOPES];
        envs[PITCH].on = true;
        envs[PITCH].depth = 0.5;
        envs[PITCH].a = Shape::dahdsr(0.0, 200.0, 0.0, 0.0, 1.0, 50.0);
        envs[PITCH].b = envs[PITCH].a;
        layer.note_on(40, 0.8, &patch, &envs, 120.0, 0.0);
        let voice = layer.latest.expect("a voice");
        let (mut l, mut r) = ([0.0f32; 1], [0.0f32; 1]);
        let mut told = Vec::with_capacity(256);
        for _ in 0..256 {
            layer.render(&patch, &wts, &envs, 0.0, 0.0, &mut l, &mut r);
            told.push(layer.shaped[voice].bend);
        }
        let changes = told.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(changes > 0, "the bend moves");
        assert!(
            changes <= 256 / CONTROL as usize,
            "{changes} new bends in 256 samples"
        );
    }
}
