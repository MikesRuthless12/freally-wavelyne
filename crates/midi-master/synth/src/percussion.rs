//! Acoustic percussion by modal synthesis of membranes, plates and bars, layered
//! with shaped noise.
//!
//! The synth already has serviceable electronic drums; this module exists for the
//! instruments that only sound right when the actual physics is in the model.
//!
//! The single most important fact here: **a circular membrane's modes are not
//! harmonic**. Their frequencies are the zeros `j_mn` of the Bessel functions
//! `J_m`, so relative to the fundamental (0,1) mode the partials sit at
//! `j_mn / j_01` = 1.000, 1.593, 2.135, 2.295, 2.653, 2.917, 3.155, 3.500 ...
//! A stack of harmonics through a lowpass sounds like an organ pipe with a fast
//! envelope; these ratios sound like a drum. Everything else in this file is
//! detail on top of that.
//!
//! The other things that separate a convincing hit from a synthetic one:
//!
//! * **Per-partial decay.** Radiation and internal damping both rise with
//!   frequency, so `T60(f) = T60_0 * (f/f0)^-damp`. High partials must die first
//!   or the tail turns into a metallic buzz.
//! * **Strike position.** A point strike excites mode (m,n) in proportion to the
//!   mode shape at that radius. Centre strikes excite only the axisymmetric
//!   m = 0 modes; rim strikes excite everything. This is what actually separates
//!   a hand drum's open tone from its slap, and it is modelled here with `J_0`
//!   for m = 0 and the small-argument form `J_m(x) ~ (x/2)^m / m!` above it.
//! * **Contact time.** A stick or hand in contact for `tau` seconds lowpasses the
//!   excitation with a corner near `1/(pi*tau)`. A harder hit is a shorter
//!   contact, so velocity changes the *spectrum*, not just the level.
//! * **Fixed body resonances.** The shell, the gourd, the Helmholtz air mode of a
//!   djembe or cajon box stay put while the tuning knob moves the head. Those are
//!   peaking filters on the output and deliberately do not track pitch.
//! * **Pitch drop.** A struck head is stretched hardest at the moment of impact,
//!   so its tension - and therefore its pitch - relaxes downward over the first
//!   tens of milliseconds. Toms and kicks are unrecognisable without it.
//! * **Per-hit randomness.** Strike position, mode splitting, level and timing all
//!   vary hit to hit. Machine-gunning identical samples is the number one giveaway
//!   of fake acoustic drums.
//!
//! Everything is a two-pole resonator (`Mode`) driven by impulses, plus band-passed
//! noise, so the whole module is unconditionally stable: the only recursions are
//! poles placed strictly inside the unit circle.

use crate::note::semitones_to_ratio;
use crate::resonator::{Biquad, BodyPeak, Mode};
use crate::rng::Rng;
use core::f32::consts::PI;

/// Zeros of the Bessel functions as `(m, j_mn)`, ordered by frequency. Divide by
/// `J01` for the partial ratio. These sixteen cover every audible mode of a real
/// drum head; the ideal-membrane series is the backbone of every drum Kind here.
const MEMBRANE: [(u8, f32); 16] = [
    (0, 2.4048),
    (1, 3.8317),
    (2, 5.1356),
    (0, 5.5201),
    (3, 6.3802),
    (1, 7.0156),
    (4, 7.5883),
    (2, 8.4172),
    (0, 8.6537),
    (5, 8.7715),
    (3, 9.7610),
    (6, 9.9361),
    (1, 10.1735),
    (4, 10.9924),
    (2, 11.6198),
    (0, 11.7915),
];

/// First zero of `J_0`; the (0,1) mode all the others are quoted against.
const J01: f32 = 2.4048;

/// Transverse overtones of a free-free bar (Euler-Bernoulli): the squares of
/// 3.011, 5, 7, 9 ... /2 pi, giving 1 : 2.756 : 5.404 : 8.933. Claves are exactly
/// this - a short hardwood rod ringing on its first bending modes.
const BAR: [f32; 4] = [1.0, 2.756, 5.404, 8.933];

/// Flexural modes of a rectangular plate with roughly a 1:1.4 aspect, where
/// `f_mn ~ (m/a)^2 + (n/b)^2`. Used for the cajon's plywood tapa, which is a
/// plate and not a membrane.
const PLATE: [f32; 8] = [1.0, 1.68, 2.34, 3.09, 3.77, 4.62, 5.51, 6.42];

/// A cowbell is a folded steel plate: two dominant partials about a fifth apart
/// plus sparse inharmonic company. The 1.483 ratio is why the 808 cowbell used
/// 540 Hz and 800 Hz.
const BELL: [f32; 6] = [1.0, 1.483, 2.41, 3.63, 5.10, 6.72];

/// Agogo bells are smaller and closer to a handbell's hum/prime/tierce layout.
const AGOGO: [f32; 6] = [1.0, 1.62, 2.28, 3.10, 4.20, 5.42];

/// A woodblock is a slit drum, not a bar: the slot couples the walls and the
/// partials land closer together than the free-bar series.
const SLIT: [f32; 5] = [1.0, 1.62, 2.53, 3.90, 5.20];

/// Tabla dayan partials as `(azimuthal order, ratio)`. The syahi - the black
/// loading paste - mass-loads the centre of the head so the first five partials
/// come out nearly harmonic, which is why the tabla is the one drum you can tune
/// to a tonic. C. V. Raman published this in 1920 and it is still the only
/// membrane in common use with a harmonic spectrum.
const TABLA: [(u8, f32); 7] = [
    (0, 1.0),
    (1, 2.0),
    (2, 3.0),
    (1, 4.0),
    (0, 5.0),
    (2, 6.05),
    (1, 7.10),
];

/// Long, sparse, barely-damped partials of a bent steel rod. A triangle's
/// fundamental is inaudible; what you hear is this cluster from 2 kHz up.
const TRIANGLE_MODES: [f32; 10] = [1.0, 1.32, 1.83, 2.28, 2.71, 3.19, 3.62, 4.15, 4.62, 5.11];

/// Bow/ping partials of a ride cymbal - the defined pitch that sits over the wash.
const RIDE_PING: [f32; 4] = [1.0, 1.48, 2.11, 2.89];

const MAX_PARTIALS: usize = 32;
const MAX_BANDS: usize = 6;
const MAX_BODY: usize = 4;
/// Samples between pitch-envelope coefficient updates. 16 is inaudibly fine at
/// every supported rate and keeps the retune cost off the per-sample path.
const CTL_DIV: u32 = 16;
/// Reference pitch for key tracking: MIDI 60 plays the drum at its nominal size.
const KEY_REF_HZ: f32 = 261.6256;

/// The percussion instruments this voice can become.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PercKind {
    AcousticSnare,
    AcousticKick,
    RackTom,
    FloorTom,
    Conga,
    Bongo,
    Djembe,
    Tabla,
    Cajon,
    Woodblock,
    Claves,
    Triangle,
    Tambourine,
    RideCymbal,
    CrashCymbal,
    HiHatClosed,
    HiHatOpen,
    Cowbell,
    Agogo,
    Guiro,
    Shaker,
}

impl Default for PercKind {
    fn default() -> Self {
        PercKind::AcousticSnare
    }
}

impl PercKind {
    /// Every variant, in menu order.
    pub const ALL: &'static [PercKind] = &[
        PercKind::AcousticSnare,
        PercKind::AcousticKick,
        PercKind::RackTom,
        PercKind::FloorTom,
        PercKind::Conga,
        PercKind::Bongo,
        PercKind::Djembe,
        PercKind::Tabla,
        PercKind::Cajon,
        PercKind::Woodblock,
        PercKind::Claves,
        PercKind::Triangle,
        PercKind::Tambourine,
        PercKind::RideCymbal,
        PercKind::CrashCymbal,
        PercKind::HiHatClosed,
        PercKind::HiHatOpen,
        PercKind::Cowbell,
        PercKind::Agogo,
        PercKind::Guiro,
        PercKind::Shaker,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            PercKind::AcousticSnare => "Acoustic Snare",
            PercKind::AcousticKick => "Acoustic Kick",
            PercKind::RackTom => "Rack Tom",
            PercKind::FloorTom => "Floor Tom",
            PercKind::Conga => "Conga",
            PercKind::Bongo => "Bongo",
            PercKind::Djembe => "Djembe",
            PercKind::Tabla => "Tabla",
            PercKind::Cajon => "Cajon",
            PercKind::Woodblock => "Woodblock",
            PercKind::Claves => "Claves",
            PercKind::Triangle => "Triangle",
            PercKind::Tambourine => "Tambourine",
            PercKind::RideCymbal => "Ride Cymbal",
            PercKind::CrashCymbal => "Crash Cymbal",
            PercKind::HiHatClosed => "Hi-Hat Closed",
            PercKind::HiHatOpen => "Hi-Hat Open",
            PercKind::Cowbell => "Cowbell",
            PercKind::Agogo => "Agogo",
            PercKind::Guiro => "Guiro",
            PercKind::Shaker => "Shaker",
        }
    }

    /// Nominal fundamental in Hz for an instrument of ordinary size, before
    /// tuning and key tracking.
    fn nominal_hz(&self) -> f32 {
        match self {
            PercKind::AcousticSnare => 195.0,
            PercKind::AcousticKick => 55.0,
            PercKind::RackTom => 180.0,
            PercKind::FloorTom => 98.0,
            PercKind::Conga => 200.0,
            PercKind::Bongo => 340.0,
            PercKind::Djembe => 175.0,
            PercKind::Tabla => 300.0,
            PercKind::Cajon => 118.0,
            PercKind::Woodblock => 1180.0,
            PercKind::Claves => 2350.0,
            PercKind::Triangle => 2050.0,
            PercKind::Tambourine => 320.0,
            PercKind::RideCymbal => 560.0,
            PercKind::CrashCymbal => 420.0,
            PercKind::HiHatClosed => 3200.0,
            PercKind::HiHatOpen => 3200.0,
            PercKind::Cowbell => 540.0,
            PercKind::Agogo => 780.0,
            PercKind::Guiro => 480.0,
            PercKind::Shaker => 6000.0,
        }
    }

    /// Only a hi-hat chokes on release - that is what the pedal does. Every other
    /// Kind is a one-shot and is allowed to ring past note_off.
    fn chokes_on_release(&self) -> bool {
        matches!(self, PercKind::HiHatOpen)
    }
}

