//! ⛔ **One line of `Wavelyne Tape Echo`**: its memory, the medium wrapped round it (the ONE
//! tape engine, a bucket brigade's electronics, or nothing), the tone inside the loop and the
//! finish on the way out (TASK-642).
//!
//! ▶ A line is **read before it is written** each frame, so the device can route every line's
//! return before any line records: a line read at `t` is `t` frames late (see
//! [`Memory::read`]).

use crate::delay::{Bucket, DelayLine};
use crate::devices::amp::tape_machine::{Hiss, HissSettings, MachineDesign, TapeTrack};
use crate::devices::echo_kit::{
    Diffuser, Memory, SatKind, SatTimes, Saturator, TimeHead, WobbleLfo, WobbleShape,
};
use crate::filter::{flush_denormal, Coefficients, LinkwitzRiley, Svf};

/// ⛔ **Where the playback heads sit**, as a fraction of the set time, and how loud each is —
/// a multi-head echo's heads are shorter taps of the same line. ⚠ The fourth (a quarter) is
/// TASK-642's: four heads.
pub(super) const HEADS: [(f64, f64); 4] = [(1.0, 1.0), (0.5, 0.6), (0.75, 0.6), (0.25, 0.6)];

/// ⛔ **What the line's medium is this block.**
#[derive(Clone, Copy, Debug)]
pub(super) enum Voice {
    /// The ONE tape engine, its design and the small-signal gain it is divided by.
    Tape {
        /// The machine solved for the rate.
        design: MachineDesign,
        /// Its small-signal gain.
        norm: f64,
    },
    /// A bucket brigade's electronics.
    Bucket {
        /// Its stages.
        stages: usize,
    },
    /// A memory.
    Digital,
}

/// Where a one-sided wobble goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Target {
    /// The read itself: the repeats and the loop.
    #[default]
    Both,
    /// What goes back round only.
    Feedback,
    /// What is heard only.
    Output,
}

/// ⛔ **What the tone inside the loop does this block.**
#[derive(Clone, Copy, Debug)]
pub(super) struct ToneSet {
    /// The style's band.
    pub(super) band: [Option<Coefficients>; 2],
    /// The style's colour.
    pub(super) colour: Option<Coefficients>,
    /// The Low and High Cut, when they sit in the loop.
    pub(super) cuts: [Option<Coefficients>; 2],
    /// The style editor's EQ, as it decays a repeat each pass.
    pub(super) eq: [Option<Coefficients>; 3],
    /// How it saturates.
    pub(super) sat: SatKind,
    /// How hard.
    pub(super) drive: f64,
    /// The saturators' times.
    pub(super) times: SatTimes,
    /// The three-band compressor in place of the saturator.
    pub(super) split: bool,
    /// A memory's held samples (one is out).
    pub(super) hold: usize,
    /// Its step (zero is out).
    pub(super) quantum: f64,
    /// Dropouts a second (zero is out).
    pub(super) chop_hz: f64,
    /// The diffuser in the loop.
    pub(super) diffuse: bool,
    /// The rate.
    pub(super) sample_rate: f64,
}

/// ⛔ **The tone inside the loop** — every repeat goes through it once more.
#[derive(Clone, Debug)]
pub(super) struct Tone {
    /// The style's band.
    band: [Svf; 2],
    /// The style's colour.
    colour: Svf,
    /// The cuts.
    cuts: [Svf; 2],
    /// The decaying EQ.
    eq: [Svf; 3],
    /// The saturator.
    sat: Saturator,
    /// The three-band split.
    split: [LinkwitzRiley; 2],
    /// Its three compressors.
    squash: [Saturator; 3],
    /// What a memory holds.
    held: f64,
    /// How long it has held it.
    holding: usize,
    /// The dropouts' clock.
    chop: WobbleLfo,
    /// The dropouts' gain, smoothed.
    chop_gain: f64,
    /// The diffuser, when it sits in the loop.
    pub(super) diffuser: Diffuser,
}

