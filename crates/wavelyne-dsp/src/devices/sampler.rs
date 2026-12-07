//! ⛔⛔ **ONE SAMPLER VOICE, AND EVERY SAMPLE-PLAYING DEVICE USES IT.**
//!
//! ▶ **AM-A1's rule, applied to the instruments.** `build-stock-plugins-prompts.md`
//! § 4: *"a device batch that starts before them will build its own oversampler
//! and its own analyser — and then there are two of each, and they will
//! disagree."* Five devices on the roster play a sample — `Wavelyne Sampler`, `Wavelyne Multisampler`,
//! `Wavelyne Drum Machine`, `Wavelyne Drum Sampler` and `Wavelyne Granular Player` — and five read heads would be five aliasing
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

use crate::contour::{EnvRun, Envelope as Contour, Shape, Strike as Struck};
use crate::device::{Expression, Place};
use crate::envelope::AdsrSettings;
use crate::filter::{Band, Svf};
use crate::sample::{read_scaled_pair_wrapped, SampleData, Wrap};

/// ⛔ **How long a stolen voice takes to get out of the way**, in seconds.
///
/// ⚠ Five milliseconds — the same figure `Wavelyne Drum Machine`'s choke groups are specified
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
    /// ⛔⛔ **The amplitude envelope: the one envelope runtime** — TASK-378's
    /// [`crate::contour`], which TASK-380 put here in place of the pool's own
    /// ADSR. ▶ That one was an exponential aimed past its target: measured by
    /// TASK-378, a 10 ms attack reached full at 17.9 ms and a 100 ms one never
    /// did (`the_envelope_reaches_its_peak_when_its_attack_says`). ⚠ The shape
    /// is the voice's own copy, so the device that struck it can move its
    /// controls while it rings.
    envelope: Contour,
    /// Where the voice is in it.
    run: EnvRun,
    /// Its value at the last frame — what a steal is scored by.
    level: f64,
    /// Frames since the strike.
    since: u64,
    /// How many of them are the attack: what the hold counts from, and what
    /// keeps a note still opening from being stolen.
    attack_frames: u64,
    /// ⛔ **The balance**, left and right — `level::balance_gains`, unity at
    /// centre (TASK-380's drum pad), times the shaping's level. ⚠ The note's
    /// own pan (TASK-398C) is in it, from the strike.
    pan: (f64, f64),
    /// ⛔ **Where a one-shot's trim begins and ends**, in source frames. ⚠ The
    /// end is infinite for a voice untrimmed: the arena's end is its end.
    trim_from: f64,
    /// See `trim_from`.
    trim_to: f64,
    /// ⛔ **Played from the trim's end back to its start.** A one-shot only.
    reverse: bool,
    /// ⛔ **The fades inside the trim**, in source frames, in the direction it
    /// plays.
    fade_in: f64,
    /// See `fade_in`.
    fade_out: f64,
    /// ⛔ **The filter envelope's own fall**: a multiplier a frame that takes
    /// it 60 dB down in its time — or zero, for a filter that follows the
    /// amplitude envelope (`VoiceFilter::env_octaves`).
    filter_fall: f64,
    /// Where that fall has got to, from one at the strike.
    filter_level: f64,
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
    /// ▶ **Counted only once the envelope has left its attack.** `Wavelyne Drum Sampler`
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
            envelope: Contour::default(),
            run: EnvRun::start(&Contour::default(), &struck(60, sample_rate)),
            level: 0.0,
            since: 0,
            attack_frames: 0,
            pan: (1.0, 1.0),
            trim_from: 0.0,
            trim_to: f64::INFINITY,
            reverse: false,
            fade_in: 0.0,
            fade_out: 0.0,
            filter_fall: 0.0,
            filter_level: 0.0,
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
    /// is what `Wavelyne Drum Sampler`'s *"retrigger click at or below −72 dBFS against the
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
        let envelope = if self.since <= self.attack_frames {
            1.0
        } else {
            self.level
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

    /// One frame of this voice, as a stereo pair, read `bend` times as fast
    /// as its own step — see [`Pool::set_bend`].
    fn render(&mut self, sample_rate: f64, bend: f64) -> (f64, f64) {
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
        // ⛔ **The wheel bends the RATE**, which is the pitch: one multiply
        // on the step this note was struck at, so the note keeps its own
        // tuning and its pitch envelope under the bend (TASK-381).
        let step = self.step * bend;
        let ratio = step.abs().max(1e-9);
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
        let amplitude = f64::from(self.run.step(&self.envelope));
        self.level = amplitude;
        self.since = self.since.saturating_add(1);

        // ⛔ **The hold runs once the attack is over**, per voice — see
        // `Voice::hold`. ⚠ After this frame's level, so a hold of zero still
        // sounds the frame the attack reached full.
        if let Some(remaining) = self.hold {
            if self.since > self.attack_frames {
                if remaining == 0 {
                    self.run.release(&self.envelope);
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
                    // ⛔ Its own fall where it has one (a drum's sweep from
                    // the hit, TASK-380), else the note's own contour.
                    let contour = if self.filter_fall > 0.0 {
                        self.filter_level
                    } else {
                        amplitude
                    };
                    let opened = self.filter_hz * (self.filter_env * contour).exp2();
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
            self.filter_level *= self.filter_fall;
        }

        // ⛔ **The fades, inside the trim, in the direction it plays** —
        // TASK-380. ⚠ Asked only where there are any, so a voice with none is
        // the arithmetic it always was.
        let mut gain = amplitude * self.velocity * self.gain * self.fade_gain();
        if self.fade_in > 0.0 || self.fade_out > 0.0 {
            let (done, to_go) = if self.reverse {
                (self.trim_to - self.position, self.position - self.trim_from)
            } else {
                (self.position - self.trim_from, self.trim_to - self.position)
            };
            if self.fade_in > 0.0 && done < self.fade_in {
                gain *= (done / self.fade_in).max(0.0);
            }
            if self.fade_out > 0.0 && to_go < self.fade_out {
                gain *= (to_go / self.fade_out).max(0.0);
            }
        }
        left *= gain * self.pan.0;
        right *= gain * self.pan.1;

        if self.reverse {
            self.position -= step;
        } else {
            self.position += step;
        }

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
        // ⛔ **A one-shot's trim is its end**, either way it plays.
        if self.mode == LoopMode::OneShot
            && (self.position >= self.trim_to || self.position < self.trim_from)
        {
            self.active = false;
        }

        if self.fade_step > 0.0 {
            self.fade -= self.fade_step;
            if self.fade <= 0.0 {
                self.active = false;
            }
        }
        if self.run.done(&self.envelope) {
            self.active = false;
        }
        (left, right)
    }
}

/// What a voice's note gives the envelope it runs: the note, at full (a
/// sampler's velocity is its gain, not its envelope's), at `rate`. ⚠ 120 BPM:
/// no sampler envelope is tempo-locked.
fn struck(note: u8, rate: f64) -> Struck {
    #[allow(clippy::cast_possible_truncation)]
    Struck {
        note,
        velocity: 1.0,
        sample_rate: rate as f32,
        bpm: 120.0,
    }
}

/// ⛔ **An AHDSR as the one runtime's shape** — DAHDSR with no delay, its
/// times in milliseconds, each no longer than a segment may be, and the sustain
/// 0–1. The one door from a sampler's or a drum pad's envelope numbers to what
/// a voice runs.
pub(crate) fn ahdsr(attack: f64, hold: f64, decay: f64, sustain: f64, release: f64) -> Contour {
    #[allow(clippy::cast_possible_truncation)]
    let ms = |ms: f64| ms.max(0.0).min(f64::from(crate::contour::MAX_MS)) as f32;
    #[allow(clippy::cast_possible_truncation)]
    let sustain = sustain.clamp(0.0, 1.0) as f32;
    Contour {
        on: true,
        a: Shape::dahdsr(0.0, ms(attack), ms(hold), ms(decay), sustain, ms(release)),
        ..Contour::default()
    }
}

/// ⛔ **A sampler's four ADSR controls as the one runtime's shape**: [`ahdsr`]
/// with no hold.
fn as_contour(settings: &AdsrSettings) -> Contour {
    ahdsr(
        settings.attack_s * 1_000.0,
        0.0,
        settings.decay_s * 1_000.0,
        settings.sustain,
        settings.release_s * 1_000.0,
    )
}

/// How many frames of `envelope` are its delay and attack — its first two
/// points, as DAHDSR draws them.
fn attack_frames(envelope: &Contour, rate: f64) -> u64 {
    let points = envelope.a.points();
    let ms: f32 = points.iter().take(2).map(|point| point.time).sum();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (f64::from(ms.max(0.0)) * rate / 1_000.0
        * f64::from(envelope.scale.clamp(0.25, 4.0)))
    .round() as u64;
    frames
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
    /// ⛔⛔ **ITS NOTE'S OWN PAN AND FINE PITCH** — TASK-398C, from its
    /// `NoteMessage::On`. ⚠ The pan is ADDED to the shaping's (a pad already
    /// left and a step a little further left is further left: the note's place
    /// INSIDE the field the pad sets), and the fine pitch multiplies `step` at
    /// the strike, so the pitch envelope and the wheel move it like the rest.
    /// [`Place::CENTRE`] for a device that places nothing.
    pub place: Place,
}

/// ⛔⛔ **WHAT A DRUM PAD ASKS OF A VOICE BEYOND A STRIKE** — TASK-380.
///
/// ▶ Freally Handscore's drum machine (its FR-144) played its pads through a
/// voice of its own: an AHDSR, a pan, a trim, reverse, fades and a filter that
/// swept on its own decay. ⛔ **One sampler voice** — this module's rule — so
/// they are here instead, beside the [`Strike`] every sampler already sends,
/// rather than in a second voice to drift from this one. ⚠ A separate struct so
/// the devices that need none of it say nothing: [`Pool::note_on`] is
/// [`Pool::note_on_shaped`] with [`Shaping::PLAIN`].
#[derive(Clone, Copy, Debug)]
pub struct Shaping {
    /// The amplitude envelope — a whole [`crate::contour`] shape — or `None`
    /// for the strike's own four controls.
    pub envelope: Option<crate::contour::Envelope>,
    /// The balance, −1 to 1.
    pub pan: f64,
    /// ⛔ **A linear level, and not clamped to one** — a pad's +12 dB.
    /// ▶ [`Strike::velocity`] and [`Strike::gain`] are both held to `0..=1`
    /// (a velocity and a crossfade share), so `Wavelyne Drum Machine` put its pad level in the
    /// velocity and every pad above 0 dB was 0 dB at full force.
    pub level: f64,
    /// Where it stops, in source frames, or `None` for the arena's end.
    pub end: Option<f64>,
    /// Played from its end back to its start. ⚠ A one-shot only.
    pub reverse: bool,
    /// The fade in from the trim's start, in source frames.
    pub fade_in: f64,
    /// The fade out to the trim's end, in source frames.
    pub fade_out: f64,
    /// ⛔ **The filter envelope's own decay**, seconds — the filter sweeps from
    /// the hit and closes in its time, held key or not. `None`: it follows the
    /// amplitude envelope ([`VoiceFilter::env_octaves`]).
    pub filter_decay_s: Option<f64>,
}

impl Shaping {
    /// Nothing beyond the strike.
    pub const PLAIN: Self = Self {
        envelope: None,
        pan: 0.0,
        level: 1.0,
        end: None,
        reverse: false,
        fade_in: 0.0,
        fade_out: 0.0,
        filter_decay_s: None,
    };
}

/// ⛔ **How many voices sound at full level while the wheel bends** — TASK-384C. A bent voice
/// reads through the kernel, about 49 µs a 128-frame block each on the owner's machine (3,161 µs
/// for 64), so 32 keep a bent busy groove near 60 % of the block.
pub const BENT_VOICES: usize = 32;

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
    /// ⛔⛔ **THE PITCH WHEEL, AS A RATIO OF RATES** — TASK-381. Every voice
    /// reads this much faster than its own step, so a note held while the
    /// wheel moves bends, and a note struck while it is held starts bent.
    /// `1.0` at rest. ⚠ The pool's, not a voice's: the wheel is the whole
    /// track's.
    bend: f64,
}

/// ⛔ **The furthest a note's own fine pitch reaches either side**, in
/// semitones. ⚠ A step's is a semitone at most; MPE's own ceiling is four
/// octaves, and past it a read head is skipping whole cycles of what it reads.
const MAX_FINE: f32 = 48.0;

/// ⛔ **A note's own fine pitch as a ratio of rates** — TASK-398C, `1.0` in
/// tune. ⚠ One that is not a number is in tune, like the wheel's refusal: a
/// read head at a NaN rate reads nothing for ever.
fn fine_ratio(semitones: f32) -> f64 {
    if semitones.is_finite() {
        (f64::from(semitones.clamp(-MAX_FINE, MAX_FINE)) / 12.0).exp2()
    } else {
        1.0
    }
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
            bend: 1.0,
        }
    }

    /// ⛔ **Bend every voice** — the wheel's ratio, from
    /// `Wheels::ratio`. ⚠ A ratio that is not finite and positive is
    /// refused: a read head at a NaN rate reads nothing for ever.
    pub fn set_bend(&mut self, ratio: f64) {
        if ratio.is_finite() && ratio > 0.0 {
            self.bend = ratio;
            self.hold_bent_ceiling();
        }
    }

    /// ⛔⛔ **A CEILING ON BENT VOICES** — TASK-384C, the owner's choice (a), 2026-10-31: *"under
    /// load, the quietest voices fade while you bend, as a hardware sampler steals voices"*.
    ///
    /// ▶ A bend takes every voice off the native road onto the kernel, and a busy drum groove of
    /// 64-plus voices then cost 3,161 µs mean against a 2,667 µs block: the audio dropped out
    /// while bending. ⚠ So while the wheel is off rest, at most [`BENT_VOICES`] voices sound at
    /// full level; past it, the quietest fade over the pool's steal fade, so nothing clicks. At
    /// rest nothing is touched: the native road costs a fraction of the block however busy.
    pub(crate) fn hold_bent_ceiling(&mut self) {
        if self.bend == 1.0 {
            return;
        }
        let mut sounding = self
            .voices
            .iter()
            .filter(|voice| voice.is_active() && voice.fade_step == 0.0)
            .count();
        while sounding > BENT_VOICES {
            let quietest = self
                .voices
                .iter_mut()
                .filter(|voice| voice.is_active() && voice.fade_step == 0.0)
                .min_by(|a, b| a.loudness().total_cmp(&b.loudness()));
            let Some(quietest) = quietest else { break };
            quietest.steal(self.sample_rate, self.fade_s);
            sounding -= 1;
        }
    }

    /// ⛔ **The track's wheels, as every sampler here hears them** — TASK-381:
    /// held in `wheels`, and the pitch wheel bends every voice's rate, held and
    /// yet to be struck. ⚠ The mod wheel and pressure are kept but move
    /// nothing: a sampler has no modulation for them to move, and lending them
    /// to a knob would give that knob a second meaning nobody can see.
    pub(crate) fn hear(&mut self, wheels: &mut super::Wheels, expression: Expression) {
        if wheels.hear(expression) {
            self.set_bend(wheels.ratio());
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
    /// `build-stock-plugins-prompts.md` names for `Wavelyne Modelled Synth` and the only one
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
        self.note_on_shaped(strike, &Shaping::PLAIN);
    }

    /// ⛔ **Start a note with a drum pad's shaping** — TASK-380. See
    /// [`Shaping`]; [`Self::note_on`] is this with [`Shaping::PLAIN`].
    ///
    /// ⚠ Its choke group first ([`Self::choke`]), then the voice
    /// ([`Self::layer_on`]).
    pub fn note_on_shaped(&mut self, strike: &Strike, shaping: &Shaping) {
        self.choke(strike.choke);
        self.layer_on(strike, shaping);
        // ⛔ TASK-384C: a note struck while the wheel is bent counts against the ceiling too.
        self.hold_bent_ceiling();
    }

    /// ⛔ **Choke a group**: every voice sounding in `group` is taken away over
    /// the pool's fade. Zero is no group.
    pub fn choke(&mut self, group: u8) {
        if group == 0 {
            return;
        }
        for voice in &mut self.voices {
            if voice.active && voice.choke == group {
                // ⛔ **Faded, not cut.** § 2's figure for `Wavelyne Drum Machine` is *"choke
                // fade completes in 5.0 ms ±0.2 ms with no step above
                // −60 dBFS"*, and a hard cut is a step at full level.
                voice.steal(self.sample_rate, self.fade_s);
            }
        }
    }

    /// ⛔⛔ **ONE LAYER OF A STRIKE WHOSE GROUP IS ALREADY CHOKED** — R2-2
    /// (TASK-387).
    ///
    /// ▶ A drum pad's layers are one hit, and each was started with
    /// [`Self::note_on_shaped`] — so each choked the pad's group, and a kick-
    /// and-snare pad in a group played the snare with the kick fading out
    /// under it. ⚠ So the device chokes once ([`Self::choke`]) and starts each
    /// layer here: the voice JOINS `strike.choke`'s group, so the next strike
    /// takes it away, and starting it chokes nothing.
    ///
    /// ⛔ **R2-11: a one-shot with nothing inside its trim is not started**,
    /// and no voice is claimed — or stolen — for it. A reversed one begins on
    /// its trim's last frame, `trim_to − 1`, so an empty trim (a pad's Start
    /// past its end) began a frame BEFORE the trim and played it; forward, it
    /// read the frame at its start, past its end. ⚠ A one-shot only: a trim is
    /// a one-shot's end, and a loop started past its arena wraps into its loop.
    pub fn layer_on(&mut self, strike: &Strike, shaping: &Shaping) {
        if strike.mode == LoopMode::OneShot {
            let from = strike.start.max(0.0);
            let to = shaping.end.map_or(f64::INFINITY, |end| end.max(from));
            #[allow(clippy::cast_precision_loss)]
            let last = strike.data.frames() as f64;
            if to.min(last) - from < 1.0 {
                return;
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
        // ⛔ TASK-398C: the note's own fine pitch, on the rate it is struck at.
        let step = strike.step * fine_ratio(strike.place.fine);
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
        voice.step_target = step;
        if strike.pitch_env_semitones.abs() > 1e-9 && strike.pitch_env_s > 0.0 {
            voice.step = step * (strike.pitch_env_semitones / 12.0).exp2();
            voice.step_glide = (3.0 / (strike.pitch_env_s * rate)).clamp(0.0, 1.0);
        } else {
            voice.step = step;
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
        // ⛔ **Started from silence** — CRD12: a voice whose one-shot ran off
        // the end of its arena is idle with its envelope wherever it was, and
        // the next note in it must open its own attack. `EnvRun::start` is a
        // run from the top, whatever the last one left.
        voice.envelope = shaping
            .envelope
            .unwrap_or_else(|| as_contour(&strike.envelope));
        voice.run = EnvRun::start(&voice.envelope, &struck(strike.note, rate));
        // ⚠ **A delay of zero is no delay.** The runtime spends one step on a
        // zero-length segment, so a shape with none would silence every hit's
        // first frame — the transient's own. Stepped past here, at the strike.
        if voice
            .envelope
            .a
            .points()
            .first()
            .is_some_and(|point| point.time <= 0.0)
        {
            let _ = voice.run.step(&voice.envelope);
        }
        voice.attack_frames = attack_frames(&voice.envelope, rate);
        voice.since = 0;
        voice.level = 0.0;
        // ⛔ TASK-380's drum pad: the balance, the trim, reverse, the fades and
        // the filter's own fall. ⛔ TASK-398C: the balance moved by the note's
        // own pan — see `Strike::place`.
        let (pan_left, pan_right) =
            crate::level::balance_gains(shaping.pan + f64::from(strike.place.pan));
        let level = shaping.level.max(0.0);
        voice.pan = (pan_left * level, pan_right * level);
        voice.trim_from = voice.position;
        voice.trim_to = shaping
            .end
            .map_or(f64::INFINITY, |end| end.max(voice.trim_from));
        voice.reverse = shaping.reverse && strike.mode == LoopMode::OneShot;
        if voice.reverse {
            #[allow(clippy::cast_precision_loss)]
            let last = strike.data.frames() as f64;
            voice.position = voice.trim_to.min(last) - 1.0;
        }
        voice.fade_in = shaping.fade_in.max(0.0);
        voice.fade_out = shaping.fade_out.max(0.0);
        voice.filter_fall = shaping.filter_decay_s.map_or(0.0, |seconds| {
            10.0_f64.powf(-3.0 / (seconds.max(1e-4) * rate))
        });
        voice.filter_level = 1.0;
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
    /// ▶ For a device that is ONE voice — `Wavelyne Drum Sampler`, one pad hit hard. A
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
        self.note_off_with(note, crate::device::NoteMessage::DEFAULT_RELEASE);
    }

    /// ⛔ **Let a note up as fast as `velocity` says** — TASK-437T: its release
    /// [`crate::device::release_stretch`] times as long, exactly as before at the default.
    pub fn note_off_with(&mut self, note: u8, velocity: f32) {
        let stretch = crate::device::release_stretch(velocity);
        for voice in &mut self.voices {
            if voice.active && voice.note == note {
                voice.run.release_by(&voice.envelope, stretch);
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
                voice.run.release(&voice.envelope);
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
            voice.level = 0.0;
            voice.filter[0].reset();
            voice.filter[1].reset();
        }
        self.clock = 0;
    }

    /// ⛔ **One frame of the whole pool**, summed.
    #[must_use]
    pub fn render(&mut self) -> (f64, f64) {
        let rate = self.sample_rate;
        let bend = self.bend;
        let mut left = 0.0;
        let mut right = 0.0;
        // ⚠ The fading ones too: a stolen voice is still sounding until its
        // fade is done.
        for voice in self.voices.iter_mut().chain(self.fading.iter_mut()) {
            let (voice_left, voice_right) = voice.render(rate, bend);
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
            place: Place::CENTRE,
        }
    }

    /// ⛔⛔ **TASK-384C, the owner's (a): while the wheel bends, the quietest voices past the
    /// ceiling fade; at rest, none.**
    #[test]
    fn a_bend_fades_the_quietest_voices_past_the_ceiling_and_rest_fades_none() {
        let data = flat(48_000, 0.5);
        let mut pool = Pool::new(BENT_VOICES * 2, 48_000.0);
        for note in 0..(BENT_VOICES * 2) {
            let mut hit = strike(&data);
            #[allow(clippy::cast_possible_truncation)]
            {
                hit.note = note as u8;
            }
            #[allow(clippy::cast_precision_loss)]
            {
                hit.velocity = 0.2 + 0.8 * note as f64 / (BENT_VOICES * 2) as f64;
            }
            pool.note_on(&hit);
        }
        let full = |pool: &Pool| {
            pool.voices
                .iter()
                .filter(|voice| voice.is_active() && voice.fade_step == 0.0)
                .count()
        };
        assert_eq!(
            full(&pool),
            BENT_VOICES * 2,
            "⛔⛔ the wheel at rest faded a voice"
        );
        pool.set_bend(2.0_f64.powf(2.0 / 12.0));
        assert_eq!(
            full(&pool),
            BENT_VOICES,
            "⛔⛔ a bend over a busy pool left more than the ceiling at full level"
        );
        // ⚠ The quietest went: every voice still at full level is louder than every faded one.
        let loudest_faded = pool
            .voices
            .iter()
            .filter(|voice| voice.fade_step > 0.0)
            .map(Voice::loudness)
            .fold(0.0_f64, f64::max);
        assert!(
            pool.voices
                .iter()
                .filter(|voice| voice.is_active() && voice.fade_step == 0.0)
                .all(|voice| voice.loudness() >= loudest_faded),
            "⛔⛔ a louder voice faded before a quieter one"
        );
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
        // ⛔ **CRD12: the envelope starts from silence for the new note.** A
        // one-shot that ran off the end of its arena leaves its voice idle with
        // the envelope still at full, and the old `Adsr::note_on` started the
        // attack from wherever the level was — so the next note in that voice
        // had no attack at all, which on a slow pad is a click. ⚠ Since
        // TASK-380 the envelope is `contour`'s, started from the top.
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
        let level = pool.voices[0].level;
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

    // ─────────────────────────────────────────────────────────────────────
    // ⛔⛔ TASK-380: what a drum pad asks of a voice — Freally Handscore's drum
    // machine (its FR-144), merged onto the one sampler voice rather than
    // brought in as a second one.
    // ─────────────────────────────────────────────────────────────────────

    /// A rising ramp, 0.5 to 1.0, so a read's place in the sample shows.
    fn ramp(frames: usize) -> Arc<SampleData> {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let lane: Vec<f32> = (0..frames)
            .map(|n| (0.5 + 0.5 * n as f64 / frames as f64) as f32)
            .collect();
        Arc::new(SampleData::from_lanes(lane.clone(), lane, 48_000.0))
    }

    /// `frames` of the pool, each frame's pair.
    fn run(pool: &mut Pool, frames: usize) -> Vec<(f64, f64)> {
        (0..frames).map(|_| pool.render()).collect()
    }

    #[test]
    fn the_envelope_reaches_its_peak_when_its_attack_says() {
        // ⛔⛔ **One envelope runtime, and it keeps its times** — TASK-378's
        // `contour`, which replaced the pool's own ADSR. ▶ That one was an
        // exponential with an overshoot target: measured by TASK-378, a 10 ms
        // attack reached full at 17.9 ms and a 100 ms attack never did. A pad's
        // attack is a number a producer dials and expects to hear.
        let data = flat(48_000, 1.0);
        for attack_ms in [10.0, 100.0] {
            let mut pool = Pool::new(1, 48_000.0);
            let mut hit = strike(&data);
            hit.envelope.attack_s = attack_ms / 1_000.0;
            pool.note_on(&hit);
            let frames = run(&mut pool, 9_600);
            let peak_at = frames
                .iter()
                .position(|(left, _)| *left >= 0.999_9)
                .expect("it never reached full");
            #[allow(clippy::cast_precision_loss)]
            let ms = peak_at as f64 / 48.0;
            assert!(
                (ms - attack_ms).abs() < 0.1,
                "a {attack_ms} ms attack peaked at {ms:.2} ms"
            );
        }
    }

    #[test]
    fn a_voice_pans_by_the_balance_law() {
        // ⚠ The house balance (`level::balance_gains`), which is Handscore's
        // pad pan too: one side turned down, the other untouched, so a centred
        // pad is the sample as it is.
        let data = flat(4_800, 0.5);
        let mut pool = Pool::new(1, 48_000.0);
        let shaping = Shaping {
            pan: 0.5,
            ..Shaping::PLAIN
        };
        pool.note_on_shaped(&strike(&data), &shaping);
        let (left, right) = run(&mut pool, 200)[100];
        assert!((right - 0.5).abs() < 1e-9, "the right side moved: {right}");
        assert!(
            (left - 0.25).abs() < 1e-9,
            "the left side was not halved: {left}"
        );
    }

    #[test]
    fn a_shaped_level_goes_past_unity() {
        // ⚠ A pad at +12 dB is four times as loud, which a velocity — held to
        // one — could never carry.
        let data = flat(4_800, 0.125);
        let mut pool = Pool::new(1, 48_000.0);
        let shaping = Shaping {
            level: 4.0,
            ..Shaping::PLAIN
        };
        pool.note_on_shaped(&strike(&data), &shaping);
        let (left, right) = run(&mut pool, 200)[100];
        assert!(
            (left - 0.5).abs() < 1e-9 && (right - 0.5).abs() < 1e-9,
            "{left} {right}"
        );
    }

    #[test]
    fn a_trimmed_voice_stops_at_its_end() {
        let data = ramp(4_800);
        let mut pool = Pool::new(1, 48_000.0);
        let shaping = Shaping {
            end: Some(1_000.0),
            ..Shaping::PLAIN
        };
        pool.note_on_shaped(&strike(&data), &shaping);
        let frames = run(&mut pool, 1_200);
        assert!(frames[999].0 > 0.5, "it stopped early");
        assert!(
            frames[1_000..].iter().all(|(left, _)| *left == 0.0),
            "it played past its trim"
        );
        assert_eq!(pool.sounding(), 0, "the voice outlived its trim");
    }

    #[test]
    fn a_reversed_voice_reads_its_trim_backwards() {
        // ⚠ From the trim's end back to its start — Handscore's reverse, an
        // edit kept as a number beside the untouched sample.
        let data = ramp(4_800);
        let mut pool = Pool::new(1, 48_000.0);
        let mut hit = strike(&data);
        hit.start = 1_000.0;
        let shaping = Shaping {
            end: Some(2_000.0),
            reverse: true,
            ..Shaping::PLAIN
        };
        pool.note_on_shaped(&hit, &shaping);
        let frames = run(&mut pool, 1_200);
        let expected = |at: f64| 0.5 + 0.5 * at / 4_800.0;
        assert!(
            (frames[0].0 - expected(1_999.0)).abs() < 1e-6,
            "it did not begin at the trim's end: {}",
            frames[0].0
        );
        assert!(frames[10].0 > frames[500].0, "it is not falling");
        assert!(
            (frames[999].0 - expected(1_000.0)).abs() < 1e-6,
            "it did not end at the trim's start: {}",
            frames[999].0
        );
        assert!(frames[1_000..].iter().all(|(left, _)| *left == 0.0));
    }

    #[test]
    fn a_layer_with_nothing_inside_its_trim_plays_nothing() {
        // ⛔ **R2-11 (TASK-387).** A reversed layer starts on its trim's last
        // frame, `trim_to − 1` — so a trim with nothing in it (a start past
        // the end, which a pad's Start can make) started one frame BEFORE the
        // trim and played it. ⚠ Forward, the same voice read the frame at the
        // trim's start, which is past its end. Nothing is started, and no
        // voice is claimed — or stolen — for it.
        let data = ramp(4_800);
        for reverse in [true, false] {
            let mut pool = Pool::new(2, 48_000.0);
            let mut hit = strike(&data);
            hit.start = 1_000.0;
            let shaping = Shaping {
                end: Some(1_000.0),
                reverse,
                ..Shaping::PLAIN
            };
            pool.note_on_shaped(&hit, &shaping);
            assert_eq!(
                pool.sounding(),
                0,
                "an empty trim (reverse {reverse}) took a voice"
            );
            let frames = run(&mut pool, 64);
            assert!(
                frames
                    .iter()
                    .all(|(left, right)| *left == 0.0 && *right == 0.0),
                "an empty trim (reverse {reverse}) played {:?}",
                frames[0]
            );
        }
    }

    #[test]
    fn the_fades_are_inside_the_trim() {
        let data = flat(4_800, 1.0);
        let mut pool = Pool::new(1, 48_000.0);
        let shaping = Shaping {
            end: Some(2_000.0),
            fade_in: 100.0,
            fade_out: 400.0,
            ..Shaping::PLAIN
        };
        pool.note_on_shaped(&strike(&data), &shaping);
        let frames = run(&mut pool, 2_100);
        assert!(
            (frames[50].0 - 0.5).abs() < 0.02,
            "half way in: {}",
            frames[50].0
        );
        assert!(
            (frames[1_000].0 - 1.0).abs() < 1e-9,
            "full between the fades"
        );
        assert!(
            (frames[1_800].0 - 0.5).abs() < 0.02,
            "half way out: {}",
            frames[1_800].0
        );
        assert!(frames[1_999].0 < 0.01, "it did not fade to its end");
    }

    #[test]
    fn a_filter_envelope_falls_on_its_own_time() {
        // ⛔ **A drum's filter sweep is its own decay from the hit** — here
        // 60 dB in half a second, so open in its first ten milliseconds and
        // closed by the hundred-and-ninetieth —
        // Handscore's pad filter. Following the amplitude envelope, it would
        // stay open for as long as a held pad sustains, and a closing sweep on
        // a struck drum would be impossible.
        let tone = |hz: f64| {
            let lane: Vec<f32> = (0..48_000)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let at = f64::from(n) / 48_000.0;
                    #[allow(clippy::cast_possible_truncation)]
                    let value = (core::f64::consts::TAU * hz * at).sin() as f32;
                    value
                })
                .collect();
            Arc::new(SampleData::from_lanes(lane.clone(), lane, 48_000.0))
        };
        let level = |hz: f64, from: usize, to: usize| {
            let mut pool = Pool::new(1, 48_000.0);
            let mut hit = strike(&tone(hz));
            hit.filter = Some(VoiceFilter {
                kind: FilterKind::Low,
                hz: 200.0,
                q: core::f64::consts::FRAC_1_SQRT_2,
                env_octaves: 5.0,
            });
            let shaping = Shaping {
                filter_decay_s: Some(0.5),
                ..Shaping::PLAIN
            };
            pool.note_on_shaped(&hit, &shaping);
            run(&mut pool, to)[from..]
                .iter()
                .fold(0.0_f64, |top, (left, _)| top.max(left.abs()))
        };
        let open = level(3_000.0, 200, 600);
        let closed = level(3_000.0, 9_000, 9_600);
        assert!(open > 0.5, "the sweep never opened: {open}");
        assert!(
            crate::level::to_db(closed / open) < -20.0,
            "held at full, the filter did not close on its own time: {open} then {closed}"
        );
    }

    #[test]
    fn a_shaped_envelope_holds_then_decays() {
        // ⚠ A pad's envelope is a whole `contour` shape: here DAHDSR with a
        // 20 ms hold, decaying to half.
        let data = flat(48_000, 1.0);
        let mut pool = Pool::new(1, 48_000.0);
        let shaping = Shaping {
            envelope: Some(crate::contour::Envelope {
                on: true,
                a: crate::contour::Shape::dahdsr(0.0, 1.0, 20.0, 10.0, 0.5, 50.0),
                ..crate::contour::Envelope::default()
            }),
            ..Shaping::PLAIN
        };
        pool.note_on_shaped(&strike(&data), &shaping);
        let frames = run(&mut pool, 4_800);
        assert!(
            (frames[48 + 480].0 - 1.0).abs() < 1e-6,
            "not held at the top"
        );
        assert!((frames[2_400].0 - 0.5).abs() < 1e-3, "not at its sustain");
    }
}