/// Controls shared by every Kind. One voice type serves all of them by switching
/// internal constants on `kind`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PercParams {
    pub kind: PercKind,
    /// Tuning offset in semitones applied on top of the nominal size.
    pub tune: f32,
    /// How much the played MIDI note scales the drum. 1.0 = fully chromatic,
    /// 0.0 = the same hit everywhere on the keyboard.
    pub key_track: f32,
    /// Multiplier on every partial and noise-band T60.
    pub decay: f32,
    /// Strike hardness. Shortens the modelled contact time, so it brightens the
    /// excitation rather than merely raising the level. Sums with velocity.
    pub hardness: f32,
    /// 0 = open tone (centre strike, long ring), 1 = slap / rim (edge strike,
    /// short and bright). Selects the high bell on an agogo and the shake
    /// articulation on a tambourine.
    pub articulation: f32,
    /// Scales the post-strike pitch glide. Downward for heads; upward for tabla,
    /// which is the bayan's heel-pressure bend.
    pub pitch_drop: f32,
    /// Level of the noise layer: snare wires, stick click, cymbal wash, bead rattle.
    pub noise: f32,
    /// Per-hit variation in strike position, detune, timing and level.
    pub humanize: f32,
    /// Output level.
    pub level: f32,
}

impl Default for PercParams {
    fn default() -> Self {
        PercParams {
            kind: PercKind::AcousticSnare,
            tune: 0.0,
            key_track: 1.0,
            decay: 1.0,
            hardness: 0.5,
            articulation: 0.0,
            pitch_drop: 1.0,
            noise: 1.0,
            humanize: 0.6,
            level: 1.0,
        }
    }
}

/// One resonant partial: a `Mode` plus the bookkeeping needed to excite it late
/// (cymbal bloom, tambourine jingles) or repeatedly (guiro teeth).
#[derive(Clone, Copy, Default)]
struct Partial {
    mode: Mode,
    /// Target frequency after the pitch envelope has settled.
    freq: f32,
    t60: f32,
    /// Relative amplitude, normalised so the bank sums to 1.
    weight: f32,
    /// `sin(w)`: an impulse of `A*sin(w)` into a two-pole resonator produces a
    /// sinusoid of peak `A`, so this keeps low partials from exploding.
    inj_scale: f32,
    inject: f32,
    delay: u32,
    /// 1.0 normally, 0.0 while the pitch envelope has pushed this partial over
    /// Nyquist. Clamping such a partial to Nyquist instead would leave it
    /// ringing at a frequency it was never meant to have.
    gate: f32,
}

/// A band of shaped noise with an attack/decay envelope: snare wires, cymbal
/// wash, beater click, bead rattle.
#[derive(Clone, Copy, Default)]
struct Band {
    bp: Biquad,
    amp: f32,
    t60: f32,
    rise: f32,
    rise_k: f32,
    fall: f32,
    fall_k: f32,
    delay: u32,
}

/// A single percussion hit.
pub struct PercVoice {
    sr: f32,
    kind: PercKind,
    partials: [Partial; MAX_PARTIALS],
    n_partials: usize,
    bands: [Band; MAX_BANDS],
    n_bands: usize,
    body: [Biquad; MAX_BODY],
    n_body: usize,
    /// Per-voice noise source; reseeded from the caller's RNG at note_on so
    /// render() never needs one passed in.
    rng: Rng,
    // Pitch envelope.
    drop_semis: f32,
    drop_coeff: f32,
    drop_env: f32,
    drop_active: bool,
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    ///
    /// ⚠ **Folded into the pitch envelope's own multiplier**, so poles move in
    /// exactly one place. A second retune path is how two of them come to
    /// disagree about where a partial is.
    bend: f32,
    ctl: u32,
    // Scrape / rattle pulse train (guiro, shaker).
    rasp_left: u32,
    rasp_timer: u32,
    rasp_period: f32,
    rasp_accel: f32,
    rasp_amp: f32,
    rasp_retrig: bool,
    /// False for the Kinds whose partials are excited only by the pulse train
    /// (a scrape has no separate initial strike - the first ridge *is* it).
    auto_strike: bool,
    // Mix and lifetime.
    modal_gain: f32,
    noise_gain: f32,
    gain: f32,
    choke: f32,
    choke_k: f32,
    choking: bool,
    active: bool,
    age: u32,
    min_life: u32,
    max_life: u32,
    quiet: u32,
    quiet_limit: u32,
}

