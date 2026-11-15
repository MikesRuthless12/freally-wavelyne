// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Room
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ TASK-643 — **the chambers**: three echo chambers of ours, modelled with
// their loudspeaker and microphones placed (`chamber`), never captured; a tape
// echo before the room whose repeats feed it, with its loop filters, drive and
// modulation; filters on the way into the room; the balance of the tape path
// against the room; and input and output trims with meters. "Your Room" — the
// room built in metres — is the device every old project was saved with.
//
// ⛔ The integration follow-ups (2026-11-14, the owner: *"the new sound"*): "Your
// Room"'s Decay is now its RT60 in the 1 kHz octave across its whole range, held
// there (`YOUR_ROOM_REFERENCE_HZ`); it used to fall short past its 2.2 s default
// (5.41 s for 6 s). Its tail is pinned anew by
// `the_defaults_sound_as_they_did_before_the_flagship`.

use super::chamber::{ChamberModel, CHAMBERS, MICS};
use super::{room, FLAT_Q};
use crate::delay::{AllPass, DelayLine};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::amp::tape_machine::{Machine, MachineDesign, TapeTrack, Track, Transport};
use crate::devices::{bound_feedback, Params, Smoothed};
use crate::fdn::{DecayBand, DecayShape, Fdn, DECAY_BANDS};
use crate::filter::{butterworth_q, Band, Svf};
use crate::level;

// `Wavelyne Room`'s control indices, in panel order.
/// How long the room is.
pub(super) const LENGTH: usize = 0;
/// How wide.
pub(super) const WIDTH: usize = 1;
/// How high.
pub(super) const HEIGHT: usize = 2;
/// What shape it is.
pub(super) const SHAPE: usize = 3;
/// How much the surfaces absorb.
pub(super) const ABSORPTION: usize = 4;
/// Where the air starts taking the top off.
pub(super) const AIR: usize = 5;
/// The gap before it starts.
pub(super) const PREDELAY: usize = 6;
/// How the early and late fields are balanced.
pub(super) const EARLY_LATE: usize = 7;
/// How long the late field lasts.
pub(super) const DECAY: usize = 8;
/// How smeared the input is.
pub(super) const DIFFUSION: usize = 9;
/// How wide the two taps are.
pub(super) const WIDTH_PERCENT: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
// ── TASK-643, appended ──────────────────────────────────────────────────────
/// Your room, or one of the three chambers.
pub(super) const CHAMBER: usize = 12;
/// The chamber's loudspeaker.
pub(super) const SPEAKER: usize = 13;
/// Into the room, or at the wall.
pub(super) const SPEAKER_FACING: usize = 14;
/// The microphones' type.
pub(super) const MIC_TYPE: usize = 15;
/// Where the microphones stand.
pub(super) const MIC_POSITION: usize = 16;
/// Three microphones, or the centre one.
pub(super) const MICS_CONTROL: usize = 17;
/// The chamber's own decay, scaled.
pub(super) const DECAY_SCALE: usize = 18;
/// The tape echo before the room.
pub(super) const ECHO: usize = 19;
/// Its time.
pub(super) const ECHO_TIME: usize = 20;
/// Its time, free or synced.
pub(super) const SYNC: usize = 21;
/// The right side's time against the left's.
pub(super) const ECHO_OFFSET: usize = 22;
/// How much comes round again.
pub(super) const ECHO_FEEDBACK: usize = 23;
/// The loop's top cut.
pub(super) const LOOP_HIGH_CUT: usize = 24;
/// The loop's bass cut.
pub(super) const LOOP_LOW_CUT: usize = 25;
/// The loop's bell at 3.5 kHz.
pub(super) const LOOP_BELL: usize = 26;
/// The loop's tape drive.
pub(super) const LOOP_DRIVE: usize = 27;
/// The loop's amplitude movement.
pub(super) const AMP_MOD: usize = 28;
/// The loop's pitch movement.
pub(super) const PITCH_MOD: usize = 29;
/// How fast they move.
pub(super) const RATE: usize = 30;
/// The filters on the way into the room.
pub(super) const ROOM_EQ: usize = 31;
/// Their bass cut.
pub(super) const LOW_CUT: usize = 32;
/// Their top cut.
pub(super) const HIGH_CUT: usize = 33;
/// Their bell.
pub(super) const BELL: usize = 34;
/// Where the bell sits.
pub(super) const BELL_FREQUENCY: usize = 35;
/// The tape path against the room.
pub(super) const ECHO_BLEND: usize = 36;
/// The input trim.
pub(super) const INPUT: usize = 37;
/// The output trim.
pub(super) const OUTPUT: usize = 38;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = OUTPUT + 1;

/// ⛔ **The chamber echo's syncs, in quarter notes**, `ROOM_ECHO_SYNC`'s
/// order: Free, 1/64T, 1/64, 1/32T, 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/8D.
const ECHO_SYNCS: [f64; 11] = [
    0.0,
    1.0 / 24.0,
    1.0 / 16.0,
    1.0 / 12.0,
    1.0 / 8.0,
    1.0 / 6.0,
    1.0 / 4.0,
    1.0 / 3.0,
    3.0 / 8.0,
    1.0 / 2.0,
    3.0 / 4.0,
];

/// The longest the chamber echo reaches, in seconds.
const ECHO_LONGEST_S: f64 = 1.0;

/// Where each of the three bell positions sits, in hertz.
const BELL_HZ: [f64; 3] = [400.0, 1_200.0, 3_000.0];

/// ⛔ **Where "Your Room"'s Decay is its RT60**: the 1 kHz octave, held there whatever the Air
/// takes off each pass (`Fdn::set_decay_reference`, as `Wavelyne Plate` holds 500 Hz). ▶ The
/// owner, 2026-11-14 (*"the new sound"*): broadband gains drew a 6 s room 9.8 % short.
const YOUR_ROOM_REFERENCE_HZ: f64 = 1_000.0;

/// ⛔⛔ **The tape echo before the chamber** — TASK-643.
///
/// ▶ A tape's record-to-play gap as a pre-delay, and its repeats fed back
/// through three loop filters, the tape and the transport's wobble, so a long
/// feedback lengthens the room's tail without being heard as echoes.
///
/// ⛔ **ONE TAPE ENGINE** (the integration follow-ups, 2026-11-14): every repeat
/// is re-recorded through `Wavelyne Tape`'s machine (`devices::amp::tape_machine`,
/// the loop `Wavelyne Tape`'s own echo runs) — its record side, the magnetised
/// oxide and its playback head, Loop Drive the drive into it, the level given back
/// after — and the read head wanders on the machine's own transport. Never a
/// second tape model (`never_two_of_the_same`). ⚠ The owner's *"the new sound"*:
/// a fed-back repeat now carries the tape's head bump, gap loss and oxide where it
/// carried a `tanh`; with no feedback the loop sounds as it did.
#[derive(Clone, Debug)]
struct TapeLoop {
    /// The two sides' tape.
    lines: [DelayLine; CHANNELS],
    /// ⛔ Each side's machine, ticked once a pass (a loop is shorter than a block).
    tracks: [TapeTrack; CHANNELS],
    /// The Loop Drive the machine was last solved for, in dB.
    designed_for: Option<f64>,
    /// …and that drive as the machine's amplitude, given back after it.
    drive: f64,
    /// The loop's top cut: two sections per side, 24 dB/oct.
    high_cut: [[Svf; 2]; CHANNELS],
    /// The loop's bass cut, 12 dB/oct.
    low_cut: [Svf; CHANNELS],
    /// The loop's bell.
    bell: [Svf; CHANNELS],
    /// What came off the tape last, per side.
    last: [f64; CHANNELS],
    /// ⛔ The transport: the machine's wow and flutter.
    transport: Transport,
    /// The amplitude movement's phase, in cycles.
    phase: f64,
}

