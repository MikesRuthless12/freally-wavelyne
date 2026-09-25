//! ⛔⛔ **ONE SAMPLER VOICE, AND EVERY SAMPLE-PLAYING DEVICE USES IT.**
//!
//! ▶ **AM-A1's rule, applied to the instruments.** `build-stock-plugins-prompts.md`
//! § 4: *"a device batch that starts before them will build its own oversampler
//! and its own analyser — and then there are two of each, and they will
//! disagree."* Five devices on the roster play a sample — `Flint`, `Armory`,
//! `Bench`, `Hammer` and `Filings` — and five read heads would be five aliasing
//! floors, five loop-point behaviours and five answers to *"what does a voice do
//! when it is stolen."*
//!
//! ⚠ **So the read head lives in [`crate::sample`] and the VOICE lives here**,
//! and the devices are panels over a pool. What differs between them — a pad
//! grid, a zone map, a grain cloud — is the mapping from a note to a voice, and
//! that is the part each device genuinely owns.
//!
//! ## ⛔ What every voice here does the same way
//!
//! - **Nothing is allocated after `prepare`.** A pool is sized at load and a
//!   voice that is asked for past the end steals rather than growing.
//! - **Stealing is quietest-then-oldest**, and a stolen voice is **faded out
//!   over [`STEAL_FADE`] rather than cut.** ⛔ A hard cut at an arbitrary sample
//!   is a click at full level, and it happens exactly when a producer is playing
//!   hardest.
//! - **The read is band-limited to the rate it is read at** —
//!   [`crate::sample::read_scaled`]. Transposing up without that is the
//!   thirty-decibel alias floor that makes a sampler sound cheap.

use std::sync::Arc;

use crate::envelope::{Adsr, AdsrSettings, Stage};
use crate::filter::{Band, Svf};
use crate::sample::{read_scaled_pair_wrapped, SampleData, Wrap};

/// ⛔ **How long a stolen voice takes to get out of the way**, in seconds.
///
/// ⚠ Five milliseconds — the same figure `Bench`'s choke groups are specified
/// at, because they are the same event: a voice being taken away from a sound
/// that has not finished. A shorter fade is audible as a tick; a longer one is
/// audible as the old note still being there.
pub const STEAL_FADE: f64 = 0.005;

/// What a voice does when it reaches the end of its loop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoopMode {
    /// Play once and stop.
    #[default]
    OneShot,
    /// Back to the loop start, for ever.
    Forward,
    /// Back and forth. ⚠ Not the same as forward with a reversed copy: the
    /// turn happens *at* the loop point, so a symmetrical sample has no seam.
    PingPong,
}

/// ⛔ **One sounding note.**
#[derive(Clone)]
pub struct Voice {
    /// What it is playing, or nothing.
    data: Option<Arc<SampleData>>,
    /// Where the head is, in source frames.
    position: f64,
    /// Source frames per output frame. ⚠ Signed: ping-pong runs it backwards.
    step: f64,
    /// ⛔ **Where the step is heading**, once the pitch envelope has run out.
    ///
    /// ⚠ A drum's pitch envelope is what makes a kick a kick: the head starts
    /// fast and settles. Without it a tuned one-shot is a sample at a fixed
    /// rate, which is a sampler rather than a drum synth.
    step_target: f64,
    /// How much of the way from `step` to `step_target` is covered per frame.
    ///
    /// ⚠ **A one-pole, not a ramp.** A pitch sweep that arrived linearly has a
    /// corner at the end that is audible as a click on a short hit.
    step_glide: f64,
    /// The pitch that started it, so a note-off can find it.
    note: u8,
    /// Which slot of the owning device it came from — a pad, a zone.
    slot: usize,
    /// ⛔ Which choke group it belongs to, or zero for none.
    choke: u8,
    /// How hard it was struck.
    velocity: f64,
    /// ⛔⛔ **THE LAYER GAIN, WHICH IS NOT THE VELOCITY.**
    ///
    /// ▶ A multisampled instrument sounds two zones at once where they overlap,
    /// each at part of its level, and the two parts have to sum to one. That is
    /// a property of *where the note landed in the map* — not of how hard it
    /// was played — and folding it into `velocity` would quietly change what
    /// the filter envelope and every velocity-tracking stage saw.
    ///
    /// ⚠ 1.0 for every device that does not layer.
    gain: f64,
    /// Where the loop begins and ends, in source frames.
    loop_from: f64,
    loop_to: f64,
    /// What it does at the end.
    mode: LoopMode,
    /// The amplitude envelope.
    envelope: Adsr,
    /// Its filter, one per channel.
    filter: [Svf; 2],
    /// Whether the filter does anything.
    filtered: bool,
    /// The cutoff it was given, before the envelope.
    filter_hz: f64,
    /// How far the envelope opens it, in octaves. Zero is a fixed filter.
    filter_env: f64,
    /// Which shape it is, so it can be solved again.
    filter_kind: VoiceFilter,
    /// Frames until the coefficients are solved again. See [`FILTER_UPDATE`].
    filter_tick: u32,
    /// ⛔ How far through a steal fade it is, `1.0` when not being stolen.
    fade: f64,
    /// How much the fade drops per frame, or zero.
    fade_step: f64,
    /// When it started, so the oldest can be found.
    age: u64,
    /// Whether it is sounding at all.
    active: bool,
    /// ⛔⛔ **HOW MANY FRAMES OF PLATEAU ARE LEFT BEFORE IT RELEASES ITSELF**,
    /// or `None` for a voice that waits for its note-off — CRD8.
    ///
    /// ▶ **Counted only once the envelope has left its attack.** `Hammer`
    /// used to count its hold from the strike, in the device: at Hold zero it
    /// released the voice in the very frame that struck it, BEFORE it had
    /// rendered, so the release ran from an envelope that had not opened and
    /// the drum was silent — and a short hold cut a slow attack off halfway
    /// up. ⚠ Per voice, so a retrigger's hold cannot overwrite the one a
    /// previous hit is still counting (CRD18).
    hold: Option<u64>,
    /// ⛔ **Whether the head has wrapped or turned at a loop point yet.**
    /// Before it has, the frames ahead of the loop's start are the sample's own
    /// lead-in; after, they are the loop's other end. See [`Wrap`].
    lapped: bool,
}