impl PercVoice {
    pub fn new(sample_rate: f32) -> Self {
        PercVoice {
            sr: sample_rate.clamp(8000.0, 384000.0),
            kind: PercKind::AcousticSnare,
            partials: [Partial::default(); MAX_PARTIALS],
            n_partials: 0,
            bands: [Band::default(); MAX_BANDS],
            n_bands: 0,
            body: [Biquad::default(); MAX_BODY],
            n_body: 0,
            rng: Rng::new(0x50E9_C551),
            drop_semis: 0.0,
            drop_coeff: 0.0,
            drop_env: 0.0,
            drop_active: false,
            bend: 1.0,
            ctl: 0,
            rasp_left: 0,
            rasp_timer: 0,
            rasp_period: 0.0,
            rasp_accel: 1.0,
            rasp_amp: 0.0,
            rasp_retrig: false,
            auto_strike: true,
            modal_gain: 1.0,
            noise_gain: 1.0,
            gain: 0.0,
            choke: 1.0,
            choke_k: 1.0,
            choking: false,
            active: false,
            age: 0,
            min_life: 0,
            max_life: 0,
            quiet: 0,
            quiet_limit: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.clamp(8000.0, 384000.0);
        self.reset();
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reset(&mut self) {
        for p in self.partials.iter_mut() {
            *p = Partial::default();
        }
        for b in self.bands.iter_mut() {
            *b = Band::default();
        }
        for f in self.body.iter_mut() {
            f.reset();
        }
        self.n_partials = 0;
        self.n_bands = 0;
        self.n_body = 0;
        self.drop_semis = 0.0;
        self.drop_env = 0.0;
        self.drop_active = false;
        self.bend = 1.0;
        self.ctl = 0;
        self.rasp_left = 0;
        self.rasp_timer = 0;
        self.rasp_amp = 0.0;
        self.rasp_retrig = false;
        self.auto_strike = true;
        self.modal_gain = 1.0;
        self.noise_gain = 1.0;
        self.gain = 0.0;
        self.choke = 1.0;
        self.choking = false;
        self.active = false;
        self.age = 0;
        self.quiet = 0;
    }

    /// A one-shot only responds to note_off if it is the kind of instrument a
    /// player can physically damp on release.
    pub fn note_off(&mut self) {
        if self.kind.chokes_on_release() && self.active {
            self.choking = true;
            // 30 ms to silence: the pedal closing on an open hat.
            self.choke_k = (-6.9078 / (0.030 * self.sr)).exp();
        }
    }

    /// Retune every partial to `ratio` x its struck pitch.
    ///
    /// ⚠ **Straight into `retune`, which takes no parameters** — unlike
    /// `StringVoice`, whose retune needs the params and therefore has to
    /// wait for the next render. Deferring here would buy nothing and cost
    /// a float compare on every sample of every voice.
    ///
    /// ⚠ **Except while the pitch envelope is running**, which re-places
    /// every pole each control tick anyway and will pick this up. Poles
    /// move in exactly one place.
    pub fn set_bend(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 || ratio == self.bend {
            return;
        }
        self.bend = ratio;
        if !self.drop_active {
            self.retune();
        }
    }
}

// ---------------------------------------------------------------------------
// Construction helpers
// ---------------------------------------------------------------------------

impl PercVoice {
    fn add_partial(&mut self, freq: f32, t60: f32, amp: f32, delay_s: f32) {
        if self.n_partials >= MAX_PARTIALS || !freq.is_finite() || !amp.is_finite() {
            return;
        }
        // Anything at or above Nyquist would alias; drop it rather than fold it.
        if freq < 5.0 || freq > self.sr * 0.47 || amp <= 1e-5 {
            return;
        }
        let t = t60.clamp(0.002, 12.0);
        let w = 2.0 * PI * freq / self.sr;
        let i = self.n_partials;
        let p = &mut self.partials[i];
        *p = Partial::default();
        p.mode.set(freq, t, self.sr);
        p.freq = freq;
        p.t60 = t;
        p.weight = amp;
        p.inj_scale = w.sin().max(1e-4);
        p.delay = ((delay_s.max(0.0) * self.sr) as u32).max(1);
        p.gate = 1.0;
        self.n_partials += 1;
    }

    fn add_band(&mut self, freq: f32, q: f32, amp: f32, attack: f32, t60: f32, delay_s: f32) {
        if self.n_bands >= MAX_BANDS || !freq.is_finite() || !amp.is_finite() || amp <= 1e-4 {
            return;
        }
        let f = freq.clamp(20.0, self.sr * 0.47);
        let t = t60.clamp(0.001, 12.0);
        let a = attack.clamp(2e-5, 1.0);
        let sr = self.sr;
        let b = &mut self.bands[self.n_bands];
        *b = Band::default();
        b.bp.bandpass(f, q.max(0.2), sr);
        // `amp` has to mean the level this band actually reaches, and without
        // the correction below it does not. The envelope is
        // `rise(n) * fall(n) = (1 - e^(-n/A)) * e^(-ln(1000) n / T)`, whose peak
        // is a strong function of the attack/decay ratio: solving
        // `d/dn = 0` gives `peak = (rho/(1+rho))^rho / (1+rho)` with
        // `rho = ln(1000) * A / T`. Over the range this file uses that peak runs
        // from 0.032 to 0.86 - 29 dB. Left uncorrected, `decay`, which is a
        // *length* control, moves the whole noise layer's level by up to 29 dB,
        // and at high decay the snare and shaker sit 6 dB inside the saturator
        // and hard-clip. Dividing it out makes attack and decay change shape
        // only, which is what those knobs are for.
        let a_s = (a * sr).max(1.0);
        let t_s = (t * sr).max(1.0);
        let rho = 6.9078 * a_s / t_s;
        let env_peak = ((rho / (1.0 + rho)).powf(rho) / (1.0 + rho)).clamp(0.02, 1.0);
        b.amp = amp / env_peak;
        b.t60 = t + a;
        b.rise_k = 1.0 - (-1.0 / a_s).exp();
        b.fall = 1.0;
        b.fall_k = (-6.9078 / t_s).exp();
        b.delay = (delay_s.max(0.0) * sr) as u32;
        self.n_bands += 1;
    }

    fn set_body(&mut self, peaks: &[BodyPeak]) {
        self.n_body = 0;
        for bp in peaks.iter().take(MAX_BODY) {
            if !bp.freq.is_finite() || bp.gain_db.abs() < 0.05 {
                continue;
            }
            let mut b = Biquad::default();
            b.peaking(bp.freq, bp.q, bp.gain_db.clamp(-24.0, 12.0), self.sr);
            self.body[self.n_body] = b;
            self.n_body += 1;
        }
    }

    /// Ideal circular membrane. `pos` is the strike radius as a fraction of the
    /// head radius; the mode-shape weighting is what turns a centre strike into a
    /// boomy open tone and an edge strike into a slap.
    #[allow(clippy::too_many_arguments)]
    fn membrane(
        &mut self,
        base: f32,
        modes: &[(u8, f32)],
        pos: f32,
        fc: f32,
        t60: f32,
        damp: f32,
        amp: f32,
        r: &mut Rng,
    ) {
        let pos = pos.clamp(0.05, 0.98);
        for &(m, zero) in modes {
            let ratio = zero / J01;
            // Real heads are never perfectly circular, so degenerate mode pairs
            // split by a few cents. This is most of why two hits differ.
            let split = 1.0 + 0.006 * r.bipolar();
            let f = base * ratio * split;
            let shape = if m == 0 {
                bessel_j0(zero * pos).abs()
            } else {
                // J_m(x) ~ (x/2)^m / m! near the centre: high-order modes are
                // simply not there unless you hit near the rim.
                pos.powf(m as f32 * 0.7)
            };
            let t = t60 * ratio.powf(-damp);
            self.add_partial(f, t, amp * shape * excite(f, fc), 0.0);
        }
    }

    /// Membrane-like bank given explicit `(m, ratio)` pairs - used by the tabla,
    /// whose loaded head is harmonic rather than Bessel.
    #[allow(clippy::too_many_arguments)]
    fn ratio_membrane(
        &mut self,
        base: f32,
        modes: &[(u8, f32)],
        pos: f32,
        fc: f32,
        t60: f32,
        damp: f32,
        amp: f32,
        r: &mut Rng,
    ) {
        let pos = pos.clamp(0.05, 0.98);
        for &(m, ratio) in modes {
            let split = 1.0 + 0.004 * r.bipolar();
            let f = base * ratio * split;
            let shape = if m == 0 {
                1.0
            } else {
                pos.powf(m as f32 * 0.7)
            };
            let t = t60 * ratio.max(0.05).powf(-damp);
            self.add_partial(f, t, amp * shape * excite(f, fc), 0.0);
        }
    }

    /// Plain inharmonic partial set with no strike-position model: bars, bells,
    /// plates, blocks.
    #[allow(clippy::too_many_arguments)]
    fn ratio_bank(
        &mut self,
        base: f32,
        ratios: &[f32],
        fc: f32,
        t60: f32,
        damp: f32,
        amp: f32,
        detune: f32,
        r: &mut Rng,
    ) {
        for &ratio in ratios {
            let f = base * ratio * (1.0 + detune * r.bipolar());
            let t = t60 * ratio.max(0.05).powf(-damp);
            self.add_partial(f, t, amp * excite(f, fc), 0.0);
        }
    }

    /// A dense, irregular cloud of modes across a frequency span - the only
    /// practical stand-in for the hundreds of closely spaced modes of a cymbal or
    /// a jingle. Onsets are staggered, which is what makes a crash bloom instead
    /// of clicking.
    #[allow(clippy::too_many_arguments)]
    fn dense(
        &mut self,
        lo: f32,
        hi: f32,
        count: usize,
        t60_low: f32,
        t60_high: f32,
        amp: f32,
        spread_s: f32,
        r: &mut Rng,
    ) {
        if count == 0 || lo <= 0.0 || hi <= lo {
            return;
        }
        let span = hi / lo;
        let each = amp / count as f32;
        for i in 0..count {
            let t = (i as f32 + 0.5) / count as f32;
            let f = lo * span.powf(t) * (1.0 + 0.10 * r.bipolar());
            let t60 = (t60_low + (t60_high - t60_low) * t) * r.range(0.7, 1.3);
            let a = each * r.range(0.6, 1.4);
            self.add_partial(f, t60, a, r.range(0.0, spread_s));
        }
    }

    /// Normalise so the partial weights sum to 1. The bank is a sum of sinusoids
    /// that all start at zero phase, so this bounds the modal layer's peak at 1
    /// regardless of how many modes a Kind uses.
    fn normalize(&mut self) {
        let sum: f32 = self.partials[..self.n_partials]
            .iter()
            .map(|p| p.weight.abs())
            .sum();
        if sum > 1e-6 {
            let inv = 1.0 / sum;
            for p in self.partials[..self.n_partials].iter_mut() {
                p.weight *= inv;
            }
        }
    }

    /// Estimated crest of the modal layer, as a fraction of the coherent sum
    /// that `normalize` just pinned to 1.
    ///
    /// A wide bank never reaches that coherent sum: the partials sit at
    /// unrelated frequencies with staggered onsets, so they drift apart within
    /// a cycle and the peak falls back toward the incoherent `~2.5 sigma`.
    /// Each Kind's `modal` makeup gain is calibrated for that wide-bank crest.
    /// The trap is that the bank is not always wide: tune a cymbal or a
    /// tambourine up far enough and most of its modes land over Nyquist and are
    /// dropped, leaving three or four that *do* line up - and the makeup gain,
    /// still assuming a crest of ~0.45, drives the saturator into hard clipping.
    /// Estimating the crest here caps the makeup so the collapsed bank is level
    /// with the full one instead of distorting.
    fn modal_crest(&self) -> f32 {
        let mut s1 = 0.0f32;
        let mut s2 = 0.0f32;
        for p in self.partials[..self.n_partials].iter() {
            s1 += p.weight.abs();
            s2 += p.weight * p.weight;
        }
        if s1 <= 1e-6 {
            return 1.0;
        }
        (2.5 * s2.sqrt() / s1).clamp(0.05, 1.0)
    }
}

/// Contact-time lowpass. A mallet touching the surface for `tau` seconds delivers
/// a roughly half-sine force pulse, whose spectrum rolls off at -12 dB/oct beyond
/// `fc ~ 1/(pi*tau)`. A soft hit is a long contact and a dark spectrum; a hard hit
/// is a short one and a bright spectrum. This is the mechanism that makes velocity
/// change timbre instead of just level.
#[inline]
fn excite(freq: f32, fc: f32) -> f32 {
    let r = freq / fc.max(30.0);
    let d = 1.0 + r * r;
    1.0 / (d * d)
}

/// `J_0` to within a few percent - accurate enough to weight the axisymmetric
/// membrane modes by the mode shape at the strike radius, and only ever
/// evaluated at note_on. Series below x = 3, leading asymptotic term above.
fn bessel_j0(x: f32) -> f32 {
    let x = x.abs();
    if x < 3.0 {
        let t = x * x;
        let t2 = t * t;
        1.0 - t / 4.0 + t2 / 64.0 - t2 * t / 2304.0 + t2 * t2 / 147_456.0
    } else {
        (2.0 / (PI * x)).sqrt() * (x - PI / 4.0).cos()
    }
}

/// Saturator with a hard input clamp: bounded to +/-1.333 for any finite input,
/// and near-linear where the signal actually lives.
#[inline]
fn soft_clip(x: f32) -> f32 {
    let y = x.clamp(-2.0, 2.0);
    y - y * y * y * (1.0 / 12.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// ---------------------------------------------------------------------------
// note_on: build the instrument
// ---------------------------------------------------------------------------

impl PercVoice {
    /// Trigger a hit. Fully re-initialises state, so a stolen voice never carries
    /// the previous note's ring across.
    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &PercParams, rng: &mut Rng) {
        self.reset();
        let mut r = Rng::new(rng.next_u64() ^ 0x9E37_79B9_7F4A_7C15);
        let sr = self.sr;
        let kind = p.kind;
        self.kind = kind;

        let vel = velocity.clamp(0.02, 1.0);
        let hum = p.humanize.clamp(0.0, 1.0);
        let art = p.articulation.clamp(0.0, 1.0);
        let nz = p.noise.clamp(0.0, 2.0);
        let pd = p.pitch_drop.clamp(0.0, 2.0);

        // Per-hit variation. Without this every hit is bit-identical and the ear
        // hears a sampler stuck on one round-robin.
        let detune = 1.0 + hum * 0.018 * r.bipolar();
        let lvl_var = 1.0 - hum * 0.20 * r.next_f32();
        let pos_var = hum * 0.10 * r.bipolar();
        let dec = p.decay.clamp(0.05, 4.0) * (1.0 + hum * 0.12 * r.bipolar());

        // Key tracking: MIDI 60 plays the drum at its nominal size and `tune`
        // offsets from there. `k` is the whole pitch multiplier.
        let kt = p.key_track.clamp(0.0, 1.0);
        let k = ((freq_hz.clamp(8.0, 12000.0) / KEY_REF_HZ).powf(kt)
            * semitones_to_ratio(p.tune.clamp(-36.0, 36.0))
            * detune)
            .clamp(0.05, 24.0);
        let base = (kind.nominal_hz() * k).clamp(8.0, sr * 0.4);

        // Velocity and the hardness knob both shorten the modelled contact time.
        let hard = (0.10 + 0.30 * p.hardness.clamp(0.0, 1.0) + 0.70 * vel).clamp(0.05, 1.10);

        let mut modal = 1.0f32;
        let noise;
        let mut drop_semis = 0.0f32;
        let mut drop_tau = 0.03f32;
        let mut min_life = 0.05f32;

        match kind {
            // ---- membranes -------------------------------------------------
            PercKind::AcousticKick => {
                // 22" head: only the first few modes survive the front head, the
                // pillow and the port, so the bank is short and heavily damped.
                let pos = (0.32 + pos_var).clamp(0.1, 0.7);
                // A felt beater sits on the head for milliseconds, so the corner
                // is low even for a hard hit - that is why kicks are dark.
                let fc = 70.0 + 380.0 * hard;
                self.membrane(base, &MEMBRANE[..4], pos, fc, 0.50 * dec, 1.7, 1.0, &mut r);
                // Beater click, then the shell air pumping through the port. Impact
                // noise grows faster than linearly with impact speed, hence hard^2.
                self.add_band(
                    1900.0 + 1600.0 * hard,
                    0.9,
                    0.75 * hard * hard * nz,
                    0.0003,
                    0.011,
                    0.0,
                );
                self.add_band(165.0, 1.3, 0.35 * nz, 0.0010, 0.075, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 62.0,
                        q: 1.2,
                        gain_db: 4.0,
                    },
                    BodyPeak {
                        freq: 112.0,
                        q: 1.5,
                        gain_db: 2.0,
                    },
                    BodyPeak {
                        freq: 3200.0,
                        q: 0.8,
                        gain_db: -9.0,
                    },
                ]);
                // Roughly an octave of relaxation in the first 60 ms.
                drop_semis = 12.0 * pd;
                drop_tau = 0.022;
                modal = 1.05;
                noise = 0.55;
            }
            PercKind::AcousticSnare => {
                let pos = (0.42 + pos_var).clamp(0.1, 0.9);
                // Stick contact on a snare head is around 1 ms soft, well under
                // that for a rimshot-hard stroke.
                let fc = 200.0 + 1200.0 * hard;
                self.membrane(base, &MEMBRANE[..10], pos, fc, 0.30 * dec, 1.0, 1.0, &mut r);
                // The snare-side head is tuned about a fourth above the batter and
                // is choked by the wires, so it is quieter and much shorter.
                self.membrane(
                    base * 1.45,
                    &MEMBRANE[..5],
                    (pos + 0.1).min(0.95),
                    fc,
                    0.15 * dec,
                    1.1,
                    0.40,
                    &mut r,
                );
                // The wires: dense, bright, and completely asynchronous with the
                // head. The initial crack dies fast, the rattle behind it decays
                // slower, and it starts ~1.2 ms late because the head has to move
                // before the wires leave the skin.
                // A harder stroke throws the wires further off the skin, so the
                // rattle gets both louder and higher, not just louder.
                self.add_band(
                    3200.0 + 2800.0 * hard,
                    0.6,
                    0.95 * hard * hard * nz,
                    0.0004,
                    0.032 * dec,
                    0.0,
                );
                self.add_band(
                    4600.0 + 2400.0 * hard,
                    0.45,
                    0.80 * hard * nz,
                    0.0020,
                    0.16 * dec,
                    0.0012,
                );
                self.add_band(2400.0, 0.7, 0.40 * nz, 0.0010, 0.10 * dec, 0.0008);
                self.set_body(&[
                    BodyPeak {
                        freq: 400.0,
                        q: 1.0,
                        gain_db: 3.0,
                    },
                    BodyPeak {
                        freq: 185.0,
                        q: 1.4,
                        gain_db: 2.0,
                    },
                    BodyPeak {
                        freq: 7500.0,
                        q: 0.7,
                        gain_db: 2.0,
                    },
                ]);
                drop_semis = 1.6 * pd;
                drop_tau = 0.018;
                modal = 0.85;
                noise = 0.68;
            }
            PercKind::RackTom | PercKind::FloorTom => {
                let floor = kind == PercKind::FloorTom;
                let pos = (0.40 + pos_var).clamp(0.1, 0.85);
                let fc = 130.0 + 900.0 * hard;
                let t60 = if floor { 1.15 } else { 0.80 } * dec;
                self.membrane(base, &MEMBRANE[..8], pos, fc, t60, 0.85, 1.0, &mut r);
                self.add_band(
                    2200.0 + 2600.0 * hard,
                    1.0,
                    0.55 * hard * hard * nz,
                    0.0003,
                    0.007,
                    0.0,
                );
                if floor {
                    self.set_body(&[
                        BodyPeak {
                            freq: 132.0,
                            q: 1.4,
                            gain_db: 3.0,
                        },
                        BodyPeak {
                            freq: 300.0,
                            q: 1.2,
                            gain_db: 2.0,
                        },
                        BodyPeak {
                            freq: 2600.0,
                            q: 0.8,
                            gain_db: -5.0,
                        },
                    ]);
                } else {
                    self.set_body(&[
                        BodyPeak {
                            freq: 240.0,
                            q: 1.5,
                            gain_db: 3.0,
                        },
                        BodyPeak {
                            freq: 430.0,
                            q: 1.2,
                            gain_db: 2.0,
                        },
                        BodyPeak {
                            freq: 3000.0,
                            q: 0.8,
                            gain_db: -4.0,
                        },
                    ]);
                }
                // The head relaxes after the strike. Without this glide a tom is
                // just a pitched thud.
                drop_semis = if floor { 2.6 } else { 3.4 } * pd;
                drop_tau = if floor { 0.045 } else { 0.032 };
                noise = 0.45;
            }
            PercKind::Conga | PercKind::Bongo | PercKind::Djembe => {
                // The open tone is flat fingers part way in and rings; the slap is
                // a cupped hand at the rim - shorter contact, further out, far more
                // high-order modes, and a hard crack of noise.
                let (t_open, t_slap, fc_open, fc_slap) = match kind {
                    PercKind::Conga => (0.55, 0.13, 160.0, 800.0),
                    PercKind::Bongo => (0.28, 0.09, 230.0, 1100.0),
                    _ => (0.38, 0.11, 140.0, 850.0),
                };
                let pos = (lerp(0.52, 0.90, art) + pos_var).clamp(0.1, 0.96);
                // A slap is a much shorter contact than a flat-finger open tone,
                // which is most of why it is brighter.
                let fc = lerp(fc_open, fc_slap, art) + lerp(700.0, 3000.0, art) * hard;
                let t60 = lerp(t_open, t_slap, art) * dec;
                self.membrane(base, &MEMBRANE[..9], pos, fc, t60, 0.9, 1.0, &mut r);
                if kind == PercKind::Djembe {
                    // The goblet's air column sounds well below the head on a
                    // centre bass stroke and disappears on a slap.
                    self.add_partial(base * 0.47, 0.22 * dec, 0.85 * (1.0 - art), 0.0);
                }
                self.add_band(
                    lerp(2200.0, 4600.0, art) + 1800.0 * hard,
                    0.8,
                    (0.25 + 0.75 * art) * hard * hard * nz,
                    0.0004,
                    lerp(0.020, 0.050, art),
                    0.0,
                );
                match kind {
                    PercKind::Conga => self.set_body(&[
                        BodyPeak {
                            freq: 150.0,
                            q: 2.0,
                            gain_db: 5.0,
                        },
                        BodyPeak {
                            freq: 480.0,
                            q: 1.0,
                            gain_db: 2.0,
                        },
                    ]),
                    PercKind::Bongo => self.set_body(&[
                        BodyPeak {
                            freq: 620.0,
                            q: 1.5,
                            gain_db: 4.0,
                        },
                        BodyPeak {
                            freq: 1300.0,
                            q: 1.0,
                            gain_db: 2.0,
                        },
                    ]),
                    // Djembe: the goblet Helmholtz mode near 95 Hz is fixed by the
                    // body volume and does not move when you tune the head.
                    _ => self.set_body(&[
                        BodyPeak {
                            freq: 95.0,
                            q: 2.5,
                            gain_db: 6.0,
                        },
                        BodyPeak {
                            freq: 450.0,
                            q: 1.0,
                            gain_db: 2.0,
                        },
                        BodyPeak {
                            freq: 1900.0,
                            q: 0.9,
                            gain_db: 2.0,
                        },
                    ]),
                }
                drop_semis = 1.4 * pd;
                drop_tau = 0.025;
                noise = 0.7;
            }
            PercKind::Tabla => {
                let pos = (lerp(0.45, 0.92, art) + pos_var).clamp(0.1, 0.96);
                let fc = 900.0 + lerp(2500.0, 8000.0, art) * hard;
                let t60 = lerp(1.00, 0.09, art) * dec;
                self.ratio_membrane(base, &TABLA, pos, fc, t60, 0.7, 1.0, &mut r);
                self.add_band(
                    3000.0,
                    0.9,
                    (0.15 + 0.5 * art) * hard * nz,
                    0.0004,
                    0.020,
                    0.0,
                );
                self.set_body(&[
                    BodyPeak {
                        freq: 330.0,
                        q: 2.0,
                        gain_db: 3.0,
                    },
                    BodyPeak {
                        freq: 900.0,
                        q: 1.2,
                        gain_db: 2.0,
                    },
                ]);
                // Negative: the tabla bends *up*. Heel pressure on the bayan raises
                // the tension after the stroke, the opposite of a tom.
                drop_semis = -2.2 * pd;
                drop_tau = 0.090;
                modal = 1.25;
                noise = 0.5;
            }
            PercKind::Cajon => {
                // The tapa is a plywood plate, and the box behind it is a Helmholtz
                // resonator through the rear port - that is where the bass note
                // comes from, not from the plate.
                let fc = lerp(600.0, 2400.0, art) + lerp(1500.0, 7000.0, art) * hard;
                let t60 = lerp(0.28, 0.09, art) * dec;
                self.ratio_bank(base, &PLATE, fc, t60, 1.1, 1.0, 0.008, &mut r);
                self.add_partial(
                    96.0 * k.clamp(0.4, 3.0),
                    0.20 * dec,
                    1.30 * (1.0 - art),
                    0.0,
                );
                self.add_band(
                    2600.0,
                    0.7,
                    (0.20 + 0.75 * art) * hard * nz,
                    0.0004,
                    0.035,
                    0.0,
                );
                // Most modern cajons have snare wires stretched behind the tapa.
                self.add_band(5000.0, 0.5, 0.35 * nz, 0.0012, 0.09 * dec, 0.0008);
                self.set_body(&[
                    BodyPeak {
                        freq: 95.0,
                        q: 3.0,
                        gain_db: 7.0,
                    },
                    BodyPeak {
                        freq: 420.0,
                        q: 1.0,
                        gain_db: 2.0,
                    },
                    BodyPeak {
                        freq: 2200.0,
                        q: 0.9,
                        gain_db: 2.0 * art,
                    },
                ]);
                drop_semis = 2.0 * pd;
                drop_tau = 0.018;
                modal = 1.2;
                noise = 0.65;
            }
            // ---- bars, blocks and bells --------------------------------------
            PercKind::Woodblock => {
                let fc = 2500.0 + 9000.0 * hard;
                self.ratio_bank(base, &SLIT, fc, 0.075 * dec, 1.3, 1.0, 0.006, &mut r);
                self.add_band(5000.0, 0.6, 0.45 * hard * nz, 0.0002, 0.004, 0.0);
                self.set_body(&[BodyPeak {
                    freq: 1250.0,
                    q: 2.0,
                    gain_db: 4.0,
                }]);
                modal = 1.25;
                noise = 0.45;
            }
            PercKind::Claves => {
                let fc = 3000.0 + 11000.0 * hard;
                self.ratio_bank(base, &BAR, fc, 0.085 * dec, 0.9, 1.0, 0.005, &mut r);
                self.add_band(3500.0, 0.5, 0.55 * hard * nz, 0.0002, 0.0035, 0.0);
                self.set_body(&[BodyPeak {
                    freq: 2400.0,
                    q: 3.0,
                    gain_db: 4.0,
                }]);
                noise = 0.4;
            }
            PercKind::Cowbell => {
                let fc = 1500.0 + 9000.0 * hard;
                self.ratio_bank(base, &BELL, fc, 0.42 * dec, 0.45, 1.0, 0.004, &mut r);
                self.add_band(4200.0, 0.6, 0.35 * hard * nz, 0.0002, 0.012, 0.0);
                self.set_body(&[BodyPeak {
                    freq: 800.0,
                    q: 2.0,
                    gain_db: 3.0,
                }]);
                modal = 1.25;
                noise = 0.4;
            }
            PercKind::Agogo => {
                // A pair of bells about a fourth apart; articulation picks which
                // one the stick lands on.
                let bell = if art > 0.5 { base * 1.335 } else { base };
                let fc = 1800.0 + 10000.0 * hard;
                self.ratio_bank(bell, &AGOGO, fc, 0.38 * dec, 0.5, 1.0, 0.004, &mut r);
                self.add_band(5000.0, 0.6, 0.30 * hard * nz, 0.0002, 0.008, 0.0);
                self.set_body(&[BodyPeak {
                    freq: 1100.0,
                    q: 2.0,
                    gain_db: 3.0,
                }]);
                modal = 1.25;
                noise = 0.4;
            }
            // ---- metal ---------------------------------------------------------
            PercKind::Triangle => {
                // A bent rod loses almost nothing per cycle: damping exponent 0.18
                // and a T60 of seconds. Staggered onsets keep the attack from
                // collapsing into a click.
                let fc = 4000.0 + 14000.0 * hard;
                for (i, &ratio) in TRIANGLE_MODES.iter().enumerate() {
                    let f = base * ratio * (1.0 + 0.01 * r.bipolar());
                    let t = 4.5 * dec * ratio.powf(-0.18);
                    let d = r.range(0.0, 0.0015 * i as f32 + 1e-5);
                    self.add_partial(f, t, excite(f, fc), d);
                }
                self.add_band(9000.0, 0.5, 0.30 * hard * nz, 0.0002, 0.006, 0.0);
                self.set_body(&[BodyPeak {
                    freq: 3200.0,
                    q: 1.0,
                    gain_db: 2.0,
                }]);
                modal = 1.45;
                noise = 0.4;
                min_life = 0.2;
            }
            PercKind::Tambourine => {
                // Twenty tiny cymbals that never land at the same instant. The
                // scatter of onsets across 20-45 ms is most of the sound.
                let spread = lerp(0.022, 0.048, art);
                self.dense(
                    2800.0 * k,
                    11000.0 * k,
                    18,
                    0.75 * dec,
                    0.20 * dec,
                    1.0,
                    spread,
                    &mut r,
                );
                if art < 0.9 {
                    // Struck on the head rather than shaken: a short low thump.
                    self.membrane(
                        base,
                        &MEMBRANE[..4],
                        (0.55 + pos_var).clamp(0.1, 0.9),
                        900.0 + 3000.0 * hard,
                        0.09 * dec,
                        1.2,
                        0.55 * (1.0 - art),
                        &mut r,
                    );
                }
                self.add_band(7000.0, 0.4, 0.55 * nz, 0.0010, 0.22 * dec, 0.0);
                self.add_band(3600.0, 0.6, 0.30 * nz, 0.0015, 0.15 * dec, 0.0);
                modal = 2.0;
                noise = 0.55;
                min_life = 0.12;
            }
            PercKind::RideCymbal => {
                // The ride is the one cymbal with a defined pitch: a few strong low
                // partials (the ping, or the bell) sitting over the wash.
                let ping = lerp(0.55, 1.0, art);
                let fc = 3000.0 + 9000.0 * hard;
                for &ratio in RIDE_PING.iter() {
                    let f = base * ratio * (1.0 + 0.012 * r.bipolar());
                    let t = lerp(2.2, 1.2, art) * dec * ratio.powf(-0.35);
                    self.add_partial(f, t, ping * excite(f, fc), r.range(0.0, 0.002));
                }
                self.dense(
                    900.0 * k,
                    13000.0 * k,
                    20,
                    3.6 * dec,
                    1.4 * dec,
                    1.0,
                    0.020,
                    &mut r,
                );
                self.add_band(4200.0, 0.5, 0.50 * nz, 0.006, 2.6 * dec, 0.0);
                self.add_band(8000.0, 0.4, 0.40 * nz, 0.010, 2.0 * dec, 0.0);
                self.add_band(1600.0, 0.6, 0.25 * nz, 0.004, 1.6 * dec, 0.0);
                modal = 1.9;
                noise = 0.45;
                min_life = 0.3;
            }
            PercKind::CrashCymbal => {
                // Pure wash: no ping, a slower bloom, a wider band.
                self.dense(
                    380.0 * k,
                    14000.0 * k,
                    26,
                    3.2 * dec,
                    1.1 * dec,
                    1.0,
                    0.030,
                    &mut r,
                );
                self.add_band(3000.0, 0.45, 0.55 * nz, 0.012, 2.6 * dec, 0.0);
                self.add_band(6500.0, 0.40, 0.50 * nz, 0.018, 2.2 * dec, 0.0);
                self.add_band(1100.0, 0.50, 0.30 * nz, 0.008, 1.8 * dec, 0.0);
                self.add_band(10500.0, 0.40, 0.35 * nz, 0.020, 1.5 * dec, 0.0);
                modal = 2.3;
                noise = 0.50;
                min_life = 0.3;
            }
            PercKind::HiHatClosed | PercKind::HiHatOpen => {
                let open = kind == PercKind::HiHatOpen;
                let (t_lo, t_hi) = if open { (0.70, 0.28) } else { (0.055, 0.022) };
                self.dense(
                    3000.0 * k,
                    14000.0 * k,
                    16,
                    t_lo * dec,
                    t_hi * dec,
                    1.0,
                    0.0015,
                    &mut r,
                );
                self.add_band(
                    8000.0,
                    0.4,
                    0.75 * nz,
                    0.0004,
                    if open { 0.45 } else { 0.045 } * dec,
                    0.0,
                );
                self.add_band(
                    4500.0,
                    0.5,
                    0.45 * nz,
                    0.0006,
                    if open { 0.34 } else { 0.030 } * dec,
                    0.0,
                );
                self.add_band(
                    12000.0,
                    0.4,
                    0.40 * hard * nz,
                    0.0002,
                    if open { 0.26 } else { 0.018 } * dec,
                    0.0,
                );
                modal = if open { 1.7 } else { 2.2 };
                noise = if open { 0.50 } else { 0.55 };
            }
            // ---- scraped and shaken ---------------------------------------------
            PercKind::Guiro => {
                // A scrape is a pulse train: every ridge under the stick is its own
                // impulse into the gourd, so the body modes are re-excited 40-70
                // times a second instead of struck once.
                let fc = 2000.0 + 6000.0 * hard;
                for &f0 in [1.0f32, 1.62, 2.61].iter() {
                    let f = base * f0 * (1.0 + 0.01 * r.bipolar());
                    self.add_partial(f, 0.030 * dec, excite(f, fc), 0.0);
                }
                self.add_band(2600.0, 0.8, 0.55 * hard * nz, 0.0003, 0.012, 0.0);
                self.add_band(5200.0, 0.7, 0.40 * hard * nz, 0.0002, 0.008, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 900.0,
                        q: 1.5,
                        gain_db: 3.0,
                    },
                    BodyPeak {
                        freq: 2200.0,
                        q: 1.0,
                        gain_db: 2.0,
                    },
                ]);
                let teeth = lerp(20.0, 7.0, art) as u32 + r.below(4) as u32;
                self.rasp_left = teeth.max(3);
                self.rasp_period = (sr * r.range(0.015, 0.023)).max(4.0);
                self.rasp_accel = r.range(0.985, 1.02);
                self.rasp_amp = 1.0;
                self.rasp_retrig = true;
                self.rasp_timer = 1;
                // The first tooth is the attack. Without this the first ridge
                // also collects the one-shot strike every other Kind gets and
                // lands at roughly twice the level of the twenty behind it,
                // which reads as a click on the front of every scrape.
                self.auto_strike = false;
                min_life = self.rasp_left as f32 * self.rasp_period / sr + 0.08;
                modal = 0.72;
                noise = 0.48;
            }
            PercKind::Shaker => {
                // Beads against a shell: a burst of high noise with a real (not
                // instant) attack, granulated by the individual bead impacts.
                let atk = lerp(0.006, 0.0015, art);
                let ks = k.clamp(0.4, 2.0);
                self.add_band(6000.0 * ks, 0.5, 0.85 * nz, atk, 0.075 * dec, 0.0);
                self.add_band(
                    9500.0 * ks,
                    0.45,
                    0.55 * hard * nz,
                    atk * 0.8,
                    0.055 * dec,
                    0.0,
                );
                self.add_band(3200.0 * ks, 0.6, 0.35 * nz, atk * 1.4, 0.050 * dec, 0.0);
                self.rasp_left = 24 + r.below(20) as u32;
                self.rasp_period = (sr * r.range(0.0018, 0.0032)).max(4.0);
                self.rasp_accel = r.range(0.99, 1.03);
                self.rasp_amp = 0.55;
                self.rasp_retrig = false;
                self.rasp_timer = 1;
                min_life = 0.10;
                modal = 0.0;
                // The shaker is pure noise, so it takes the full benefit of the
                // envelope-peak correction in `add_band` and this makeup is
                // scaled to match: the three bands' envelopes used to top out
                // around 0.3, and 1.7 was compensating for that by hand at one
                // decay setting only.
                noise = 0.54;
            }
        }

