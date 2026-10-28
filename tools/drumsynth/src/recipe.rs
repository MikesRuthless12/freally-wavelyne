//! The recipes: what `kits/<kit>.toml` may say, and the rules it is
//! held to when the kits are read.
//!
//! A kit file names the kit and lists its sounds (`[[sound]]`). A sound is a
//! sum of **parts** — `part = [ { kind = "tone", … }, … ]`, one inline table
//! each — then the sound's own drive, filters, gate and (for a reverse
//! sound) its turn backwards. Every number is in seconds, hertz or decibels.
//!
//! **The parts** (`kind`):
//!
//! - `tone` — an oscillator (`wave`: sine, triangle, square, saw) at `freq`,
//!   starting at `sweep` and falling (or rising) to `freq` — exponentially
//!   with time constant `sweep_time`, or in a straight line of pitch over
//!   `sweep_time` with `sweep_log = true`. `drive` saturates it (more when
//!   struck harder).
//! - `noise` — white noise, or sparse grains (`density` per second, a
//!   shaker's beads); `bursts` > 1 claps it: `bursts − 1` short bursts
//!   (`burst_decay`) `spacing` apart, then the last carrying the envelope.
//! - `metal` — square oscillators at the inharmonic `freqs`, summed: the
//!   electronic hats, cymbals and cowbells. Free-running: each hit catches
//!   them at new phases.
//! - `modal` — a struck body as a bank of decaying modes (`model`):
//!   `membrane` (a drum head's circular-membrane modes, weighted by where it
//!   is struck, `strike` 0 = centre to 1 = edge), `plate` (a cymbal's or
//!   hat's many inharmonic modes, `modes` of them from `freq` to `top`) or
//!   `free` (the `ratios`, `amps` and `decays` given: a bar, a bell, a
//!   block). Its `decay` is its lowest mode's (60 dB), shorter up the
//!   modes by `tilt`; `slope` tilts their loudness. The `exciter` strikes
//!   it: a stick's `pulse` (its `contact` time shorter, so brighter, when
//!   struck harder), a `noise` burst, or a `brush`'s bristles. `bend` is the
//!   head's pitch glide after the strike; `extra` adds that many dense upper
//!   modes up to `top` (at `extra_gain`); `bloom` fades the modes from
//!   `bloom_from` up in slowly, as a cymbal's energy climbs.
//! - `wires` — a snare's wires: noise that rattles while the head (the part
//!   `follow` names, an earlier `modal` part) moves past `threshold`.
//!
//! **Every part** may have an envelope (`attack`, `curve`, `hold`, `decay`
//! — the time to fall by 60 dB — and a slower `tail` at `tail_gain`;
//! `bloom` fades it in slowly, a cymbal's wash), filters (`hp`, `lp`, `bp`
//! with `q`; `glide_to` moves the low- or band-pass there over
//! `glide_time`), a `delay`, a `gain`, and its velocity response:
//! `vel_gain` (loudness ∝ velocity^`vel_gain`) and `vel_bright` (the
//! low- and band-pass this many octaves lower at the softest layer).
//! In a stereo sound, `pan` places it and `width` (0 to 1) decorrelates its
//! two sides.
//!
//! **A part's `gain` is its peak against the others'**: each part is
//! levelled to its own peak before its gain (and its velocity's) is applied,
//! so `gain = 0.25` is a part peaking a quarter as high as one at `1`.

use serde::Deserialize;

/// A kit file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KitFile {
    pub id: String,
    /// The Studio kit: modal synthesis, three perspectives.
    pub acoustic: bool,
    #[serde(rename = "sound")]
    pub sounds: Vec<Sound>,
}

const fn neg_one() -> f64 {
    -1.0
}
const fn default_release() -> f64 {
    0.06
}
const fn default_detune() -> f64 {
    0.004
}

