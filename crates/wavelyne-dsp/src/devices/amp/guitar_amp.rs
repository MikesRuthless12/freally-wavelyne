// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Guitar Amp — the amp suite (TASK-379, raised by TASK-648)
// ─────────────────────────────────────────────────────────────────────────────

use super::guitar_amp as guitar;
use crate::device::{Block, Context, DeviceSpec, Idle, StockDevice, CHANNELS, READINGS};
use crate::devices::{gain_reduction_db, DryPath, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::level;
use wavelyne_amp::{
    Amp, AmpTone, Boost, DrivePedal, FuzzPedal, GraphicEq, Head, HeadControls, Octave,
    PowerControls, Rectifier, Voice, Wah, WahMode, HEAD_MODELS, OVERSAMPLING,
};
use wavelyne_studio::yin::Yin;

// `Wavelyne Guitar Amp`'s control indices, in panel order.
/// Which amplifier: Handscore's two voicings, then the twenty-five heads.
pub(super) const MODEL: usize = 0;
/// How hard the amp is hit.
pub(super) const INPUT: usize = 1;
/// Output trim.
pub(super) const OUTPUT: usize = 2;
/// ⛔ TASK-648 from here. The amp's gain pot.
pub(super) const GAIN: usize = 3;
/// Its bass.
pub(super) const BASS: usize = 4;
/// Its middle.
pub(super) const MID: usize = 5;
/// Its treble.
pub(super) const TREBLE: usize = 6;
/// Its presence.
pub(super) const PRESENCE: usize = 7;
/// Its master.
pub(super) const MASTER: usize = 8;
/// Its bright capacitor.
pub(super) const BRIGHT: usize = 9;
/// How far its supply sags.
pub(super) const SAG: usize = 10;
/// Its output valves' bias.
pub(super) const BIAS: usize = 11;
/// The expert panel: the mains voltage.
pub(super) const VOLTAGE: usize = 12;
/// The rectifier.
pub(super) const RECTIFIER: usize = 13;
/// How fast the supply recovers.
pub(super) const SUPPLY: usize = 14;
/// The mains frequency.
pub(super) const MAINS: usize = 15;
/// The ripple on the supply.
pub(super) const RIPPLE: usize = 16;
/// The amp's tremolo depth.
pub(super) const TREMOLO_DEPTH: usize = 17;
/// Its rate.
pub(super) const TREMOLO_RATE: usize = 18;
/// Which input: both sides, the left or the right.
pub(super) const INPUT_CHANNEL: usize = 19;
/// The input noise gate.
pub(super) const NOISE_GATE: usize = 20;
/// Where it opens.
pub(super) const GATE_THRESHOLD: usize = 21;
/// The tuner: off, on, or on with the output muted.
pub(super) const TUNER: usize = 22;
/// The strings it tunes to.
pub(super) const TUNING: usize = 23;
/// Concert A.
pub(super) const REFERENCE_PITCH: usize = 24;
/// The tuner's transposition.
pub(super) const TUNER_TRANSPOSE: usize = 25;
/// A reference tone while the tuner is on.
pub(super) const REFERENCE_TONE: usize = 26;
/// The compressor pedal.
pub(super) const COMPRESSOR: usize = 27;
/// How hard it compresses.
pub(super) const COMPRESSION: usize = 28;
/// Its make-up level.
pub(super) const COMPRESSOR_LEVEL: usize = 29;
/// The wah: off, by the pedal, or automatic.
pub(super) const WAH: usize = 30;
/// The wah pedal's position.
pub(super) const WAH_PEDAL: usize = 31;
/// How far the playing moves an automatic wah.
pub(super) const WAH_SENSITIVITY: usize = 32;
/// The octave pedal: off, down, up or both.
pub(super) const OCTAVE: usize = 33;
/// How much octave.
pub(super) const OCTAVE_MIX: usize = 34;
/// The boost: off, clean, treble or mid.
pub(super) const BOOST: usize = 35;
/// How much.
pub(super) const BOOST_LEVEL: usize = 36;
/// The drive pedal.
pub(super) const DRIVE_PEDAL: usize = 37;
/// Its circuit.
pub(super) const DRIVE_TYPE: usize = 38;
/// How hard it drives.
pub(super) const DRIVE: usize = 39;
/// Its tone.
pub(super) const DRIVE_TONE: usize = 40;
/// Its level.
pub(super) const DRIVE_LEVEL: usize = 41;
/// The fuzz pedal.
pub(super) const FUZZ_PEDAL: usize = 42;
/// Its circuit.
pub(super) const FUZZ_TYPE: usize = 43;
/// How much fuzz.
pub(super) const FUZZ: usize = 44;
/// Its tone.
pub(super) const FUZZ_TONE: usize = 45;
/// Its level.
pub(super) const FUZZ_LEVEL: usize = 46;
/// The graphic EQ pedal.
pub(super) const EQ_PEDAL: usize = 47;
/// Its first band; the seven follow in order.
pub(super) const EQ_FIRST: usize = 48;
/// The chorus pedal (Wavelyne Chorus, hosted).
pub(super) const CHORUS_PEDAL: usize = 55;
/// Its rate.
pub(super) const CHORUS_RATE: usize = 56;
/// Its depth.
pub(super) const CHORUS_DEPTH: usize = 57;
/// Its mix.
pub(super) const CHORUS_MIX: usize = 58;
/// The doubler (Wavelyne Doubler, hosted).
pub(super) const DOUBLER: usize = 59;
/// Its spread.
pub(super) const DOUBLER_WIDTH: usize = 60;
/// Its mix.
pub(super) const DOUBLER_MIX: usize = 61;
/// The delay (Wavelyne Delay, hosted).
pub(super) const DELAY_PEDAL: usize = 62;
/// Its time.
pub(super) const DELAY_TIME: usize = 63;
/// Its feedback.
pub(super) const DELAY_FEEDBACK: usize = 64;
/// Its mix.
pub(super) const DELAY_MIX: usize = 65;
/// The reverb (Wavelyne Spring, hosted).
pub(super) const REVERB_PEDAL: usize = 66;
/// Its decay.
pub(super) const REVERB_DECAY: usize = 67;
/// Its mix.
pub(super) const REVERB_MIX: usize = 68;
/// The cabinet: the model's own, none, or any of Wavelyne Cabinet's.
pub(super) const CABINET: usize = 69;
/// The cabinet's microphone.
pub(super) const MIC_TYPE: usize = 70;
/// Where it points.
pub(super) const MIC_POSITION: usize = 71;
/// How far away.
pub(super) const MIC_DISTANCE: usize = 72;
/// How much room.
pub(super) const ROOM_BLEND: usize = 73;
/// What the side-chain keys: nothing, the compressor, the wah or both.
pub(super) const SIDECHAIN: usize = 74;
/// The output limiter.
pub(super) const LIMITER: usize = 75;
/// Dry and wet, the dry delayed to match.
pub(super) const MIX: usize = 76;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ **How long a change of Model crossfades**, in seconds.
///
/// ▶ The two voicings are two amps, each with its own filters and its own
/// oversampler, so jumping from one to the other mid-note is a step in the
/// waveform. Ten milliseconds is long enough to be a blend rather than a click
/// and short enough that an automated switch on a downbeat lands on it.
const MODEL_FADE_S: f64 = 0.01;

/// ⛔ **The heads' level in the suite against Handscore's voicings**, dB: the heads' family
/// level, through their cabinet, brought to where Crunch sits
/// (`every_head_plays_through_its_paired_cabinet_at_the_family_level`). ⚠ Measured: a held
/// note through Crunch and its 4×12 comes out at −23.3 dBFS, and through the heads and their
/// paired cabinets at −2.8 to −8.9 dBFS before this — Handscore's amp leaves a guitar some
/// 12 LU quieter than it came in, and the heads are trimmed to unity — so the family's middle
/// is brought down onto the Crunch.
const HEAD_MAKEUP_DB: f64 = -11.5;

/// The pedals, by their place in [`Pedalboard::order`].
const PEDAL_COMPRESSOR: usize = 0;
const PEDAL_WAH: usize = 1;
const PEDAL_OCTAVE: usize = 2;
const PEDAL_BOOST: usize = 3;
const PEDAL_DRIVE: usize = 4;
const PEDAL_FUZZ: usize = 5;
const PEDAL_EQ: usize = 6;
/// How many pedals.
const PEDALS: usize = 7;
/// ⛔ **The board's order as it comes**: compressor, octave, wah, fuzz, drive, boost, EQ —
/// the order a guitarist would wire them. A producer's own order travels as the device's
/// state ([`STATE_TAG`]).
const DEFAULT_ORDER: [usize; PEDALS] = [
    PEDAL_COMPRESSOR,
    PEDAL_OCTAVE,
    PEDAL_WAH,
    PEDAL_FUZZ,
    PEDAL_DRIVE,
    PEDAL_BOOST,
    PEDAL_EQ,
];
/// The state's tag: the pedals' order follows it, one byte a pedal.
const STATE_TAG: &[u8] = b"PEDALS1";

/// ⛔ **The tunings**, as MIDI notes, in the Tuning selector's order after *Chromatic*.
const TUNINGS: [&[u8]; 7] = [
    &[40, 45, 50, 55, 59, 64],
    &[38, 45, 50, 55, 59, 64],
    &[38, 43, 50, 55, 59, 62],
    &[38, 45, 50, 54, 57, 62],
    &[38, 45, 50, 55, 57, 62],
    &[28, 33, 38, 43],
    &[23, 28, 33, 38, 43],
];

/// Where each live reading sits ([`StockDevice::readings`]).
pub(crate) mod reading {
    /// The pitch the tuner hears, Hz (0: none).
    pub(crate) const TUNER_HZ: usize = 0;
    /// How far it is from its target, cents.
    pub(crate) const TUNER_CENTS: usize = 1;
    /// The target, a MIDI note (−1: none).
    pub(crate) const TUNER_NOTE: usize = 2;
    /// Whether the noise gate is open (1) or closed (0).
    pub(crate) const GATE_OPEN: usize = 3;
    /// The compressor's gain reduction, dB.
    pub(crate) const COMPRESSOR_DB: usize = 4;
    /// Where the wah pedal is, 0..1.
    pub(crate) const WAH_POSITION: usize = 5;
    /// The input's peak this block, dBFS.
    pub(crate) const INPUT_DB: usize = 6;
    /// The output's peak this block, dBFS.
    pub(crate) const OUTPUT_DB: usize = 7;
}

/// ⛔ **Paired on a voicing is its own built-in 4×12** — a fixed curve, the cabinet as Handscore
/// shipped it, with no microphone in it to move (TASK-653 §5.1; amp-fixes: the owner's rule that
/// no control may be dead).
const PAIRED_CABINET_FIXED: Idle = Idle {
    key: "pairedCabinetFixed",
    english: "On Paired, Crunch and High Gain play their own fixed 4×12, with no microphone to \
              move. Choose a cabinet to place one.",
};
/// No Cabinet: nothing to place a microphone at, and no room.
const NO_CABINET: Idle = Idle {
    key: "noCabinet",
    english: "No cabinet is in the path, so there is no microphone or room to set.",
};
/// ⛔ **The heads' parts Handscore's two voicings do not have**: the bright capacitor, the
/// output valves' bias and the whole supply (`AmpTone` takes none of them).
const HEADS_ONLY: Idle = Idle {
    key: "headsOnly",
    english: "Crunch and High Gain are fixed circuits without this part. It works on the heads.",
};
/// The wah on its pedal sweeps nothing by itself.
const WAH_AUTO_ONLY: Idle = Idle {
    key: "wahAutoOnly",
    english: "Moves the automatic wah. This wah follows its pedal.",
};

/// ⛔⛔ **WHY CONTROL `index` DOES NOTHING, AS THE SUITE STANDS** — what
/// [`StockDevice::idle`] says, and what `registry::idle` says for a rack card that is never
/// built: one answer, from the controls alone. Held to its word by
/// `tests/every_control_is_heard_or_idle.rs`.
pub(crate) fn idle_at(params: &Params, index: usize) -> Option<Idle> {
    // ⚠ The same test as `GuitarAmp::wanted_head`: the first two models are the voicings.
    let voicing = params.index_at(guitar::MODEL) < 2;
    match index {
        guitar::MIC_TYPE | guitar::MIC_POSITION | guitar::MIC_DISTANCE | guitar::ROOM_BLEND => {
            match params.index_at(guitar::CABINET) {
                0 if voicing => Some(PAIRED_CABINET_FIXED),
                1 => Some(NO_CABINET),
                _ => None,
            }
        }
        guitar::BRIGHT
        | guitar::BIAS
        | guitar::VOLTAGE
        | guitar::RECTIFIER
        | guitar::SUPPLY
        | guitar::MAINS
        | guitar::RIPPLE
            if voicing =>
        {
            Some(HEADS_ONLY)
        }
        guitar::WAH_SENSITIVITY if params.index_at(guitar::WAH) == 1 => Some(WAH_AUTO_ONLY),
        _ => None,
    }
}

/// Which engine is heard: one of Handscore's two voicings, or a head in slot 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    /// `0` Crunch, `1` High Gain.
    Voicing(usize),
    /// A head model, in engine slot `0` or `1`.
    Head(usize),
}