        self.normalize();

        // Pitch envelope. Positive semitones = the head relaxes downward.
        self.drop_semis = drop_semis.clamp(-24.0, 24.0);
        if self.drop_semis.abs() > 0.01 {
            self.drop_env = 1.0;
            self.drop_active = true;
            self.drop_coeff = (-1.0 / (drop_tau.max(0.001) * sr)).exp();
            // Place the poles at the *initial* pitch before the first sample, so
            // the injected impulse is scaled for the frequency it starts at.
            self.retune();
        }

        // Makeup gain, capped by what the bank that actually survived Nyquist
        // can peak at. See `modal_crest`.
        self.modal_gain = modal.min(1.0 / self.modal_crest());
        self.noise_gain = noise;
        self.gain = vel * lvl_var;
        self.choke = 1.0;
        self.choking = false;

        // Lifetime. `max_life` is a hard guarantee the voice frees itself even if
        // the silence detector never trips.
        let mut longest = 0.05f32;
        for p in self.partials[..self.n_partials].iter() {
            longest = longest.max(p.t60);
        }
        for b in self.bands[..self.n_bands].iter() {
            longest = longest.max(b.t60);
        }
        let cap = ((20.0 * sr) as u32).max(1024);
        self.max_life = (((longest * 1.6 + 0.2 + min_life) * sr) as u32).clamp(64, cap);
        self.min_life = ((min_life * sr) as u32).min(self.max_life / 2);
        self.quiet_limit = (0.06 * sr) as u32 + 16;
        self.age = 0;
        self.quiet = 0;
        self.active = true;
        self.rng = r;
    }

    /// Re-place every pole for the current pitch-envelope offset. Run at control
    /// rate; a two-pole resonator whose angle moves keeps its stored energy, so
    /// this glides the ring rather than restarting it.
    fn retune(&mut self) {
        let mult =
            (2.0f32).powf((self.drop_semis * self.drop_env / 12.0).clamp(-2.0, 2.0)) * self.bend;
        let sr = self.sr;
        let nyq = sr * 0.47;
        for p in self.partials[..self.n_partials].iter_mut() {
            let target = p.freq * mult;
            if target > nyq {
                // The pitch envelope has lifted this partial over Nyquist. Pin
                // it to Nyquist and it rings at a frequency the instrument does
                // not have; leave the pole where it is and mute it instead, and
                // drop the stored energy so it cannot reappear mid-glide.
                p.gate = 0.0;
                p.mode.reset();
                p.inject = 0.0;
                continue;
            }
            p.gate = 1.0;
            let f = target.max(5.0);
            p.mode.set(f, p.t60, sr);
            p.inj_scale = (2.0 * PI * f / sr).sin().max(1e-4);
        }
    }
}