impl Voice {
    /// A silent voice at `sample_rate`.
    fn new(sample_rate: f64) -> Self {
        Self {
            data: None,
            position: 0.0,
            step: 1.0,
            step_target: 1.0,
            step_glide: 0.0,
            note: 0,
            slot: 0,
            choke: 0,
            velocity: 0.0,
            gain: 1.0,
            loop_from: 0.0,
            loop_to: 0.0,
            mode: LoopMode::OneShot,
            envelope: Adsr::new(AdsrSettings::default(), sample_rate),
            filter: [
                Svf::new(Band::low_pass(20_000.0, 0.707), sample_rate),
                Svf::new(Band::low_pass(20_000.0, 0.707), sample_rate),
            ],
            filtered: false,
            filter_hz: 20_000.0,
            filter_env: 0.0,
            filter_kind: VoiceFilter {
                kind: FilterKind::Low,
                hz: 20_000.0,
                q: core::f64::consts::FRAC_1_SQRT_2,
                env_octaves: 0.0,
            },
            filter_tick: 0,
            fade: 1.0,
            fade_step: 0.0,
            age: 0,
            active: false,
            hold: None,
            lapped: false,
        }
    }

    /// ⛔ **What the steal fade multiplies by**, from where the fade has got to.
    ///
    /// ▶ **A smoothstep, not the ramp itself.** A linear fade has a corner at
    /// each end — a step in the SLOPE, which on a low or sustained sound is a
    /// soft tick of its own — and the second difference of a 5 ms linear fade
    /// of a full-scale tone is −51 dBFS. The smoothstep's is under −80, which
    /// is what `Hammer`'s *"retrigger click at or below −72 dBFS against the
    /// running tail"* actually needs.
    fn fade_gain(&self) -> f64 {
        let fade = self.fade.clamp(0.0, 1.0);
        fade * fade * 2.0f64.mul_add(-fade, 3.0)
    }

    /// ⛔⛔ **HOW LOUD IT ACTUALLY IS**, for choosing which voice to steal —
    /// CRD12.
    ///
    /// ▶ **Envelope × velocity × layer gain × fade.** Scored by velocity and
    /// fade alone, a note struck hard and released long ago — a whisper in its
    /// release — outranked a note held at half velocity, and the note a
    /// producer was still holding was the one cut.
    ///
    /// ⚠ **A voice still in its attack scores as if it were open.** It is the
    /// note that was just played; its level says only how far the attack has
    /// got, and stealing it would silence the newest note of a chord.
    fn loudness(&self) -> f64 {
        let envelope = if self.envelope.stage() == Stage::Attack {
            1.0
        } else {
            self.envelope.level()
        };
        envelope * self.velocity * self.gain * self.fade_gain()
    }

    /// ⛔ **How the read head's taps wrap**, for the loop this voice is in.
    fn wrap(&self) -> Wrap {
        if self.loop_to <= self.loop_from {
            return Wrap::None;
        }
        // ⚠ Exact: the loop points were rounded to whole frames at note-on.
        #[allow(clippy::cast_possible_truncation)]
        let (from, to) = (self.loop_from as i64, self.loop_to as i64);
        let lapped = self.lapped;
        match self.mode {
            LoopMode::OneShot => Wrap::None,
            LoopMode::Forward => Wrap::Forward { from, to, lapped },
            LoopMode::PingPong => Wrap::Mirror { from, to, lapped },
        }
    }

    /// Whether it is making a sound.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Which pitch it is playing.
    #[must_use]
    pub const fn note(&self) -> u8 {
        self.note
    }

    /// Which of the owning device's slots it came from.
    #[must_use]
    pub const fn slot(&self) -> usize {
        self.slot
    }

    /// ⛔ **Take it away gently**, over [`STEAL_FADE`].
    ///
    /// ⚠ It keeps sounding through the fade — a voice removed from the pool the
    /// instant it is stolen is a click, and the click is loudest exactly when a
    /// producer is playing hardest and every voice is busy.
    fn steal(&mut self, sample_rate: f64, fade_s: f64) {
        if self.fade_step > 0.0 {
            return;
        }
        self.fade_step = 1.0 / (fade_s * sample_rate).max(1.0);
    }