/// ⛔ **The compressor pedal**: the crate's one gain computer (`dynamics::gain_reduction_db`)
/// over a peak follower — or over the side-chain, when the key drives it.
#[derive(Clone, Copy, Debug)]
struct Compressor {
    follower: Follower,
    threshold_db: f64,
    ratio: f64,
    makeup: f64,
    keyed: bool,
    gain: f64,
    reduction_db: f64,
}

impl Compressor {
    fn new(over_rate: f64) -> Self {
        Self {
            follower: Follower::new(Detection::Peak, 0.003, 0.15, over_rate),
            threshold_db: -24.0,
            ratio: 4.0,
            makeup: 1.0,
            keyed: false,
            gain: 1.0,
            reduction_db: 0.0,
        }
    }

    /// `amount` 0..1 and the make-up `level_db`.
    fn set(&mut self, amount: f64, level_db: f64, keyed: bool) {
        let c = amount.clamp(0.0, 1.0);
        self.threshold_db = c * -32.0 + -8.0;
        self.ratio = c * 10.0 + 2.0;
        let automatic = 0.4 * -self.threshold_db * (1.0 - 1.0 / self.ratio);
        self.makeup = level::from_db(level_db + automatic);
        self.keyed = keyed;
    }

    fn run(&mut self, top: &mut [f64], key_gains: &[f64], position: usize) {
        for (j, v) in top.iter_mut().enumerate() {
            if self.keyed {
                let gain = key_gains
                    .get(position + j / OVERSAMPLING)
                    .copied()
                    .unwrap_or(1.0);
                *v *= gain * self.makeup;
            } else {
                let level = self.follower.process(v.abs());
                // ⚠ Once a host sample: the gain moves over milliseconds.
                if j % OVERSAMPLING == 0 {
                    let db = 20.0 * level.max(1e-9).log10();
                    self.reduction_db = gain_reduction_db(db, self.threshold_db, self.ratio, 6.0);
                    self.gain = level::from_db(self.reduction_db);
                }
                *v *= self.gain * self.makeup;
            }
        }
    }

    fn reset(&mut self) {
        self.follower.reset();
        self.gain = 1.0;
        self.reduction_db = 0.0;
    }
}

/// ⛔⛔ **The pedalboard**: seven pedals in an order the producer chooses, run inside the
/// amp's own oversampler. `Copy`, so a fading-out engine can be fed an exact copy of it
/// without the real one being run twice.
#[derive(Clone, Copy, Debug)]
struct Pedalboard {
    order: [usize; PEDALS],
    on: [bool; PEDALS],
    compressor: Compressor,
    wah: Wah,
    octave: Octave,
    boost: Boost,
    drive: DrivePedal,
    fuzz: FuzzPedal,
    eq: GraphicEq,
}

impl Pedalboard {
    fn new(over_rate: f64) -> Self {
        Self {
            order: DEFAULT_ORDER,
            on: [false; PEDALS],
            compressor: Compressor::new(over_rate),
            wah: Wah::new(over_rate),
            octave: Octave::new(over_rate),
            boost: Boost::new(over_rate),
            drive: DrivePedal::new(over_rate),
            fuzz: FuzzPedal::new(over_rate),
            eq: GraphicEq::new(over_rate),
        }
    }

    /// `top` through every pedal switched on, in order. `key_gains` are the keyed
    /// compressor's gains a host sample at a time, from `position`, which moves on.
    fn run(&mut self, top: &mut [f64], key_gains: &[f64], position: &mut usize) {
        for pedal in self.order {
            if !self.on[pedal] {
                continue;
            }
            match pedal {
                PEDAL_COMPRESSOR => self.compressor.run(top, key_gains, *position),
                PEDAL_WAH => self.wah.run(top),
                PEDAL_OCTAVE => self.octave.run(top),
                PEDAL_BOOST => self.boost.run(top),
                PEDAL_DRIVE => self.drive.run(top),
                PEDAL_FUZZ => self.fuzz.run(top),
                _ => self.eq.run(top),
            }
        }
        *position += top.len() / OVERSAMPLING;
    }

    fn reset(&mut self) {
        self.compressor.reset();
        self.wah.reset();
        self.octave.reset();
        self.boost.reset();
        self.drive.reset();
        self.fuzz.reset();
        self.eq.reset();
    }

    fn flush(&mut self) {
        self.wah.flush();
        self.octave.flush();
        self.boost.flush();
        self.drive.flush();
        self.fuzz.flush();
        self.eq.flush();
    }
}

/// ⛔ **The input noise gate**: a peak follower, a threshold with 6 dB of hysteresis, and a
/// fast open and a slower close.
#[derive(Clone, Copy, Debug)]
struct InputGate {
    follower: Follower,
    open: bool,
    gain: f64,
    attack: f64,
    release: f64,
}

impl InputGate {
    fn new(rate: f64) -> Self {
        Self {
            follower: Follower::new(Detection::Peak, 0.0005, 0.05, rate),
            open: false,
            gain: 0.0,
            attack: 1.0 - crate::filter::time_coefficient(0.001, rate),
            release: 1.0 - crate::filter::time_coefficient(0.06, rate),
        }
    }

    fn run(&mut self, left: &mut [f64], right: &mut [f64], threshold_db: f64) {
        for (a, b) in left.iter_mut().zip(right.iter_mut()) {
            let level = self.follower.process(a.abs().max(b.abs()));
            let db = 20.0 * level.max(1e-9).log10();
            if self.open && db < threshold_db - 6.0 {
                self.open = false;
            } else if !self.open && db > threshold_db {
                self.open = true;
            }
            let target = if self.open { 1.0 } else { 0.0 };
            let step = if target > self.gain {
                self.attack
            } else {
                self.release
            };
            self.gain += step * (target - self.gain);
            if self.gain < 1e-9 {
                self.gain = 0.0;
            }
            *a *= self.gain;
            *b *= self.gain;
        }
    }

    fn reset(&mut self) {
        self.follower.reset();
        self.open = false;
        self.gain = 0.0;
    }
}

/// ⛔⛔ **The tuner** — Wavelyne's one YIN (`wavelyne_studio::yin`, never a second), on the
/// input low-passed, every half window.
struct Tuner {
    yin: Yin,
    ring: Vec<f32>,
    frame: Vec<f32>,
    at: usize,
    filled: usize,
    since: usize,
    filter: Svf,
    hz: f64,
    tone_phase: f64,
}

impl Tuner {
    fn new(rate: f64) -> Self {
        // ⚠ Long enough for a five-string bass's low B (31 Hz): 4096 at 48 kHz.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let window = ((rate / 48_000.0 * 4_096.0).ceil() as usize)
            .next_power_of_two()
            .max(1_024);
        #[allow(clippy::cast_possible_truncation)]
        let yin = Yin::with_range(rate as f32, window, 25.0, 1_400.0);
        Self {
            yin,
            ring: vec![0.0; window],
            frame: vec![0.0; window],
            at: 0,
            filled: 0,
            since: 0,
            filter: Svf::new(Band::low_pass(1_400.0, 0.7), rate),
            hz: 0.0,
            tone_phase: 0.0,
        }
    }

    /// One sample of the input. Every half window, the frame is read.
    fn feed(&mut self, x: f64) {
        let len = self.ring.len();
        #[allow(clippy::cast_possible_truncation)]
        let y = self.filter.process(x) as f32;
        self.ring[self.at] = y;
        self.at = (self.at + 1) % len;
        self.filled = (self.filled + 1).min(len);
        self.since += 1;
        if self.since >= len / 2 && self.filled == len {
            self.since = 0;
            let (newer, older) = self.ring.split_at(self.at);
            self.frame[..older.len()].copy_from_slice(older);
            self.frame[older.len()..].copy_from_slice(newer);
            self.hz = self
                .yin
                .detect(&self.frame)
                .map_or(0.0, |(hz, _)| f64::from(hz));
        }
    }

    /// ⛔ **What the tuner reads**: the pitch, the target note and the cents from it, for a
    /// reference `a4` and a `transpose`, against `tuning` (0 chromatic).
    fn reading(&self, a4: f64, transpose: f64, tuning: usize) -> Option<(f64, f64, f64)> {
        if self.hz <= 0.0 {
            return None;
        }
        let note = 69.0 + 12.0 * (self.hz / a4).log2() + transpose;
        let target = match tuning {
            0 => note.round(),
            n => TUNINGS[(n - 1).min(TUNINGS.len() - 1)]
                .iter()
                .map(|&string| f64::from(string))
                .min_by(|a, b| (a - note).abs().total_cmp(&(b - note).abs()))
                .unwrap_or(note.round()),
        };
        Some((self.hz, (note - target) * 100.0, target))
    }

    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.at = 0;
        self.filled = 0;
        self.since = 0;
        self.filter.reset();
        self.hz = 0.0;
        self.tone_phase = 0.0;
    }
}

/// ⛔ **The output limiter**: an instant peak follower and a release; the gain is the
/// ceiling over the peak, so nothing passes it.
#[derive(Clone, Copy, Debug)]
struct Limiter {
    envelope: f64,
    release: f64,
}

/// The limiter's ceiling (−0.2 dBFS).
const CEILING: f64 = 0.977;

impl Limiter {
    fn new(rate: f64) -> Self {
        Self {
            envelope: 0.0,
            release: crate::filter::time_coefficient(0.08, rate),
        }
    }

    fn run(&mut self, left: &mut [f64], right: &mut [f64]) {
        for (a, b) in left.iter_mut().zip(right.iter_mut()) {
            let peak = a.abs().max(b.abs());
            self.envelope = peak.max(self.envelope * self.release);
            if self.envelope > CEILING {
                let gain = CEILING / self.envelope;
                *a *= gain;
                *b *= gain;
            }
        }
    }
}

/// ⛔ **A device the suite hosts** (*never two of the same*): Wavelyne's own, built through
/// the registry, its controls found by id.
struct Hosted {
    device: Box<dyn StockDevice>,
    /// Its controls' indices, in the order [`Self::set`] is handed values.
    indices: [Option<usize>; 6],
}

impl Hosted {
    /// `type_id` at `rate` for blocks of `block`, with the controls `ids`.
    fn build(type_id: &str, ids: &[&str], rate: f64, block: usize) -> Option<Self> {
        let device = crate::registry::build(type_id, rate, block)?;
        let spec = device.spec();
        let mut indices = [None; 6];
        for (slot, id) in indices.iter_mut().zip(ids) {
            *slot = spec.index_of(id);
        }
        Some(Self { device, indices })
    }

    /// Its controls, in the order its ids were named.
    fn set(&mut self, values: &[f64]) {
        for (index, value) in self.indices.iter().zip(values) {
            if let Some(index) = index {
                self.device.set_param(*index, *value);
            }
        }
    }

    fn run(&mut self, left: &mut [f64], right: &mut [f64], context: Context<'_>) {
        let mut block = Block {
            lanes: [left, right],
            notes: &[],
            context,
        };
        self.device.process(&mut block);
    }
}

/// ⛔ **The chorus's wet against what goes into it**: its voices are the input moved in time, a
/// little louder together — +0.73 dB, the mean over Rate × Depth (each within 0.75 dB of it).
/// ⚠ This and the three below are measured on a played part through the amp by
/// `print_each_hosted_effects_wet_level`; re-measure if the hosted device changes.
const CHORUS_LEVEL: f64 = 1.088;

/// ⛔ **The doubler's voices against the part**: −3.0 dB at every Width.
const DOUBLER_VOICES_LEVEL: f64 = 0.7055;

/// ⛔ **The delay's wet**: its echo train, a geometric series in what each pass keeps — the
/// first echo at −0.19 dB, and each pass keeping `0.9885·g²` of the energy at Feedback `g` (the
/// repeats darken a little as they go). Within 0.05 dB of the settled train from 0 to 95 %.
fn delay_level(feedback: f64) -> f64 {
    let kept = 0.9885 * feedback.clamp(0.0, 0.95).powi(2);
    (0.9583 / (1.0 - kept)).sqrt()
}