// ---------------------------------------------------------------------------
// Audio thread
// ---------------------------------------------------------------------------

impl PercVoice {
    /// Park anything that has decayed past inaudibility on exact zero.
    ///
    /// A short band or a fast partial keeps decaying long after it is silent,
    /// and a voice can easily outlive its fastest layer by a hundred T60s - the
    /// kick's 11 ms beater click against a 3.4 s voice, for instance. Once
    /// those states fall into the subnormal range every multiply on them
    /// becomes a microcoded stall on x86, and a kit's worth of voices grinding
    /// subnormals is an audible dropout rather than a rounding detail. Checked
    /// at control rate, which is often enough: the states pass through the
    /// subnormal range slowly compared to 16 samples.
    fn flush_denormals(&mut self) {
        for q in self.partials[..self.n_partials].iter_mut() {
            // 1e-20 is -400 dB; nothing musical lives down there.
            if q.mode.energy() < 1e-20 {
                q.mode.reset();
            }
        }
        for b in self.bands[..self.n_bands].iter_mut() {
            if b.fall < 1e-20 {
                b.fall = 0.0;
            }
        }
    }

    /// One mono sample. No allocation, no branching on anything unbounded, and
    /// every recursion here is a pole strictly inside the unit circle.
    pub fn render(&mut self, p: &PercParams) -> f32 {
        if !self.active {
            return 0.0;
        }

        self.ctl += 1;
        let tick = self.ctl >= CTL_DIV;
        if tick {
            self.ctl = 0;
        }

        // Pitch envelope: decays every sample, poles re-placed at control rate.
        if self.drop_active {
            self.drop_env *= self.drop_coeff;
            if tick {
                self.retune();
            }
            if self.drop_env < 0.002 {
                self.drop_env = 0.0;
                self.drop_active = false;
                self.retune();
            }
        }
        if tick {
            self.flush_denormals();
        }

        // Scrape / rattle: each tooth is an impulse into the body modes plus a
        // grain of noise.
        let mut click = 0.0f32;
        if self.rasp_left > 0 {
            self.rasp_timer = self.rasp_timer.saturating_sub(1);
            if self.rasp_timer == 0 {
                self.rasp_left -= 1;
                let amp = self.rasp_amp * self.rng.range(0.55, 1.0);
                let jitter = self.rng.range(0.82, 1.18);
                click = amp;
                for i in 0..self.n_partials {
                    let q = &mut self.partials[i];
                    q.inject += amp * q.weight * q.inj_scale;
                }
                if self.rasp_retrig {
                    for b in self.bands[..self.n_bands].iter_mut() {
                        b.fall = 1.0;
                        b.rise = 0.0;
                    }
                }
                self.rasp_period = (self.rasp_period * self.rasp_accel).clamp(4.0, 0.25 * self.sr);
                self.rasp_timer = ((self.rasp_period * jitter) as u32).max(2);
            }
        }

        // Modal bank.
        let auto = self.auto_strike;
        let mut modal = 0.0f32;
        for i in 0..self.n_partials {
            let q = &mut self.partials[i];
            if q.delay > 0 {
                q.delay -= 1;
                if q.delay == 0 && auto {
                    q.inject += q.weight * q.inj_scale;
                }
            }
            modal += q.mode.process_driven(q.inject) * q.gate;
            q.inject = 0.0;
        }

        // Shaped noise. One white sample feeds every band; the filters decorrelate
        // them, so there is no point paying for more.
        let white = self.rng.bipolar() + click;
        let mut noise = 0.0f32;
        for i in 0..self.n_bands {
            let b = &mut self.bands[i];
            let y = b.bp.process(white);
            if b.delay > 0 {
                b.delay -= 1;
            } else {
                b.rise += (1.0 - b.rise) * b.rise_k;
                b.fall *= b.fall_k;
                noise += y * b.amp * b.rise * b.fall;
            }
        }

        let mut out = modal * self.modal_gain + noise * self.noise_gain;
        for i in 0..self.n_body {
            out = self.body[i].process(out);
        }
        out *= self.gain * self.choke * p.level.clamp(0.0, 4.0);
        if self.choking {
            self.choke *= self.choke_k;
        }

        if !out.is_finite() {
            // Should be unreachable, but a stuck NaN would poison the whole mix.
            self.reset();
            return 0.0;
        }
        let out = soft_clip(out);

        self.age += 1;
        if out.abs() < 2e-4 {
            self.quiet += 1;
        } else {
            self.quiet = 0;
        }
        if self.age >= self.max_life || (self.age > self.min_life && self.quiet > self.quiet_limit)
        {
            self.active = false;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    const SR: f32 = 48_000.0;

    fn render_n(kind: PercKind, freq: f32, vel: f32, n: usize, sr: f32, seed: u64) -> Vec<f32> {
        let mut v = PercVoice::new(sr);
        let mut rng = Rng::new(seed);
        let p = PercParams {
            kind,
            ..Default::default()
        };
        v.note_on(freq, vel, &p, &mut rng);
        (0..n).map(|_| v.render(&p)).collect()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    #[test]
    fn every_kind_is_audible_at_several_pitches() {
        for &kind in PercKind::ALL {
            for &note in &[36.0f32, 48.0, 60.0, 72.0] {
                let f = crate::note::note_to_hz(note);
                let buf = render_n(
                    kind,
                    f,
                    1.0,
                    (SR * 1.5) as usize,
                    SR,
                    0xC0FFEE + note as u64,
                );
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} at note {} is near-silent: peak {}",
                    kind.name(),
                    note,
                    pk
                );
                assert!(
                    pk <= 1.5,
                    "{} at note {} is out of range: peak {}",
                    kind.name(),
                    note,
                    pk
                );
                assert!(
                    buf.iter().all(|x| x.is_finite()),
                    "{} produced a non-finite sample",
                    kind.name()
                );
            }
        }
    }

    #[test]
    fn bounded_across_sample_rates_and_extreme_params() {
        for &sr in &[44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
            for &kind in PercKind::ALL {
                let mut v = PercVoice::new(sr);
                let mut rng = Rng::new(7);
                // Everything cranked: loud, hard, long, maximum noise and drop.
                let p = PercParams {
                    kind,
                    tune: 24.0,
                    decay: 4.0,
                    hardness: 1.0,
                    articulation: 1.0,
                    pitch_drop: 2.0,
                    noise: 2.0,
                    humanize: 1.0,
                    level: 4.0,
                    ..Default::default()
                };
                // 20 Hz to 8 kHz of playable range.
                for &f in &[20.0f32, 110.0, 1000.0, 8000.0] {
                    v.note_on(f, 1.0, &p, &mut rng);
                    let mut pk = 0.0f32;
                    for _ in 0..(sr * 0.6) as usize {
                        let s = v.render(&p);
                        assert!(
                            s.is_finite(),
                            "{} @ {} Hz / {} Hz SR: non-finite",
                            kind.name(),
                            f,
                            sr
                        );
                        pk = pk.max(s.abs());
                    }
                    assert!(
                        pk <= 1.5,
                        "{} @ {} Hz / {} Hz SR: peak {}",
                        kind.name(),
                        f,
                        sr,
                        pk
                    );
                }
            }
        }
    }

    #[test]
    fn voice_frees_itself_after_note_off() {
        for &kind in PercKind::ALL {
            let mut v = PercVoice::new(SR);
            let mut rng = Rng::new(11);
            let p = PercParams {
                kind,
                decay: 1.0,
                ..Default::default()
            };
            v.note_on(220.0, 1.0, &p, &mut rng);
            assert!(
                v.is_active(),
                "{} inactive right after note_on",
                kind.name()
            );
            v.note_off();
            // Every Kind must free up inside 12 s even though one-shots ignore
            // note_off and ring to completion.
            let mut frames = 0usize;
            let limit = (SR * 12.0) as usize;
            while v.is_active() && frames < limit {
                v.render(&p);
                frames += 1;
            }
            assert!(
                !v.is_active(),
                "{} never went inactive ({} s)",
                kind.name(),
                frames as f32 / SR
            );
        }
    }

    #[test]
    fn open_hi_hat_chokes_on_note_off() {
        let p = PercParams {
            kind: PercKind::HiHatOpen,
            ..Default::default()
        };
        let mut v = PercVoice::new(SR);
        let mut rng = Rng::new(3);

        v.note_on(261.6, 1.0, &p, &mut rng);
        let mut free_run = 0usize;
        while v.is_active() && free_run < (SR * 5.0) as usize {
            v.render(&p);
            free_run += 1;
        }

        v.note_on(261.6, 1.0, &p, &mut rng);
        for _ in 0..(SR * 0.05) as usize {
            v.render(&p);
        }
        v.note_off();
        let mut choked = 0usize;
        while v.is_active() && choked < (SR * 5.0) as usize {
            v.render(&p);
            choked += 1;
        }
        assert!(
            choked * 4 < free_run,
            "open hat did not choke: {} samples after note_off vs {} free",
            choked,
            free_run
        );
    }

    #[test]
    fn note_on_clears_a_stolen_voice() {
        let long = PercParams {
            kind: PercKind::CrashCymbal,
            ..Default::default()
        };
        let short = PercParams {
            kind: PercKind::Woodblock,
            humanize: 0.0,
            ..Default::default()
        };
        let mut v = PercVoice::new(SR);
        let mut rng = Rng::new(5);

        // Reference: the woodblock on its own.
        v.note_on(261.6, 1.0, &short, &mut rng);
        let solo: Vec<f32> = (0..2048).map(|_| v.render(&short)).collect();

        // Steal a ringing crash with the same woodblock; the tail must not survive.
        let mut v2 = PercVoice::new(SR);
        let mut rng2 = Rng::new(5);
        v2.note_on(261.6, 1.0, &long, &mut rng2);
        for _ in 0..(SR * 0.2) as usize {
            v2.render(&long);
        }
        let mut rng3 = Rng::new(5);
        v2.note_on(261.6, 1.0, &short, &mut rng3);
        let stolen: Vec<f32> = (0..2048).map(|_| v2.render(&short)).collect();

        for (a, b) in solo.iter().zip(stolen.iter()) {
            assert!((a - b).abs() < 1e-6, "stolen voice carried state over");
        }
    }

    #[test]
    fn membrane_ratios_are_the_bessel_set() {
        // Guards the one constant that matters most in this file.
        let expect = [1.000f32, 1.593, 2.135, 2.295, 2.653, 2.917, 3.155, 3.500];
        for (i, &e) in expect.iter().enumerate() {
            let got = MEMBRANE[i].1 / J01;
            assert!((got - e).abs() < 0.002, "mode {}: {} vs {}", i, got, e);
        }
    }

    #[test]
    fn pitch_tracks_the_played_note() {
        // Tabla and the toms are the Kinds with a defined pitch. Disable the glide
        // and the per-hit detune so the fundamental sits where it is supposed to.
        const N: usize = 32_768;
        let bin_hz = SR / N as f32;
        for &(kind, nominal) in &[
            (PercKind::Tabla, 300.0f32),
            (PercKind::RackTom, 180.0),
            (PercKind::FloorTom, 98.0),
        ] {
            for &semis in &[-12.0f32, 0.0, 7.0] {
                let mut v = PercVoice::new(SR);
                let mut rng = Rng::new(21);
                let p = PercParams {
                    kind,
                    tune: semis,
                    key_track: 1.0,
                    pitch_drop: 0.0,
                    humanize: 0.0,
                    decay: 1.5,
                    articulation: 0.0,
                    ..Default::default()
                };
                v.note_on(KEY_REF_HZ, 0.8, &p, &mut rng);
                let buf: Vec<f32> = (0..N).map(|_| v.render(&p)).collect();
                let expected = nominal * semitones_to_ratio(semis);
                let got = dominant_bin(&buf) as f32 * bin_hz;
                let err = (got - expected).abs() / expected;
                assert!(
                    err < 0.06,
                    "{} tuned {:+} st: dominant {:.1} Hz, expected {:.1} Hz",
                    kind.name(),
                    semis,
                    got,
                    expected
                );
            }
        }
    }

    #[test]
    fn harder_hits_are_brighter_not_just_louder() {
        // The contact-time model must move spectral energy upward with velocity.
        for &kind in &[PercKind::AcousticSnare, PercKind::RackTom, PercKind::Conga] {
            let centroid = |vel: f32| -> f32 {
                let mut v = PercVoice::new(SR);
                let mut rng = Rng::new(99);
                let p = PercParams {
                    kind,
                    humanize: 0.0,
                    ..Default::default()
                };
                v.note_on(220.0, vel, &p, &mut rng);
                let buf: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
                let mag = crate::fft::magnitude_spectrum(&buf);
                let (mut num, mut den) = (0.0f32, 1e-9f32);
                for (i, &m) in mag.iter().enumerate().skip(1) {
                    num += i as f32 * m;
                    den += m;
                }
                num / den
            };
            let soft = centroid(0.15);
            let hard = centroid(1.0);
            assert!(
                hard > soft * 1.05,
                "{}: centroid {} soft vs {} hard - velocity is not changing timbre",
                kind.name(),
                soft,
                hard
            );
        }
    }

    #[test]
    fn repeated_hits_differ() {
        // The machine-gun check: two hits with humanize on must not be identical.
        for &kind in &[PercKind::AcousticSnare, PercKind::Conga, PercKind::Shaker] {
            let p = PercParams {
                kind,
                humanize: 1.0,
                ..Default::default()
            };
            let mut v = PercVoice::new(SR);
            let mut rng = Rng::new(1234);
            v.note_on(220.0, 0.9, &p, &mut rng);
            let a: Vec<f32> = (0..4096).map(|_| v.render(&p)).collect();
            v.note_on(220.0, 0.9, &p, &mut rng);
            let b: Vec<f32> = (0..4096).map(|_| v.render(&p)).collect();
            let diff: f32 = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).sum();
            assert!(
                diff > 1.0,
                "{}: consecutive hits are near-identical",
                kind.name()
            );
        }
    }