/// One sound's recipe.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sound {
    pub id: String,
    /// The General MIDI drum notes it sounds.
    pub notes: Vec<u8>,
    #[serde(default)]
    pub choke: Option<u8>,
    /// Two channels at the Close perspective (electronic kits only).
    #[serde(default)]
    pub stereo: bool,
    /// The longest it may ring (seconds); each render ends where its tail does.
    pub length: f64,
    /// The loudest layer's peak (dBFS), −6 to −0.3.
    #[serde(default = "neg_one")]
    pub peak: f64,
    /// Saturation of the whole sound (0 none).
    #[serde(default)]
    pub drive: f64,
    #[serde(default)]
    pub hp: Option<f64>,
    #[serde(default)]
    pub lp: Option<f64>,
    /// A gate (seconds): the sound held this long, then closed fast.
    #[serde(default)]
    pub gate: Option<f64>,
    /// Played backwards, its new end falling away over `release` seconds.
    #[serde(default)]
    pub reverse: bool,
    #[serde(default = "default_release")]
    pub release: f64,
    /// How far apart the two round robins are tuned (a fraction).
    #[serde(default = "default_detune")]
    pub detune: f64,
    /// Where the piece stands (metres, the kit's setup: `+x` the drummer's
    /// right, `+y` away from the drummer, `+z` up) — the acoustic kit's
    /// overheads and room hear it from there.
    #[serde(default)]
    pub position: Option<[f64; 3]>,
    #[serde(rename = "part")]
    pub parts: Vec<Part>,
}

/// A part's kind (see the module's docs).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    #[default]
    Tone,
    Noise,
    Metal,
    Modal,
    Wires,
}

/// A `tone`'s waveform.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Wave {
    #[default]
    Sine,
    Triangle,
    Square,
    Saw,
}

/// A `modal` part's body.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Model {
    #[default]
    Membrane,
    Plate,
    Free,
}

/// What strikes a `modal` part.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Exciter {
    #[default]
    Pulse,
    Noise,
    Brush,
}

/// One part of a sound (see the module's docs for what each field does).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Part {
    pub kind: Kind,
    pub gain: f64,
    pub delay: f64,
    pub attack: f64,
    pub curve: f64,
    pub hold: f64,
    pub decay: Option<f64>,
    pub tail: Option<f64>,
    pub tail_gain: f64,
    pub bloom: f64,
    pub vel_gain: f64,
    pub vel_bright: f64,
    pub hp: Option<f64>,
    pub lp: Option<f64>,
    pub bp: Option<f64>,
    pub q: f64,
    pub glide_to: Option<f64>,
    pub glide_time: f64,
    pub pan: f64,
    pub width: f64,
    // tone
    pub wave: Wave,
    pub freq: f64,
    pub sweep: Option<f64>,
    pub sweep_time: f64,
    pub sweep_log: bool,
    pub vel_sweep: f64,
    pub drive: f64,
    // metal
    pub freqs: Vec<f64>,
    // noise
    pub bursts: u32,
    pub spacing: f64,
    pub burst_decay: f64,
    pub density: f64,
    // modal
    pub model: Model,
    pub modes: usize,
    pub strike: f64,
    pub tilt: f64,
    pub slope: f64,
    pub warp: f64,
    pub spread: f64,
    pub top: f64,
    pub extra: usize,
    pub extra_gain: f64,
    pub bloom_from: f64,
    pub bend: f64,
    pub bend_time: f64,
    pub contact: f64,
    pub exciter: Exciter,
    pub ratios: Vec<f64>,
    pub amps: Vec<f64>,
    pub decays: Vec<f64>,
    // wires
    pub follow: usize,
    pub threshold: f64,
}

