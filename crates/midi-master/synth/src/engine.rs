//! Polyphonic synthesizer engine: voice allocation, live control state, master
//! FX chain, and block/offline rendering. This is what the plugin and the
//! sample-pack exporter both drive.

use crate::fx::{waveshape, Reverb, StereoDelay};
use crate::patch::Patch;
use crate::voice::{Voice, VoiceContext};
use crate::wavetable::WavetableSet;
use std::sync::{Arc, OnceLock};

pub const VOICE_POOL: usize = 32;

/// The factory wavetables, built once per process and shared by every engine.
///
/// ⛔ Freally Wavelyne's ask 13 (2026-10-31): `WavetableSet::factory()` is about
/// 115 million `sin()` calls and ~740 FFTs for the same ten tables (5.76 MB), and
/// every `SynthEngine::new` paid it again: 0.5 s per engine on a quiet core, and
/// a 12-player section in Wavelyne paid twelve. The tables are a pure function
/// of the code, so one build is the same bits as twelve. Read-only: no engine
/// writes to them, so one `Arc` serves every thread.
#[must_use]
pub fn factory_wavetables() -> Arc<WavetableSet> {
    static FACTORY: OnceLock<Arc<WavetableSet>> = OnceLock::new();
    FACTORY
        .get_or_init(|| Arc::new(WavetableSet::factory()))
        .clone()
}

pub struct SynthEngine {
    pub patch: Patch,
    pub wts: Arc<WavetableSet>,
    voices: Vec<Voice>,
    sample_rate: f32,
    age_counter: u64,
    ctx: VoiceContext,
    delay: StereoDelay,
    reverb: Reverb,
    /// The per-part tone control, one biquad per band per channel (TASK-202).
    ///
    /// ⛔ **Held by the engine, not by the patch**, because a biquad carries two
    /// samples of state and a `Patch` is copied, swapped under a sounding voice
    /// and sent across a handoff. State that travelled with it would be reset
    /// mid-note by every knob move — the same reason `delay` and `reverb` live
    /// here rather than in `FxParams`.
    eq: [[crate::resonator::Biquad; 3]; 2],
    /// What `eq` was last built for, so it is rebuilt only when it changes.
    ///
    /// ⛔ **Clamped, and compared clamped.** Storing the clamped record while the
    /// guard compared the raw patch never matched an out-of-range number and
    /// rebuilt **every block**, the three-transcendentals-per-band cost the guard
    /// exists to avoid. Storing the raw patch instead fixed that for every number
    /// but `NaN`, which equals nothing, itself included (found by the RC mark,
    /// 2026-11-12). The coefficients are built from the clamped values, so the
    /// clamped values are the honest key: both sides of the guard are clamped.
    eq_for: crate::patch::EqParams,
    /// The sample rate those coefficients were built at.
    ///
    /// ⛔⛔ **A BIQUAD IS BUILT AGAINST A RATE, AND THE RATE IS NOT IN `EqParams`.**
    /// `set_sample_rate` rebuilds the voices, the delay and the reverb; it cannot
    /// rebuild these, because doing the transcendentals on a control-thread call
    /// would pay for an EQ that is flat and will never be used. So the rate joins
    /// the guard instead and `process` rebuilds lazily, where the `!flat` test
    /// already is. Without it, a host moving 48k → 96k with an unchanged patch kept
    /// coefficients computed for 48k and every band landed an octave low — a 6 kHz
    /// shelf acting at 3 kHz. Found by the Freally Wavelyne session, 2026-09-17.
    eq_rate: f32,
    /// The Pitch Mod stage — one per part, after the voices are summed.
    pitch_fx: crate::pitch_fx::PitchFx,
}

/// The host's rate, or 48 kHz when it reports something that is not a rate.
///
/// ⛔⛔ **A NONSENSE RATE ABORTED THE HOST** (found by the RC mark, 2026-11-12).
/// The plugin hands the host's number straight in, and `Shared::set_sample_rate`
/// already lists 0, −48k, `NaN`, ∞ and 1 as numbers a host can report. Below
/// ~41 Hz `cutoff.clamp(20.0, sr * 0.49)` has its bounds crossed, a `NaN` bound
/// panics the same way, and ∞ asks the delay for `usize::MAX` cells; the plugin
/// builds with `panic = "abort"`, so each takes the DAW down. The window holds
/// every module's own clamp, so every real rate renders exactly as before.
fn sane_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() {
        sample_rate.clamp(8_000.0, 768_000.0)
    } else {
        48_000.0
    }
}