    /// One frame of this voice, as a stereo pair.
    fn render(&mut self, sample_rate: f64) -> (f64, f64) {
        if !self.active {
            return (0.0, 0.0);
        }
        let Some(data) = self.data.as_ref() else {
            self.active = false;
            return (0.0, 0.0);
        };

        // ⛔ **The pitch envelope, one pole at a time.** ⚠ Applied before the
        // read, so the kernel is stretched by the rate actually being used.
        if self.step_glide > 0.0 {
            self.step += (self.step_target - self.step) * self.step_glide;
        }

        // ⛔ **The kernel is stretched by the read rate**, which is what keeps a
        // transposed sample from folding — see `sample::read_scaled`. ⚠ Both
        // lanes in one read, which solves the kernel's weights once.
        let ratio = self.step.abs().max(1e-9);
        // ⛔ **Its taps wrap with the loop** — see `Wrap` for the dip they
        // made when they read the arena instead.
        let (mut left, mut right) = read_scaled_pair_wrapped(
            data.lane(0),
            data.lane(1),
            self.position,
            ratio,
            self.wrap(),
        );

        // ⛔ **The envelope is read BEFORE the filter**, because it is what
        // moves it. ⚠ It advances exactly once per frame either way; what
        // changed is only that the filter can see it.
        let amplitude = self.envelope.process();

        // ⛔ **The hold runs once the attack is over**, per voice — see
        // `Voice::hold`. ⚠ After this frame's level, so a hold of zero still
        // sounds the frame the attack reached full.
        if let Some(remaining) = self.hold {
            if self.envelope.stage() != Stage::Attack {
                if remaining == 0 {
                    self.envelope.note_off();
                    self.hold = None;
                } else {
                    self.hold = Some(remaining - 1);
                }
            }
        }

        if self.filtered {
            // ⛔ **Re-solved at a control rate, and only when there is an
            // envelope to move it.** See `FILTER_UPDATE`.
            if self.filter_env.abs() > 1e-9 {
                if self.filter_tick == 0 {
                    // ⚠ Clamped below Nyquist rather than left to the solver:
                    // a cutoff pushed past it by a full envelope is not an
                    // error a producer made, and `Svf` is entitled to assume a
                    // sane band.
                    let opened = self.filter_hz * (self.filter_env * amplitude).exp2();
                    // ⚠ Solved once for both channels: the design is shared,
                    // the state is not.
                    let design = self
                        .filter_kind
                        .band(opened, sample_rate)
                        .coefficients(sample_rate);
                    self.filter[0].set_coefficients(design);
                    self.filter[1].set_coefficients(design);
                    self.filter_tick = FILTER_UPDATE;
                }
                self.filter_tick -= 1;
            }
            left = self.filter[0].process(left);
            right = self.filter[1].process(right);
        }

        let gain = amplitude * self.velocity * self.gain * self.fade_gain();
        left *= gain;
        right *= gain;

        self.position += self.step;

        // ⛔ **The loop, and the one-shot's end.**
        match self.mode {
            LoopMode::OneShot => {}
            LoopMode::Forward => {
                if self.loop_to > self.loop_from && self.position >= self.loop_to {
                    let span = self.loop_to - self.loop_from;
                    // ⚠ Wrapped by the span rather than reset to the start, so a
                    // read that overshot by half a frame keeps its fraction —
                    // resetting would put a tiny pitch error on every lap.
                    self.position -= span;
                    self.lapped = true;
                }
            }
            LoopMode::PingPong => {
                // ⛔⛔ **THE HEAD TURNS ON THE LOOP'S LAST FRAME, NOT PAST IT.**
                // It turned about `loop_to`, which is one PAST the last frame —
                // so a ping-pong loop that ran to the end of its sample landed
                // exactly on the end of the arena, and the check below ended
                // the voice at its first turn: the loop played once and
                // stopped. Found by `a_loop_to_the_end_of_its_sample_does_not_dip`.
                // ⚠ Whole-sample symmetric at both ends, the same mirror the
                // read head's taps use — see `Wrap::Mirror`.
                let last = self.loop_to - 1.0;
                if last > self.loop_from {
                    if self.position >= last {
                        self.position = last - (self.position - last);
                        self.step = -self.step;
                        self.lapped = true;
                    } else if self.position <= self.loop_from {
                        self.position = self.loop_from + (self.loop_from - self.position);
                        self.step = -self.step;
                        self.lapped = true;
                    }
                }
            }
        }

        // ⚠ Past either end of the arena is the end of the voice, whatever the
        // envelope is doing — there is nothing left to read.
        #[allow(clippy::cast_precision_loss)]
        let frames = data.frames() as f64;
        if self.position < 0.0 || self.position >= frames {
            self.active = false;
        }

        if self.fade_step > 0.0 {
            self.fade -= self.fade_step;
            if self.fade <= 0.0 {
                self.active = false;
            }
        }
        if !self.envelope.is_active() {
            self.active = false;
        }
        (left, right)
    }
}

/// ⛔ **How long a voice's filter goes without new coefficients**, in frames.
///
/// ▶ **A filter envelope has to move the cutoff, and moving it means solving
/// the coefficients again** — a `tan` and three divides. Doing that per sample
/// per voice, with sixty-four voices sounding, is more arithmetic than the
/// sixty-four sample reads it exists to colour.
///
/// ⚠ **Thirty-two frames is 0.67 ms at 48 kHz**, which is well inside the ear's
/// resolution for a filter sweep and is what every hardware sampler ever built
/// did — a control rate, because the alternative did not fit. ⛔ A voice with no
/// filter envelope solves them **once**, at note-on, and never again.
const FILTER_UPDATE: u32 = 32;

