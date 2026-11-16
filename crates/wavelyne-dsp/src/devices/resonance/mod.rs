//! ⛔⛔ **`Wavelyne Resonance` — one device, two modes** (TASK-631, TASK-632; PRD § 6's M12
//! FRs; `build-prompts-guide.md` § F-42).
//!
//! - **Smooth** ([`smooth`]) finds resonances — peaks that stand above the sound's own smoothed
//!   spectral envelope — and cuts each one only while it rings.
//! - **Balance** ([`balance`]) reads the sound through a model of hearing (critical bands, a
//!   spreading function, specific loudness) and raises what is masked and lowers what
//!   dominates, holding the output's loudness where the input's was.
//!
//! Both are DSP, with nothing trained.
//!
//! ## The signal path
//!
//! The input (its **Input** gain) is coded as **Left/Right** or **Mid/Side** and goes through a
//! short-time Fourier transform per channel ([`crate::stft`]: a Hann window applied in and out,
//! weighted overlap-add; the two channels share one complex FFT each way, `Stft::analyse_pair`,
//! at half the cost). Each frame, what the device listens to — the input, or another track's
//! audio on its **Sidechain** — is read per bin, its two channels blended by **Stereo Link**;
//! the mode works out a real gain per bin; the gains, leaned between the channels by **Stereo
//! Lean**, multiply the input's spectrum, and the frame goes back to time. **Makeup** lifts the
//! processed signal, **Mix** blends it against the input delayed by exactly the latency, **Delta
//! Listen** plays only what was taken away, **Listen** plays what detection hears, **Output** is
//! the last gain and **Bypass** crossfades to the input itself, latency-matched, with the
//! processing still running. A node of the sensitivity curve ([`curve`]) can be listened to
//! alone: what is removed in its region, or the dry signal there.
//!
//! ## ⛔ Latency, declared
//!
//! One whole frame of the transform: **Quality**'s Low Latency, Normal or Precise (256, 2 048 or
//! 4 096 samples at 44.1 and 48 kHz, twice at 88.2 and 96, four times at 176.4 and 192 — the
//! same resolution in hertz at every rate). ⛔ None is zero: the design-arounds D2 and D3 forbid
//! a zero-latency Balance and every minimum-phase route to a zero-latency Smooth, so low latency
//! is a shorter transform at the full rate. **Update Rate** moves how often the gains move (an
//! eighth or a sixteenth of a frame, or every other quarter in Eco), never the latency.

// ⚠ The per-bin loops walk several arrays (the spectrum, the gains, the tables) by the one bin
// index, which an iterator would only hide — as `devices::sub`'s do.
#![allow(clippy::needless_range_loop)]

pub mod balance;
pub mod curve;
pub mod smooth;
#[cfg(test)]
mod tests;

use crate::complex::Complex;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::filter::{flush_denormal, Band};
use crate::stft::Stft;

use balance::{Balance, Layout};
use curve::{Curve, Listen};
use smooth::Smooth;

/// `Wavelyne Resonance`'s control indices, in panel order.
pub(crate) mod controls {
    /// Smooth or Balance.
    pub(crate) const MODE: usize = 0;
    /// Smooth: how much of a resonance's rise is cut, %.
    pub(crate) const AMOUNT: usize = 1;
    /// Smooth: how narrow a cut is, %.
    pub(crate) const PRECISION: usize = 2;
    /// Smooth: how far a resonance must stand out before it is cut, dB.
    pub(crate) const PROMINENCE: usize = 3;
    /// Balance: how far masked bands are raised, %.
    pub(crate) const UNMASK: usize = 4;
    /// Balance: how far dominant bands are lowered, %.
    pub(crate) const SUBDUE: usize = 5;
    /// The processed against the input, %.
    pub(crate) const MIX: usize = 6;
    /// The processed signal's gain, ahead of the mix, dB.
    pub(crate) const MAKEUP: usize = 7;
    /// Smooth: how fast a cut deepens, ms.
    pub(crate) const ATTACK: usize = 8;
    /// Smooth: how fast it lets go, ms.
    pub(crate) const RELEASE: usize = 9;
    /// The deepest cut (Smooth) or the most a band moves (Balance), dB.
    pub(crate) const RANGE: usize = 10;
    /// Smooth: Precision and Prominence moved together, %.
    pub(crate) const FOCUS: usize = 11;
    /// Smooth: Gentle or Firm.
    pub(crate) const CHARACTER: usize = 12;
    /// Smooth: Precision leaned between the lows and the highs, %.
    pub(crate) const PRECISION_TILT: usize = 13;
    /// Smooth: Attack leaned between the lows and the highs, %.
    pub(crate) const ATTACK_TILT: usize = 14;
    /// Smooth: Release leaned between the lows and the highs, %.
    pub(crate) const RELEASE_TILT: usize = 15;
    /// Balance: the unmasking leaned toward the lows or the highs, %.
    pub(crate) const SPECTRAL_LEAN: usize = 16;
    /// Balance: hearing the sound louder or quieter, dB.
    pub(crate) const LISTENING_LEVEL: usize = 17;
    /// Balance: the line between raising and lowering, %.
    pub(crate) const LIFT_SHARE: usize = 18;
    /// Balance: where Unmask and Subdue start, Hz.
    pub(crate) const LOW_FREQUENCY: usize = 19;
    /// Balance: where they stop, Hz.
    pub(crate) const HIGH_FREQUENCY: usize = 20;
    /// Left/Right or Mid/Side.
    pub(crate) const PROCESSING: usize = 21;
    /// One detector for both channels (100 %) or one each (0 %).
    pub(crate) const STEREO_LINK: usize = 22;
    /// The processing leaned toward the first or the second channel, %.
    pub(crate) const STEREO_LEAN: usize = 23;
    /// Whether a key routed to the device drives detection.
    pub(crate) const SIDECHAIN: usize = 24;
    /// Off, or Sidechain: hear what detection hears.
    pub(crate) const LISTEN: usize = 25;
    /// Low Latency, Normal or Precise.
    pub(crate) const QUALITY: usize = 26;
    /// Eco, Normal, High or Ultra.
    pub(crate) const UPDATE_RATE: usize = 27;
    /// Only what was taken away.
    pub(crate) const DELTA: usize = 28;
    /// The first gain, dB.
    pub(crate) const INPUT: usize = 29;
    /// The last gain, dB.
    pub(crate) const OUTPUT: usize = 30;
    /// The input itself, latency-matched, the processing still running.
    pub(crate) const BYPASS: usize = 31;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = BYPASS + 1;
}