impl SynthEngine {
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sane_rate(sample_rate);
        let voices = (0..VOICE_POOL)
            .map(|i| {
                Voice::new(
                    sample_rate,
                    0x51ED_0000 ^ (i as u64).wrapping_mul(0x9E37_79B9),
                )
            })
            .collect();
        SynthEngine {
            patch: Patch::init_sound(),
            wts: factory_wavetables(),
            voices,
            sample_rate,
            age_counter: 0,
            ctx: VoiceContext::default(),
            delay: StereoDelay::new(sample_rate),
            reverb: Reverb::new(sample_rate),
            eq: Default::default(),
            eq_for: crate::patch::EqParams::default(),
            eq_rate: sample_rate,
            pitch_fx: crate::pitch_fx::PitchFx::new(sample_rate),
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sane_rate(sr);
        if (sr - self.sample_rate).abs() < 0.5 {
            return;
        }
        self.sample_rate = sr;
        for v in &mut self.voices {
            v.set_sample_rate(sr);
        }
        self.delay.set_sample_rate(sr);
        self.reverb.set_sample_rate(sr);
        self.pitch_fx = crate::pitch_fx::PitchFx::new(sr);
    }

    pub fn set_patch(&mut self, patch: Patch) {
        self.patch = patch;
    }

    pub fn patch_mut(&mut self) -> &mut Patch {
        &mut self.patch
    }

    pub fn set_mod_wheel(&mut self, v: f32) {
        self.ctx.mod_wheel = v.clamp(0.0, 1.0);
    }

    pub fn set_pitch_bend(&mut self, semitones: f32) {
        self.ctx.pitch_bend = semitones;
    }

    /// Build the tone control's coefficients from the patch (TASK-202).
    ///
    /// ⚠ **`eq` arrives clamped** (`process` clamps it, the one place the numbers
    /// reach a filter), because a `Patch` arrives from a project file, a preset or
    /// a session blob and a non-finite centre frequency would put `NaN` into the
    /// host's output bus.
    fn rebuild_eq(&mut self, eq: crate::patch::EqParams) {
        let rate = self.sample_rate;
        for channel in &mut self.eq {
            channel[0].low_shelf(eq.low_hz, eq.low_db, rate);
            channel[1].peaking(eq.mid_hz, eq.mid_q, eq.mid_db, rate);
            channel[2].high_shelf(eq.high_hz, eq.high_db, rate);
        }
        self.eq_for = eq;
        self.eq_rate = rate;
    }

    /// Whether the tone control's coefficients are out of date for the patch.
    fn eq_needs_rebuild(&self, eq: &crate::patch::EqParams) -> bool {
        *eq != self.eq_for || self.eq_rate != self.sample_rate
    }

    pub fn reset(&mut self) {
        for v in &mut self.voices {
            // ⛔ **`forget`, not `active = false`.** Clearing the flag leaves every
            // filter in the voice holding the last sound — and since 2026-09-05 that
            // includes two DC blockers with unbounded state, which measurably changed
            // the *next* preset's level by up to four times. See `Voice::forget`.
            v.forget();
        }
        self.delay = StereoDelay::new(self.sample_rate);
        self.reverb = Reverb::new(self.sample_rate);
        // ⚠ Rebuilt, not cleared: its seeds start again from the top, so an
        // offline render of the same clip is the same file every time.
        self.pitch_fx = crate::pitch_fx::PitchFx::new(self.sample_rate);
        // ⛔ **The tone control's memory too**, for the reason this function's own
        // comment gives about the DC blockers: two samples of state carried into
        // the next render measurably changed the *next* preset's level.
        for channel in &mut self.eq {
            for band in channel {
                band.reset();
            }
        }
    }

