//! ⛔⛔ **THE DRUM MACHINE** — TASK-380 (Freally Handscore's drum machine —
//! its FR-144 and FR-145 — merged in as an instrument; Wavelyne's FR-100).
//!
//! Sixteen pads, chromatic from **Root Note** (pad 1 on C1, 36, by default: a
//! General MIDI kit's kick), each with its **Level** and **Choke** group — the
//! controls `Bench`, the Pad Grid this machine replaced, had at the same
//! indices, so a project that saved one opens on this one with every number
//! where it was. A pad plays up to [`MAX_LAYERS`] layers, chosen by velocity or
//! in turn, through the one sampler voice ([`super::sampler`]).
//!
//! ## ⛔ Where its sounds come from
//!
//! - **Its own kits** — Sub, Floor, Neon and Wire ([`crate::drumkits`]): three
//!   velocity layers (louder AND brighter) and two takes of each, which a hit
//!   plays in turn, so a roll is never one sound repeated.
//! - **A file on a pad** — the producer's own, or a one-shot from the drum
//!   packs — through [`StockDevice::load_sample`], pad by pad, as `Bench` took
//!   them (TASK-380D carries the file there from a project).
//! - **A note off the grid** plays its kit's own sound for that note, so an
//!   imported General MIDI part sounds whole, whatever the root.
//!
//! ## ⛔ What a pad's own data holds, and why it is not controls
//!
//! A pad's sound — its layers, their velocities and edits, its envelope, tune,
//! pitch sweep, filter and pan — is the machine's **state**
//! ([`StockDevice::load_state`], TASK-378's door), read whole or refused
//! ([`decode_pads`]). ▶ Sixteen pads of four layers is a thousand numbers: as
//! controls they would be a recipe line of thousands of characters (the target
//! is under 200) and a thousand labels in eighteen languages. The controls are
//! what a producer automates — each pad's level and its choke — and the state
//! is its sound. ⚠ A pad the state does not name plays its kit's own sound.
//!
//! ## ⚠ What was measured to choose this (TASK-380 Part A)
//!
//! - Handscore's own sampler voice was 140–300× cheaper than the shared one,
//!   but it read with a four-point Hermite and folded a 15 kHz tone tuned up an
//!   octave straight back at full level; the shared voice holds it 119 dB down.
//!   **One sampler voice** (that module's own rule), made affordable instead.
//! - The choke is the shared fade, a smoothstep: −96 dB of splatter against the
//!   −85 dB of Handscore's linear fall.
//! - Handscore's character bus (Drive, Snap, Tone, Crush) did not come: the
//!   Wavelyne Transient Shaper, the saturators and an EQ after the machine do its jobs.
//!   Mute and solo are the drum grid's lanes (TASK-380A), so a pad's silence
//!   has one home.

use std::sync::{Arc, Mutex, PoisonError, Weak};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contour::Envelope as Contour;
use crate::device::{Block, DeviceSpec, NoteMessage, Place, StockDevice};
use crate::devices::sampler::{self, FilterKind, Shaping, VoiceFilter};
use crate::devices::{Params, Smoothed, Wheels};
use crate::drumkits::{self, Kit};
use crate::envelope::AdsrSettings;
use crate::level;
use crate::sample::{SampleData, SampleRack};

/// `Bench`'s control indices, which this machine keeps.
mod controls {
    /// Which note pad 1 answers to.
    pub(super) const ROOT: usize = 0;
    /// How long a choke takes.
    pub(super) const CHOKE_FADE: usize = 1;
    /// The machine's own output.
    pub(super) const LEVEL: usize = 2;
    /// Where the per-pad levels start.
    pub(super) const PAD_LEVEL: usize = 3;
    /// Where the per-pad choke groups start.
    pub(super) const PAD_CHOKE: usize = PAD_LEVEL + super::PADS;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = PAD_CHOKE + super::PADS;
}

/// ⛔ **How many pads** — a 4×4 grid.
pub(crate) const PADS: usize = 16;
/// ⛔ **The most layers a pad plays** (Handscore's FR-144).
pub const MAX_LAYERS: usize = 4;
/// ⛔ **How many voices sound at once**, the pads together — Handscore's
/// machine's figure. ⚠ A hit past it steals the quietest, faded, never cut.
const VOICES: usize = 64;
/// ⛔ **The slot a note off the grid plays from**, past the pads' sixteen, so
/// swapping a pad's file never fades a note it did not play.
const OFF_GRID: usize = PADS;
/// ⛔ **Where a kit's own choke groups go for a note off the grid** — R2-10
/// (TASK-387): past every group a pad's Choke control reaches (0–15), so a
/// sound off the grid chokes only sounds off the grid.
///
/// ▶ The kits' hats are group 1, and so are pads 7, 9 and 11 by default —
/// where the hats sit with the root on C1. Move the root and those pads play
/// other sounds while the hats fall off the grid, and an off-grid closed hat
/// choked whatever pad 7 held. ⚠ Off the grid the hats still choke each other.
const OFF_GRID_CHOKE: u8 = 16;
/// ⛔ **Where the machine's turn wraps** — S2-2 (TASK-387): a multiple of
/// every cycle a hit walks, so the order carries straight across the wrap.
///
/// ▶ A sound walks its [`drumkits::ROBINS`] takes, and a pad in turn its
/// `count` layers times their takes — `count` from one to [`MAX_LAYERS`] — so
/// every cycle divides `ROBINS × lcm(1..=MAX_LAYERS)`, 24. ⚠ It wrapped at
/// 256, which three divides not: the 256th hit of a three-layer pad was layer 0
/// and so was the 257th.
const TURNS: usize = drumkits::ROBINS * lcm_to(MAX_LAYERS);
const _: () = assert!(TURNS <= 256, "a turn is kept in a byte");

