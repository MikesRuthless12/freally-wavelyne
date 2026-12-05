//! ⛔ **What a stock device's panel is told**, and the reason it is told rather
//! than left to work it out.
//!
//! ## ⛔ Gate 8: the readout equals the DSP value
//!
//! *"When two pieces of code can answer the same question, add a test that they
//! agree. Seventy-five devices is a lot of places for a panel and a DSP to
//! disagree about the same number."*
//!
//! ⛔ **So the panel is not given a number to format — it is given the
//! formatted string.** [`PanelParam::readout`] comes from
//! `wavelyne_dsp::device::ParamSpec::format_into`, which is the same function the
//! device's own gates call. A TypeScript twin of that formatter would be a
//! second answer, and the two would drift the first time a unit changed its
//! decimal places.
//!
//! ⚠ **The travel is computed here too**, for the same reason: a control's
//! taper is a property of the control, and a panel that re-derived
//! `log(value/min)/log(max/min)` would be the second opinion once more. The
//! knob is handed a number in `0.0 ..= 1.0` and hands one back.
//!
//! ## ⛔ The curve is the device's own, and so is every number on the panel
//!
//! ▶ § 3.5: *"the curve the device applies draws on the same axes as the
//! spectrum, not beside it."* [`DevicePanelView::curve`] is
//! `StockDevice::curve_db_at` sampled on `wavelyne_dsp::fft`'s drawn axis — the
//! same function the DSP's own gate measures against real audio, and the same
//! axis a spectrum would be drawn on. A front end that redrew a filter's
//! response from its controls would be a second answer to one question.
//!
//! ## ⛔ The resting values here; the live ones on the meter's path
//!
//! [`DevicePanelView::reduction_db`] and [`DevicePanelView::correlation`] are
//! read from a device built here and asked once — so they are its **resting**
//! values, which is what a face shows before the engine's own instance answers.
//! ✅ TASK-414 built the live half: the audio thread copies a SHOWN card's
//! sound and readings into `wavelyne_audio::faces` without allocating, and the
//! page polls them with the meters (`wavelyne_audio::faceview`,
//! `src/state/faces.ts`). This file still measures what does not move with the
//! sound: the curve, the transfer and the level curve ([`LevelPoint`]).
//!
//! ## ⛔ The control labels ARE localised, and the key comes from here
//!
//! ▶ And so are a selector's choices: [`PanelParam::choice_keys`] is
//! `ParamSpec::choice_key` for each, looked up as `controlChoices.<key>` and
//! held by `every_choice_has_a_key` and `the_catalogs_name_every_choice` as the
//! labels are by the two below.
//!
//! [`PanelParam::label_key`] is `ParamSpec::label_key` — **319 keys, one per
//! distinct label across the whole roster**, so `Gain` is one string rather
//! than the eleven it would be if the key were `device.<type_id>.<id>`. The
//! panel looks up `controlLabels.<key>` and falls back to [`PanelParam::name`],
//! which is the DSP's own English.
//!
//! ▶ **The key is computed here rather than slugged in TypeScript** so that a
//! renamed control produces a key the locale gate reports as missing, instead
//! of a panel that quietly reverts to English while every test stays green.
//!
//! ⚠ **Three gates carry it and each is worthless alone**: `wavelyne-dsp`'s
//! `every_label_has_a_key` (unique keys, and 319 of them), `wavelyne-app`'s
//! `the_catalogs_name_every_control` (English is *exactly* the registry), and
//! `locales.test.ts` (the other seventeen match English and none is silently
//! still English). The middle one is what stops the chain being a circle.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_dsp::device::{DeviceSpec, ParamSpec, Taper, Unit};
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{Device, DeviceKind, Track};

/// ⛔ **The curve a device applies, on the drawn axis.**
///
/// ▶ **§ 3.5: "the curve the device applies draws on the same axes as the
/// spectrum, not beside it. An EQ curve floating above its own analyser is two
/// pictures of one thing."** They can only share axes if they share a sampling,
/// so both come from `wavelyne_dsp::fft::axis_hz` and both are computed here.
///
/// ⛔ **And it is the DEVICE'S OWN curve**, from
/// `wavelyne_dsp::device::StockDevice::curve_db_at` — the same function the DSP's
/// gates measure against. A front end that redrew a filter's response from its
/// controls would be the second answer, and the two would part company the first
/// time a Q was interpreted differently.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CurvePoint {
    /// Where on the axis, in hertz.
    pub hz: f64,
    /// What the device does there, in decibels.
    pub db: f64,
}

/// ⛔⛔ **ONE POINT OF A MEASURED TRANSFER CURVE** — what goes in against what
/// comes out.
///
/// ▶ **Measured by RUNNING the device, not by asking it** — see
/// `wavelyne_dsp::analysis::transfer`. ⚠ That is a different shape from
/// [`CurvePoint`] and deliberately so: an EQ *declares* its response and a gate
/// checks the declaration against real audio, but a transfer curve has no second
/// answer to disagree with, because the measurement **is** the audio.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TransferPoint {
    /// What went in, −1 to 1.
    pub input: f64,
    /// What came out. ⚠ Not clamped — a device that adds gain says so.
    pub output: f64,
}

/// ⛔⛔ **ONE POINT OF A DYNAMICS DEVICE'S LEVEL CURVE** — TASK-414: the
/// static curve a compressor's card draws, its live level riding it as a dot.
///
/// ▶ **Measured by running the device** (`wavelyne_dsp::analysis::level`):
/// steady tones climbing from −60 dBFS, each read once the device settles —
/// never a knee drawn from the threshold and ratio knobs.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LevelPoint {
    /// The tone's level, in dBFS.
    pub input_db: f64,
    /// What came out, settled, in dBFS.
    pub output_db: f64,
}

/// ⛔⛔ **ONE OF `Wavelyne Modelled Synth`'S ENVELOPES, AS A VOICE RUNS IT** — TASK-378, what
/// the `envelope` face draws.
///
/// ▶ **Run, not drawn**: `wavelyne_dsp::contour::trace` steps the very
/// runtime that plays a note through a held one and lets it go, so loops,
/// morphs and steps show as they sound. The envelopes come from the saved
/// controls through `crucible_envelopes`, the one door the device itself reads
/// them through — so the picture cannot read a control differently.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EnvelopeTrace {
    /// Which envelope: `amp`, `filter`, `pitch` or `pan` — the
    /// `score:envelope.kind` key its name is translated under.
    pub kind: String,
    /// Whether it is switched on.
    pub on: bool,
    /// How long the trace runs, in seconds.
    pub seconds: f64,
    /// When the key was let go, in seconds.
    pub released: f64,
    /// Its level, 0 to 1, at even moments from 0 to `seconds`.
    pub levels: Vec<f64>,
    /// ⛔ **Its A shape as it plays** — a starting shape, or the one drawn by
    /// hand — for the editor to draw and edit (stage 2).
    pub a: ShapeView,
    /// Its B shape, the same.
    pub b: ShapeView,
}

/// ⛔ **One point of a shape, as the editor draws it** — Freally Handscore's
/// `EnvPoint`, field for field, so the editor that came with it reads it
/// unchanged. ⚠ `time` in milliseconds always (a tempo-locked envelope reads
/// them at 120 BPM — `wavelyne_dsp::contour`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShapePoint {
    /// The segment's length to it, in milliseconds.
    pub time: f64,
    /// 0 to 1.
    pub level: f64,
    /// −1 to 1.
    pub tension: f64,
    /// How the segment to it bends.
    #[ts(type = "\"tension\" | \"sCurve\" | \"step\"")]
    pub bend: String,
}

/// ⛔ **One shape, as the editor draws it** — Handscore's `EnvShape`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShapeView {
    /// Where it starts, 0 to 1.
    pub start: f64,
    /// Its points, in order.
    pub points: Vec<ShapePoint>,
    /// The point held while the key is down.
    pub sustain: Option<u8>,
    /// The point the held loop goes back to.
    pub loop_start: Option<u8>,
    /// How it loops.
    #[ts(type = "\"off\" | \"forward\" | \"pingPong\"")]
    pub loop_mode: String,
}

impl ShapeView {
    /// A runtime shape, as the editor draws it.
    #[must_use]
    pub fn of(shape: &wavelyne_dsp::contour::Shape) -> Self {
        use wavelyne_dsp::contour::{Bend, LoopMode};
        Self {
            start: f64::from(shape.start),
            points: shape
                .points()
                .iter()
                .map(|point| ShapePoint {
                    time: f64::from(point.time),
                    level: f64::from(point.level),
                    tension: f64::from(point.tension),
                    bend: match point.bend {
                        Bend::Tension => "tension",
                        Bend::SCurve => "sCurve",
                        Bend::Step => "step",
                    }
                    .to_owned(),
                })
                .collect(),
            sustain: shape.sustain,
            loop_start: shape.loop_start,
            loop_mode: match shape.loop_mode {
                LoopMode::Off => "off",
                LoopMode::Forward => "forward",
                LoopMode::PingPong => "pingPong",
            }
            .to_owned(),
        }
    }