impl Tone {
    /// A tone at `sample_rate`, its dropouts seeded. Allocates.
    pub(super) fn new(sample_rate: f64, seed: u64) -> Self {
        Self {
            band: [Svf::default(), Svf::default()],
            colour: Svf::default(),
            cuts: [Svf::default(), Svf::default()],
            eq: [Svf::default(), Svf::default(), Svf::default()],
            sat: Saturator::new(),
            split: [
                LinkwitzRiley::new(250.0, 2, sample_rate),
                LinkwitzRiley::new(2_500.0, 2, sample_rate),
            ],
            squash: [Saturator::new(); 3],
            held: 0.0,
            holding: 0,
            chop: WobbleLfo::new(seed, "spool/dropouts", 0.0),
            chop_gain: 1.0,
            diffuser: Diffuser::new(sample_rate),
        }
    }

    /// Empty it.
    pub(super) fn reset(&mut self) {
        for filter in self
            .band
            .iter_mut()
            .chain(core::iter::once(&mut self.colour))
            .chain(self.cuts.iter_mut())
            .chain(self.eq.iter_mut())
        {
            filter.reset();
        }
        self.sat.reset();
        for split in &mut self.split {
            split.reset();
        }
        for squash in &mut self.squash {
            squash.reset();
        }
        self.held = 0.0;
        self.holding = 0;
        self.chop.reset();
        self.chop_gain = 1.0;
        self.diffuser.reset();
    }

    /// The block's filters, kept state and all.
    pub(super) fn apply(&mut self, set: &ToneSet) {
        let filters = self
            .band
            .iter_mut()
            .zip(set.band)
            .chain(core::iter::once((&mut self.colour, set.colour)))
            .chain(self.cuts.iter_mut().zip(set.cuts))
            .chain(self.eq.iter_mut().zip(set.eq));
        for (filter, coefficients) in filters {
            if let Some(coefficients) = coefficients {
                filter.set_coefficients(coefficients);
            }
        }
    }

    /// ⛔ **One sample through the tone.**
    pub(super) fn process(&mut self, input: f64, set: &ToneSet) -> f64 {
        let mut signal = input;
        let filters = self
            .band
            .iter_mut()
            .zip(set.band)
            .chain(core::iter::once((&mut self.colour, set.colour)))
            .chain(self.cuts.iter_mut().zip(set.cuts))
            .chain(self.eq.iter_mut().zip(set.eq));
        for (filter, coefficients) in filters {
            if coefficients.is_some() {
                signal = filter.process(signal);
            }
        }
        signal = if set.split {
            // ⛔ Three bands, each squashed on its own, summed.
            let (low, rest) = self.split[0].split(signal);
            let (mid, high) = self.split[1].split(rest);
            [low, mid, high]
                .into_iter()
                .zip(self.squash.iter_mut())
                .map(|(band, squash)| squash.process(band, SatKind::Pumping, set.drive, &set.times))
                .sum()
        } else {
            self.sat.process(signal, set.sat, set.drive, &set.times)
        };
        if set.hold > 1 || set.quantum > 0.0 {
            // ⛔ A memory of its day: a sample held, then stepped.
            if self.holding == 0 {
                self.held = if set.quantum > 0.0 {
                    (signal / set.quantum).round() * set.quantum
                } else {
                    signal
                };
            }
            self.holding = (self.holding + 1) % set.hold.max(1);
            signal = self.held;
        }
        if set.chop_hz > 0.0 {
            // ⛔ Dropouts: a seeded draw each cycle, the gain glided so it never clicks.
            let draw = self
                .chop
                .advance(set.chop_hz, WobbleShape::SteppedRandom, set.sample_rate, 0.0);
            let target = if draw > 0.3 { 0.12 } else { 1.0 };
            self.chop_gain = flush_denormal((self.chop_gain - target).mul_add(0.995, target));
            signal *= self.chop_gain;
        }
        if set.diffuse && self.diffuser.active() {
            signal = self.diffuser.process(signal);
        }
        signal
    }
}

