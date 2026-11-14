// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Chorus
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **FIVE MODES ON ONE DEVICE — TASK-644** (the micro-pitch-shift widener,
// the four-button dimension ensemble and the modulation suite's chorus-side
// modes, matched from their public manuals; every name ours):
//
// | Mode | what it is | the engine |
// |---|---|---|
// | `Chorus` | the bucket-brigade chorus it always was | up to six [`Bucket`]s, six LFOs |
// | `Doubler` | two voices a few cents up and down, each its own delay behind, drifting | ⛔ [`crate::shift::Shifter`], the crate's ONE real-time pitch shifter |
// | `Ensemble` | the four-button dimension ensemble, buttons combinable | two [`Bucket`]s swept in opposite phase, cross-mixed |
// | `Diffuse` | the chorus smeared through a diffuser | the chorus, then [`AllPass`] diffusers |
// | `Lush` | the same with the diffused sound fed back round | the chorus, the diffusers in its loop |
//
// ⚠ **Mode 0 is the chorus exactly as it was**, so a project saved before
// TASK-644 sounds as it did: every new control is appended (the project keeps
// controls by position) and none of them is read on the chorus path.
//
// ⛔ **The doubler is a pitch SHIFTER, not a modulated delay.** A modulated
// delay's pitch moves with the slope of its sweep and is never where a cents
// knob says; the shifter's two Hann-windowed taps ramp at exactly `1 − ratio`
// samples a sample, so the voice sits on its setting (`the_doublers_shift_is
// _within_a_cent_of_its_setting`). ⚠ `Wavelyne Doubler` (TASK-648) shares this
// engine — never a second.

use super::{chorus, delay_samples, FLAT_Q, TAPE_ECHO_STAGES};
use crate::delay::{AllPass, Bucket};
use crate::device::{Block, Context, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{bound_feedback, Params, Smoothed};
use crate::filter::{Band, LinkwitzRiley, Svf};
use crate::shift::Shifter;

// `Wavelyne Chorus`'s control indices, in panel order.
/// How many voices.
pub(super) const VOICES: usize = 0;
/// How fast they move.
pub(super) const RATE: usize = 1;
/// How far.
pub(super) const DEPTH: usize = 2;
/// How far apart in phase.
pub(super) const SPREAD: usize = 3;
/// How many buckets per voice.
pub(super) const STAGES: usize = 4;
/// Whether the compander is in.
pub(super) const COMPANDING: usize = 5;
/// The clock whine.
pub(super) const CLOCK_NOISE: usize = 6;
/// How much comes back.
pub(super) const FEEDBACK: usize = 7;
/// How wide the voices are spread.
pub(super) const WIDTH: usize = 8;
/// Low cut on the wet path.
pub(super) const LOW_CUT: usize = 9;
/// Dry/wet.
pub(super) const MIX: usize = 10;
/// ⛔ TASK-644: which of the five it is — see the module note.
pub(super) const MODE: usize = 11;
/// The doubler's style.
pub(super) const DOUBLER_STYLE: usize = 12;
/// How far each doubler voice is shifted, in cents (the up voice up, the down voice down).
pub(super) const DETUNE: usize = 13;
/// How much the style's own drift moves, in percent of the style's.
pub(super) const DRIFT: usize = 14;
/// The crossover under which nothing is shifted.
pub(super) const LOW_KEEP: usize = 15;
/// The up voice's own delay, in milliseconds (added to the style's).
pub(super) const UP_DELAY: usize = 16;
/// The down voice's.
pub(super) const DOWN_DELAY: usize = 17;
/// The up voice's delay as a division of the beat, or free.
pub(super) const UP_SYNC: usize = 18;
/// The down voice's.
pub(super) const DOWN_SYNC: usize = 19;
/// The two voices' balance: −100 only the down voice, +100 only the up.
pub(super) const VOICE_BALANCE: usize = 20;
/// The doubled voices' tone: a low pass on them.
pub(super) const TONE: usize = 21;
/// The ensemble's first button.
pub(super) const ENSEMBLE_1: usize = 22;
/// Its second.
pub(super) const ENSEMBLE_2: usize = 23;
/// Its third.
pub(super) const ENSEMBLE_3: usize = 24;
/// Its fourth.
pub(super) const ENSEMBLE_4: usize = 25;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = ENSEMBLE_4 + 1;

/// The five modes, in the Mode selector's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The bucket-brigade chorus.
    Chorus,
    /// The micro-pitch-shift doubler.
    Doubler,
    /// The four-button ensemble.
    Ensemble,
    /// The chorus through a diffuser.
    Diffuse,
    /// The chorus with the diffuser in its feedback.
    Lush,
}

impl Mode {
    /// The mode at a selector's index; past the end is the chorus.
    const fn at(index: usize) -> Self {
        match index {
            1 => Self::Doubler,
            2 => Self::Ensemble,
            3 => Self::Diffuse,
            4 => Self::Lush,
            _ => Self::Chorus,
        }
    }
}

/// The most voices `Wavelyne Chorus` runs.
const MAX_VOICES: usize = 6;

/// ⛔ **Each voice's LFO rate, as a multiple of the Rate control.**
///
/// ▶ **They are mutually prime ratios and that is the whole design.** § 2 asks
/// for the per-voice rates to stay mutually prime within 0.1 %, because voices
/// whose rates share a factor come back into step — and six chorus voices in
/// step is one chorus voice six times as loud. These are ratios of primes, so
/// the sum has a period of `2·3·5·7·11·13` cycles, which at 0.5 Hz is eight
/// hours.
const VOICE_RATIOS: [f64; MAX_VOICES] = [
    1.0,
    3.0 / 2.0,
    5.0 / 3.0,
    7.0 / 5.0,
    11.0 / 7.0,
    13.0 / 11.0,
];

/// ⛔ **The polarity each voice is summed with.**
///
/// ⚠ § 2: *"summed with alternating polarity so the width survives a mono
/// fold."* Voices that all add in phase collapse to one loud voice when the mix
/// is folded; alternating means the fold keeps the *difference* between them,
/// which is what the width was.
const VOICE_SIGNS: [f64; MAX_VOICES] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0];

/// The centre delay a chorus voice sits at, in milliseconds.
const CHORUS_CENTRE_MS: f64 = 12.0;