/// ⛔ **The spring's wet**: a reverb's energy grows with how long it rings — `0.0424 +
/// 0.0398·decay` of the input's, within 0.3 dB from 0.3 to 6 s.
fn spring_level(decay: f64) -> f64 {
    0.0398f64.mul_add(decay.clamp(0.3, 6.0), 0.0424).sqrt()
}

/// ⛔⛔ **THE HOSTED EFFECTS' MIX LAW** (amp-fixes; the owner's rule that a control does what it
/// says — a Mix is how much of the effect, never how loud).
///
/// ▶ Each Mix was the hosted device's own straight crossfade, `(1 − m)·dry + m·wet`: two
/// unrelated halves at 50 % lose 3 dB, and a wet quieter than its input loses more (the amp
/// libraries measured a 45 % spring −5 dB, a 35 % echo −3 dB, a 45 % chorus −3 dB — TASK-653
/// §5.4 — and lifted 128 presets' Masters to make up for it).
///
/// ⛔ **Now: the same crossfade, given back the level it cost.** The effect runs at 100 % (its
/// pure wet); its level against its input is known (`level`, measured for each — see
/// [`CHORUS_LEVEL`] and the rest); and the crossfade is scaled by `1 / √((1 − m)² + (m·level)²)`,
/// so the sum's power is the dry's for a wet that is not the dry in phase (a chorus's, an echo's
/// or a spring's is not, over a played part). ⚠ **The balance is the device's own**: at any Mix
/// the effect sits against the dry exactly as the hosted device sets it, so a preset keeps the
/// sound it was made with and only stops losing level. (An equal-power fade alone still loses
/// 2.6 dB on a spring at 50 %; one with the wet brought to the dry's level first would put a
/// 25 % spring 13 dB further forward than it was.) At 0 % it is the dry exactly.
fn compensated(mix: f64, level: f64) -> (f64, f64) {
    let mix = mix.clamp(0.0, 1.0);
    let dry = 1.0 - mix;
    let back = 1.0 / dry.hypot(mix * level).max(f64::MIN_POSITIVE);
    (back * dry, back * mix)
}

/// ⛔ **The doubler's law, the same idea**: its Mix ADDS its voices to the part (Wavelyne
/// Doubler's own `dry + mix · voices`, kept — at 100 % the part is still there, doubled), and the
/// sum is given back the part's level. The hosted doubler runs at 100 %, so what comes out of it
/// is the part and every voice: `c·(x + m·v) = c·(1 − m)·x + c·m·(x + v)`, `c` the level back.
fn added(mix: f64, voices: f64) -> (f64, f64) {
    let mix = mix.clamp(0.0, 1.0);
    let heard = mix * voices;
    let back = 1.0 / heard.mul_add(heard, 1.0).sqrt();
    (back * (1.0 - mix), back * mix)
}

/// ⛔ **A hosted effect's blend** ([`compensated`]): the dry's gain and the effect's, each gliding
/// per sample, so an automated Mix never steps and the output never depends on how the host
/// splits it.
#[derive(Clone, Copy, Debug)]
struct Blend {
    dry: Smoothed,
    wet: Smoothed,
}

impl Blend {
    fn new() -> Self {
        Self {
            dry: Smoothed::glide(1.0),
            wet: Smoothed::glide(0.0),
        }
    }

    fn prepare(&mut self, sample_rate: f64) {
        self.dry.prepare(sample_rate);
        self.wet.prepare(sample_rate);
    }

    fn set(&mut self, (dry, wet): (f64, f64)) {
        self.dry.set(dry);
        self.wet.set(wet);
    }

    fn jump(&mut self, (dry, wet): (f64, f64)) {
        self.dry.jump(dry);
        self.wet.jump(wet);
    }
}

/// `Wavelyne Guitar Amp` — the amp suite: Freally Handscore's amp and the twenty-five heads,
/// a pedalboard, a tuner, a gate, the cabinets, and Wavelyne's own chorus, doubler, delay
/// and spring hosted after them.
///
/// ⛔ **At its defaults it is still a thin host, never a second opinion.** Every sample of
/// tone comes from `wavelyne_amp::Amp`, the amp the Overdriven and Distortion guitars played
/// through in Handscore; every new part is off or neutral, and at 0 dB in and out it is that
/// amp bit for bit (`the_guitar_amp_is_handscores_amp_and_adds_nothing_at_unity`).
///
/// ⚠ **Mono into the amp, like the amp it is.** It sums the two sides (or takes one, by
/// Input Channel) and answers on both; the chorus, the doubler, the delay and the reverb
/// after the cabinet are stereo.
///
/// ## ⛔ Beside `Wavelyne Amp Head` and `Wavelyne Cabinet`, not instead of them
///
/// Handscore's two voicings are measured against the head and cabinet in
/// `tests/the_amps_measured.rs` (TASK-370's rule: *measure, keep the better, he listens*). The
/// heads the suite offers ARE `Wavelyne Amp Head`'s twenty-five (`wavelyne_amp::Head`, one
/// engine), and its cabinet IS `Wavelyne Cabinet`, hosted.
pub(crate) struct GuitarAmp {
    /// Its controls.
    params: Params,
    /// ⛔ **Both voicings, `[Crunch, High Gain]`, built in `prepare`.**
    amps: Vec<Amp>,
    /// ⛔ TASK-648: two head engines, so one head can fade into another.
    heads: Vec<Head>,
    /// The engine heard.
    current: Engine,
    /// The engine fading out after a Model change, while one is.
    leaving: Option<Engine>,
    /// Samples of that fade still to go.
    fade_left: usize,
    /// A whole fade, in samples at the prepared rate.
    fade_len: usize,
    /// The leaving engine's piece of the block, both sides — sized in `prepare`.
    scratch: [Vec<f64>; CHANNELS],
    /// The input kept for the dry side of Mix.
    dry_copy: [Vec<f64>; CHANNELS],
    /// The dry side, delayed to the amp's latency.
    dry: [DryPath; CHANNELS],
    /// The keyed compressor's gains, a host sample at a time.
    key_gains: Vec<f64>,
    /// The key's follower.
    key_follower: Follower,
    /// The pedalboard.
    board: Pedalboard,
    /// The noise gate.
    gate: InputGate,
    /// The tuner.
    tuner: Tuner,
    /// The limiter.
    limiter: Limiter,
    /// The tremolo's phase, for Handscore's voicings.
    tremolo_phase: f64,
    /// The hosted cabinet, chorus, doubler, delay and spring.
    cabinet: Option<Hosted>,
    chorus: Option<Hosted>,
    doubler: Option<Hosted>,
    delay: Option<Hosted>,
    reverb: Option<Hosted>,
    /// ⛔ The chorus's, the doubler's, the delay's and the spring's blends ([`compensated`]).
    blends: [Blend; 4],
    /// What went into the hosted effect running now — its dry, for its blend.
    fx_dry: [Vec<f64>; CHANNELS],
    /// Input trim, smoothed.
    input: Smoothed,
    /// Output trim, smoothed.
    output: Smoothed,
    /// Its live readings.
    readings: [f32; READINGS],
    /// The rate it was prepared at — what its card's curve is read at.
    sample_rate: f64,
}