/// The least common multiple of `1..=n`.
const fn lcm_to(n: usize) -> usize {
    let mut lcm = 1;
    let mut k = 2;
    while k <= n {
        let (mut a, mut b) = (lcm, k);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        lcm = lcm / a * k;
        k += 1;
    }
    lcm
}

/// The quietest a gain in a pad's data goes (dB): below it, silent.
const GAIN_MIN: f64 = -60.0;
/// The loudest a layer's gain goes (dB).
const GAIN_MAX: f64 = 12.0;
/// A sample edit's gain may lift a quiet file further (dB).
const EDIT_GAIN_MAX: f64 = 24.0;
/// Tune and the pitch sweep, either way (semitones).
const MAX_TUNE: f64 = 24.0;
/// The filter envelope, either way (octaves).
const MAX_FILTER_ENV: f64 = 6.0;
/// The longest envelope stage, fade or sweep (ms).
const MAX_MS: f64 = 10_000.0;
/// A layer's start, past its trim's start (ms).
const MAX_START_MS: f64 = 1_000.0;

// ─────────────────────────────────────────────────────────────────────────────
// The pads' data, as the project keeps it
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The longest a pads block may be** — the same 64 KiB as every stock
/// device's own data (`contour::MAX_STATE_BYTES`).
pub const MAX_STATE_BYTES: usize = crate::contour::MAX_STATE_BYTES;
/// The block's version. ⚠ A newer one is refused rather than half-read.
const STATE_VERSION: u32 = 1;

/// ⛔ **The machine's own data, as it crosses the seam** — Handscore's
/// `DrumMachine` (`wavelyne_score::drums::kit`), camelCase, with what became
/// controls (a pad's gain and choke) and lanes (its mute and solo) left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "DrumPads")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PadsJson {
    /// [`STATE_VERSION`].
    pub version: u32,
    /// The kit every pad starts from (`sub`, `floor`, `neon`, `wire`); none,
    /// Sub — the 808's character, the kit a song's drums play on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kit: Option<String>,
    /// The pads the producer shaped; every other plays its kit's own sound.
    #[serde(default)]
    pub pads: Vec<PadJson>,
}

/// One shaped pad.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "DrumPad")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PadJson {
    /// Which pad, 0–15 from the root.
    pub pad: u8,
    /// Its layers, at most [`MAX_LAYERS`].
    pub layers: Vec<LayerJson>,
    /// In turn rather than by velocity.
    #[serde(default)]
    pub round_robin: bool,
    /// Its amplitude envelope.
    #[serde(default)]
    pub amp: AmpJson,
    /// Semitones.
    #[serde(default)]
    pub tune: f64,
    /// The pitch sweep: semitones at the hit, gone in `pitch_decay_ms`.
    #[serde(default)]
    pub pitch_amount: f64,
    /// See `pitch_amount`.
    #[serde(default = "default_pitch_decay")]
    pub pitch_decay_ms: f64,
    /// Its filter.
    #[serde(default)]
    pub filter: FilterJson,
    /// −1 to 1.
    #[serde(default)]
    pub pan: f64,
}

/// A layer of a pad.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "DrumLayer")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayerJson {
    /// What it plays.
    pub sample: SampleJson,
    /// dB.
    #[serde(default)]
    pub gain_db: f64,
    /// −1 to 1.
    #[serde(default)]
    pub pan: f64,
    /// Semitones.
    #[serde(default)]
    pub tune: f64,
    /// Past its trim's start, ms.
    #[serde(default)]
    pub start_ms: f64,
    /// The velocities it answers, both inclusive, 1–127.
    #[serde(default = "lowest")]
    pub vel_lo: u8,
    /// See `vel_lo`.
    #[serde(default = "highest")]
    pub vel_hi: u8,
    /// Its non-destructive edits.
    #[serde(default)]
    pub edits: EditsJson,
}

/// What a layer plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "DrumSample")]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SampleJson {
    /// One of the machine's own kits' sounds — any kit's, on any pad.
    #[serde(rename_all = "camelCase")]
    Own {
        /// The kit's id.
        kit: String,
        /// The sound's id in it.
        sound: String,
    },
    /// ⛔ The file loaded on this pad ([`StockDevice::load_sample`]).
    Slot,
}

/// A sample's edits, kept as numbers beside the untouched sample.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "DrumEdits")]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct EditsJson {
    /// Where it starts and ends, as fractions of the whole.
    pub trim_start: f64,
    /// See `trim_start`.
    pub trim_end: f64,
    /// Inside the trim, ms.
    pub fade_in_ms: f64,
    /// See `fade_in_ms`.
    pub fade_out_ms: f64,
    /// Played backwards.
    pub reverse: bool,
    /// Lifted so the trim's loudest sample is full scale.
    pub normalise: bool,
    /// dB.
    pub gain_db: f64,
}

impl Default for EditsJson {
    fn default() -> Self {
        Self {
            trim_start: 0.0,
            trim_end: 1.0,
            fade_in_ms: 0.0,
            fade_out_ms: 0.0,
            reverse: false,
            normalise: false,
            gain_db: 0.0,
        }
    }
}

/// A pad's AHDSR, ms (the sustain 0–1) — Handscore's `Envelope`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "DrumAmp")]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct AmpJson {
    /// ms.
    pub attack_ms: f64,
    /// ms.
    pub hold_ms: f64,
    /// ms.
    pub decay_ms: f64,
    /// 0–1.
    pub sustain: f64,
    /// ms.
    pub release_ms: f64,
}

impl AmpJson {
    /// As the one envelope runtime's shape ([`sampler::ahdsr`]).
    fn contour(&self) -> Contour {
        sampler::ahdsr(
            self.attack_ms,
            self.hold_ms,
            self.decay_ms,
            self.sustain,
            self.release_ms,
        )
    }
}