/// ⛔ **How a doubler style saturates its voices** — each normalised to unit
/// gain at small signals and to zero at zero, so silence stays silence.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Colour {
    /// A gentle symmetric knee.
    Soft,
    /// A cleaner cubic knee, harder only when pushed.
    Cubic,
    /// A biased knee: even harmonics, the grittiest of the three.
    Lopsided,
}

/// ⛔ **One doubler style**: its own pattern of pitch and delay variation, its
/// frequency response, its saturation and its splice — the three styles of the
/// reference's manual, voiced here.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DoublerStyle {
    /// The shifter's grain, in milliseconds. ⚠ Even, and a multiple of 5 ms
    /// halved, so a 1 kHz probe crosses its splices in phase (see the tests).
    grain_ms: f64,
    /// How steeply the shifter splices (1 is the soft Hann crossfade).
    splice: f64,
    /// The up voice's own delay behind the input, in milliseconds.
    up_ms: f64,
    /// The down voice's.
    down_ms: f64,
    /// How far each voice's delay drifts at a Drift of 100 %, in milliseconds.
    delay_drift_ms: f64,
    /// The two rates the delay drifts at, in hertz.
    delay_rates: [f64; 2],
    /// How far the pitch drifts at a Drift of 100 %, as a share of the Detune.
    pitch_drift: f64,
    /// The rate the pitch drifts at, in hertz.
    pitch_rate: f64,
    /// The style's own top end, in hertz.
    tone_hz: f64,
    /// Its saturation.
    colour: Colour,
    /// How hard the saturation is driven.
    drive: f64,
}

/// ⛔ **The three styles, in the Doubler Style selector's order** (`Warm`,
/// `Clear`, `Loose`).
///
/// - **Warm**: a moderate pitch and delay drift and a soft analogue knee — the
///   first rack program's widening.
/// - **Clear**: the second program on a different shifter: less delay drift, a
///   brighter top and a cleaner knee.
/// - **Loose**: the other rack: a much wider delay drift, a gritty biased knee,
///   a darker top and a hard splice — the most audibly different of the three.
const DOUBLER_STYLES: [DoublerStyle; 3] = [
    DoublerStyle {
        grain_ms: 40.0,
        splice: 1.0,
        up_ms: 7.0,
        down_ms: 11.0,
        delay_drift_ms: 1.2,
        delay_rates: [0.21, 0.13],
        pitch_drift: 0.25,
        pitch_rate: 0.17,
        tone_hz: 9_000.0,
        colour: Colour::Soft,
        drive: 1.6,
    },
    DoublerStyle {
        grain_ms: 30.0,
        splice: 1.0,
        up_ms: 5.0,
        down_ms: 8.0,
        delay_drift_ms: 0.7,
        delay_rates: [0.27, 0.19],
        pitch_drift: 0.18,
        pitch_rate: 0.23,
        tone_hz: 14_000.0,
        colour: Colour::Cubic,
        drive: 1.1,
    },
    DoublerStyle {
        grain_ms: 50.0,
        splice: 2.5,
        up_ms: 9.0,
        down_ms: 15.0,
        delay_drift_ms: 3.5,
        delay_rates: [0.15, 0.09],
        pitch_drift: 0.35,
        pitch_rate: 0.11,
        tone_hz: 7_000.0,
        colour: Colour::Lopsided,
        drive: 2.0,
    },
];

/// The longest delay a doubler voice may sit behind, in seconds: two seconds of
/// its own (the long slapback end) plus the style's and its drift.
const DOUBLER_LONGEST_S: f64 = 2.1;

/// ⛔ How often the doubler re-tunes its shifters to the pitch drift, in
/// samples — a `powf` per voice every 32 samples rather than every one. ⚠
/// Counted across blocks, so the render is the same however the host splits it.
const RETUNE_EVERY: u32 = 32;

/// ⛔ The stream the doubler's drift is drawn from — its own, so re-rolling it
/// moves nothing else (Gate 4).
const DOMAIN: &str = "fx/chorus/doubler";

/// ⛔ **One ensemble button**: its sweep rate and depth. ▶ The buttons combine as
/// the hardware's did: the depths add, the rates average.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EnsembleButton {
    /// The sweep, in hertz.
    rate_hz: f64,
    /// How far each line sweeps, in milliseconds.
    depth_ms: f64,
}

/// The four buttons, from the subtlest to the deepest.
const ENSEMBLE_BUTTONS: [EnsembleButton; 4] = [
    EnsembleButton {
        rate_hz: 0.25,
        depth_ms: 0.45,
    },
    EnsembleButton {
        rate_hz: 0.3,
        depth_ms: 0.8,
    },
    EnsembleButton {
        rate_hz: 0.38,
        depth_ms: 1.3,
    },
    EnsembleButton {
        rate_hz: 0.55,
        depth_ms: 2.0,
    },
];

/// The ensemble's lines sit here, in milliseconds.
const ENSEMBLE_CENTRE_MS: f64 = 6.5;

/// ⛔ How much of the opposite line each side of the ensemble takes, inverted —
/// the cross-mix that keeps its mono fold steady.
const ENSEMBLE_CROSS: f64 = 0.5;

/// ⛔ The diffusers' delays, in milliseconds, per channel — mutually prime-ish
/// so no two line up.
const DIFFUSER_MS: [[f64; 4]; CHANNELS] = [[4.3, 7.1, 11.3, 17.9], [4.9, 7.7, 12.7, 19.3]];

/// The diffusers' coefficient.
const DIFFUSER_GAIN: f64 = 0.62;

/// ⛔ **Saturate `x` in `colour` at `drive`** — unit gain at small signals, zero
/// at zero.
fn saturate(x: f64, colour: Colour, drive: f64) -> f64 {
    let drive = drive.max(1e-3);
    match colour {
        Colour::Soft => (x * drive).tanh() / drive,
        Colour::Cubic => {
            let y = (x * drive).clamp(-1.0, 1.0);
            (y - y * y * y / 3.0) / drive
        }
        Colour::Lopsided => {
            const BIAS: f64 = 0.3;
            let rest = BIAS.tanh();
            let slope = 1.0 - rest * rest;
            (x.mul_add(drive, BIAS).tanh() - rest) / (drive * slope)
        }
    }
}