    /// ⛔ **The runtime shape this view describes, or `None`** — a bend or a
    /// loop it does not know, or numbers out of bounds
    /// (`wavelyne_dsp::contour::Shape::from_points`). It arrives from the
    /// page, so it is checked here before it is ever written.
    #[must_use]
    pub fn shape(&self) -> Option<wavelyne_dsp::contour::Shape> {
        use wavelyne_dsp::contour::{Bend, LoopMode, Point, Shape, MAX_POINTS};
        if self.points.is_empty() || self.points.len() > MAX_POINTS {
            return None;
        }
        let mut points = [Point::new(0.0, 0.0); MAX_POINTS];
        for (slot, point) in points.iter_mut().zip(&self.points) {
            #[allow(clippy::cast_possible_truncation)]
            {
                *slot = Point {
                    time: point.time as f32,
                    level: point.level as f32,
                    tension: point.tension as f32,
                    bend: match point.bend.as_str() {
                        "tension" => Bend::Tension,
                        "sCurve" => Bend::SCurve,
                        "step" => Bend::Step,
                        _ => return None,
                    },
                };
            }
        }
        let loop_mode = match self.loop_mode.as_str() {
            "off" => LoopMode::Off,
            "forward" => LoopMode::Forward,
            "pingPong" => LoopMode::PingPong,
            _ => return None,
        };
        #[allow(clippy::cast_possible_truncation)]
        Shape::from_points(
            self.start as f32,
            &points[..self.points.len()],
            self.sustain,
            self.loop_start,
            loop_mode,
        )
    }
}

/// How many moments a trace is read at.
const TRACE_POINTS: usize = 160;

/// The kinds, in `Wavelyne Modelled Synth`'s order.
const ENVELOPE_KINDS: [&str; wavelyne_dsp::voicelayer::ENVELOPES] =
    ["amp", "filter", "pitch", "pan"];

/// ⛔ **The traces for a device that draws them**, from its saved controls and
/// its drawn block.
fn envelope_traces(params: &[f64], state: &[u8]) -> Vec<EnvelopeTrace> {
    wavelyne_dsp::devices::instrument::modelled_synth_envelopes(params, state)
        .iter()
        .zip(ENVELOPE_KINDS)
        .map(|(envelope, kind)| {
            let trace = wavelyne_dsp::contour::trace(envelope, TRACE_POINTS);
            EnvelopeTrace {
                kind: kind.to_owned(),
                on: envelope.on,
                seconds: trace.seconds,
                released: trace.released,
                levels: trace.levels,
                a: ShapeView::of(&envelope.a),
                b: ShapeView::of(&envelope.b),
            }
        })
        .collect()
}

/// ⛔⛔ **DRAW ONE OF AN INSTRUMENT'S ENVELOPE SHAPES BY HAND — one gesture,
/// one undo step** (TASK-378, stage 2).
///
/// ▶ Two things change together, so they are one operation: the device's
/// drawn block (`Target::DeviceState`) takes the shape on `side` (0 for A, 1
/// for B) of `envelope` (Volume, Filter, Pitch, Pan), and that side's `Shape`
/// control turns to *Drawn* so it plays. `None` takes the drawing away and
/// turns the control back to `Init`.
///
/// ⛔ **Checked before anything is written**: a shape out of bounds, an
/// envelope or side that is not there, a device that draws no envelopes —
/// each refused in words. ⚠ A block the device holds that cannot be read
/// (a damaged file) is replaced rather than merged into.
///
/// ⚠ A drawn shape travels in the project, in a chain preset and in the rack,
/// never in a recipe line — see [`DevicePanelView::recipe_leaves_out`].
///
/// # Errors
/// A sentence the editor can show.
pub fn draw_envelope(
    track: &Track,
    device: DeviceId,
    envelope: usize,
    side: usize,
    shape: Option<&ShapeView>,
) -> Result<wavelyne_project::ops::Gesture, String> {
    use wavelyne_dsp::contour::{decode_drawn, encode_drawn, DRAWN, ENVELOPES};
    if envelope >= ENVELOPES || side > 1 {
        return Err("that envelope is not there".to_owned());
    }
    let held = track
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .ok_or_else(|| "that device is not on this track".to_owned())?;
    let DeviceKind::Stock { type_id } = &held.kind else {
        return Err("that device draws no envelopes".to_owned());
    };
    let spec = spec_of(type_id)
        .filter(|spec| spec.face.visual == wavelyne_dsp::face::Visual::Envelope)
        .ok_or_else(|| "that device draws no envelopes".to_owned())?;
    let drawn_shape = shape
        .map(|view| {
            view.shape()
                .ok_or_else(|| "that shape is out of bounds".to_owned())
        })
        .transpose()?;
    let mut drawn = decode_drawn(&held.state).unwrap_or([[None; 2]; ENVELOPES]);
    drawn[envelope][side] = drawn_shape;
    let state_edit = wavelyne_project::chain::set_device_state(track, device, encode_drawn(&drawn))
        .ok_or_else(|| "that drawing is too large".to_owned())?;
    let id = format!(
        "env_{}_shape_{}",
        ENVELOPE_KINDS[envelope],
        if side == 0 { "a" } else { "b" }
    );
    let index = spec
        .index_of(&id)
        .ok_or_else(|| "that device draws no envelopes".to_owned())?;
    #[allow(clippy::cast_precision_loss)]
    let choice = if drawn_shape.is_some() {
        DRAWN as f64
    } else {
        0.0
    };
    let (kind, mut edits) = set_param(track, device, index, choice)
        .ok_or_else(|| "that device does not have that control".to_owned())?;
    edits.insert(0, state_edit);
    Ok((kind, edits))
}

/// One control, as its knob needs it.
///
/// ⚠ **`Deserialize` as well as `Serialize`, because [`crate::plugins::DeviceCard`]
/// carries a few of these now and derives both.** The card is a view type that
/// goes out to the front end; nothing reads one back today, and the derive is
/// here to satisfy the one that contains it rather than because a round trip
/// exists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PanelParam {
    /// Stable across versions — it is what a recipe string names.
    pub id: String,
    /// ⛔ **What to show beside the control, in English.** ⚠ The FALLBACK: the
    /// panel shows [`Self::label_key`]'s translation and drops back to this
    /// only for a key no catalog has yet.
    pub name: String,
    /// ⛔ **The locale key's leaf** — the panel looks up `controls.<this>`.
    ///
    /// ▶ **It comes from here rather than being slugged in TypeScript**, so a
    /// renamed control produces a key the locale gate reports as missing
    /// instead of a panel that quietly reverts to English. ⚠ Shared across
    /// devices: `Gain` is one string for the whole roster, which is what § 3's
    /// control standard means.
    pub label_key: String,
    /// The suffix, and it is **never translated** — § 3.4.
    pub unit: String,
    /// The smallest value the DSP will act on.
    pub min: f64,
    /// The largest.
    pub max: f64,
    /// Where a double-click and an `Alt`-click both return to.
    pub default: f64,
    /// `linear`, `logarithmic`, `squared` or `stepped`.
    ///
    /// ⚠ Named rather than numbered — a panel switching on `1` is a panel whose
    /// meaning lives in two files. The same rule `plugins::domain_name` follows.
    pub taper: String,
    /// How many decimals the readout shows before `Shift`.
    pub decimals: u32,
    /// The labels, when this is a selector. ⚠ Empty otherwise. ⛔ In ENGLISH: the
    /// FALLBACK, as [`Self::name`] is — the panel shows [`Self::choice_keys`]'
    /// translations.
    pub choices: Vec<String>,
    /// ⛔ **Each choice's locale key's leaf**, in [`Self::choices`]' order — the
    /// panel looks up `controlChoices.<this>` (`src/components/devices/choices.ts`).
    ///
    /// ▶ `ParamSpec::choice_key`: one key per MEANING across the roster, so `Off`
    /// is one string for every device and `Peak` the detector is not `Peak` the
    /// band's shape. ⚠ Computed here rather than slugged in TypeScript, for
    /// [`Self::label_key`]'s reason. Empty for a continuous control.
    pub choice_keys: Vec<String>,
    /// Where it is.
    pub value: f64,
    /// ⛔ Where the control sits, in `0.0 ..= 1.0`, **through this control's
    /// own taper**. See the module note.
    pub travel: f64,
    /// ⛔ **The number the DSP is using**, formatted by the DSP's own formatter.
    pub readout: String,
    /// ⛔ **The same number with one more decimal**, for while `Shift` is down.
    ///
    /// ⚠ § 3.3: *"the readout gains a decimal place so the producer can see the
    /// precision they just bought."* Both strings come from the same formatter,
    /// so the fine one cannot say something the coarse one contradicts.
    pub readout_fine: String,
    /// ⛔ **Where this control resists**, or `None`.
    ///
    /// ⚠ **Decided here rather than guessed by the panel.** A control detents
    /// where a producer needs to find a place by feel, and that is its default
    /// when the default sits inside the range rather than at an end — a
    /// bipolar gain centres at 0, a threshold from −60 to 0 has nothing to
    /// find. A panel inferring it from the numbers would infer it differently
    /// the first time a range changed.
    pub detent: Option<f64>,
    /// ⛔⛔ **Why this control does nothing as the device stands**, as a locale key's leaf —
    /// the panel draws it disabled, saying `controlIdle.<this>` — or `None` while it is heard.
    ///
    /// ▶ The owner's rule for every release: no control may be dead. Wavelyne Guitar Amp on
    /// Crunch with its cabinet Paired ignored the microphone and the room while the panel left
    /// them live (TASK-653 §5.1). ⚠ **From the device itself** (`StockDevice::idle`), built with
    /// these settings — never a rule the panel keeps about another device's controls.
    /// ⚠ Absent while heard, so optional on the page's side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub idle_key: Option<String>,
    /// ⛔ **The same reason in English** — the FALLBACK, as [`Self::name`] is the label's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub idle: Option<String>,
    /// ⛔⛔ **Taken out, its place kept** (`wavelyne_dsp::device::ParamSpec::retired`; the owner,
    /// 2026-12-05: no live patent in any app). No panel, face, card or list draws it, and its
    /// device reads nothing from it; it is here only so every other control keeps its index.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub retired: bool,
}