/// ⛔ **What the finish on the way out does this block.**
#[derive(Clone, Copy, Debug)]
pub(super) struct FinishSet {
    /// The style editor's EQ on the first repeat.
    pub(super) eq: [Option<Coefficients>; 3],
    /// The cuts, when they sit on the output.
    pub(super) cuts: [Option<Coefficients>; 2],
    /// The diffuser after the echoes.
    pub(super) diffuse: bool,
    /// The output saturation's type.
    pub(super) sat: SatKind,
    /// Its drive (one is out).
    pub(super) drive: f64,
    /// Its times.
    pub(super) times: SatTimes,
}

/// ⛔ **The finish**: what is heard, and only what is heard.
#[derive(Clone, Debug)]
pub(super) struct Finish {
    /// The first repeat's EQ.
    eq: [Svf; 3],
    /// The cuts.
    cuts: [Svf; 2],
    /// The diffuser after the echoes.
    pub(super) diffuser: Diffuser,
    /// The output saturation.
    sat: Saturator,
}

impl Finish {
    /// A finish at `sample_rate`. Allocates.
    pub(super) fn new(sample_rate: f64) -> Self {
        Self {
            eq: [Svf::default(), Svf::default(), Svf::default()],
            cuts: [Svf::default(), Svf::default()],
            diffuser: Diffuser::new(sample_rate),
            sat: Saturator::new(),
        }
    }

    /// Empty it.
    pub(super) fn reset(&mut self) {
        for filter in self.eq.iter_mut().chain(self.cuts.iter_mut()) {
            filter.reset();
        }
        self.diffuser.reset();
        self.sat.reset();
    }

    /// The block's filters.
    pub(super) fn apply(&mut self, set: &FinishSet) {
        for (filter, coefficients) in self
            .eq
            .iter_mut()
            .zip(set.eq)
            .chain(self.cuts.iter_mut().zip(set.cuts))
        {
            if let Some(coefficients) = coefficients {
                filter.set_coefficients(coefficients);
            }
        }
    }

    /// ⛔ **One sample of what is heard.**
    pub(super) fn process(&mut self, input: f64, set: &FinishSet) -> f64 {
        let mut signal = input;
        for (filter, coefficients) in self
            .eq
            .iter_mut()
            .zip(set.eq)
            .chain(self.cuts.iter_mut().zip(set.cuts))
        {
            if coefficients.is_some() {
                signal = filter.process(signal);
            }
        }
        if set.diffuse && self.diffuser.active() {
            signal = self.diffuser.process(signal);
        }
        if set.drive > 1.0 {
            signal = self.sat.process(signal, set.sat, set.drive, &set.times);
        }
        signal
    }
}

/// ⛔ **How a line listens this block** — the medium, the heads, the movements.
#[derive(Clone, Copy, Debug)]
pub(super) struct ListenSet {
    /// The medium.
    pub(super) voice: Voice,
    /// How many heads.
    pub(super) heads: usize,
    /// The tape's or the bucket's noise; `None` for a memory.
    pub(super) hiss: Option<HissSettings>,
    /// How far the transport's wander pulls the read, in samples.
    pub(super) wow_depth: f64,
    /// The style's own movement: depth (samples), rate, shape.
    pub(super) movement: (f64, f64, WobbleShape),
    /// How many voices read the line.
    pub(super) voices: usize,
    /// The Wobble: depth (samples), rate, shape.
    pub(super) wobble: (f64, f64, WobbleShape),
    /// Where the Wobble goes.
    pub(super) target: Target,
    /// The split read's centre, in samples (zero when the Wobble reaches both).
    pub(super) split_centre: f64,
    /// Frozen: the read is whole, the medium and the tone are out.
    pub(super) freeze: bool,
    /// The shortest read, in kept samples.
    pub(super) shortest: f64,
    /// The rate.
    pub(super) sample_rate: f64,
}