/// ⛔⛔ **THE DEVICE AS THE MIXER STRIP'S TAME RUNS IT** — TASK-867 (the owner, 2026-11-14:
/// *"tame - resonator for harsh frequencies"*): this device in its **Smooth** mode, at its
/// defaults, cutting as much of a ringing resonance as the strip's knob says — its whole
/// travel is Amount from nothing to 100 %. ⚠ The Mix stays all the way in: the strip fades
/// the device in and out against its own dry side, as late as the device is
/// (`StripFx::tame_block`).
pub(crate) fn strip_voicing(tame: f64) -> [(usize, f64); 2] {
    [
        (controls::MODE, 0.0),
        (controls::AMOUNT, 100.0 * tame.clamp(0.0, 1.0)),
    ]
}

/// ⛔⛔ **WHERE EACH OF RESONANCE'S READINGS SITS** in the eight [`StockDevice::readings`] hands
/// over — the one place their order is written, for the face (TASK-635) to read by name.
pub mod reading {
    /// The deepest cut now, dB (0 or less): Smooth's deepest bin, Balance's deepest band.
    pub const CUT_DB: usize = 0;
    /// Where it sits, Hz.
    pub const CUT_HZ: usize = 1;
    /// Balance: the largest raise now, dB (0 or more).
    pub const RAISE_DB: usize = 2;
    /// Balance: −1 … +1, how much more of the spectrum is raised than lowered.
    pub const COVERAGE: usize = 3;
    /// How far the output's perceived brightness has moved from the input's, Bark (the centre
    /// of its specific loudness; above zero is brighter).
    pub const BRIGHTNESS: usize = 4;
    /// The key's peak, dBFS (−120 when no key is heard).
    pub const KEY_DB: usize = 5;
    /// The input's peak, dBFS.
    pub const INPUT_DB: usize = 6;
    /// The output's peak, dBFS.
    pub const OUTPUT_DB: usize = 7;
}

/// ⛔ **The three frames, at 48 kHz**: Low Latency, Normal, Precise.
pub const BASE_FRAMES: [usize; 3] = [256, 2_048, 4_096];

/// ⛔ **Update Rate's overlaps** (Eco, Normal, High, Ultra): Eco is Normal's with detection
/// every other frame.
const OVERLAPS: [usize; 4] = [4, 4, 8, 16];

/// The meters' fall, seconds.
const METER_FALL_S: f64 = 0.3;
/// How long detection's power is averaged in Gentle, Firm and Balance, seconds.
const HEAR_GENTLE_S: f64 = 0.06;
/// Firm's: quicker, as a keyed effect needs.
const HEAR_FIRM_S: f64 = 0.015;
/// Balance's.
const HEAR_BALANCE_S: f64 = 0.03;
/// How long the input's own power is averaged for the loudness hold, seconds.
const MAIN_S: f64 = 0.03;
/// How long Balance's band gains take to move, seconds.
const BALANCE_GLIDE_S: f64 = 0.06;
/// Gentle's knee, dB.
const GENTLE_KNEE_DB: f64 = 4.0;
/// Firm's knee, dB.
const FIRM_KNEE_DB: f64 = 1.5;
/// How far Focus moves Prominence at ±100 %, dB.
const FOCUS_SPAN_DB: f64 = 6.0;

/// ⛔ **The frames at `rate`** — [`BASE_FRAMES`] scaled by the power of two nearest the rate's
/// ratio to 48 kHz, so a bin is about as many hertz wide at every rate.
#[must_use]
pub fn frames_at(rate: f64) -> [usize; 3] {
    let ratio = (rate / 48_000.0).max(1e-3);
    #[allow(clippy::cast_possible_truncation)]
    let octaves = ratio.log2().round() as i32;
    BASE_FRAMES.map(|frame| {
        let scaled = if octaves >= 0 {
            frame << octaves.min(4)
        } else {
            frame >> (-octaves).min(4)
        };
        scaled.max(64)
    })
}