    /// Make every voice's randomness a function of `seed`.
    ///
    /// ⛔⛔ **OFFLINE RENDERING NEEDS TO BE REPRODUCIBLE AND STILL DISTINCT.**
    /// `pack.rs` bakes 2,729,088 presets and gates their level and their
    /// fingerprints; before this, `note_on` advanced each voice's `Rng` and nothing
    /// rewound it, so the same preset rendered a different sound every time — one
    /// texture pad measured 0.0032, then 0.0015, then 0.0012 on three consecutive
    /// renders. Seeding from a constant instead collapsed `Snare` onto `Rimshot`,
    /// because the `Rng` is the noise source too. Seeding from the **preset** is the
    /// only thing that is both stable and unique.
    ///
    /// ⚠ **Voices are offset from each other**, or every note of a chord would carry
    /// the same noise and a unison would stack identical phases.
    ///
    /// ⚠ **Live playing does not call this.** `note_on` still advances each stream,
    /// so successive notes still differ; this is the offline and audition path.
    pub fn seed_voices(&mut self, seed: u64) {
        for (i, v) in self.voices.iter_mut().enumerate() {
            // An odd multiplier, so no two voices ever share a stream.
            v.seed_from(seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    /// ⛔⛔ **BUILD EVERY VOICE'S MODEL FOR THE PATCH'S CURRENT ENGINE.**
    ///
    /// ▶ Without this the pool builds itself one voice at a time, each on the
    /// note that first claims it — which is an allocation in the render
    /// callback on the ninth simultaneous note. ⚠ Wavelyne calls it from
    /// `Crucible::set_param`, off the audio thread;
    /// `no_stock_device_allocates_while_it_is_processing` strikes an
    /// eight-note chord twice and holds it to zero allocations.
    ///
    /// ⚠ Idempotent: a voice that already has the right model is left alone.
    pub fn prime(&mut self) {
        let patch = &self.patch;
        for voice in &mut self.voices {
            voice.prime(patch);
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        // ⛔ A pianist changes the pedal at the next note: every note already
        // let go is damped now (`PianoParams::repedal`).
        self.change_pedal();
        self.age_counter += 1;
        let max_voices = self.patch.voices.clamp(1, VOICE_POOL);
        let glide = self.patch.glide > 1e-4;

        // Prefer a free voice within the polyphony budget; otherwise steal the
        // oldest active one.
        let mut chosen: Option<usize> = None;
        for i in 0..max_voices {
            if !self.voices[i].active {
                chosen = Some(i);
                break;
            }
        }
        // ⛔ **A key still down is the last thing taken** (review, 2026-10-12).
        // With `PianoParams::repedal` a released note keeps its voice until the
        // next strike, so the oldest voice is often a bass still held under a
        // released chord — and a stolen voice is cut, not faded. The oldest
        // released voice goes first; the oldest of all only when every one is
        // held.
        let idx = chosen.unwrap_or_else(|| {
            let oldest = |held: bool| {
                (0..max_voices)
                    .filter(|&i| held || !self.voices[i].is_held())
                    .min_by_key(|&i| self.voices[i].age)
            };
            oldest(false).or_else(|| oldest(true)).unwrap_or(0)
        });

        let age = self.age_counter;
        let patch = &self.patch;
        // ⚠ **The wheel's position at the strike, passed in.** A modelled
        // engine is told its pitch once and derives everything from it, so a
        // note struck while the wheel is held has to be *built* bent — see
        // `Voice::bend_at_strike`.
        let bend = self.ctx.pitch_bend;
        self.voices[idx].note_on(note, velocity, patch, age, glide, bend);
    }

    /// Change the pedal on a piano that rings a released note out
    /// (`PianoParams::repedal`): every note already let go is damped now, a
    /// held key is not. A strike does it; so does a sustain pedal lifted and a
    /// render that is about to end. Nothing on any other patch.
    pub fn change_pedal(&mut self) {
        if !(self.patch.model.piano.repedal
            && self.patch.engine == crate::engine_kind::EngineKind::Piano)
        {
            return;
        }
        for v in &mut self.voices {
            if v.active {
                v.change_pedal();
            }
        }
    }

    /// The voices sounding with their key still down.
    pub fn held_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.is_held()).count()
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.note_off();
            }
        }
    }