/// ⛔ **One line's own share of the Wobble**: its depth, rate and phase against the others.
#[derive(Clone, Copy, Debug)]
pub(super) struct Share {
    /// A scale on the depth.
    pub(super) depth: f64,
    /// A scale on the rate.
    pub(super) rate: f64,
    /// A phase offset, in turns.
    pub(super) phase: f64,
}

/// ⛔⛔ **One line.**
#[derive(Clone, Debug)]
pub(super) struct EchoLine {
    /// Its memory.
    pub(super) memory: Memory,
    /// A bucket brigade's electronics, round the memory.
    bucket: Bucket,
    /// The ONE tape engine, ticked on the record side.
    tape: TapeTrack,
    /// The medium's noise.
    hiss: Hiss,
    /// Where it reads.
    pub(super) head: TimeHead,
    /// The tone inside the loop.
    pub(super) tone: Tone,
    /// The finish.
    pub(super) finish: Finish,
    /// The style's movement.
    movement: WobbleLfo,
    /// The Wobble.
    wobble: WobbleLfo,
    /// The split read, for a Wobble that reaches one side only.
    split: DelayLine,
    /// What it last recorded.
    last_in: f64,
}

impl EchoLine {
    /// ⛔ A line able to hold `seconds`, at `sample_rate`, its streams seeded by `seed`.
    /// Allocates.
    pub(super) fn new(seconds: f64, sample_rate: f64, max_block: usize, seed: u64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let capacity = (seconds * sample_rate) as usize + 64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let split = (super::SPLIT_RESERVE_S * sample_rate) as usize + 16;
        Self {
            memory: Memory::new(capacity, sample_rate),
            bucket: Bucket::new(64, sample_rate),
            tape: TapeTrack::new(sample_rate, max_block, false),
            hiss: Hiss::new(seed),
            head: TimeHead::new(super::TIME_GLIDE_S),
            tone: Tone::new(sample_rate, seed),
            finish: Finish::new(sample_rate),
            movement: WobbleLfo::new(seed, "spool/movement", 0.0),
            wobble: WobbleLfo::new(seed, "spool/wobble", 0.0),
            split: DelayLine::new(split),
            last_in: 0.0,
        }
    }

    /// Empty it.
    pub(super) fn reset(&mut self) {
        self.memory.reset();
        self.bucket.reset();
        self.tape.reset();
        self.hiss.reset();
        self.head.reset();
        self.tone.reset();
        self.finish.reset();
        self.movement.reset();
        self.wobble.reset();
        self.split.reset();
        self.last_in = 0.0;
    }

    /// ⛔ **The block's medium**, the clock a bucket runs at, the multiplier.
    pub(super) fn set_voice(&mut self, voice: &Voice, whine_db: f64, multiplier: usize, rate: f64) {
        self.memory.set_factor(multiplier, rate);
        match voice {
            Voice::Tape { design, .. } => self.tape.set_design(design),
            Voice::Bucket { stages } => {
                #[allow(clippy::cast_precision_loss)]
                let heard = self.head.now() * self.memory.factor() as f64;
                self.bucket.set_clock(heard, *stages);
                self.bucket.set_whine_db(whine_db);
            }
            Voice::Digital => {}
        }
    }

    /// The heads read at `time`, every voice.
    fn heads_at(&self, set: &ListenSet, time: f64, moved: f64, phase: f64) -> f64 {
        let mut sum = 0.0;
        for (tap, level) in HEADS.iter().take(set.heads.max(1)) {
            let base = time.mul_add(*tap, moved);
            let read = if set.voices > 1 {
                let (depth, _, shape) = set.movement;
                #[allow(clippy::cast_precision_loss)]
                let voices = set.voices as f64;
                let mut chorus = 0.0;
                for voice in 0..set.voices {
                    #[allow(clippy::cast_precision_loss)]
                    let offset = shape.at(phase + voice as f64 / voices) * depth;
                    chorus += self.memory.read((base + offset).max(set.shortest));
                }
                chorus / voices
            } else {
                self.memory.read(base.max(set.shortest))
            };
            sum += read * level;
        }
        sum
    }