impl GuitarAmp {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            amps: Vec::new(),
            heads: Vec::new(),
            current: Engine::Voicing(0),
            leaving: None,
            fade_left: 0,
            fade_len: 1,
            scratch: [Vec::new(), Vec::new()],
            dry_copy: [Vec::new(), Vec::new()],
            dry: [DryPath::default(), DryPath::default()],
            key_gains: Vec::new(),
            key_follower: Follower::new(Detection::Peak, 0.003, 0.15, 48_000.0),
            board: Pedalboard::new(48_000.0 * 8.0),
            gate: InputGate::new(48_000.0),
            tuner: Tuner::new(48_000.0),
            limiter: Limiter::new(48_000.0),
            tremolo_phase: 0.0,
            cabinet: None,
            chorus: None,
            doubler: None,
            delay: None,
            reverb: None,
            blends: [Blend::new(); 4],
            fx_dry: [Vec::new(), Vec::new()],
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            readings: [0.0; READINGS],
            sample_rate: 48_000.0,
        }
    }

    /// The head model the Model control asks for, or `None` for Handscore's voicings.
    fn wanted_head(&self) -> Option<usize> {
        match self.params.index_at(guitar::MODEL) {
            0 | 1 => None,
            n => Some((n - 2).min(HEAD_MODELS - 1)),
        }
    }

    /// The engine the Model control asks for (a head in the slot it would use).
    fn wanted(&self) -> Engine {
        match self.wanted_head() {
            None => Engine::Voicing(self.params.index_at(guitar::MODEL).min(1)),
            Some(model) => {
                let holds = |engine: Option<Engine>| match engine {
                    Some(Engine::Head(slot)) => self
                        .heads
                        .get(slot)
                        .is_some_and(|head| head.model() == model),
                    _ => false,
                };
                if holds(Some(self.current)) {
                    return self.current;
                }
                if holds(self.leaving) {
                    if let Some(engine) = self.leaving {
                        return engine;
                    }
                }
                let busy = match (self.current, self.leaving) {
                    (Engine::Head(slot), _) | (_, Some(Engine::Head(slot))) => Some(slot),
                    _ => None,
                };
                Engine::Head(busy.map_or(0, |slot| 1 - slot))
            }
        }
    }

    /// ⚠ **Straight onto the engine asked for, no fade** — a recall: nothing was heard
    /// before it to fade from.
    fn land(&mut self) {
        let wanted = self.wanted();
        if let (Engine::Head(slot), Some(model)) = (wanted, self.wanted_head()) {
            if let Some(head) = self.heads.get_mut(slot) {
                head.set_model(model);
            }
        }
        self.current = wanted;
        self.leaving = None;
        self.fade_left = 0;
    }

    /// ⛔ **Follow the Model control**, at the top of a block: a change starts
    /// a crossfade from the engine that was heard. The one coming in starts
    /// from rest — it was last heard somewhere else in the song.
    ///
    /// ⚠ **A change back while a fade is running turns that fade round**
    /// rather than resetting anything: the engine on its way out is still
    /// warm, and starting it from silence would be the click the fade is for.
    fn follow_model(&mut self) {
        let wanted = self.wanted();
        if wanted == self.current {
            return;
        }
        // ⚠ A head slot turns round only if it still holds the model asked for: a third
        // model asked for mid-fade takes the leaving slot over instead.
        let holds_wanted = match wanted {
            Engine::Head(slot) => self
                .heads
                .get(slot)
                .is_some_and(|head| Some(head.model()) == self.wanted_head()),
            Engine::Voicing(_) => true,
        };
        if self.leaving == Some(wanted) && holds_wanted {
            self.fade_left = self.fade_len - self.fade_left;
        } else {
            self.fade_left = self.fade_len;
            match wanted {
                Engine::Voicing(v) => {
                    if let Some(amp) = self.amps.get_mut(v) {
                        amp.reset();
                    }
                }
                Engine::Head(slot) => {
                    let model = self.wanted_head();
                    if let (Some(head), Some(model)) = (self.heads.get_mut(slot), model) {
                        head.set_model(model);
                    }
                }
            }
        }
        self.leaving = Some(self.current);
        self.current = wanted;
    }

    /// ⛔ **The knobs on Handscore's voicings**: offsets from each voicing's own design,
    /// every one nothing at its default.
    fn amp_tone(&self) -> AmpTone {
        let p = &self.params;
        AmpTone {
            gain_db: (p.get(guitar::GAIN) - 0.5) * 24.0,
            bass_db: (p.get(guitar::BASS) - 0.5) * 12.0,
            mid_db: (p.get(guitar::MID) - 0.5) * 12.0,
            treble_db: (p.get(guitar::TREBLE) - 0.5) * 12.0,
            presence_db: (p.get(guitar::PRESENCE) - 0.5) * 12.0,
            power_drive: 2f64.powf((p.get(guitar::MASTER) - 0.5) * 2.0),
            sag: p.get(guitar::SAG) * 2.0,
        }
    }

    /// ⛔ **The knobs on a head**: the same knobs, as the head takes them.
    fn head_controls(&self) -> HeadControls {
        let p = &self.params;
        HeadControls {
            gain: p.get(guitar::GAIN),
            bright: p.get(guitar::BRIGHT),
            bass: p.get(guitar::BASS),
            mid: p.get(guitar::MID),
            treble: p.get(guitar::TREBLE),
            master: p.get(guitar::MASTER),
            power: PowerControls {
                presence: p.get(guitar::PRESENCE),
                sag: p.get(guitar::SAG),
                bias: p.get(guitar::BIAS),
                triode: false,
                class_a: false,
                voltage: p.get(guitar::VOLTAGE) / 100.0,
                rectifier: match p.index_at(guitar::RECTIFIER) {
                    0 => Rectifier::AsDesigned,
                    1 => Rectifier::Tube,
                    _ => Rectifier::Diode,
                },
                supply: p.get(guitar::SUPPLY),
                mains_hz: if p.index_at(guitar::MAINS) == 0 {
                    50.0
                } else {
                    60.0
                },
                ripple: p.get(guitar::RIPPLE) / 100.0,
                tremolo_depth: p.get(guitar::TREMOLO_DEPTH) / 100.0,
                tremolo_hz: p.get(guitar::TREMOLO_RATE),
            },
        }
    }

    /// ⛔ **The cabinet heard**: `None` for none or Handscore's built-in 4×12, else Wavelyne
    /// Cabinet's design index (its Cabinet selector's choice).
    fn cabinet_design(&self) -> Option<usize> {
        match self.params.index_at(guitar::CABINET) {
            0 => self
                .wanted_head()
                .map(|model| wavelyne_amp::head_model_cabinet(model) + 1),
            1 => None,
            n => Some(n - 1),
        }
    }

    /// Every pedal's switch and knobs, as the controls stand.
    fn set_board(&mut self) {
        let p = &self.params;
        let sidechain = p.index_at(guitar::SIDECHAIN);
        let board = &mut self.board;
        board.on = [
            p.on(guitar::COMPRESSOR),
            p.index_at(guitar::WAH) > 0,
            p.index_at(guitar::OCTAVE) > 0,
            p.index_at(guitar::BOOST) > 0,
            p.on(guitar::DRIVE_PEDAL),
            p.on(guitar::FUZZ_PEDAL),
            p.on(guitar::EQ_PEDAL),
        ];
        board.compressor.set(
            p.get(guitar::COMPRESSION) / 100.0,
            p.get(guitar::COMPRESSOR_LEVEL),
            sidechain == 1 || sidechain == 3,
        );
        let wah_mode = match (p.index_at(guitar::WAH), sidechain) {
            (2, 2 | 3) => WahMode::Key,
            (2, _) => WahMode::Auto,
            _ => WahMode::Pedal,
        };
        board.wah.set(
            wah_mode,
            p.get(guitar::WAH_PEDAL) / 100.0,
            p.get(guitar::WAH_SENSITIVITY) / 100.0,
        );
        let octave = p.get(guitar::OCTAVE_MIX) / 100.0;
        let (down, up) = match p.index_at(guitar::OCTAVE) {
            1 => (octave, 0.0),
            2 => (0.0, octave),
            _ => (octave, octave),
        };
        board.octave.set(down, up);
        board.boost.set(
            p.index_at(guitar::BOOST).saturating_sub(1),
            p.get(guitar::BOOST_LEVEL),
        );
        board.drive.set(
            p.index_at(guitar::DRIVE_TYPE),
            p.get(guitar::DRIVE) / 100.0,
            p.get(guitar::DRIVE_TONE) / 100.0,
            p.get(guitar::DRIVE_LEVEL),
        );
        board.fuzz.set(
            p.index_at(guitar::FUZZ_TYPE),
            p.get(guitar::FUZZ) / 100.0,
            p.get(guitar::FUZZ_TONE) / 100.0,
            p.get(guitar::FUZZ_LEVEL),
        );
        let mut gains = [0.0; 7];
        for (band, gain) in gains.iter_mut().enumerate() {
            *gain = p.get(guitar::EQ_FIRST + band);
        }
        board.eq.set(gains);
    }

    /// Every hosted device's controls, as the suite's stand.
    fn set_hosted(&mut self) {
        #[allow(clippy::cast_precision_loss)]
        let design = self.cabinet_design().unwrap_or(0) as f64;
        let p = &self.params;
        if let Some(cabinet) = &mut self.cabinet {
            cabinet.set(&[
                design,
                p.get(guitar::MIC_TYPE),
                p.get(guitar::MIC_POSITION),
                p.get(guitar::MIC_DISTANCE),
                p.get(guitar::ROOM_BLEND),
            ]);
        }
        // ⛔ Each effect at 100 %: its own Mix is the suite's blend now ([`compensated`]).
        if let Some(chorus) = &mut self.chorus {
            chorus.set(&[
                p.get(guitar::CHORUS_RATE),
                p.get(guitar::CHORUS_DEPTH),
                100.0,
            ]);
        }
        if let Some(doubler) = &mut self.doubler {
            doubler.set(&[p.get(guitar::DOUBLER_WIDTH), 100.0]);
        }
        if let Some(delay) = &mut self.delay {
            delay.set(&[
                p.get(guitar::DELAY_TIME),
                p.get(guitar::DELAY_FEEDBACK),
                100.0,
                0.0,
            ]);
        }
        if let Some(reverb) = &mut self.reverb {
            reverb.set(&[p.get(guitar::REVERB_DECAY), 100.0]);
        }
        let targets = self.blend_targets();
        for (blend, target) in self.blends.iter_mut().zip(targets) {
            blend.set(target);
        }
    }

    /// ⛔ **Each hosted effect's (dry, wet) gains** as its Mix and its own settings stand — the
    /// chorus, the doubler, the delay, the spring.
    fn blend_targets(&self) -> [(f64, f64); 4] {
        let p = &self.params;
        [
            compensated(p.get(guitar::CHORUS_MIX) / 100.0, CHORUS_LEVEL),
            added(p.get(guitar::DOUBLER_MIX) / 100.0, DOUBLER_VOICES_LEVEL),
            compensated(
                p.get(guitar::DELAY_MIX) / 100.0,
                delay_level(p.get(guitar::DELAY_FEEDBACK) / 100.0),
            ),
            compensated(
                p.get(guitar::REVERB_MIX) / 100.0,
                spring_level(p.get(guitar::REVERB_DECAY)),
            ),
        ]
    }

    /// ⛔ **One engine over `left` and `right`**, the pedalboard inside its oversampler. ⚠ A
    /// `ghost` run is fed a copy of the board, so the board itself runs once a block.
    fn render(&mut self, engine: Engine, left: &mut [f64], right: &mut [f64], ghost: bool) {
        let Self {
            amps,
            heads,
            board,
            key_gains,
            ..
        } = self;
        let mut copy = *board;
        let pedals: &mut Pedalboard = if ghost { &mut copy } else { board };
        let gains: &[f64] = key_gains;
        let mut position = 0;
        let mut hook = |top: &mut [f64]| pedals.run(top, gains, &mut position);
        match engine {
            Engine::Voicing(v) => {
                if let Some(amp) = amps.get_mut(v) {
                    amp.process_f64_with(left, right, &mut hook);
                }
            }
            Engine::Head(slot) => {
                if let Some(head) = heads.get_mut(slot) {
                    for (a, b) in left.iter_mut().zip(right.iter()) {
                        *a = 0.5 * (*a + *b);
                    }
                    head.process_with(left, &mut hook);
                    let makeup = level::from_db(HEAD_MAKEUP_DB);
                    for (a, b) in left.iter_mut().zip(right.iter_mut()) {
                        *a *= makeup;
                        *b = *a;
                    }
                }
            }
        }
    }

    /// ⛔⛔ **One block**, with the side-chain's `key` when one is routed.
    #[allow(clippy::too_many_lines)]
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        if self.amps.len() < 2 || self.heads.len() < 2 {
            return;
        }
        self.follow_model();
        self.input
            .set(level::from_db(self.params.get(guitar::INPUT)));
        self.output
            .set(level::from_db(self.params.get(guitar::OUTPUT)));
        let tone = self.amp_tone();
        let head_controls = self.head_controls();
        let built_in = self.params.index_at(guitar::CABINET) == 0 && self.wanted_head().is_none();
        for amp in &mut self.amps {
            amp.set_tone(&tone);
            amp.set_cabinet(built_in);
        }
        for head in &mut self.heads {
            head.set_controls(&head_controls);
        }
        self.set_board();
        self.set_hosted();
        let p = &self.params;
        let channel = p.index_at(guitar::INPUT_CHANNEL);
        let gate_on = p.on(guitar::NOISE_GATE);
        let gate_threshold = p.get(guitar::GATE_THRESHOLD);
        let tuner = p.index_at(guitar::TUNER);
        let tone_on = tuner > 0 && p.on(guitar::REFERENCE_TONE);
        let a4 = p.get(guitar::REFERENCE_PITCH);
        let sidechain = p.index_at(guitar::SIDECHAIN);
        let keyed_compressor = (sidechain == 1 || sidechain == 3) && p.on(guitar::COMPRESSOR);
        let tremolo = p.get(guitar::TREMOLO_DEPTH) / 100.0;
        let tremolo_step = p.get(guitar::TREMOLO_RATE) / self.sample_rate;
        let hosted_cabinet = self.cabinet_design().is_some();
        let chorus_on = p.on(guitar::CHORUS_PEDAL);
        let doubler_on = p.on(guitar::DOUBLER);
        let delay_on = p.on(guitar::DELAY_PEDAL);
        let reverb_on = p.on(guitar::REVERB_PEDAL);
        let limiter_on = p.on(guitar::LIMITER);
        let mix = p.get(guitar::MIX) / 100.0;
        let context = block.context;

        // ⚠ The wah's key: the side-chain's level this block.
        if let Some(key) = key {
            let peak = key[0]
                .iter()
                .chain(key[1])
                .fold(0.0_f64, |most, v| most.max(v.abs()));
            self.board.wah.set_key(peak);
        }

        let frames = block.frames();
        let room = self.scratch[0].len().max(1);
        let [left, right] = &mut block.lanes;
        let mut input_peak = 0.0_f64;
        let mut output_peak = 0.0_f64;
        let mut start = 0;
        // ⚠ In pieces no longer than the scratch, so a fade survives a block
        // longer than the one prepared for. The amp is the same bits however it
        // is split, and every glide here moves per sample.
        while start < frames {
            let end = (start + room).min(frames);
            let n = end - start;
            let (l, r) = (&mut left[start..end], &mut right[start..end]);
            if mix < 1.0 {
                self.dry_copy[0][..n].copy_from_slice(l);
                self.dry_copy[1][..n].copy_from_slice(r);
            }
            // The input: one side, or both.
            match channel {
                1 => r.copy_from_slice(l),
                2 => l.copy_from_slice(r),
                _ => {}
            }
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let trim = self.input.advance();
                *a *= trim;
                *b *= trim;
                input_peak = input_peak.max(a.abs()).max(b.abs());
            }
            if tuner > 0 {
                for (a, b) in l.iter().zip(r.iter()) {
                    self.tuner.feed(0.5 * (a + b));
                }
            }
            if gate_on {
                self.gate.run(l, r, gate_threshold);
            }
            // ⛔ The keyed compressor's gains, from the side-chain, a host sample at a time.
            if keyed_compressor {
                let compressor = self.board.compressor;
                for (i, gain) in self.key_gains[..n].iter_mut().enumerate() {
                    let level = key.map_or(0.0, |key| {
                        let at = start + i;
                        key[0]
                            .get(at)
                            .copied()
                            .unwrap_or(0.0)
                            .abs()
                            .max(key[1].get(at).copied().unwrap_or(0.0).abs())
                    });
                    let db = 20.0 * self.key_follower.process(level).max(1e-9).log10();
                    let reduction =
                        gain_reduction_db(db, compressor.threshold_db, compressor.ratio, 6.0);
                    self.board.compressor.reduction_db = reduction;
                    *gain = level::from_db(reduction);
                }
            }
            // The engines: the one leaving into the scratch, the one heard in place.
            if let Some(leaving) = self.leaving {
                let mut scratch = core::mem::take(&mut self.scratch);
                scratch[0][..n].copy_from_slice(l);
                scratch[1][..n].copy_from_slice(r);
                {
                    let [sl, sr] = &mut scratch;
                    self.render(leaving, &mut sl[..n], &mut sr[..n], true);
                }
                self.render(self.current, l, r, false);
                #[allow(clippy::cast_precision_loss)]
                let whole = self.fade_len as f64;
                for ((a, b), (from_l, from_r)) in l
                    .iter_mut()
                    .zip(r.iter_mut())
                    .zip(scratch[0][..n].iter().zip(&scratch[1][..n]))
                {
                    if self.fade_left == 0 {
                        break;
                    }
                    // ⛔ The leaving engine's share, from all of it on the
                    // first sample after the change down to nothing.
                    #[allow(clippy::cast_precision_loss)]
                    let share = self.fade_left as f64 / whole;
                    *a = share * (from_l - *a) + *a;
                    *b = share * (from_r - *b) + *b;
                    self.fade_left -= 1;
                }
                if self.fade_left == 0 {
                    self.leaving = None;
                }
                self.scratch = scratch;
            } else {
                self.render(self.current, l, r, false);
            }
            // ⚠ Handscore's voicings have no tremolo of their own: theirs is the level
            // swung after the amp. A head's is inside its power section.
            if tremolo > 0.0 && matches!(self.current, Engine::Voicing(_)) {
                for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                    let swing = 0.5 - 0.5 * (core::f64::consts::TAU * self.tremolo_phase).cos();
                    self.tremolo_phase = (self.tremolo_phase + tremolo_step).fract();
                    let gain = 1.0 - tremolo * swing;
                    *a *= gain;
                    *b *= gain;
                }
            }
            // ⛔ After the amp: the cabinet, then the effects a guitarist puts after it.
            if hosted_cabinet {
                if let Some(cabinet) = &mut self.cabinet {
                    cabinet.run(l, r, context);
                }
            }
            // ⛔⛔ Each effect at 100 %, blended with what went into it by its Mix
            // ([`compensated`]).
            let fx_dry = &mut self.fx_dry;
            for ((on, hosted), blend) in [
                (chorus_on, &mut self.chorus),
                (doubler_on, &mut self.doubler),
                (delay_on, &mut self.delay),
                (reverb_on, &mut self.reverb),
            ]
            .into_iter()
            .zip(self.blends.iter_mut())
            {
                let (true, Some(device)) = (on, hosted) else {
                    continue;
                };
                fx_dry[0][..n].copy_from_slice(l);
                fx_dry[1][..n].copy_from_slice(r);
                device.run(l, r, context);
                for ((a, b), (x, y)) in l
                    .iter_mut()
                    .zip(r.iter_mut())
                    .zip(fx_dry[0][..n].iter().zip(&fx_dry[1][..n]))
                {
                    let dry = blend.dry.advance();
                    let wet = blend.wet.advance();
                    *a = wet.mul_add(*a, dry * x);
                    *b = wet.mul_add(*b, dry * y);
                }
            }
            if mix < 1.0 {
                for (side, lane) in [&mut *l, &mut *r].into_iter().enumerate() {
                    for (sample, dry) in lane.iter_mut().zip(&self.dry_copy[side][..n]) {
                        let delayed = self.dry[side].tick(*dry);
                        *sample = mix * (*sample - delayed) + delayed;
                    }
                }
            }
            // ⛔ Output, then the limiter, over the WHOLE output — the dry side of Mix too
            // (amp-fixes: Output moved only the amp's side while Mix was under 100 %, and the
            // limiter held only that side to its ceiling).
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let trim = self.output.advance();
                *a *= trim;
                *b *= trim;
            }
            if limiter_on {
                self.limiter.run(l, r);
            }
            if tuner == 2 {
                l.fill(0.0);
                r.fill(0.0);
            }
            if tone_on {
                let step = 0.5 * a4 / self.sample_rate;
                for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                    let tone = 0.1 * (core::f64::consts::TAU * self.tuner.tone_phase).sin();
                    self.tuner.tone_phase = (self.tuner.tone_phase + step).fract();
                    *a += tone;
                    *b += tone;
                }
            }
            for (a, b) in l.iter().zip(r.iter()) {
                output_peak = output_peak.max(a.abs()).max(b.abs());
            }
            start = end;
        }
        self.read(input_peak, output_peak, gate_on);
    }

    /// The face's numbers, after a block.
    fn read(&mut self, input_peak: f64, output_peak: f64, gate_on: bool) {
        let p = &self.params;
        let mut out = [0.0_f32; READINGS];
        if p.index_at(guitar::TUNER) > 0 {
            if let Some((hz, cents, note)) = self.tuner.reading(
                p.get(guitar::REFERENCE_PITCH),
                p.get(guitar::TUNER_TRANSPOSE),
                p.index_at(guitar::TUNING),
            ) {
                #[allow(clippy::cast_possible_truncation)]
                {
                    out[reading::TUNER_HZ] = hz as f32;
                    out[reading::TUNER_CENTS] = cents as f32;
                    out[reading::TUNER_NOTE] = note as f32;
                }
            } else {
                out[reading::TUNER_NOTE] = -1.0;
            }
        } else {
            out[reading::TUNER_NOTE] = -1.0;
        }
        out[reading::GATE_OPEN] = if !gate_on || self.gate.open { 1.0 } else { 0.0 };
        #[allow(clippy::cast_possible_truncation)]
        {
            out[reading::COMPRESSOR_DB] = self.board.compressor.reduction_db as f32;
            out[reading::WAH_POSITION] = self.board.wah.position() as f32;
            out[reading::INPUT_DB] = (20.0 * input_peak.max(1e-9).log10()) as f32;
            out[reading::OUTPUT_DB] = (20.0 * output_peak.max(1e-9).log10()) as f32;
        }
        self.readings = out;
    }
}