/// ⛔ **A voice's filter, and how the envelope moves it.**
///
/// ▶ `Band` alone cannot carry this: a `Band` is already-solved coefficients,
/// so a device that wanted the cutoff to move had to re-solve it itself, per
/// voice, with no idea which voices existed. The cutoff and the Q ride here in
/// the units the panel uses and the voice solves them when it needs to.
#[derive(Clone, Copy, Debug)]
pub struct VoiceFilter {
    /// Which shape it is. ⚠ Carried rather than pre-solved, because a moving
    /// cutoff has to be solved again and a `Band` cannot say what it was.
    pub kind: FilterKind,
    /// The cutoff the panel asks for, in Hz — where the envelope starts.
    pub hz: f64,
    /// Its resonance.
    pub q: f64,
    /// ⛔ **How many octaves ABOVE `hz` a full envelope opens it.**
    ///
    /// ⚠ **It is the amplitude envelope**, not a second one. § 2 gives this
    /// instrument one ADSR and a `Filter Env %` amount, which is the shape a
    /// hardware sampler has: the filter follows the note's own contour, scaled.
    /// A separate filter ADSR would be four more controls nobody asked for.
    ///
    /// ⚠ Zero means the coefficients are solved once and left alone.
    pub env_octaves: f64,
}

/// ⛔ **Which shape a voice's filter is**, so it can be solved again at a new
/// cutoff.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilterKind {
    /// Everything below the cutoff.
    Low,
    /// Everything above it.
    High,
    /// A band around it.
    Band,
}

impl VoiceFilter {
    /// ⛔ **Solve it at `hz`**, whatever shape it is.
    fn band(self, hz: f64, sample_rate: f64) -> Band {
        // ⚠ Clamped below Nyquist rather than left to the solver: a cutoff
        // pushed past it by a full envelope is not an error a producer made.
        let hz = hz.clamp(20.0, sample_rate * 0.45);
        match self.kind {
            FilterKind::Low => Band::low_pass(hz, self.q),
            FilterKind::High => Band::high_pass(hz, self.q),
            FilterKind::Band => Band::band_pass(hz, self.q),
        }
    }
}

/// ⛔ **How a device wants a voice started.**
///
/// ⚠ A struct rather than nine arguments, because every field here has been a
/// bug in some sampler: a start offset that ignored the rate, a loop that was
/// set after the voice began, a filter left over from the previous note.
#[derive(Clone)]
pub struct Strike {
    /// What to play.
    pub data: Arc<SampleData>,
    /// Which of the device's slots this is.
    pub slot: usize,
    /// The pitch, so a note-off can find it.
    pub note: u8,
    /// How hard, `0.0 ..= 1.0`.
    pub velocity: f64,
    /// ⛔ **How much of this layer to sound**, `0.0 ..= 1.0`, for a crossfade
    /// between overlapping zones. ⚠ 1.0 unless the device layers — see
    /// [`Voice::gain`] for why it is not the velocity.
    pub gain: f64,
    /// ⛔ Source frames per output frame — the rate AND the transposition, in
    /// one number. See [`SampleData::native_ratio`].
    pub step: f64,
    /// ⛔ **How many semitones ABOVE `step` the note starts**, for a drum's
    /// pitch envelope. Zero is no envelope at all.
    pub pitch_env_semitones: f64,
    /// How long that sweep takes, in seconds.
    pub pitch_env_s: f64,
    /// Where to begin, in source frames.
    pub start: f64,
    /// Where the loop begins, in source frames.
    pub loop_from: f64,
    /// Where it ends. ⚠ At or below `loop_from` means no loop at all.
    pub loop_to: f64,
    /// What it does at the end.
    pub mode: LoopMode,
    /// Its envelope.
    pub envelope: AdsrSettings,
    /// Its filter, or `None` for none at all.
    pub filter: Option<VoiceFilter>,
    /// ⛔ Its choke group, or zero for none — see [`Pool::note_on`].
    pub choke: u8,
    /// ⛔ **How long it holds full level after its attack before it releases
    /// itself**, in seconds — or `None` to wait for a note-off.
    ///
    /// ⚠ A drum's envelope is attack, HOLD, decay, and `Adsr` has no hold
    /// stage; this is the plateau, counted from the end of the attack rather
    /// than from the strike. See `Voice::hold` for what counting from the
    /// strike did.
    pub hold_s: Option<f64>,
}

/// ⛔ **A fixed pool of voices**, sized once.
pub struct Pool {
    /// The voices.
    voices: Vec<Voice>,
    /// ⛔⛔ **WHERE A STOLEN VOICE GOES TO FADE** — CRD12.
    ///
    /// ▶ A steal used to re-initialise the victim IN PLACE: the new note took
    /// its voice and the old sound stopped in one sample, the hard splice this
    /// module's header says never happens. The victim is now MOVED here — a
    /// swap, so nothing allocates and no `Arc` is dropped — and fades over
    /// [`Pool::set_fade`]'s time while the new note starts in the slot it left.
    ///
    /// ⚠ **As many as there are voices**, so every voice of a full pool can be
    /// stolen inside one fade without cutting any of them. Only when even this
    /// is full is the quietest fading voice cut, which is a voice already most
    /// of the way to silence.
    fading: Vec<Voice>,
    /// The rate they run at.
    sample_rate: f64,
    /// A monotonic stamp, so "oldest" means something.
    clock: u64,
    /// ⛔ **How long a stolen or choked voice takes to get out of the way**,
    /// in seconds.
    ///
    /// ⚠ **One number for both**, because they are the same event: a voice
    /// being taken away from a sound that has not finished. A device with a
    /// Choke Fade control moves this, and its stealing follows — two fades
    /// would be two behaviours a producer could not tell apart.
    fade_s: f64,
    /// ⛔ **How many of the pool a device is allowing right now.**
    ///
    /// ▶ **The pool is sized at `prepare` and the LIMIT is what a Voices
    /// control moves**, so turning that control never allocates — which is the
    /// whole reason the two numbers are separate. ⚠ Clamped to the pool's own
    /// length, so a control that outruns the allocation steals rather than
    /// indexing past the end.
    limit: usize,
}