/// A stock device's whole panel.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DevicePanelView {
    /// Which device on the track.
    pub id: DeviceId,
    /// Its `type_id`, so the panel can pick a layout where one exists.
    pub type_id: String,
    /// What it is called.
    pub name: String,
    /// Plain English, for the header's tooltip and the browser's search.
    pub what_it_is: String,
    /// Its declared delay, in frames. ⚠ § 3.1: *"a device with a latency shows
    /// it. Hiding it in a manual is how a producer discovers their drums are
    /// late."*
    pub latency_samples: u32,
    /// ⛔ **The same delay in milliseconds, computed HERE.**
    ///
    /// ⚠ The panel is not handed a sample rate to divide by. A rate of zero —
    /// a panel drawn before any device has opened — is an ordinary state, and a
    /// front end doing the division would print `Infinity ms` for it. `RackView`
    /// already carries `total_latency_ms` for the same reason.
    pub latency_ms: f64,
    /// Its controls, in panel order.
    pub params: Vec<PanelParam>,
    /// ⛔⛔ **WHAT THIS DEVICE LOOKS LIKE** — TASK-101. The panel draws the
    /// picture this names and nothing else; see `wavelyne_dsp::face::Face`.
    pub face: wavelyne_dsp::face::Face,
    /// ⛔ **The response it applies**, or empty for a device that draws none.
    ///
    /// ⚠ Sampled on `wavelyne_dsp::fft`'s drawn axis so it lines up with a
    /// spectrum — see [`CurvePoint`].
    pub curve: Vec<CurvePoint>,
    /// ⛔ **What it does to a signal**, or empty for a device that draws no
    /// transfer curve.
    ///
    /// ⚠ **Measured, not declared** — see [`TransferPoint`]. Eight saturators
    /// declared this picture and drew nothing until the measurement existed.
    pub transfer: Vec<TransferPoint>,
    /// ⛔ **How it answers each steady level**, or nothing — TASK-414: measured
    /// for a device whose face is `gainReduction` (`wavelyne_dsp::analysis::
    /// level`), absent where a steady tone moves nothing (a transient shaper,
    /// a ducker with no key) and on every other face. The live level rides it
    /// as a dot. ⚠ Optional across the seam, as `envelopes` is: sixty-odd
    /// faces have nothing to say here.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<LevelPoint>>,
    /// ⛔ **How much this device is taking off right now**, in decibels, or
    /// `None` for one that is not a dynamics device.
    ///
    /// ⚠ **The gain the DSP actually applied**, not a number drawn from the
    /// settings — § 3.5 is explicit that a trace computed from the controls is a
    /// picture of the panel rather than of the sound.
    pub reduction_db: Option<f64>,
    /// ⛔ **What it last measured the correlation to be**, `-1.0 ..= 1.0`, or
    /// `None`. See `wavelyne_dsp::device::StockDevice::correlation`.
    pub correlation: Option<f64>,
    /// ⛔ **How many notes it has moved**, or `None`. See
    /// `wavelyne_dsp::device::StockDevice::moved_notes`.
    #[ts(type = "number | null")]
    pub moved_notes: Option<u32>,
    /// ⛔ **How many notes it refused for want of a voice**, or `None`. See
    /// `wavelyne_dsp::device::StockDevice::voice_overflow`.
    #[ts(type = "number | null")]
    pub voice_overflow: Option<u32>,
    /// ⛔ **Its envelopes, each as a voice runs it** — TASK-378, for a device
    /// whose face is `envelope` (`Wavelyne Modelled Synth` and every factory instrument).
    ///
    /// ⚠ Optional across the seam rather than an empty list on every other
    /// device's panel: seventy-six faces have nothing to say here.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envelopes: Option<Vec<EnvelopeTrace>>,
    /// ⛔ **What this device's recipe line would leave out, as a key** —
    /// `devices.recipeLeavesOut.<key>` — or nothing. TASK-378: a hand-drawn
    /// envelope travels in the project and the rack, never in a line, and the
    /// recipe button says so rather than dropping it in silence.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe_leaves_out: Option<String>,
    /// ⛔ **The factory preset this device wears, and whether it was edited since** — TASK-679C
    /// (`crate::factory::worn`): the project's own record, so the open panel's mark is right
    /// after every move, an undo or a project opened again. Nothing for a device that wears
    /// none.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<crate::factory::WornPreset>,
}

/// The name a taper goes by across the seam.
const fn taper_name(taper: Taper) -> &'static str {
    match taper {
        Taper::Linear => "linear",
        Taper::Logarithmic => "logarithmic",
        Taper::Squared => "squared",
        Taper::Stepped => "stepped",
    }
}

/// One control, with the value this device currently has for it.
pub(crate) fn panel_param(spec: &ParamSpec, value: f64) -> PanelParam {
    let value = spec.clamp(value);
    let mut readout = String::new();
    let mut readout_fine = String::new();
    // ⚠ Writing into a `String` cannot fail; the `Result` is `fmt::Write`'s and
    // is discarded rather than unwrapped, because there is nothing to report.
    let _ = spec.format_into(value, false, &mut readout);
    let _ = spec.format_into(value, true, &mut readout_fine);
    // ⚠ A selector has nothing to find by feel and nothing between its steps.
    let detent =
        if spec.unit == Unit::Choice || spec.default <= spec.min || spec.default >= spec.max {
            None
        } else {
            Some(spec.default)
        };
    PanelParam {
        id: spec.id.to_owned(),
        name: spec.name.to_owned(),
        label_key: spec.label_key(),
        unit: if spec.unit == Unit::Choice {
            String::new()
        } else {
            spec.unit.suffix().trim().to_owned()
        },
        min: spec.min,
        max: spec.max,
        default: spec.default,
        taper: taper_name(spec.taper).to_owned(),
        decimals: u32::from(spec.decimals),
        choices: spec
            .choices
            .iter()
            .map(|label| (*label).to_owned())
            .collect(),
        choice_keys: spec.choice_keys(),
        value,
        travel: spec.to_travel(value),
        readout,
        readout_fine,
        detent,
        // ⚠ Only a built device can say; `panel_of` asks the one it builds.
        idle_key: None,
        idle: None,
        retired: spec.retired,
    }
}

/// ⛔ **The armed track's instrument, and where it is.**
///
/// ▶ The macro row needs the panel to draw the knobs and the two ids to move
/// one: `device_set_param` addresses a control by track, device and index.
/// ⚠ Carrying them together means the row cannot send a parameter to a device
/// that is no longer the one it drew.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ArmedPanel {
    /// Which track it is on.
    pub track: String,
    /// Which device it is.
    pub device: String,
    /// Its controls.
    pub panel: DevicePanelView,
    /// ⛔⛔ **WHETHER THIS INSTRUMENT'S PITCH CAN BE MODULATED.**
    ///
    /// ▶ Owner instruction, 2026-09-02: *"the sound-knob rack above the
    /// keyboard only needs to be visible when there are instruments that are
    /// being used that can be pitch modulated, and at no other time"*.
    ///
    /// ⚠ **This SUPERSEDES TASK-195 § 4's `noPitchMod` wording**, which asked
    /// for the knob to explain itself in words on a struck instrument. The
    /// owner's later instruction is that the rack is not drawn at all there, and
    /// the roadmap entry records the change.
    ///
    /// ⚠ **Answered by the backend, from the engine.** `secretarium::has_pitch_mod`
    /// is the one function that decides this — the same one the browser's pill
    /// narrows on — so the rack and the pill cannot disagree about whether a
    /// Marimba can be bent.
    pub pitch_mod: bool,
    /// ⛔ **The armed track's own level**, in decibels.
    ///
    /// ⚠ **The TRACK's, not a fifth device parameter.** `Freally MIDI Master`'s
    /// rack carries Gain and Pan because a generator there has no mixer strip;
    /// Wavelyne has one, and a second gain beside it would be two controls that do
    /// the same thing and drift. So the rack draws the strip's own values and
    /// moves them through `mixer_set_gain` / `mixer_set_pan`.
    pub gain_db: f32,
    /// The armed track's own pan, −1 to +1.
    pub pan: f32,
}

impl ArmedPanel {
    /// ⛔⛔ **THE ARMED INSTRUMENT'S PANEL, ASSEMBLED IN ONE PLACE.**
    ///
    /// ⚠ **Here rather than in `main.rs`.** The Tauri binary is a thin command
    /// layer and does not depend on `wavelyne-dsp`; asking the roster whether an
    /// instrument can be pitch-modulated is this crate's business, and keeping
    /// it here means the rack's answer and the browser pill's answer come from
    /// the same call to the same function.
    ///
    /// Returns `None` for a hosted plugin and for a stock device this build does
    /// not have — both are states the row simply draws nothing for.
    #[must_use]
    pub fn build(track: &Track, device: &Device, sample_rate: u32) -> Option<Self> {
        Self::of(track.id, track.gain_db, track.pan, device, sample_rate)
    }

    /// ⛔ **The same, from the three numbers it reads off the track** — SP4.
    ///
    /// ⚠ So a caller holding the session lock can copy those out, drop the
    /// lock, and build the panel after — building one can build a device.
    #[must_use]
    pub fn of(
        track: wavelyne_project::TrackId,
        gain_db: f32,
        pan: f32,
        device: &Device,
        sample_rate: u32,
    ) -> Option<Self> {
        let panel = device_panel(device, sample_rate)?;
        Some(Self {
            track: track.to_string(),
            device: device.id.to_string(),
            panel,
            pitch_mod: pitch_mod_of(device),
            // ⚠ The TRACK's own level and pan, so the rack's Gain and Pan are a
            // view over the mixer strip rather than a second pair that drifts.
            gain_db,
            pan,
        })
    }
}

