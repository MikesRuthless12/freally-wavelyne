// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Plate
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ TASK-643 — **the flagship plate**: fifteen plate types of ours (from a
// warm classic steel sheet to a very thin bright stainless one, dark and
// distant voicings, dense chamber-like ones and a plate-chamber hybrid), an
// eleven-position damper, an infinite hold, four input stages, a stepped
// bass cut, drive and gated amplifier noise, a treble shelf, cut slopes,
// modulation rate and warble, mono, stereo and twin plates, cross-feed,
// balance, a send-like mix law, an auto-decay that only ever shortens, a
// three-band post EQ and a chorus before the sheet or after it — every one
// at rest by default
// (`the_defaults_sound_as_they_did_before_the_flagship`).
//
// ## ⛔ D11 — the core is a seam (the patents file, `patents-M12-M14.md`)
//
// A modal-reverberator patent family (around US 2008/0085008 A1) is on the
// attorney's reading list against a plate built as a bank of tuned modes.
// **This plate is not one, and never was:** its core is the crate's all-pass
// and feedback-network plate — dense all-pass diffusers into short, bright,
// mutually prime lines with Hadamard mixing (`crate::fdn`), the published
// prior art of 1997 that D11 names as the fallback. So D11's fallback IS what
// ships. The core sits behind [`PlateCore`] all the same: should the attorney
// clear the modal family, a modal core (on `crate::modal::Bank`) or a
// finite-difference one implements the trait and every control above it —
// tension, size, damping, the types, the damper — keeps its meaning.

use super::post_eq::{Placement, PostBand, PostEq, PostShape, POST_BANDS};
use super::{plate, widen, Chorus, ReverbChannel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{gain_reduction_db, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::fdn::{DecayBand, DecayShape, Fdn, DECAY_BANDS, LINES};
use crate::filter::{butterworth_q, Band, DcBlocker, OnePole, Svf};
use crate::level;

// `Wavelyne Plate`'s control indices, in panel order.
/// How tight the sheet is — its brightness and mode spacing.
pub(super) const TENSION: usize = 0;
/// How big the sheet is.
pub(super) const SIZE: usize = 1;
/// How long it rings.
pub(super) const DECAY: usize = 2;
/// Where the top comes off.
pub(super) const DAMPING: usize = 3;
/// The gap before it starts.
pub(super) const PREDELAY: usize = 4;
/// Where on the sheet it is struck.
pub(super) const DRIVER: usize = 5;
/// How far apart the pickups are.
pub(super) const PICKUP_SPREAD: usize = 6;
/// How much the sheet wanders.
pub(super) const MODULATION: usize = 7;
/// Low cut.
pub(super) const LOW_CUT: usize = 8;
/// High cut.
pub(super) const HIGH_CUT: usize = 9;
/// Dry/wet.
pub(super) const MIX: usize = 10;
// ── TASK-643, appended ──────────────────────────────────────────────────────
/// Which plate.
pub(super) const PLATE_TYPE: usize = 11;
/// The damper's position, or Off for the Decay control.
pub(super) const DAMPER: usize = 12;
/// Ring for ever.
pub(super) const INFINITE: usize = 13;
/// The input stage.
pub(super) const PREAMP: usize = 14;
/// How hard the input stage is driven.
pub(super) const INPUT: usize = 15;
/// The output trim.
pub(super) const OUTPUT: usize = 16;
/// The amplifier's and the sheet's distortion.
pub(super) const DRIVE: usize = 17;
/// The amplifier's hum and hiss.
pub(super) const NOISE: usize = 18;
/// The driver's stepped bass cut.
pub(super) const BASS_CUT: usize = 19;
/// A treble shelf after the plate.
pub(super) const TREBLE: usize = 20;
/// The low cut's slope.
pub(super) const LOW_CUT_SLOPE: usize = 21;
/// The high cut's slope.
pub(super) const HIGH_CUT_SLOPE: usize = 22;
/// How fast the sheet wanders.
pub(super) const RATE: usize = 23;
/// A slow, deep warble on top.
pub(super) const WARBLE: usize = 24;
/// Mono, stereo, or twin plates.
pub(super) const INPUTS: usize = 25;
/// How much each input feeds the other side.
pub(super) const CROSS_FEED: usize = 26;
/// The tail's balance, mono at either end.
pub(super) const BALANCE: usize = 27;
/// Linear, or a send's return.
pub(super) const MIX_LAW: usize = 28;
/// The decay pulled short under the input.
pub(super) const AUTO_DECAY: usize = 29;
/// The level it is pulled short above.
pub(super) const THRESHOLD: usize = 30;
/// The decay it is pulled to.
pub(super) const TARGET_DECAY: usize = 31;
/// How fast it comes back.
pub(super) const RECOVERY: usize = 32;
/// The three-band post EQ.
pub(super) const POST_EQ: usize = 33;
/// The first band's frequency; gain and Q follow, then the second band's
/// three. ⚠ The third band's three were appended after them, at
/// [`BAND3_FREQUENCY`].
pub(super) const BAND1_FREQUENCY: usize = 34;
/// The third band's frequency; its gain and Q follow.
pub(super) const BAND3_FREQUENCY: usize = 40;
/// How much chorus, before or after the sheet.
pub(super) const CHORUS: usize = 43;
/// Before the sheet, or after it.
pub(super) const CHORUS_POSITION: usize = 44;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = CHORUS_POSITION + 1;
/// How many bands the post EQ has.
const PLATE_BANDS: usize = 3;
// ⛔ The bands' controls run in one stride of three: a band appended anywhere
// else would be read from the wrong place.
const _: () = assert!(BAND3_FREQUENCY == BAND1_FREQUENCY + 3 * (PLATE_BANDS - 1));

/// ⛔ **How long the pre-delay line is, in seconds** — the 500 ms the
/// Pre-Delay reaches and a little over.
const LINE_S: f64 = 0.55;

/// How many frames between the auto-decay's re-solves.
const AUTO_DECAY_EVERY: usize = 32;

/// ⛔⛔ **D11's seam: what a plate core does** — see the module note.
///
/// ▶ Everything above the core — the types, the damper, the preamps, the
/// filters — speaks to it in decays, sizes and frequencies, never in lines,
/// so the core can be replaced without a control changing its meaning.
pub(super) trait PlateCore: Send {
    /// ⛔ Set it up for a block. Allocates nothing.
    fn configure(&mut self, settings: &CoreSettings);
    /// One frame through, the two drive points in, the two pickups out.
    fn process(
        &mut self,
        input: [f64; 2],
        offsets: Option<&[f64; LINES]>,
        modulation: f64,
        phase: f64,
    ) -> [f64; 2];
    /// Empty it.
    fn reset(&mut self);
    /// The decay it is set to, in seconds.
    fn rt60(&self) -> f64;
    /// ⛔ TASK-654: how long `freq_hz` rings in it, in seconds — what the face draws.
    fn rt60_at(&self, freq_hz: f64) -> f64;
}

/// ⛔ **A block's settings for a core.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CoreSettings {
    /// The sheet's size, as a multiple of the network's base.
    pub(super) size: f64,
    /// The RT60, in seconds.
    pub(super) decay_s: f64,
    /// Where the top comes off, in hertz.
    pub(super) damping_hz: f64,
    /// The decay bands: the type's own top, bloom and resonance.
    pub(super) bands: [DecayBand; DECAY_BANDS],
    /// The frequency the decay is held at, if it is held.
    pub(super) reference_hz: Option<f64>,
    /// Ring for ever.
    pub(super) infinite: bool,
    /// The mixing's density.
    pub(super) density: f64,
}

/// ⛔ **The plate core that ships: the all-pass and feedback-network plate**
/// (D11's fallback, which is what this plate always was).
struct NetworkCore {
    /// The network.
    tank: Fdn,
    /// The rate.
    sample_rate: f64,
}

impl NetworkCore {
    /// A core at `sample_rate`. Allocates.
    fn new(sample_rate: f64) -> Self {
        Self {
            tank: Fdn::new(sample_rate),
            sample_rate,
        }
    }
}

impl PlateCore for NetworkCore {
    fn configure(&mut self, settings: &CoreSettings) {
        self.tank.set_size(settings.size);
        self.tank.set_decay_reference(settings.reference_hz);
        self.tank.set_decay(settings.decay_s, self.sample_rate);
        self.tank.set_damping(settings.damping_hz, self.sample_rate);
        // ⛔ **No low-decay tilt.** A plate's bass does NOT ring longer than its
        // top — that is a room's behaviour, and it is the single thing that
        // makes a plate emulation sound like a small hall instead. ⚠ A type's
        // bloom at long decays is a decay band, not the room's tilt.
        self.tank.set_low_decay(1.0, 250.0, self.sample_rate);
        self.tank.set_decay_bands(&settings.bands);
        self.tank.set_infinite(settings.infinite);
        self.tank.set_density(settings.density);
    }

    fn process(
        &mut self,
        input: [f64; 2],
        offsets: Option<&[f64; LINES]>,
        modulation: f64,
        phase: f64,
    ) -> [f64; 2] {
        match offsets {
            Some(offsets) => self.tank.process_offsets(input, offsets),
            None => self.tank.process(input, modulation, phase),
        }
    }

    fn reset(&mut self) {
        self.tank.reset();
    }

    fn rt60(&self) -> f64 {
        self.tank.rt60()
    }

    fn rt60_at(&self, freq_hz: f64) -> f64 {
        self.tank.rt60_at(freq_hz)
    }
}

/// ⛔ **One plate type's voicing** — every factor one for the first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PlateVoice {
    /// Its name, ours.
    name: &'static str,
    /// × the sheet's size.
    size: f64,
    /// × the damping corner.
    brightness: f64,
    /// The top's decay as a multiple of the plate's (`1.0` none), and where.
    top: (f64, f64),
    /// The bass's decay as a multiple (`1.0` none) — a booming sheet.
    boom: f64,
    /// A low-mid resonance's decay as a multiple (`1.0` none).
    low_mid: f64,
    /// The input diffusion.
    diffusion: f64,
    /// The mixing's density.
    density: f64,
    /// Extra pre-delay, in milliseconds: a deeper, more distant attack.
    attack_ms: f64,
    /// The damper's shortest and longest decays, in seconds.
    damper: (f64, f64),
    /// An air shelf after the sheet, in decibels.
    air_db: f64,
    /// × the modulation depth.
    depth: f64,
}

/// The type every factor of which is one: the plate every project before
/// TASK-643 was saved with.
const STEEL: PlateVoice = PlateVoice {
    name: "Steel",
    size: 1.0,
    brightness: 1.0,
    top: (1.0, 4_000.0),
    boom: 1.0,
    low_mid: 1.0,
    diffusion: 0.78,
    density: 1.0,
    attack_ms: 0.0,
    damper: (1.0, 5.4),
    air_db: 0.0,
    depth: 1.0,
};

/// ⛔⛔ **The fifteen plate types**, in the Plate selector's order — each the
/// behaviour of a plate the register's references describe, ours.
const TYPES: [PlateVoice; 15] = [
    // A large classic steel plate: warm, full, a stand-in for a hall.
    STEEL,
    // A small plate of very thin foil: darker, boxier, shorter.
    PlateVoice {
        name: "Thin Sheet",
        size: 0.7,
        brightness: 0.55,
        top: (0.6, 3_000.0),
        low_mid: 1.25,
        diffusion: 0.72,
        density: 0.9,
        damper: (0.8, 3.5),
        ..STEEL
    },
    // A lower-cost steel plate: punchier, a little more sparkle.
    PlateVoice {
        name: "Punchy Steel",
        size: 0.85,
        brightness: 1.2,
        top: (0.9, 5_000.0),
        diffusion: 0.7,
        damper: (0.9, 4.5),
        air_db: 1.5,
        ..STEEL
    },
    // A later steel-alloy plate, brighter: percussion, brass.
    PlateVoice {
        name: "Bright Alloy",
        brightness: 1.6,
        diffusion: 0.8,
        damper: (1.1, 5.0),
        air_db: 3.0,
        ..STEEL
    },
    // A thin, cold-forged stainless plate: the brightest, extended highs.
    PlateVoice {
        name: "Stainless",
        size: 0.9,
        brightness: 2.0,
        top: (1.2, 8_000.0),
        damper: (1.2, 5.4),
        air_db: 4.5,
        ..STEEL
    },
    // A darker version of the classic.
    PlateVoice {
        name: "Dark Steel",
        brightness: 0.5,
        top: (0.7, 4_000.0),
        ..STEEL
    },
    // A deeper attack, as if further away; dark, a low-mid resonance.
    PlateVoice {
        name: "Distant Steel",
        brightness: 0.6,
        low_mid: 1.5,
        diffusion: 0.82,
        attack_ms: 25.0,
        ..STEEL
    },
    // A sharp attack, bright: almost dry at full wet.
    PlateVoice {
        name: "Sharp Steel",
        brightness: 1.5,
        diffusion: 0.5,
        air_db: 2.0,
        ..STEEL
    },
    // Much higher modal density: chamber-like at large sizes.
    PlateVoice {
        name: "Dense Sheet",
        size: 1.3,
        brightness: 1.1,
        diffusion: 0.84,
        ..STEEL
    },
    // Dense but deeper and darker: the sound from inside the sheet.
    PlateVoice {
        name: "Deep Sheet",
        size: 1.2,
        brightness: 0.55,
        diffusion: 0.84,
        attack_ms: 10.0,
        ..STEEL
    },
    // Dense and bright, a longer top, its ring smoothed away.
    PlateVoice {
        name: "Long Air",
        brightness: 1.8,
        top: (1.4, 6_000.0),
        diffusion: 0.84,
        depth: 1.5,
        ..STEEL
    },
    // Dense upper mids, a lower modal density like older plates, much air.
    PlateVoice {
        name: "Light Sheet",
        size: 0.8,
        diffusion: 0.65,
        density: 0.75,
        air_db: 4.0,
        ..STEEL
    },
    // The same, darker.
    PlateVoice {
        name: "Dark Sheet",
        size: 0.8,
        brightness: 0.5,
        diffusion: 0.65,
        density: 0.75,
        ..STEEL
    },
    // Dark, with a booming low end.
    PlateVoice {
        name: "Boom Sheet",
        size: 0.9,
        brightness: 0.5,
        boom: 1.8,
        diffusion: 0.65,
        density: 0.75,
        ..STEEL
    },
    // A lush plate and chamber hybrid: the image filled over time.
    PlateVoice {
        name: "Plate Chamber",
        size: 1.4,
        diffusion: 0.84,
        depth: 1.3,
        ..STEEL
    },
];

/// ⛔ **The decay a Steel plate held at 500 Hz needs no help to keep** — the
/// longest an old project could set (TASK-643 widened Decay past it).
const OLD_LONGEST_DECAY_S: f64 = 10.0;

/// One cut, at one of three slopes, on one channel.
#[derive(Clone, Copy, Debug, Default)]
struct Cut {
    /// The one-pole, for 6 dB/oct.
    pole: OnePole,
    /// Two sections, for 24 dB/oct.
    sections: [Svf; 2],
}

/// `Wavelyne Plate` — the modelled plate.
///
/// ⚠ **A plate is not a room, and the difference is in the front end.** There
/// is no build-up: a plate is dense from the first millisecond, which is why the
/// diffusers run near their limit and the tank is short and bright.
pub(crate) struct Plate {
    /// Its controls.
    params: Params,
    /// ⛔ The cores: the first always, the second for Twin.
    cores: [Box<dyn PlateCore>; 2],
    /// The front and back ends, per channel, for each core.
    channels: [[ReverbChannel; CHANNELS]; 2],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Where the modulation has got to.
    phase: f64,
    /// Where the warble has got to.
    warble_phase: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
    // ── TASK-643 ─────────────────────────────────────────────────────────────
    /// The input trim.
    input_gain: Smoothed,
    /// The output trim.
    output_gain: Smoothed,
    /// The solid-state stage's level.
    preamp_level: Follower,
    /// The tube stage's DC, removed.
    preamp_dc: [DcBlocker; CHANNELS],
    /// The driver's bass cut, per channel.
    bass_cut: [Svf; CHANNELS],
    /// The infinite hold's DC guard on the way in, per channel.
    hold_dc: [DcBlocker; CHANNELS],
    /// The infinite hold's ear on the tail.
    hold_level: Follower,
    /// The cuts at 6 or 24 dB/oct, per channel: low, high.
    cuts: [[Cut; 2]; CHANNELS],
    /// The treble shelf and the type's air, per channel.
    shelves: [[Svf; 2]; CHANNELS],
    /// The post EQ.
    post: PostEq,
    /// The chorus, before the sheet or after it — the reverbs' one.
    chorus: Chorus,
    /// The noise's gate: the tail's level.
    noise_gate: Follower,
    /// The noise's draws.
    noise: crate::rng::Stream,
    /// The seed the noise was drawn from.
    noise_seed: Option<u64>,
    /// The hum's phase, in cycles.
    hum_phase: f64,
    /// The auto-decay's ear on the input.
    auto_level: Follower,
    /// How far the decay is pulled to the target, `0 ..= 1`.
    pull: f64,
    /// Frames until the decay ducking next re-solves — counted across blocks,
    /// so where the host splits the stream does not move it.
    ducking_countdown: usize,
    /// The decay the ducking last set, in seconds (`NaN` while it rests) —
    /// what a block starts from, so a block boundary never moves it.
    ducked: f64,
    /// ⛔ The face's live readings: the RT60, the input stage's peak, the
    /// output's, the auto-decay's pull and the infinite hold's level.
    readings: [f32; READINGS],
}

impl Plate {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let rate = 48_000.0;
        Self {
            params: Params::new(spec),
            cores: [
                Box::new(NetworkCore::new(rate)),
                Box::new(NetworkCore::new(rate)),
            ],
            channels: Self::channels(rate),
            mix: Smoothed::glide(0.25),
            phase: 0.0,
            warble_phase: 0.0,
            sample_rate: rate,
            input_gain: Smoothed::glide(1.0),
            output_gain: Smoothed::glide(1.0),
            preamp_level: Follower::new(Detection::Peak, 0.001, 0.08, rate),
            preamp_dc: [DcBlocker::new(5.0, rate); CHANNELS],
            bass_cut: [Svf::default(); CHANNELS],
            hold_dc: [DcBlocker::new(10.0, rate); CHANNELS],
            hold_level: Follower::new(Detection::Rms, 0.3, 0.3, rate),
            cuts: [[Cut::default(); 2]; CHANNELS],
            shelves: [[Svf::default(); 2]; CHANNELS],
            post: PostEq::new(),
            chorus: Chorus::new(rate),
            noise_gate: Follower::new(Detection::Peak, 0.005, 0.3, rate),
            noise: crate::rng::stream(0, "plate/noise"),
            noise_seed: None,
            hum_phase: 0.0,
            auto_level: Follower::new(Detection::Peak, 0.0001, 0.1, rate),
            pull: 0.0,
            ducking_countdown: 0,
            ducked: f64::NAN,
            readings: [0.0; READINGS],
        }
    }

    /// Both cores' front and back ends at `rate`.
    fn channels(rate: f64) -> [[ReverbChannel; CHANNELS]; 2] {
        core::array::from_fn(|_| {
            [
                ReverbChannel::with_line(rate, LINE_S),
                ReverbChannel::with_line(rate, LINE_S),
            ]
        })
    }

    /// ⛔ **The decay the controls ask for**, in seconds: the damper's
    /// position on this type, or the Decay control.
    fn base_decay(&self, voice: &PlateVoice) -> f64 {
        let damper = self.params.index_at(plate::DAMPER);
        if damper == 0 {
            self.params.get(plate::DECAY)
        } else {
            // ⚠ Position 1 is the damper hard against the sheet, 11 furthest
            // off; the same position is a different decay on every type.
            #[allow(clippy::cast_precision_loss)]
            let travel = (damper.min(11) - 1) as f64 / 10.0;
            voice.damper.0 * (voice.damper.1 / voice.damper.0).powf(travel)
        }
    }

    /// ⛔ **The type's own decay bands**, and a bloom on long decays.
    ///
    /// ▶ The register's plates let the bass bloom as the decay grows, while
    /// the highs always die fastest. ⚠ Only past the ten seconds an old
    /// project could set, so none of them changes.
    fn bands(voice: &PlateVoice, decay_s: f64) -> [DecayBand; DECAY_BANDS] {
        let mut bands = [DecayBand::default(); DECAY_BANDS];
        if (voice.top.0 - 1.0).abs() > 1e-9 {
            bands[0] = DecayBand {
                shape: DecayShape::HighShelf,
                freq_hz: voice.top.1,
                q: 0.7,
                multiplier: voice.top.0,
            };
        }
        let bloom = 0.6 * ((decay_s - OLD_LONGEST_DECAY_S) / 20.0).clamp(0.0, 1.0);
        let boom = voice.boom + bloom;
        if (boom - 1.0).abs() > 1e-9 {
            // ⚠ Low enough that its skirt leaves 500 Hz — where the decay is
            // held — alone.
            bands[1] = DecayBand {
                shape: DecayShape::LowShelf,
                freq_hz: 150.0,
                q: 0.7,
                multiplier: boom,
            };
        }
        if (voice.low_mid - 1.0).abs() > 1e-9 {
            bands[2] = DecayBand {
                shape: DecayShape::Bell,
                freq_hz: 250.0,
                q: 3.0,
                multiplier: voice.low_mid,
            };
        }
        bands
    }

    /// One cut at `slope` (0: 6, 1: 12, 2: 24 dB/oct) — for slopes other
    /// than the 12 the tone filters already are.
    fn cut(cut: &mut Cut, slope: usize, high: bool, input: f64) -> f64 {
        if slope == 0 {
            let low = cut.pole.process(input);
            if high {
                low
            } else {
                input - low
            }
        } else {
            cut.sections
                .iter_mut()
                .fold(input, |signal, section| section.process(signal))
        }
    }

    /// ⛔ TASK-654, **what the face draws at `freq_hz`**, as the last block set the device: how
    /// long the plate rings there (s), and what its tone stages do there (dB) — the driver's
    /// bass cut, the treble shelf and the type's air, and the post EQ, each only while it runs
    /// (`crate::devices::m13b_curves`).
    pub(crate) fn drawn_at(&self, freq_hz: f64) -> (f64, f64) {
        let rate = self.sample_rate;
        let voice = TYPES[self.params.index_at(PLATE_TYPE).min(TYPES.len() - 1)];
        let mut tone = self.post.response_db(freq_hz);
        if self.params.get(TREBLE) != 0.0 || voice.air_db != 0.0 {
            tone += self.shelves[0]
                .iter()
                .map(|filter| filter.coefficients().magnitude_db_at(freq_hz, rate))
                .sum::<f64>();
        }
        if self.params.index_at(BASS_CUT) > 0 {
            tone += self.bass_cut[0]
                .coefficients()
                .magnitude_db_at(freq_hz, rate);
        }
        (self.cores[0].rt60_at(freq_hz), tone)
    }
}