    #[test]
    fn articulation_shortens_and_brightens_hand_drums() {
        for &kind in &[
            PercKind::Conga,
            PercKind::Bongo,
            PercKind::Djembe,
            PercKind::Tabla,
        ] {
            let energy = |art: f32| -> f32 {
                let mut v = PercVoice::new(SR);
                let mut rng = Rng::new(77);
                let p = PercParams {
                    kind,
                    articulation: art,
                    humanize: 0.0,
                    ..Default::default()
                };
                v.note_on(220.0, 0.9, &p, &mut rng);
                // Skip the transient; compare what is left ringing.
                for _ in 0..(SR * 0.20) as usize {
                    v.render(&p);
                }
                (0..4096).map(|_| v.render(&p).abs()).sum()
            };
            assert!(
                energy(0.0) > energy(1.0) * 1.5,
                "{}: the slap does not decay faster than the open tone",
                kind.name()
            );
        }
    }

    #[test]
    fn pitch_drop_actually_drops() {
        // The first cycle of a kick must be measurably higher than the tail.
        let p = PercParams {
            kind: PercKind::AcousticKick,
            humanize: 0.0,
            pitch_drop: 1.0,
            ..Default::default()
        };
        let mut v = PercVoice::new(SR);
        let mut rng = Rng::new(42);
        v.note_on(KEY_REF_HZ, 1.0, &p, &mut rng);
        let buf: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
        let head = dominant_bin(&buf[..1024]) as f32 * (SR / 1024.0);
        let tail = dominant_bin(&buf[2048..6144]) as f32 * (SR / 4096.0);
        assert!(
            head > tail * 1.3,
            "kick pitch envelope is flat: {:.1} Hz head vs {:.1} Hz tail",
            head,
            tail
        );
    }