/// ⛔ **How much of something leaned by `lean` (−1 … +1) reaches `channel`**: the first channel
/// keeps all of it from −1 to 0 and loses it toward +1; the second the mirror.
#[must_use]
pub fn lean_reach(lean: f64, channel: usize) -> f64 {
    let lean = lean.clamp(-1.0, 1.0);
    if channel == 0 {
        (1.0 - lean).min(1.0)
    } else {
        (1.0 + lean).min(1.0)
    }
}

/// ⛔ Where `hz` sits between the lows (−1, at 500 Hz and below) and the highs (+1, at 2 kHz and
/// above) — the slope every Tilt leans along.
#[must_use]
pub fn tilt_side(hz: f64) -> f64 {
    (hz.max(1.0) / 1_000.0).log2().clamp(-1.0, 1.0)
}

/// `value`, or silence when it is not a number.
fn clean(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// ⛔ **What the controls ask for, worked once when one moves** — never per sample.
#[derive(Clone, Copy, Debug)]
struct Derived {
    /// Balance rather than Smooth.
    balance: bool,
    /// Smooth's settings.
    smooth: smooth::Settings,
    /// Balance's.
    balance_settings: balance::Settings,
    /// Each channel's share of Balance's moves, from Stereo Lean.
    balance_reach: [f64; 2],
    /// Stereo Link, 0 … 1.
    link: f64,
    /// Mid/Side rather than Left/Right.
    mid_side: bool,
    /// A routed key drives detection.
    sidechain: bool,
    /// Eco: detection every other frame.
    eco: bool,
    /// How long detection's power is averaged, seconds.
    hear_s: f64,
}

/// ⛔ The inputs of the per-bin windows and the per-bin times, kept to tell when they move.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shaping {
    /// Precision with Focus, 0 … 1.
    precision: f64,
    /// Precision Tilt, −1 … 1.
    precision_tilt: f64,
    /// Attack, Release (ms), their tilts, and the hop they are counted in.
    times: [f64; 5],
}

/// `Wavelyne Resonance`.
pub(crate) struct Resonance {
    params: Params,
    rate: f64,
    /// The three frames at this rate.
    frames: [usize; 3],
    /// Which of them Quality picks.
    active: usize,
    /// Each channel's transform at each frame.
    main: [[Stft; 3]; CHANNELS],
    /// The key's, read only.
    key: [[Stft; 3]; CHANNELS],
    /// The input after Input, delayed by the latency: Mix's and Delta's other side.
    dry: [DryPath; CHANNELS],
    /// The input as it came, delayed by the latency: Bypass.
    raw: [DryPath; CHANNELS],
    /// The key, delayed by the latency: Listen.
    key_line: [DryPath; CHANNELS],
    /// ⛔ What detection hears, time-smoothed and calibrated, per channel and bin.
    heard: [Vec<f64>; CHANNELS],
    /// The input's own power, time-smoothed, per channel and bin: the loudness hold, the meters.
    main_power: [Vec<f64>; CHANNELS],
    /// Scratch: this frame's raw detection power, per channel.
    fresh: [Vec<f64>; CHANNELS],
    /// This frame's gain per bin, per channel.
    gains: [Vec<f64>; CHANNELS],
    smooth: Smooth,
    balance: [Balance; CHANNELS],
    layout: Layout,
    /// Each bin's frequency, Hz.
    hz: Vec<f64>,
    /// Each bin's BS.1770 K-weighting, as power.
    kweight: Vec<f64>,
    /// The sensitivity curve per channel and bin, dB.
    curve_db: [Vec<f64>; CHANNELS],
    /// The listened node's region per bin, 0 … 1.
    region: Vec<f64>,
    /// The sensitivity curve as drawn.
    curve: Curve,
    /// The node being listened to, if any.
    listening: Listen,
    derived: Derived,
    /// The shaping the tables were last worked for (`None`: never, or the frame moved).
    shaped: Option<Shaping>,
    /// The curve tables need drawing again.
    curve_dirty: bool,
    /// A control moved since the last block.
    dirty: bool,
    /// Frames since the last reset, for Eco's every other one.
    counted: u64,
    input: Smoothed,
    output: Smoothed,
    makeup: Smoothed,
    mix: Smoothed,
    delta: Smoothed,
    listen: Smoothed,
    bypass: Smoothed,
    meter_pole: f64,
    input_peak: f64,
    output_peak: f64,
    key_peak: f64,
    /// The last frame's readings: deepest cut and where, largest raise, coverage, brightness.
    cut_db: f64,
    cut_hz: f64,
    raise_db: f64,
    coverage: f64,
    brightness: f64,
}