impl Pool {
    /// A pool of `voices`, silent.
    #[must_use]
    pub fn new(voices: usize, sample_rate: f64) -> Self {
        Self {
            voices: vec![Voice::new(sample_rate); voices.max(1)],
            fading: vec![Voice::new(sample_rate); voices.max(1)],
            sample_rate,
            clock: 0,
            fade_s: STEAL_FADE,
            limit: voices.max(1),
        }
    }

    /// ⛔ **How long a choke or a steal takes.** ⚠ Floored at a quarter of a
    /// millisecond: a fade shorter than a handful of samples is a cut with a
    /// longer name.
    pub fn set_fade(&mut self, seconds: f64) {
        self.fade_s = seconds.max(0.000_25);
    }

    /// ⛔ **Release every voice that came from one slot.**
    ///
    /// ⚠ For a rack swapping ONE pad's sample. Resetting the whole pool would
    /// cut the kick that is still ringing because a hi-hat was replaced.
    pub fn release_slot(&mut self, slot: usize) {
        let fade = self.fade_s;
        let rate = self.sample_rate;
        for voice in &mut self.voices {
            if voice.active && voice.slot == slot {
                voice.steal(rate, fade);
            }
        }
    }

    /// ⛔ **How many voices may sound**, whatever the pool holds.
    ///
    /// ⚠ Voices already sounding past the new limit are left to finish rather
    /// than cut: a producer turning Voices down has asked for fewer *new*
    /// notes, not for the chord under their fingers to stop.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.clamp(1, self.voices.len());
    }

    /// ⛔ **Re-size and re-rate.** Called from `prepare`, never from `process`.
    pub fn prepare(&mut self, voices: usize, sample_rate: f64) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::new(sample_rate); voices.max(1)];
        self.fading = vec![Voice::new(sample_rate); voices.max(1)];
        self.clock = 0;
        self.limit = voices.max(1);
    }

    /// How many voices it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.voices.len()
    }

    /// Whether it holds none. ⚠ Never true — a pool is at least one voice — and
    /// present because clippy asks for it beside `len`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.voices.is_empty()
    }

    /// How many are sounding right now.
    ///
    /// ⚠ **Not counting a voice fading out after a steal**: it is leaving,
    /// and the Voices limit is about the notes that stay.
    #[must_use]
    pub fn sounding(&self) -> usize {
        self.voices.iter().filter(|voice| voice.active).count()
    }

    /// ⛔ **Which voice a new note should take.**
    ///
    /// ▶ **Quietest, then oldest**, which is the rule
    /// `build-stock-plugins-prompts.md` names for `Crucible` and the only one
    /// that does not steal the note a producer is listening to. A free voice is
    /// always preferred; among busy ones the quietest goes first, and age breaks
    /// the tie so a held pad does not out-live a whole performance.
    ///
    /// ⛔ **"Quietest" is what the voice is sounding** — see
    /// `Voice::loudness` for the held note that velocity alone used to cut.
    fn claim(&mut self) -> usize {
        // ⚠ Only inside the limit: a free voice past it is not free, it is
        // switched off.
        let reach = self.limit.min(self.voices.len()).max(1);
        if let Some(free) = self.voices[..reach].iter().position(|voice| !voice.active) {
            return free;
        }
        let mut best = 0;
        let mut best_level = f64::INFINITY;
        let mut best_age = u64::MAX;
        for (index, voice) in self.voices[..reach].iter().enumerate() {
            let level = voice.loudness();
            if level < best_level || (level - best_level).abs() < 1e-9 && voice.age < best_age {
                best_level = level;
                best_age = voice.age;
                best = index;
            }
        }
        best
    }

    /// ⛔ **Start a note.**
    ///
    /// ⚠ **Choke groups first.** A choke is *"this sound replaces that one"* — a
    /// closed hat over an open one — and it has to happen before the new voice
    /// is claimed, or the voice being choked might be the one claimed for the
    /// new note.
    pub fn note_on(&mut self, strike: &Strike) {
        if strike.choke != 0 {
            for voice in &mut self.voices {
                if voice.active && voice.choke == strike.choke {
                    // ⛔ **Faded, not cut.** § 2's figure for `Bench` is *"choke
                    // fade completes in 5.0 ms ±0.2 ms with no step above
                    // −60 dBFS"*, and a hard cut is a step at full level.
                    voice.steal(self.sample_rate, self.fade_s);
                }
            }
        }

        let index = self.claim();
        // ⛔ **A busy voice is moved out to fade, not overwritten.** See
        // `Pool::fading`.
        if self.voices.get(index).is_some_and(|voice| voice.active) {
            self.retire(index);
        }
        self.clock = self.clock.wrapping_add(1);
        let clock = self.clock;
        let rate = self.sample_rate;
        let Some(voice) = self.voices.get_mut(index) else {
            return;
        };

        // ⚠ A voice being re-used is reset rather than adjusted: a filter or an
        // envelope carried over from the previous note is the classic sampler
        // bug where the first note after a busy passage sounds wrong.
        voice.data = Some(Arc::clone(&strike.data));
        voice.position = strike.start.max(0.0);
        // ⛔ **The envelope starts the head fast and settles it to `step`.** ⚠ A
        // one-pole reaches about 95 % in three time constants, so the glide is
        // scaled to put the audible end of the sweep at the dialled time rather
        // than a third of the way through it.
        voice.step_target = strike.step;
        if strike.pitch_env_semitones.abs() > 1e-9 && strike.pitch_env_s > 0.0 {
            voice.step = strike.step * (strike.pitch_env_semitones / 12.0).exp2();
            voice.step_glide = (3.0 / (strike.pitch_env_s * rate)).clamp(0.0, 1.0);
        } else {
            voice.step = strike.step;
            voice.step_glide = 0.0;
        }
        voice.note = strike.note;
        voice.slot = strike.slot;
        voice.choke = strike.choke;
        voice.velocity = strike.velocity.clamp(0.0, 1.0);
        voice.gain = strike.gain.clamp(0.0, 1.0);
        // ⚠ **Whole frames**, so a loop repeats on the sample grid and its
        // taps can wrap exactly — see `Wrap`. Under half a frame, and inaudible.
        voice.loop_from = strike.loop_from.round();
        voice.loop_to = strike.loop_to.round();
        voice.lapped = false;
        voice.mode = strike.mode;
        voice.envelope.set(strike.envelope, rate);
        // ⛔ **Killed before it starts** — CRD12. `Adsr::note_on` opens the
        // attack from wherever the level is, and a voice whose one-shot ran off
        // the end of its arena is idle with its envelope still at full: the
        // next note in it had no attack at all.
        voice.envelope.kill();
        voice.envelope.note_on();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            voice.hold = strike
                .hold_s
                .map(|seconds| (seconds.max(0.0) * rate).round() as u64);
        }
        voice.filtered = strike.filter.is_some();
        if let Some(shape) = strike.filter {
            voice.filter_hz = shape.hz;
            voice.filter_env = shape.env_octaves;
            voice.filter_kind = shape;
            // ⚠ **Solved at the envelope's value at note-on, which is zero.**
            // A filter envelope that started at the panel's cutoff and opened
            // from there would be a filter that never closes.
            let band = shape.band(shape.hz, rate);
            voice.filter[0].set(band, rate);
            voice.filter[1].set(band, rate);
            voice.filter[0].reset();
            voice.filter[1].reset();
            voice.filter_tick = 0;
        }
        voice.fade = 1.0;
        voice.fade_step = 0.0;
        voice.age = clock;
        voice.active = true;
    }

    /// ⛔ **Move the voice at `index` out to a fade slot**, and start its fade.
    ///
    /// ⚠ A swap: the slot it leaves gets whatever the fade slot held — an idle
    /// voice, or at worst the quietest one already fading — and `note_on`
    /// re-initialises it. Nothing is allocated and no `Arc` changes hands.
    fn retire(&mut self, index: usize) {
        let spare = self
            .fading
            .iter()
            .position(|voice| !voice.active)
            .unwrap_or_else(|| {
                let mut quietest = 0;
                let mut level = f64::INFINITY;
                for (at, voice) in self.fading.iter().enumerate() {
                    let loudness = voice.loudness();
                    if loudness < level {
                        level = loudness;
                        quietest = at;
                    }
                }
                quietest
            });
        let (rate, fade) = (self.sample_rate, self.fade_s);
        if let (Some(victim), Some(slot)) = (self.voices.get_mut(index), self.fading.get_mut(spare))
        {
            core::mem::swap(victim, slot);
            slot.steal(rate, fade);
        }
    }

    /// ⛔ **Take every sounding voice away**, over the pool's fade.
    ///
    /// ▶ For a device that is ONE voice — `Hammer`, one pad hit hard. A
    /// retrigger replaces the hit rather than stacking on it (CRD18: two hits
    /// of a sustained sample summed 6 dB up), and the previous hit fades under
    /// the new one rather than being cut.
    pub fn fade_all(&mut self) {
        let (rate, fade) = (self.sample_rate, self.fade_s);
        for voice in &mut self.voices {
            if voice.active {
                voice.steal(rate, fade);
            }
        }
    }

    /// ⛔ **Let a note up** — every voice playing that pitch.
    ///
    /// ⚠ Every one, not the first: a layered instrument sounds two voices for
    /// one key and releasing one of them holds the other for ever.
    pub fn note_off(&mut self, note: u8) {
        for voice in &mut self.voices {
            if voice.active && voice.note == note {
                voice.envelope.note_off();
            }
        }
    }

    /// ⛔ **Everything stops.** The playhead moved.
    ///
    /// ⚠ **Released, not killed**, so a transport stop does not click. A voice
    /// whose release is long keeps ringing, which is what a real instrument
    /// does when the player lifts their hands.
    pub fn all_off(&mut self) {
        for voice in self.voices.iter_mut().chain(self.fading.iter_mut()) {
            if voice.active {
                voice.envelope.note_off();
                // ⚠ A voice counting down a hold is released now, not later.
                voice.hold = None;
            }
        }
    }

    /// ⛔ **Silence, immediately.** For a preset recall or a rate change.
    pub fn reset(&mut self) {
        for voice in self.voices.iter_mut().chain(self.fading.iter_mut()) {
            voice.active = false;
            voice.hold = None;
            voice.data = None;
            voice.envelope.kill();
            voice.filter[0].reset();
            voice.filter[1].reset();
        }
        self.clock = 0;
    }

    /// ⛔ **One frame of the whole pool**, summed.
    #[must_use]
    pub fn render(&mut self) -> (f64, f64) {
        let rate = self.sample_rate;
        let mut left = 0.0;
        let mut right = 0.0;
        // ⚠ The fading ones too: a stolen voice is still sounding until its
        // fade is done.
        for voice in self.voices.iter_mut().chain(self.fading.iter_mut()) {
            let (voice_left, voice_right) = voice.render(rate);
            left += voice_left;
            right += voice_right;
        }
        (left, right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An arena of a steady value, so a read is easy to reason about.
    fn flat(frames: usize, value: f32) -> Arc<SampleData> {
        Arc::new(SampleData::from_lanes(
            vec![value; frames],
            vec![value; frames],
            48_000.0,
        ))
    }

    /// A strike at unity, playing `data` from the top.
    fn strike(data: &Arc<SampleData>) -> Strike {
        Strike {
            data: Arc::clone(data),
            slot: 0,
            note: 60,
            velocity: 1.0,
            gain: 1.0,
            step: 1.0,
            pitch_env_semitones: 0.0,
            pitch_env_s: 0.0,
            start: 0.0,
            loop_from: 0.0,
            loop_to: 0.0,
            mode: LoopMode::OneShot,
            envelope: AdsrSettings {
                attack_s: 0.0,
                decay_s: 1.0,
                sustain: 1.0,
                release_s: 0.001,
            },
            filter: None,
            choke: 0,
            hold_s: None,
        }
    }

    #[test]
    fn a_one_shot_stops_at_the_end_of_its_arena() {
        // ⚠ Past the end there is nothing to read, so the voice ends whatever
        // the envelope is doing — a sampler that kept a voice alive on silence
        // would run out of voices playing nothing.
        let data = flat(64, 0.5);
        let mut pool = Pool::new(4, 48_000.0);
        pool.note_on(&strike(&data));
        assert_eq!(pool.sounding(), 1);
        for _ in 0..64 {
            let _ = pool.render();
        }
        assert_eq!(pool.sounding(), 0, "the voice outlived its sample");
    }

    #[test]
    fn a_forward_loop_keeps_going() {
        let data = flat(1_024, 0.5);
        let mut pool = Pool::new(4, 48_000.0);
        let mut hit = strike(&data);
        hit.mode = LoopMode::Forward;
        hit.loop_from = 0.0;
        hit.loop_to = 256.0;
        pool.note_on(&hit);
        // ⚠ Far past the loop end, and past the arena's own length.
        for _ in 0..4_000 {
            let _ = pool.render();
        }
        assert_eq!(pool.sounding(), 1, "the loop stopped");
    }

    #[test]
    fn a_stolen_voice_fades_rather_than_cutting() {
        // ⛔⛔ **The click this design exists to prevent.** A hard steal is a
        // step at full level, and it happens exactly when every voice is busy —
        // which is when a producer is playing hardest.
        //
        // ⛔ **CRD12: the old version of this test could not fail.** Both notes
        // played the SAME constant, so a hard splice from one voice to the next
        // read as no step at all — and the pool did splice: `note_on`
        // re-initialised the victim in place. ⚠ The second note here plays
        // silence, so everything heard after the steal is the stolen voice.
        let data = flat(48_000, 0.8);
        let quiet = flat(48_000, 0.0);
        let mut pool = Pool::new(1, 48_000.0);
        pool.note_on(&strike(&data));
        // ⚠ Let it reach full level first, or the "before" reading is an
        // envelope still opening.
        for _ in 0..64 {
            let _ = pool.render();
        }
        let (before, _) = pool.render();

        // The second note steals the only voice.
        let mut second = strike(&quiet);
        second.note = 67;
        pool.note_on(&second);

        // ⚠ The very next frame must not be a step to zero.
        let (after, _) = pool.render();
        assert!(
            (after - before).abs() < 0.01,
            "the steal stepped from {before:.3} to {after:.3}"
        );
        // ⚠ **And it does go**, inside the fade — a steal that never finished
        // would be a voice that is not free.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (STEAL_FADE * 48_000.0) as usize + 2;
        let mut last = after;
        for _ in 0..fade {
            last = pool.render().0;
        }
        assert!(
            last.abs() < 1e-9,
            "the stolen voice was still there at {last}"
        );
    }

    #[test]
    fn a_reused_voice_opens_its_attack_from_silence() {
        // ⛔ **CRD12: the envelope is killed before the new note starts.** A
        // one-shot that ran off the end of its arena leaves its voice idle with
        // the envelope still at full, and `Adsr::note_on` starts the attack
        // from wherever the level is — so the next note in that voice had no
        // attack at all, which on a slow pad is a click.
        let short = flat(64, 0.5);
        let long = flat(48_000, 0.5);
        let mut pool = Pool::new(1, 48_000.0);
        pool.note_on(&strike(&short));
        for _ in 0..128 {
            let _ = pool.render();
        }
        assert_eq!(pool.sounding(), 0, "the one-shot should have ended");
        let mut slow = strike(&long);
        slow.envelope.attack_s = 0.1;
        pool.note_on(&slow);
        let _ = pool.render();
        let level = pool.voices[0].envelope.level();
        assert!(
            level < 0.01,
            "a 100 ms attack began at {level:.3} — it started from the last note's level"
        );
    }

    #[test]
    fn the_quietest_voice_is_stolen_by_what_it_sounds_like() {
        // ⛔ **CRD12's wrong victim.** Scored by velocity alone, a note struck
        // hard and released long ago — a whisper in its release — outranked
        // one held at half velocity, and the held one was cut. ⚠ Scored by
        // what the voice is actually sounding: envelope × velocity × layer
        // gain × fade.
        let data = flat(480_000, 0.5);
        let mut pool = Pool::new(2, 48_000.0);
        let mut hard = strike(&data);
        hard.envelope.release_s = 1.0;
        pool.note_on(&hard);
        // ⚠ Opened first: a note let up before its attack ran is already gone.
        for _ in 0..480 {
            let _ = pool.render();
        }
        pool.note_off(60);
        for _ in 0..72_000 {
            let _ = pool.render();
        }
        let mut held = strike(&data);
        held.note = 72;
        held.velocity = 0.5;
        pool.note_on(&held);
        let mut third = strike(&data);
        third.note = 48;
        pool.note_on(&third);
        let kept = pool
            .voices
            .iter()
            .any(|voice| voice.active && voice.note == 72 && voice.fade_step == 0.0);
        assert!(kept, "the held note was stolen instead of the released one");
    }

    #[test]
    fn a_choke_group_takes_the_sound_it_replaces_and_nothing_else() {
        // ⚠ An open hat choked by a closed one — and a kick on another group
        // left alone, which is the half that a `for every voice` loop gets
        // wrong.
        let data = flat(48_000, 0.5);
        let mut pool = Pool::new(8, 48_000.0);

        let mut open = strike(&data);
        open.choke = 1;
        open.note = 46;
        pool.note_on(&open);

        let mut kick = strike(&data);
        kick.choke = 2;
        kick.note = 36;
        pool.note_on(&kick);
        assert_eq!(pool.sounding(), 2);

        let mut closed = strike(&data);
        closed.choke = 1;
        closed.note = 42;
        pool.note_on(&closed);

        // ⚠ Past the fade, so the choked voice has actually gone.
        for _ in 0..512 {
            let _ = pool.render();
        }
        let notes: Vec<u8> = pool
            .voices
            .iter()
            .filter(|voice| voice.active)
            .map(Voice::note)
            .collect();
        assert!(!notes.contains(&46), "the open hat survived its choke");
        assert!(notes.contains(&36), "the kick was choked and should not be");
        assert!(notes.contains(&42), "the closed hat did not sound");
    }

    #[test]
    fn a_free_voice_is_always_preferred_to_stealing_one() {
        // ⚠ The failure this catches is a `claim` that scores every voice and
        // forgets to check for an idle one first — which sounds fine until the
        // ninth note of a pool of sixteen.
        let data = flat(48_000, 0.5);
        let mut pool = Pool::new(4, 48_000.0);
        for note in 60..64_u8 {
            let mut hit = strike(&data);
            hit.note = note;
            pool.note_on(&hit);
        }
        assert_eq!(pool.sounding(), 4, "four notes should hold four voices");
    }

    #[test]
    fn releasing_a_pitch_releases_every_voice_playing_it() {
        // ⚠ A layered instrument sounds two voices for one key; releasing only
        // the first holds the second for ever.
        let data = flat(48_000, 0.5);
        let mut pool = Pool::new(8, 48_000.0);
        let mut first = strike(&data);
        first.envelope.release_s = 0.0005;
        let second = first.clone();
        pool.note_on(&first);
        pool.note_on(&second);
        assert_eq!(pool.sounding(), 2);

        pool.note_off(60);
        for _ in 0..256 {
            let _ = pool.render();
        }
        assert_eq!(pool.sounding(), 0, "a layered note was left sounding");
    }

    #[test]
    fn a_pool_with_nothing_loaded_is_silent_and_never_panics() {
        let mut pool = Pool::new(4, 48_000.0);
        for _ in 0..256 {
            let (left, right) = pool.render();
            assert!((left.abs() + right.abs()) < f64::EPSILON);
        }
    }

    #[test]
    fn a_voice_limit_holds_without_re_allocating_the_pool() {
        // ⛔ **The pool is sized once and the LIMIT is what a Voices control
        // moves.** ⚠ The failure this catches is a control that resized the
        // pool — an allocation on the audio thread, at the moment a producer
        // turns a knob.
        let data = flat(48_000, 0.5);
        let mut pool = Pool::new(16, 48_000.0);
        pool.set_limit(3);
        for note in 60..66_u8 {
            let mut one = strike(&data);
            one.note = note;
            pool.note_on(&one);
        }
        assert_eq!(pool.len(), 16, "the pool was re-sized");
        assert_eq!(pool.sounding(), 3, "the limit was not held");
    }

    #[test]
    fn a_pitch_envelope_starts_high_and_settles() {
        // ⛔ **What makes a kick a kick.** ⚠ Measured as the read POSITION,
        // which is where the pitch actually lives: a head sweeping down covers
        // less ground per frame as it settles.
        let data = flat(48_000, 0.5);
        let mut pool = Pool::new(1, 48_000.0);
        let mut hit = strike(&data);
        hit.pitch_env_semitones = 24.0;
        hit.pitch_env_s = 0.05;
        pool.note_on(&hit);

        let mut early = 0.0;
        let mut late = 0.0;
        for frame in 0..4_800 {
            let before = pool.voices[0].position;
            let _ = pool.render();
            let moved = pool.voices[0].position - before;
            if frame == 4 {
                early = moved;
            }
            if frame == 4_000 {
                late = moved;
            }
        }
        assert!(
            early > late * 3.0,
            "the head started at {early:.3} and settled at {late:.3} — the envelope did nothing"
        );
        assert!(
            (late - 1.0).abs() < 0.05,
            "it settled at {late:.3} rather than at its target rate"
        );
    }
}