impl TapeLoop {
    /// A loop at `sample_rate`. Allocates.
    fn new(sample_rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (ECHO_LONGEST_S * 1.1 * sample_rate) as usize + 64;
        Self {
            lines: [DelayLine::new(samples), DelayLine::new(samples)],
            tracks: core::array::from_fn(|_| TapeTrack::new(sample_rate, 1, false)),
            designed_for: None,
            drive: 1.0,
            high_cut: [[Svf::default(); 2]; CHANNELS],
            low_cut: [Svf::default(); CHANNELS],
            bell: [Svf::default(); CHANNELS],
            last: [0.0; CHANNELS],
            transport: Transport::default(),
            phase: 0.0,
        }
    }

    /// Empty.
    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for filter in self
            .high_cut
            .iter_mut()
            .flatten()
            .chain(self.low_cut.iter_mut())
            .chain(self.bell.iter_mut())
        {
            filter.reset();
        }
        self.last = [0.0; CHANNELS];
        for track in &mut self.tracks {
            track.reset();
        }
        self.transport.reset();
        self.phase = 0.0;
    }

    /// ⛔ **The machine solved for a Loop Drive** (in dB), once it moves: the
    /// house machine (`Machine::default`, 15 ips, nominal bias, flat curves) hit
    /// that hard.
    fn design(&mut self, drive_db: f64, sample_rate: f64) {
        if self.designed_for == Some(drive_db) {
            return;
        }
        self.designed_for = Some(drive_db);
        let machine = Machine {
            drive_db,
            ..Machine::default()
        };
        let design = MachineDesign::new(&machine, Track::One, sample_rate);
        for track in &mut self.tracks {
            track.set_design(&design);
        }
        self.drive = design.drive();
    }

    /// ⛔ **One repeat re-recorded**: through `side`'s machine, the drive given
    /// back, so each pass saturates again without the loop getting louder.
    fn record(&mut self, side: usize, sample: f64) -> f64 {
        self.tracks[side].tick(sample) / self.drive
    }
}

/// ⛔ **What the chamber echo does this block.**
#[derive(Clone, Copy, Debug)]
struct EchoSettings {
    /// Each side's time, in samples.
    times: [f64; CHANNELS],
    /// How much comes round.
    feedback: f64,
    /// Whether the top cut is in the loop.
    high_cut: bool,
    /// Whether the bass cut is.
    low_cut: bool,
    /// Whether the bell is.
    bell: bool,
    /// ⛔ The drive into the loop's machine, in dB.
    drive_db: f64,
    /// The amplitude movement, `0 ..= 1`.
    amp_mod: f64,
    /// The pitch movement, in samples.
    pitch_mod: f64,
    /// How fast, in hertz.
    rate: f64,
}

/// ⛔ The level of the chamber's early field against its tail.
const CHAMBER_EARLY_LEVEL: f64 = 1.6;

/// ⛔ **How many image sources the early field uses.** ⚠ Order 1 — see the
/// module note, which is honest about § 2 asking for order 3.
const IMAGE_SOURCES: usize = 6;

/// The speed of sound, in metres per second.
const SPEED_OF_SOUND: f64 = 343.0;

/// ⛔ How far `Wavelyne Room`'s input diffusers hold back at full Diffusion.
const ROOM_DIFFUSION: f64 = 0.75;

/// ⛔ **`Wavelyne Room`'s input diffusers' lengths, in samples at 48 kHz** — mutually
/// prime, and short: 9.5 ms together, under the default pre-delay, so the
/// tank can be fed that much sooner and the late field still starts where the
/// pre-delay and the tank put it. See `Room::process`.
const ROOM_DIFFUSER_SAMPLES: [f64; 4] = [61.0, 89.0, 131.0, 173.0];

/// ⛔ **What the late field is fed at**, whatever the Diffusion.
///
/// ⚠ The old Diffusion control was a gain on this, `0.5 + 0.5·d` — the bug:
/// diffusion is a smear, not a level. What is kept is its level at the
/// default 70 %, so a saved room is as loud as it was.
const ROOM_LATE_LEVEL: f64 = 0.85;

/// `Wavelyne Room` — the reverb computed from a room.
pub(crate) struct Room {
    /// The late field.
    tank: Fdn,
    /// Its controls.
    params: Params,
    /// The pre-delay, per channel.
    predelay: Vec<DelayLine>,
    /// ⛔ **The input diffusers, per channel** — what the Diffusion control
    /// moves. See `Room::process`.
    diffusers: Vec<[AllPass; 4]>,
    /// ⛔ How late the diffusers make a sample, as a pure delay — which the
    /// late path's read of the pre-delay is shortened by.
    diffuser_delay: f64,
    /// The early reflections, per channel.
    early: Vec<DelayLine>,
    /// The air's absorption, per channel.
    air: [Svf; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    // ── TASK-643 ─────────────────────────────────────────────────────────────
    /// ⛔ The chamber's early field: its geometry, its loudspeaker and its
    /// microphones. `None` until `prepare`.
    chamber: Option<ChamberModel>,
    /// The loudspeaker: its low cut, its upper-mid bell, its top.
    speaker: [Svf; 3],
    /// The microphones' brightness, per side.
    mic_tone: [Svf; CHANNELS],
    /// The tape echo before the room. `None` until `prepare`.
    tape: Option<TapeLoop>,
    /// The filters into the room, per side: two bass-cut sections, two
    /// top-cut sections, the bell.
    room_eq: [[Svf; 5]; CHANNELS],
    /// The input trim.
    input_gain: Smoothed,
    /// The output trim.
    output_gain: Smoothed,
    /// ⛔ The face's meters: the input's and the output's peaks this block,
    /// whether either clipped, and the chamber's RT60.
    readings: [f32; READINGS],
}

impl Room {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            tank: Fdn::new(48_000.0),
            params: Params::new(spec),
            predelay: Vec::new(),
            diffusers: Vec::new(),
            diffuser_delay: 0.0,
            early: Vec::new(),
            air: [Svf::default(); CHANNELS],
            mix: Smoothed::glide(0.25),
            sample_rate: 48_000.0,
            chamber: None,
            speaker: [Svf::default(); 3],
            mic_tone: [Svf::default(); CHANNELS],
            tape: None,
            room_eq: [[Svf::default(); 5]; CHANNELS],
            input_gain: Smoothed::glide(1.0),
            output_gain: Smoothed::glide(1.0),
            readings: [0.0; READINGS],
        }
    }

    /// ⛔ **The chamber echo's settings for a block.**
    fn echo_settings(&self, tempo_bpm: f64) -> EchoSettings {
        let rate = self.sample_rate;
        let sync = self.params.index_at(SYNC).min(ECHO_SYNCS.len() - 1);
        let base_s = if sync == 0 {
            self.params.get(ECHO_TIME) / 1_000.0
        } else {
            ECHO_SYNCS[sync] * 60.0 / tempo_bpm.max(1.0)
        };
        // ⚠ Left and right keep their offset: half of it each way.
        let offset_s = self.params.get(ECHO_OFFSET) / 2_000.0;
        let longest = ECHO_LONGEST_S * rate;
        let times = [
            ((base_s - offset_s) * rate).clamp(1.0, longest),
            ((base_s + offset_s) * rate).clamp(1.0, longest),
        ];
        EchoSettings {
            times,
            feedback: self.params.get(ECHO_FEEDBACK) / 100.0,
            high_cut: self.params.get(LOOP_HIGH_CUT) < 19_999.0,
            low_cut: self.params.get(LOOP_LOW_CUT) > 20.5,
            bell: self.params.get(LOOP_BELL) != 0.0,
            drive_db: self.params.get(LOOP_DRIVE),
            amp_mod: self.params.get(AMP_MOD) / 100.0,
            pitch_mod: self.params.get(PITCH_MOD) / 100.0 * 0.002 * rate,
            rate: self.params.get(RATE),
        }
    }

    /// ⛔ **The chamber's late field set up** — Sabine's decay in three bands,
    /// scaled; the size from the volume; the damping left out, because the
    /// top's decay is the third band's.
    fn configure_chamber(&mut self, chamber: usize) {
        let shape = CHAMBERS[(chamber - 1).min(CHAMBERS.len() - 1)];
        let rate = self.sample_rate;
        let scale = self.params.get(DECAY_SCALE) / 100.0;
        let mid = shape.sabine(1);
        self.tank
            .set_size((shape.volume() / 200.0).cbrt().clamp(0.25, 4.0));
        self.tank.set_decay(mid * scale, rate);
        self.tank.set_damping(rate * 0.5, rate);
        // ⚠ The low and high bands as the decay-rate EQ's shelves rather than
        // the one-pole tilt: a shelf's skirt leaves the middle's decay alone,
        // where a 6 dB/oct tilt reaches well past it.
        self.tank.set_low_decay(1.0, 300.0, rate);
        let mut bands = [DecayBand::default(); DECAY_BANDS];
        bands[0] = DecayBand {
            shape: DecayShape::LowShelf,
            freq_hz: 200.0,
            q: 0.7,
            multiplier: (shape.sabine(0) / mid).clamp(0.1, 4.0),
        };
        bands[1] = DecayBand {
            shape: DecayShape::HighShelf,
            freq_hz: 4_000.0,
            q: 0.7,
            multiplier: (shape.sabine(2) / mid).clamp(0.1, 4.0),
        };
        self.tank.set_decay_bands(&bands);
    }

    /// ⛔ **The six first-order image sources**, as (delay in seconds, gain).
    ///
    /// ▶ **This is geometry, not a table of numbers somebody liked.** A source
    /// in a box has one mirror image in each of the six walls; each image is a
    /// reflection, and its delay is the extra distance the sound travels
    /// divided by the speed of sound. Change the height and two of the six move,
    /// which is why the sound changes when a producer dials a different ceiling.
    fn images(&self) -> [(f64, f64); IMAGE_SOURCES] {
        let length = self.params.get(room::LENGTH).max(0.5);
        let width = self.params.get(room::WIDTH).max(0.5);
        let height = self.params.get(room::HEIGHT).max(0.5);
        let absorption = 1.0 - self.params.get(room::ABSORPTION) / 100.0;
        // ⚠ A corridor is long and narrow whatever the controls say; a vault is
        // tall. The Shape control scales the room rather than replacing it, so
        // the numbers on the panel stay meaningful.
        let (long, wide, tall) = match self.params.index_at(room::SHAPE) {
            1 => (1.0, 0.6, 2.2),
            2 => (2.4, 0.35, 1.0),
            _ => (1.0, 1.0, 1.0),
        };
        let dimensions = [
            length * long,
            length * long,
            width * wide,
            width * wide,
            height * tall,
            height * tall,
        ];
        let mut images = [(0.0, 0.0); IMAGE_SOURCES];
        for (index, slot) in images.iter_mut().enumerate() {
            // ⚠ The listener is a third of the way in, which is where anybody
            // stands in a room they are listening to.
            let distance = dimensions[index] * if index % 2 == 0 { 0.66 } else { 1.34 };
            // ⛔ **Both the delay and the gain come from the same distance.**
            // Sound falls off as `1/r` and arrives after `r/c`; a model that
            // used one and not the other would have a big room that was as loud
            // as a small one.
            *slot = (
                distance / SPEED_OF_SOUND,
                absorption / (1.0 + distance * 0.35),
            );
        }
        images
    }

    /// ⛔ TASK-654, **what the face draws at `freq_hz`**, as the last block set the device: how
    /// long the room rings there (s), and what its tone stages do there (dB) — the room EQ while
    /// it is on, and a chamber's loudspeaker and microphone — `crate::devices::m13b_curves`.
    pub(crate) fn drawn_at(&self, freq_hz: f64) -> (f64, f64) {
        let rate = self.sample_rate;
        let db = |filter: &Svf| filter.coefficients().magnitude_db_at(freq_hz, rate);
        let mut tone = 0.0;
        if self.params.on(ROOM_EQ) {
            tone += self.room_eq[0].iter().map(db).sum::<f64>();
        }
        if self.params.index_at(CHAMBER) > 0 {
            tone += self.speaker.iter().map(db).sum::<f64>() + db(&self.mic_tone[0]);
        }
        (self.tank.rt60_at(freq_hz), tone)
    }
}