impl StockDevice for GuitarAmp {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let block = max_block.max(1);
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.amps = vec![
            Amp::new(Voice::Crunch, rate, block),
            Amp::new(Voice::HighGain, rate, block),
        ];
        let model = self.wanted_head().unwrap_or(0);
        self.heads = vec![
            Head::new(model, sample_rate, block),
            Head::new(model, sample_rate, block),
        ];
        self.scratch = [vec![0.0; block], vec![0.0; block]];
        self.dry_copy = [vec![0.0; block], vec![0.0; block]];
        self.fx_dry = [vec![0.0; block], vec![0.0; block]];
        for blend in &mut self.blends {
            blend.prepare(sample_rate);
        }
        let latency = wavelyne_amp::LATENCY as usize;
        self.dry = [DryPath::delayed(latency), DryPath::delayed(latency)];
        self.key_gains = vec![1.0; block];
        #[allow(clippy::cast_precision_loss)]
        let over_rate = sample_rate * OVERSAMPLING as f64;
        self.key_follower = Follower::new(Detection::Peak, 0.003, 0.15, sample_rate);
        self.board = Pedalboard {
            order: self.board.order,
            ..Pedalboard::new(over_rate)
        };
        self.gate = InputGate::new(sample_rate);
        self.tuner = Tuner::new(sample_rate);
        self.limiter = Limiter::new(sample_rate);
        // ⛔ Wavelyne's own devices, hosted — never a second of any of them.
        self.cabinet = Hosted::build(
            "cabinet",
            &[
                "cabinet",
                "mic_type",
                "mic_position",
                "mic_distance",
                "room_blend",
            ],
            sample_rate,
            block,
        );
        self.chorus = Hosted::build("chorus", &["rate", "depth", "mix"], sample_rate, block);
        self.doubler = Hosted::build("doubler", &["spread", "mix"], sample_rate, block);
        self.delay = Hosted::build(
            "delay",
            &["time", "feedback", "mix", "sync"],
            sample_rate,
            block,
        );
        self.reverb = Hosted::build("spring", &["decay", "mix"], sample_rate, block);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODEL_FADE_S * sample_rate).round().max(1.0) as usize;
        self.fade_len = fade;
        self.input.prepare(sample_rate);
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        // ⛔ CRD16: a recalled Model is where the amp starts, not a fade to it.
        self.land();
        self.input
            .jump(level::from_db(self.params.get(guitar::INPUT)));
        self.output
            .jump(level::from_db(self.params.get(guitar::OUTPUT)));
        self.set_hosted();
        let targets = self.blend_targets();
        for (blend, target) in self.blends.iter_mut().zip(targets) {
            blend.jump(target);
        }
        for hosted in [
            &mut self.cabinet,
            &mut self.chorus,
            &mut self.doubler,
            &mut self.delay,
            &mut self.reverb,
        ]
        .into_iter()
        .flatten()
        {
            hosted.device.settle();
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ The oversampler's round trip, the same for both voicings and every head —
        // one oversampler design, so a Model change never moves the track. The pedals run
        // inside it and add none; the cabinet's filters after it are phase, not latency, as
        // `Wavelyne Amp Head`'s transformer is; the hosted effects declare none.
        wavelyne_amp::LATENCY
    }

    fn reset(&mut self) {
        for amp in &mut self.amps {
            amp.reset();
        }
        for head in &mut self.heads {
            head.reset();
        }
        self.board.reset();
        self.board.flush();
        self.gate.reset();
        self.tuner.reset();
        self.limiter.envelope = 0.0;
        self.key_follower.reset();
        self.tremolo_phase = 0.0;
        for path in &mut self.dry {
            path.reset();
        }
        for hosted in [
            &mut self.cabinet,
            &mut self.chorus,
            &mut self.doubler,
            &mut self.delay,
            &mut self.reverb,
        ]
        .into_iter()
        .flatten()
        {
            hosted.device.reset();
        }
        // ⚠ A reset is a recall, so no fade is owed to anybody. (The scratch
        // needs no emptying: a fade copies into it before reading it.)
        self.land();
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    fn reduction_db(&self) -> Option<f64> {
        self.params
            .on(guitar::COMPRESSOR)
            .then_some(self.board.compressor.reduction_db)
    }

    /// ⛔ **The pedals' order**: `PEDALS1` then one byte a pedal, each once.
    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some(order) = state.strip_prefix(STATE_TAG) else {
            return false;
        };
        if order.len() != PEDALS {
            return false;
        }
        let mut seen = [false; PEDALS];
        let mut next = [0; PEDALS];
        for (slot, byte) in next.iter_mut().zip(order) {
            let pedal = usize::from(*byte);
            if pedal >= PEDALS || seen[pedal] {
                return false;
            }
            seen[pedal] = true;
            *slot = pedal;
        }
        self.board.order = next;
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        (self.board.order != DEFAULT_ORDER).then_some("pedalOrder")
    }

    fn idle(&self, index: usize) -> Option<Idle> {
        idle_at(&self.params, index)
    }

    /// ⛔⛔ **ITS CARD IS THE AMP'S TONE** — TASK-387 (its review's R2-4):
    /// every filter the engine the Model control asks for runs, the cabinet heard after it
    /// and the EQ pedal when it is on, at the prepared rate.
    ///
    /// ⚠ The gain staging is not in the curve — see `wavelyne_amp::response_db_at` — and
    /// `every_curve_a_device_draws_is_the_curve_it_applies` holds the shape to the device
    /// heard.
    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        #[allow(clippy::cast_possible_truncation)]
        let rate = self.sample_rate as f32;
        let mut total = match self.wanted_head() {
            None => {
                let voice = if self.params.index_at(guitar::MODEL) == 0 {
                    Voice::Crunch
                } else {
                    Voice::HighGain
                };
                let built_in = self.params.index_at(guitar::CABINET) == 0;
                wavelyne_amp::tuned_response_db_at(
                    voice,
                    &self.amp_tone(),
                    built_in,
                    rate,
                    freq_hz,
                )
            }
            Some(model) => wavelyne_amp::head_response_db_at(
                model,
                &self.head_controls(),
                self.sample_rate,
                freq_hz,
            ),
        };
        if self.cabinet_design().is_some() {
            if let Some(cabinet) = &self.cabinet {
                total += cabinet.device.curve_db_at(freq_hz).unwrap_or(0.0);
            }
        }
        if self.params.on(guitar::EQ_PEDAL) {
            total += self.board.eq.response_db(freq_hz);
        }
        Some(total + self.params.get(guitar::OUTPUT))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::amp::test_util::device;
    use crate::testing::GATE_RATE;

    // ── Wavelyne Guitar Amp — TASK-379 ───────────────────────────────────────────────

    /// The Wavelyne Guitar Amp in `model` (0 Crunch, 1 High Gain), settled there as a
    /// recalled project would be.
    fn guitar_amp(model: f64) -> Box<dyn StockDevice> {
        let mut amp = device("guitar_amp");
        amp.set_param(guitar::MODEL, model);
        amp.settle();
        amp
    }

    /// `input` through `wavelyne-amp`'s own `voice` in one go: the reference
    /// every Wavelyne Guitar Amp test is held to.
    fn handscores(voice: Voice, input: &[f64]) -> Vec<f64> {
        #[allow(clippy::cast_possible_truncation)]
        let mut amp = Amp::new(voice, GATE_RATE as f32, 512);
        let (mut left, mut right) = (input.to_vec(), input.to_vec());
        amp.process_f64(&mut left, &mut right);
        left
    }

    /// A held note with something on top: 110 Hz and its octave.
    fn note(frames: usize) -> Vec<f64> {
        let low = crate::testing::sine(110.0, 0.18, frames, GATE_RATE);
        let high = crate::testing::sine(220.0, 0.07, frames, GATE_RATE);
        low.iter().zip(&high).map(|(a, b)| a + b).collect()
    }

    /// Bit for bit the same.
    fn same_bits(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    fn rms(x: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = x.len() as f64;
        (x.iter().map(|v| v * v).sum::<f64>() / n).sqrt()
    }

    #[test]
    fn the_guitar_amp_is_handscores_amp_and_adds_nothing_at_unity() {
        // ⛔⛔ **A thin host, never a second opinion.** At 0 dB in and out, with every part
        // TASK-648 added off or neutral, what comes out is `wavelyne-amp`'s own output bit
        // for bit — the amp the rock guitars played through in Freally Handscore — in
        // 441-frame host blocks against the reference's one long one.
        let input = note(24_000);
        for (model, voice) in [(0.0, Voice::Crunch), (1.0, Voice::HighGain)] {
            let heard = crate::testing::render(guitar_amp(model).as_mut(), &input, 441);
            assert!(
                same_bits(&heard, &handscores(voice, &input)),
                "{voice:?}: the device is not Handscore's amp"
            );
        }
    }

    #[test]
    fn a_model_change_crossfades_from_the_voicing_heard_to_the_one_asked_for() {
        // ⛔ **Two amps, so a hard switch is a step in the waveform.** The change
        // is a 10 ms blend: its first sample all the voicing that was heard, its
        // middle half of each, and after it the new voicing alone — started
        // from rest, exactly. See `MODEL_FADE_S`.
        let input = note(9_600);
        let switch = 4_800;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODEL_FADE_S * GATE_RATE).round() as usize;
        let mut amp = guitar_amp(0.0);
        let mut heard = crate::testing::render(amp.as_mut(), &input[..switch], 480);
        amp.set_param(guitar::MODEL, 1.0);
        heard.extend(crate::testing::render(amp.as_mut(), &input[switch..], 480));

        let crunch = handscores(Voice::Crunch, &input);
        let high = handscores(Voice::HighGain, &input[switch..]);
        assert!(
            same_bits(&heard[..switch], &crunch[..switch]),
            "before the change it was not the Crunch"
        );
        assert!(
            (heard[switch] - crunch[switch]).abs() < 1e-12,
            "the first sample after the change is not the voicing that was heard"
        );
        let mid = fade / 2;
        #[allow(clippy::cast_precision_loss)]
        let leaving = (fade - mid) as f64 / fade as f64;
        let blend = leaving * (crunch[switch + mid] - high[mid]) + high[mid];
        assert!(
            (heard[switch + mid] - blend).abs() < 1e-12,
            "midway it was {} and the blend is {blend}",
            heard[switch + mid]
        );
        assert!(
            same_bits(&heard[switch + fade..], &high[fade..]),
            "after the fade it is not the High Gain, from rest"
        );
        // ⚠ The presence half: the two voicings really differ across the fade,
        // or every assertion above holds of a switch that changed nothing.
        let apart = (0..fade).fold(0.0_f64, |most, i| {
            most.max((crunch[switch + i] - high[i]).abs())
        });
        assert!(apart > 0.01, "the voicings differ by only {apart}");
    }

    #[test]
    fn a_change_back_mid_fade_turns_the_fade_round_rather_than_starting_over() {
        // ⚠ **The voicing on its way out is still warm**, and starting it again
        // from silence would be the click the fade exists to remove. Crunch, then
        // High Gain, then Crunch again 120 samples into the fade: the fade turns
        // round with 120 samples to go, and from there it is the Crunch that never
        // stopped, exactly.
        let input = note(9_600);
        let mut amp = guitar_amp(0.0);
        let mut heard = crate::testing::render(amp.as_mut(), &input[..4_800], 120);
        amp.set_param(guitar::MODEL, 1.0);
        heard.extend(crate::testing::render(
            amp.as_mut(),
            &input[4_800..4_920],
            120,
        ));
        amp.set_param(guitar::MODEL, 0.0);
        heard.extend(crate::testing::render(amp.as_mut(), &input[4_920..], 120));

        let crunch = handscores(Voice::Crunch, &input);
        assert!(
            same_bits(&heard[5_040..], &crunch[5_040..]),
            "after the fade turned round it is not the Crunch that never stopped"
        );
        assert!(
            heard[4_800..5_040]
                .iter()
                .zip(&crunch[4_800..5_040])
                .any(|(a, b)| (a - b).abs() > 1e-6),
            "the High Gain was never in the blend, so nothing turned round"
        );
    }

    #[test]
    fn output_trims_after_the_amp_and_input_drives_it_harder() {
        let input = note(24_000);
        let base = crate::testing::render(guitar_amp(0.0).as_mut(), &input, 480);

        // ⛔ **Output is a trim after the amp**: −6 dB is half the voltage, sample
        // for sample, and nothing else.
        let mut quieter = guitar_amp(0.0);
        quieter.set_param(guitar::OUTPUT, -6.0);
        quieter.settle();
        let quiet = crate::testing::render(quieter.as_mut(), &input, 480);
        let trim = level::from_db(-6.0);
        for (a, b) in quiet.iter().zip(&base) {
            assert!((a - b * trim).abs() < 1e-12, "{a} is not {b} at -6 dB");
        }

        // ⛔ **Input is how hard the amp is hit, not a volume knob**: the same
        // note 12 dB hotter comes out far less than 12 dB louder, and it comes out
        // a different wave.
        let mut hotter = guitar_amp(0.0);
        hotter.set_param(guitar::INPUT, 12.0);
        hotter.settle();
        let hot = crate::testing::render(hotter.as_mut(), &input, 480);
        let rise = 20.0 * (rms(&hot) / rms(&base)).log10();
        assert!(
            rise.abs() < 6.0,
            "12 dB more in gave {rise:.2} dB more out, which is a volume knob"
        );
        // ⚠ The presence half: a trim that did nothing passes the line above.
        let changed = hot
            .iter()
            .zip(&base)
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        assert!(
            changed > 0.01,
            "12 dB more in changed the wave by {changed}"
        );
    }

    // ── The amp suite — TASK-648 ───────────────────────────────────────────────

    #[test]
    fn the_models_are_handscores_two_then_the_heads_twenty_five() {
        let spec = crate::registry::find("guitar_amp").expect("in the roster");
        let models = spec.params[guitar::MODEL].choices;
        assert_eq!(&models[..2], ["Crunch", "High Gain"]);
        assert_eq!(models.len(), 2 + HEAD_MODELS);
        for (index, name) in models[2..].iter().enumerate() {
            assert_eq!(*name, wavelyne_amp::head_model_name(index));
        }
        let cabinets = spec.params[guitar::CABINET].choices;
        // ⚠ "No Cabinet", never "Off": a choice that offers Off holds it at index 0
        // (`every_switch_in_the_crate_reads_off_then_on`), and Paired is the default.
        assert_eq!(&cabinets[..2], ["Paired", "No Cabinet"]);
        assert_eq!(
            cabinets.len(),
            2 + crate::devices::amp::cabinet::CABINETS.len()
        );
        // ⛔ Every head is paired with a cabinet that exists, and the bass heads with bass
        // cabinets.
        for model in 0..HEAD_MODELS {
            let paired = wavelyne_amp::head_model_cabinet(model);
            assert!(paired < crate::devices::amp::cabinet::CABINETS.len());
            assert_eq!(
                crate::devices::amp::cabinet::CABINETS[paired].bass,
                wavelyne_amp::head_model_is_bass(model),
                "{}",
                wavelyne_amp::head_model_name(model)
            );
        }
    }

    #[test]
    fn every_head_plays_through_its_paired_cabinet_at_the_family_level() {
        // ⛔ A head through its own cabinet sits near the Crunch's level (browsing amps is
        // not browsing volumes), and the cabinet really is in the path: turning it off
        // changes the sound. ⚠ Changes its shape, not only its level — a cabinet whose
        // gain over a note averages to nothing is still a cabinet.
        let input = note(48_000);
        let heard = |model: f64, cabinet: f64| {
            let mut amp = device("guitar_amp");
            amp.set_param(guitar::MODEL, model);
            amp.set_param(guitar::CABINET, cabinet);
            amp.settle();
            let out = crate::testing::render(amp.as_mut(), &input, 480);
            out[24_000..].to_vec()
        };
        let db = |out: &[f64]| 20.0 * rms(out).log10();
        let crunch = db(&heard(0.0, 0.0));
        let mut table = Vec::new();
        let mut wide = false;
        for model in 0..HEAD_MODELS {
            #[allow(clippy::cast_precision_loss)]
            let index = (model + 2) as f64;
            let paired = heard(index, 0.0);
            let level = db(&paired);
            wide |= (level - crunch).abs() >= 9.0;
            table.push(format!(
                "{} {level:.1}",
                wavelyne_amp::head_model_name(model)
            ));
            let bare = heard(index, 1.0);
            let apart = paired
                .iter()
                .zip(&bare)
                .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
            assert!(
                apart > 0.1 * rms(&paired),
                "{}'s cabinet is not in the path",
                wavelyne_amp::head_model_name(model)
            );
        }
        // ⚠ Every head's level in the message, so the makeup is set from one run.
        assert!(
            !wide,
            "against the Crunch's {crunch:.1} dB: {}",
            table.join(", ")
        );
    }

    #[test]
    fn the_tuner_reads_within_a_cent() {
        // ⛔⛔ TASK-648's Verify: the tuner within 1 cent — guitar and bass strings each
        // played sharp or flat by a known amount, as a plucked tone with its harmonics, read
        // against the standard tunings.
        for (tuning, string, offset) in [
            (1.0, 40_u8, 3.3),
            (1.0, 45, -7.8),
            (1.0, 50, 12.0),
            (1.0, 55, -2.2),
            (1.0, 59, 0.6),
            (1.0, 64, -15.0),
            (6.0, 28, 4.4),
            (0.0, 69, -21.0),
        ] {
            let mut amp = device("guitar_amp");
            amp.set_param(guitar::TUNER, 1.0);
            amp.set_param(guitar::TUNING, tuning);
            amp.settle();
            let hz = 440.0 * 2f64.powf((f64::from(string) - 69.0 + offset / 100.0) / 12.0);
            let frames = 24_000;
            #[allow(clippy::cast_precision_loss)]
            let tone: Vec<f64> = (0..frames)
                .map(|i| {
                    let t = i as f64 / GATE_RATE;
                    (1..=6)
                        .map(|k| {
                            let k = f64::from(k);
                            0.2 / k * (core::f64::consts::TAU * hz * k * t).sin()
                        })
                        .sum()
                })
                .collect();
            let _ = crate::testing::render(amp.as_mut(), &tone, 480);
            let mut out = [0.0_f32; READINGS];
            assert!(amp.readings(&mut out));
            assert!(
                (f64::from(out[reading::TUNER_NOTE]) - f64::from(string)).abs() < 1e-6,
                "{hz:.2} Hz read as note {}",
                out[reading::TUNER_NOTE]
            );
            let cents = f64::from(out[reading::TUNER_CENTS]);
            assert!(
                (cents - offset).abs() < 1.0,
                "{hz:.2} Hz ({offset:+} cents off {string}) read {cents:+.2} cents"
            );
        }
    }

    #[test]
    fn the_tuner_mutes_follows_its_reference_and_transposes() {
        let tone = crate::testing::sine(440.0, 0.3, 24_000, GATE_RATE);
        let read = |a4: f64, transpose: f64| {
            let mut amp = device("guitar_amp");
            amp.set_param(guitar::TUNER, 2.0);
            amp.set_param(guitar::REFERENCE_PITCH, a4);
            amp.set_param(guitar::TUNER_TRANSPOSE, transpose);
            amp.settle();
            let out = crate::testing::render(amp.as_mut(), &tone, 480);
            let mut reading = [0.0_f32; READINGS];
            amp.readings(&mut reading);
            (out, reading)
        };
        let (out, at_440) = read(440.0, 0.0);
        assert!(out.iter().all(|v| *v == 0.0), "Mute let something through");
        assert!(f64::from(at_440[reading::TUNER_CENTS]).abs() < 1.0);
        let (_, at_445) = read(445.0, 0.0);
        let expected = 1200.0 * (440.0_f64 / 445.0).log2();
        assert!((f64::from(at_445[reading::TUNER_CENTS]) - expected).abs() < 1.0);
        let (_, up) = read(440.0, 2.0);
        assert!((f64::from(up[reading::TUNER_NOTE]) - 71.0).abs() < 1e-6);
    }

    #[test]
    fn the_noise_gate_shuts_a_quiet_hum_and_opens_for_a_note() {
        let mut amp = device("guitar_amp");
        amp.set_param(guitar::NOISE_GATE, 1.0);
        amp.set_param(guitar::GATE_THRESHOLD, -50.0);
        amp.settle();
        let hum = crate::testing::sine(60.0, 0.001, 24_000, GATE_RATE);
        let out = crate::testing::render(amp.as_mut(), &hum, 480);
        assert!(rms(&out[12_000..]) < 1e-9, "the gate let the hum through");
        let loud = note(24_000);
        let out = crate::testing::render(amp.as_mut(), &loud, 480);
        assert!(rms(&out[12_000..]) > 1e-3, "the gate stayed shut on a note");
        let mut reading = [0.0_f32; READINGS];
        amp.readings(&mut reading);
        assert!((reading[reading::GATE_OPEN] - 1.0).abs() < f32::EPSILON);
    }

    /// The output of the Crunch with `index` set to `value`.
    fn with(settings: &[(usize, f64)], input: &[f64]) -> Vec<f64> {
        let mut amp = device("guitar_amp");
        for (index, value) in settings {
            amp.set_param(*index, *value);
        }
        amp.settle();
        crate::testing::render(amp.as_mut(), input, 480)
    }

    #[test]
    fn every_pedal_changes_what_is_heard() {
        // ⛔ The wiring check, for the pedalboard: each pedal switched on changes the output,
        // and a pedal's knob changes it again.
        let input = note(24_000);
        let base = with(&[], &input);
        for (name, on, knob) in [
            (
                "compressor",
                (guitar::COMPRESSOR, 1.0),
                (guitar::COMPRESSION, 100.0),
            ),
            ("wah", (guitar::WAH, 1.0), (guitar::WAH_PEDAL, 0.0)),
            (
                "auto wah",
                (guitar::WAH, 2.0),
                (guitar::WAH_SENSITIVITY, 100.0),
            ),
            ("octave", (guitar::OCTAVE, 1.0), (guitar::OCTAVE_MIX, 100.0)),
            ("boost", (guitar::BOOST, 1.0), (guitar::BOOST_LEVEL, 20.0)),
            ("drive", (guitar::DRIVE_PEDAL, 1.0), (guitar::DRIVE, 100.0)),
            ("fuzz", (guitar::FUZZ_PEDAL, 1.0), (guitar::FUZZ, 0.0)),
            ("eq", (guitar::EQ_FIRST + 3, 12.0), (guitar::EQ_PEDAL, 1.0)),
            (
                "chorus",
                (guitar::CHORUS_PEDAL, 1.0),
                (guitar::CHORUS_MIX, 100.0),
            ),
            (
                "doubler",
                (guitar::DOUBLER, 1.0),
                (guitar::DOUBLER_MIX, 100.0),
            ),
            (
                "delay",
                (guitar::DELAY_PEDAL, 1.0),
                (guitar::DELAY_TIME, 50.0),
            ),
            (
                "reverb",
                (guitar::REVERB_PEDAL, 1.0),
                (guitar::REVERB_MIX, 100.0),
            ),
            (
                "tremolo",
                (guitar::TREMOLO_DEPTH, 80.0),
                (guitar::TREMOLO_RATE, 10.0),
            ),
            ("limiter", (guitar::OUTPUT, 24.0), (guitar::LIMITER, 1.0)),
            ("mix", (guitar::MIX, 50.0), (guitar::MIX, 0.0)),
        ] {
            let switched = with(&[on], &input);
            let turned = with(&[on, knob], &input);
            let apart = |a: &[f64], b: &[f64]| {
                a.iter()
                    .zip(b)
                    .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
            };
            // ⚠ The EQ's band is turned first and does nothing until the pedal is on.
            if name == "eq" {
                assert!(
                    apart(&switched, &base) < 1e-12,
                    "a band moved with the pedal off"
                );
            } else {
                assert!(apart(&switched, &base) > 1e-4, "{name} changed nothing");
            }
            assert!(
                apart(&turned, &switched) > 1e-4,
                "{name}'s knob changed nothing"
            );
            assert!(turned.iter().all(|v| v.is_finite()), "{name}");
        }
    }

    #[test]
    fn every_knob_of_the_amp_moves_a_voicing_and_a_head() {
        let input = note(24_000);
        for model in [0.0, 1.0, 8.0, 24.0] {
            for index in [
                guitar::GAIN,
                guitar::BASS,
                guitar::MID,
                guitar::TREBLE,
                guitar::PRESENCE,
                guitar::MASTER,
                guitar::SAG,
            ] {
                // ⚠ Sag is the supply giving way under the current the power valves draw: at
                // the defaults a clean bass head's power section idles (the Big Bass Stack
                // moved by five microvolts), so Sag is tried with the master and the input
                // up, where the supply works.
                let mut settings = vec![(guitar::MODEL, model)];
                if index == guitar::SAG {
                    settings.extend([(guitar::MASTER, 1.0), (guitar::INPUT, 12.0)]);
                }
                let base = with(&settings, &input);
                settings.push((index, 0.95));
                let moved = with(&settings, &input);
                let apart = moved
                    .iter()
                    .zip(&base)
                    .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
                assert!(
                    apart > 1e-5,
                    "model {model}: control {index} changed {apart}"
                );
            }
        }
    }

    #[test]
    fn a_microphone_no_cabinet_can_hear_is_reported_idle() {
        // ⛔⛔ The owner's rule: no control may be dead. Paired on Crunch and High Gain is their
        // own built-in 4×12 (and No Cabinet is none), so there the microphone and the room must
        // be reported idle rather than sit live doing nothing; on a head, or with a cabinet
        // chosen, they are Wavelyne Cabinet's and must move what is heard. ▶ Found by the amp
        // libraries (TASK-653, section 5.1): Crunch on Paired with Room Blend at 10 and at 50
        // rendered the same.
        let input = note(24_000);
        for (model, cabinet, heard) in [
            (0.0, 0.0, false),
            (1.0, 0.0, false),
            (0.0, 1.0, false),
            (8.0, 1.0, false),
            (8.0, 0.0, true),
            (0.0, 12.0, true),
        ] {
            let at = [(guitar::MODEL, model), (guitar::CABINET, cabinet)];
            let base = with(&at, &input);
            let mut amp = device("guitar_amp");
            for (index, value) in at {
                amp.set_param(index, value);
            }
            amp.settle();
            for (index, value) in [
                (guitar::MIC_TYPE, 2.0),
                (guitar::MIC_POSITION, 2.0),
                (guitar::MIC_DISTANCE, 20.0),
                (guitar::ROOM_BLEND, 50.0),
            ] {
                let moved = with(&[at[0], at[1], (index, value)], &input);
                let apart = moved
                    .iter()
                    .zip(&base)
                    .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
                let idle = amp.idle(index);
                assert_eq!(
                    apart > 1e-9,
                    heard,
                    "model {model}, cabinet {cabinet}: control {index} moved the sound by {apart}"
                );
                assert_eq!(
                    idle.is_some(),
                    !heard,
                    "model {model}, cabinet {cabinet}: control {index} reported {idle:?}"
                );
            }
        }
    }

    #[test]
    fn the_limiter_holds_the_ceiling() {
        let input = note(24_000);
        let out = with(&[(guitar::OUTPUT, 24.0), (guitar::LIMITER, 1.0)], &input);
        assert!(out.iter().all(|v| v.abs() <= CEILING + 1e-12));
    }

    #[test]
    fn the_input_channel_takes_one_side() {
        // ⛔ Left alone is the left side on both, exactly — a guitar on one side of a stereo
        // interface input is the amp's whole input, not half its sum — and the right alone
        // of a left-only signal is silence. ⚠ Compared bit for bit, not by level: the amp
        // compresses, so twice the input is not twice the output.
        let (guitar_in, nothing) = (note(9_600), vec![0.0; 9_600]);
        let run = |channel: f64, left: &[f64], right: &[f64]| {
            let mut amp = device("guitar_amp");
            amp.set_param(guitar::INPUT_CHANNEL, channel);
            amp.settle();
            crate::testing::render_stereo(amp.as_mut(), left, right, 480).0
        };
        let left_alone = run(1.0, &guitar_in, &nothing);
        assert!(rms(&left_alone) > 1e-3, "the left alone is heard");
        assert!(same_bits(&left_alone, &run(0.0, &guitar_in, &guitar_in)));
        assert!(
            !same_bits(&left_alone, &run(0.0, &guitar_in, &nothing)),
            "Stereo is the sum"
        );
        assert!(
            rms(&run(2.0, &guitar_in, &nothing)) < 1e-9,
            "the right alone is silent"
        );
    }

    #[test]
    fn the_side_chain_keys_the_compressor() {
        // ⛔ A loud key ducks the guitar through the keyed compressor; silence on the key
        // leaves it alone.
        let input = crate::testing::sine(220.0, 0.05, 24_000, GATE_RATE);
        let run = |key_level: f64| {
            let mut amp = device("guitar_amp");
            amp.set_param(guitar::COMPRESSOR, 1.0);
            amp.set_param(guitar::COMPRESSION, 100.0);
            amp.set_param(guitar::SIDECHAIN, 1.0);
            amp.settle();
            let key = crate::testing::sine(80.0, key_level, 24_000, GATE_RATE);
            let mut out = Vec::new();
            for (piece, key) in input.chunks(480).zip(key.chunks(480)) {
                let (mut a, mut b) = (piece.to_vec(), piece.to_vec());
                {
                    let mut block = Block {
                        lanes: [a.as_mut_slice(), b.as_mut_slice()],
                        notes: &[],
                        context: Context::default(),
                    };
                    amp.process_keyed(&mut block, [key, key]);
                }
                out.extend_from_slice(&a);
            }
            rms(&out[12_000..])
        };
        assert!(run(0.9) < 0.7 * run(0.0), "the key did not duck");
    }

    #[test]
    fn the_pedal_order_is_its_state_and_a_bad_one_is_refused() {
        let mut amp = device("guitar_amp");
        assert!(amp.recipe_leaves_out().is_none());
        let mut state = STATE_TAG.to_vec();
        state.extend_from_slice(&[6, 5, 4, 3, 2, 1, 0]);
        assert!(amp.load_state(&state));
        assert_eq!(amp.recipe_leaves_out(), Some("pedalOrder"));
        let mut twice = STATE_TAG.to_vec();
        twice.extend_from_slice(&[0, 0, 1, 2, 3, 4, 5]);
        assert!(!amp.load_state(&twice));
        assert!(!amp.load_state(b"PEDALS1"));
        assert!(!amp.load_state(b"nonsense"));
        // ⛔ And the order is heard: drive before fuzz is not fuzz before drive.
        let input = note(9_600);
        let order = |bytes: [u8; 7]| {
            let mut amp = device("guitar_amp");
            amp.set_param(guitar::DRIVE_PEDAL, 1.0);
            amp.set_param(guitar::FUZZ_PEDAL, 1.0);
            amp.set_param(guitar::EQ_PEDAL, 1.0);
            amp.set_param(guitar::EQ_FIRST, 12.0);
            let mut state = STATE_TAG.to_vec();
            state.extend_from_slice(&bytes);
            assert!(amp.load_state(&state));
            amp.settle();
            crate::testing::render(amp.as_mut(), &input, 480)
        };
        let a = order([0, 1, 2, 3, 4, 5, 6]);
        let b = order([6, 5, 4, 3, 2, 1, 0]);
        assert!(a.iter().zip(&b).any(|(x, y)| (x - y).abs() > 1e-4));
    }

    #[test]
    fn a_head_change_crossfades_and_the_pedals_run_once() {
        // ⛔ Head to head is a blend like voicing to voicing, the pedalboard ahead of both,
        // and after the fade it is the new head heard as a fresh one recalled there.
        let input = note(9_600);
        let settings = |amp: &mut Box<dyn StockDevice>, model: f64| {
            amp.set_param(guitar::MODEL, model);
            amp.set_param(guitar::DRIVE_PEDAL, 1.0);
            amp.set_param(guitar::CABINET, 1.0);
        };
        let mut amp = device("guitar_amp");
        settings(&mut amp, 2.0);
        amp.settle();
        let mut heard = crate::testing::render(amp.as_mut(), &input[..4_800], 480);
        amp.set_param(guitar::MODEL, 9.0);
        heard.extend(crate::testing::render(amp.as_mut(), &input[4_800..], 480));
        assert!(heard.iter().all(|v| v.is_finite()));
        // A fresh head 9 fed the same pedal output from the start, compared after both
        // have forgotten the start: the pedals are stateful, so compare loosely.
        let mut fresh = device("guitar_amp");
        settings(&mut fresh, 9.0);
        fresh.settle();
        let whole = crate::testing::render(fresh.as_mut(), &input, 480);
        let tail_heard = rms(&heard[8_000..]);
        let tail_fresh = rms(&whole[8_000..]);
        assert!((20.0 * (tail_heard / tail_fresh).log10()).abs() < 1.0);
    }

    /// ⛔ **A played part, as far as an echo can tell**: noise with its top rolled off (a
    /// one-pole at about 1.1 kHz), at a guitar DI's level (about −22 dBFS).
    ///
    /// ▶ **Not a held chord.** A perfectly periodic chord interferes with its own echo: through a
    /// 380 ms delay a held E chord cancelled about a third of itself (ρ ≈ −0.3), and its repeats
    /// summed or cancelled with each other, which no played part does for long. Noise's echo is a
    /// stranger to it at any delay a pedal has, so what an effect costs or adds is its energy.
    fn part(frames: usize) -> Vec<f64> {
        let mut noise = crate::rng::stream(653, "guitar_amp/tests/part");
        let mut low = 0.0;
        (0..frames)
            .map(|_| {
                low += 0.15 * (noise.bipolar() - low);
                0.5 * low
            })
            .collect()
    }

    /// The level of both sides together, dB, over `out`'s last second.
    fn level_db(left: &[f64], right: &[f64]) -> f64 {
        let from = left.len().saturating_sub(48_000);
        let power = left[from..]
            .iter()
            .chain(&right[from..])
            .map(|v| v * v)
            .sum::<f64>();
        #[allow(clippy::cast_precision_loss)]
        let mean = power / (2 * (left.len() - from)) as f64;
        10.0 * mean.max(1e-30).log10()
    }

    /// The amp at `settings`, the part in, both sides out.
    fn stereo_with(settings: &[(usize, f64)], input: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mut amp = device("guitar_amp");
        for (index, value) in settings {
            amp.set_param(*index, *value);
        }
        amp.settle();
        crate::testing::render_stereo(amp.as_mut(), input, input, 480)
    }

    #[test]
    fn a_hosted_effects_mix_keeps_the_dry_level_and_at_nothing_is_the_pedal_off() {
        // ⛔⛔ A Mix is how much of the effect, never how loud: at 25, 50 and 75 % a played part
        // comes out within 1 dB of the amp with the effect off. ▶ The amp libraries measured the
        // linear crossfades it replaced (TASK-653 §5.4): a 45 % spring −5 dB, a 35 % echo
        // −3 dB, a 45 % chorus −3 dB, a 60 % doubler +0.7 dB — so 128 clean presets needed
        // their Master lifted to be heard at all. ⚠ And at 0 % the pedal on is the pedal off,
        // sample for sample: the effect still runs, and none of it is heard.
        let input = part(144_000);
        let (l, r) = stereo_with(&[], &input);
        let dry = level_db(&l, &r);
        let mut moved = Vec::new();
        for (name, pedal, mix, more) in [
            ("chorus", guitar::CHORUS_PEDAL, guitar::CHORUS_MIX, None),
            ("doubler", guitar::DOUBLER, guitar::DOUBLER_MIX, None),
            ("delay", guitar::DELAY_PEDAL, guitar::DELAY_MIX, None),
            (
                "delay at 80 % feedback",
                guitar::DELAY_PEDAL,
                guitar::DELAY_MIX,
                Some((guitar::DELAY_FEEDBACK, 80.0)),
            ),
            ("spring", guitar::REVERB_PEDAL, guitar::REVERB_MIX, None),
            (
                "short spring",
                guitar::REVERB_PEDAL,
                guitar::REVERB_MIX,
                Some((guitar::REVERB_DECAY, 0.3)),
            ),
            (
                "long spring",
                guitar::REVERB_PEDAL,
                guitar::REVERB_MIX,
                Some((guitar::REVERB_DECAY, 6.0)),
            ),
        ] {
            for amount in [0.0, 25.0, 50.0, 75.0] {
                let settings: Vec<(usize, f64)> = [(pedal, 1.0), (mix, amount)]
                    .into_iter()
                    .chain(more)
                    .collect();
                let (wet_l, wet_r) = stereo_with(&settings, &input);
                if amount <= 0.0 {
                    assert!(
                        wet_l == l && wet_r == r,
                        "{name} at 0 % is not the pedal off"
                    );
                    continue;
                }
                let by = level_db(&wet_l, &wet_r) - dry;
                println!("{name} at {amount} %: {by:+.2} dB");
                if by.abs() > 1.0 {
                    moved.push(format!("{name} at {amount} % {by:+.2} dB"));
                }
            }
        }
        assert!(
            moved.is_empty(),
            "these moved the level: {}",
            moved.join(", ")
        );
    }

    #[test]
    fn output_trims_the_whole_output_and_the_limiter_holds_it_at_any_mix() {
        // ⛔ Output is the suite's last level, dry and wet together: with Mix under 100 % it
        // moved only the amp's side (TASK-653 §5.4), so a mixed preset's trim moved half of
        // it. ⛔ And the limiter holds its ceiling over the whole output, the dry included.
        let input = note(24_000);
        let half = with(&[(guitar::MIX, 50.0)], &input);
        let quieter = with(&[(guitar::MIX, 50.0), (guitar::OUTPUT, -6.0)], &input);
        let trim = level::from_db(-6.0);
        for (a, b) in quieter.iter().zip(&half) {
            assert!((a - b * trim).abs() < 1e-12, "{a} is not {b} at -6 dB");
        }
        let hot: Vec<f64> = input.iter().map(|v| v * 6.0).collect();
        let out = with(
            &[
                (guitar::MIX, 50.0),
                (guitar::OUTPUT, 12.0),
                (guitar::LIMITER, 1.0),
            ],
            &hot,
        );
        let peak = out.iter().fold(0.0_f64, |most, v| most.max(v.abs()));
        assert!(peak <= CEILING + 1e-12, "the output peaked at {peak}");
    }

    /// ⚠ **Each hosted effect's wet level against what goes into it**, for the part through
    /// Crunch: the numbers the mix law's level match is set from. A measurement to read
    /// (`-- --ignored --nocapture`), not a gate.
    #[test]
    #[ignore = "a measurement to read, not a gate"]
    fn print_each_hosted_effects_wet_level() {
        let input = part(144_000);
        let (l, r) = stereo_with(&[], &input);
        let dry = level_db(&l, &r);
        let row = |name: String, settings: &[(usize, f64)]| {
            let (l, r) = stereo_with(settings, &input);
            println!("WET {name}: {:+.2} dB", level_db(&l, &r) - dry);
        };
        for rate in [0.3, 0.6, 2.0, 6.0] {
            for depth in [1.0, 2.5, 6.0] {
                row(
                    format!("chorus rate {rate} depth {depth}"),
                    &[
                        (guitar::CHORUS_PEDAL, 1.0),
                        (guitar::CHORUS_MIX, 100.0),
                        (guitar::CHORUS_RATE, rate),
                        (guitar::CHORUS_DEPTH, depth),
                    ],
                );
            }
        }
        for width in [0.0, 50.0, 80.0, 100.0] {
            let at = |mix: f64| {
                stereo_with(
                    &[
                        (guitar::DOUBLER, 1.0),
                        (guitar::DOUBLER_MIX, mix),
                        (guitar::DOUBLER_WIDTH, width),
                    ],
                    &input,
                )
            };
            let (none_l, none_r) = at(0.0);
            let (all_l, all_r) = at(100.0);
            let voices_l: Vec<f64> = all_l.iter().zip(&none_l).map(|(a, b)| a - b).collect();
            let voices_r: Vec<f64> = all_r.iter().zip(&none_r).map(|(a, b)| a - b).collect();
            println!(
                "WET doubler voices width {width}: {:+.2} dB",
                level_db(&voices_l, &voices_r) - dry
            );
        }
        for time in [40.0, 380.0, 1_000.0] {
            for feedback in [0.0, 35.0, 60.0, 80.0, 95.0] {
                row(
                    format!("delay time {time} feedback {feedback}"),
                    &[
                        (guitar::DELAY_PEDAL, 1.0),
                        (guitar::DELAY_MIX, 100.0),
                        (guitar::DELAY_TIME, time),
                        (guitar::DELAY_FEEDBACK, feedback),
                    ],
                );
            }
        }
        for decay in [0.3, 0.5, 0.8, 1.2, 1.6, 2.5, 4.0, 6.0] {
            row(
                format!("spring decay {decay}"),
                &[
                    (guitar::REVERB_PEDAL, 1.0),
                    (guitar::REVERB_MIX, 100.0),
                    (guitar::REVERB_DECAY, decay),
                ],
            );
        }
    }

    /// ⚠ **What the suite costs at its heaviest**, against real time: a head, every pedal on,
    /// a cabinet, the tuner, the gate, the chorus, the doubler, the delay, the reverb and the
    /// limiter, in 128-frame blocks, and its parts. A measurement to read (`-- --ignored
    /// --nocapture`), not a gate — the budget tasks come later. ⚠ The slowest block reads the
    /// machine as much as the device when other work shares it: under load it lands on a
    /// different block each run.
    #[test]
    #[ignore = "a measurement to read, not a gate"]
    fn print_what_the_whole_suite_costs() {
        let seconds = 4.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let input = note((seconds * GATE_RATE) as usize);
        let pedals = [
            (guitar::COMPRESSOR, 1.0),
            (guitar::WAH, 2.0),
            (guitar::OCTAVE, 3.0),
            (guitar::BOOST, 1.0),
            (guitar::DRIVE_PEDAL, 1.0),
            (guitar::FUZZ_PEDAL, 1.0),
            (guitar::EQ_PEDAL, 1.0),
        ];
        let after = [
            (guitar::TUNER, 1.0),
            (guitar::NOISE_GATE, 1.0),
            (guitar::CHORUS_PEDAL, 1.0),
            (guitar::DOUBLER, 1.0),
            (guitar::DELAY_PEDAL, 1.0),
            (guitar::REVERB_PEDAL, 1.0),
            (guitar::LIMITER, 1.0),
            (guitar::MIX, 80.0),
        ];
        let head = [(guitar::MODEL, 16.0), (guitar::CABINET, 12.0)];
        let whole: Vec<(usize, f64)> = head.iter().chain(&pedals).chain(&after).copied().collect();
        let heads_and_pedals: Vec<(usize, f64)> = head.iter().chain(&pedals).copied().collect();
        for (name, settings) in [
            ("Crunch at its defaults", Vec::new()),
            ("a head and its cabinet", head.to_vec()),
            ("a head, its cabinet and every pedal", heads_and_pedals),
            ("Crunch and the tuner", vec![(guitar::TUNER, 1.0)]),
            (
                "Crunch, the chorus, the doubler, the delay and the reverb",
                vec![
                    (guitar::CHORUS_PEDAL, 1.0),
                    (guitar::DOUBLER, 1.0),
                    (guitar::DELAY_PEDAL, 1.0),
                    (guitar::REVERB_PEDAL, 1.0),
                ],
            ),
            ("THE WHOLE SUITE", whole),
        ] {
            let mut amp = device("guitar_amp");
            for (index, value) in &settings {
                amp.set_param(*index, *value);
            }
            amp.settle();
            let (mut left, mut right) = (input.clone(), input.clone());
            let (mut slowest, mut slowest_at) = (0.0_f64, 0);
            let start = std::time::Instant::now();
            for (at, (l, r)) in left.chunks_mut(128).zip(right.chunks_mut(128)).enumerate() {
                let block_start = std::time::Instant::now();
                amp.process(&mut Block {
                    lanes: [l, r],
                    notes: &[],
                    context: Context::default(),
                });
                let took = block_start.elapsed().as_secs_f64();
                if took > slowest {
                    (slowest, slowest_at) = (took, at);
                }
            }
            let took = start.elapsed().as_secs_f64();
            assert!(left.iter().all(|v| v.is_finite()));
            println!(
                "COST {name}: {:.1} % of real time, slowest block #{slowest_at} at {:.0} %",
                100.0 * took / seconds,
                100.0 * slowest / (128.0 / GATE_RATE)
            );
        }
    }
}