impl Resonance {
    /// A new one at its defaults, prepared at 48 kHz.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let rate = 48_000.0;
        let frames = frames_at(rate);
        let params = Params::new(spec);
        let derived = Self::derive(&params);
        let mut device = Self {
            params,
            rate,
            frames,
            active: 1,
            main: core::array::from_fn(|_| core::array::from_fn(|q| Stft::with_frame(frames[q]))),
            key: core::array::from_fn(|_| core::array::from_fn(|q| Stft::with_frame(frames[q]))),
            dry: core::array::from_fn(|_| DryPath::default()),
            raw: core::array::from_fn(|_| DryPath::default()),
            key_line: core::array::from_fn(|_| DryPath::default()),
            heard: core::array::from_fn(|_| Vec::new()),
            main_power: core::array::from_fn(|_| Vec::new()),
            fresh: core::array::from_fn(|_| Vec::new()),
            gains: core::array::from_fn(|_| Vec::new()),
            smooth: Smooth::with_capacity(0),
            balance: core::array::from_fn(|_| Balance::default()),
            layout: Layout::with_capacity(0),
            hz: Vec::new(),
            kweight: Vec::new(),
            curve_db: core::array::from_fn(|_| Vec::new()),
            region: Vec::new(),
            curve: Curve::default(),
            listening: Listen::Off,
            derived,
            shaped: None,
            curve_dirty: true,
            dirty: true,
            counted: 0,
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            makeup: Smoothed::glide(1.0),
            mix: Smoothed::glide(1.0),
            delta: Smoothed::glide(0.0),
            listen: Smoothed::glide(0.0),
            bypass: Smoothed::glide(0.0),
            meter_pole: 0.0,
            input_peak: 0.0,
            output_peak: 0.0,
            key_peak: 0.0,
            cut_db: 0.0,
            cut_hz: 0.0,
            raise_db: 0.0,
            coverage: 0.0,
            brightness: 0.0,
        };
        device.prepare(rate, 512);
        device
    }

    /// ⛔ **The controls, worked.** ⚠ Balance's settings evaluate the equal-loudness contours,
    /// so this runs when a control moves, never per sample.
    fn derive(params: &Params) -> Derived {
        use controls as c;
        let percent = |index: usize| params.get(index) / 100.0;
        let lean = percent(c::STEREO_LEAN);
        let focus = percent(c::FOCUS);
        let firm = params.index_at(c::CHARACTER) == 1;
        let balance = params.index_at(c::MODE) == 1;
        let amount = percent(c::AMOUNT);
        Derived {
            balance,
            smooth: smooth::Settings {
                amount: [amount * lean_reach(lean, 0), amount * lean_reach(lean, 1)],
                prominence_db: focus
                    .mul_add(FOCUS_SPAN_DB, params.get(c::PROMINENCE))
                    .max(0.0),
                knee_db: if firm { FIRM_KNEE_DB } else { GENTLE_KNEE_DB },
                firm,
                range_db: params.get(c::RANGE),
                five_bins: params.index_at(c::QUALITY) != 0,
            },
            balance_settings: balance::Settings::new(
                percent(c::UNMASK),
                percent(c::SUBDUE),
                percent(c::SPECTRAL_LEAN),
                percent(c::LIFT_SHARE),
                params.get(c::RANGE),
                params.get(c::LOW_FREQUENCY),
                params.get(c::HIGH_FREQUENCY),
                params.get(c::LISTENING_LEVEL),
            ),
            balance_reach: [lean_reach(lean, 0), lean_reach(lean, 1)],
            link: percent(c::STEREO_LINK),
            mid_side: params.index_at(c::PROCESSING) == 1,
            sidechain: params.on(c::SIDECHAIN),
            eco: params.index_at(c::UPDATE_RATE) == 0,
            hear_s: if balance {
                HEAR_BALANCE_S
            } else if firm {
                HEAR_FIRM_S
            } else {
                HEAR_GENTLE_S
            },
        }
    }

    /// The shaping the per-bin tables are worked from, as the controls stand.
    fn shaping(&self) -> Shaping {
        use controls as c;
        let precision = (self.params.get(c::PRECISION) + 0.5 * self.params.get(c::FOCUS)) / 100.0;
        #[allow(clippy::cast_precision_loss)]
        let hop = self.main[0][self.active].hop() as f64;
        Shaping {
            precision: precision.clamp(0.0, 1.0),
            precision_tilt: self.params.get(c::PRECISION_TILT) / 100.0,
            times: [
                self.params.get(c::ATTACK),
                self.params.get(c::RELEASE),
                self.params.get(c::ATTACK_TILT) / 100.0,
                self.params.get(c::RELEASE_TILT) / 100.0,
                hop,
            ],
        }
    }

    /// The bins of the active frame.
    fn bins(&self) -> usize {
        self.frames[self.active] / 2 + 1
    }

    /// ⛔ **A control moved: everything it touches, once, at the top of the next block** (and
    /// at once for `jump`, a rebuild). Nothing allocated.
    fn apply_controls(&mut self, jump: bool) {
        use controls as c;
        let was_balance = self.derived.balance;
        self.derived = Self::derive(&self.params);
        // ⚠ A mode switched starts from no gain: the other mode's cuts, held since it last ran,
        // are not this one's to release.
        if self.derived.balance != was_balance {
            self.smooth.reset();
            for balance in &mut self.balance {
                balance.reset();
            }
        }
        let db = |index: usize| crate::level::from_db(self.params.get(index));
        let aims = [
            db(c::INPUT),
            db(c::OUTPUT),
            db(c::MAKEUP),
            self.params.get(c::MIX) / 100.0,
            if self.params.on(c::DELTA) { 1.0 } else { 0.0 },
            if self.params.on(c::LISTEN) { 1.0 } else { 0.0 },
            if self.params.on(c::BYPASS) { 1.0 } else { 0.0 },
        ];
        for (smoothed, aim) in self.smoothed().into_iter().zip(aims) {
            if jump {
                smoothed.jump(aim);
            } else {
                smoothed.set(aim);
            }
        }
        if self.shaping()
            != self.shaped.unwrap_or(Shaping {
                precision: f64::NAN,
                precision_tilt: 0.0,
                times: [0.0; 5],
            })
        {
            self.shape_tables();
        }
        if self.curve_dirty {
            self.draw_curve();
        }
        self.dirty = false;
    }

    /// Every smoothed control, in the order `apply_controls` aims them.
    fn smoothed(&mut self) -> [&mut Smoothed; 7] {
        [
            &mut self.input,
            &mut self.output,
            &mut self.makeup,
            &mut self.mix,
            &mut self.delta,
            &mut self.listen,
            &mut self.bypass,
        ]
    }

    /// ⛔ **The tables a frame size decides**: each bin's frequency and K-weighting and
    /// Balance's bands. ⚠ The audio thread calls it when Quality moves: nothing allocated.
    fn lay_out(&mut self) {
        let frame = self.frames[self.active];
        let bins = self.bins().min(self.hz.len());
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = self.rate / frame as f64;
        let shelf = Band::high_shelf(1_681.97, 0.707_2, 4.0);
        let high_pass = Band::high_pass(38.13, 0.500_3);
        for bin in 0..bins {
            #[allow(clippy::cast_precision_loss)]
            let hz = bin as f64 * bin_hz;
            self.hz[bin] = hz;
            self.kweight[bin] = (shelf.response_at(hz, self.rate)
                * high_pass.response_at(hz, self.rate))
            .norm_sqr();
        }
        self.layout.lay(bins, bin_hz);
        self.shaped = None;
        self.curve_dirty = true;
        let latency = frame;
        for path in self
            .dry
            .iter_mut()
            .chain(self.raw.iter_mut())
            .chain(self.key_line.iter_mut())
        {
            path.set_delay(latency);
        }
    }

    /// ⛔ **Each bin's windows (Precision) and times (Attack, Release)**, and the shaping they
    /// were worked from. Nothing allocated.
    fn shape_tables(&mut self) {
        let shaping = self.shaping();
        let bins = self.bins().min(self.hz.len());
        let p = shaping.precision;
        #[allow(clippy::cast_precision_loss)]
        let hop_s = shaping.times[4] / self.rate;
        let [attack_ms, release_ms, attack_tilt, release_tilt, _] = shaping.times;
        // ⚠ Low Latency's coarse bins get an envelope twice as wide (see the constant).
        let envelope_half = if self.active == 0 {
            2.0 * smooth::ENVELOPE_HALF_OCTAVES
        } else {
            smooth::ENVELOPE_HALF_OCTAVES
        };
        let span = |bin: usize, half_octaves: f64, least: usize| -> (usize, usize) {
            #[allow(clippy::cast_precision_loss)]
            let at = bin as f64;
            let reach = half_octaves.exp2();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (low, high) = (
                (at / reach).round().max(1.0) as usize,
                (at * reach).round() as usize,
            );
            let low = low.min(bin.saturating_sub(least)).max(1);
            let high = high.max(bin + least).min(bins - 1);
            (low.min(bin), high.max(bin))
        };
        for bin in 0..bins {
            if bin == 0 {
                self.smooth.envelope_span[0] = (0, 0);
                self.smooth.spread_span[0] = (0, 0);
                self.smooth.attack[0] = 1.0;
                self.smooth.release[0] = 1.0;
                continue;
            }
            let hz = self.hz[bin];
            let side = tilt_side(hz);
            let width = (-shaping.precision_tilt * side).exp2();
            let spread = smooth::SPREAD_HALF_OCTAVES * (1.0 - p) * (1.0 - p) * width;
            self.smooth.envelope_span[bin] = span(bin, envelope_half, 3);
            self.smooth.spread_span[bin] = span(bin, spread, 0);
            // ⛔ Attack quicker at the top, as an ear expects: √(1 kHz / f), held to ×½ … ×2.
            let quicker = (1_000.0 / hz).sqrt().clamp(0.5, 2.0);
            let attack_s = attack_ms / 1_000.0 * quicker * (-attack_tilt * side).exp2();
            let release_s = release_ms / 1_000.0 * (-release_tilt * side).exp2();
            self.smooth.attack[bin] = 1.0 - (-hop_s / attack_s.max(1e-6)).exp();
            self.smooth.release[bin] = 1.0 - (-hop_s / release_s.max(1e-6)).exp();
        }
        self.shaped = Some(shaping);
    }

    /// ⛔ **The sensitivity curve per bin and channel, and the listened node's region.**
    fn draw_curve(&mut self) {
        let bins = self.bins().min(self.hz.len());
        let listening = self.curve.listening();
        self.listening = listening.map_or(Listen::Off, |node| node.listen);
        for bin in 0..bins {
            let hz = self.hz[bin].max(1.0);
            for channel in 0..CHANNELS {
                self.curve_db[channel][bin] = self.curve.db_at(hz, self.rate, channel);
            }
            self.region[bin] = listening.map_or(0.0, |node| node.region_at(hz, self.rate));
        }
        self.curve_dirty = false;
    }

    /// ⛔ **Empty every per-bin state and every transform**, keeping the tables.
    fn clear(&mut self) {
        for lanes in self.main.iter_mut().chain(self.key.iter_mut()) {
            for stft in lanes {
                stft.reset();
            }
        }
        for channel in 0..CHANNELS {
            self.heard[channel].fill(0.0);
            self.main_power[channel].fill(0.0);
            self.gains[channel].fill(1.0);
            self.balance[channel].reset();
        }
        self.smooth.reset();
        self.counted = 0;
    }

    /// ⛔ **Quality moved**: another frame, its latency, its tables. ⚠ The transforms start
    /// empty, so the sound restarts a frame later — as a rebuilt device would.
    fn select(&mut self, quality: usize) {
        let quality = quality.min(2);
        if quality == self.active {
            return;
        }
        self.active = quality;
        self.clear();
        for path in self
            .dry
            .iter_mut()
            .chain(self.raw.iter_mut())
            .chain(self.key_line.iter_mut())
        {
            path.reset();
        }
        self.lay_out();
    }

    /// ⛔ **Update Rate moved**: every transform's overlap, and the times counted in hops.
    fn reoverlap(&mut self) {
        let overlap = OVERLAPS[self.params.index_at(controls::UPDATE_RATE).min(3)];
        for lanes in self.main.iter_mut().chain(self.key.iter_mut()) {
            for stft in lanes {
                stft.set_overlap(overlap);
            }
        }
        self.clear();
        self.shaped = None;
    }

    /// ⛔⛔ **One frame**: listen, work out the gains, apply them, back to time.
    #[allow(clippy::too_many_lines)]
    fn frame(&mut self, keyed: bool) {
        let active = self.active;
        let frame = self.frames[active];
        let bins = (frame / 2 + 1).min(self.hz.len());
        #[allow(clippy::cast_precision_loss)]
        let (calibration, bin_hz) = ((4.0 / frame as f64).powi(2), self.rate / frame as f64);
        let derived = self.derived;
        #[allow(clippy::cast_precision_loss)]
        let hop = self.main[0][active].hop() as f64;
        let ease = |seconds: f64| 1.0 - (-hop / (seconds * self.rate)).exp();
        let (hear_step, main_step, glide_step) =
            (ease(derived.hear_s), ease(MAIN_S), ease(BALANCE_GLIDE_S));
        let detect_now = !derived.eco || self.counted.is_multiple_of(2);
        self.counted = self.counted.wrapping_add(1);

        let Self {
            main,
            key,
            heard,
            main_power,
            fresh,
            gains,
            smooth,
            balance,
            layout,
            kweight,
            curve_db,
            region,
            listening,
            ..
        } = self;
        // ⛔ The two channels through ONE complex transform each way (`Stft::analyse_pair`):
        // half the FFTs, the same spectra.
        let [main_a, main_b] = main;
        let (lane_a, lane_b) = (&mut main_a[active], &mut main_b[active]);
        if !Stft::analyse_pair(lane_a, lane_b) {
            let _ = lane_a.analyse();
            let _ = lane_b.analyse();
        }
        let spectra: [&mut [Complex]; CHANNELS] = [lane_a.spectrum_mut(), lane_b.spectrum_mut()];
        if keyed {
            let [key_a, key_b] = key;
            let (key_a, key_b) = (&mut key_a[active], &mut key_b[active]);
            if !Stft::analyse_pair(key_a, key_b) {
                let _ = key_a.analyse();
                let _ = key_b.analyse();
            }
            let keys = [key_a.spectrum(), key_b.spectrum()];
            for channel in 0..CHANNELS {
                for bin in 0..bins {
                    fresh[channel][bin] = keys[channel][bin].norm_sqr() * calibration;
                }
            }
        } else {
            for channel in 0..CHANNELS {
                for bin in 0..bins {
                    fresh[channel][bin] = spectra[channel][bin].norm_sqr() * calibration;
                }
            }
        }
        // ⛔ Stereo Link: each channel's detection blended toward the pair's mean, in power.
        let link = derived.link;
        for bin in 0..bins {
            let (a, b) = (fresh[0][bin], fresh[1][bin]);
            let mean = 0.5 * (a + b);
            for (channel, own) in [a, b].into_iter().enumerate() {
                let wanted = link.mul_add(mean - own, own);
                let held = &mut heard[channel][bin];
                *held = flush_denormal((wanted - *held).mul_add(hear_step, *held));
                let power = spectra[channel][bin].norm_sqr() * calibration;
                let mine = &mut main_power[channel][bin];
                *mine = flush_denormal((power - *mine).mul_add(main_step, *mine));
            }
        }

        let mut cut = (0.0_f64, 0.0_f64);
        let mut raise = 0.0_f64;
        let mut coverage = 0.0_f64;
        for channel in 0..CHANNELS {
            if derived.balance {
                let stats = balance[channel].frame(
                    &heard[channel][..bins],
                    &main_power[channel][..bins],
                    &kweight[..bins],
                    layout,
                    &derived.balance_settings,
                    derived.balance_reach[channel],
                    glide_step,
                    bin_hz,
                    &mut gains[channel][..bins],
                );
                if stats.cut_db < cut.0 {
                    cut = (stats.cut_db, stats.cut_hz);
                }
                raise = raise.max(stats.raise_db);
                coverage += 0.5 * stats.coverage;
            } else {
                if detect_now {
                    smooth.detect(
                        channel,
                        &heard[channel][..bins],
                        &curve_db[channel][..bins],
                        &derived.smooth,
                        bins,
                    );
                }
                smooth.advance(channel, bins, &mut gains[channel][..bins]);
                let (deepest, at) = smooth.cut(channel)[..bins].iter().enumerate().fold(
                    (0.0_f64, 0),
                    |most, (bin, value)| {
                        if *value > most.0 {
                            (*value, bin)
                        } else {
                            most
                        }
                    },
                );
                if -deepest < cut.0 {
                    #[allow(clippy::cast_precision_loss)]
                    {
                        cut = (-deepest, at as f64 * bin_hz);
                    }
                }
            }
        }

        // ⛔ The brightness meter: the specific loudness's centre on the Bark scale, out against
        // in ([`balance::brightness_bark`]) — the input's own power, before and after the gains.
        let (mut before, mut after) =
            ([0.0; crate::analysis::BANDS], [0.0; crate::analysis::BANDS]);
        for channel in 0..CHANNELS {
            for bin in 1..bins {
                let band = usize::from(layout.band_of_bin[bin]);
                if band < crate::analysis::BANDS {
                    let power = main_power[channel][bin];
                    let gain = gains[channel][bin];
                    before[band] += power;
                    after[band] += power * gain * gain;
                }
            }
        }
        let brightness = if before.iter().sum::<f64>() > 1e-20 {
            balance::brightness_bark(&after, layout) - balance::brightness_bark(&before, layout)
        } else {
            0.0
        };

        // ⛔ D2/D3: a real gain on every bin, never negative, then the mirror and back to time.
        for (channel, spectrum) in spectra.into_iter().enumerate() {
            let gain = &gains[channel];
            for bin in 0..bins {
                let x = spectrum[bin];
                let g = gain[bin];
                let w = region[bin];
                let scale = match *listening {
                    Listen::Off => g,
                    Listen::Removed => w * (1.0 - g),
                    Listen::Dry => w,
                };
                spectrum[bin] = Complex::new(x.re * scale, x.im * scale);
            }
            Stft::mirror(spectrum);
        }
        if !Stft::resynthesise_pair(lane_a, lane_b) {
            lane_a.resynthesise();
            lane_b.resynthesise();
        }

        self.cut_db = cut.0;
        self.cut_hz = cut.1;
        self.raise_db = raise;
        self.coverage = coverage;
        self.brightness = brightness;
    }

    /// ⛔⛔ **One block**, keyed or not. The audio thread: nothing allocated.
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        if self.dirty {
            self.apply_controls(false);
        }
        let frames = block.frames();
        let keyed = key.is_some() && self.derived.sidechain;
        let mid_side = self.derived.mid_side;
        let band_listen = self.listening != Listen::Off;
        let active = self.active;
        let [left, right] = &mut block.lanes;
        for n in 0..frames.min(left.len()).min(right.len()) {
            let raw = [clean(left[n]), clean(right[n])];
            let input = self.input.advance();
            let x = [raw[0] * input, raw[1] * input];
            let key_now = match key {
                Some([key_left, key_right]) if keyed => [
                    clean(key_left.get(n).copied().unwrap_or(0.0)),
                    clean(key_right.get(n).copied().unwrap_or(0.0)),
                ],
                _ => [0.0; CHANNELS],
            };
            // ⚠ The meters fall toward zero and are flushed before they reach the subnormals.
            self.input_peak = flush_denormal(
                x[0].abs()
                    .max(x[1].abs())
                    .max(self.input_peak * self.meter_pole),
            );
            self.key_peak = flush_denormal(
                key_now[0]
                    .abs()
                    .max(key_now[1].abs())
                    .max(self.key_peak * self.meter_pole),
            );
            let code = |pair: [f64; CHANNELS]| {
                if mid_side {
                    [0.5 * (pair[0] + pair[1]), 0.5 * (pair[0] - pair[1])]
                } else {
                    pair
                }
            };
            let (coded, coded_key) = (code(x), code(key_now));
            let (wet_a, due) = self.main[0][active].exchange(coded[0]);
            let (wet_b, _) = self.main[1][active].exchange(coded[1]);
            let _ = self.key[0][active].exchange(coded_key[0]);
            let _ = self.key[1][active].exchange(coded_key[1]);
            if due {
                self.frame(keyed);
            }
            let wet = if mid_side {
                [wet_a + wet_b, wet_a - wet_b]
            } else {
                [wet_a, wet_b]
            };

            let makeup = self.makeup.advance();
            let mix = self.mix.advance();
            let delta = self.delta.advance();
            let listen = self.listen.advance();
            let output = self.output.advance();
            let bypass = self.bypass.advance();
            let mut out = [0.0; CHANNELS];
            for channel in 0..CHANNELS {
                let dry = self.dry[channel].tick(x[channel]);
                let raw_late = self.raw[channel].tick(raw[channel]);
                let key_late = self.key_line[channel].tick(key_now[channel]);
                let heard = if band_listen {
                    wet[channel]
                } else {
                    let processed = wet[channel] * makeup;
                    let mixed = mix.mul_add(processed - dry, dry);
                    let removed = dry - mixed;
                    if delta == 0.0 {
                        mixed
                    } else if delta == 1.0 {
                        removed
                    } else {
                        delta.mul_add(removed - mixed, mixed)
                    }
                };
                let source = if keyed { key_late } else { dry };
                let heard = if listen == 0.0 {
                    heard
                } else {
                    listen.mul_add(source - heard, heard)
                };
                let shaped = heard * output;
                out[channel] = if bypass == 0.0 {
                    shaped
                } else if bypass == 1.0 {
                    raw_late
                } else {
                    bypass.mul_add(raw_late - shaped, shaped)
                };
            }
            left[n] = out[0];
            right[n] = out[1];
            self.output_peak = flush_denormal(
                out[0]
                    .abs()
                    .max(out[1].abs())
                    .max(self.output_peak * self.meter_pole),
            );
        }
    }

    /// ⛔ The gains the last frame applied to `channel`, per bin — for the tests that pin D2/D3.
    #[cfg(test)]
    pub(crate) fn last_gains(&self, channel: usize) -> &[f64] {
        &self.gains[channel.min(1)][..self.bins()]
    }

    /// ⛔ The sensitivity curve as drawn, for a test.
    #[cfg(test)]
    pub(crate) const fn curve(&self) -> &Curve {
        &self.curve
    }
}