impl StockDevice for Room {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        // ⛔ Sized from the rate — CRD20, see `reverb::MAX_PREDELAY_S`.
        self.predelay = (0..CHANNELS)
            .map(|_| DelayLine::new(super::super::reverb::predelay_capacity(sample_rate)))
            .collect();
        let scale = sample_rate / 48_000.0;
        let lengths = ROOM_DIFFUSER_SAMPLES.map(|length| (length * scale).round().max(1.0));
        self.diffusers = (0..CHANNELS)
            .map(|_| core::array::from_fn(|index| AllPass::new(lengths[index], 0.0)))
            .collect();
        // ⚠ Each all-pass reads before it writes, so a length of `n` is
        // `n + 1` samples late at a coefficient of zero.
        self.diffuser_delay = lengths.iter().map(|length| length + 1.0).sum();
        // ⚠ A room's longest first-order path at the largest dimension the
        // controls offer.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (60.0 * 1.34 / SPEED_OF_SOUND * sample_rate) as usize + 64;
        self.early = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.prepare(sample_rate);
        // ⛔ TASK-643: the chamber, the tape and the trims, sized here.
        self.chamber = Some(ChamberModel::new(sample_rate));
        self.tape = Some(TapeLoop::new(sample_rate));
        self.input_gain.prepare(sample_rate);
        self.output_gain.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(room::MIX) / 100.0);
        self.input_gain.jump(level::from_db(self.params.get(INPUT)));
        self.output_gain
            .jump(level::from_db(self.params.get(OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A pre-delay is not latency — the same rule the other reverbs state.
        0
    }

    fn reset(&mut self) {
        self.tank.reset();
        for line in &mut self.predelay {
            line.reset();
        }
        for stage in self.diffusers.iter_mut().flatten() {
            stage.reset();
        }
        for line in &mut self.early {
            line.reset();
        }
        for filter in &mut self.air {
            filter.reset();
        }
        if let Some(chamber) = &mut self.chamber {
            chamber.reset();
        }
        if let Some(tape) = &mut self.tape {
            tape.reset();
        }
        for filter in self
            .speaker
            .iter_mut()
            .chain(self.mic_tone.iter_mut())
            .chain(self.room_eq.iter_mut().flatten())
        {
            filter.reset();
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        if self.predelay.len() < CHANNELS
            || self.early.len() < CHANNELS
            || self.diffusers.len() < CHANNELS
        {
            return;
        }
        let (Some(mut model), Some(mut tape)) = (self.chamber.take(), self.tape.take()) else {
            return;
        };
        self.process_with(block, &mut model, &mut tape);
        self.chamber = Some(model);
        self.tape = Some(tape);
    }
}

impl Room {
    /// ⛔ **One block**, with the chamber and the tape held apart from `self`
    /// for the length of it (moved out and back: no allocation).
    #[allow(clippy::too_many_lines)]
    fn process_with(
        &mut self,
        block: &mut Block<'_>,
        model: &mut ChamberModel,
        tape: &mut TapeLoop,
    ) {
        let rate = self.sample_rate;
        let chamber = self.params.index_at(CHAMBER).min(CHAMBERS.len());
        let images = self.images();
        if chamber == 0 {
            // ⛔ **The tank's SIZE comes from the room's volume**, so a bigger room
            // has longer lines and a denser tail — which is the whole reason the
            // dimensions are controls rather than a Size knob.
            let volume = self.params.get(room::LENGTH)
                * self.params.get(room::WIDTH)
                * self.params.get(room::HEIGHT);
            self.tank.set_size((volume / 200.0).cbrt().clamp(0.25, 4.0));
            self.tank.set_decay_reference(Some(YOUR_ROOM_REFERENCE_HZ));
            self.tank
                .set_decay(self.params.get(room::DECAY), self.sample_rate);
            self.tank
                .set_damping(self.params.get(room::AIR) * 1_000.0, self.sample_rate);
            // ⚠ A room's bass rings longer than its top, and the harder its surfaces
            // the more so.
            let absorption = self.params.get(room::ABSORPTION) / 100.0;
            self.tank
                .set_low_decay(1.0 + (1.0 - absorption) * 0.8, 250.0, self.sample_rate);
            // ⚠ A chamber's decay bands leave with it.
            self.tank
                .set_decay_bands(&[DecayBand::default(); DECAY_BANDS]);
        } else {
            // ⚠ A chamber's Sabine decay is broadband, and measures within 5 % as it is.
            self.tank.set_decay_reference(None);
            self.configure_chamber(chamber);
            model.design(
                chamber - 1,
                self.params.index_at(MIC_POSITION),
                self.params.index_at(SPEAKER_FACING) == 1,
                self.params.index_at(SPEAKER) == 0,
                rate,
            );
            // ⛔ The loudspeaker: an old monitor's thin bottom, forward upper
            // mids and dull top, or a modern one's flat range.
            let old = self.params.index_at(SPEAKER) == 0;
            self.speaker[0].set(
                Band::high_pass(if old { 120.0 } else { 45.0 }, FLAT_Q),
                rate,
            );
            self.speaker[1].set(Band::bell(2_500.0, 1.0, if old { 4.0 } else { 0.0 }), rate);
            self.speaker[2].set(
                Band::low_pass(
                    if old {
                        10_000.0
                    } else {
                        20_000.0_f64.min(rate * 0.45)
                    },
                    FLAT_Q,
                ),
                rate,
            );
            // ⛔ The microphones: one slightly bright, one flat and modern.
            let bright = if self.params.index_at(MIC_TYPE) == 0 {
                3.0
            } else {
                0.0
            };
            for filter in &mut self.mic_tone {
                filter.set(
                    Band::high_shelf(7_000.0_f64.min(rate * 0.4), 0.7, bright),
                    rate,
                );
            }
        }

        let predelay = self.params.get(room::PREDELAY) / 1_000.0 * self.sample_rate;
        let early_late = self.params.get(room::EARLY_LATE) / 100.0;
        let diffusion = self.params.get(room::DIFFUSION) / 100.0;
        // ⛔⛔ **Diffusion SMEARS the input; it used to turn it down.** It was
        // `0.5 + 0.5·d` on what entered the tank — a gain — so the control made
        // the late field quieter and changed nothing about its shape. It is now
        // how far four input all-passes hold back, which is what diffusion is:
        // at zero an impulse arrives as the tank's discrete taps, at full as a
        // burst.
        // ⚠ TASK-643: a chamber's pillars scatter too.
        let scatter = if chamber == 0 {
            0.0
        } else {
            CHAMBERS[chamber - 1].scatter
        };
        for stage in self.diffusers.iter_mut().flatten() {
            stage.set_gain((diffusion + scatter).min(1.0) * ROOM_DIFFUSION);
        }
        let width = self.params.get(room::WIDTH_PERCENT) / 100.0;
        for channel in 0..CHANNELS {
            self.air[channel].set(
                Band::low_pass(self.params.get(room::AIR) * 1_000.0, FLAT_Q),
                self.sample_rate,
            );
        }
        self.mix.set(self.params.get(room::MIX) / 100.0);

        // ── TASK-643: what is in front of the room ──────────────────────────
        let echo_on = self.params.on(ECHO);
        let echo = self.echo_settings(block.context.tempo_bpm);
        if echo_on {
            for side in 0..CHANNELS {
                for (index, section) in tape.high_cut[side].iter_mut().enumerate() {
                    section.set(
                        Band::low_pass(
                            self.params.get(LOOP_HIGH_CUT).min(rate * 0.45),
                            butterworth_q(index, 2),
                        ),
                        rate,
                    );
                }
                tape.low_cut[side]
                    .set(Band::high_pass(self.params.get(LOOP_LOW_CUT), FLAT_Q), rate);
                tape.bell[side].set(Band::bell(3_500.0, 1.0, self.params.get(LOOP_BELL)), rate);
            }
            tape.design(echo.drive_db, rate);
        }
        let room_eq = self.params.on(ROOM_EQ);
        if room_eq {
            let low = self.params.get(LOW_CUT);
            let high = self.params.get(HIGH_CUT).min(rate * 0.45);
            let bell_hz = BELL_HZ[self.params.index_at(BELL_FREQUENCY).min(2)];
            for filters in &mut self.room_eq {
                for index in 0..2 {
                    let q = butterworth_q(index, 2);
                    filters[index].set(Band::high_pass(low, q), rate);
                    filters[index + 2].set(Band::low_pass(high, q), rate);
                }
                filters[4].set(Band::bell(bell_hz, 0.8, self.params.get(BELL)), rate);
            }
        }
        let blend = self.params.get(ECHO_BLEND) / 100.0;
        let centre_only = self.params.index_at(MICS_CONTROL) == 1;
        self.input_gain.set(level::from_db(self.params.get(INPUT)));
        self.output_gain
            .set(level::from_db(self.params.get(OUTPUT)));

        let mut in_peak = 0.0_f64;
        let mut out_peak = 0.0_f64;
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let dry = [left[index], right[index]];
            in_peak = in_peak.max(dry[0].abs()).max(dry[1].abs());

            // ── The trim, the tape and the filters, each skipped at rest ────
            let mut source = dry;
            let input_gain = self.input_gain.advance();
            if input_gain != 1.0 {
                source = [source[0] * input_gain, source[1] * input_gain];
            }
            let mut taped = [0.0_f64; CHANNELS];
            if echo_on {
                tape.phase = (tape.phase + echo.rate / rate).fract();
                // ⚠ The machine's transport at its own rates: wow and half the flutter.
                let swing = tape.transport.advance(1.0, 0.5, 1.0, 1.0, rate);
                let amp = (echo.amp_mod * 0.5)
                    .mul_add(-(1.0 + (tape.phase * core::f64::consts::TAU).sin()), 1.0);
                for side in 0..CHANNELS {
                    let read = tape.lines[side]
                        .read(echo.pitch_mod.mul_add(swing, echo.times[side]).max(1.0))
                        * amp;
                    let mut looped = read;
                    if echo.high_cut {
                        for section in &mut tape.high_cut[side] {
                            looped = section.process(looped);
                        }
                    }
                    if echo.low_cut {
                        looped = tape.low_cut[side].process(looped);
                    }
                    if echo.bell {
                        looped = tape.bell[side].process(looped);
                    }
                    looped = tape.record(side, looped);
                    // ⛔ Bounded: a loop past unity runs away at a level, never
                    // to infinity (`devices::bound_feedback`).
                    tape.lines[side]
                        .write(bound_feedback(echo.feedback.mul_add(looped, source[side])));
                    tape.last[side] = read;
                    taped[side] = read;
                }
                source = taped;
            }
            if room_eq {
                for (side, sample) in source.iter_mut().enumerate() {
                    for filter in &mut self.room_eq[side] {
                        *sample = filter.process(*sample);
                    }
                }
            }

            let spread = if chamber == 0 {
                let mut into = [0.0_f64; CHANNELS];
                let mut reflections = [0.0_f64; CHANNELS];
                for channel in 0..CHANNELS {
                    self.predelay[channel].write(source[channel]);
                    let delayed = self.predelay[channel].read(predelay.max(1.0));
                    self.early[channel].write(delayed);
                    // ⛔ **The six images, each at its own distance.** ⚠ The two
                    // channels take them in opposite order, so the early field is
                    // wide without either side being a copy.
                    for which in 0..IMAGE_SOURCES {
                        // ⚠ The two channels take the images in opposite order, so
                        // the early field is wide without either side being a copy
                        // of the other.
                        let taken = if channel == 0 {
                            which
                        } else {
                            IMAGE_SOURCES - 1 - which
                        };
                        let (seconds, gain) = images[taken];
                        let position = (seconds * self.sample_rate)
                            .clamp(1.0, self.early[channel].max_delay());
                        reflections[channel] += self.early[channel].read(position) * gain;
                    }
                    // ⛔⛔ **The late path reads the pre-delay SOONER, by exactly
                    // what the diffusers hold it back.** An all-pass at a
                    // coefficient of zero is a pure delay of its own length, and
                    // they sat in front of the tank at every setting: a 38 ms gap
                    // between the early reflections and the tail that no control
                    // asked for. ⚠ A pre-delay shorter than the diffusers cannot
                    // be shortened by them; the late field then starts as close
                    // as they allow.
                    let mut smeared = self.predelay[channel]
                        .read((predelay - self.diffuser_delay).max(1.0))
                        * ROOM_LATE_LEVEL;
                    for stage in &mut self.diffusers[channel] {
                        smeared = stage.process(smeared);
                    }
                    into[channel] = smeared;
                }
                let late = self.tank.process(into, 0.0, 0.0);
                for channel in 0..CHANNELS {
                    let wet = early_late
                        .mul_add(late[channel] - reflections[channel], reflections[channel]);
                    into[channel] = self.air[channel].process(wet);
                }
                // ⚠ The width matrix every reverb here shares — the same function,
                // not a copy of it.
                super::super::reverb::widen(into, width)
            } else {
                // ⛔⛔ **The chamber**: the loudspeaker plays the sum, the
                // microphones hear the room's images, the tail is the room's own.
                let mut speaker = (source[0] + source[1]) * 0.5;
                for filter in &mut self.speaker {
                    speaker = filter.process(speaker);
                }
                self.predelay[0].write(speaker);
                let delayed = self.predelay[0].read(predelay.max(1.0));
                let mics: [f64; MICS] = model.process(delayed);
                let early = if centre_only {
                    [mics[1], mics[1]]
                } else {
                    // ⚠ Left and right, each with the centre beside it.
                    let scale = 1.0 / (1.0 + core::f64::consts::FRAC_1_SQRT_2);
                    [
                        core::f64::consts::FRAC_1_SQRT_2.mul_add(mics[1], mics[0]) * scale,
                        core::f64::consts::FRAC_1_SQRT_2.mul_add(mics[1], mics[2]) * scale,
                    ]
                };
                let late_feed = self.predelay[0].read((predelay - self.diffuser_delay).max(1.0))
                    * ROOM_LATE_LEVEL;
                let mut into = [late_feed, late_feed];
                for (channel, sample) in into.iter_mut().enumerate() {
                    for stage in &mut self.diffusers[channel] {
                        *sample = stage.process(*sample);
                    }
                }
                let late = self.tank.process(into, 0.0, 0.0);
                let mut wet = [0.0_f64; CHANNELS];
                for channel in 0..CHANNELS {
                    let heard = early[channel] * CHAMBER_EARLY_LEVEL;
                    wet[channel] = self.mic_tone[channel]
                        .process(early_late.mul_add(late[channel] - heard, heard));
                }
                super::super::reverb::widen(wet, width)
            };
            let wet = if blend > 0.0 {
                // ⛔ The tape path against the room.
                let path = if echo_on { taped } else { source };
                [
                    blend.mul_add(path[0] - spread[0], spread[0]),
                    blend.mul_add(path[1] - spread[1], spread[1]),
                ]
            } else {
                spread
            };
            let mut out = [
                mix.mul_add(wet[0] - dry[0], dry[0]),
                mix.mul_add(wet[1] - dry[1], dry[1]),
            ];
            let output_gain = self.output_gain.advance();
            if output_gain != 1.0 {
                out = [out[0] * output_gain, out[1] * output_gain];
            }
            out_peak = out_peak.max(out[0].abs()).max(out[1].abs());
            left[index] = out[0];
            right[index] = out[1];
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            self.readings = [
                in_peak as f32,
                out_peak as f32,
                if in_peak >= 1.0 { 1.0 } else { 0.0 },
                if out_peak >= 1.0 { 1.0 } else { 0.0 },
                self.tank.rt60() as f32,
                0.0,
                0.0,
                0.0,
            ];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::space::test_util::{assert_unchanged, device, SETTLE};
    use crate::registry;
    use crate::testing::{render, GATE_RATE};

    /// A short burst after `SETTLE` samples of silence, then silence again.
    fn burst(frames: usize, hz: f64) -> Vec<f64> {
        let mut signal = vec![0.0_f64; frames];
        for (index, slot) in signal.iter_mut().skip(SETTLE).take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * hz * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        signal
    }

    #[test]
    fn a_bigger_room_is_a_longer_room() {
        // ⛔⛔ **THE CLAIM: the room is in the arithmetic.** Change the
        // dimensions and the early reflections move, because their delays come
        // from the distances. A reverb whose "size" was a preset name could not
        // do this.
        // ⚠ **All three dimensions**, because the first reflection comes from
        // the NEAREST wall — leaving the width at its default meant a
        // forty-metre room's first arrival was still its six-metre width, and
        // the gate measured 2.4× where the geometry says far more.
        let tail = |length: f64, width: f64, height: f64| -> f64 {
            let mut room = device("room");
            room.set_param(room::LENGTH, length);
            room.set_param(room::WIDTH, width);
            room.set_param(room::HEIGHT, height);
            room.set_param(room::MIX, 100.0);
            room.set_param(room::EARLY_LATE, 0.0); // early field only
            room.set_param(room::PREDELAY, 0.0);
            let out = render(room.as_mut(), &burst(48_000, 700.0), 128);
            // ⛔ **WHEN the first reflection arrives**, not where the energy
            // sits on average.
            //
            // ▶ A centre of energy is dominated by whichever reflections are
            // loudest, and a distant wall is quiet as well as late — sound
            // falls off as `1/r`. So a 40 m room and a 3 m one answered 1683 and
            // 1566, which measures the amplitude law rather than the geometry.
            // The arrival time IS the geometry.
            // ⚠ From where the burst starts, so the smoother's ramp is behind
            // it — see `SETTLE`.
            let tail = &out[SETTLE..];
            let peak = tail.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
            let threshold = peak * 0.2;
            #[allow(clippy::cast_precision_loss)]
            let arrival = tail
                .iter()
                .position(|sample| sample.abs() > threshold)
                .unwrap_or(usize::MAX) as f64;
            arrival
        };
        let small = tail(3.0, 2.5, 2.5);
        let large = tail(40.0, 30.0, 15.0);
        assert!(
            large > small * 3.0,
            "a 40 m room's first reflection arrived at {large:.0} and a 3 m one's at {small:.0}"
        );
    }

    #[test]
    fn a_room_at_its_defaults_lets_a_bass_note_die_away() {
        // ⛔⛔ **CRD2 in `Wavelyne Room`.** Its low decay comes from the absorption —
        // 1.52 at the default 35 % — and the tank fed that back as a DC gain
        // on every pass, so the default room ran a bass note to infinity.
        let mut room = device("room");
        room.set_param(room::MIX, 100.0);
        let second = GATE_RATE as usize;
        let mut input = vec![0.0_f64; second * 6];
        for (index, slot) in input.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 100.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(room.as_mut(), &input, 480);
        let sums: Vec<f64> = output
            .chunks(second)
            .map(|chunk| chunk.iter().map(|s| s * s).sum::<f64>())
            .collect();
        assert!(sums.iter().all(|sum| sum.is_finite()), "{sums:?}");
        for pair in sums.windows(2) {
            assert!(pair[1] < pair[0], "the room's tail grew: {sums:?}");
        }
    }

    /// Where `output`'s first non-zero sample is, from `from` on.
    fn first_sound(output: &[f64], from: usize) -> usize {
        output
            .iter()
            .skip(from)
            .position(|sample| sample.abs() > 1e-15)
            .map_or(usize::MAX, |at| at + from)
    }

    #[test]
    fn the_late_field_arrives_when_the_tank_says_at_every_diffusion() {
        // ⛔⛔ **The Diffusion all-passes were a 38 ms delay in front of the
        // tank at EVERY setting.** An all-pass at a coefficient of zero is a
        // pure delay of its own length, and four of them sat between the
        // pre-delay and the late field: a gap opened between the early
        // reflections and the tail that no control asked for. The tank is
        // fed that much sooner, so at Diffusion 0 the late field starts
        // exactly where the pre-delay and the tank put it.
        let spec = registry::find("room").expect("in the roster");
        let mut room = Room::new(spec);
        room.prepare(GATE_RATE, 480);
        room.set_param(room::DIFFUSION, 0.0);
        room.set_param(room::EARLY_LATE, 100.0);
        room.set_param(room::MIX, 100.0);
        room.settle();
        // ⚠ One silent block, so the tank is set up as the controls say.
        let _ = render(&mut room, &[0.0; 480], 480);

        // The tank's own first answer to an impulse.
        let mut tank = room.tank.clone();
        tank.reset();
        let tank_first = (0..24_000)
            .position(|n| {
                let input = if n == 0 { 1.0 } else { 0.0 };
                tank.process([input, input], 0.0, 0.0)[0].abs() > 1e-15
            })
            .expect("the tank answered");

        room.reset();
        let mut input = vec![0.0_f64; 24_000];
        input[0] = 1.0;
        let output = render(&mut room, &input, 480);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let predelay = (room.params.get(room::PREDELAY) / 1_000.0 * GATE_RATE).round() as usize;
        let arrived = first_sound(&output, 1);
        assert_eq!(
            arrived,
            predelay + tank_first,
            "the late field arrived at {arrived}, where the pre-delay and the tank put it at {}",
            predelay + tank_first
        );
    }

    #[test]
    fn diffusion_smears_the_input_rather_than_turning_it_down() {
        // ⛔ **Wavelyne Room's Diffusion was an input GAIN** — `0.5 + 0.5·d` on what
        // entered the tank — so the control made the late field quieter and
        // changed nothing about its shape. Diffusion is how smeared the input
        // is before the tank: at zero an impulse arrives as discrete taps and
        // at full it arrives as a burst.
        let peakiness = |diffusion: f64| -> f64 {
            let mut room = device("room");
            room.set_param(room::DIFFUSION, diffusion);
            room.set_param(room::EARLY_LATE, 100.0);
            room.set_param(room::MIX, 100.0);
            room.set_param(room::PREDELAY, 0.0);
            // ⚠ Three settles in, so the Mix has arrived, and the window
            // starts the sample AFTER the impulse: a dry leak through a mix
            // still gliding is one spike, and it is the same spike at every
            // diffusion — the first version of this test measured that.
            let at = SETTLE * 3;
            let mut input = vec![0.0_f64; at + 12_000];
            input[at] = 1.0;
            let output = render(room.as_mut(), &input, 480);
            let tail = &output[at + 1..at + 7_200];
            let peak = tail.iter().fold(0.0_f64, |w, s| w.max(s.abs()));
            let rms = (tail.iter().map(|s| s * s).sum::<f64>() / tail.len() as f64).sqrt();
            peak / rms.max(1e-30)
        };
        let dry = peakiness(0.0);
        let smeared = peakiness(100.0);
        assert!(
            smeared < dry * 0.8,
            "full diffusion left the late field as peaky as none ({smeared:.2} against {dry:.2})"
        );
    }

    #[test]
    fn a_long_pre_delay_is_a_long_pre_delay_at_every_rate() {
        // ⛔ **CRD20** in `Wavelyne Room`: its pre-delay line was 32 768 samples at
        // every rate, 170 ms at 192 kHz against a control that offers 250.
        let arrival = |rate: f64, predelay_ms: f64| -> f64 {
            let mut room = registry::build("room", rate, 512).expect("built");
            room.set_param(room::MIX, 100.0);
            room.set_param(room::PREDELAY, predelay_ms);
            let context = crate::device::Context {
                sample_rate: rate,
                rolling: true,
                ..crate::device::Context::default()
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (impulse_at, frames) = ((rate * 0.25) as usize, (rate * 0.9) as usize);
            let block = 512;
            let mut scratch = vec![0.0_f64; block * CHANNELS];
            let mut at = 0;
            while at < frames {
                scratch.fill(0.0);
                if (at..at + block).contains(&impulse_at) {
                    scratch[impulse_at - at] = 1.0;
                    scratch[block + impulse_at - at] = 1.0;
                }
                {
                    let (head, rest) = scratch.split_at_mut(block);
                    let mut frame = Block {
                        lanes: [&mut head[..], &mut rest[..]],
                        notes: &[],
                        context,
                    };
                    room.process(&mut frame);
                }
                if at > impulse_at {
                    if let Some(offset) = scratch[..block].iter().position(|s| s.abs() > 1e-6) {
                        #[allow(clippy::cast_precision_loss)]
                        return (at + offset - impulse_at) as f64 / rate;
                    }
                }
                at += block;
            }
            f64::INFINITY
        };
        for rate in [48_000.0, 192_000.0] {
            let moved = arrival(rate, 250.0) - arrival(rate, 50.0);
            assert!(
                (moved - 0.2).abs() < 0.002,
                "at {rate} Hz, 200 ms more pre-delay moved the first arrival by {:.1} ms",
                moved * 1_000.0
            );
        }
    }

    // ── TASK-643 ─────────────────────────────────────────────────────────────

    #[test]
    fn the_defaults_sound_as_they_did_before_the_flagship() {
        // ⛔⛔ An old project sounds as it was saved: Your Room, the echo, the
        // filters and the trims at rest. ⚠ Re-pinned 2026-11-14 (the
        // integration follow-ups; the owner: "the new sound"): Your Room's
        // decay is held at 1 kHz now, so its tail is a little longer — energy
        // +0.08 % left, +0.12 % right at its 2.2 s default. Everything else
        // here is as it was.
        assert_unchanged(
            "room",
            &[],
            (767.481_750_747_825_8, 463.739_631_942_027_36),
            &[
                -0.153_083_936_841_466_48,
                -0.052_471_104_095_647_76,
                -0.166_935_695_109_788_62,
                0.010_595_770_311_912_188,
                0.044_541_575_013_323_585,
                -0.014_893_987_482_164_184,
                -0.001_468_152_435_117_020_7,
                0.003_472_221_899_167_764,
                -0.001_261_784_124_556_167_6,
                0.000_804_320_444_642_629_8,
            ],
        );
        assert_unchanged(
            "room",
            &[(room::SHAPE, 1.0), (room::DIFFUSION, 0.0)],
            (770.528_620_018_430_2, 470.201_174_780_418_85),
            &[
                -0.153_151_194_396_005_4,
                -0.048_782_410_326_342_44,
                -0.161_747_229_081_378_54,
                0.008_941_828_739_329_891,
                0.045_686_885_761_836_4,
                -0.012_080_759_926_018_378,
                -0.001_903_286_607_667_345_8,
                0.002_714_084_590_351_128_5,
                -0.001_390_002_575_756_737_4,
                0.000_563_342_724_661_737_8,
            ],
        );
    }

    /// A room with `settings`, fully wet.
    fn wet(settings: &[(usize, f64)]) -> Box<dyn StockDevice> {
        let mut room = device("room");
        room.set_param(room::MIX, 100.0);
        for (index, value) in settings {
            room.set_param(*index, *value);
        }
        room.settle();
        room
    }

    /// ⛔ **How one octave of the tail decays** — an impulse in, the answer through
    /// two band-passes an octave wide at `hz`, then Schroeder's backward
    /// integration, T30 extrapolated: the way a room's octave-band RT60 is
    /// measured.
    ///
    /// ⚠ **An impulse, an octave.** A tone burst excites only the few modes
    /// within a few hertz of it, and a decay measured on five modes beats: the
    /// first version of this test read a tail 6–16 % long or short at random
    /// by mode. An octave holds hundreds.
    fn rt60_at(device: &mut dyn StockDevice, hz: f64, seconds: f64) -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * GATE_RATE) as usize;
        let mut input = vec![0.0_f64; frames];
        input[0] = 1.0;
        let output = render(device, &input, 512);
        let mut first = Svf::new(Band::band_pass(hz, core::f64::consts::SQRT_2), GATE_RATE);
        let mut second = Svf::new(Band::band_pass(hz, core::f64::consts::SQRT_2), GATE_RATE);
        let energy: Vec<f64> = output
            .iter()
            .map(|sample| {
                let filtered = second.process(first.process(*sample));
                filtered * filtered
            })
            .collect();
        let total: f64 = energy.iter().sum();
        assert!(total > 0.0, "nothing came out");
        let mut running = total;
        let mut from = None;
        for (index, value) in energy.iter().enumerate() {
            let db = 10.0 * (running / total).max(1e-300).log10();
            if from.is_none() && db <= -5.0 {
                from = Some(index);
            }
            if db <= -35.0 {
                #[allow(clippy::cast_precision_loss)]
                return (index - from.unwrap_or(0)) as f64 / GATE_RATE * 2.0;
            }
            running -= value;
        }
        panic!("the tail never fell 35 dB at {hz} Hz");
    }

    #[test]
    fn a_chambers_rt60_is_its_decay_within_five_percent() {
        // ⛔⛔ **TASK-643's Verify on the chambers: the RT60 within 5 % of the
        // decay the controls set** — the chamber's own at its middle
        // (Sabine's for the geometry), times Decay Scale — at both ends of the
        // scale and between. ⚠ Tighter than the Vault spec's 8 %, which it
        // replaces; measured 2026-11-14 the worst was 1.4 %.
        let mut wrong = Vec::new();
        for (index, shape) in CHAMBERS.iter().enumerate() {
            for scale in [50.0_f64, 100.0, 150.0] {
                #[allow(clippy::cast_precision_loss)]
                let mut room = wet(&[
                    (CHAMBER, (index + 1) as f64),
                    (room::EARLY_LATE, 100.0),
                    (DECAY_SCALE, scale),
                ]);
                let expected = shape.sabine(1) * scale / 100.0;
                let measured = rt60_at(room.as_mut(), 1_000.0, expected * 1.1);
                println!("chamber {index} at {scale} %: {measured:.3} s against {expected:.3} s");
                if (measured - expected).abs() / expected >= 0.05 {
                    wrong.push(format!("chamber {index} at {scale} %: {measured:.3} s"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn your_rooms_rt60_is_its_decay_within_five_percent_across_its_range() {
        // ⛔ The room built in metres: its Decay control is its RT60 in the
        // 1 kHz octave, across the control's whole range and at both ends of
        // the Air. ▶ The integration follow-ups (2026-11-14, the owner: "the
        // new sound"): the decay is held at 1 kHz (`YOUR_ROOM_REFERENCE_HZ`);
        // before, the air's damping, taken a little every pass, drew the
        // middle under the control past its 2.2 s default — 5.41 s for 6 s.
        // ⚠ At a heavy Air (2 kHz) the octave spans 0.5 to 1.8 dB of damping
        // a pass, so no one decay holds all of it, and past a few seconds the
        // air takes more each pass than the decay leaves (no line's gain
        // passes one): there it is held to never ringing longer than asked —
        // a tilted tank whose middle the reference raised once grew there.
        let mut wrong = Vec::new();
        for decay in [2.2, 6.0, 12.0] {
            let mut room = wet(&[
                (room::EARLY_LATE, 100.0),
                (room::DECAY, decay),
                (room::AIR, 2.0),
            ]);
            let measured = rt60_at(room.as_mut(), 1_000.0, decay * 1.5 + 0.2);
            if measured > decay * 1.25 {
                wrong.push(format!("{decay} s at air 2 rang {measured:.3} s"));
            }
        }
        for (air, decays) in [
            (8.0, &[0.3_f64, 0.8, 2.2, 4.0, 6.0, 9.0, 12.0][..]),
            (20.0, &[0.8, 2.2, 6.0, 12.0][..]),
        ] {
            for &decay in decays {
                let mut room = wet(&[
                    (room::EARLY_LATE, 100.0),
                    (room::DECAY, decay),
                    (room::AIR, air),
                ]);
                let measured = rt60_at(room.as_mut(), 1_000.0, decay * 1.2 + 0.2);
                println!("your room at {decay} s, air {air}: {measured:.3} s");
                if (measured - decay).abs() / decay >= 0.05 {
                    wrong.push(format!("{decay} s at air {air} rang {measured:.3} s"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn a_chambers_direct_sound_arrives_on_its_geometry() {
        // ⛔ The loudspeaker heard at the centre microphone after its distance
        // over the speed of sound — within a tenth of a millisecond.
        for (index, shape) in CHAMBERS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let mut room = wet(&[
                (CHAMBER, (index + 1) as f64),
                (room::EARLY_LATE, 0.0),
                (room::PREDELAY, 0.0),
                (MICS_CONTROL, 1.0),
                (SPEAKER, 1.0),
            ]);
            let mut input = vec![0.0_f64; 9_600];
            input[0] = 1.0;
            let output = render(room.as_mut(), &input, 512);
            let mic = shape.positions[0][1];
            let distance = ((mic[0] - shape.speaker[0]).powi(2)
                + (mic[1] - shape.speaker[1]).powi(2)
                + (mic[2] - shape.speaker[2]).powi(2))
            .sqrt();
            let peak = output.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
            #[allow(clippy::cast_precision_loss)]
            let arrived = output
                .iter()
                .position(|s| s.abs() > peak * 0.1)
                .expect("the chamber answered") as f64
                / GATE_RATE;
            // ⚠ The predelay line reads one sample late at a pre-delay of
            // zero, and the loudspeaker's filters ring a little: a tenth of a
            // millisecond either way.
            assert!(
                (arrived - distance / 343.0).abs() < 0.000_15,
                "chamber {index}: the direct sound arrived at {:.3} ms, the geometry says {:.3} ms",
                arrived * 1_000.0,
                distance / 343.0 * 1_000.0
            );
        }
    }

    /// The early field's energy in the first `frames`, from one impulse.
    fn early_energy(settings: &[(usize, f64)], frames: usize) -> f64 {
        let mut base = vec![(room::EARLY_LATE, 0.0), (room::PREDELAY, 0.0)];
        base.extend_from_slice(settings);
        let mut room = wet(&base);
        let mut input = vec![0.0_f64; frames];
        input[0] = 1.0;
        render(room.as_mut(), &input, 512)
            .iter()
            .map(|s| s * s)
            .sum()
    }

    #[test]
    fn the_speaker_turned_to_the_wall_and_the_pillar_take_the_direct_sound_away() {
        // ⛔ The register's chambers: a loudspeaker at the wall is more diffuse
        // (less direct), and a microphone behind a pillar hears the direct
        // path shadowed.
        let direct = 480; // 10 ms: the direct path and little else.
        let facing = early_energy(&[(CHAMBER, 1.0), (MIC_POSITION, 0.0)], direct + 600);
        let at_wall = early_energy(
            &[(CHAMBER, 1.0), (MIC_POSITION, 0.0), (SPEAKER_FACING, 1.0)],
            direct + 600,
        );
        assert!(
            at_wall < facing * 0.5,
            "at the wall {at_wall:e} against facing {facing:e}"
        );
        // ⚠ Behind a pillar against the rear wall, which is about as far.
        let rear = early_energy(&[(CHAMBER, 1.0), (MIC_POSITION, 1.0)], 4_800);
        let hidden = early_energy(&[(CHAMBER, 1.0), (MIC_POSITION, 2.0)], 4_800);
        assert!(
            hidden < rear,
            "behind the pillar {hidden:e} against the rear wall {rear:e}"
        );
    }

    #[test]
    fn the_tape_echo_feeds_the_room_and_its_loop_cannot_run_away() {
        // ⛔ The echo before the room delays what the room hears by its time;
        // and a loop past unity runs at a level, never to infinity.
        let first = |settings: &[(usize, f64)]| -> usize {
            let mut base = vec![(room::PREDELAY, 0.0)];
            base.extend_from_slice(settings);
            let mut room = wet(&base);
            let mut input = vec![0.0_f64; 24_000];
            input[0] = 1.0;
            let output = render(room.as_mut(), &input, 512);
            output
                .iter()
                .position(|s| s.abs() > 1e-6)
                .expect("an answer")
        };
        let plain = first(&[]);
        let echoed = first(&[(ECHO, 1.0), (ECHO_TIME, 100.0)]);
        assert!(
            echoed.abs_diff(plain + 4_800) <= 2,
            "the room answered at {plain} plain and {echoed} through a 100 ms tape"
        );
        let mut room = wet(&[
            (ECHO, 1.0),
            (ECHO_TIME, 50.0),
            (ECHO_FEEDBACK, 120.0),
            (LOOP_DRIVE, 12.0),
            (ECHO_BLEND, 100.0),
        ]);
        let mut noise = crate::rng::stream(13, "test/room/runaway");
        let input: Vec<f64> = (0..4_800).map(|_| noise.bipolar() * 0.8).collect();
        let _ = render(room.as_mut(), &input, 512);
        let output = render(room.as_mut(), &vec![0.0; 240_000], 512);
        assert!(
            output.iter().all(|s| s.is_finite() && s.abs() < 4.0),
            "the loop ran away"
        );
    }

    #[test]
    fn the_loop_filters_darken_every_pass() {
        // ⛔ A top cut in the loop acts again on every repeat: each echo is
        // duller than the one before.
        let mut room = wet(&[
            (ECHO, 1.0),
            (ECHO_TIME, 100.0),
            (ECHO_FEEDBACK, 80.0),
            (LOOP_HIGH_CUT, 3_500.0),
            (ECHO_BLEND, 100.0),
        ]);
        let mut input = vec![0.0_f64; 24_000];
        input[0] = 1.0;
        let output = render(room.as_mut(), &input, 512);
        let brightness = |from: usize| -> f64 {
            let window = &output[from..from + 2_400];
            let mut high = Svf::new(Band::high_pass(5_000.0, 0.707), GATE_RATE);
            let top: f64 = window
                .iter()
                .map(|s| {
                    let h = high.process(*s);
                    h * h
                })
                .sum();
            let all: f64 = window.iter().map(|s| s * s).sum();
            top / all.max(1e-30)
        };
        let second = brightness(9_600 - 200);
        let fourth = brightness(19_200 - 200);
        assert!(
            fourth < second,
            "the fourth pass {fourth:e} was no duller than the second {second:e}"
        );
    }

    #[test]
    fn the_room_eq_cuts_what_enters_the_room() {
        let lows = |settings: &[(usize, f64)]| -> f64 {
            let mut room = wet(settings);
            let tone: Vec<f64> = (0..24_000)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = n as f64 / GATE_RATE;
                    0.3 * (core::f64::consts::TAU * 150.0 * t).sin()
                })
                .collect();
            render(room.as_mut(), &tone, 512)[12_000..]
                .iter()
                .map(|s| s * s)
                .sum()
        };
        let open = lows(&[]);
        let cut = lows(&[(ROOM_EQ, 1.0), (LOW_CUT, 1_000.0)]);
        assert!(
            cut < open * 0.01,
            "a 1 kHz bass cut left {cut:e} of {open:e} at 150 Hz"
        );
    }

    #[test]
    fn the_trims_move_the_level_and_the_meters_read_it() {
        let mut room = wet(&[(OUTPUT, -12.0)]);
        let tone: Vec<f64> = (0..9_600)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / GATE_RATE;
                1.2 * (core::f64::consts::TAU * 440.0 * t).sin()
            })
            .collect();
        let quiet = render(room.as_mut(), &tone, 512);
        let mut loud = wet(&[]);
        let full = render(loud.as_mut(), &tone, 512);
        let ratio =
            quiet.iter().map(|s| s * s).sum::<f64>() / full.iter().map(|s| s * s).sum::<f64>();
        assert!(
            (10.0 * ratio.log10() + 12.0).abs() < 0.1,
            "−12 dB read {:.2} dB",
            10.0 * ratio.log10()
        );
        let mut readings = [0.0_f32; READINGS];
        assert!(room.readings(&mut readings));
        assert!(readings[0] > 1.1, "the input meter read {}", readings[0]);
        assert!(
            (readings[2] - 1.0).abs() < f32::EPSILON,
            "the input clipped and nothing said so"
        );
    }

    #[test]
    fn a_chamber_with_its_tape_running_does_not_hang_on_the_hosts_block_size() {
        // ⛔ The tape's transport, its modulation and the chamber's images run
        // per sample: a block of one frame and one of 512 make the same sound.
        let (left, right) = crate::testing::host_signal(12_000);
        let settings = [
            (CHAMBER, 1.0),
            (MIC_POSITION, 2.0),
            (ECHO, 1.0),
            (ECHO_FEEDBACK, 70.0),
            (PITCH_MOD, 60.0),
            (AMP_MOD, 60.0),
            (LOOP_DRIVE, 9.0),
            (ROOM_EQ, 1.0),
            (BELL, 6.0),
            (ECHO_BLEND, 30.0),
        ];
        let (block, apart) = crate::testing::block_size_deviation("room", &settings, &left, &right)
            .expect("it builds");
        assert!(
            apart < 1e-9,
            "{block}-frame blocks differed from one frame at a time by {apart:e}"
        );
    }

    #[test]
    fn every_new_control_reaches_the_sound() {
        // ⛔ No control on the panel the audio ignores — each moved off its
        // default, with the section it belongs to switched on.
        let spec = registry::find("room").expect("on the roster");
        let hear = |settings: &[(usize, f64)]| -> Vec<f64> {
            let mut room = wet(settings);
            let (left, right) = crate::testing::host_signal(24_000);
            let (mut l, r) = crate::testing::render_stereo(room.as_mut(), &left, &right, 480);
            l.extend_from_slice(&r);
            l
        };
        for index in CHAMBER..=OUTPUT {
            let param = spec.params[index];
            let context: Vec<(usize, f64)> = match index {
                SPEAKER | SPEAKER_FACING | MIC_TYPE | MIC_POSITION | MICS_CONTROL | DECAY_SCALE => {
                    vec![(CHAMBER, 1.0)]
                }
                ECHO_TIME | SYNC | ECHO_OFFSET | ECHO_FEEDBACK | LOOP_HIGH_CUT | LOOP_LOW_CUT
                | LOOP_BELL | LOOP_DRIVE | AMP_MOD | PITCH_MOD => {
                    vec![(ECHO, 1.0), (ECHO_FEEDBACK, 50.0)]
                }
                RATE => vec![(ECHO, 1.0), (AMP_MOD, 50.0)],
                LOW_CUT | HIGH_CUT | BELL | BELL_FREQUENCY => vec![(ROOM_EQ, 1.0), (BELL, 6.0)],
                _ => Vec::new(),
            };
            let moved = if (param.max - param.default).abs() >= (param.default - param.min).abs() {
                param.max
            } else {
                param.min
            };
            if (moved - param.default).abs() < 1e-12 {
                continue;
            }
            let mut with = context.clone();
            with.push((index, moved));
            assert!(
                hear(&with) != hear(&context),
                "{} moved to {moved} changed nothing",
                param.id
            );
        }
    }

    #[test]
    fn the_tape_loop_records_through_the_tape_machine() {
        // ⛔ The integration follow-ups (2026-11-14; the owner: "the new
        // sound"): every repeat of the chamber echo is re-recorded through
        // `Wavelyne Tape`'s machine and read on its transport — the one tape
        // engine. Pinned here: Your Room with the echo running, fed back, its
        // loop driven, both modulations moving. (With no feedback the loop is
        // as it was: the first pass never meets the machine.)
        assert_unchanged(
            "room",
            &[
                (ECHO, 1.0),
                (ECHO_TIME, 60.0),
                (ECHO_FEEDBACK, 70.0),
                (LOOP_DRIVE, 9.0),
                (PITCH_MOD, 40.0),
                (AMP_MOD, 20.0),
                (ECHO_BLEND, 60.0),
            ],
            (568.726_106_367_918_5, 615.080_658_058_528_9),
            &[
                -0.156_679_714_047_633_92,
                -0.044_714_807_745_056_886,
                -0.111_836_562_082_532_97,
                -0.042_415_268_677_442_525,
                0.032_392_577_207_780_694,
                -0.008_884_849_653_083_636,
                0.000_313_050_446_765_139_04,
                -0.002_740_106_908_890_087_3,
                -0.000_468_004_090_140_031_56,
                0.000_213_187_485_255_532_28,
            ],
        );
    }
}