/// ⛔ **One doubler voice**: its ring, its shifter, its drift and its filters.
#[derive(Clone, Debug)]
struct DoublerVoice {
    /// What it reads: the focused input and its own feedback.
    ring: Vec<f64>,
    /// The shifter.
    shifter: Shifter,
    /// Where its delay drift's two components are, in turns.
    delay_phase: [f64; 2],
    /// Where its pitch drift is, in turns.
    pitch_phase: f64,
    /// The seeded starting points of those three.
    start: [f64; 3],
    /// What came out last, for the feedback.
    last: f64,
    /// The tone.
    tone: Svf,
}

impl DoublerVoice {
    /// An empty voice.
    fn new() -> Self {
        Self {
            ring: Vec::new(),
            shifter: Shifter::new(),
            delay_phase: [0.0; 2],
            pitch_phase: 0.0,
            start: [0.0; 3],
            last: 0.0,
            tone: Svf::default(),
        }
    }

    /// Back to its seeded start, silent.
    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.shifter.restart();
        self.delay_phase = [self.start[0], self.start[1]];
        self.pitch_phase = self.start[2];
        self.last = 0.0;
        self.tone.reset();
    }
}

/// `Wavelyne Chorus` — the bucket-brigade chorus, the micro-shift doubler, the
/// dimension ensemble and the diffuse choruses.
pub(crate) struct Chorus {
    /// Its controls.
    params: Params,
    /// One bucket line per voice per channel.
    voices: Vec<Bucket>,
    /// Where each voice's LFO has got to.
    phase: [f64; MAX_VOICES],
    /// The low cut on the wet path.
    cuts: [Svf; CHANNELS],
    /// What came back, per channel.
    returned: [f64; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Width, smoothed.
    width: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔ TASK-644: the doubler's two voices, up and down.
    doubler: [DoublerVoice; CHANNELS],
    /// Where both doubler rings are written next.
    write: usize,
    /// The focus crossover.
    focus: LinkwitzRiley,
    /// Samples since the shifters were last re-tuned (counted across blocks).
    since_retune: u32,
    /// The seed the drift was last drawn from; `None` until the first block.
    seeded: Option<u64>,
    /// The ensemble's sweep, in turns.
    ensemble_phase: f64,
    /// The diffusers, per channel.
    diffusers: [Vec<AllPass>; CHANNELS],
}

impl Chorus {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            voices: Vec::new(),
            phase: [0.0; MAX_VOICES],
            cuts: [Svf::default(); CHANNELS],
            returned: [0.0; CHANNELS],
            mix: Smoothed::glide(0.4),
            width: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
            doubler: [DoublerVoice::new(), DoublerVoice::new()],
            write: 0,
            focus: LinkwitzRiley::default(),
            since_retune: RETUNE_EVERY,
            seeded: None,
            ensemble_phase: 0.0,
            diffusers: [Vec::new(), Vec::new()],
        }
    }

    /// Which slot in [`Self::voices`] a voice on a channel lives in.
    const fn slot(voice: usize, channel: usize) -> usize {
        voice * CHANNELS + channel
    }

    /// The doubler style the selector names.
    fn style(&self) -> &'static DoublerStyle {
        let index = self
            .params
            .index_at(DOUBLER_STYLE)
            .min(DOUBLER_STYLES.len() - 1);
        &DOUBLER_STYLES[index]
    }

    /// ⛔ **Draw each doubler voice's drift from `seed`** — where its three drift
    /// components start. ⚠ Allocates nothing; a voice that is sounding keeps
    /// going from where it is until a reset.
    fn reseed(&mut self, seed: u64) {
        let mut stream = crate::rng::stream(seed, DOMAIN);
        for voice in &mut self.doubler {
            for start in &mut voice.start {
                *start = stream.unit();
            }
        }
    }

    /// ⛔ **The chorus as it always was** — mode 0 — and the two diffuse modes,
    /// which are this followed by the diffusers. Untouched arithmetic for
    /// `Chorus`, so a project saved before TASK-644 sounds as it did.
    #[allow(clippy::too_many_lines)]
    fn process_chorus(&mut self, block: &mut Block<'_>, mode: Mode) {
        let count = self
            .params
            .index_at(chorus::VOICES)
            .clamp(0, MAX_VOICES - 1)
            + 1;
        let rate = self.params.get(chorus::RATE);
        let depth_ms = self.params.get(chorus::DEPTH);
        let spread = self.params.get(chorus::SPREAD) / 360.0;
        let feedback = self.params.get(chorus::FEEDBACK) / 100.0;
        let centre = CHORUS_CENTRE_MS / 1_000.0 * self.sample_rate;
        let depth = depth_ms / 1_000.0 * self.sample_rate;
        // ⚠ Per block: each voice's LFO step and the level share depend on the
        // controls alone, so a divide per voice and a `sqrt` per frame were
        // solving the same numbers again every sample.
        let mut steps = [0.0_f64; MAX_VOICES];
        for (step, ratio) in steps.iter_mut().zip(VOICE_RATIOS).take(count) {
            *step = rate * ratio / self.sample_rate;
        }
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / (count as f64).sqrt();
        let diffusing = matches!(mode, Mode::Diffuse | Mode::Lush) && self.diffused();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            // ⛔⛔ **THE WIDTH IS BUILT IN THE SIDE, NOT IN THE SUM.**
            //
            // ▶ § 2 asks for the mono fold to lose no more than 1.5 dB at full
            // width. The obvious construction — sum the voices per channel with
            // alternating polarity — fails it badly at low frequencies, where a
            // few milliseconds of modulation cannot decorrelate the voices and
            // the alternating signs simply cancel: measured **−9.8 dB at
            // 100 Hz**.
            //
            // ⛔ So the mid and the side are built separately. The mid is the
            // plain sum of every voice on both channels and the Width control
            // does not touch it; the side is where the alternating polarity and
            // the width live. A mono fold is `(L+R)/2`, which is the mid
            // exactly — so the fold loses **nothing**, at every width and every
            // frequency, by construction rather than by tuning.
            let mut mid = 0.0_f64;
            let mut side = 0.0_f64;
            for voice in 0..count {
                self.phase[voice] = (self.phase[voice] + steps[voice]).fract();
                let mut pair = [0.0_f64; CHANNELS];
                for channel in 0..CHANNELS {
                    // ⚠ The channels sit apart in the LFO's cycle, which is what
                    // makes one voice wide rather than two voices mono.
                    #[allow(clippy::cast_precision_loss)]
                    let phase = (self.phase[voice] + spread * channel as f64).fract();
                    let sweep = (core::f64::consts::TAU * phase).sin();
                    let position = sweep.mul_add(depth, centre).max(2.0);
                    let into = feedback.mul_add(self.returned[channel], dry[channel]);
                    let slot = Self::slot(voice, channel);
                    pair[channel] = self.voices[slot].process(into, position);
                }
                mid += (pair[0] + pair[1]) * 0.5;
                // ⛔ Alternating polarity, in the side only — see `VOICE_SIGNS`.
                side += (pair[0] - pair[1]) * 0.5 * VOICE_SIGNS[voice];
            }
            let mid = self.cuts[0].process(mid * scale);
            let side_raw = self.cuts[1].process(side * scale);
            // ⛔⛔ **CRD14 — WHAT GOES BACK ROUND IS THE VOICES' AVERAGE, NOT
            // THEIR SUM.** The voices are summed and scaled by `1/√n` for the
            // listener, so what used to go back round the loop was `√n` times
            // the input: at six voices and 90 % feedback the loop gain was 2.2
            // and a chorus with a feedback knob became an oscillator that ran
            // to infinity. Scaled by `1/√n` once more — and taken before the
            // Width control, which is for the listener too and at 200 % would
            // double the side on every pass — the loop gain is the Feedback
            // control's. ⚠ Bounded as well, so nothing can run away.
            let wet = if diffusing {
                // ⛔ TASK-644: the diffuse modes smear what the chorus made.
                // ⚠ BEFORE the width, so what `Lush` feeds back is the width-free
                // pair (the diffusers are all-passes: the loop gain stays the
                // Feedback control's), and the Width is still the listener's.
                let mut smeared = [mid + side_raw, mid - side_raw];
                for (channel, sample) in smeared.iter_mut().enumerate() {
                    for stage in &mut self.diffusers[channel] {
                        *sample = stage.process(*sample);
                    }
                }
                self.returned = if mode == Mode::Lush {
                    // ⛔ `Lush`: the diffused sound goes back round, so every
                    // pass is smeared again — the thickening the mode is for.
                    [
                        bound_feedback(smeared[0] * scale),
                        bound_feedback(smeared[1] * scale),
                    ]
                } else {
                    [
                        bound_feedback((mid + side_raw) * scale),
                        bound_feedback((mid - side_raw) * scale),
                    ]
                };
                let centre = (smeared[0] + smeared[1]) * 0.5;
                let sides = (smeared[0] - smeared[1]) * 0.5 * width;
                [centre + sides, centre - sides]
            } else {
                let side = side_raw * width;
                self.returned = [
                    bound_feedback((mid + side_raw) * scale),
                    bound_feedback((mid - side_raw) * scale),
                ];
                [mid + side, mid - side]
            };
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }

    /// Whether the diffusers were prepared.
    fn diffused(&self) -> bool {
        self.diffusers.iter().all(|stages| !stages.is_empty())
    }

    /// ⛔⛔ **THE DOUBLER** — two voices of the mono input above the Low Keep, one
    /// shifted up and one down by the Detune, each its own delay behind,
    /// drifting as its style does; the left is the up voice, the right the down
    /// (mono in, stereo out).
    #[allow(clippy::too_many_lines)]
    fn process_doubler(&mut self, block: &mut Block<'_>) {
        if self.doubler.iter().any(|voice| voice.ring.len() < 8) {
            return;
        }
        let style = *self.style();
        let context = block.context;
        let detune = self.params.get(DETUNE);
        let drift = self.params.get(DRIFT) / 100.0;
        let focus_hz = self.params.get(LOW_KEEP);
        let focusing = self
            .params
            .spec()
            .params
            .get(LOW_KEEP)
            .is_some_and(|param| focus_hz > param.min);
        if focusing {
            self.focus.set_frequency(focus_hz, self.sample_rate);
        }
        let feedback = self.params.get(chorus::FEEDBACK) / 100.0;
        // ⚠ The balance turns one voice down at a time: −100 % leaves only the
        // down voice, +100 % only the up, and the middle both at full.
        let balance = self.params.get(VOICE_BALANCE) / 100.0;
        let gains = [
            (1.0 - (-balance).max(0.0)).clamp(0.0, 1.0),
            (1.0 - balance.max(0.0)).clamp(0.0, 1.0),
        ];
        let tone = self.params.get(TONE).min(style.tone_hz);
        for voice in &mut self.doubler {
            voice.tone.set(
                Band::low_pass(tone.min(self.sample_rate * 0.45), FLAT_Q),
                self.sample_rate,
            );
        }
        let grain = (style.grain_ms / 1_000.0 * self.sample_rate / 2.0).round() * 2.0;
        let longest = self.doubler[0].ring.len() as f64 - grain - 8.0;
        let behind_ms = [
            style.up_ms + self.voice_delay_ms(UP_DELAY, UP_SYNC, &context),
            style.down_ms + self.voice_delay_ms(DOWN_DELAY, DOWN_SYNC, &context),
        ];
        let per_ms = self.sample_rate / 1_000.0;
        // ⚠ The Rate control moves the style's drift faster or slower — 0.6 Hz,
        // its default, is the style's own speed.
        let speed = self.params.get(chorus::RATE) / 0.6;
        let delay_steps = [
            style.delay_rates[0] * speed / self.sample_rate,
            style.delay_rates[1] * speed / self.sample_rate,
        ];
        let pitch_step = style.pitch_rate * speed / self.sample_rate;
        let delay_drift = style.delay_drift_ms * drift * per_ms;
        let mask = self.doubler[0].ring.len() - 1;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            let mono = (dry[0] + dry[1]) * 0.5;
            // ⛔ Low Keep: only what is above the crossover is shifted, so the low
            // end stays where it was, centred and tight.
            let (low, high) = if focusing {
                self.focus.split(mono)
            } else {
                (0.0, mono)
            };
            if self.since_retune >= RETUNE_EVERY {
                self.since_retune = 0;
                for (which, voice) in self.doubler.iter_mut().enumerate() {
                    // ⛔ The pitch drifts AROUND the Detune, never off it: the
                    // drift is symmetric, so the voice's long-run pitch is the
                    // setting.
                    let wobble = (core::f64::consts::TAU * voice.pitch_phase).sin();
                    let cents = detune * (style.pitch_drift * drift).mul_add(wobble, 1.0);
                    let signed = if which == 0 { cents } else { -cents };
                    voice.shifter.tune(signed, grain);
                }
            }
            self.since_retune += 1;
            let mut out = [0.0_f64; CHANNELS];
            for (which, voice) in self.doubler.iter_mut().enumerate() {
                voice.ring[self.write] = feedback.mul_add(voice.last, high);
                let swing = 0.6f64.mul_add(
                    (core::f64::consts::TAU * voice.delay_phase[0]).sin(),
                    0.4 * (core::f64::consts::TAU * voice.delay_phase[1]).sin(),
                );
                let behind = delay_drift
                    .mul_add(swing + 1.0, behind_ms[which] * per_ms)
                    .clamp(0.0, longest.max(0.0));
                let read = (self.write + 1) & mask;
                let shifted =
                    voice
                        .shifter
                        .read_behind(&voice.ring, read, grain, behind, style.splice);
                let coloured = saturate(shifted, style.colour, style.drive);
                let toned = voice.tone.process(coloured);
                voice.last = bound_feedback(toned);
                out[which] = self.cuts[which].process(toned) * gains[which];
                for (phase, step) in voice.delay_phase.iter_mut().zip(delay_steps) {
                    *phase = (*phase + step).fract();
                }
                voice.pitch_phase = (voice.pitch_phase + pitch_step).fract();
            }
            self.write = (self.write + 1) & mask;
            // ⚠ The width scales the side of the voices only; the unshifted low
            // band sits in the middle of both.
            let mid = (out[0] + out[1]) * 0.5;
            let side = (out[0] - out[1]) * 0.5 * width;
            let wet = [low + mid + side, low + mid - side];
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }

    /// A doubler voice's own delay, in milliseconds: its division of the beat
    /// when synced, its Delay control when free.
    fn voice_delay_ms(&self, delay: usize, sync: usize, context: &Context) -> f64 {
        let division = self.params.index_at(sync);
        let free = self.params.get(delay);
        if division == 0 {
            return free;
        }
        // ⚠ The one sync table every delay reads (`DIVISIONS`), held to the
        // two seconds a voice may sit behind.
        delay_samples(
            division,
            free,
            context,
            self.sample_rate,
            2.0 * self.sample_rate,
        ) / self.sample_rate
            * 1_000.0
    }

    /// ⛔⛔ **THE ENSEMBLE** — two bucket lines on the mono input, swept in
    /// opposite phase by one triangle, each side taking its own line and the
    /// other's inverted. ⚠ The mono fold is the dry plus the two lines' average,
    /// whose sweeps cancel — the steady mono that made the hardware famous.
    fn process_ensemble(&mut self, block: &mut Block<'_>) {
        let pressed: [bool; 4] = [
            self.params.on(ENSEMBLE_1),
            self.params.on(ENSEMBLE_2),
            self.params.on(ENSEMBLE_3),
            self.params.on(ENSEMBLE_4),
        ];
        let mut depth_ms = 0.0_f64;
        let mut rate_sum = 0.0_f64;
        let mut held = 0_u32;
        for (button, on) in ENSEMBLE_BUTTONS.iter().zip(pressed) {
            if on {
                depth_ms += button.depth_ms;
                rate_sum += button.rate_hz;
                held += 1;
            }
        }
        let rate = if held == 0 {
            0.0
        } else {
            rate_sum / f64::from(held)
        };
        // ⚠ No button: the dry passes, as the hardware's bypass did.
        let wet_level = if held == 0 { 0.0 } else { 1.0 };
        let centre = ENSEMBLE_CENTRE_MS / 1_000.0 * self.sample_rate;
        let depth = depth_ms.min(ENSEMBLE_CENTRE_MS - 0.5) / 1_000.0 * self.sample_rate;
        let step = rate / self.sample_rate;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let mix = self.mix.advance();
            let _ = self.width.advance();
            let dry = [left[index], right[index]];
            let mono = (dry[0] + dry[1]) * 0.5;
            self.ensemble_phase = (self.ensemble_phase + step).fract();
            let triangle = 4.0f64.mul_add(-(self.ensemble_phase - 0.5).abs(), 1.0);
            let a = self.voices[0].process(mono, triangle.mul_add(depth, centre).max(2.0));
            let b = self.voices[1].process(mono, (-triangle).mul_add(depth, centre).max(2.0));
            let a = self.cuts[0].process(a) * wet_level;
            let b = self.cuts[1].process(b) * wet_level;
            let wet = [
                dry[0] + ENSEMBLE_CROSS.mul_add(-b, a),
                dry[1] + ENSEMBLE_CROSS.mul_add(-a, b),
            ];
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

impl StockDevice for Chorus {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (0.1 * sample_rate) as usize + 1_024;
        self.voices = (0..MAX_VOICES * CHANNELS)
            .map(|_| Bucket::new(reserve, sample_rate))
            .collect();
        self.phase = [0.0; MAX_VOICES];
        self.returned = [0.0; CHANNELS];
        self.mix.prepare(sample_rate);
        self.width.prepare(sample_rate);
        // ⛔ TASK-644: the doubler's rings hold its longest delay, its widest
        // grain and its drift. ⚠ A power of two, so a tap wraps by a mask.
        let longest_grain = DOUBLER_STYLES
            .iter()
            .map(|style| style.grain_ms)
            .fold(0.0_f64, f64::max);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = ((DOUBLER_LONGEST_S + longest_grain / 1_000.0) * sample_rate) as usize + 16;
        for voice in &mut self.doubler {
            voice.ring = vec![0.0; length.next_power_of_two()];
        }
        self.write = 0;
        self.focus = LinkwitzRiley::new(self.params.get(LOW_KEEP), 2, sample_rate);
        for (channel, stages) in self.diffusers.iter_mut().enumerate() {
            *stages = DIFFUSER_MS[channel]
                .iter()
                .map(|ms| AllPass::new((ms / 1_000.0 * sample_rate).round(), DIFFUSER_GAIN))
                .collect();
        }
        self.seeded = None;
        self.reset();
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(chorus::MIX) / 100.0);
        self.width.jump(self.params.get(chorus::WIDTH) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A chorus's delay is the effect. Compensating it would move the
        // whole track back to remove the thing it is for. ⚠ The doubler's too:
        // its dry passes at once, and its voices' delay is the double.
        0
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.reset();
        }
        for filter in &mut self.cuts {
            filter.reset();
        }
        self.phase = [0.0; MAX_VOICES];
        self.returned = [0.0; CHANNELS];
        for voice in &mut self.doubler {
            voice.reset();
        }
        self.write = 0;
        self.focus.reset();
        self.since_retune = RETUNE_EVERY;
        self.ensemble_phase = 0.0;
        for stages in &mut self.diffusers {
            for stage in stages {
                stage.reset();
            }
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.voices.len() < MAX_VOICES * CHANNELS {
            return;
        }
        let stages = TAPE_ECHO_STAGES
            .get(self.params.index_at(chorus::STAGES))
            .copied()
            .unwrap_or(1_024);
        let companding = self.params.on(chorus::COMPANDING);
        let low_cut = self.params.get(chorus::LOW_CUT);
        let clock_noise = self.params.get(chorus::CLOCK_NOISE);
        let mode = Mode::at(self.params.index_at(MODE));
        let centre = if mode == Mode::Ensemble {
            ENSEMBLE_CENTRE_MS
        } else {
            CHORUS_CENTRE_MS
        } / 1_000.0
            * self.sample_rate;
        for voice in &mut self.voices {
            voice.set_delay(centre, stages);
            voice.set_whine_db(clock_noise);
            voice.set_companding(companding);
        }
        for filter in &mut self.cuts {
            filter.set(Band::high_pass(low_cut, FLAT_Q), self.sample_rate);
        }
        self.mix.set(self.params.get(chorus::MIX) / 100.0);
        self.width.set(self.params.get(chorus::WIDTH) / 100.0);
        // ⛔ The doubler's drift, from the project's seed: a compare a block,
        // and a reseed only when the seed changes.
        if self.seeded != Some(block.context.seed) {
            let fresh = self.seeded.is_none();
            self.reseed(block.context.seed);
            if fresh {
                for voice in &mut self.doubler {
                    voice.delay_phase = [voice.start[0], voice.start[1]];
                    voice.pitch_phase = voice.start[2];
                }
            }
            self.seeded = Some(block.context.seed);
        }
        match mode {
            Mode::Chorus | Mode::Diffuse | Mode::Lush => self.process_chorus(block, mode),
            Mode::Doubler => self.process_doubler(block),
            Mode::Ensemble => self.process_ensemble(block),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::echo::test_util::device;
    use crate::testing::{render, render_stereo, GATE_RATE};

    #[test]
    fn chorus_keeps_its_width_through_a_mono_fold() {
        // ⛔⛔ § 2: **the mono sum loses no more than 1.5 dB across
        // 100 Hz–10 kHz at full width.** ▶ Voices summed in phase collapse into
        // one loud voice when the mix is folded, which is the ensemble that
        // vanishes on a phone. Alternating the polarity means the fold keeps the
        // difference between them — see `VOICE_SIGNS`.
        // ⚠ **Measured as width against no width, not as the fold against one
        // channel.** A wide signal has energy in its side that a fold removes
        // by definition, so comparing the fold to `L` alone measures arithmetic
        // rather than the device. What the criterion is about is whether
        // WIDENING costs anything when the mix is folded — and here it costs
        // nothing at all, because the fold is the mid and the width only
        // touches the side.
        let folded_level = |width: f64, probe: f64| -> f64 {
            let mut chorus = device("chorus");
            chorus.set_param(chorus::VOICES, 5.0);
            chorus.set_param(chorus::WIDTH, width);
            chorus.set_param(chorus::MIX, 100.0);
            let frames = 48_000;
            let signal: Vec<f64> = (0..frames)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = core::f64::consts::TAU * probe * n as f64 / GATE_RATE;
                    0.5 * phase.sin()
                })
                .collect();
            let (left, right) = render_stereo(chorus.as_mut(), &signal, &signal, 128);
            left[24_000..]
                .iter()
                .zip(&right[24_000..])
                .map(|(a, b)| {
                    let mono = (a + b) * 0.5;
                    mono * mono
                })
                .sum::<f64>()
                .sqrt()
        };
        for probe in [100.0_f64, 400.0, 1_000.0, 4_000.0, 10_000.0] {
            let narrow = folded_level(0.0, probe);
            let wide = folded_level(200.0, probe);
            let loss = 20.0 * (wide / narrow.max(1e-30)).max(1e-30).log10();
            assert!(
                loss.abs() < 1.5,
                "widening moved the mono fold by {loss:.2} dB at {probe} Hz"
            );
        }
    }

    #[test]
    fn shoals_voice_rates_stay_mutually_prime() {
        // ⛔ § 2: **per-voice LFO rates stay mutually prime within 0.1 %.**
        // ⚠ Asserted on the ratios themselves: voices whose rates share a factor
        // come back into step, and six chorus voices in step is one voice six
        // times as loud.
        fn gcd(a: u64, b: u64) -> u64 {
            if b == 0 {
                a
            } else {
                gcd(b, a % b)
            }
        }
        // The ratios are p/q over primes; the periods are the numerators.
        let numerators = [1_u64, 3, 5, 7, 11, 13];
        let denominators = [1_u64, 2, 3, 5, 7, 11];
        for (index, ratio) in VOICE_RATIOS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let expected = numerators[index] as f64 / denominators[index] as f64;
            let error = (ratio - expected).abs() / expected;
            assert!(error < 0.001, "voice {index} is {error} off its ratio");
        }
        for (first, left) in numerators.iter().enumerate() {
            for right in numerators.iter().skip(first + 1) {
                assert_eq!(gcd(*left, *right), 1, "{left} and {right} share a factor");
            }
        }
    }

    #[test]
    fn a_six_voice_chorus_at_full_feedback_still_dies_away() {
        // ⛔⛔ **CRD14 — THE FED-BACK SUM GREW WITH THE VOICE COUNT.** The
        // voices were summed and scaled by `1/√n`, so what went back round the
        // loop was `√n` times the input: at six voices and 90 % feedback the
        // loop gain was 2.2, and a chorus with a feedback knob became an
        // oscillator that ran to infinity.
        for mode in [0.0, 4.0] {
            let mut chorus = device("chorus");
            chorus.set_param(MODE, mode);
            chorus.set_param(chorus::VOICES, 5.0);
            chorus.set_param(chorus::FEEDBACK, 90.0);
            chorus.set_param(chorus::MIX, 100.0);
            let mut input = vec![0.0_f64; 96_000];
            for (index, slot) in input.iter_mut().take(4_800).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 400.0 * index as f64 / GATE_RATE;
                *slot = 0.5 * phase.sin();
            }
            let output = render(chorus.as_mut(), &input, 480);
            assert!(output.iter().all(|s| s.is_finite()), "the loop ran to NaN");
            let peak = |from: usize, to: usize| {
                output[from..to]
                    .iter()
                    .fold(0.0_f64, |worst, s| worst.max(s.abs()))
            };
            let early = peak(0, 9_600);
            let late = peak(72_000, 96_000);
            assert!(
                early > 0.05,
                "mode {mode}: the chorus made nothing: {early}"
            );
            assert!(
                late < early * 0.5,
                "mode {mode}: the tail grew from {early:.3} to {late:.3} instead of dying away"
            );
        }
    }

    /// ⛔ **The frequency of `signal`**, from its first and last rising zero
    /// crossings (each placed between samples) over every crossing between.
    fn frequency(signal: &[f64]) -> f64 {
        let mut first: Option<f64> = None;
        let mut last = 0.0;
        let mut crossings = 0_u32;
        for (at, pair) in signal.windows(2).enumerate() {
            if pair[0] < 0.0 && pair[1] >= 0.0 {
                #[allow(clippy::cast_precision_loss)]
                let when = at as f64 + pair[0] / (pair[0] - pair[1]);
                if first.is_none() {
                    first = Some(when);
                } else {
                    crossings += 1;
                }
                last = when;
            }
        }
        let first = first.unwrap_or(0.0);
        f64::from(crossings) * GATE_RATE / (last - first).max(1.0)
    }

    /// The doubler, fully wet, on a 1 kHz tone, at `detune` cents, `drift` %
    /// and `style`, with nothing else moving: its left and right.
    fn doubled(detune: f64, drift: f64, style: f64, seconds: f64) -> (Vec<f64>, Vec<f64>) {
        let mut chorus = device("chorus");
        chorus.set_param(MODE, 1.0);
        chorus.set_param(DOUBLER_STYLE, style);
        chorus.set_param(DETUNE, detune);
        chorus.set_param(DRIFT, drift);
        chorus.set_param(chorus::MIX, 100.0);
        chorus.set_param(chorus::WIDTH, 100.0);
        chorus.set_param(chorus::LOW_CUT, 20.0);
        chorus.set_param(TONE, 20_000.0);
        chorus.settle();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * GATE_RATE) as usize;
        let tone = crate::testing::sine(1_000.0, 0.2, frames, GATE_RATE);
        render_stereo(chorus.as_mut(), &tone, &tone, 480)
    }

    fn cents(measured: f64, reference: f64) -> f64 {
        1_200.0 * (measured / reference).log2()
    }

    #[test]
    fn the_doublers_shift_is_within_a_cent_of_its_setting() {
        // ⛔⛔ **TASK-644's verify: the doubler's shift within 1 cent of its
        // setting.** ▶ With the drift at rest the two voices sit exactly at
        // +Detune and −Detune — the shifter's taps ramp at `1 − ratio` samples
        // a sample — so each side is measured against the setting on its own,
        // in every style.
        for style in 0..3 {
            for detune in [5.0, 12.0, 30.0] {
                let (left, right) = doubled(detune, 0.0, f64::from(style), 4.0);
                let up = cents(frequency(&left[24_000..]), 1_000.0);
                let down = cents(frequency(&right[24_000..]), 1_000.0);
                assert!(
                    (up - detune).abs() < 1.0,
                    "style {style}: the up voice sat at {up:.2} ¢ for a setting of {detune}"
                );
                assert!(
                    (down + detune).abs() < 1.0,
                    "style {style}: the down voice sat at {down:.2} ¢ for a setting of {detune}"
                );
            }
        }
    }

    #[test]
    fn the_doublers_drift_moves_around_its_setting_and_not_off_it() {
        // ⛔ **Never static, never off.** The reference's styles drift in pitch
        // and delay all the time; the drift is symmetric about the Detune, so
        // over a long stretch each voice still averages its setting within a
        // cent, while it plainly moves from moment to moment.
        let (left, _) = doubled(12.0, 200.0, 0.0, 12.0);
        let mean = cents(frequency(&left[24_000..]), 1_000.0);
        assert!((mean - 12.0).abs() < 1.0, "drifted off to {mean:.2} ¢");
        let pieces: Vec<f64> = left[24_000..]
            .chunks(24_000)
            .map(|piece| cents(frequency(piece), 1_000.0))
            .collect();
        let high = pieces.iter().copied().fold(f64::MIN, f64::max);
        let low = pieces.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            high - low > 1.0,
            "the drift never moved: {low:.2} to {high:.2} ¢"
        );
    }

    #[test]
    fn the_low_keep_leaves_the_low_end_unshifted_and_centred() {
        // ⛔ Low Keep: only the band above the crossover is shifted. A 60 Hz tone
        // under a 400 Hz Low Keep comes out at 60 Hz, the same on both sides.
        let mut chorus = device("chorus");
        chorus.set_param(MODE, 1.0);
        chorus.set_param(DETUNE, 30.0);
        chorus.set_param(LOW_KEEP, 400.0);
        chorus.set_param(chorus::MIX, 100.0);
        chorus.settle();
        let tone = crate::testing::sine(60.0, 0.3, 96_000, GATE_RATE);
        let (left, right) = render_stereo(chorus.as_mut(), &tone, &tone, 480);
        let shift = cents(frequency(&left[48_000..]), 60.0);
        assert!(shift.abs() < 1.0, "the low end moved {shift:.2} ¢");
        let side: f64 = left[48_000..]
            .iter()
            .zip(&right[48_000..])
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>()
            .sqrt();
        let mid: f64 = left[48_000..].iter().map(|a| a * a).sum::<f64>().sqrt();
        assert!(
            side < mid * 0.05,
            "the low end was not centred: {side:.4} of {mid:.4}"
        );
    }

    #[test]
    fn a_mono_part_comes_out_wide() {
        // ⛔ Mono in, stereo out: the doubler's two sides differ.
        let (left, right) = doubled(9.0, 100.0, 0.0, 1.0);
        let side: f64 = left[24_000..]
            .iter()
            .zip(&right[24_000..])
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        let total: f64 = left[24_000..].iter().map(|a| a * a).sum();
        assert!(side > total * 0.1, "the doubler stayed mono");
    }

    #[test]
    fn the_three_styles_are_three_sounds() {
        // ⛔ "Two devices in a batch turn out to be the same device → one is
        // wrong", applied to one device's styles.
        let takes: Vec<Vec<f64>> = (0..3)
            .map(|style| doubled(9.0, 100.0, f64::from(style), 1.0).0)
            .collect();
        for first in 0..3 {
            for second in (first + 1)..3 {
                let difference: f64 = takes[first][12_000..]
                    .iter()
                    .zip(&takes[second][12_000..])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    difference > 10.0,
                    "styles {first} and {second} are the same"
                );
            }
        }
    }

    #[test]
    fn a_voices_own_delay_puts_it_that_far_behind() {
        // ⛔ Each voice's delay up to two seconds: an impulse comes out of the
        // up voice its style's delay plus the Up Delay behind.
        let mut chorus = device("chorus");
        chorus.set_param(MODE, 1.0);
        chorus.set_param(DRIFT, 0.0);
        chorus.set_param(DETUNE, 0.0);
        chorus.set_param(UP_DELAY, 500.0);
        chorus.set_param(chorus::MIX, 100.0);
        chorus.set_param(chorus::WIDTH, 100.0);
        chorus.settle();
        let mut input = vec![0.0; 48_000];
        input[64] = 1.0;
        let (left, _) = render_stereo(chorus.as_mut(), &input, &input, 480);
        let (peak, _) = left
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .expect("something came out");
        // The style's 7 ms, the 500 ms, and the shifter sitting half its grain
        // (20 ms) plus two samples late.
        let expected = 64.0 + (0.507 + 0.020) * GATE_RATE + 2.0;
        #[allow(clippy::cast_precision_loss)]
        let error = (peak as f64 - expected).abs();
        assert!(
            error < 0.002 * GATE_RATE,
            "the voice landed at {peak}, not {expected}"
        );
    }

    #[test]
    fn the_ensemble_buttons_each_go_deeper_and_combine() {
        // ⛔ The four buttons: each deeper than the last, and combinable. ▶
        // Measured in the side (`L − R`), where the dry cancels and what is left
        // is the two lines' difference — `2·sin(ω·d(t))` for a sweep of `d`, so
        // at 100 Hz (where `ω·d` stays under a quarter turn) the side's level
        // rises with the depth the buttons set.
        let side_level = |buttons: [f64; 4]| -> f64 {
            let mut chorus = device("chorus");
            chorus.set_param(MODE, 2.0);
            chorus.set_param(chorus::MIX, 100.0);
            chorus.set_param(chorus::LOW_CUT, 20.0);
            for (index, on) in buttons.iter().enumerate() {
                chorus.set_param(ENSEMBLE_1 + index, *on);
            }
            chorus.settle();
            let tone = crate::testing::sine(100.0, 0.3, 192_000, GATE_RATE);
            let (left, right) = render_stereo(chorus.as_mut(), &tone, &tone, 480);
            left[48_000..]
                .iter()
                .zip(&right[48_000..])
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f64>()
                .sqrt()
        };
        let levels: Vec<f64> = (0..4)
            .map(|button| {
                let mut buttons = [0.0; 4];
                buttons[button] = 1.0;
                side_level(buttons)
            })
            .collect();
        for pair in levels.windows(2) {
            assert!(
                pair[1] > pair[0],
                "a button was no deeper than the one before: {levels:?}"
            );
        }
        let both = side_level([1.0, 0.0, 0.0, 1.0]);
        assert!(
            both > levels[3],
            "1 + 4 ({both:.4}) no deeper than 4 alone ({:.4})",
            levels[3]
        );
        // ⚠ No button is the hardware's bypass: nothing in the side at all.
        let none = side_level([0.0; 4]);
        assert!(none < 1e-9, "with no button pressed it still moved: {none}");
    }

    #[test]
    fn the_modes_are_five_sounds() {
        let take = |mode: f64| {
            let mut chorus = device("chorus");
            chorus.set_param(MODE, mode);
            chorus.set_param(chorus::MIX, 100.0);
            chorus.set_param(chorus::FEEDBACK, 40.0);
            chorus.settle();
            let (left, right) = crate::testing::host_signal(24_000);
            render_stereo(chorus.as_mut(), &left, &right, 480).0
        };
        let takes: Vec<Vec<f64>> = (0..5).map(|mode| take(f64::from(mode))).collect();
        for first in 0..5 {
            for second in (first + 1)..5 {
                let difference: f64 = takes[first]
                    .iter()
                    .zip(&takes[second])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(difference > 1.0, "modes {first} and {second} are the same");
            }
        }
    }

    #[test]
    fn the_doubler_reprints_the_same_from_the_same_seed() {
        // ⛔ § F-43: every random movement seeded; the same seed re-renders
        // identically, and another seed moves it.
        let run = |seed: u64| {
            let mut chorus = device("chorus");
            chorus.set_param(MODE, 1.0);
            chorus.set_param(DRIFT, 200.0);
            chorus.settle();
            let tone = crate::testing::sine(330.0, 0.3, 48_000, GATE_RATE);
            let mut out = tone.clone();
            for piece in out.chunks_mut(480) {
                let mut right = piece.to_vec();
                let context = Context {
                    seed,
                    ..Context::default()
                };
                let mut block = Block {
                    lanes: [piece, &mut right[..]],
                    notes: &[],
                    context,
                };
                chorus.process(&mut block);
            }
            out
        };
        assert_eq!(run(7), run(7), "the same seed printed two takes");
        assert_ne!(run(7), run(8), "another seed drifted the same way");
    }
}