/// ⛔ **A pad's envelope when its data names none** — Handscore's: no attack
/// to speak of, held at full, and a release long enough that the sample's own
/// decay is what is heard. ⚠ So a pad honours its note-off without cutting a
/// drum short on a staccato part.
impl Default for AmpJson {
    fn default() -> Self {
        Self {
            attack_ms: 0.5,
            hold_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 4_000.0,
        }
    }
}

/// A pad's filter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "DrumFilter")]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FilterJson {
    /// `off`, `lowPass`, `highPass` or `bandPass`.
    pub kind: FilterKindJson,
    /// Hz.
    pub cutoff_hz: f64,
    /// 0 (none) to 1.
    pub resonance: f64,
    /// How far its envelope moves the cutoff at the hit, octaves.
    pub env_amount: f64,
    /// How long that envelope takes to fall, ms.
    pub env_decay_ms: f64,
}

impl Default for FilterJson {
    fn default() -> Self {
        Self {
            kind: FilterKindJson::Off,
            cutoff_hz: 20_000.0,
            resonance: 0.0,
            env_amount: 0.0,
            env_decay_ms: 200.0,
        }
    }
}

/// A filter's type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(
    export,
    export_to = "../../../src/bindings/",
    rename = "DrumFilterKind"
)]
#[serde(rename_all = "camelCase")]
pub enum FilterKindJson {
    /// None.
    #[default]
    Off,
    /// Below the cutoff.
    LowPass,
    /// Above it.
    HighPass,
    /// Around it.
    BandPass,
}

fn default_pitch_decay() -> f64 {
    100.0
}
const fn lowest() -> u8 {
    1
}
const fn highest() -> u8 {
    127
}

/// `x` in `lo..=hi`; not a number, `fallback`.
fn bounded(x: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if x.is_nan() {
        fallback
    } else {
        x.clamp(lo, hi)
    }
}