impl Default for Part {
    fn default() -> Self {
        Self {
            kind: Kind::Tone,
            gain: 1.0,
            delay: 0.0,
            attack: 0.0,
            curve: 1.0,
            hold: 0.0,
            decay: None,
            tail: None,
            tail_gain: 0.0,
            bloom: 0.0,
            vel_gain: 1.0,
            vel_bright: 1.0,
            hp: None,
            lp: None,
            bp: None,
            q: 1.0,
            glide_to: None,
            glide_time: 0.1,
            pan: 0.0,
            width: 0.0,
            wave: Wave::Sine,
            freq: 100.0,
            sweep: None,
            sweep_time: 0.03,
            sweep_log: false,
            vel_sweep: 0.5,
            drive: 0.0,
            freqs: Vec::new(),
            bursts: 1,
            spacing: 0.01,
            burst_decay: 0.01,
            density: 0.0,
            model: Model::Membrane,
            modes: 0,
            strike: 0.3,
            tilt: 0.5,
            slope: 0.5,
            warp: 1.0,
            spread: 0.35,
            top: 0.0,
            extra: 0,
            extra_gain: 0.3,
            bloom_from: 0.0,
            bend: 0.0,
            bend_time: 0.08,
            contact: 0.001,
            exciter: Exciter::Pulse,
            ratios: Vec::new(),
            amps: Vec::new(),
            decays: Vec::new(),
            follow: 0,
            threshold: 0.05,
        }
    }
}

/// Every rule a kit file is held to, as messages (empty when it is sound).
pub(crate) fn problems(kit: &KitFile) -> Vec<String> {
    let mut out = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    let mut notes = std::collections::BTreeMap::new();
    for s in &kit.sounds {
        let at = format!("{}/{}", kit.id, s.id);
        if !ids.insert(s.id.as_str()) {
            out.push(format!("{at}: two sounds have this id"));
        }
        for &n in &s.notes {
            if n > 127 {
                out.push(format!("{at}: note {n} is not a MIDI note"));
            }
            if let Some(other) = notes.insert(n, s.id.as_str()) {
                out.push(format!("{at}: note {n} is {other}'s too"));
            }
        }
        if let Some(c) = s.choke {
            if !(1..=8).contains(&c) {
                out.push(format!("{at}: choke group {c} is not 1 to 8"));
            }
        }
        if !(s.length > 0.0 && s.length <= 12.0) {
            out.push(format!("{at}: length {} s is not within 12 s", s.length));
        }
        let (lo, hi) = crate::checks::PEAK_DB;
        if !(lo..=hi).contains(&s.peak) {
            out.push(format!("{at}: peak {} dBFS is not {lo} to {hi}", s.peak));
        }
        if kit.acoustic && (s.stereo || s.position.is_none()) {
            out.push(format!(
                "{at}: an acoustic sound is mono at its Close mic and needs a position"
            ));
        }
        if s.parts.is_empty() {
            out.push(format!("{at}: no parts"));
        }
        for (i, p) in s.parts.iter().enumerate() {
            let at = format!("{at} part {i}");
            if p.kind == Kind::Wires && (p.follow >= i || s.parts[p.follow].kind != Kind::Modal) {
                out.push(format!("{at}: wires must follow an earlier modal part"));
            }
            if p.kind == Kind::Metal && p.freqs.is_empty() {
                out.push(format!("{at}: metal needs freqs"));
            }
            if p.kind == Kind::Modal && p.model == Model::Free && p.ratios.is_empty() {
                out.push(format!("{at}: a free modal part needs ratios"));
            }
            if p.kind == Kind::Modal && p.model == Model::Plate && p.top <= p.freq {
                out.push(format!("{at}: a plate needs top above freq"));
            }
            if matches!(p.kind, Kind::Tone | Kind::Noise | Kind::Metal) && p.decay.is_none() {
                out.push(format!("{at}: needs a decay"));
            }
            if !(0.0..=1.0).contains(&p.width) || !(-1.0..=1.0).contains(&p.pan) {
                out.push(format!("{at}: pan is −1 to 1 and width 0 to 1"));
            }
        }
    }
    out
}