/// ⛔ **Whether a device is a factory instrument whose pitch can be modulated.**
///
/// ⚠ **`false` for anything that is not one**, and that is an answer rather than
/// a gap: a hosted plugin has no engine of ours to ask, and a sampler's pitch is
/// its sample's.
#[must_use]
fn pitch_mod_of(device: &Device) -> bool {
    match &device.kind {
        DeviceKind::Stock { type_id } => {
            wavelyne_dsp::secretarium::find(type_id).is_some_and(|found| found.pitch_mod)
        }
        _ => false,
    }
}

/// ⛔⛔ **THE SPEC A STOCK DEVICE IS BUILT FROM — THE FACTORY LIBRARY'S TOO.**
///
/// ▶ IA5 / SP4. `registry::find` knows the 75 device specs; the 1,648 factory
/// instruments are not among them — `registry::build` resolves `factory.cello`
/// through `secretarium::find` onto **`Wavelyne Modelled Synth`'s** spec with a patch
/// installed. ⛔ `device_panel` asked `find` alone, so every factory instrument
/// had no panel and the macro row above the keyboard (`ArmedPanel`) was `None`
/// for all of them.
///
/// ⚠ The read-only half of the two-step `registry::build` makes, in the same
/// order: the roster first, then the factory library.
#[must_use]
pub fn spec_of(type_id: &str) -> Option<&'static DeviceSpec> {
    wavelyne_dsp::registry::find(type_id).or_else(|| {
        wavelyne_dsp::secretarium::find(type_id)
            .and_then(|_| wavelyne_dsp::registry::find("modelled_synth"))
    })
}

/// ⛔⛔ **EVERY CONTROL'S VALUE ON A FRESHLY BUILT DEVICE** — CRAPP5 / IA5.
///
/// ▶ **A factory instrument is not at its spec's defaults.** `ModelledSynth::factory`
/// sets the Engine selector to the patch's own engine — a Cello is `Bowed`, not
/// `Wavetable` — and the patch is only installed while that selector still
/// agrees with it. ⛔ A Cello added with EMPTY params had its first knob turn
/// `resize` the list with zeros, which wrote Engine = 0: the Cello became a
/// default Wavetable, and undo put back only the one knob it had turned.
///
/// ⚠ **Answered from the spec and the catalogue, never by building one.** A
/// `Wavelyne Modelled Synth` costs about 1.6 s to prime; the answer is the spec's defaults
/// with the Engine selector at the instrument's engine, which is exactly what
/// `ModelledSynth::factory` writes. `defaults_are_what_a_built_device_holds` below
/// builds real ones and holds the two together.
#[must_use]
pub fn defaults_of(type_id: &str) -> Vec<f64> {
    let Some(spec) = spec_of(type_id) else {
        return Vec::new();
    };
    let mut values = spec.defaults();
    if let Some(instrument) = wavelyne_dsp::secretarium::find(type_id) {
        // ⚠ By the selector's own labels, which are `EngineKind::name` in
        // `EngineKind::ALL`'s order — `registry::ENGINE_NAMES` says so.
        let engine = instrument.engine.name();
        let selector = spec.params.iter().position(|param| param.id == "engine");
        let choice = selector.and_then(|at| {
            spec.params[at]
                .choices
                .iter()
                .position(|label| *label == engine)
                .map(|choice| (at, choice))
        });
        if let Some((at, choice)) = choice {
            #[allow(clippy::cast_precision_loss)]
            {
                values[at] = choice as f64;
            }
        }
    }
    values
}

/// ⛔⛔ **ONE KNOB OF ONE DEVICE, AS A GESTURE — SAFE ON A DEVICE WHOSE
/// PARAMS WERE NEVER WRITTEN** — CRAPP5 / IA5, for projects saved before it.
///
/// ▶ `chain::set_param` grows a short list with ZEROS up to the knob, and the
/// model cannot know a device's defaults. On a factory instrument added before
/// `stock_defaults` seeded its values, the first turn of any knob therefore
/// wrote Engine = 0 — the Cello became a Wavetable — and undo put back only the
/// knob it turned.
///
/// ⚠ **So a short list is completed ONCE**, with what a freshly built device
/// holds (`defaults_of`), and every later turn is the small `DeviceParam` edit,
/// because the list is then full.
///
/// ⛔⛔ **On THAT DEVICE, and as the same undo step as the drag** — review of
/// 2026-09-25 (R3, item 3). ▶ The completion was a whole-TRACK write
/// (`chain::set_params` → `EditTrack`): the first knob drag was two undo steps,
/// the first to a value nobody chose, and in a room that whole-track snapshot
/// overwrote a peer's concurrent rename or device edit by last-writer-wins.
/// ⚠ `chain::set_param_completing` writes the device's list
/// (`Target::DeviceParams`) and the knob in one `EditDeviceParam`, and the
/// drag's later frames coalesce into it.
#[must_use]
pub fn set_param(
    track: &Track,
    device: DeviceId,
    index: usize,
    value: f64,
) -> Option<wavelyne_project::ops::Gesture> {
    let held = track.chain.devices.iter().find(|each| each.id == device)?;
    if let DeviceKind::Stock { type_id } = &held.kind {
        let mut fresh = defaults_of(type_id);
        // ⚠ The tail it completes is what the old project meant (`registry::MOVED_DEFAULTS`).
        if let Some(spec) = spec_of(type_id) {
            for (at, value) in fresh.iter_mut().enumerate().skip(held.params.len()) {
                if let Some(before) = wavelyne_dsp::registry::moved_default(spec, at) {
                    *value = before;
                }
            }
        }
        if held.params.len() < fresh.len() && index < fresh.len() {
            return wavelyne_project::chain::set_param_completing(
                track, device, fresh, index, value,
            );
        }
    }
    wavelyne_project::chain::set_param(track, device, index, value)
}

/// ⛔⛔ **WHETHER THIS PANEL NEEDS A DEVICE BUILT TO DRAW IT** — SP4.
///
/// ▶ `device_panel` built a whole device on every knob move, under the session
/// lock — for a factory instrument that is a primed `Wavelyne Modelled Synth`, about 1.6 s, per
/// pointermove. ⚠ **An INSTRUMENT that declares no picture skips the build**:
/// its panel is its controls, which come from the spec, and no instrument
/// reports a curve, a reduction, a correlation or a note count. Every effect and
/// note device is still built — a build costs them microseconds, and some report
/// a trace their `Face` does not name (`utility`'s correlation, for one).
///
/// ⛔ Pinned by `skipping_the_build_changes_no_panel`, which builds every device
/// in the roster and asserts that where this says *no*, a build would have
/// added nothing.
fn needs_a_build(spec: &DeviceSpec) -> bool {
    // ⚠ An envelope face is drawn from the controls through the runtime, with
    // no device built (`envelope_traces`) — building an `Wavelyne Modelled Synth` to draw one
    // would be SP4's second of synthesis for nothing. ⛔ TASK-674: nor a spectrum or a scope,
    // which are drawn only from the engine's own instance (`faces`): a device built here has
    // heard nothing — and building Wavelyne Wavetable (its engine, its kinds) on every knob move
    // of its face was its turn of SP4.
    spec.domain != wavelyne_dsp::device::Domain::Instrument
        || !matches!(
            spec.face.visual,
            wavelyne_dsp::face::Visual::None
                | wavelyne_dsp::face::Visual::Envelope
                | wavelyne_dsp::face::Visual::Spectrum
                | wavelyne_dsp::face::Visual::Scope
        )
}

/// ⛔ **The panel for one device in a chain**, or `None`.
///
/// ⚠ `None` for a hosted plugin — those open their own window through
/// `device_open_editor` — and for a stock device this build does not have,
/// which the rack already draws as a named placeholder.
///
/// ⛔ **May build a device, so never call it holding the session lock** — SP4.
/// Clone the device out first.
#[must_use]
pub fn device_panel(device: &Device, sample_rate: u32) -> Option<DevicePanelView> {
    panel_of(device, sample_rate, false)
}

/// What decides a level curve: the device, the rate and every saved setting,
/// bit for bit — exactly what [`panel_of`] builds the device from.
#[derive(PartialEq, Eq)]
struct LevelKey {
    type_id: String,
    rate: u64,
    settings: Vec<u64>,
}

/// How many level curves are kept.
const LEVEL_CURVES_KEPT: usize = 16;

/// ⛔ The level curves measured last, the newest first — see [`level_curve`].
static LEVEL_CURVES: std::sync::Mutex<
    std::collections::VecDeque<(LevelKey, Option<Vec<LevelPoint>>)>,
> = std::sync::Mutex::new(std::collections::VecDeque::new());

/// ⛔⛔ **A DYNAMICS DEVICE'S LEVEL CURVE, KEPT BY WHAT DECIDES IT** — 425.2's
/// review (BR12).
///
/// ▶ Measured by sending the device thirteen steady tones, each up to 0.6 s
/// of audio (`wavelyne_dsp::analysis::level`, TASK-414): 2–95 ms a panel
/// (the multiband one the most), off the audio thread — and the open panel is
/// read again on every change to the project that came another way (a peer,
/// an undo, another window, an arrangement edit), its own settings untouched,
/// measuring the same curve each time. ⛔ Kept by [`LevelKey`], so a panel
/// read again measures nothing. ⚠ A knob's own turn is new settings, and
/// measured: the page sends one turn at a time per control (`sendLatest`), so
/// a drag waits on each and never queues them. ⚠ The lock is never held
/// across a measurement.
fn level_curve(
    type_id: &str,
    settings: &[f64],
    rate: f64,
    built: &mut dyn wavelyne_dsp::device::StockDevice,
) -> Option<Vec<LevelPoint>> {
    use std::sync::PoisonError;
    let key = LevelKey {
        type_id: type_id.to_owned(),
        rate: rate.to_bits(),
        settings: settings.iter().map(|setting| setting.to_bits()).collect(),
    };
    {
        let mut kept = LEVEL_CURVES.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = kept
            .iter()
            .position(|(held, _)| *held == key)
            .and_then(|at| kept.remove(at))
        {
            let curve = found.1.clone();
            kept.push_front(found);
            return curve;
        }
    }
    let measured: Vec<LevelPoint> = wavelyne_dsp::analysis::level::measure(built, rate)
        .into_iter()
        .map(|point| LevelPoint {
            input_db: point.input_db,
            output_db: point.output_db,
        })
        .collect();
    let curve = (!measured.is_empty()).then_some(measured);
    let mut kept = LEVEL_CURVES.lock().unwrap_or_else(PoisonError::into_inner);
    // ⚠ Another read may have measured the same while this one did.
    kept.retain(|(held, _)| *held != key);
    kept.push_front((key, curve.clone()));
    kept.truncate(LEVEL_CURVES_KEPT);
    curve
}