    #[test]
    fn kinds_are_level_matched() {
        // A kit is unusable if one Kind is 20 dB under the next. At full velocity
        // every Kind should land in the same window, comfortably under the
        // saturator rather than leaning on it.
        for &kind in PercKind::ALL {
            let buf = render_n(kind, KEY_REF_HZ, 1.0, (SR * 2.0) as usize, SR, 1);
            let pk = peak(&buf);
            assert!(
                (0.5..=1.2).contains(&pk),
                "{} is off the house level: peak {:.3}",
                kind.name(),
                pk
            );
        }
    }

    /// Peak of one sample of every Kind, measured *before* `soft_clip` by
    /// rendering at `level` 0.1 and scaling back up. Everything ahead of the
    /// saturator is linear in `level`, so this recovers the true peak to well
    /// under a percent.
    fn raw_peak(kind: PercKind, p: &PercParams, sr: f32, f: f32, seed: u64, secs: f32) -> f32 {
        let mut v = PercVoice::new(sr);
        let mut rng = Rng::new(seed);
        let p = PercParams {
            kind,
            level: 0.1,
            ..p.clone()
        };
        v.note_on(f, 1.0, &p, &mut rng);
        let mut pk = 0.0f32;
        for _ in 0..(sr * secs) as usize {
            pk = pk.max(v.render(&p).abs());
        }
        pk * 10.0
    }

    #[test]
    fn band_envelope_peak_model_matches_the_recursion() {
        // `add_band` divides `amp` by the analytic peak of `rise * fall` so that
        // `amp` means the level the band actually reaches. If that closed form
        // ever drifts from the recursion it is silently mis-scaling every noise
        // layer in the file, so pin it here.
        for &(a, t60) in &[
            (0.006f32, 0.075f32),
            (0.0015, 0.30),
            (0.006, 0.00375),
            (0.0004, 0.032),
            (0.020, 0.075),
            (0.0002, 0.004),
        ] {
            let sr = 48_000.0f32;
            let a_s = (a * sr).max(1.0);
            let t_s = (t60 * sr).max(1.0);
            let rise_k = 1.0 - (-1.0 / a_s).exp();
            let fall_k = (-6.9078 / t_s).exp();
            let (mut rise, mut fall, mut pk) = (0.0f32, 1.0f32, 0.0f32);
            for _ in 0..(sr * 2.0) as usize {
                rise += (1.0 - rise) * rise_k;
                fall *= fall_k;
                pk = pk.max(rise * fall);
            }
            let rho = 6.9078 * a_s / t_s;
            let model = (rho / (1.0 + rho)).powf(rho) / (1.0 + rho);
            assert!(
                (pk - model).abs() < 0.02 * pk,
                "a={} t60={}: model {} vs measured {}",
                a,
                t60,
                model,
                pk
            );
        }
    }

    #[test]
    fn decay_changes_length_not_level() {
        // `decay` scales every T60. It must not move the *level*, and before the
        // envelope-peak correction in `add_band` it moved the noise layer by up
        // to 29 dB - enough to drive the snare and the shaker into hard clipping
        // at decay 4 while leaving them correct at decay 1.
        for &kind in PercKind::ALL {
            let at = |dec: f32| {
                let p = PercParams {
                    kind,
                    decay: dec,
                    humanize: 0.0,
                    ..Default::default()
                };
                raw_peak(kind, &p, SR, KEY_REF_HZ, 5, 3.0)
            };
            let (lo, mid, hi) = (at(0.25), at(1.0), at(4.0));
            let max = lo.max(mid).max(hi);
            let min = lo.min(mid).min(hi);
            assert!(
                max <= min * 1.6,
                "{}: decay moves the level - {:.3} / {:.3} / {:.3} at decay 0.25 / 1 / 4",
                kind.name(),
                lo,
                mid,
                hi
            );
        }
    }