impl StockDevice for Plate {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.cores = [
            Box::new(NetworkCore::new(sample_rate)),
            Box::new(NetworkCore::new(sample_rate)),
        ];
        self.channels = Self::channels(sample_rate);
        self.chorus = Chorus::new(sample_rate);
        self.mix.prepare(sample_rate);
        self.input_gain.prepare(sample_rate);
        self.output_gain.prepare(sample_rate);
        self.preamp_level = Follower::new(Detection::Peak, 0.001, 0.08, sample_rate);
        self.preamp_dc = [DcBlocker::new(5.0, sample_rate); CHANNELS];
        self.hold_dc = [DcBlocker::new(10.0, sample_rate); CHANNELS];
        self.hold_level = Follower::new(Detection::Rms, 0.3, 0.3, sample_rate);
        self.noise_gate = Follower::new(Detection::Peak, 0.005, 0.3, sample_rate);
        self.auto_level = Follower::new(Detection::Peak, 0.0001, 0.1, sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(plate::MIX) / 100.0);
        self.input_gain
            .jump(level::from_db(self.params.get(plate::INPUT)));
        self.output_gain
            .jump(level::from_db(self.params.get(plate::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        for core in &mut self.cores {
            core.reset();
        }
        for channel in self.channels.iter_mut().flatten() {
            channel.reset();
        }
        self.phase = 0.0;
        self.warble_phase = 0.0;
        self.preamp_level.reset();
        for blocker in self.preamp_dc.iter_mut().chain(self.hold_dc.iter_mut()) {
            blocker.reset();
        }
        for filter in self
            .bass_cut
            .iter_mut()
            .chain(self.shelves.iter_mut().flatten())
        {
            filter.reset();
        }
        for cut in self.cuts.iter_mut().flatten() {
            cut.pole.reset();
            for section in &mut cut.sections {
                section.reset();
            }
        }
        self.hold_level.reset();
        self.post.reset();
        self.chorus.reset();
        self.noise_gate.reset();
        self.noise = crate::rng::stream(self.noise_seed.unwrap_or(0), "plate/noise");
        self.hum_phase = 0.0;
        self.auto_level.reset();
        self.pull = 0.0;
        self.ducking_countdown = 0;
        self.ducked = f64::NAN;
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        let rate = self.sample_rate;
        let voice = TYPES[self.params.index_at(PLATE_TYPE).min(TYPES.len() - 1)];
        if self.noise_seed != Some(block.context.seed) {
            self.noise_seed = Some(block.context.seed);
            self.noise = crate::rng::stream(block.context.seed, "plate/noise");
        }

        // ⚠ **A plate is small.** Even at its largest the lines are a fraction
        // of a hall's, which is what stops it sounding like a room.
        let tension = self.params.get(plate::TENSION);
        let size = self.params.get(plate::SIZE) / 8.0 * (1.4 - tension * 0.4);
        let size = (size.clamp(0.25, 1.2) * voice.size).clamp(0.25, 2.0);
        let base_decay = self.base_decay(&voice);
        let infinite = self.params.on(INFINITE);
        let damper_on = self.params.index_at(DAMPER) != 0;
        // ⛔ The decay is held at 500 Hz — the register's reference measures
        // its RT60 there — except where a Steel plate stands as an old project
        // could have saved it, which keeps the broadband decay it was saved
        // with (within 2.5 % of the same thing at the old defaults).
        let held = voice != STEEL || base_decay > OLD_LONGEST_DECAY_S || damper_on;
        let damping = self.params.get(plate::DAMPING) * 1_000.0 * voice.brightness;
        let auto_decay = self.params.on(AUTO_DECAY) && !infinite;
        if !auto_decay {
            self.ducked = f64::NAN;
        }
        let mut settings = CoreSettings {
            size,
            decay_s: if self.ducked.is_finite() {
                self.ducked
            } else {
                base_decay
            },
            damping_hz: damping,
            bands: Self::bands(&voice, base_decay),
            reference_hz: held.then_some(500.0),
            infinite,
            density: voice.density,
        };
        let twin = self.params.index_at(INPUTS) == 2;
        let threshold = level::from_db(self.params.get(THRESHOLD));
        let target = self.params.get(TARGET_DECAY);
        self.auto_level
            .set_times(0.0001, self.params.get(RECOVERY) / 1_000.0, rate);
        let cores = if twin { 2 } else { 1 };
        for core in self.cores.iter_mut().take(cores) {
            core.configure(&settings);
        }

        // ⚠ Near the limit: a plate has no build-up to hear.
        let low_cut = self.params.get(plate::LOW_CUT);
        let high_cut = self.params.get(plate::HIGH_CUT);
        for channel in self.channels.iter_mut().flatten() {
            channel.set_diffusion(voice.diffusion);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }
        let slopes = [
            self.params.index_at(LOW_CUT_SLOPE).min(2),
            self.params.index_at(HIGH_CUT_SLOPE).min(2),
        ];
        let plain_cuts = slopes == [1, 1];
        if !plain_cuts {
            for side in &mut self.cuts {
                for (which, cut) in side.iter_mut().enumerate() {
                    let (hz, high) = if which == 0 {
                        (low_cut, false)
                    } else {
                        (high_cut, true)
                    };
                    cut.pole.set_frequency(hz, rate);
                    for (index, section) in cut.sections.iter_mut().enumerate() {
                        let q = butterworth_q(index, 2);
                        section.set(
                            if high {
                                Band::low_pass(hz, q)
                            } else {
                                Band::high_pass(hz, q)
                            },
                            rate,
                        );
                    }
                }
            }
        }

        let predelay =
            (self.params.get(plate::PREDELAY) + voice.attack_ms) / 1_000.0 * self.sample_rate;
        let modulation = self.params.get(plate::MODULATION) / 100.0 * 1.5 * voice.depth;
        let step = self.params.get(RATE) / self.sample_rate;
        let warble = self.params.get(WARBLE) / 100.0 * 25.0 * rate / 48_000.0;
        // ⛔ **Where it is struck decides how much of the input each side gets.**
        // ⚠ A driver off-centre feeds the two pickups unequally, which is where
        // a plate's stereo comes from — it has no two channels of its own.
        let driver = self.params.get(plate::DRIVER);
        let spread = self.params.get(plate::PICKUP_SPREAD) / 100.0;
        let inputs = self.params.index_at(INPUTS);
        let cross = self.params.get(CROSS_FEED) / 100.0 * 0.5;

        self.input_gain
            .set(level::from_db(self.params.get(plate::INPUT)));
        let preamp = self.params.index_at(PREAMP);
        let bass_cut = self.params.index_at(BASS_CUT);
        if bass_cut > 0 {
            let hz = [30.0, 120.0, 450.0][(bass_cut - 1).min(2)];
            for filter in &mut self.bass_cut {
                filter.set(Band::high_pass(hz, core::f64::consts::FRAC_1_SQRT_2), rate);
            }
        }
        let drive = self.params.get(DRIVE) / 100.0;
        let noise_level = if self.params.get(NOISE) <= -100.0 {
            0.0
        } else {
            level::from_db(self.params.get(NOISE))
        };
        let treble = self.params.get(TREBLE);
        let shelved = treble != 0.0 || voice.air_db != 0.0;
        if shelved {
            for pair in &mut self.shelves {
                pair[0].set(Band::high_shelf(4_000.0, 0.7, treble), rate);
                pair[1].set(
                    Band::high_shelf(9_000.0_f64.min(rate * 0.4), 0.7, voice.air_db),
                    rate,
                );
            }
        }
        let post_on = self.params.on(POST_EQ);
        let mut post = [PostBand::default(); POST_BANDS];
        if post_on {
            // ⚠ The third band's three were appended straight after the
            // second's, so one stride reaches all three.
            for (band, slot) in post.iter_mut().take(PLATE_BANDS).enumerate() {
                let at = BAND1_FREQUENCY + band * 3;
                *slot = PostBand {
                    shape: PostShape::Bell,
                    freq_hz: self.params.get(at),
                    gain_db: self.params.get(at + 1),
                    q: self.params.get(at + 2),
                    slope: 1,
                    placement: Placement::Stereo,
                };
            }
        }
        self.post.set(&post, false, rate);
        let chorus = self.params.get(CHORUS) / 100.0;
        let chorus_before = chorus > 0.0 && self.params.index_at(CHORUS_POSITION) == 0;
        let chorus_after = chorus > 0.0 && !chorus_before;
        let balance = self.params.get(BALANCE);
        let (balance_left, balance_right) = level::balance_gains(balance);
        let return_law = self.params.index_at(MIX_LAW) == 1;
        self.output_gain
            .set(level::from_db(self.params.get(plate::OUTPUT)));

        self.mix.set(self.params.get(plate::MIX) / 100.0);

        let mut offsets = [0.0_f64; LINES];
        let mut in_peak = 0.0_f64;
        let mut out_peak = 0.0_f64;
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ The auto-decay, every few frames: only ever shorter.
            let due = self.ducking_countdown == 0;
            self.ducking_countdown = if due {
                AUTO_DECAY_EVERY - 1
            } else {
                self.ducking_countdown - 1
            };
            if auto_decay && due && target < base_decay {
                let pulled = base_decay * (target / base_decay).powf(self.pull);
                self.ducked = pulled;
                if (pulled - settings.decay_s).abs() > 1e-6 * base_decay {
                    settings.decay_s = pulled;
                    for core in self.cores.iter_mut().take(cores) {
                        core.configure(&settings);
                    }
                }
            }
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let dry = [left[index], right[index]];

            // ── The input stage ──────────────────────────────────────────────
            let mut source = dry;
            let input_gain = self.input_gain.advance();
            if input_gain != 1.0 {
                source = [source[0] * input_gain, source[1] * input_gain];
            }
            match preamp {
                // Tube: warm, even harmonics, overdriving when pushed.
                1 | 3 => {
                    for (channel, sample) in source.iter_mut().enumerate() {
                        let warm = ((*sample * 1.5 + 0.15).tanh() - 0.15_f64.tanh()) / 1.5;
                        *sample = self.preamp_dc[channel].process(warm);
                    }
                    if preamp == 3 {
                        // ⚠ Hybrid: a tube in, a lighter solid-state stage out.
                        source = [
                            (source[0] * 1.2).tanh() / 1.2,
                            (source[1] * 1.2).tanh() / 1.2,
                        ];
                    }
                }
                // Solid state, with a fixed compressor that smooths transients.
                2 => {
                    let heard = self
                        .preamp_level
                        .process(source[0].abs().max(source[1].abs()));
                    let cut = level::from_db(gain_reduction_db(
                        level::to_db(heard.max(1e-9)),
                        -12.0,
                        4.0,
                        6.0,
                    ));
                    source = [(source[0] * cut).tanh(), (source[1] * cut).tanh()];
                }
                _ => {}
            }
            in_peak = in_peak.max(source[0].abs()).max(source[1].abs());
            if bass_cut > 0 {
                source = [
                    self.bass_cut[0].process(source[0]),
                    self.bass_cut[1].process(source[1]),
                ];
            }
            if auto_decay {
                // ⛔ Near-instant on the way in (the follower's 0.1 ms), back
                // at the Recovery on the way out (its release); a fourth power
                // so the pull is all but nothing a few decibels under.
                let heard = self
                    .auto_level
                    .process(source[0].abs().max(source[1].abs()));
                let over = (heard / threshold.max(1e-9)).min(1.0);
                self.pull = (over * over) * (over * over);
            }

            if chorus_before {
                source = self.chorus.process(source, chorus, rate);
            }

            // ── The drive points ─────────────────────────────────────────────
            let mut points = match inputs {
                // ⛔ True stereo: each side feeds its own lines; Twin: each
                // side its own sheet.
                1 | 2 => [
                    cross.mul_add(source[1] - source[0], source[0]),
                    cross.mul_add(source[0] - source[1], source[1]),
                ],
                _ => {
                    let struck = (source[0] + source[1]) * 0.5;
                    [struck, struck]
                }
            };
            if infinite {
                // ⚠ The loop keeps its body for ever, so nothing below hearing
                // may enter it, and what goes in is held under a level.
                let held_level = self.hold_level.value();
                let room = if held_level > 0.5 {
                    0.5 / held_level
                } else {
                    1.0
                };
                points = [
                    self.hold_dc[0].process(points[0]) * room,
                    self.hold_dc[1].process(points[1]) * room,
                ];
            }
            let use_offsets = warble > 0.0;
            if use_offsets {
                self.warble_phase = (self.warble_phase + step * 0.35).fract();
                for (line, slot) in offsets.iter_mut().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let angle =
                        (self.phase + line as f64 * 0.618_033_988_75) * core::f64::consts::TAU;
                    #[allow(clippy::cast_precision_loss)]
                    let slow = (self.warble_phase + line as f64 * 0.05) * core::f64::consts::TAU;
                    *slot = modulation.mul_add(angle.sin(), warble * slow.sin());
                }
            }
            let out = if twin {
                let mut sides = [0.0_f64; CHANNELS];
                for (sheet, (side, &point)) in sides.iter_mut().zip(&points).enumerate() {
                    let into = [
                        self.channels[sheet][0].feed_tank(point * (1.0 - driver * 0.5), predelay),
                        self.channels[sheet][1].feed_tank(point * (1.0 + driver * 0.5), predelay),
                    ];
                    let heard = self.cores[sheet].process(
                        into,
                        use_offsets.then_some(&offsets),
                        modulation,
                        self.phase,
                    );
                    // ⚠ Each sheet heard from its own side's pickup.
                    *side = heard[sheet];
                }
                sides
            } else {
                let into = if inputs == 1 {
                    [
                        self.channels[0][0].feed_tank(points[0], predelay),
                        self.channels[0][1].feed_tank(points[1], predelay),
                    ]
                } else {
                    [
                        self.channels[0][0].feed_tank(points[0] * (1.0 - driver * 0.5), predelay),
                        self.channels[0][1].feed_tank(points[1] * (1.0 + driver * 0.5), predelay),
                    ]
                };
                self.cores[0].process(
                    into,
                    use_offsets.then_some(&offsets),
                    modulation,
                    self.phase,
                )
            };
            self.phase = (self.phase + step).fract();
            if infinite {
                self.hold_level.process(out[0].abs().max(out[1].abs()));
            }

            // ── After the sheet ──────────────────────────────────────────────
            let mut toned = if plain_cuts {
                [
                    self.channels[0][0].out_of_tank(out[0]),
                    self.channels[0][1].out_of_tank(out[1]),
                ]
            } else {
                let mut pair = out;
                for (channel, sample) in pair.iter_mut().enumerate() {
                    let [low, high] = &mut self.cuts[channel];
                    *sample = Self::cut(low, slopes[0], false, *sample);
                    *sample = Self::cut(high, slopes[1], true, *sample);
                }
                pair
            };
            if drive > 0.0 {
                let gain = drive.mul_add(4.0, 1.0);
                toned = [
                    (toned[0] * gain).tanh() / gain,
                    (toned[1] * gain).tanh() / gain,
                ];
            }
            if shelved {
                for (channel, sample) in toned.iter_mut().enumerate() {
                    for filter in &mut self.shelves[channel] {
                        *sample = filter.process(*sample);
                    }
                }
            }
            if chorus_after {
                toned = self.chorus.process(toned, chorus, rate);
            }
            if post_on {
                toned = self.post.process(toned);
            }
            if noise_level > 0.0 {
                // ⛔ The amplifier's hum and hiss, gated by the tail as an
                // amplifier with a gate is: silence in, silence out.
                let gate =
                    (self.noise_gate.process(toned[0].abs().max(toned[1].abs())) * 30.0).min(1.0);
                self.hum_phase = (self.hum_phase + 60.0 / rate).fract();
                let hum = (self.hum_phase * core::f64::consts::TAU).sin()
                    + 0.4 * (self.hum_phase * 3.0 * core::f64::consts::TAU).sin();
                for sample in &mut toned {
                    let hiss = self.noise.bipolar();
                    *sample = (noise_level * gate).mul_add(0.5f64.mul_add(hum, hiss), *sample);
                }
            }
            let mut wet = widen(toned, spread * 2.0);
            if balance != 0.0 {
                // ⛔ Panned, and mono at either end.
                wet = widen(wet, 1.0 - balance.abs());
                wet = [wet[0] * balance_left, wet[1] * balance_right];
            }
            let output_gain = self.output_gain.advance();
            if output_gain != 1.0 {
                wet = [wet[0] * output_gain, wet[1] * output_gain];
            }
            let out = if return_law {
                // ⛔ A send's return: the plate rises first, and the dry only
                // falls past 70 %.
                let wet_gain = (mix / 0.7).min(1.0);
                let dry_gain = if mix <= 0.7 { 1.0 } else { (1.0 - mix) / 0.3 };
                [
                    wet[0].mul_add(wet_gain, dry[0] * dry_gain),
                    wet[1].mul_add(wet_gain, dry[1] * dry_gain),
                ]
            } else {
                [
                    mix.mul_add(wet[0] - dry[0], dry[0]),
                    mix.mul_add(wet[1] - dry[1], dry[1]),
                ]
            };
            out_peak = out_peak.max(out[0].abs()).max(out[1].abs());
            left[index] = out[0];
            right[index] = out[1];
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            self.readings = [
                self.cores[0].rt60() as f32,
                in_peak as f32,
                out_peak as f32,
                self.pull as f32,
                self.hold_level.value() as f32,
                0.0,
                0.0,
                0.0,
            ];
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::reverb::test_util::reverb;
    use crate::testing::{render, GATE_RATE};

    #[test]
    fn a_plates_bass_does_not_outlast_its_top() {
        // ⛔ **The one thing that separates a plate from a small hall**, and the
        // reason `Wavelyne Plate` sets its low-decay tilt to unity rather than leaving
        // `Wavelyne Reverb`'s. A plate that rings longer in the bass sounds like a room,
        // which is the emulation everybody has heard and nobody wants.
        let mut device = reverb("plate");
        device.set_param(plate::DECAY, 3.0);
        device.set_param(plate::MIX, 100.0);

        let tail_at = |device: &mut dyn StockDevice, hz: f64| -> f64 {
            let frames = 48_000;
            let mut input = vec![0.0_f64; frames];
            for (index, slot) in input.iter_mut().take(2_400).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * hz * index as f64 / GATE_RATE;
                *slot = 0.5 * phase.sin();
            }
            let output = render(device, &input, 128);
            output[24_000..]
                .iter()
                .map(|sample| sample * sample)
                .sum::<f64>()
                .sqrt()
        };

        let bass = tail_at(device.as_mut(), 120.0);
        let mut fresh = reverb("plate");
        fresh.set_param(plate::DECAY, 3.0);
        fresh.set_param(plate::MIX, 100.0);
        let top = tail_at(fresh.as_mut(), 2_000.0);
        assert!(
            bass < top * 4.0,
            "the bass tail was {bass:.5} against a top of {top:.5}"
        );
    }

    #[test]
    fn where_the_plate_is_struck_decides_which_side_hears_it_first() {
        // ⛔ **CRD15 — Driver Position did nothing**, because the tank's two
        // outputs were the sum and difference of the same two lines: both
        // sides heard both inputs identically, however unequally they were
        // fed. With every line tapped, a driver off to one side is a plate
        // that answers from that side first.
        let balance = |driver: f64| -> f64 {
            let mut plate = reverb("plate");
            plate.set_param(plate::DRIVER, driver);
            plate.set_param(plate::MIX, 100.0);
            plate.set_param(plate::PREDELAY, 0.0);
            let mut input = vec![0.0_f64; 20_000];
            input[10_000] = 1.0;
            let (left, right) = crate::testing::render_stereo(plate.as_mut(), &input, &input, 480);
            let energy = |lane: &[f64]| lane[10_000..14_800].iter().map(|s| s * s).sum::<f64>();
            level::power_to_db(energy(&left) / energy(&right))
        };
        let struck_left = balance(-1.0);
        let struck_right = balance(1.0);
        assert!(
            (struck_left - struck_right).abs() > 3.0,
            "moving the driver end to end moved the early balance from {struck_left:.2} to {struck_right:.2} dB"
        );
    }

    #[test]
    fn the_defaults_sound_as_they_did_before_the_flagship() {
        // ⛔⛔ An old project sounds as it was saved: every TASK-643 control
        // at its default is at rest and the first type is the old plate.
        crate::devices::reverb::test_util::assert_unchanged(
            "plate",
            &[],
            (1_047.617_700_007_742_8, 565.038_213_121_104_8),
            &[
                -0.157_827_149_554_010_5,
                -0.044_610_495_426_295_374,
                -0.199_357_845_189_587_27,
                0.035_612_438_681_774_52,
                0.071_013_709_689_340_43,
                -0.034_576_096_240_715_26,
                -0.002_288_864_938_588_141,
                -2.098_844_760_161_223_8e-5,
                0.002_025_013_401_133_226_4,
                0.000_158_007_903_313_694_94,
            ],
        );
    }

    /// A plate with `settings`, fully wet.
    fn wet(settings: &[(usize, f64)]) -> Box<dyn StockDevice> {
        let mut device = reverb("plate");
        device.set_param(plate::MIX, 100.0);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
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
    fn the_rt60_at_500_hz_is_the_decay_on_every_plate() {
        // ⛔⛔ **TASK-643's Verify, as the register's reference measures it: the
        // RT60 at 500 Hz within 5 % of the control**, on every type.
        let mut wrong = Vec::new();
        for (index, voice) in TYPES.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let mut device = wet(&[(PLATE_TYPE, index as f64), (plate::DECAY, 2.0)]);
            let measured = rt60_at(device.as_mut(), 500.0, 2.4);
            if (measured - 2.0).abs() / 2.0 >= 0.05 {
                wrong.push(format!("{} {measured:.3} s", voice.name));
            }
        }
        assert!(wrong.is_empty(), "a 2 s decay at 500 Hz rang: {wrong:?}");
        // ⚠ And across the widened range, on the classic plate.
        for decay in [0.5_f64, 8.0, 30.0] {
            let mut device = wet(&[(plate::DECAY, decay)]);
            let measured = rt60_at(device.as_mut(), 500.0, decay * 1.1);
            assert!(
                (measured - decay).abs() / decay < 0.05,
                "a {decay} s decay rang {measured:.3} s at 500 Hz"
            );
        }
    }

    #[test]
    fn the_highs_die_fastest_and_the_lows_bloom_on_a_long_decay() {
        // ⛔ The register's plate: every decay its own tone, highs always the
        // shortest, lows growing past the old ten seconds.
        let mut device = wet(&[(plate::DECAY, 30.0)]);
        let middle = rt60_at(device.as_mut(), 500.0, 24.0);
        let mut device = wet(&[(plate::DECAY, 30.0)]);
        let top = rt60_at(device.as_mut(), 6_000.0, 24.0);
        let mut device = wet(&[(plate::DECAY, 30.0)]);
        let bottom = rt60_at(device.as_mut(), 120.0, 30.0);
        assert!(
            top < middle * 0.8,
            "the top rang {top:.2} s against {middle:.2} s"
        );
        assert!(
            bottom > middle * 1.1,
            "the bass rang {bottom:.2} s against {middle:.2} s"
        );
    }

    #[test]
    fn the_damper_sets_each_plates_own_decay() {
        // ⛔ Eleven positions, the same one a different decay on each plate.
        let rt = |plate_type: f64, damper: f64| -> f64 {
            let mut device = wet(&[(PLATE_TYPE, plate_type), (DAMPER, damper)]);
            let _ = render(device.as_mut(), &[0.0; 512], 512);
            let mut readings = [0.0_f32; READINGS];
            assert!(device.readings(&mut readings));
            f64::from(readings[0])
        };
        assert!((rt(0.0, 1.0) - 1.0).abs() < 1e-3);
        assert!((rt(0.0, 11.0) - 5.4).abs() < 1e-3);
        assert!(rt(0.0, 6.0) > rt(0.0, 5.0));
        assert!(
            (rt(1.0, 6.0) - rt(0.0, 6.0)).abs() > 0.1,
            "two plates, one damper position"
        );
    }

    #[test]
    fn the_infinite_hold_never_fades_and_keeps_darkening() {
        let mut device = wet(&[(INFINITE, 1.0), (plate::DAMPING, 4.0)]);
        let mut noise = crate::rng::stream(31, "test/plate/infinite");
        let input: Vec<f64> = (0..24_000).map(|_| noise.bipolar() * 0.3).collect();
        let _ = render(device.as_mut(), &input, 512);
        let second = GATE_RATE as usize;
        let mut low = Svf::new(Band::low_pass(150.0, 0.707), GATE_RATE);
        let mut high = Svf::new(Band::high_pass(6_000.0, 0.707), GATE_RATE);
        let mut lows = [0.0_f64; 4];
        let mut highs = [0.0_f64; 4];
        let output = render(device.as_mut(), &vec![0.0; second * 4], 512);
        for (at, sample) in output.iter().enumerate() {
            let l = low.process(*sample);
            let h = high.process(*sample);
            lows[at / second] += l * l;
            highs[at / second] += h * h;
        }
        let body = 10.0 * (lows[3] / lows[1]).log10();
        assert!(body.abs() < 1.5, "the body moved {body:.2} dB: {lows:?}");
        assert!(highs[3] < highs[0] * 0.01, "the top held: {highs:?}");
        // ⚠ And new input adds to it without running away.
        let more: Vec<f64> = (0..second * 3).map(|_| noise.bipolar() * 0.5).collect();
        let loud = render(device.as_mut(), &more, 512);
        assert!(loud.iter().all(|s| s.is_finite() && s.abs() < 8.0));
    }

    #[test]
    fn the_auto_decay_pulls_the_decay_short_under_the_input_and_lets_it_go() {
        let mut device = wet(&[
            (plate::DECAY, 4.0),
            (AUTO_DECAY, 1.0),
            (THRESHOLD, -30.0),
            (TARGET_DECAY, 0.5),
            (RECOVERY, 50.0),
        ]);
        let tone: Vec<f64> = (0..9_600)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / GATE_RATE;
                0.5 * (core::f64::consts::TAU * 300.0 * t).sin()
            })
            .collect();
        let _ = render(device.as_mut(), &tone, 512);
        let mut readings = [0.0_f32; READINGS];
        assert!(device.readings(&mut readings));
        assert!(
            (f64::from(readings[0]) - 0.5).abs() < 0.05,
            "under the input: {}",
            readings[0]
        );
        let _ = render(device.as_mut(), &vec![0.0; 24_000], 512);
        assert!(device.readings(&mut readings));
        assert!(
            (f64::from(readings[0]) - 4.0).abs() < 0.05,
            "after it: {}",
            readings[0]
        );
    }

    #[test]
    fn twin_plates_keep_the_image_and_mono_spreads_it() {
        let sides = |inputs: f64| -> (f64, f64) {
            let mut device = wet(&[(INPUTS, inputs), (plate::PICKUP_SPREAD, 50.0)]);
            let mut left = vec![0.0_f64; 24_000];
            left[0] = 1.0;
            let right = vec![0.0_f64; 24_000];
            let (l, r) = crate::testing::render_stereo(device.as_mut(), &left, &right, 512);
            (
                l.iter().map(|s| s * s).sum::<f64>(),
                r.iter().map(|s| s * s).sum::<f64>(),
            )
        };
        let (twin_left, twin_right) = sides(2.0);
        assert!(
            twin_right < twin_left * 0.01,
            "twin: {twin_left:e} left, {twin_right:e} right"
        );
        let (mono_left, mono_right) = sides(0.0);
        assert!(
            mono_right > mono_left * 0.1,
            "mono: {mono_left:e} left, {mono_right:e} right"
        );
    }

    #[test]
    fn the_return_law_keeps_the_dry_whole_below_seventy() {
        let mut device = reverb("plate");
        device.set_param(MIX_LAW, 1.0);
        device.set_param(plate::MIX, 50.0);
        device.set_param(plate::PREDELAY, 200.0);
        device.settle();
        let mut input = vec![0.0_f64; 4_800];
        input[100] = 0.5;
        let output = render(device.as_mut(), &input, 512);
        // ⚠ Before the plate answers (200 ms of pre-delay), only the dry.
        assert!(
            (output[100] - 0.5).abs() < 1e-9,
            "the dry at 50 % read {}",
            output[100]
        );
    }

    #[test]
    fn each_input_stage_colours_its_own_way() {
        // ⛔ Tube: even harmonics; solid state: the peaks held down; clean:
        // neither.
        let second_harmonic = |preamp: f64| -> f64 {
            let mut device = reverb("plate");
            device.set_param(PREAMP, preamp);
            device.set_param(plate::MIX, 100.0);
            device.set_param(plate::PREDELAY, 0.0);
            device.set_param(INPUT, 12.0);
            device.settle();
            let tone: Vec<f64> = (0..48_000)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = n as f64 / GATE_RATE;
                    0.5 * (core::f64::consts::TAU * 200.0 * t).sin()
                })
                .collect();
            let out = render(device.as_mut(), &tone, 512);
            crate::testing::magnitude_at(&out[24_000..], 400.0, GATE_RATE)
                / crate::testing::magnitude_at(&out[24_000..], 200.0, GATE_RATE).max(1e-12)
        };
        let clean = second_harmonic(0.0);
        let tube = second_harmonic(1.0);
        assert!(tube > clean * 10.0, "tube {tube:e} against clean {clean:e}");
    }

    /// The plate's answer to a click, fully wet and with the sheet held still,
    /// at `settings`.
    fn still_answer(settings: &[(usize, f64)]) -> Vec<f64> {
        let mut device = reverb("plate");
        device.set_param(plate::MIX, 100.0);
        device.set_param(plate::MODULATION, 0.0);
        device.set_param(plate::PREDELAY, 0.0);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        let mut input = vec![0.0_f64; 24_000];
        input[0] = 1.0;
        render(device.as_mut(), &input, 512)
    }

    #[test]
    fn the_third_band_is_heard_where_it_is_set() {
        // ⛔ The output EQ has three bands: the third, 18 dB down at 8 kHz,
        // takes 18 dB off the tail there and leaves 1 kHz alone.
        let flat = still_answer(&[(POST_EQ, 1.0)]);
        let cut = still_answer(&[
            (POST_EQ, 1.0),
            (BAND3_FREQUENCY, 8_000.0),
            (BAND3_FREQUENCY + 1, -18.0),
            (BAND3_FREQUENCY + 2, 1.0),
        ]);
        let db = |hz: f64| {
            let at = |answer: &[f64]| crate::testing::magnitude_at(answer, hz, GATE_RATE);
            20.0 * (at(&cut) / at(&flat)).log10()
        };
        assert!(
            (db(8_000.0) - -18.0).abs() < 1.5,
            "8 kHz moved {:.2} dB",
            db(8_000.0)
        );
        assert!(db(1_000.0).abs() < 1.0, "1 kHz moved {:.2} dB", db(1_000.0));
    }

    #[test]
    fn the_chorus_sits_before_the_sheet_or_after_it() {
        // ⛔ The chorus is a wandering copy, 9 to 15 ms late, mixed in. After
        // the sheet what it adds is the plate's own tail, moved; before it,
        // the sheet hears the chorused input. Each is heard, and they differ.
        let plain = still_answer(&[]);
        let after = still_answer(&[(CHORUS, 100.0), (CHORUS_POSITION, 1.0)]);
        let before = still_answer(&[(CHORUS, 100.0), (CHORUS_POSITION, 0.0)]);
        assert!(after != plain, "the chorus after the sheet was silent");
        assert!(before != plain, "the chorus before the sheet was silent");
        assert!(before != after, "before and after are the same place");
        // ⚠ After the sheet the addition IS the tail, late: it lines up with
        // the plain tail best at a lag inside the chorus's 9 to 15 ms.
        let added: Vec<f64> = after.iter().zip(&plain).map(|(a, p)| a - p).collect();
        let likeness = |lag: usize| -> f64 {
            added[lag..]
                .iter()
                .zip(&plain)
                .map(|(a, p)| a * p)
                .sum::<f64>()
        };
        let best = (0..=1_200)
            .max_by(|a, b| likeness(*a).total_cmp(&likeness(*b)))
            .expect("lags to try");
        assert!(
            (432..=720).contains(&best),
            "the copy lined up at {best} samples"
        );
    }

    #[test]
    fn the_types_are_the_registrys_and_steel_is_the_old_plate() {
        let spec = crate::registry::find("plate").expect("on the roster");
        let names = spec.params[PLATE_TYPE].choices;
        assert_eq!(names.len(), TYPES.len());
        for (voice, name) in TYPES.iter().zip(names) {
            assert_eq!(voice.name, *name);
        }
        assert_eq!(TYPES[0], STEEL);
        for (first, a) in TYPES.iter().enumerate() {
            for b in TYPES.iter().skip(first + 1) {
                let same = PlateVoice { name: "", ..*a } == PlateVoice { name: "", ..*b };
                assert!(!same, "{} and {} are the same plate", a.name, b.name);
            }
        }
    }
}