    /// Stop everything — the panic.
    ///
    /// ⛔ **`silence`, not `note_off`.** A modelled instrument with no damper
    /// ignores a key release on purpose (a tower bell, a gong, a glockenspiel
    /// bar), so a panic sent as a note-off simply did not land: the voice kept
    /// sounding at full level for its whole natural decay, ~19 s for a church
    /// bell, with nothing on screen able to stop it.
    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            if v.active {
                v.silence();
            }
        }
    }

    /// Render a block by summing all voices and applying the master FX chain.
    pub fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        // ⚠ **Coefficients are rebuilt per BLOCK and only when they changed**, not
        // per sample: `low_shelf` and friends each run a `sin`, a `cos` and a
        // `powf`, which is three transcendentals per band per channel.
        let flat = self.patch.fx.eq.is_flat();
        if flat {
            // ⛔ **A bypassed EQ keeps no memory** (found by the RC mark,
            // 2026-11-12). Its biquads stop being run, not emptied, so a band
            // set back to 0 dB and later moved again started from the two
            // samples of state it held seconds before: a click on the first
            // touch. Cleared while bypassed, it starts from silence as a fresh
            // engine does. Twelve stores a block; the bypass still runs no filter.
            for channel in &mut self.eq {
                for band in channel {
                    band.reset();
                }
            }
        } else {
            let eq = self.patch.fx.eq.clamped();
            if self.eq_needs_rebuild(&eq) {
                self.rebuild_eq(eq);
            }
        }
        // Disjoint borrows: voices vs patch/wts/ctx are separate fields.
        let patch = &self.patch;
        let wts = &self.wts;
        let ctx = &self.ctx;

        for i in 0..n {
            let mut l = 0.0f32;
            let mut r = 0.0f32;
            for v in self.voices.iter_mut() {
                if v.active {
                    let (a, b) = v.render(patch, wts, ctx);
                    l += a;
                    r += b;
                }
            }

            // ⛔ Pitch Mod first, so the echo and the room act on the lifted
            // sound. At zero it hands `l, r` back untouched — see `pitch_fx`.
            let (l, r) = self.pitch_fx.process(l, r, patch.fx.pitch_fx);
            let (dl, dr) = self.delay.process(l, r, &patch.fx.delay);
            let (rl, rr) = self.reverb.process(dl, dr, &patch.fx.reverb);
            let g = patch.master_gain;
            let (sl, sr) = (
                waveshape(rl * g, patch.fx.drive),
                waveshape(rr * g, patch.fx.drive),
            );
            // ⛔⛔ **LAST, AFTER THE DRIVE.** An EQ before a waveshaper is a
            // control over what gets *distorted*; after it, it is a control over
            // what a producer hears — which is what a channel strip's tone
            // section is and what the spectrum drawn behind it measures.
            // ⚠ **Bypassed outright when flat**, so a session that never touches
            // this pays nothing and sounds byte-identical to before it existed.
            let (ol, or) = if flat {
                (sl, sr)
            } else {
                (
                    self.eq[0].iter_mut().fold(sl, |x, band| band.process(x)),
                    self.eq[1].iter_mut().fold(sr, |x, band| band.process(x)),
                )
            };
            // ⛔⛔ **NOTHING NON-FINITE LEAVES THE ENGINE** (found by the RC mark,
            // 2026-11-12). A patch arrives whole from a session file or a saved
            // sound, and JSON's `1e39` is an `f32` infinity: a master gain of it
            // made every silent sample `0 × ∞ = NaN`, and a `NaN` on a host's bus
            // poisons every plugin after this one. Thirteen engines and a master
            // chain each guard their own parameters; this is the one place that
            // covers whatever they missed. A finite sample passes untouched, so
            // no sound moves.
            out_l[i] = if ol.is_finite() { ol } else { 0.0 };
            out_r[i] = if or.is_finite() { or } else { 0.0 };
        }
    }

    /// Offline-render a single held note: gate for `gate_secs`, then release for
    /// `tail_secs`. Returns interleaved-free (L, R) buffers. Used by tests and by
    /// the sample-pack exporter.
    pub fn render_note(
        &mut self,
        note: u8,
        velocity: f32,
        gate_secs: f32,
        tail_secs: f32,
    ) -> (Vec<f32>, Vec<f32>) {
        self.reset();
        let sr = self.sample_rate;
        let gate = (gate_secs * sr) as usize;
        let total = ((gate_secs + tail_secs) * sr) as usize;
        let mut l = vec![0.0f32; total];
        let mut r = vec![0.0f32; total];

        self.note_on(note, velocity);
        let block = 128;
        let mut pos = 0usize;
        let mut released = false;
        while pos < total {
            if !released && pos >= gate {
                self.note_off(note);
                released = true;
            }
            let end = (pos + block).min(total);
            self.process(&mut l[pos..end], &mut r[pos..end]);
            pos = end;
        }
        (l, r)
    }
}

#[cfg(test)]
mod tone_control_guard {
    use super::*;

    /// ⛔ **A `NaN` band settles like any other** (the RC mark, 2026-11-12).
    /// `NaN` equals nothing, itself included, so a guard keyed on the raw patch
    /// found it changed on every block and rebuilt three bands on both channels,
    /// a `sin`, a `cos` and a `powf` each, for the life of the session.
    #[test]
    fn a_nan_band_is_built_once_not_every_block() {
        let mut eng = SynthEngine::new(48_000.0);
        eng.patch.fx.eq = crate::patch::EqParams {
            low_db: -6.0,
            low_hz: f32::NAN,
            ..crate::patch::EqParams::default()
        };
        let (mut l, mut r) = (vec![0.0; 64], vec![0.0; 64]);
        eng.process(&mut l, &mut r);
        assert!(
            !eng.eq_needs_rebuild(&eng.patch.fx.eq.clamped()),
            "the next block would rebuild the EQ again"
        );
    }
}

#[cfg(test)]
mod shared_tables {
    use super::*;

    /// ⛔ Wavelyne's ask 13: two engines share one set of factory tables
    /// rather than building their own.
    #[test]
    fn every_engine_shares_one_set_of_factory_tables() {
        let a = SynthEngine::new(48_000.0);
        let b = SynthEngine::new(44_100.0);
        assert!(
            Arc::ptr_eq(&a.wts, &b.wts),
            "each engine built its own tables"
        );
    }
}
