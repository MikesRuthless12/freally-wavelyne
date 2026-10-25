//! Polyphonic synthesizer engine: voice allocation, live control state, master
//! FX chain, and block/offline rendering. This is what the plugin and the
//! sample-pack exporter both drive.

use crate::fx::{waveshape, Reverb, StereoDelay};
use crate::patch::Patch;
use crate::voice::{Voice, VoiceContext};
use crate::wavetable::WavetableSet;

pub const VOICE_POOL: usize = 32;

pub struct SynthEngine {
    pub patch: Patch,
    pub wts: WavetableSet,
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
    /// ⛔ **The PATCH's value, not the clamped one.** `rebuild_eq` clamps before
    /// building, and storing the clamped result here meant the guard below compared
    /// an unclamped patch against a clamped record — so any patch carrying an
    /// out-of-range number never matched and rebuilt **every block**, which is the
    /// three-transcendentals-per-band cost the guard exists to avoid.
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

impl SynthEngine {
    pub fn new(sample_rate: f32) -> Self {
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
            wts: WavetableSet::factory(),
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
    /// ⚠ **Clamped here**, at the one place the numbers reach a filter, because a
    /// `Patch` arrives from a project file, a preset or a session blob and a
    /// non-finite centre frequency would put `NaN` into the host's output bus.
    fn rebuild_eq(&mut self) {
        let eq = self.patch.fx.eq.clamped();
        let rate = self.sample_rate;
        for channel in &mut self.eq {
            channel[0].low_shelf(eq.low_hz, eq.low_db, rate);
            channel[1].peaking(eq.mid_hz, eq.mid_q, eq.mid_db, rate);
            channel[2].high_shelf(eq.high_hz, eq.high_db, rate);
        }
        self.eq_for = self.patch.fx.eq;
        self.eq_rate = rate;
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
    /// callback on the ninth simultaneous note. ⚠ Ronin calls it from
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
        if !flat && (self.patch.fx.eq != self.eq_for || self.eq_rate != self.sample_rate) {
            self.rebuild_eq();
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
            if flat {
                out_l[i] = sl;
                out_r[i] = sr;
            } else {
                out_l[i] = self.eq[0].iter_mut().fold(sl, |x, band| band.process(x));
                out_r[i] = self.eq[1].iter_mut().fold(sr, |x, band| band.process(x));
            }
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