    /// ⛔⛔ **Listen**: read, the medium's playback, the noise, then the tone — answering what
    /// goes back round and what is heard (one signal unless a Wobble reaches one side only).
    pub(super) fn listen(
        &mut self,
        set: &ListenSet,
        tone: &ToneSet,
        wander: f64,
        share: Share,
    ) -> (f64, f64) {
        let (now, from, old) = self.head.advance();
        let rate = set.sample_rate;
        if set.freeze {
            // ⛔ Frozen: a whole-sample read, exact, round and round untouched.
            let held = self.memory.read(now.round());
            return (held, held);
        }
        let (movement_depth, movement_hz, movement_shape) = set.movement;
        let movement = if movement_depth > 0.0 {
            self.movement
                .advance(movement_hz, movement_shape, rate, 0.0)
        } else {
            0.0
        };
        let phase = self.movement.phase();
        let (wobble_depth, wobble_hz, wobble_shape) = set.wobble;
        let wobble = if wobble_depth > 0.0 {
            self.wobble
                .advance(wobble_hz * share.rate, wobble_shape, rate, share.phase)
                * wobble_depth
                * share.depth
        } else {
            0.0
        };
        let both = set.target == Target::Both;
        let mut moved = wander * set.wow_depth - set.split_centre;
        if set.voices <= 1 {
            moved += movement * movement_depth;
        }
        if both {
            moved += wobble;
        }
        let mut heard = self.heads_at(set, now, moved, phase);
        if old > 0.0 {
            heard = heard.mul_add(1.0 - old, self.heads_at(set, from, moved, phase) * old);
        }
        heard = self.memory.rebuild(heard);
        if let Voice::Bucket { .. } = set.voice {
            #[allow(clippy::cast_precision_loss)]
            let delay = now * self.memory.factor() as f64;
            heard = self.bucket.decode(heard, delay);
        }
        if let Some(hiss) = &set.hiss {
            heard += self.hiss.next(self.last_in, heard, hiss);
        }
        let toned = self.tone.process(heard, tone);
        if both {
            return (toned, toned);
        }
        // ⛔ The split read: the line was read `split_centre` early; here it is put back, one
        // side moved by the Wobble and the other not, so neither side's timing changes.
        self.split.write(toned);
        let centre = set.split_centre;
        let (back, out) = match set.target {
            Target::Feedback => (centre + wobble, centre),
            _ => (centre, centre + wobble),
        };
        (self.split.read(back.max(0.0)), self.split.read(out.max(0.0)))
    }

    /// ⛔ **Record**: through the medium, into the memory. Frozen, straight in.
    pub(super) fn record(&mut self, input: f64, voice: &Voice, freeze: bool) {
        self.last_in = input;
        if freeze {
            self.memory.write_raw(input);
            return;
        }
        let recorded = match voice {
            Voice::Tape { norm, .. } => self.tape.tick(input) / norm,
            Voice::Bucket { .. } => self.bucket.encode(input),
            Voice::Digital => input,
        };
        self.memory.write(recorded);
    }

    /// ⛔ **A raw read at `time` kept samples** — a rhythm's tap. ⚠ Read before this frame's
    /// write, like every read.
    pub(super) fn tap(&self, time: f64, shortest: f64) -> f64 {
        self.memory.read(time.max(shortest))
    }

    /// The guard behind a multiplied memory, on a rhythm's tap sum.
    pub(super) fn rebuild(&mut self, heard: f64) -> f64 {
        self.memory.rebuild(heard)
    }

    /// The bucket's playback, on a rhythm's tap sum.
    pub(super) fn play_bucket(&mut self, heard: f64, delay: f64) -> f64 {
        self.bucket.decode(heard, delay)
    }
}

/// The hiss settings a medium makes at `speed_ips`.
pub(super) fn hiss_for(noise_db: f64, speed_ips: f64, rate: f64) -> Option<HissSettings> {
    (noise_db > -119.0).then(|| HissSettings::new(noise_db, -120.0, true, speed_ips, rate))
}