impl StockDevice for Resonance {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        self.frames = frames_at(self.rate);
        let overlap = OVERLAPS[self.params.index_at(controls::UPDATE_RATE).min(3)];
        let frames = self.frames;
        self.main = core::array::from_fn(|_| {
            core::array::from_fn(|q| Stft::with_overlap(frames[q], overlap))
        });
        self.key = core::array::from_fn(|_| {
            core::array::from_fn(|q| Stft::with_overlap(frames[q], overlap))
        });
        let most = frames[2];
        let bins = most / 2 + 1;
        for path in self
            .dry
            .iter_mut()
            .chain(self.raw.iter_mut())
            .chain(self.key_line.iter_mut())
        {
            path.prepare(most + 1);
        }
        self.heard = core::array::from_fn(|_| vec![0.0; bins]);
        self.main_power = core::array::from_fn(|_| vec![0.0; bins]);
        self.fresh = core::array::from_fn(|_| vec![0.0; bins]);
        self.gains = core::array::from_fn(|_| vec![1.0; bins]);
        self.smooth = Smooth::with_capacity(bins);
        self.layout = Layout::with_capacity(bins);
        self.hz = vec![0.0; bins];
        self.kweight = vec![0.0; bins];
        self.curve_db = core::array::from_fn(|_| vec![0.0; bins]);
        self.region = vec![0.0; bins];
        self.active = self.params.index_at(controls::QUALITY).min(2);
        let rate = self.rate;
        for smoothed in self.smoothed() {
            smoothed.prepare(rate);
        }
        self.meter_pole = crate::filter::time_coefficient(METER_FALL_S, self.rate);
        self.lay_out();
        self.settle();
        self.reset();
    }

    /// ⛔ The controls are worked once, at the next block's top — a preset's every control moves
    /// them once. ⚠ Two things cannot wait: Quality (the graph may read the latency first) and
    /// Update Rate (the transforms' hop).
    fn set_param(&mut self, index: usize, value: f64) {
        let before = self.params.get(index);
        self.params.set(index, value);
        self.dirty = true;
        if self.params.get(index) == before {
            return;
        }
        match index {
            controls::QUALITY => self.select(self.params.index_at(controls::QUALITY)),
            controls::UPDATE_RATE => self.reoverlap(),
            _ => {}
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn settle(&mut self) {
        self.apply_controls(true);
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.frames[self.active]).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.clear();
        for path in self
            .dry
            .iter_mut()
            .chain(self.raw.iter_mut())
            .chain(self.key_line.iter_mut())
        {
            path.reset();
        }
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.key_peak = 0.0;
        self.cut_db = 0.0;
        self.cut_hz = 0.0;
        self.raise_db = 0.0;
        self.coverage = 0.0;
        self.brightness = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.cut_db)
    }

    #[allow(clippy::cast_possible_truncation)]
    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        let db = |x: f64| (20.0 * x.max(1e-6).log10()) as f32;
        out[reading::CUT_DB] = self.cut_db as f32;
        out[reading::CUT_HZ] = self.cut_hz as f32;
        out[reading::RAISE_DB] = self.raise_db as f32;
        out[reading::COVERAGE] = self.coverage as f32;
        out[reading::BRIGHTNESS] = self.brightness as f32;
        out[reading::KEY_DB] = db(self.key_peak);
        out[reading::INPUT_DB] = db(self.input_peak);
        out[reading::OUTPUT_DB] = db(self.output_peak);
        true
    }

    /// ⛔ **The sensitivity curve** ([`curve`]) — whole or refused; an empty block is flat.
    fn load_state(&mut self, state: &[u8]) -> bool {
        match Curve::read(state) {
            Some(curve) => {
                self.curve = curve;
                self.draw_curve();
                true
            }
            None => false,
        }
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        (!self.curve.is_flat()).then_some("sensitivityCurve")
    }
}