    #[test]
    fn no_kind_hard_clips_at_ordinary_settings() {
        // `soft_clip` bounds the output at +/-1.333 for any input, so nothing can
        // blow up - but an input past 2.0 is *flat-topped*, not gently saturated.
        // No Kind may reach that on the settings a player actually uses.
        for &kind in PercKind::ALL {
            for &sr in &[44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
                for &f in &[55.0f32, 261.6, 1000.0, 4000.0] {
                    let p = PercParams {
                        kind,
                        ..Default::default()
                    };
                    let pk = raw_peak(kind, &p, sr, f, 17, 0.6);
                    assert!(
                        pk < 1.5,
                        "{} @ {} Hz / {} Hz SR peaks {:.3} before the saturator",
                        kind.name(),
                        f,
                        sr,
                        pk
                    );
                }
            }
        }
    }

    #[test]
    fn over_nyquist_partials_are_muted_not_pinned() {
        // The pitch envelope starts a kick an octave high and a cajon a tone
        // high. A partial that lands over Nyquist has to be silenced: clamping
        // it to Nyquist instead leaves a mode ringing at a frequency the
        // instrument does not have, and it stays there for the whole glide.
        let mut rng = Rng::new(9);
        let mut exercised = 0usize;
        for &sr in &[44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
            let mut v = PercVoice::new(sr);
            for &kind in PercKind::ALL {
                for &tune in &[0.0f32, 12.0, 24.0, 36.0] {
                    for &f in &[261.6f32, 1000.0, 4000.0, 8000.0] {
                        let p = PercParams {
                            kind,
                            tune,
                            pitch_drop: 2.0,
                            humanize: 0.0,
                            ..Default::default()
                        };
                        v.note_on(f, 1.0, &p, &mut rng);
                        let nyq = sr * 0.47;
                        for _ in 0..96 {
                            v.render(&p);
                            let mult =
                                (2.0f32).powf((v.drop_semis * v.drop_env / 12.0).clamp(-2.0, 2.0));
                            for q in v.partials[..v.n_partials].iter() {
                                if q.freq * mult > nyq * 1.0001 {
                                    exercised += 1;
                                    assert!(
                                        q.gate == 0.0,
                                        "{} tuned {:+} at {} Hz SR: {:.0} Hz partial is over \
                                         Nyquist but still sounding",
                                        kind.name(),
                                        tune,
                                        sr,
                                        q.freq * mult
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(exercised > 0, "the over-Nyquist path was never reached");
    }

    #[test]
    fn a_collapsed_modal_bank_stays_level() {
        // Tune a cymbal or a tambourine up far enough and most of its modes go
        // over Nyquist and are dropped. The handful left behind are struck
        // together and *do* sum coherently, so a makeup gain calibrated for a
        // wide bank's crest suddenly has nothing to spread the energy over.
        // Before `modal_crest` capped it, this pinned the output flat against
        // the saturator.
        for &kind in &[
            PercKind::Tambourine,
            PercKind::CrashCymbal,
            PercKind::RideCymbal,
            PercKind::HiHatClosed,
            PercKind::HiHatOpen,
            PercKind::Triangle,
        ] {
            for &tune in &[0.0f32, 12.0, 24.0, 36.0] {
                for &f in &[261.6f32, 2000.0, 8000.0] {
                    let p = PercParams {
                        kind,
                        tune,
                        ..Default::default()
                    };
                    let pk = raw_peak(kind, &p, 44_100.0, f, 23, 0.5);
                    assert!(
                        pk < 1.5,
                        "{} tuned {:+} at {} Hz peaks {:.3}: the bank collapsed and the \
                         makeup gain did not follow",
                        kind.name(),
                        tune,
                        f,
                        pk
                    );
                }
            }
        }
    }

    #[test]
    fn bounded_and_finite_over_the_whole_param_space() {
        let mut rng = Rng::new(0xDEAD);
        for &sr in &[44_100.0f32, 96_000.0, 192_000.0] {
            let mut v = PercVoice::new(sr);
            for &kind in PercKind::ALL {
                for &tune in &[-36.0f32, 0.0, 36.0] {
                    for &dec in &[0.05f32, 1.0, 4.0] {
                        for &art in &[0.0f32, 1.0] {
                            for &f in &[20.0f32, 261.6, 2000.0, 8000.0] {
                                let p = PercParams {
                                    kind,
                                    tune,
                                    key_track: 1.0,
                                    decay: dec,
                                    hardness: 1.0,
                                    articulation: art,
                                    pitch_drop: 2.0,
                                    noise: 2.0,
                                    humanize: 1.0,
                                    level: 4.0,
                                };
                                v.note_on(f, 1.0, &p, &mut rng);
                                for _ in 0..(sr * 0.25) as usize {
                                    let s = v.render(&p);
                                    assert!(
                                        s.is_finite() && s.abs() <= 1.3334,
                                        "{} sr{} tune{} dec{} art{} f{}: {}",
                                        kind.name(),
                                        sr,
                                        tune,
                                        dec,
                                        art,
                                        f,
                                        s
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_voice_frees_itself_and_is_never_cut_while_loud() {
        // A voice that never goes inactive is a leak; one that goes inactive
        // while still audible is a click in the middle of the tail.
        let mut rng = Rng::new(4242);
        for &sr in &[44_100.0f32, 192_000.0] {
            let mut v = PercVoice::new(sr);
            for &kind in PercKind::ALL {
                for &dec in &[0.05f32, 1.0, 4.0] {
                    for &art in &[0.0f32, 1.0] {
                        let p = PercParams {
                            kind,
                            decay: dec,
                            articulation: art,
                            humanize: 1.0,
                            ..Default::default()
                        };
                        v.note_on(261.6, 1.0, &p, &mut rng);
                        let limit = (sr * 30.0) as usize;
                        let mut n = 0usize;
                        let mut recent = 0.0f32;
                        while v.is_active() && n < limit {
                            let s = v.render(&p);
                            if n % 256 == 0 {
                                recent = 0.0;
                            }
                            recent = recent.max(s.abs());
                            n += 1;
                        }
                        assert!(
                            !v.is_active(),
                            "{} dec{} art{} never freed at {} Hz SR",
                            kind.name(),
                            dec,
                            art,
                            sr
                        );
                        assert!(
                            recent < 0.02,
                            "{} dec{} art{} was cut at {:.4} - audible click",
                            kind.name(),
                            dec,
                            art,
                            recent
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_kind_stays_audible_across_the_keyboard() {
        // A Kind must not vanish because tuning pushed its whole bank over
        // Nyquist.
        for &sr in &[44_100.0f32, 48_000.0, 192_000.0] {
            for &kind in PercKind::ALL {
                for &tune in &[-24.0f32, 0.0, 24.0] {
                    for &f in &[20.0f32, 261.6, 2000.0, 8000.0] {
                        let p = PercParams {
                            kind,
                            tune,
                            ..Default::default()
                        };
                        let pk = raw_peak(kind, &p, sr, f, 31, 0.5);
                        assert!(
                            pk > 0.05,
                            "{} tuned {:+} at {} Hz / {} Hz SR is near-silent: {:.4}",
                            kind.name(),
                            tune,
                            f,
                            sr,
                            pk
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_scrape_has_no_extra_strike_on_the_first_tooth() {
        // The guiro's partials are excited by the pulse train and nothing else.
        // If they also collected the one-shot strike every other Kind gets, the
        // first ridge would land at roughly twice the level of the rest of the
        // scrape - a click on the front of every note.
        let p = PercParams {
            kind: PercKind::Guiro,
            humanize: 0.0,
            ..Default::default()
        };
        let mut v = PercVoice::new(SR);
        let mut rng = Rng::new(8);
        v.note_on(261.6, 1.0, &p, &mut rng);
        let buf: Vec<f32> = (0..(SR * 0.5) as usize).map(|_| v.render(&p)).collect();
        // Peak of the first tooth against the loudest of the rest.
        let first = peak(&buf[..(SR * 0.010) as usize]);
        let rest = peak(&buf[(SR * 0.010) as usize..]);
        assert!(
            first < rest * 1.6,
            "first tooth {:.3} against {:.3} for the rest of the scrape",
            first,
            rest
        );
    }

    #[test]
    fn nothing_is_left_grinding_on_denormals() {
        // A voice routinely outlives its fastest layer by a hundred T60s - the
        // kick's 11 ms beater click sits inside a 3.5 s voice at decay 4. Left
        // alone those states decay straight through the subnormal range and
        // park there, and on x86 every subnormal multiply is a microcoded
        // stall: a kit's worth of voices doing that is a dropout, not a
        // rounding detail. `flush_denormals` parks them on exact zero.
        for &kind in PercKind::ALL {
            for &dec in &[0.05f32, 1.0, 4.0] {
                let p = PercParams {
                    kind,
                    decay: dec,
                    ..Default::default()
                };
                let mut v = PercVoice::new(SR);
                let mut rng = Rng::new(64);
                v.note_on(261.6, 1.0, &p, &mut rng);
                let mut n = 0usize;
                while v.is_active() && n < (SR * 25.0) as usize {
                    v.render(&p);
                    n += 1;
                    if n % 64 != 0 {
                        continue;
                    }
                    for q in v.partials[..v.n_partials].iter() {
                        let e = q.mode.energy();
                        assert!(
                            e == 0.0 || e >= f32::MIN_POSITIVE,
                            "{} decay {}: mode state subnormal ({:e}) at {:.2}s",
                            kind.name(),
                            dec,
                            e,
                            n as f32 / SR
                        );
                    }
                    for b in v.bands[..v.n_bands].iter() {
                        assert!(
                            b.fall == 0.0 || b.fall >= f32::MIN_POSITIVE,
                            "{} decay {}: band envelope subnormal ({:e}) at {:.2}s",
                            kind.name(),
                            dec,
                            b.fall,
                            n as f32 / SR
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn params_roundtrip_json() {
        for &kind in PercKind::ALL {
            let p = PercParams {
                kind,
                ..Default::default()
            };
            let s = serde_json::to_string(&p).expect("serialize");
            let back: PercParams = serde_json::from_str(&s).expect("deserialize");
            assert_eq!(back.kind, kind, "{} did not round-trip", kind.name());
        }
    }
}