/// [`device_panel`], with the build forced for the gate that holds
/// [`needs_a_build`] to its word.
fn panel_of(device: &Device, sample_rate: u32, always_build: bool) -> Option<DevicePanelView> {
    let DeviceKind::Stock { type_id } = &device.kind else {
        return None;
    };
    let spec = spec_of(type_id)?;
    if spec.params.is_empty() {
        return None;
    }
    // ⚠ A device whose parameters were never written — one added before Phase 7,
    // or a factory instrument added before CRAPP5 — reads what a freshly built
    // one holds, which is what a device a producer has not touched actually is.
    let fresh = defaults_of(type_id);
    let mut params: Vec<PanelParam> = spec
        .params
        .iter()
        .enumerate()
        .map(|(index, param)| {
            let value = device
                .params
                .get(index)
                .or_else(|| fresh.get(index))
                .copied()
                .unwrap_or(param.default);
            panel_param(param, value)
        })
        .collect();
    // ⛔⛔ **THE CURVE COMES FROM THE DEVICE ITSELF.**
    //
    // ▶ A device is built here, at this rate, with this producer's settings, and
    // asked what it does at each point of the drawn axis. That is
    // `StockDevice::curve_db_at` — the same function
    // `every_curve_a_device_draws_is_the_curve_it_applies`
    // measures against actual audio. Redrawing a filter's response in
    // TypeScript from its controls would be a second answer to one question,
    // and the two would part company the first time a Q was read differently.
    //
    // ⚠ **Built and thrown away.** The panel is drawn on a gesture, not per
    // block; constructing a device to ask it one question costs a few
    // microseconds off the audio thread and keeps the panel from holding a
    // handle on something the engine owns.
    let rate = if sample_rate == 0 {
        48_000.0
    } else {
        f64::from(sample_rate)
    };
    let mut curve = Vec::new();
    let mut transfer = Vec::new();
    let mut levels = None;
    let mut reduction_db = None;
    let mut correlation = None;
    let mut moved_notes = None;
    let mut voice_overflow = None;
    // ⛔ SP4 — only when something on the panel is measured. See `needs_a_build`.
    let built = if always_build || needs_a_build(spec) {
        // ⚠ `build_with`, so the saved values are SETTLED before the device is
        // asked anything — a curve read mid-glide is a curve of the defaults.
        let saved: Vec<(usize, f64)> = device.params.iter().copied().enumerate().collect();
        wavelyne_dsp::registry::build_with(type_id, &saved, rate, 512)
    } else {
        None
    };
    if let Some(mut built) = built {
        // ⛔⛔ **WHICH CONTROLS DO NOTHING AS IT STANDS, AND WHY** — the device's own answer
        // (`StockDevice::idle`), so the panel draws each disabled with its reason rather than
        // live and dead (the owner's rule: no control may be dead).
        for (index, param) in params.iter_mut().enumerate() {
            if let Some(idle) = built.idle(index) {
                param.idle_key = Some(idle.key.to_owned());
                param.idle = Some(idle.english.to_owned());
            }
        }
        if built.curve_db_at(1_000.0).is_some() {
            curve = (0..wavelyne_dsp::fft::AXIS_POINTS)
                .filter_map(|index| {
                    let hz = wavelyne_dsp::fft::axis_hz(index);
                    built.curve_db_at(hz).map(|db| CurvePoint { hz, db })
                })
                .collect();
        }
        // ⛔⛔ **AND WHAT IT DOES TO A SIGNAL, BY SENDING ONE THROUGH IT.**
        //
        // ▶ Only for a device that declared the picture — the measurement works
        // on any device, and running one for a card that will not draw it is
        // work nobody sees. ⚠ It costs a few milliseconds of processing off the
        // audio thread, on a gesture rather than per block, exactly as the curve
        // above does.
        if spec.face.visual == wavelyne_dsp::face::Visual::TransferCurve {
            transfer = wavelyne_dsp::analysis::transfer::measure(built.as_mut(), rate)
                .into_iter()
                .map(|point| TransferPoint {
                    input: point.input,
                    output: point.output,
                })
                .collect();
        }
        // ⛔⛔ TASK-414: **a dynamics device's level curve, by sending steady
        // tones through it** — what its card's live dot rides. Only for the
        // faces that draw it, on a gesture, off the audio thread.
        if spec.face.visual == wavelyne_dsp::face::Visual::GainReduction {
            levels = level_curve(type_id, &device.params, rate, built.as_mut());
        }
        // ⚠ A freshly built device has processed nothing, so these are its
        // resting values — what the face shows until the engine's own instance
        // answers (TASK-414: `wavelyne_audio::faces`, read by the page while
        // the face is on screen).
        reduction_db = built.reduction_db();
        correlation = built.correlation();
        moved_notes = built.moved_notes();
        voice_overflow = built.voice_overflow();
    }
    // ⛔ TASK-378: an envelope face draws its envelopes, and says what a recipe
    // line would leave out of them.
    let draws_envelopes = spec.face.visual == wavelyne_dsp::face::Visual::Envelope;

    Some(DevicePanelView {
        id: device.id,
        type_id: type_id.clone(),
        // ⛔ **The device's own declaration** — TASK-101. The panel draws the
        // picture this names; it does not decide one from the category.
        face: spec.face,
        // ⚠ A factory instrument is `Cello`, not `Wavelyne Modelled Synth` — the same
        // name the rack card and the browser give it.
        name: crate::plugins::device_name(&device.kind),
        what_it_is: wavelyne_dsp::secretarium::find(type_id).map_or_else(
            || spec.what_it_is.to_owned(),
            |found| found.family.name().to_owned(),
        ),
        latency_samples: device.latency_samples,
        latency_ms: if sample_rate == 0 {
            0.0
        } else {
            f64::from(device.latency_samples) * 1_000.0 / f64::from(sample_rate)
        },
        params,
        curve,
        transfer,
        levels,
        reduction_db,
        moved_notes,
        voice_overflow,
        correlation,
        preset: crate::factory::worn(device),
        envelopes: draws_envelopes.then(|| envelope_traces(&device.params, &device.state)),
        recipe_leaves_out: draws_envelopes
            .then(|| {
                wavelyne_dsp::devices::instrument::modelled_synth_recipe_leaves_out(
                    &device.params,
                    &device.state,
                )
            })
            .flatten()
            .map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::Domain;

    /// A panel at the rate the gates measure at.
    fn device_panel_at(device: &Device) -> Option<DevicePanelView> {
        device_panel(device, 48_000)
    }

    /// A stock device of `type_id` at its defaults.
    fn stock(type_id: &str) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    /// ⛔⛔ **THE SEAM, NOT THE MEASUREMENT.**
    ///
    /// ▶ `analysis::transfer` has its own gates and the card has its own gates.
    /// ⚠ **Neither says the two are connected** — and a measurement the panel
    /// never asks for is exactly the mechanism-with-no-caller this codebase has
    /// recorded eighteen times. This is the call.
    #[test]
    fn a_saturators_panel_carries_the_transfer_curve_it_was_measured_to_apply() {
        // ⚠ R2-4, M3's closeout (2026-10-31): the Wavelyne Guitar Amp (`amp`) and the
        // Wavelyne Amp Head (`amp_head`) left this list. Measured with a 50 Hz tone under
        // their own high-passes and cabinet, both drew a nearly flat line, so
        // they declare `Visual::EqCurve` now and carry their EQ — held below.
        for id in [
            "clipper",
            "tube_saturator",
            "tape",
            "drive",
            "wavefolder",
            "lo_fi",
            "saturator",
        ] {
            let Some(view) = device_panel_at(&stock(id)) else {
                panic!("{id} built no panel")
            };
            assert_eq!(
                view.face.visual,
                wavelyne_dsp::face::Visual::TransferCurve,
                "{id} no longer declares a transfer curve, so this gate is watching                  the wrong devices"
            );
            assert!(
                !view.transfer.is_empty(),
                "{id} declares a transfer curve and its panel carried none — the                  card will draw nothing, which is the state this task existed to fix"
            );
            // ⚠ And it is a MEASUREMENT rather than a copy of the input: a
            // straight line through the origin is what a broken alignment
            // produces, and every other assertion here passes on one.
            let departed = view
                .transfer
                .iter()
                .any(|point| (point.output - point.input).abs() > 1e-6);
            assert!(
                departed,
                "{id}'s transfer curve is the input unchanged, so it is not a                  measurement of anything"
            );
        }
        // ⛔ R2-4: the two amps draw their EQ, and their panels carry it.
        for id in ["amp_head", "guitar_amp"] {
            let Some(view) = device_panel_at(&stock(id)) else {
                panic!("{id} built no panel")
            };
            assert_eq!(
                view.face.visual,
                wavelyne_dsp::face::Visual::EqCurve,
                "{id} does not declare its EQ curve"
            );
            assert!(
                !view.curve.is_empty(),
                "⛔ {id} declares an EQ curve and its panel carried none — the card would draw nothing"
            );
        }
    }

    /// ⛔⛔ **EVERY DEVICE THAT DECLARES AN EQ CURVE CARRIES ONE ON ITS PANEL** — the M12–M14
    /// release-window probe (2026-11-14). ▶ `Wavelyne Filter` declared `Visual::EqCurve` and
    /// had no `curve_db_at`, so its panel carried no curve and its card drew nothing: no curve,
    /// and no live spectrum either, which is drawn into the curve's own axes. ⚠ The whole
    /// roster, so the next device to declare one without answering for it is caught here.
    #[test]
    fn every_device_that_declares_an_eq_curve_carries_one() {
        let declared: Vec<&str> = wavelyne_dsp::registry::ALL
            .iter()
            .filter(|spec| {
                spec.status == wavelyne_dsp::device::Status::Built
                    && spec.face.visual == wavelyne_dsp::face::Visual::EqCurve
            })
            .map(|spec| spec.type_id)
            .collect();
        assert!(
            declared.contains(&"filter"),
            "Wavelyne Filter no longer declares an EQ curve, so this gate is watching the wrong devices"
        );
        for id in declared {
            let Some(view) = device_panel_at(&stock(id)) else {
                panic!("{id} built no panel")
            };
            assert!(
                !view.curve.is_empty(),
                "⛔ {id} declares an EQ curve and its panel carried none — its card draws no curve and no live spectrum"
            );
            assert!(
                view.curve.iter().all(|point| point.db.is_finite()),
                "{id}'s curve has a point that is not a number"
            );
        }
    }

    /// ⚠ **The negative control.** Without it the gate above passes on a panel
    /// that attaches a curve to everything, which is the "picture of the panel"
    /// § 3.5 forbids arriving by a different door.
    #[test]
    fn a_device_that_declared_no_transfer_curve_carries_none() {
        let Some(view) = device_panel_at(&stock("compressor")) else {
            panic!("vise built no panel")
        };
        assert_ne!(view.face.visual, wavelyne_dsp::face::Visual::TransferCurve);
        assert!(
            view.transfer.is_empty(),
            "a compressor carried a transfer curve it never declared"
        );
    }

    /// ⛔ 425.2 (BR12): a level curve is kept by what decides it — a panel
    /// read again is the panel read first, whatever the device, and a setting
    /// turned is measured anew, never served the curve kept for the one before.
    ///
    /// ⚠ **At a rate no other test asks for** (425.2's last batch): the curves
    /// are kept once per process, so one another test had measured first made
    /// both reads here reads of the kept curve, and nothing here could see a
    /// cache that kept nothing at all. ⛔ Each curve is seen absent, then kept
    /// — and a read again is shown to be SERVED: the kept curve marked, the
    /// panel reads the mark.
    #[test]
    fn a_level_curve_is_kept_by_what_decides_it() {
        use std::sync::PoisonError;
        const RATE: u32 = 44_099;
        // The curve kept for `type_id` at its defaults at this test's rate, swapped for `curve`
        // when one is given: what was kept, `None` when nothing was.
        let kept_for = |type_id: &str,
                        curve: Option<Option<Vec<LevelPoint>>>|
         -> Option<Option<Vec<LevelPoint>>> {
            let mut kept = LEVEL_CURVES.lock().unwrap_or_else(PoisonError::into_inner);
            let (_, held) = kept.iter_mut().find(|(key, _)| {
                key.type_id == type_id
                    && key.rate == f64::from(RATE).to_bits()
                    && key.settings.is_empty()
            })?;
            Some(match curve {
                Some(curve) => std::mem::replace(held, curve),
                None => held.clone(),
            })
        };
        let marked = Some(vec![LevelPoint {
            input_db: 1.0,
            output_db: 2.0,
        }]);
        for spec in wavelyne_dsp::registry::ALL
            .iter()
            .filter(|spec| spec.face.visual == wavelyne_dsp::face::Visual::GainReduction)
        {
            let device = stock(spec.type_id);
            assert!(
                device.params.is_empty() && kept_for(spec.type_id, None).is_none(),
                "{}: measured before this test asked — the rate is not this test's own",
                spec.type_id
            );
            let first = device_panel(&device, RATE);
            assert!(first.is_some(), "{}: a panel", spec.type_id);
            let levels = first.as_ref().and_then(|view| view.levels.clone());
            // ⛔ Kept — and SERVED: the kept curve marked, a read again reads the mark.
            let held = kept_for(spec.type_id, Some(marked.clone()));
            let served = device_panel(&device, RATE).and_then(|view| view.levels);
            kept_for(spec.type_id, held.clone());
            assert_eq!(
                held,
                Some(levels),
                "⛔ {}: the curve measured was not kept",
                spec.type_id
            );
            assert_eq!(
                served, marked,
                "⛔ {}: a panel read again measured its curve again, not reading the one kept",
                spec.type_id
            );
            assert_eq!(
                device_panel(&device, RATE),
                first,
                "{}: a panel read again is not the panel read first",
                spec.type_id
            );
        }
        let mut harder = stock("compressor");
        harder.params = vec![-6.0];
        let kept = device_panel(&stock("compressor"), RATE).and_then(|view| view.levels);
        assert!(kept.is_some(), "the compressor's curve");
        assert_ne!(
            device_panel(&harder, RATE).and_then(|view| view.levels),
            kept,
            "⛔ a threshold turned drew the curve kept for the one before"
        );
    }

    /// ⛔ TASK-414: a compressor's card draws its level curve — measured — and
    /// a face that is not a gain reduction carries none.
    #[test]
    fn a_compressor_carries_its_level_curve_and_an_eq_does_not() {
        let compressor = device_panel_at(&stock("compressor")).expect("a panel");
        let levels = compressor
            .levels
            .expect("⛔ the compressor's card has no level curve");
        assert_eq!(levels.len(), 13);
        assert!((levels[0].input_db + 60.0).abs() < 1e-9);
        // ⚠ At its default −18 dB and 4:1, 0 dBFS in comes out well under it.
        let loudest = levels.last().expect("a point at 0 dBFS");
        assert!(
            loudest.output_db < -6.0,
            "0 dBFS through the default compressor came out at {:.1} dBFS",
            loudest.output_db
        );
        for type_id in ["eq", "tube_saturator", "doubler", "delay"] {
            let view = device_panel_at(&stock(type_id)).expect("a panel");
            assert!(view.levels.is_none(), "{type_id} carried a level curve");
        }
    }

    #[test]
    fn a_built_device_has_a_panel_with_every_control_on_it() {
        let panel = device_panel_at(&stock("compressor")).expect("a panel");
        let spec = wavelyne_dsp::registry::find("compressor").expect("in the roster");
        assert_eq!(panel.params.len(), spec.params.len());
        assert_eq!(panel.name, "Wavelyne Compressor");
        for (drawn, declared) in panel.params.iter().zip(spec.params) {
            assert_eq!(drawn.id, declared.id);
        }
    }

    #[test]
    fn a_control_the_device_cannot_hear_reaches_the_panel_with_its_reason() {
        // ⛔⛔ The owner's rule: no control may be dead. Wavelyne Guitar Amp at its defaults
        // is Crunch on Paired — its own built-in 4×12 — so the microphone and the room do
        // nothing there, and the panel must be told why (TASK-653 §5.1). ⚠ From the device's
        // own `idle`, so a cabinet chosen wakes them on the same panel.
        let idle = |panel: &DevicePanelView, id: &str| {
            panel
                .params
                .iter()
                .find(|param| param.id == id)
                .map(|param| (param.idle_key.clone(), param.idle.clone()))
                .expect("on the panel")
        };
        let mut amp = stock("guitar_amp");
        let panel = device_panel_at(&amp).expect("a panel");
        for id in ["mic_type", "mic_position", "mic_distance", "room_blend"] {
            let (key, english) = idle(&panel, id);
            assert!(key.is_some(), "{id} is drawn live on Paired Crunch");
            assert!(
                english.as_deref().is_some_and(|text| !text.is_empty()),
                "{id} has no reason in English"
            );
        }
        assert_eq!(idle(&panel, "gain"), (None, None), "Gain is heard");
        let cabinet = wavelyne_dsp::registry::find("guitar_amp")
            .and_then(|spec| spec.index_of("cabinet"))
            .expect("a Cabinet control");
        amp.params = defaults_of("guitar_amp");
        amp.params[cabinet] = 12.0;
        let chosen = device_panel_at(&amp).expect("a panel");
        assert_eq!(
            idle(&chosen, "room_blend"),
            (None, None),
            "a chosen cabinet hears its room"
        );
    }

    #[test]
    fn the_readout_is_the_dsps_own_and_not_a_second_formatter() {
        // ⛔ GATE 8. The panel is handed the string the DSP's formatter made,
        // so there is no second answer to drift from the first.
        let panel = device_panel_at(&stock("compressor")).expect("a panel");
        let threshold = &panel.params[0];
        assert_eq!(threshold.id, "threshold");
        assert_eq!(threshold.readout, "-18.0 dB");
        assert!((threshold.value - -18.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_control_gains_a_decimal_place_under_fine() {
        // ⛔ § 3.3: "the readout gains a decimal place so the producer can see
        // the precision they just bought."
        let panel = device_panel_at(&stock("compressor")).expect("a panel");
        let threshold = &panel.params[0];
        assert_eq!(threshold.readout, "-18.0 dB");
        assert_eq!(threshold.readout_fine, "-18.00 dB");
    }

    #[test]
    fn a_control_resists_where_a_producer_needs_to_find_a_place_by_feel() {
        // ⚠ A bipolar gain centres; a threshold that defaults away from its
        // ends still has a place worth finding; a selector has neither.
        let transient_shaper = device_panel_at(&stock("transient_shaper")).expect("a panel");
        let attack = &transient_shaper.params[0];
        assert_eq!(attack.id, "attack");
        assert_eq!(attack.detent, Some(0.0));

        let compressor = device_panel_at(&stock("compressor")).expect("a panel");
        let cell = compressor
            .params
            .iter()
            .find(|param| param.id == "cell")
            .expect("a selector");
        assert_eq!(cell.detent, None);

        // ⚠ A Mix control defaults to 100 %, which is its maximum: there is
        // nothing above it to come back from, so it does not resist.
        let mix = compressor
            .params
            .iter()
            .find(|param| param.id == "mix")
            .expect("a mix");
        assert_eq!(mix.detent, None);
    }

    #[test]
    fn a_selector_reads_its_label_rather_than_its_number() {
        let panel = device_panel_at(&stock("compressor")).expect("a panel");
        let cell = panel
            .params
            .iter()
            .find(|param| param.id == "cell")
            .expect("a cell selector");
        assert_eq!(cell.readout, "VCA");
        assert_eq!(cell.choices, ["VCA", "Opto", "FET", "Tube"]);
        // ⛔ And each choice's key, so the panel can say it in the producer's language.
        assert_eq!(cell.choice_keys, ["vCA", "opto", "fET", "tube"]);
        assert_eq!(cell.taper, "stepped");
        assert!(cell.unit.is_empty());
    }

    #[test]
    fn the_travel_goes_through_the_controls_own_taper() {
        // ⚠ A frequency knob is logarithmic. Its default at 1 kHz on a 20 Hz to
        // 20 kHz range sits just past halfway, not at 5 % — which is what a
        // panel computing `(value - min) / (max - min)` would draw.
        let panel = device_panel_at(&stock("eq")).expect("a panel");
        let freq = panel
            .params
            .iter()
            .find(|param| param.id == "freq3")
            .expect("a frequency control");
        assert_eq!(freq.taper, "logarithmic");
        let linear = (freq.value - freq.min) / (freq.max - freq.min);
        assert!(
            freq.travel > linear + 0.4,
            "the taper was not applied: travel {} against a linear {linear}",
            freq.travel
        );
    }

    #[test]
    fn a_device_whose_parameters_were_never_written_reads_its_defaults() {
        // ⚠ A project from before Phase 7.
        let panel = device_panel_at(&stock("channel_strip")).expect("a panel");
        let spec = wavelyne_dsp::registry::find("channel_strip").expect("in the roster");
        for (drawn, declared) in panel.params.iter().zip(spec.params) {
            assert!(
                (drawn.value - declared.default).abs() < f64::EPSILON,
                "{}",
                drawn.id
            );
        }
    }

    #[test]
    fn a_saved_value_out_of_range_is_clamped_and_the_readout_says_so() {
        // ⛔ § 3.3: "clamping happens once, at the edge, and the readout
        // reflects it."
        let mut device = stock("channel_strip");
        device.params = vec![1e9];
        let panel = device_panel_at(&device).expect("a panel");
        let spec = wavelyne_dsp::registry::find("channel_strip").expect("in the roster");
        assert!((panel.params[0].value - spec.params[0].max).abs() < f64::EPSILON);
        assert!((panel.params[0].travel - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn an_equaliser_hands_its_panel_the_curve_it_applies() {
        // ⛔⛔ § 3.5: *"the curve the device applies draws on the same axes as
        // the spectrum."* ▶ It comes from `StockDevice::curve_db_at` — the same
        // function the DSP measures against real audio — rather than from a
        // TypeScript twin of the filter design, which would be a second answer
        // to one question.
        let mut device = stock("channel_strip");
        // Low shelf at +12 dB, which is control index 1.
        device.params = vec![16.0, 12.0, 100.0];
        let view = device_panel_at(&device).expect("hilt draws a panel");
        assert_eq!(view.curve.len(), wavelyne_dsp::fft::AXIS_POINTS);

        let at = |hz: f64| -> f64 {
            view.curve
                .iter()
                .min_by(|a, b| (a.hz - hz).abs().total_cmp(&(b.hz - hz).abs()))
                .map(|point| point.db)
                .unwrap_or_default()
        };
        assert!(at(50.0) > 6.0, "the shelf drew {} dB at 50 Hz", at(50.0));
        assert!(
            at(8_000.0).abs() < 1.0,
            "the shelf drew {} dB at 8 kHz",
            at(8_000.0)
        );
    }

    #[test]
    fn the_curve_is_on_the_axis_a_spectrum_would_be_drawn_on() {
        // ⛔ **Two pictures of one thing have to line up.** They can only share
        // axes if they share a sampling, so both come from `fft::axis_hz`.
        let view = device_panel_at(&stock("eq")).expect("draws a panel");
        for (index, point) in view.curve.iter().enumerate() {
            let expected = wavelyne_dsp::fft::axis_hz(index);
            assert!(
                (point.hz - expected).abs() < 1e-9,
                "point {index} is at {} and the axis says {expected}",
                point.hz
            );
        }
        assert!((view.curve[0].hz - wavelyne_dsp::fft::AXIS_LOW_HZ).abs() < 1e-9);
        let last = view.curve.last().expect("has points");
        assert!((last.hz - wavelyne_dsp::fft::AXIS_HIGH_HZ).abs() < 1e-6);
    }

    #[test]
    fn a_device_with_no_curve_draws_none_rather_than_a_flat_line() {
        // ⚠ An empty curve is "this device has no response to show"; a flat one
        // is "this device does nothing", and they are different claims. A
        // compressor is the first and a bypassed equaliser is the second.
        let view = device_panel_at(&stock("compressor")).expect("vise draws a panel");
        assert!(view.curve.is_empty(), "a compressor drew a frequency curve");
        assert!(
            view.reduction_db.is_some(),
            "a compressor has no gain reduction to report"
        );
    }

    #[test]
    fn a_declared_device_has_no_panel_rather_than_an_empty_one() {
        // ⚠ An empty panel looks like a device whose controls failed to load.
        // The rack already draws a named placeholder, which says more.
        //
        // ⛔ **The declared device is looked up rather than named.** This test
        // used to say "reverb", and it broke the day `Wavelyne Reverb` was written —
        // which is a test failing for being right. It now asks the roster for
        // something still declared, so it goes on meaning the same thing until
        // the last of the seventy-five is built and then fails honestly.
        let declared = wavelyne_dsp::registry::ALL
            .iter()
            .find(|spec| spec.status == wavelyne_dsp::device::Status::Declared)
            .map(|spec| spec.type_id);
        if let Some(type_id) = declared {
            assert!(
                device_panel_at(&stock(type_id)).is_none(),
                "{type_id} is declared and drew a panel"
            );
        }
        assert!(device_panel_at(&stock("a-device-from-2027")).is_none());
    }

    #[test]
    fn a_hosted_plugin_has_no_panel_here_because_it_has_its_own_window() {
        let mut device = stock("compressor");
        device.kind = DeviceKind::Clap {
            identity: wavelyne_project::track::PluginIdentity {
                uid: "com.example.thing".to_owned(),
                name: "Thing".to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        };
        assert!(device_panel_at(&device).is_none());
    }

    /// ⛔⛔ **SP4 — `needs_a_build` KEEPS ITS WORD.** Every device in the
    /// roster, at its defaults, draws the same panel whether or not the build
    /// was skipped. ⚠ A device that started measuring something without
    /// declaring a face for it would lose its trace here — and this is where
    /// that goes red.
    #[test]
    fn skipping_the_build_changes_no_panel() {
        // ⚠ Review of 2026-09-25: at the defaults only, and the roster only.
        // ⛔ Every device at its defaults AND with every control moved off
        // them, and a factory instrument on every engine the library uses.
        // ⚠ A factory instrument at its defaults only: each costs a primed
        // `Wavelyne Modelled Synth`, and a moved Engine selector is the roster's crucible again.
        let factory = one_factory_instrument_per_engine();
        let roster = wavelyne_dsp::registry::ALL
            .iter()
            .map(|spec| spec.type_id.to_owned());
        for type_id in roster.chain(factory.iter().cloned()) {
            let Some(spec) = spec_of(&type_id) else {
                continue;
            };
            let at_defaults = stock(&type_id);
            let mut moved = stock(&type_id);
            moved.params = spec.params.iter().map(off_its_default).collect();
            let cases = if factory.contains(&type_id) {
                vec![at_defaults]
            } else {
                vec![at_defaults, moved]
            };
            for device in cases {
                assert_eq!(
                    panel_of(&device, 48_000, false),
                    panel_of(&device, 48_000, true),
                    "{type_id} with {:?} draws something from a built device that                      `needs_a_build` skips",
                    device.params
                );
            }
        }
    }

    /// ⚠ A control moved as far from its default as it goes — to whichever
    /// end is further, so a selector picks another choice.
    fn off_its_default(param: &wavelyne_dsp::device::ParamSpec) -> f64 {
        if (param.max - param.default).abs() >= (param.default - param.min).abs() {
            param.max
        } else {
            param.min
        }
    }

    /// ⚠ One factory instrument for each engine the library puts them on —
    /// building an `Wavelyne Modelled Synth` is the expensive part, and the ENGINE is what
    /// `defaults_of` and a build could disagree about.
    fn one_factory_instrument_per_engine() -> Vec<String> {
        let mut seen: Vec<&'static str> = Vec::new();
        let mut picked = Vec::new();
        for row in wavelyne_dsp::secretarium::catalogue() {
            let engine = row.engine.name();
            if !seen.contains(&engine) {
                seen.push(engine);
                picked.push(row.id.clone());
            }
        }
        picked
    }

    /// ⛔ **CRAPP5 — the seeded values ARE the built device's**, for a factory
    /// instrument on EVERY engine the library uses and a roster instrument.
    /// ⚠ Every one of the 1,648 rows is checked against its pinned patch,
    /// without a build, by `every_factory_instrument_is_seeded_on_the_engine_
    /// its_patch_is_pinned_to` in `tests/a_factory_instrument_keeps_its_engine.rs`.
    #[test]
    fn defaults_are_what_a_built_device_holds() {
        let mut type_ids = one_factory_instrument_per_engine();
        assert!(
            type_ids.len() > 2,
            "the library uses {} engines",
            type_ids.len()
        );
        type_ids.extend(["factory.cello".to_owned(), "factory.subbass".to_owned()]);
        type_ids.push("channel_strip".to_owned());
        for type_id in &type_ids {
            let built = wavelyne_dsp::registry::build(type_id, 48_000.0, 512).expect("builds");
            let held: Vec<f64> = (0..built.spec().params.len())
                .map(|index| built.param(index))
                .collect();
            assert_eq!(defaults_of(type_id), held, "{type_id}");
        }
        assert!(defaults_of("a-device-from-2027").is_empty());
    }

    /// ⛔ **IA5 — a factory instrument has a panel**, and never builds a
    /// `Wavelyne Modelled Synth` to draw it.
    #[test]
    fn a_factory_instrument_draws_its_panel_without_being_built() {
        let spec = spec_of("factory.cello").expect("resolves onto crucible");
        assert!(
            !needs_a_build(spec),
            "an instrument panel would prime an Wavelyne Modelled Synth"
        );
        let panel = device_panel_at(&stock("factory.cello")).expect("⛔ no panel for a factory id");
        assert_eq!(panel.params.len(), spec.params.len());
    }

    /// ⛔⛔ **TASK-378 — AN INSTRUMENT'S PANEL CARRIES ITS ENVELOPES AS THE
    /// RUNTIME RUNS THEM**, from its saved controls, for a factory id too; and
    /// a device whose face is not `envelope` carries none.
    #[test]
    fn a_crucibles_panel_carries_its_envelopes_as_the_runtime_runs_them() {
        let spec = spec_of("modelled_synth").expect("in the roster");
        let at = |id: &str| spec.index_of(id).expect("a control");
        let mut device = stock("factory.cello");
        device.params = spec.defaults();
        device.params[at("env_amp_on")] = 1.0;
        device.params[at("env_amp_shape_a")] = 1.0; // Pluck
        let panel = device_panel_at(&device).expect("a panel");
        let envelopes = panel.envelopes.expect("⛔ the envelope face got no traces");
        let kinds: Vec<&str> = envelopes.iter().map(|trace| trace.kind.as_str()).collect();
        assert_eq!(kinds, ["amp", "filter", "pitch", "pan"]);
        let amp = &envelopes[0];
        assert!(amp.on && !envelopes[1].on);
        assert_eq!(amp.levels.len(), TRACE_POINTS);
        let peak = amp.levels.iter().copied().fold(0.0, f64::max);
        assert!(peak > 0.9, "a pluck reaches the top: {peak}");
        assert!(
            amp.levels[TRACE_POINTS / 2] < 0.05,
            "and is gone well before the end"
        );
        // ⚠ Untouched controls read as the defaults: every envelope off.
        let fresh = device_panel_at(&stock("modelled_synth")).expect("a panel");
        assert!(fresh
            .envelopes
            .is_some_and(|traces| traces.iter().all(|trace| !trace.on)));
        let eq = device_panel_at(&stock("eq")).expect("a panel");
        assert!(eq.envelopes.is_none(), "an EQ drew envelopes");
    }

    /// ⛔⛔ **TASK-378 STAGE 2 — DRAWING A SHAPE IS ONE GESTURE**: the device's
    /// drawn block and its `Shape` control turned to *Drawn*, together; the
    /// panel then shows the drawn shape and says the recipe line leaves it out.
    /// Out of bounds, a side that is not there or a device that draws no
    /// envelopes is refused in words.
    #[test]
    fn drawing_an_envelope_is_one_gesture_and_the_panel_shows_what_was_drawn() {
        use wavelyne_project::op::{Target, Value};
        let mut track =
            wavelyne_project::track::Track::new(wavelyne_project::TrackKind::Midi, "Keys");
        let synth = stock("modelled_synth");
        let eq = stock("eq");
        let (synth_id, eq_id) = (synth.id, eq.id);
        track.chain.devices.push(synth);
        track.chain.devices.push(eq);
        // A shape held at a quarter.
        let quarter = ShapeView::of(&wavelyne_dsp::contour::Shape::dahdsr(
            0.0, 1.0, 0.0, 1.0, 0.25, 50.0,
        ));

        let (_, edits) = draw_envelope(&track, synth_id, 1, 1, Some(&quarter))
            .expect("⛔ the drawing was refused");
        let Some(Value::State(state)) = edits.first().map(|edit| edit.after.clone()) else {
            panic!("⛔ the gesture does not begin with the device's drawn block: {edits:?}");
        };
        assert!(
            matches!(edits[0].target, Target::DeviceState { device, .. } if device == synth_id)
        );
        let shape_b = spec_of("modelled_synth")
            .and_then(|spec| spec.index_of("env_filter_shape_b"))
            .expect("the control");
        let last = edits.last().expect("an edit");
        assert!(
            matches!(last.target, Target::DeviceParam { index, .. } if index as usize == shape_b)
                && last.after == Value::Real(wavelyne_dsp::contour::DRAWN as f64),
            "⛔ the filter's Shape B was not turned to Drawn: {last:?}"
        );

        // ⚠ The device as the gesture leaves it, drawn on the panel.
        let mut drawn = stock("modelled_synth");
        drawn.params = spec_of("modelled_synth").expect("in the roster").defaults();
        drawn.params[shape_b] = wavelyne_dsp::contour::DRAWN as f64;
        drawn.state = state;
        let panel = device_panel_at(&drawn).expect("a panel");
        let traces = panel.envelopes.expect("traces");
        assert_eq!(
            traces[1].b, quarter,
            "⛔ the panel does not show the drawn shape"
        );
        assert_eq!(panel.recipe_leaves_out.as_deref(), Some("drawnEnvelope"));
        assert!(device_panel_at(&stock("modelled_synth"))
            .and_then(|p| p.recipe_leaves_out)
            .is_none());

        // ⚠ Taken away: the block empties and the control goes back to Init.
        drawn.id = synth_id;
        track.chain.devices[0] = drawn;
        let (_, cleared) = draw_envelope(&track, synth_id, 1, 1, None).expect("cleared");
        assert_eq!(cleared[0].after, Value::State(Vec::new()));
        assert_eq!(
            cleared.last().map(|edit| edit.after.clone()),
            Some(Value::Real(0.0))
        );

        // ⛔ Refused in words.
        let mut loud = quarter.clone();
        loud.points[1].level = 3.0;
        assert!(draw_envelope(&track, synth_id, 0, 0, Some(&loud)).is_err());
        let mut bent = quarter.clone();
        bent.points[0].bend = "wobble".to_owned();
        assert!(draw_envelope(&track, synth_id, 0, 0, Some(&bent)).is_err());
        assert!(draw_envelope(&track, synth_id, 4, 0, Some(&quarter)).is_err());
        assert!(draw_envelope(&track, synth_id, 0, 2, Some(&quarter)).is_err());
        assert!(draw_envelope(&track, eq_id, 0, 0, Some(&quarter)).is_err());
    }

    #[test]
    fn every_built_device_in_the_roster_draws_a_panel() {
        // ⛔ **"What calls this?"** A device that is `Built` and has no panel is
        // a device a producer can add and cannot touch — the control-less
        // feature Phase Gate 4 found four of.
        for spec in wavelyne_dsp::registry::ALL {
            if spec.params.is_empty() {
                continue;
            }
            let panel = device_panel_at(&stock(spec.type_id));
            assert!(panel.is_some(), "{} has no panel", spec.name);
            let panel = panel.expect("just checked");
            assert_eq!(panel.params.len(), spec.params.len(), "{}", spec.name);
            for param in &panel.params {
                assert!(!param.readout.is_empty(), "{}.{}", spec.name, param.id);
                assert!(
                    (0.0..=1.0).contains(&param.travel),
                    "{}.{} travel {}",
                    spec.name,
                    param.id,
                    param.travel
                );
            }
        }
    }
}

#[cfg(test)]
mod milliseconds {
    use super::*;
    use wavelyne_project::track::Domain;

    /// A stock device carrying a declared latency.
    fn latent(samples: u32) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "clipper".to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: samples,
        }
    }

    #[test]
    fn a_latency_is_reported_in_milliseconds_as_well_as_frames() {
        // ⛔ § 3.1: "a device with a latency shows it."
        let panel = device_panel(&latent(48), 48_000).expect("a panel");
        assert_eq!(panel.latency_samples, 48);
        assert!((panel.latency_ms - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_rate_of_zero_is_zero_milliseconds_rather_than_an_infinity() {
        // ⚠ A panel drawn before any audio device has opened. The front end
        // would have printed `Infinity ms`.
        let panel = device_panel(&latent(48), 0).expect("a panel");
        assert!(panel.latency_ms.is_finite());
        assert!(panel.latency_ms.abs() < f64::EPSILON);
    }
}