/// dB as a gain; at the bottom of the range, silence.
fn gain_of(db: f64) -> f64 {
    if db <= GAIN_MIN {
        0.0
    } else {
        level::from_db(db)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The pads, resolved: what the audio thread plays
// ─────────────────────────────────────────────────────────────────────────────

/// Where a layer's sound is.
#[derive(Clone, Debug)]
enum Source {
    /// A kit's sound.
    Kit(Arc<Kit>, u8),
    /// The file on its pad.
    Slot,
}

/// A layer, every number resolved.
#[derive(Clone, Debug)]
struct Layer {
    source: Source,
    /// Linear: its gain, its edit's and normalise's together.
    gain: f64,
    pan: f64,
    tune: f64,
    start_s: f64,
    velocities: (u8, u8),
    trim: (f64, f64),
    reverse: bool,
    fade_in_s: f64,
    fade_out_s: f64,
}

/// A shaped pad, every number resolved.
#[derive(Clone, Debug)]
struct Pad {
    layers: Vec<Layer>,
    round_robin: bool,
    envelope: Contour,
    tune: f64,
    pitch: (f64, f64),
    filter: Option<VoiceFilter>,
    filter_decay_s: Option<f64>,
    pan: f64,
}

/// ⛔ **Everything the pads play**, built off the audio thread and handed over
/// whole — the kit every pad starts from, and each shaped pad.
#[derive(Clone, Debug)]
struct Setup {
    kit: Arc<Kit>,
    pads: [Option<Pad>; PADS],
}

/// ⛔ **A pads block, read whole — or `None`, and the machine keeps what it
/// had.** ⚠ Untrusted: it arrives from a `.wavelyne` file or a room peer. One
/// thing it cannot be — a pad past the sixteen, a fifth layer, a kit or a
/// sound that is not one, a block past [`MAX_STATE_BYTES`] or of another
/// version — refuses the whole: a half-applied block is a sound nobody saved.
/// Every number is brought inside its range (a NaN to its default), as
/// Handscore's `PadSound::checked` did.
#[must_use]
pub fn decode_pads(bytes: &[u8]) -> Option<PadsJson> {
    if bytes.is_empty() {
        return Some(PadsJson {
            version: STATE_VERSION,
            ..PadsJson::default()
        });
    }
    if bytes.len() > MAX_STATE_BYTES {
        return None;
    }
    let mut block: PadsJson = serde_json::from_slice(bytes).ok()?;
    if block.version != STATE_VERSION {
        return None;
    }
    if block
        .kit
        .as_deref()
        .is_some_and(|kit| drumkits::index_of(kit).is_none())
    {
        return None;
    }
    let mut seen = [false; PADS];
    for pad in &mut block.pads {
        let at = usize::from(pad.pad);
        if at >= PADS || seen[at] || pad.layers.len() > MAX_LAYERS {
            return None;
        }
        seen[at] = true;
        for layer in &pad.layers {
            if let SampleJson::Own { kit, sound } = &layer.sample {
                if !drumkits::has_sound(kit, sound) {
                    return None;
                }
            }
        }
        check(pad);
    }
    Some(block)
}

/// Every number of `pad` inside its range.
fn check(pad: &mut PadJson) {
    let amp = AmpJson::default();
    let filter = FilterJson::default();
    let edits = EditsJson::default();
    for layer in &mut pad.layers {
        layer.gain_db = bounded(layer.gain_db, GAIN_MIN, GAIN_MAX, 0.0);
        layer.pan = bounded(layer.pan, -1.0, 1.0, 0.0);
        layer.tune = bounded(layer.tune, -MAX_TUNE, MAX_TUNE, 0.0);
        layer.start_ms = bounded(layer.start_ms, 0.0, MAX_START_MS, 0.0);
        layer.vel_lo = layer.vel_lo.clamp(1, 127);
        layer.vel_hi = layer.vel_hi.clamp(layer.vel_lo, 127);
        let e = &mut layer.edits;
        e.trim_start = bounded(e.trim_start, 0.0, 0.999, edits.trim_start);
        e.trim_end = bounded(e.trim_end, 0.0, 1.0, edits.trim_end).max(e.trim_start + 0.001);
        e.fade_in_ms = bounded(e.fade_in_ms, 0.0, MAX_MS, 0.0);
        e.fade_out_ms = bounded(e.fade_out_ms, 0.0, MAX_MS, 0.0);
        e.gain_db = bounded(e.gain_db, GAIN_MIN, EDIT_GAIN_MAX, 0.0);
    }
    let a = &mut pad.amp;
    a.attack_ms = bounded(a.attack_ms, 0.0, MAX_MS, amp.attack_ms);
    a.hold_ms = bounded(a.hold_ms, 0.0, MAX_MS, amp.hold_ms);
    a.decay_ms = bounded(a.decay_ms, 0.0, MAX_MS, amp.decay_ms);
    a.sustain = bounded(a.sustain, 0.0, 1.0, amp.sustain);
    a.release_ms = bounded(a.release_ms, 0.0, MAX_MS, amp.release_ms);
    pad.tune = bounded(pad.tune, -MAX_TUNE, MAX_TUNE, 0.0);
    pad.pitch_amount = bounded(pad.pitch_amount, -MAX_TUNE, MAX_TUNE, 0.0);
    pad.pitch_decay_ms = bounded(pad.pitch_decay_ms, 1.0, MAX_MS, default_pitch_decay());
    let f = &mut pad.filter;
    f.cutoff_hz = bounded(f.cutoff_hz, 20.0, 20_000.0, filter.cutoff_hz);
    f.resonance = bounded(f.resonance, 0.0, 1.0, 0.0);
    f.env_amount = bounded(f.env_amount, -MAX_FILTER_ENV, MAX_FILTER_ENV, 0.0);
    f.env_decay_ms = bounded(f.env_decay_ms, 1.0, MAX_MS, filter.env_decay_ms);
    pad.pan = bounded(pad.pan, -1.0, 1.0, 0.0);
}

/// ⛔ **A pads block made playable**, off the audio thread: every kit a layer
/// names rendered (or found rendered) and kept at `rate` too
/// ([`drumkits::kit_at`]), every number resolved, normalise measured against
/// the sample it lifts. `rack` is the pads' files.
fn resolve(block: &PadsJson, rack: &SampleRack, rate: f64) -> Option<Setup> {
    let kit = drumkits::kit_at(
        block
            .kit
            .as_deref()
            .and_then(drumkits::index_of)
            .unwrap_or(0),
        rate,
    )?;
    let mut pads: [Option<Pad>; PADS] = Default::default();
    for json in &block.pads {
        let index = usize::from(json.pad);
        let mut layers = Vec::with_capacity(json.layers.len());
        for layer in &json.layers {
            let (source, face) = match &layer.sample {
                SampleJson::Own { kit, sound } => {
                    let owner = drumkits::kit_at(drumkits::index_of(kit)?, rate)?;
                    let (at, found) = owner.sound(sound)?;
                    let face = Arc::clone(&found.takes[drumkits::LAYERS - 1][0]);
                    (Source::Kit(Arc::clone(&owner), at), Some(face))
                }
                SampleJson::Slot => (Source::Slot, rack.get(index).map(Arc::clone)),
            };
            let e = &layer.edits;
            let mut gain = gain_of(layer.gain_db) * gain_of(e.gain_db);
            if e.normalise {
                if let Some(face) = face {
                    let peak = peak_between(&face, e.trim_start, e.trim_end);
                    if peak > 1e-6 {
                        gain /= peak;
                    }
                }
            }
            layers.push(Layer {
                source,
                gain,
                pan: layer.pan,
                tune: layer.tune,
                start_s: layer.start_ms / 1_000.0,
                velocities: (layer.vel_lo, layer.vel_hi),
                trim: (e.trim_start, e.trim_end),
                reverse: e.reverse,
                fade_in_s: e.fade_in_ms / 1_000.0,
                fade_out_s: e.fade_out_ms / 1_000.0,
            });
        }
        let f = &json.filter;
        let kind = match f.kind {
            FilterKindJson::Off => None,
            FilterKindJson::LowPass => Some(FilterKind::Low),
            FilterKindJson::HighPass => Some(FilterKind::High),
            FilterKindJson::BandPass => Some(FilterKind::Band),
        };
        pads[index] = Some(Pad {
            layers,
            round_robin: json.round_robin,
            envelope: json.amp.contour(),
            tune: json.tune,
            pitch: (json.pitch_amount, json.pitch_decay_ms / 1_000.0),
            filter: kind.map(|kind| VoiceFilter {
                kind,
                hz: f.cutoff_hz,
                q: super::instrument::resonance_q(f.resonance * 100.0),
                env_octaves: f.env_amount,
            }),
            filter_decay_s: kind.map(|_| f.env_decay_ms / 1_000.0),
            pan: json.pan,
        });
    }
    Some(Setup { kit, pads })
}

/// The loudest sample of `data` between two fractions of it.
fn peak_between(data: &SampleData, from: f64, to: f64) -> f64 {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let (start, end) = {
        let frames = data.frames() as f64;
        ((from * frames) as usize, (to * frames) as usize)
    };
    (0..2)
        .flat_map(|lane| {
            let lane = data.lane(lane);
            lane.get(start.min(lane.len())..end.min(lane.len()))
                .unwrap_or(&[])
                .iter()
        })
        .fold(0.0_f64, |top, sample| top.max(f64::from(sample.abs())))
}

/// ⛔⛔ **`file` at `rate`, made once while anything still plays it** — F2-2,
/// the M3 review's second round (2026-10-31).
///
/// ▶ R2-1 keeps every pad's file at the session's rate too
/// ([`crate::sample::at_rate`] in `follow_file`), and the machine is BUILT
/// again — from the same decoded
/// files — on every knob turned and every pad edited: the rack carries no
/// instrument whose controls moved, and the build runs under the mixer's and
/// the scheduler's locks. Sixteen two-second 44.1 kHz pads were 608 ms a
/// rebuild (ten-second ones 4.4 s), and the old machine and the new each held
/// their own copy of every file. ⛔ So the copies are shared, as
/// [`drumkits::kit_at`] shares a kit's: keyed by the decoded file — the very
/// allocation, which the samples worker hands every build of a project — and
/// the rate. ⚠ **Weakly, unlike a kit's.** A kit is the product's own and a
/// session plays few; a file is a producer's, of any length, and a cache that
/// held it would keep every file ever dropped on a pad for the life of the
/// process. So a copy lives exactly as long as something plays it — the
/// machine playing while its replacement is built, a voice still ringing —
/// and the next build after the last of those makes it again. ⚠ The key is a
/// `Weak` of the file, not its address alone: a `Weak` keeps the allocation,
/// so the address cannot be handed to another file while the entry stands.
/// ⚠ Never the audio thread: a miss resamples the whole file, outside the
/// lock, and two builds missing at once make it twice and keep one.
fn file_at(file: &Arc<SampleData>, rate: f64) -> Arc<SampleData> {
    /// What has been made: from which file, at what rate (its bits), and it.
    type Made = Vec<(Weak<SampleData>, u64, Weak<SampleData>)>;
    static MADE: Mutex<Made> = Mutex::new(Vec::new());
    #[allow(clippy::float_cmp)]
    if !(rate.is_finite() && rate > 0.0) || file.source_rate() == rate {
        // ⚠ `at_rate`'s own answer, the file itself: nothing to keep.
        return Arc::clone(file);
    }
    let bits = rate.to_bits();
    let held = |made: &Made| {
        made.iter()
            .find(|(from, at, _)| *at == bits && std::ptr::eq(from.as_ptr(), Arc::as_ptr(file)))
            .and_then(|(_, _, copy)| copy.upgrade())
    };
    if let Some(copy) = held(&MADE.lock().unwrap_or_else(PoisonError::into_inner)) {
        return copy;
    }
    let copy = crate::sample::at_rate(file, rate);
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(theirs) = held(&made) {
        return theirs;
    }
    // ⚠ What nothing plays any more goes as something new comes in, so the
    // list is as long as the copies alive.
    made.retain(|(from, _, copy)| from.strong_count() > 0 && copy.strong_count() > 0);
    made.push((Arc::downgrade(file), bits, Arc::downgrade(&copy)));
    copy
}

// ─────────────────────────────────────────────────────────────────────────────
// The machine
// ─────────────────────────────────────────────────────────────────────────────

/// `Bench`'s type, now the drum machine.
pub(crate) struct DrumMachine {
    /// Its controls.
    params: Params,
    /// ⛔ What its pads play — built off the audio thread, swapped whole.
    setup: Setup,
    /// The block it was given, kept so a file arriving on a pad can resolve
    /// the pads again (its normalise reads the file).
    block: PadsJson,
    /// The pads' files.
    rack: SampleRack,
    /// ⛔ **The pads' files at the session's rate** — R2-1 (TASK-387): what an
    /// untransposed hit of a file reads, natively, as a kit's
    /// [`drumkits::Sound::native`] is for its takes. Made off the audio
    /// thread, in `load_sample` and `prepare`; a file already at the rate is
    /// its own copy.
    native: SampleRack,
    /// The voices, shared across the pads.
    pool: sampler::Pool,
    /// ⛔⛔ **The machine's one round-robin cycle** ([`super::robin`]): which take
    /// an own sound plays, and which layer a pad in turn does, read by every pad —
    /// never a turn kept per note (Fable Sounds US 8,404,958 B2, to 2028-01-17;
    /// `docs/legal/decisions-2026-12-07.md` § 1). Wrapped at [`TURNS`] when read.
    robin: super::robin::SharedRobin,
    /// ⛔ The track's wheels — TASK-381: a pad is a sample read at a rate, so it
    /// bends like any other.
    wheels: Wheels,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl DrumMachine {
    /// A new one at its defaults, its pads on Sub. ⚠ Not the audio thread: the
    /// first machine in a process renders the kit.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let rack = SampleRack::new(spec.samples.len());
        let block = PadsJson {
            version: STATE_VERSION,
            ..PadsJson::default()
        };
        let setup = resolve(&block, &rack, 48_000.0).unwrap_or_else(|| Setup {
            kit: Arc::new(Kit {
                id: "sub",
                sounds: Vec::new(),
                by_note: [None; 128],
            }),
            pads: Default::default(),
        });
        Self {
            params: Params::new(spec),
            setup,
            block,
            native: SampleRack::new(rack.len()),
            rack,
            pool: sampler::Pool::new(VOICES, 48_000.0),
            robin: super::robin::SharedRobin::default(),
            wheels: Wheels::default(),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **Which pad a note lands on**, or `None` for a note off the grid —
    /// chromatic upward from the root, as every drum rack maps.
    fn pad_for(&self, note: u8) -> Option<usize> {
        let root = self.params.index_at(controls::ROOT);
        let index = usize::from(note).checked_sub(root)?;
        (index < PADS).then_some(index)
    }

    /// ⛔ **Pad `pad`'s file**, at the session's rate when the hit is
    /// `untransposed` (R2-1), else as it was recorded.
    fn file(&self, pad: usize, untransposed: bool) -> Option<&Arc<SampleData>> {
        if untransposed {
            if let Some(native) = self.native.get(pad) {
                return Some(native);
            }
        }
        self.rack.get(pad)
    }

    /// ⛔ **Pad `slot`'s file at the session's rate** — off the audio thread:
    /// `load_sample` and `prepare`. ⚠ The copy another machine already made of
    /// the same file, when there is one ([`file_at`], F2-2).
    fn follow_file(&mut self, slot: usize) {
        let native = self
            .rack
            .get(slot)
            .map(|file| file_at(file, self.sample_rate));
        let _replaced = self.native.set(slot, native);
    }

    /// ⛔ **A hit.** Audio thread: nothing here allocates — every voice is the
    /// pool's, every sample an `Arc` the setup or the rack already holds.
    ///
    /// ⛔⛔ **R2-1 (TASK-387): an untransposed hit reads its sound at the
    /// session's rate** — a kit's [`drumkits::Sound::native`], a file's copy in
    /// [`Self::native`] — at a step of exactly one, a whole frame a frame: the
    /// read head's native road, one sample where the kernel is 37. A
    /// transposed hit (a tune, a pitch sweep) reads the sound as recorded, at
    /// its one combined ratio, as it always did.
    ///
    /// ⛔⛔ **And so does a hit struck under a bent wheel** — F2-11, the M3
    /// review's second round (2026-10-31). ▶ The wheel bends a voice's read as
    /// it plays (`Pool::hear`), so an untransposed hit under it read the copy
    /// — the sound resampled once already — through the kernel again: two
    /// interpolations where this module's rule is one. ⚠ Bent, it reads the
    /// sound as recorded, and the wheel folds into the one ratio. The wheel at
    /// rest is exactly `0.0` (`Wheels::hear`'s dead zone), so a wheel a step
    /// off centre stays on the native road. ⚠ A wheel moved while a hit rings
    /// still bends the copy that hit started on: a voice does not change its
    /// sound mid-note (R2-1's real-bend overrun, TASK-384C, is the owner's).
    ///
    /// ⛔⛔ **And a hit with its own pan and fine pitch is placed by them** —
    /// TASK-398C, the Pattern Rack's graph (FL Studio's per-step pan and
    /// pitch): the pan inside the pad's own, and a step tuned off its pitch
    /// read from the sound as recorded, its tuning folded into the one ratio
    /// like the wheel's (`sampler::Strike::place`).
    fn strike(&mut self, note: u8, velocity: f32, place: Place) {
        // ⚠ A note past the 128 a byte of MIDI holds has no pad.
        if usize::from(note) >= 128 {
            return;
        }
        // ⛔ The machine's one cycle: every pad's start moves it on; a hit at the
        // same instant as another shares its step (`super::robin`).
        #[allow(clippy::cast_possible_truncation)]
        let turn = (self.robin.turn(note) % TURNS as u64) as usize;
        // ⛔ R2-8: a velocity that is not a number is the softest hit, the
        // one `drumkits::midi_velocity` reads it as.
        let velocity = if velocity.is_finite() {
            velocity
        } else {
            1.0 / 127.0
        };
        let take = turn % drumkits::ROBINS;
        let layer_of = drumkits::layer_of(velocity);
        let rate = self.sample_rate;
        // ⛔ F2-11: the native road is for a hit the wheel leaves alone — ⛔
        // and its own fine pitch too (TASK-398C).
        #[allow(clippy::float_cmp)]
        let at_rest = self.wheels.bend == 0.0 && place.fine == 0.0;
        let Some(pad) = self.pad_for(note) else {
            // ⛔ Off the grid: the kit's own sound for the note, as it is, in
            // the kit's own choke group — past the pads' (R2-10).
            let kit = &self.setup.kit;
            if let Some(sound) = kit.sound_for(note) {
                let data = take_of(sound, layer_of, take, at_rest);
                let choke = if sound.choke == 0 {
                    0
                } else {
                    OFF_GRID_CHOKE.saturating_add(sound.choke)
                };
                let strike = plain_strike(data, OFF_GRID, note, velocity, rate, choke, place);
                let shaping = Shaping {
                    envelope: Some(AmpJson::default().contour()),
                    ..Shaping::PLAIN
                };
                self.pool.note_on_shaped(&strike, &shaping);
            }
            return;
        };
        let level = level::from_db(self.params.get(controls::PAD_LEVEL + pad));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let choke = self.params.index_at(controls::PAD_CHOKE + pad) as u8;
        let Some(shaped) = &self.setup.pads[pad] else {
            // ⛔ An unshaped pad: its file, else its kit's sound for the note.
            let data = match self.file(pad, at_rest) {
                Some(file) => file,
                None => match self.setup.kit.sound_for(note) {
                    Some(sound) => take_of(sound, layer_of, take, at_rest),
                    None => return,
                },
            };
            let strike = plain_strike(data, pad, note, velocity, rate, choke, place);
            let shaping = Shaping {
                envelope: Some(AmpJson::default().contour()),
                level,
                ..Shaping::PLAIN
            };
            self.pool.note_on_shaped(&strike, &shaping);
            return;
        };
        let midi = drumkits::midi_velocity(velocity);
        let count = shaped.layers.len();
        // ⛔ R2-2: the pad's group is choked ONCE, by the strike, before the
        // first layer sounds — a pad's layers are one hit, and each choking
        // the group took the layer before it away.
        let mut choked = false;
        for (index, layer) in shaped.layers.iter().enumerate() {
            let (chosen, take) = if shaped.round_robin {
                // ⛔ R2-9: the layers in turn, and each layer its own takes in
                // turn — with two layers, `turn % ROBINS` gave layer 0 every
                // even turn and so only ever its first take.
                (
                    count > 0 && index == turn % count,
                    (turn / count.max(1)) % drumkits::ROBINS,
                )
            } else {
                (
                    (layer.velocities.0..=layer.velocities.1).contains(&midi),
                    take,
                )
            };
            if !chosen {
                continue;
            }
            let semitones = shaped.tune + layer.tune;
            #[allow(clippy::float_cmp)]
            let untransposed = semitones == 0.0 && shaped.pitch.0 == 0.0 && at_rest;
            let data = match &layer.source {
                Source::Kit(kit, sound) => take_of(
                    &kit.sounds[usize::from(*sound)],
                    layer_of,
                    take,
                    untransposed,
                ),
                Source::Slot => match self.file(pad, untransposed) {
                    Some(file) => file,
                    None => continue,
                },
            };
            #[allow(clippy::cast_precision_loss)]
            let frames = data.frames() as f64;
            let mut start = layer.trim.0 * frames + layer.start_s * data.source_rate();
            let mut end = layer.trim.1 * frames;
            if untransposed {
                // ⚠ **Whole frames**, so a trimmed hit stays on the native
                // road: a trim is a fraction of the sound, and half a frame
                // either way of it is 10 µs nobody hears. (Untrimmed, both are
                // whole already: nothing moves.)
                start = start.round();
                end = end.round();
            }
            let strike = sampler::Strike {
                step: data.native_ratio(rate) * (semitones / 12.0).exp2(),
                pitch_env_semitones: shaped.pitch.0,
                pitch_env_s: shaped.pitch.1,
                start,
                filter: shaped.filter,
                ..plain_strike(data, pad, note, velocity, rate, choke, place)
            };
            let shaping = Shaping {
                envelope: Some(shaped.envelope),
                pan: (shaped.pan + layer.pan).clamp(-1.0, 1.0),
                level: level * layer.gain,
                end: Some(end),
                reverse: layer.reverse,
                fade_in: layer.fade_in_s * data.source_rate(),
                fade_out: layer.fade_out_s * data.source_rate(),
                filter_decay_s: shaped.filter_decay_s,
            };
            if !choked {
                self.pool.choke(choke);
                choked = true;
            }
            self.pool.layer_on(&strike, &shaping);
        }
        // ⛔ TASK-384C: a hit's layers struck while the wheel bends count against the ceiling.
        self.pool.hold_bent_ceiling();
    }
}

/// A kit sound's take — at the session's rate for a hit read `natively`
/// (R2-1), else as rendered (a transposed hit, or one under a bent wheel:
/// F2-11).
fn take_of(sound: &drumkits::Sound, layer: usize, take: usize, natively: bool) -> &Arc<SampleData> {
    if natively {
        &sound.native[layer][take]
    } else {
        &sound.takes[layer][take]
    }
}

/// A one-shot of `data` at its own pitch, from its top — what a shaped layer
/// tunes, starts and filters from — placed where its note says.
fn plain_strike(
    data: &Arc<SampleData>,
    slot: usize,
    note: u8,
    velocity: f32,
    rate: f64,
    choke: u8,
    place: Place,
) -> sampler::Strike {
    sampler::Strike {
        data: Arc::clone(data),
        slot,
        note,
        velocity: f64::from(velocity),
        gain: 1.0,
        step: data.native_ratio(rate),
        pitch_env_semitones: 0.0,
        pitch_env_s: 0.0,
        start: 0.0,
        loop_from: 0.0,
        loop_to: 0.0,
        mode: sampler::LoopMode::OneShot,
        envelope: AdsrSettings::default(),
        filter: None,
        choke,
        hold_s: None,
        place,
    }
}

impl StockDevice for DrumMachine {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⛔ R2-1: every sound at this rate too, off the audio thread — the
        // files whose copy is at another rate (or missing) made again, and the
        // kits found at this rate (`drumkits::kit_at`, cached by it).
        for slot in 0..self.rack.len() {
            #[allow(clippy::float_cmp)]
            let stale = match (self.rack.get(slot), self.native.get(slot)) {
                (Some(_), Some(native)) => native.source_rate() != sample_rate,
                (None, None) => false,
                _ => true,
            };
            if stale {
                self.follow_file(slot);
            }
        }
        if let Some(setup) = resolve(&self.block, &self.rack, sample_rate) {
            self.setup = setup;
        }
        self.pool.prepare(VOICES, sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(controls::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(controls::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        // ⛔ R2-1: and at the session's rate, for the hits that play it as it is.
        self.follow_file(slot);
        // ⚠ **Only the voices playing THAT pad**: swapping a hat must not cut
        // the kick still ringing.
        self.pool.release_slot(slot);
        // ⚠ A layer's normalise reads its file, so the pads are resolved again.
        if let Some(setup) = resolve(&self.block, &self.rack, self.sample_rate) {
            self.setup = setup;
        }
    }

    /// ⛔ **The pads' sounds** — read whole or refused ([`decode_pads`]); taken,
    /// resolved here, off the audio thread, every kit they name rendered.
    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some(block) = decode_pads(state) else {
            return false;
        };
        let Some(setup) = resolve(&block, &self.rack, self.sample_rate) else {
            return false;
        };
        self.block = block;
        self.setup = setup;
        true
    }

    /// ⛔ **A shaped pad is what a recipe line cannot hold** — the line is
    /// numbers (TASK-084); the pads travel in the project, a chain preset and
    /// the rack. Said rather than dropped in silence.
    fn recipe_leaves_out(&self) -> Option<&'static str> {
        (self.block.kit.is_some() || !self.block.pads.is_empty()).then_some("drumPads")
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.pool.reset();
        self.robin.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        self.output
            .set(level::from_db(self.params.get(controls::LEVEL)));
        // ⛔ **The choke fade is the pool's**, so a pad's choke and a stolen
        // voice get out of the way the same way.
        self.pool
            .set_fade(self.params.get(controls::CHOKE_FADE) / 1_000.0);

        let mut next = 0;
        for frame in 0..frames {
            while next < block.notes.len() && block.notes[next].frame as usize <= frame {
                match block.notes[next].message {
                    NoteMessage::On {
                        note,
                        velocity,
                        place,
                    } => self.strike(note, velocity, place),
                    // ⚠ **A pad honours its note-off**, into its envelope's
                    // release — four seconds by default, so the sample's own
                    // decay is what is heard and a staccato part is not cut.
                    NoteMessage::Off { note, velocity } => self.pool.note_off_with(note, velocity),
                    // ⛔ **Faded, not reset and not released**: a stop is every
                    // hand lifted, and a pad's four-second release is there so
                    // a held note does not cut its sample short — not so a stop
                    // rings on for four seconds. Over the Choke Fade (5 ms, a
                    // smoothstep), so it does not click either
                    // (`an_all_off_releases_a_drum_sampler_rather_than_cutting_it`).
                    NoteMessage::AllOff => self.pool.fade_all(),
                    // ⚠ No piano here rings a released note out.
                    NoteMessage::ChangePedal => {}
                    // ⛔ MPE expression is not a note event, listed rather than
                    // `_` — see `NoteMessage::is_expression`. Ignored: a pad has
                    // no per-note expression.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⛔ The pitch wheel bends every voice's rate (TASK-381):
                    // see `Pool::hear`.
                    NoteMessage::Channel(expression) => {
                        self.pool.hear(&mut self.wheels, expression)
                    }
                }
                next += 1;
            }
            // ⛔ The next frame is another instant for the round robin.
            self.robin.close();
            let (left, right) = self.pool.render();
            let gain = self.output.advance();
            block.lanes[0][frame] = left * gain;
            block.lanes[1][frame] = right * gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    #[test]
    fn the_pad_grids_controls_are_where_they_were() {
        // ⛔ A project that saved a Pad Grid reads its controls by index: they
        // must be exactly where `Bench` had them.
        let spec = registry::find("drum_machine").expect("in the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        assert_eq!(spec.params[controls::ROOT].id, "root");
        assert_eq!(spec.params[controls::CHOKE_FADE].id, "choke_fade");
        assert_eq!(spec.params[controls::LEVEL].id, "level");
        assert_eq!(spec.params[controls::PAD_LEVEL].id, "level1");
        assert_eq!(spec.params[controls::PAD_CHOKE].id, "choke1");
        assert_eq!(spec.params[controls::COUNT - 1].id, "choke16");
        // ⛔ One file slot per pad, or the last pads could never take one.
        assert_eq!(spec.samples.len(), PADS);
        for (pad, slot) in spec.samples.iter().enumerate() {
            assert_eq!(slot.id, format!("pad{}", pad + 1), "slot {pad}");
        }
    }

    #[test]
    fn the_hats_choke_each_other_by_default() {
        // ⚠ F#1, G#1 and A#1 at the default root: the kits' hats, group 1.
        let spec = registry::find("drum_machine").expect("in the roster");
        for pad in [6, 8, 10] {
            assert!(
                (spec.params[controls::PAD_CHOKE + pad].default - 1.0).abs() < f64::EPSILON,
                "pad {} does not choke",
                pad + 1
            );
        }
        let kit = drumkits::kit(0).expect("Sub");
        for note in [42_u8, 44, 46] {
            assert_eq!(kit.sound_for(note).expect("a hat").choke, 1);
        }
    }

    #[test]
    fn the_kits_groups_off_the_grid_are_past_every_pads() {
        // ⛔ R2-10 (TASK-387): a pad's Choke reaches 15, so an off-grid sound's
        // group (16 and up) can never be a pad's.
        let spec = registry::find("drum_machine").expect("in the roster");
        for pad in 0..PADS {
            let max = spec.params[controls::PAD_CHOKE + pad].max;
            assert!(
                max < f64::from(OFF_GRID_CHOKE),
                "pad {} reaches {max}",
                pad + 1
            );
        }
        // ⛔ S2-2: the turn wraps on a multiple of every cycle a hit walks.
        assert_eq!(TURNS, 24);
        for count in 1..=MAX_LAYERS {
            assert_eq!(TURNS % (count * drumkits::ROBINS), 0, "{count} layers");
        }
    }

    #[test]
    fn a_block_is_brought_into_range() {
        let block = br#"{"version":1,"pads":[{"pad":3,"tune":99,"pan":-7,"pitchDecayMs":0,
            "amp":{"attackMs":-5,"sustain":3},"filter":{"kind":"lowPass","cutoffHz":1},
            "layers":[{"sample":{"kind":"slot"},"velLo":0,"velHi":0,"gainDb":99,
            "edits":{"trimStart":0.9,"trimEnd":0.2}}]}]}"#;
        let checked = decode_pads(block).expect("a sound block");
        let pad = &checked.pads[0];
        assert!((pad.tune - MAX_TUNE).abs() < f64::EPSILON);
        assert!((pad.pan + 1.0).abs() < f64::EPSILON);
        assert!((pad.pitch_decay_ms - 1.0).abs() < f64::EPSILON);
        assert!(pad.amp.attack_ms.abs() < f64::EPSILON);
        assert!((pad.amp.sustain - 1.0).abs() < f64::EPSILON);
        assert!((pad.filter.cutoff_hz - 20.0).abs() < f64::EPSILON);
        let layer = &pad.layers[0];
        assert_eq!((layer.vel_lo, layer.vel_hi), (1, 1));
        assert!((layer.gain_db - GAIN_MAX).abs() < f64::EPSILON);
        assert!(layer.edits.trim_start < layer.edits.trim_end);
        // ⚠ Twice the same pad is not a block.
        let twice = br#"{"version":1,"pads":[{"pad":1,"layers":[]},{"pad":1,"layers":[]}]}"#;
        assert!(decode_pads(twice).is_none());
        // ⚠ Past 64 KiB is refused before it is read.
        assert!(decode_pads(&vec![b' '; MAX_STATE_BYTES + 1]).is_none());
    }
}
