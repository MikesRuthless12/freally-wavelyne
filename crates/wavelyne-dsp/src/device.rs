//! ⛔ **What a stock device IS** — the one interface all 75 are written to, and
//! the one the hosted plugins already proved.
//!
//! ▶ **Phase 6 before Phase 7, and this is the reason.** `docs/product-roadmap.md`
//! Build order § 5: *"The stock devices are written against the same device
//! interface hosted plugins use, so the interface has to exist and be proven
//! against somebody else's code first."* [`StockDevice`] is that interface with
//! the sandbox taken off: same parameter model, same declared latency, same
//! bypass contract, same block shape.
//!
//! ## ⛔ The parameter is the contract, and gate 8 is why
//!
//! *"The readout equals the DSP value, asserted per control across the full
//! range including both clamps."* Seventy-five devices is a lot of places for a
//! panel and a DSP to disagree about the same number, so there is exactly one
//! description of each control — [`ParamSpec`] — it crosses the Tauri seam by
//! `ts-rs`, and the panel computes its readout from the same `min`, `max`,
//! `default` and [`Taper`] the DSP clamps with. ⛔ **A panel that carried its
//! own range would be the second opinion this whole design exists to prevent.**
//!
//! ## ⚠ `f64` in, `f64` out, and no `String` anywhere near `process`
//!
//! Formatting a value is a UI act and it allocates. [`ParamSpec::format_into`]
//! writes into a caller's buffer so a test can check the readout without
//! putting a `String` on the audio thread's side of the seam.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a device consumes and produces.
///
/// ⚠ **The same three `wavelyne_project::track::Domain` has**, deliberately not
/// shared: this crate does not depend on the project model, and the project
/// does not depend on the DSP. `tests/domains_agree.rs` asserts the two walk in
/// step, which is cheaper than a dependency in either direction.
///
/// ⛔ **It derives `TS` but does NOT export**, and the missing word is
/// load-bearing. ▶ Both `Domain`s used to carry `#[ts(export)]` to the same
/// path, so `src/bindings/Domain.ts` was written twice per test run and kept
/// whichever crate finished last — the file flipped between two doc comments
/// from one `cargo test` to the next and left the working tree dirty for no
/// reason anybody could see. The two types are structurally identical, so one
/// emitted file serves every binding that names either; `wavelyne_project` owns it
/// because the project model is what a `.wavelyne` file is written from.
///
/// ## ⛔⛔ IT IS CALLED `DeviceDomain` IN TYPESCRIPT, AND THAT IS NOT COSMETIC
///
/// ▶ **Two Rust types writing one binding file is a race, and dropping
/// `#[ts(export)]` does not stop it.** ts-rs writes a type whenever it is
/// reachable from something that *is* exported — and [`DeviceSpec`] carries a
/// `domain`, so `src/bindings/Domain.ts` was written from here anyway. Which
/// version survived depended on **which crate ran its tests last**, so
/// `check-bindings` reported drift on a tree nobody had touched — and would
/// eventually have reported none on a tree that had really changed.
///
/// ⚠ **Removing the word `export` was the first attempt and it did not work.**
/// It looked like it had, because the ordering happened to favour the project;
/// it came back the next time a `wavelyne-dsp` test ran last. The fix is a name of
/// its own, and `scripts/check-bindings.mjs` now refuses any two exported types
/// that would land on one path — watched failing against exactly this defect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/", rename = "DeviceDomain")]
pub enum Domain {
    /// Notes in, notes out — an arpeggiator, a chord device.
    Note,
    /// Notes in, audio out.
    Instrument,
    /// Audio in, audio out.
    Audio,
}

/// What a number means, so a panel can label it without being told twice.
///
/// ⛔ **Unit strings are NOT translated** — `build-stock-plugins-prompts.md`
/// § 3.4. `dB`, `Hz`, `ms` and `%` go in the locale files' `PRESERVED` list and
/// nowhere else, because a producer reading a German panel still expects `dB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Unit {
    /// A bare number.
    #[default]
    None,
    /// `dB`.
    Decibels,
    /// `dBTP` — true peak, which is not the same measurement and must not share
    /// a label with [`Self::Decibels`].
    TruePeakDecibels,
    /// `LUFS`.
    Lufs,
    /// `Hz`.
    Hertz,
    /// `ms`.
    Milliseconds,
    /// `s`.
    Seconds,
    /// `%`.
    Percent,
    /// `st`.
    Semitones,
    /// `¢`.
    Cents,
    /// `:1`, for a compression ratio.
    Ratio,
    /// `smp`.
    Samples,
    /// `°`.
    Degrees,
    /// `oct`.
    Octaves,
    /// A count of things — voices, stages, players.
    Count,
    /// One of a fixed list. ⚠ See [`ParamSpec::choices`].
    Choice,
}

impl Unit {
    /// The suffix a panel puts after the number. ⚠ Never translated.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::None | Self::Choice => "",
            Self::Decibels => " dB",
            Self::TruePeakDecibels => " dBTP",
            Self::Lufs => " LUFS",
            Self::Hertz => " Hz",
            Self::Milliseconds => " ms",
            Self::Seconds => " s",
            Self::Percent => " %",
            Self::Semitones => " st",
            Self::Cents => " ¢",
            Self::Ratio => ":1",
            Self::Samples => " smp",
            Self::Degrees => "°",
            Self::Octaves => " oct",
            Self::Count => "",
        }
    }
}

/// How a control's travel maps onto its value.
///
/// ▶ **A frequency knob is not linear and never has been.** 20 Hz to 20 kHz
/// across 270° puts everything below 2 kHz in the last five degrees if it is,
/// which is a filter nobody can set. The taper is part of the *control's*
/// description rather than the DSP's, which is why it lives here and not in the
/// device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Taper {
    /// Travel and value move together.
    #[default]
    Linear,
    /// Equal travel is equal *ratio* — every frequency and time control.
    /// ⚠ Requires `min > 0`; a logarithmic control through zero is not a thing,
    /// and [`ParamSpec::from_travel`] falls back to linear rather than
    /// answering a NaN.
    Logarithmic,
    /// Travel squared. For a control that wants resolution at the bottom
    /// without the full ratio law — a mix or a depth percentage.
    Squared,
    /// Whole numbers only. ⚠ A selector, a voice count, an oversampling factor.
    Stepped,
}

/// ⛔ **One control, described once**, for the DSP and the panel both.
// ⛔ **`Serialize` and not `Deserialize`.** A spec is compiled into the binary
// and travels one way — out to the panel, so it can draw a control from the
// same range the DSP clamps with. Nothing ever reads one back, and a
// `&'static [ParamSpec]` could not be deserialised into anyway.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ParamSpec {
    /// Stable across versions. ⛔ It is in the `.wavelyne` file and in a recipe
    /// string, so renaming one silently changes what a saved preset recalls.
    pub id: &'static str,
    /// ⛔ **What the panel calls it, in English.**
    ///
    /// ⚠ **The locale key is [`Self::label_key`], and it is derived from THIS
    /// rather than from [`Self::id`].** An earlier note here said the key was
    /// `device.<type_id>.<id>`, which would have been **525 keys** — one per
    /// device per control, so `Gain` on `Wavelyne Compressor` and `Gain` on `Wavelyne Program EQ` were two
    /// strings that had to be translated identically for ever. § 3 is a
    /// **control standard**: a label means one thing across the roster, so it
    /// gets one key. That is 317.
    pub name: &'static str,
    /// What the number means.
    pub unit: Unit,
    /// The smallest value the DSP will act on.
    pub min: f64,
    /// The largest.
    pub max: f64,
    /// Where a double-click and an `Alt`-click both return to.
    pub default: f64,
    /// How travel maps to value.
    pub taper: Taper,
    /// How many decimal places a readout shows. ⚠ `Shift` adds one — § 3.3,
    /// *"the readout gains a decimal place so the producer can see the
    /// precision they just bought."*
    pub decimals: u8,
    /// The labels, when [`Unit::Choice`]. ⚠ Empty otherwise.
    #[ts(type = "string[]")]
    pub choices: &'static [&'static str],
    /// ⛔⛔ **Taken out, its place kept** — [`Self::retired`]. A retired control is in no panel,
    /// card, layout, recipe or suggestion, and its device never reads it: the value an older
    /// project holds there is read past. ⚠ Its slot stays, because a project keeps a device's
    /// controls by position; a control deleted from the list would hand every later control the
    /// value of the one before it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub retired: bool,
}

impl ParamSpec {
    /// ⛔ **The locale key's leaf for this control's label.**
    ///
    /// ▶ `"Band 1 Frequency"` → `band1Frequency`, `"Pre-Delay"` → `preDelay`,
    /// `"Swap L/R"` → `swapLR`. The panel looks up `controls.<this>`.
    ///
    /// ⚠ **Derived from the NAME, not the id.** Two devices that call a control
    /// the same thing share a translation — which is what a control standard
    /// means — while their ids stay whatever each device needs them to be. ⛔
    /// The ids are not unique across the roster anyway: eleven devices have a
    /// `mix`.
    ///
    /// ⛔ **A renamed label changes its key**, so the locale gate reports the
    /// new one as missing rather than the panel quietly falling back to
    /// English. That is the whole reason this is not slugged in TypeScript.
    #[must_use]
    pub fn label_key(&self) -> String {
        key_for(self.name)
    }

    /// ⛔ **The locale key's leaf for choice `index`** — the panel looks up
    /// `controlChoices.<this>`, or `None` past the end of the list.
    ///
    /// ▶ `"Low Shelf"` → `lowShelf`, `"1/4 T"` → `1Over4T`, `"C#"` → `cSharp`:
    /// [`choice_key_for`], one key per MEANING across the roster, so `Off` is one
    /// string for every device and `Peak` the detector is not `Peak` the band.
    ///
    /// ⛔ Derived here and carried to the panel, for [`Self::label_key`]'s reason:
    /// a renamed choice produces a key the locale gate reports as missing, rather
    /// than a panel that quietly reverts to English.
    #[must_use]
    pub fn choice_key(&self, index: usize) -> Option<String> {
        self.choices
            .get(index)
            .map(|choice| choice_key_for(self.name, choice))
    }

    /// Every choice's key, in the list's order. ⚠ Empty for a continuous control.
    #[must_use]
    pub fn choice_keys(&self) -> Vec<String> {
        self.choices
            .iter()
            .map(|choice| choice_key_for(self.name, choice))
            .collect()
    }

    /// A continuous control.
    #[must_use]
    pub const fn new(
        id: &'static str,
        name: &'static str,
        unit: Unit,
        min: f64,
        max: f64,
        default: f64,
        taper: Taper,
        decimals: u8,
    ) -> Self {
        Self {
            id,
            name,
            unit,
            min,
            max,
            default,
            taper,
            decimals,
            choices: &[],
            retired: false,
        }
    }

    /// ⛔⛔ **This control, taken out with its place kept** (the owner, 2026-12-05: *"anything
    /// to do with something someone patented i do not want in any of my apps"*). For a control
    /// that cannot stay: no panel shows it and its device reads nothing from it. Why each one
    /// went is in `docs/legal-review.md`.
    #[must_use]
    pub const fn retired(self) -> Self {
        Self {
            retired: true,
            ..self
        }
    }

    /// A selector over a fixed list.
    #[must_use]
    pub const fn choice(
        id: &'static str,
        name: &'static str,
        choices: &'static [&'static str],
        default: f64,
    ) -> Self {
        Self {
            id,
            name,
            unit: Unit::Choice,
            min: 0.0,
            max: if choices.is_empty() {
                0.0
            } else {
                (choices.len() - 1) as f64
            },
            default,
            taper: Taper::Stepped,
            decimals: 0,
            choices,
            retired: false,
        }
    }

    /// ⛔ **The clamp, done once, at the edge** — § 3.3, *"clamping happens
    /// once, at the edge, and the readout reflects it."*
    ///
    /// ⚠ A NaN answers the default rather than propagating. A NaN parameter
    /// reaching a filter is a NaN in the state, and from there every subsequent
    /// sample on that track is silent for the rest of the session.
    #[must_use]
    pub fn clamp(&self, value: f64) -> f64 {
        if value.is_nan() {
            return self.default;
        }
        let clamped = value.clamp(self.min.min(self.max), self.max.max(self.min));
        if matches!(self.taper, Taper::Stepped) {
            clamped.round()
        } else {
            clamped
        }
    }

    /// Value from control travel in `0.0 ..= 1.0`.
    ///
    /// ⚠ It takes `&self` despite the name: `from_*` conventionally does not,
    /// but the mapping is a property of THIS control's range and taper, and a
    /// free function taking a `ParamSpec` would read worse at every call site.
    #[allow(clippy::wrong_self_convention)]
    #[must_use]
    pub fn from_travel(&self, travel: f64) -> f64 {
        let travel = if travel.is_nan() {
            0.0
        } else {
            travel.clamp(0.0, 1.0)
        };
        let value = match self.taper {
            Taper::Linear | Taper::Stepped => travel.mul_add(self.max - self.min, self.min),
            Taper::Squared => (travel * travel).mul_add(self.max - self.min, self.min),
            Taper::Logarithmic => {
                if self.min <= 0.0 || self.max <= 0.0 {
                    // ⚠ A logarithmic control through zero is not a thing. Fall
                    // back rather than answer a NaN, and say so here so nobody
                    // "fixes" it into a panic later.
                    travel.mul_add(self.max - self.min, self.min)
                } else {
                    self.min * (self.max / self.min).powf(travel)
                }
            }
        };
        self.clamp(value)
    }

    /// Control travel in `0.0 ..= 1.0` from a value. ⚠ The exact inverse of
    /// [`Self::from_travel`], which `tests` asserts over every registered
    /// control.
    ///
    /// ⚠ `&self` rather than `self` so the pair reads the same way round; the
    /// struct is `Copy` and the borrow costs nothing.
    #[allow(clippy::wrong_self_convention)]
    #[must_use]
    pub fn to_travel(&self, value: f64) -> f64 {
        let value = self.clamp(value);
        let span = self.max - self.min;
        if span.abs() < f64::EPSILON {
            return 0.0;
        }
        let travel = match self.taper {
            Taper::Linear | Taper::Stepped => (value - self.min) / span,
            Taper::Squared => ((value - self.min) / span).max(0.0).sqrt(),
            Taper::Logarithmic => {
                if self.min <= 0.0 || self.max <= 0.0 {
                    (value - self.min) / span
                } else {
                    (value / self.min).ln() / (self.max / self.min).ln()
                }
            }
        };
        travel.clamp(0.0, 1.0)
    }

    /// ⛔ **The readout**, written into a caller's buffer.
    ///
    /// ⚠ **No allocation, so a gate can call it in a loop over 75 devices and
    /// every control's full range without measuring an allocator instead of a
    /// formatter.** The panel calls the TypeScript twin of this; gate 8 asserts
    /// they agree.
    ///
    /// # Errors
    ///
    /// Whatever `fmt::Write` returns — for a `String` sink, never.
    pub fn format_into<W: core::fmt::Write>(
        &self,
        value: f64,
        fine: bool,
        out: &mut W,
    ) -> core::fmt::Result {
        let value = self.clamp(value);
        if self.unit == Unit::Choice {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let index = value.round().max(0.0) as usize;
            return out.write_str(self.choices.get(index).copied().unwrap_or("—"));
        }
        let decimals = usize::from(self.decimals) + usize::from(fine);
        write!(out, "{value:.decimals$}{}", self.unit.suffix())
    }
}

/// Which build batch a device belongs to, so the roster can be counted the way
/// the spec counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Category {
    /// An instrument device — a player, not a sound. 14 of them.
    Instrument,
    /// One of the 28 a producer cannot work without.
    CoreEffect,
    /// One of the 17 that exist nowhere else.
    Signature,
    /// One of the 16 note devices.
    NoteEffect,
}

/// ⛔ **How much of a device is actually built.**
///
/// ▶ **This field exists because of what this project keeps finding.** Four
/// times in three phases a whole mechanism has been correct with nothing
/// assembling it, and every time the suite was green. A roster that listed 75
/// devices with no way to say which ones make a sound would be the fifth. ⛔ The
/// README, the CHANGELOG and the docs site quote
/// [`crate::registry::implemented_count`], never `ALL.len()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Status {
    /// Its DSP is built, its gates run, and [`build`] returns one.
    Built,
    /// Its slot, name, domain and panel are declared and its DSP is not written
    /// yet. ⛔ [`build`] returns `None`, the browser shows it greyed with the
    /// reason, and no chain can contain one.
    Declared,
}

/// ⛔ **An English label as a locale key's leaf**, shared by control names and
/// by the options inside a selector.
///
/// ▶ Letters and digits survive, everything else is a word boundary, and each
/// word after the first is capitalised: `"Low Cut"` → `lowCut`, `"Odd / Even"`
/// → `oddEven`, `"12 dB/oct"` → `12DbOct`.
///
/// ⚠ **Digits do not start a new word.** `"Band 1 Frequency"` is
/// `band1Frequency` rather than `band1frequency`, because the `1` ends a word
/// and `Frequency` starts the next.
#[must_use]
pub fn key_for(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut fresh = false;
    for character in label.chars() {
        if character.is_ascii_alphanumeric() {
            if out.is_empty() {
                out.push(character.to_ascii_lowercase());
            } else if fresh {
                out.push(character.to_ascii_uppercase());
            } else {
                out.push(character);
            }
            fresh = false;
        } else {
            // ⚠ Only a real separator starts a new word, and only if something
            // is already there — a leading `/` must not capitalise the first
            // letter.
            fresh = !out.is_empty();
        }
    }
    out
}

/// ⛔⛔ **A word that means two things on the roster, given a key for each** — the
/// exception to [`choice_key_for`]'s rule that a choice's key is its English.
///
/// ▶ A control standard means one word, one meaning, one translation — and a few
/// words do two jobs. `Peak` is a detector's reading on a compressor and a band's
/// shape on an EQ; German says *Spitze* for the one and *Glocke* for the other.
/// Sharing a key would put one meaning's translation on the other's control in
/// every language, and English would still read correctly, so nothing else would
/// ever notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChoiceSense {
    /// The English choice, exactly as a spec writes it.
    pub choice: &'static str,
    /// ⛔ The control it is a choice OF, by a word in its label (`"Detector"`
    /// matches `Band 7 Detector`). The first sense whose word the label holds wins.
    pub label_word: &'static str,
    /// The key it takes there, in place of its English's.
    pub key: &'static str,
}

/// ⛔ **Every word on the roster that means two things**, and the key each meaning
/// takes. `every_choice_has_a_key` holds that each sense still reaches a control of
/// the roster, so a sense cannot outlive its word.
///
/// ▶ The word's OTHER meaning keeps the plain key (`Peak` the detector is `peak`).
/// ⚠ A sense may name a control a builder's branch brings and the roster does not
/// hold yet (Wavelyne Shaper's `Drive Curve`, the delay's `LFO 1 Curve`): it takes
/// effect the moment that control arrives, and waits on the test's `AWAITING` list
/// until then.
pub const CHOICE_SENSES: &[ChoiceSense] = &[
    // a filter that peaks, not a detector reading its peaks
    ChoiceSense {
        choice: "Peak",
        label_word: "Spectral Filter",
        key: "peakFilter",
    },
    // a filter that peaks, not a detector reading its peaks
    ChoiceSense {
        choice: "Peak",
        label_word: "Filter Type",
        key: "peakFilter",
    },
    // the struck object, not the EQ band's shape
    ChoiceSense {
        choice: "Bell",
        label_word: "Object",
        key: "bellObject",
    },
    // a pipe, not a valve
    ChoiceSense {
        choice: "Tube",
        label_word: "Object",
        key: "tubeObject",
    },
    // the note's gate as a modulation source, not a gate on the sound
    ChoiceSense {
        choice: "Gate",
        label_word: "Input",
        key: "gateSignal",
    },
    // the key played, not the side-chain key
    ChoiceSense {
        choice: "Key",
        label_word: "Mod",
        key: "playedKey",
    },
    // Wavelyne Grain Layers' rock fold (its Fold control), not wavefolding
    ChoiceSense {
        choice: "Fold",
        label_word: "Mod",
        key: "rockFold",
    },
    // a limiter's snappy character, not snapping to a step
    ChoiceSense {
        choice: "Snap",
        label_word: "Character",
        key: "snapCharacter",
    },
    // the lesser of two inputs, not minimum phase
    ChoiceSense {
        choice: "Minimum",
        label_word: "Operation",
        key: "minimumOf",
    },
    // the greater of two inputs, not the highest setting
    ChoiceSense {
        choice: "Maximum",
        label_word: "Operation",
        key: "maximumOf",
    },
    // multiplying a value, not a musical scale
    ChoiceSense {
        choice: "Scale",
        label_word: "Operation",
        key: "scaleBy",
    },
    // an open-backed cabinet, not an open voicing
    ChoiceSense {
        choice: "Open",
        label_word: "Enclosure",
        key: "openBack",
    },
    // a closed-back cabinet, not a close voicing
    ChoiceSense {
        choice: "Closed",
        label_word: "Enclosure",
        key: "closedBack",
    },
    // an open, airy stage, not an open voicing
    ChoiceSense {
        choice: "Open",
        label_word: "Make-Up",
        key: "openSound",
    },
    // a wide voicing, not a wideband detector
    ChoiceSense {
        choice: "Wide",
        label_word: "Spread",
        key: "wideVoicing",
    },
    // a wide bell, not a wideband detector
    ChoiceSense {
        choice: "Wide",
        label_word: "Width",
        key: "wideQ",
    },
    // a keyboard split, not a split-band de-esser
    ChoiceSense {
        choice: "Split",
        label_word: "Layer Mode",
        key: "keyboardSplit",
    },
    // a glide split in two, not a split-band de-esser
    ChoiceSense {
        choice: "Split",
        label_word: "Past the Range",
        key: "splitSlide",
    },
    // a middling amount, not the mid of mid/side
    ChoiceSense {
        choice: "Mid",
        label_word: "Bass Cut",
        key: "midAmount",
    },
    // the midrange, not the mid of mid/side
    ChoiceSense {
        choice: "Mid",
        label_word: "Voicing",
        key: "midrange",
    },
    // the midrange, not the mid of mid/side
    ChoiceSense {
        choice: "Mid",
        label_word: "Boost",
        key: "midrange",
    },
    // the low band, not a low amount
    ChoiceSense {
        choice: "Low",
        label_word: "Band Solo",
        key: "bandLow",
    },
    // the mid band, not the mid of mid/side
    ChoiceSense {
        choice: "Mid",
        label_word: "Band Solo",
        key: "bandMid",
    },
    // the high band, not a high amount
    ChoiceSense {
        choice: "High",
        label_word: "Band Solo",
        key: "bandHigh",
    },
    // a dynamic microphone, not a dynamic EQ band
    ChoiceSense {
        choice: "Dynamic",
        label_word: "Mic",
        key: "dynamicMic",
    },
    // the engine of hits and booms, not a punchy compressor style
    ChoiceSense {
        choice: "Impact",
        label_word: "Engine",
        key: "impactEngine",
    },
    // a wind instrument, not the weather
    ChoiceSense {
        choice: "Wind",
        label_word: "Engine",
        key: "windEngine",
    },
    // a major chord, not the major scale
    ChoiceSense {
        choice: "Major",
        label_word: "Chord",
        key: "majorChord",
    },
    // a minor chord, not the minor scale
    ChoiceSense {
        choice: "Minor",
        label_word: "Chord",
        key: "minorChord",
    },
    // a major chord, not the major scale
    ChoiceSense {
        choice: "Major",
        label_word: "Shape",
        key: "majorChord",
    },
    // a minor chord, not the minor scale
    ChoiceSense {
        choice: "Minor",
        label_word: "Shape",
        key: "minorChord",
    },
    // an inversion
    ChoiceSense {
        choice: "1st",
        label_word: "Inversion",
        key: "inversion1st",
    },
    // an inversion, not the second harmonic
    ChoiceSense {
        choice: "2nd",
        label_word: "Inversion",
        key: "inversion2nd",
    },
    // an inversion, not the third harmonic
    ChoiceSense {
        choice: "3rd",
        label_word: "Inversion",
        key: "inversion3rd",
    },
    // a chord up to its seventh, not the seventh harmonic
    ChoiceSense {
        choice: "7th",
        label_word: "Degrees",
        key: "degree7th",
    },
    // a chord up to its ninth
    ChoiceSense {
        choice: "9th",
        label_word: "Degrees",
        key: "degree9th",
    },
    // a chord up to its eleventh
    ChoiceSense {
        choice: "11th",
        label_word: "Degrees",
        key: "degree11th",
    },
    // a chord up to its thirteenth
    ChoiceSense {
        choice: "13th",
        label_word: "Degrees",
        key: "degree13th",
    },
    // an amplifier's class, not the note A
    ChoiceSense {
        choice: "A",
        label_word: "Class",
        key: "ampClassA",
    },
    // an amplifier's class
    ChoiceSense {
        choice: "AB",
        label_word: "Class",
        key: "ampClassAB",
    },
    // an arpeggio's direction, not upward and downward compression
    ChoiceSense {
        choice: "Up and Down",
        label_word: "Arp",
        key: "upThenDown",
    },
    // an arpeggio's direction, not upward and downward compression
    ChoiceSense {
        choice: "Up and Down",
        label_word: "Chord Pattern",
        key: "upThenDown",
    },
    // one cycle of the curve, not taking turns
    ChoiceSense {
        choice: "Cycle",
        label_word: "Time Range",
        key: "oneCycle",
    },
    // a crunching noise, not an amp's crunch
    ChoiceSense {
        choice: "Crunch",
        label_word: "Noise",
        key: "crunchNoise",
    },
    // a metallic noise, not the metal amp voicing
    ChoiceSense {
        choice: "Metal",
        label_word: "Noise",
        key: "metalNoise",
    },
    // inside the feedback loop, not a looping playback
    ChoiceSense {
        choice: "Loop",
        label_word: "Placement",
        key: "feedbackLoop",
    },
    // even harmonics, not evenly spaced
    ChoiceSense {
        choice: "Even",
        label_word: "Saturation",
        key: "evenHarmonics",
    },
    // a square-law curve, not a square wave
    ChoiceSense {
        choice: "Square",
        label_word: "Curve",
        key: "squared",
    },
    // a square-root curve, not a root note
    ChoiceSense {
        choice: "Root",
        label_word: "Curve",
        key: "squareRoot",
    },
];

/// ⛔ **A choice's locale key's leaf** — [`key_for`] over its English, with the
/// symbols that carry meaning spelled out first, unless [`CHOICE_SENSES`] gives the
/// word a key of its own on this control.
///
/// ▶ [`key_for`] drops every symbol, which is right for a label and wrong for a
/// choice, where `1/2` and `12`, `C` and `C#`, `+12` and `-12` are different
/// settings. So `#` is `Sharp`, `/` between digits `Over`, `.` between digits
/// `Point`, a sign `Plus` or `Minus`, `%` `Percent`, `&` `And`, `:` between digits
/// `To`, `÷` `DividedBy`, `×` `Times`: `"1/4 T"` → `1Over4T`, `"C#"` → `cSharp`,
/// `"-12 dB"` → `minus12DB`. An accented letter is its plain one.
#[must_use]
pub fn choice_key_for(label: &str, choice: &str) -> String {
    if let Some(sense) = CHOICE_SENSES
        .iter()
        .find(|sense| sense.choice == choice && label.contains(sense.label_word))
    {
        return sense.key.to_owned();
    }
    key_for(&spell_symbols(choice))
}

/// The symbols a choice's meaning rests on, as words — see [`choice_key_for`].
fn spell_symbols(choice: &str) -> String {
    let characters: Vec<char> = choice.chars().collect();
    let digit = |at: Option<&char>| at.is_some_and(char::is_ascii_digit);
    let mut out = String::with_capacity(choice.len() + 8);
    for (at, character) in characters.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|was| characters.get(was));
        let after = characters.get(at + 1);
        let word = match character {
            '#' | '♯' => Some("Sharp"),
            '♭' => Some("Flat"),
            '/' if digit(before) && digit(after) => Some("Over"),
            '.' | ',' if digit(before) && digit(after) => Some("Point"),
            ':' if digit(before) && digit(after) => Some("To"),
            '+' => Some("Plus"),
            '-' | '−' if digit(after) && !digit(before) => Some("Minus"),
            '%' => Some("Percent"),
            '&' => Some("And"),
            '∞' => Some("Infinity"),
            '÷' => Some("DividedBy"),
            '×' => Some("Times"),
            _ => None,
        };
        match word {
            Some(word) => {
                out.push(' ');
                out.push_str(word);
                out.push(' ');
            }
            // ⚠ An accented letter is its plain one (`Bézier` → `bezier`): `key_for`
            // keeps ASCII letters only, and would otherwise split the word in two.
            None => out.push(plain_letter(*character)),
        }
    }
    out
}

/// A Latin letter with its accent taken off, or the character as it was.
const fn plain_letter(character: char) -> char {
    match character {
        'á' | 'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ï' => 'i',
        'ó' | 'ô' | 'ö' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// ⛔ **One device, described once.**
// ⛔ One way out, exactly as `ParamSpec` is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DeviceSpec {
    /// What `DeviceKind::Stock { type_id }` carries — the key a saved project,
    /// a chain preset and a recipe line store.
    ///
    /// ⛔⛔ **RENAMED ONCE, AND EVERY OLD ONE STILL READS.** ▶ The ids were
    /// codenames (`whetstone`, `vise`, `crucible`) until the owner's rename of
    /// 2026-11-12 made them the device's plain name (`eq`, `compressor`,
    /// `modelled_synth`). A project saved before it names the old id, so
    /// [`crate::renamed`] keeps every one of them and every reader that takes an
    /// id from outside the running app asks it: an old id becomes today's, never
    /// the missing-device placeholder. ⚠ A rename that skipped that table would
    /// empty every rack a producer has saved.
    pub type_id: &'static str,
    /// What it is called on the panel and in the browser.
    ///
    /// ⚠ **This is the only name a producer ever sees**, and it is deliberately
    /// **not translated**: a device name is a product name, the way *EQ Eight*
    /// is in every language Live ships.
    pub name: &'static str,
    /// ⛔ **Plain producer English, and the browser indexes it.**
    /// `build-audio-midi-prompts.md` § 1: *"the search index over that column is
    /// not optional — it is the only thing making an evocative name usable, and
    /// shipping the names without it makes the whole set worse than generic
    /// ones."* A producer who types "compressor" finds `Wavelyne Compressor`.
    pub what_it_is: &'static str,
    /// What it consumes and produces.
    pub domain: Domain,
    /// Which of the four groups the count in § 1 puts it in.
    pub category: Category,
    /// How much of it is built.
    pub status: Status,
    /// ⛔⛔ **WHAT THIS DEVICE LOOKS LIKE** — TASK-101, and the owner's rule:
    /// *"you cannot have the same type of UI card for every Audio
    /// Effect/MIDI effect."*
    ///
    /// ⚠ **Declared here rather than decided by the front end**, because the
    /// answer depends on what the DSP measures — a device whose face said
    /// *gain reduction* while its code measured none would be an animation.
    /// See [`crate::face::Face`].
    pub face: crate::face::Face,
    /// Its controls, **in panel order** — § 3.4, *"the Controls column of every
    /// spec row is the layout."*
    // ⚠ `as` rather than `type`: `#[ts(type = "...")]` writes the text and
    // nothing else, so the generated file said `ParamSpec[]` with no import of
    // `ParamSpec` and did not compile. `as` tells ts-rs what the shape IS, so it
    // emits the import too.
    #[ts(as = "Vec<ParamSpec>")]
    pub params: &'static [ParamSpec],
    /// ⛔ **The places a FILE goes**, in panel order, and empty for the
    /// sixty-eight devices that take none.
    ///
    /// ▶ **A control is a number; a sample is not.** [`ParamSpec`] carries
    /// `f64` because the audio thread may not see a `String`, so seven
    /// instruments — `Wavelyne Sampler`, `Wavelyne Multisampler`, `Wavelyne Drum Machine`, `Wavelyne Drum Sampler`, `Wavelyne Track Replay`, `Wavelyne Granular Player`,
    /// `Wavelyne Folder Kit` — had a `Sample` row in their spec that no control could
    /// express, and were `Declared` for exactly that reason. The panel draws a
    /// drop target per slot, the `.wavelyne` file stores a path against the slot's
    /// `id`, and the host decodes off-thread and calls
    /// [`StockDevice::load_sample`]. See [`crate::sample`].
    #[ts(as = "Vec<crate::sample::SampleSlot>")]
    pub samples: &'static [crate::sample::SampleSlot],
    /// ⛔ **How to make this device SOUND, for a producer who has not added
    /// it to anything yet.**
    ///
    /// ▶ **A name and a sentence are not a sound.** The browser lists
    /// seventy-five devices by an evocative name and a line of plain English,
    /// and a producer deciding between `Wavelyne Modelled Synth` and `Wavelyne Section Player` cannot hear
    /// either without putting one on a track, drawing a note and pressing play.
    /// This is the note to play, how hard, and for how long.
    ///
    /// ⚠ **`None` means "this device cannot demonstrate itself"**, and that
    /// is a real answer rather than a gap: an effect has nothing to sound
    /// without a source, and a sampler is silent until somebody loads a file
    /// into it. `every_instrument_can_demonstrate_itself` holds the line
    /// between the two.
    pub audition: Option<Audition>,
}

/// ⛔⛔ **ONE NOTE THAT SHOWS WHAT A DEVICE SOUNDS LIKE.**
///
/// ▶ **The note and the length are per device, because a fixed pair flatters
/// nothing.** A middle C for a third of a second is the wrong demonstration for
/// almost everything: a kick has no pitch worth hearing at C4 and is over in a
/// tenth of a second; a sustaining, evolving patch has not finished opening its
/// filter by the time a short one-shot has stopped. ⚠ So a tonal instrument
/// gets **two to four seconds** and a register that suits it, and a percussive
/// one gets the pitch its voice is tuned around and just enough tail to hear it
/// ring out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Audition {
    /// The MIDI note to sound. ⚠ 60 is middle C.
    pub note: u8,
    /// How hard, 1–127. ⚠ Not 127: a velocity-sensitive instrument played at
    /// full force demonstrates its loudest layer and nothing else.
    pub velocity: u8,
    /// ⛔ **How long the key is held down**, in milliseconds. The note-off
    /// lands here.
    pub hold_ms: u32,
    /// ⛔ **How long to keep rendering AFTER the key is released**, in
    /// milliseconds — the release tail, the reverb, the ring.
    ///
    /// ⚠ **Separate from the hold, because they are different things.** A
    /// bell is struck and let go immediately and rings for three seconds; a pad
    /// is held for three seconds and stops almost at once. One number could not
    /// say both.
    pub tail_ms: u32,
}

impl Audition {
    /// The whole demonstration, hold plus tail, in milliseconds.
    #[must_use]
    pub const fn total_ms(self) -> u32 {
        self.hold_ms.saturating_add(self.tail_ms)
    }

    /// How many frames that is at `sample_rate`.
    #[must_use]
    pub fn frames(self, sample_rate: f64) -> usize {
        let seconds = f64::from(self.total_ms()) / 1_000.0;
        // ⚠ `max(1)`: a zero-length demonstration is a bug in the table, and
        // an empty buffer downstream would look like "the device is silent".
        ((seconds * sample_rate).round() as usize).max(1)
    }
}

impl DeviceSpec {
    /// The index of a control by its id.
    #[must_use]
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.params.iter().position(|param| param.id == id)
    }

    /// Every control's default, in panel order.
    ///
    /// ⚠ Allocates: this is a load-time call, not a `process` one.
    #[must_use]
    pub fn defaults(&self) -> Vec<f64> {
        self.params.iter().map(|param| param.default).collect()
    }

    /// ⛔ **`held` as the device reads it** — each control clamped to its range, and a short
    /// list (a device saved before it grew a control) completed with the defaults.
    ///
    /// ⚠ Allocates: this is a load-time call, not a `process` one.
    #[must_use]
    pub fn completed(&self, held: &[f64]) -> Vec<f64> {
        self.params
            .iter()
            .enumerate()
            .map(|(at, param)| {
                held.get(at)
                    .map_or(param.default, |value| param.clamp(*value))
            })
            .collect()
    }
}

/// ⛔ **What the device knows about the session it is inside.**
///
/// ▶ **This is the structural advantage, and its shape is the whole argument.**
/// `build-audio-midi-prompts.md` § 2.1a: a plugin is told where the playhead is
/// and never what is ahead of it. A Wavelyne device is handed [`Lookahead`], which
/// a worker filled — so `Wavelyne Section Compressor` can begin its move before the chorus and
/// `Wavelyne Smart Gate` can open on a note that has not been played.
///
/// ⚠ **Everything here was computed off the audio thread.** § 6: *"a
/// structural-advantage device that works in a test and stutters in a real
/// project has broken this and nothing else."*
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Context<'a> {
    /// Samples per second.
    pub sample_rate: f64,
    /// The session tempo at the start of this block.
    pub tempo_bpm: f64,
    /// Where the playhead is, in the project's ticks.
    pub playhead_ticks: u64,
    /// Ticks per quarter note, so a device can sync without a second constant.
    pub ppq: u32,
    /// Whether the transport is rolling.
    pub rolling: bool,
    /// ⛔ The project's seed. Every device that draws noise takes its stream
    /// from this and its own domain — never from a shared generator.
    pub seed: u64,
    /// ⛔ What is coming, computed by a worker.
    pub lookahead: Lookahead,
    /// ⛔⛔ **WHAT EVERY TRACK IS SOUNDING, INDEXED BY CHANNEL.**
    ///
    /// ▶ **A borrowed slice, and that is the design rather than a shortcut.**
    /// The alternative was a fixed array inside `Context`, which is copied per
    /// device per block — five hundred bytes times seventy-five devices, every
    /// block, to serve one device — and it would have imposed a maximum track
    /// count on the whole crate to pick the size.
    ///
    /// ⚠ **Read-only and lock-free by construction.** § 2's gate for `Wavelyne Range Avoid`
    /// asks for exactly that and says a lock-detector build must prove it;
    /// a `&[PitchSet]` has nothing to acquire, so the property is in the type.
    ///
    /// ⚠ **Empty is the normal case**, not an error: a session with no
    /// arrangement published yet, or a device rendered in a test, sees a slice
    /// of length zero and every lookup answers "nothing sounding".
    pub sounding: &'a [PitchSet],
    /// ⛔ **What every track sounds within the next BEAT**, indexed the same
    /// way. ⚠ A union across the window rather than a snapshot at its end — a
    /// note that starts and stops inside the beat still counts.
    pub sounding_soon: &'a [PitchSet],
    /// ⛔ **The same across the next TWO beats** — the far end of § 2's
    /// *"Lookahead (0-2 beats)"*.
    ///
    /// ⚠ **Three horizons rather than one parameterised query**, because a
    /// device is handed a `Context` it cannot ask questions of: the answer has
    /// to be computed by the worker, off the audio thread, before the device
    /// ever sees it. Three fixed windows is what a 0–2 beat stepped control
    /// needs and nothing more.
    pub sounding_ahead: &'a [PitchSet],
    /// ⛔ **How hard and how busy every track is**, indexed by channel. See
    /// [`TrackPulse`].
    pub pulse: &'a [TrackPulse],
    /// ⛔⛔ **THE LOOP, IN TICKS LIKE [`Self::playhead_ticks`]** — `None` when
    /// looping is off.
    ///
    /// ⚠ **Ticks, not subticks.** `LoopRegion` is in ticks and the block span
    /// is in subticks; 65 536 of one to the other, and `graph.rs` has already
    /// shipped that mistake once in this very struct.
    pub loop_span: Option<(u64, u64)>,
    /// The meter at the playhead: beats in a bar over what gets the beat.
    ///
    /// ⚠ Sampled per block from the project's `TimeSignatureMap`, so a session
    /// that changes meter mid-song hands a plugin the meter it is actually in.
    pub time_sig: (u16, u16),
    /// ⛔ Whether the transport is **writing**, not merely rolling — the same
    /// distinction `RenderPlan::writing` draws.
    pub recording: bool,
    /// ⛔⛔ **THE PLAYHEAD IN SECONDS, FROM THE TEMPO MAP.**
    ///
    /// ⚠ **Never `beats * 60 / tempo`.** That is a second seconds clock, and it
    /// disagrees with the one the producer reads the moment the tempo map has
    /// more than one point or a ramp between them — while CLAP is told
    /// `HAS_SECONDS_TIMELINE` and believes it.
    pub position_seconds: f64,
    /// ⛔⛔ **THE LOOP IN SECONDS, ALSO FROM THE TEMPO MAP.**
    ///
    /// ⚠ **Carried rather than derived from [`Self::loop_span`] and the tempo.**
    /// `beats * 60 / tempo` is right only while the tempo is constant, and CLAP
    /// declares `HAS_SECONDS_TIMELINE` over these fields — so with a two-point
    /// map the loop in seconds disagreed with the position in seconds sitting
    /// beside it in the same event. Same unit, same source, no second clock.
    pub loop_seconds: Option<(f64, f64)>,
}

impl Default for Context<'_> {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            tempo_bpm: 120.0,
            playhead_ticks: 0,
            ppq: 960,
            rolling: false,
            seed: 0,
            lookahead: Lookahead::default(),
            sounding: &[],
            sounding_soon: &[],
            sounding_ahead: &[],
            pulse: &[],
            loop_span: None,
            time_sig: (4, 4),
            recording: false,
            position_seconds: 0.0,
            loop_seconds: None,
        }
    }
}

impl<'a> Context<'a> {
    /// ⛔ **What `channel` is sounding**, or nothing if this index does not
    /// have it.
    ///
    /// ⚠ A channel the index has never heard of answers an empty set rather
    /// than another channel's notes — a track added since the last rebuild
    /// must not read as a track that already existed.
    #[must_use]
    pub fn sounding_on(&self, channel: usize) -> PitchSet {
        self.sounding.get(channel).copied().unwrap_or_default()
    }

    /// ⛔ **How hard and how busy `channel` is**, or nothing.
    #[must_use]
    pub fn pulse_on(&self, channel: usize) -> TrackPulse {
        self.pulse.get(channel).copied().unwrap_or_default()
    }

    /// ⛔ **What `channel` sounds within the next `beats`**, `0 ..= 2`.
    ///
    /// ⚠ **Cumulative**: one beat includes now, and two beats includes one.
    /// A device looking ahead must still dodge what is playing already.
    #[must_use]
    pub fn sounding_within(&self, channel: usize, beats: u32) -> PitchSet {
        let now = self.sounding_on(channel);
        match beats {
            0 => now,
            1 => now.union(self.sounding_soon.get(channel).copied().unwrap_or_default()),
            _ => now.union(
                self.sounding_ahead
                    .get(channel)
                    .copied()
                    .unwrap_or_default(),
            ),
        }
    }
}

/// ⛔⛔ **WHICH OF THE 128 PITCHES ONE TRACK IS SOUNDING RIGHT NOW.**
///
/// ▶ **A cross-track question, answered without a lock.** § 2 asks `Wavelyne Range Avoid` to
/// keep a part clear of another track's register, and *"the cross-track query
/// is read-only and lock-free, asserted by a lock-detector build that fails on
/// any mutex acquisition"*. Two words of bits, `Copy`, read off a slice the
/// worker published: there is no lock here to acquire, and no allocation, and
/// the type makes that structural rather than a promise.
///
/// ⚠ **A set, not a list.** A device asks "is this pitch taken" once per note
/// and the answer is one shift and one mask; a list would be a search per note
/// on the audio thread, with a branch per entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PitchSet {
    /// Notes 0..64.
    low: u64,
    /// Notes 64..128.
    high: u64,
}

impl PitchSet {
    /// An empty set.
    #[must_use]
    pub const fn new() -> Self {
        Self { low: 0, high: 0 }
    }

    /// ⛔ **Put `note` in.** ⚠ Notes above 127 are dropped rather than wrapped:
    /// MIDI has 128 pitches and a 128 that folded to 0 would silently occupy
    /// the bottom of the keyboard.
    pub const fn insert(&mut self, note: u8) {
        if note < 64 {
            self.low |= 1 << note;
        } else if note < 128 {
            self.high |= 1 << (note - 64);
        }
    }

    /// Whether `note` is in it.
    #[must_use]
    pub const fn contains(self, note: u8) -> bool {
        if note < 64 {
            self.low & (1 << note) != 0
        } else if note < 128 {
            self.high & (1 << (note - 64)) != 0
        } else {
            false
        }
    }

    /// Whether nothing is sounding.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.low == 0 && self.high == 0
    }

    /// Everything in either.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            low: self.low | other.low,
            high: self.high | other.high,
        }
    }

    /// How many pitches are sounding.
    #[must_use]
    pub const fn len(self) -> u32 {
        self.low.count_ones() + self.high.count_ones()
    }

    /// ⛔ **Whether anything within `margin` semitones of `note` is sounding.**
    ///
    /// ⚠ **Both directions, and inclusive.** § 2's `Band Margin` is a band
    /// around an occupied pitch, not a floor under it — a note a semitone below
    /// a sounding one collides exactly as hard as one a semitone above.
    #[must_use]
    pub fn crowds(self, note: u8, margin: u8) -> bool {
        let low = note.saturating_sub(margin);
        let high = note.saturating_add(margin).min(127);
        (low..=high).any(|pitch| self.contains(pitch))
    }
}

/// ⛔⛔ **WHAT A TRACK IS DOING, BEYOND WHICH PITCHES ARE SOUNDING.**
///
/// ▶ § 2 asks `Wavelyne MIDI Modulator` to be *"an effect performed by a MIDI clip, not an LFO"* —
/// driven by *"velocity, pitch … and note density"* read from a nominated part.
/// [`PitchSet`] answers the pitch; this answers the other two.
///
/// ⚠ **Both are measured over the last beat**, not over the block. A density
/// counted per block would be a different number at every buffer size, and a
/// velocity read only at the instant of a note-on would be zero on every block
/// that did not happen to contain one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackPulse {
    /// ⛔ The hardest note struck in the last beat, `0.0 ..= 1.0`.
    ///
    /// ⚠ Normalised like [`NoteMessage::On`]'s velocity, and for the same
    /// reason: one conversion at the seam rather than one per device.
    pub velocity: f32,
    /// ⛔ How many notes started in the last beat.
    pub density: u16,
}

/// ⛔ **The arrangement, ahead of the playhead.**
///
/// ⚠ **A look-ahead device is not one with a longer buffer.** § 2.1a: reading
/// two bars of *audio* is latency; reading the arrangement's *structure* two
/// bars out is the advantage, and the gate in § 4 distinguishes them by changing
/// the structure without changing a sample of audio.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lookahead {
    /// Ticks until the next section marker, or `None` if none is in range.
    pub next_section_ticks: Option<u64>,
    /// Ticks until the next note-on anywhere on this track.
    pub next_note_ticks: Option<u64>,
    /// Ticks until the next clip starts on this track.
    pub next_clip_ticks: Option<u64>,
    /// ⛔ How loud this track's next section is, relative to now, in decibels —
    /// what lets a compressor move *before* the chorus rather than into it.
    pub next_section_level_db: Option<f64>,
}

/// ⛔ **What a note device or an instrument is told**, and when.
///
/// ⚠ **A frame offset, not a tick.** By the time a block reaches a device the
/// question "when in this block" has exactly one right answer and it is in
/// samples. Handing a device the project's ticks would make every instrument
/// re-derive the same conversion, and the eighth one would get it wrong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedNote {
    /// How many frames into this block it happens.
    pub frame: u32,
    /// What happens.
    pub message: NoteMessage,
}

/// ⛔ **How many notes one block can carry.**
///
/// ⚠ **Bounded, and the bound is reported rather than hidden.** A note device
/// that ran out of room and dropped notes silently would lose a chord in a
/// take, and the producer would find it a week later. Every device that can
/// generate more notes than it was given — an arpeggiator, an echo, a strummer
/// — checks what [`NoteStream::emit`] answers.
///
/// ⚠ 256 events is four bars of 64th notes on a chord. It is a *block's* worth,
/// not a bar's.
pub const MAX_BLOCK_NOTES: usize = 256;

/// ⛔⛔ **WHAT THE GRAPH READ AHEAD FOR A NOTE CHAIN'S FIRST DEVICE** — TASK-446, Wavelyne
/// Groove's clip notes moved early with no latency.
///
/// ▶ A plugin is told where the playhead is and never what is ahead of it, so a groove plugin
/// delays everything by a lookahead to move a note early. Wavelyne's arrangement is already
/// read ahead by the worker: a device that asks ([`StockDevice::reads_ahead_frames`]) and is
/// first in its track's note chain is handed the arrangement's notes up to that far past the
/// block, **at their own frames** (past [`NoteStream::frames`]), and it holds each until it is
/// due. ⚠ Only the first device: anything after it sees what the one before emitted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadAhead {
    /// ⛔ How many of the input notes, from the first, are the arrangement's — the rest arrived
    /// now (a keyboard, a routed part) and are not read ahead. ⚠ Zero for a stream the graph
    /// said nothing about: a test, or a device later in the chain.
    pub scheduled: usize,
    /// How far past this block the arrangement's notes were read, in frames; 0 when not.
    pub frames: u32,
}

/// ⛔ **A note device's whole world: what came in, and what it wants heard.**
///
/// ▶ **Why this exists at all.** Before it, `StockDevice::process` could only
/// write audio — so a note device had nowhere to put a note, and
/// `wavelyne_app::mixer` dropped every `Domain::Note` device out of the chain when
/// it built a strip. Sixteen devices on the roster had no seam to run in; the
/// mechanism was missing rather than the devices being unwritten, which is the
/// shape this project has now found five times.
///
/// ⚠ **Two buffers, not one in place.** A note device may emit more notes than
/// it was given (an arpeggiator, an echo), fewer (a thinner), or the same ones
/// moved. Rewriting in place would need the device to manage its own gaps; a
/// separate output buffer costs one pre-allocated array per chain and makes
/// "pass it through" a one-liner.
///
/// ⛔ **Neither buffer is allocated here.** Both come from the plan, sized once.
#[derive(Debug)]
pub struct NoteStream<'a> {
    /// What arrived, sorted by frame.
    input: &'a [TimedNote],
    /// Where what should be heard goes.
    output: &'a mut [TimedNote],
    /// How much of `output` is filled.
    written: usize,
    /// Whether anything had to be dropped.
    overflowed: bool,
    /// How many frames this block covers, so a device can place a note in it.
    pub frames: usize,
    /// Where the transport is and what the session is doing.
    pub context: Context<'a>,
    /// ⛔ What the graph read ahead for this device — see [`ReadAhead`]. Nothing by default.
    pub ahead: ReadAhead,
}

impl<'a> NoteStream<'a> {
    /// A stream over an input and an output buffer.
    pub fn new(
        input: &'a [TimedNote],
        output: &'a mut [TimedNote],
        frames: usize,
        context: Context<'a>,
    ) -> Self {
        Self {
            input,
            output,
            written: 0,
            overflowed: false,
            frames,
            context,
            ahead: ReadAhead::default(),
        }
    }

    /// What arrived. ⚠ Sorted by frame, and a device may rely on that.
    ///
    /// ⚠ **Borrowed for the input's own lifetime, not the stream's.** The
    /// slice was never the stream's to lend — it is the plan's buffer — so a
    /// device may hold it across [`Self::emit`] rather than copying it out or
    /// re-borrowing it per access. `Wavelyne Strummer` used to `to_owned` it: a `Vec` on
    /// the audio thread on every block that carried a note.
    #[must_use]
    pub fn input(&self) -> &'a [TimedNote] {
        self.input
    }

    /// ⛔ **Put a note out.** Answers `false` if there was no room.
    ///
    /// ⚠ **The answer is not decoration.** A device that ignores it drops notes
    /// silently, which is the one failure a producer cannot diagnose. Every
    /// device that can generate more than it was given reports overflow through
    /// [`Self::overflowed`].
    pub fn emit(&mut self, note: TimedNote) -> bool {
        if self.written >= self.output.len() {
            self.overflowed = true;
            return false;
        }
        self.output[self.written] = note;
        self.written += 1;
        true
    }

    /// ⛔ **Hand the input straight through**, which is what a bypassed note
    /// device does and what the trait's default implementation is.
    pub fn pass_through(&mut self) {
        for index in 0..self.input.len() {
            if !self.emit(self.input[index]) {
                break;
            }
        }
    }

    /// What has been put out so far.
    #[must_use]
    pub fn written(&self) -> &[TimedNote] {
        &self.output[..self.written]
    }

    /// ⛔ Whether anything was dropped for want of room.
    #[must_use]
    pub const fn overflowed(&self) -> bool {
        self.overflowed
    }

    /// How many notes have been put out.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.written
    }

    /// Whether nothing has been put out.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.written == 0
    }

    /// ⛔ **Sort what was written by frame.**
    ///
    /// ⚠ A device that emits out of order — an echo scheduling repeats, an
    /// arpeggiator filling a lane — must call this, because everything
    /// downstream reads the list in order and an instrument handed a note-off
    /// before its note-on plays a stuck note.
    pub fn sort(&mut self) {
        self.output[..self.written].sort_by_key(|note| note.frame);
    }
}

/// What a note event is.
///
/// ⚠ **Deliberately not `wavelyne_audio::notes::Message`.** This crate does not
/// depend on the audio engine — the DSP is host-agnostic on purpose, which is
/// what lets the synth core be shared with two other products — so the two
/// types are converted at the seam and `tests/note_messages_agree.rs` asserts
/// they walk in step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteMessage {
    /// A note begins. ⚠ Velocity is `0.0 ..= 1.0`, not 0–127: every synthesis
    /// engine in the crate works in normalised units and converting once at the
    /// seam is one conversion rather than one per instrument.
    On {
        /// MIDI note number.
        note: u8,
        /// How hard, `0.0 ..= 1.0`.
        velocity: f32,
        /// ⛔ **Its own pan and fine pitch** — TASK-398C, the Pattern Rack's
        /// graph. [`Place::CENTRE`] for everything a keyboard plays.
        place: Place,
    },
    /// A note ends.
    Off {
        /// MIDI note number.
        note: u8,
        /// ⛔ **How fast it was let go, `0.0 ..= 1.0`** — TASK-437T's release velocity, the
        /// last hop into the devices. ⚠ [`Self::DEFAULT_RELEASE`] (MIDI's 64) when nobody said:
        /// every seam into this type turns MIDI's 0 — what a keyboard that senses no release
        /// sends, and what the arrangement sends for a note left at 64 — into it, so an
        /// instrument has one neutral, and at it rings exactly as it always did
        /// ([`release_stretch`]).
        velocity: f32,
    },
    /// ⛔ **Everything stops.** The playhead moved, so a note that was sounding
    /// has no *off* coming — the stuck note every DAW has shipped at least once.
    AllOff,
    /// ⛔ **The pedal is changed: every note already let go is damped now**, and
    /// a key still down is not (`synth::piano::PianoParams::repedal`, Freally
    /// MIDI Master's review of 2026-10-12).
    ///
    /// ▶ A piano that rings a released note out keeps it sounding until the
    /// next strike changes the pedal. Three more things change it: the sustain
    /// pedal lifted at the MIDI door, and the last quarter-second of an offline
    /// render and of an export, so neither ends on a ringing piano cut off. ⚠
    /// Only such a piano hears it — to every other instrument it is nothing,
    /// and a note effect passes it on as it found it.
    ChangePedal,
    /// ⛔⛔ **PER-NOTE PRESSURE** — MPE's Z axis, and the first of the three
    /// that made `Wavelyne MPE Shaper` unbuildable.
    ///
    /// ▶ **Per NOTE, not per channel, and that is the whole design.** MPE
    /// expresses "this note, harder" by giving every note its own MIDI channel
    /// and sending channel pressure on it — a transport detail that exists
    /// because MIDI 1.0 has nowhere else to put it. Inside Wavelyne a note is
    /// already an identity, so the pressure rides with it and the fifteen
    /// member channels are a thing `Wavelyne MPE Shaper` allocates at the boundary. ⚠ A
    /// device that had to reverse-engineer which note a channel meant would be
    /// doing the hard part of MPE over again in every instrument.
    ///
    /// ⚠ `0.0 ..= 1.0`, like velocity, and for the same reason: one conversion
    /// at the seam rather than one per instrument.
    Pressure {
        /// Which sounding note it belongs to.
        note: u8,
        /// How hard, `0.0 ..= 1.0`.
        amount: f32,
    },
    /// ⛔ **PER-NOTE TIMBRE** — MPE's Y axis, the "slide".
    ///
    /// ⚠ Bipolar, `-1.0 ..= 1.0`, with zero at the resting position. MIDI
    /// sends it as CC 74 with 64 at rest, which is off-centre by half a step;
    /// converting once here means no instrument has to know that.
    Timbre {
        /// Which sounding note it belongs to.
        note: u8,
        /// Where the finger is, `-1.0 ..= 1.0`.
        amount: f32,
    },
    /// ⛔ **PER-NOTE PITCH BEND**, in semitones.
    ///
    /// ⚠ **Semitones, not a 14-bit word.** A bend is only meaningful against a
    /// range, and the range is a *setting* — 48 semitones on one controller and
    /// 2 on another. Carrying the raw word would make every instrument read
    /// that setting and half of them would read it from the wrong place.
    ///
    /// ⚠ Not a note's own fine pitch, which is set at its strike and never
    /// moves: that is [`Place::fine`], on the note's [`Self::On`].
    Bend {
        /// Which sounding note it belongs to.
        note: u8,
        /// How far, in semitones, positive for sharp.
        semitones: f32,
    },
    /// ⛔⛔ **THE WHOLE TRACK'S EXPRESSION** — the pitch wheel, the mod wheel
    /// and channel pressure of an ordinary keyboard (TASK-381). See
    /// [`Expression`].
    Channel(Expression),
}

/// ⛔⛔ **WHAT A KEYBOARD'S WHEELS AND AFTERTOUCH SAY ABOUT EVERY NOTE AT ONCE**
/// — TASK-381, and until it a known gap: hardware MIDI's bend, CC 1 and
/// channel pressure reached no device.
///
/// ▶ **Channel-wide, not fanned out per note — and the instruments and the
/// plugins are why.** The other way — the door sending a
/// per-note [`NoteMessage::Bend`] to every held note, and again after every
/// note struck while the wheel is moved — was weighed and refused:
///
/// - ⛔ **A note the door never saw would not be bent.** An arpeggiator or a
///   chord builder in the note chain sounds pitches the keyboard did not
///   play, and an arpeggio step struck while the wheel is held would start in
///   tune under a bent chord.
/// - ⛔ **Every engine Wavelyne plays already keeps it per channel.** The
///   shared synth's `SynthEngine::set_pitch_bend` and `set_mod_wheel` are
///   channel-wide and build a note struck while bent *bent*; a fan-out would
///   be gathered back into one number by every instrument.
/// - ⛔ **A plugin hears MIDI's own pitch-bend and CC 1**, which every plugin
///   reads; a per-note bend reaches only the few that read note expression.
/// - ⚠ And it is one event per wheel move rather than one per held note,
///   in a queue sized for a hand rather than for ten.
///
/// ⚠ **Not a note event, like the MPE three** — see
/// [`NoteMessage::is_expression`] for what treating one as a note does.
/// Every `match` lists [`NoteMessage::Channel`] by name and says in a line
/// what it does with it: a note device passes it on as it found it, and an
/// instrument holds it until the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Expression {
    /// ⛔ **The pitch wheel, in semitones** — already scaled by the bend range
    /// at the MIDI door, once, which is [`NoteMessage::Bend`]'s rule too.
    Bend {
        /// How far, in semitones, positive for sharp.
        semitones: f32,
        /// ⚠ **Where the wheel is, `-1.0 ..= 1.0`** — for a hosted plugin
        /// alone, which bends by its OWN range, set on its own panel, as every
        /// plugin does with MIDI's pitch-bend. An instrument reads
        /// `semitones`, never this.
        position: f32,
    },
    /// ⛔ **The mod wheel, CC 1**, `0.0 ..= 1.0`.
    Modulation {
        /// How far up, `0.0 ..= 1.0`.
        amount: f32,
    },
    /// ⛔ **Channel pressure** — aftertouch over the whole keyboard,
    /// `0.0 ..= 1.0`. ⚠ Not [`NoteMessage::Pressure`], which is one note's.
    Pressure {
        /// How hard, `0.0 ..= 1.0`.
        amount: f32,
    },
    /// ⛔⛔ **A CONTROLLER, AS MIDI'S OWN SEVEN BITS** — TASK-449, Wavelyne Glide's
    /// bend-range handshake (RPN 0,0: controllers 101, 100, 6 and 38).
    ///
    /// ▶ A hosted plugin bends by its own range, so a device that bends by a set range tells
    /// it the range the way MIDI does. ⚠ Raw seven-bit values, because an RPN's data is a
    /// number of semitones, not a position. Wavelyne's own instruments take a bend in
    /// semitones and need no range: to them this is nothing.
    Controller {
        /// Which controller, `0 ..= 127`.
        controller: u8,
        /// Its value, `0 ..= 127`.
        value: u8,
    },
}

impl NoteMessage {
    /// ⛔ **Which note this is about**, or `None` for [`Self::AllOff`],
    /// [`Self::ChangePedal`] and [`Self::Channel`].
    ///
    /// ⚠ Every device that keys state by pitch needs this, and writing the
    /// match out per device is how one of them ends up forgetting a variant the
    /// day a new one is added.
    #[must_use]
    pub const fn note(self) -> Option<u8> {
        match self {
            Self::On { note, .. }
            | Self::Off { note, .. }
            | Self::Pressure { note, .. }
            | Self::Timbre { note, .. }
            | Self::Bend { note, .. } => Some(note),
            Self::AllOff | Self::ChangePedal | Self::Channel(_) => None,
        }
    }

    /// ⛔⛔ **Whether this is one of the three MPE expression messages — and
    /// MPE EXPRESSION IS NOT A NOTE EVENT.**
    ///
    /// ▶ Pressure, timbre and bend arrive between a note-on and its off,
    /// hundreds of times a second. An arpeggiator that treated one as a new
    /// note would fire two hundred notes a second; a voice pool that treated
    /// one as a note-off would cut every note the moment a finger moved.
    ///
    /// ⛔ **This is the one copy of that note**, and every `match` on a
    /// `NoteMessage` in `devices` points here. ⚠ Those matches list
    /// `Pressure`, `Timbre` and `Bend` by name rather than folding them into
    /// `_`, so a variant added to this enum stops every one of them compiling
    /// instead of being quietly swallowed by whatever `_` did. Each says in one
    /// line what it does with expression — ignores it, or passes it through.
    #[must_use]
    pub const fn is_expression(self) -> bool {
        matches!(
            self,
            Self::Pressure { .. } | Self::Timbre { .. } | Self::Bend { .. }
        )
    }

    /// ⛔ **A key struck centred and in tune** — what a keyboard plays, and
    /// every note but a step that says otherwise ([`Self::on_with`]).
    #[must_use]
    pub const fn on(note: u8, velocity: f32) -> Self {
        Self::On {
            note,
            velocity,
            place: Place::CENTRE,
        }
    }

    /// ⛔ **A note struck with its own pan and fine pitch as a project keeps
    /// them** — percent and cents (TASK-398C). See [`Place::from_note`].
    #[must_use]
    pub fn on_with(note: u8, velocity: f32, pan: i8, fine: i8) -> Self {
        Self::On {
            note,
            velocity,
            place: Place::from_note(pan, fine),
        }
    }

    /// ⛔ **The release velocity nobody said** — MIDI's own 64 of 127, the value its spec asks
    /// of a keyboard that senses no release (TASK-437T). ⚠ The one neutral: at it every
    /// instrument lets go exactly as it did before a note-off carried a velocity.
    pub const DEFAULT_RELEASE: f32 = 64.0 / 127.0;

    /// ⛔ **A key let go at no particular speed** — what every note-off a keyboard or a step
    /// plays is, unless it says otherwise ([`Self::off_with`]).
    #[must_use]
    pub const fn off(note: u8) -> Self {
        Self::Off {
            note,
            velocity: Self::DEFAULT_RELEASE,
        }
    }

    /// ⛔ **A key let go as fast as `velocity` says**, `0.0 ..= 1.0` (TASK-437T).
    #[must_use]
    pub const fn off_with(note: u8, velocity: f32) -> Self {
        Self::Off { note, velocity }
    }
}

/// ⛔⛔ **HOW MUCH LONGER A RELEASE RINGS FOR A KEY LET GO AT `velocity`** — TASK-437T, what the
/// factory instruments with a release stage do with a note-off's velocity.
///
/// ▶ A key let go slowly rings on; one snapped up stops short — as a sampler's release
/// velocity does everywhere: twice the set release at the slowest lift, half at the fastest,
/// even in octaves between. ⛔ **Exactly 1.0 at [`NoteMessage::DEFAULT_RELEASE`]**, and for
/// anything not a number, so a note nobody gave a release renders bit for bit as it did
/// before (`a_default_release_renders_bit_for_bit_as_before`).
#[must_use]
pub fn release_stretch(velocity: f32) -> f32 {
    if !velocity.is_finite() || velocity == NoteMessage::DEFAULT_RELEASE {
        return 1.0;
    }
    (2.0 * (NoteMessage::DEFAULT_RELEASE - velocity.clamp(0.0, 1.0))).exp2()
}

/// ⛔⛔ **WHICH OF A NOTE'S OWN EXPRESSIONS AN INSTRUMENT TAKES PER NOTE** — TASK-437T, the
/// piano roll's per-note Mod X and Mod Y.
///
/// ▶ The roll's **Mod X** reaches an instrument that takes it as the note's own
/// [`NoteMessage::Timbre`], and **Mod Y** as its own [`NoteMessage::Pressure`], each just
/// after its strike, so a chord's notes each keep theirs. ⛔ **Never both ways on one
/// instrument**: an axis an instrument does not take goes out as it always did, channel-wide —
/// the mod wheel and channel pressure at each strike — which is what every other stock
/// instrument and every hosted plugin reads. Asked by the arrangement's scheduler from the
/// roster ([`crate::registry::note_axes`]), pinned to each device's own
/// [`StockDevice::note_axes`] by `note_axes_agree_with_every_device`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoteAxes {
    /// Mod X, as the note's own timbre.
    pub timbre: bool,
    /// Mod Y, as the note's own pressure.
    pub pressure: bool,
}

impl NoteAxes {
    /// ⛔ Neither: both lanes go out channel-wide.
    pub const NONE: Self = Self {
        timbre: false,
        pressure: false,
    };
}

/// ⛔⛔ **A NOTE'S OWN PAN AND FINE PITCH, STRUCK WITH IT** — TASK-398C, the
/// Pattern Rack's graph (owner, 2026-11-02: each step's pan and pitch *heard*,
/// *"Wavelyne's stock instruments play them"*).
///
/// ▶ **On the note-on, never a message of its own.** A strike carries where
/// it sits, so an instrument places it as it starts it and keeps nothing for
/// later, and a note device that moves a note — to another pitch, a chord, an
/// echo — moves its place with it. ⚠ It was two messages sent AHEAD of the
/// strike once, and every sampling instrument kept a table of them per pitch
/// that it had to remember to forget (the altitude review of M4, item 1).
///
/// ⚠ Set at the strike and never moved, unlike MPE's [`NoteMessage::Bend`]:
/// a note is struck where its step says and stays there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// ⛔ **Where it sits, `-1.0 ..= 1.0`**, hard left to hard right, zero
    /// the middle — INSIDE the field its instrument already sets (a drum pad's
    /// own pan, the track's strip), never a second fader.
    pub pan: f32,
    /// ⛔ **How far off its pitch it is tuned, in semitones**, positive for
    /// sharp — the step's cents ÷ 100.
    pub fine: f32,
}

impl Place {
    /// ⛔ Centred and in tune: every note no step placed.
    pub const CENTRE: Self = Self {
        pan: 0.0,
        fine: 0.0,
    };

    /// ⛔⛔ **A note's pan and fine pitch as a project keeps them** — percent
    /// (−100 to 100) and cents (−100 to 100), `wavelyne_project`'s
    /// `Note::pan` and `Note::fine` — **the one conversion**, for the
    /// arrangement's seam (`wavelyne_audio::graph`) and a rendered sequence's
    /// ([`crate::audition::render_sequence`]) alike. ⚠ Past hard left is hard
    /// left.
    #[must_use]
    pub fn from_note(pan: i8, fine: i8) -> Self {
        Self {
            pan: (f32::from(pan) / 100.0).clamp(-1.0, 1.0),
            fine: f32::from(fine) / 100.0,
        }
    }
}

/// ⛔ **How many channels a device processes.**
///
/// ▶ **Two, and it was one until Phase 7's stereo pass.** The render graph gave
/// every node a single buffer, so every device was mono, every stereo audio
/// clip was summed by the worker before it reached the graph, and there was no
/// per-channel pan in the product at all — the pan law was applied once, at the
/// master. `Wavelyne Utility`, `Wavelyne Reverb`, `Wavelyne Plate`, `Wavelyne Spring`, `Wavelyne Chorus` and `Wavelyne Room` could not
/// be written, and `Wavelyne Modelled Synth` had to sum its own stereo pair.
///
/// ⚠ **A constant rather than a two spread through the arithmetic**, so
/// surround — which is a later phase — widens in one place instead of in
/// eighty.
pub const CHANNELS: usize = 2;

/// ⛔ **A block of audio, as a device sees it.**
///
/// ⚠ **Planar, not interleaved.** `lanes[0]` is left and `lanes[1]` is right,
/// each a contiguous run of frames. Every filter, delay line and envelope in
/// this crate walks one channel at a time; interleaving would make each of them
/// step by two and would put the two channels' cache lines on top of each
/// other for no gain.
#[derive(Debug)]
pub struct Block<'a> {
    /// The samples, in place, one slice per channel.
    pub lanes: [&'a mut [f64]; CHANNELS],
    /// ⛔ **The notes that happen during this block**, in time order.
    ///
    /// ⚠ Empty for an audio effect, which is most of them. An instrument reads
    /// it and writes over [`Self::lanes`].
    pub notes: &'a [TimedNote],
    /// What the device knows about the session.
    pub context: Context<'a>,
}

impl Block<'_> {
    /// How many frames.
    ///
    /// ⚠ From the first lane: every lane in a block is the same length, and the
    /// one place that could break it — [`Self::split`] — is the only
    /// constructor.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.lanes[0].len()
    }

    /// ⛔ **A block over one flat planar buffer**, with no notes.
    ///
    /// `samples` is `CHANNELS · frames` long: the left channel then the right.
    /// ⚠ A buffer that does not divide evenly is treated as the frames it does
    /// hold rather than refused — a short final block is ordinary, and a panic
    /// on the audio thread is not.
    #[must_use]
    pub fn split<'a>(samples: &'a mut [f64], context: Context<'a>) -> Block<'a> {
        let frames = samples.len() / CHANNELS;
        let (left, rest) = samples.split_at_mut(frames);
        let (right, _) = rest.split_at_mut(frames);
        Block {
            lanes: [left, right],
            notes: &[],
            context,
        }
    }

    /// The same, with notes — what an instrument gets.
    #[must_use]
    pub fn split_with_notes<'a>(
        samples: &'a mut [f64],
        notes: &'a [TimedNote],
        context: Context<'a>,
    ) -> Block<'a> {
        let mut block = Self::split(samples, context);
        block.notes = notes;
        block
    }
}

/// ⛔ How many live readings a device may hand its face ([`StockDevice::readings`]).
pub const READINGS: usize = 8;

/// ⛔ **An instance's identity as one 64-bit seed** — the two halves of the sixteen bytes
/// [`StockDevice::set_identity`] hands over, folded. The same bytes are the same seed on every
/// machine.
#[must_use]
pub fn identity_seed(identity: [u8; 16]) -> u64 {
    let mut low = [0_u8; 8];
    let mut high = [0_u8; 8];
    low.copy_from_slice(&identity[..8]);
    high.copy_from_slice(&identity[8..]);
    u64::from_le_bytes(low) ^ u64::from_le_bytes(high).rotate_left(29)
}

/// ⛔⛔ **Why a control does nothing as its device stands** — what [`StockDevice::idle`]
/// answers, and what a panel draws the control disabled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Idle {
    /// The locale key's leaf: the panel says `controlIdle.<this>`.
    pub key: &'static str,
    /// The sentence in English — the fallback, as a control's `name` is its label's.
    pub english: &'static str,
}

/// ⛔ **The interface all 75 are written to.**
#[allow(clippy::module_name_repetitions)]
pub trait StockDevice: Send {
    /// What it is.
    fn spec(&self) -> &'static DeviceSpec;

    /// ⛔ **Sized here, allocated here, and nowhere else.** Called off the audio
    /// thread when the rate or the block size changes.
    fn prepare(&mut self, sample_rate: f64, max_block: usize);

    /// Move one control. ⚠ `index` is into [`DeviceSpec::params`]; an index the
    /// device does not have is ignored rather than panicking, because it
    /// arrives from a `.wavelyne` file written by an older version.
    fn set_param(&mut self, index: usize, value: f64);

    /// Read one control back. ⚠ The value the DSP is actually using — gate 8.
    fn param(&self, index: usize) -> f64;

    /// ⛔ **May control `index` move on the audio thread?** — a clamp and a store, as an
    /// effect's `set_param` is (`wavelyne-audio`'s `every_control_the_swap_may_move_allocates_nothing`
    /// holds every one that answers yes to zero allocations).
    ///
    /// ⚠ **A control that answers no may allocate or free in `set_param`** — a quality switch
    /// that builds the memory only its choice needs (TASK-679D's RAM rule: Wavelyne Limiter's
    /// Crossover Phase builds its linear-phase bank only when Linear is chosen). The graph never
    /// moves it on a running device: a change builds the device fresh, off the audio thread,
    /// exactly as an instrument whose controls changed is built. The default: every control
    /// moves live.
    fn param_is_realtime(&self, _index: usize) -> bool {
        true
    }

    /// ⛔⛔ **Put every smoothed control where its control IS, now.**
    ///
    /// ▶ **CRD16.** `prepare` jumps a device's smoothers to the controls as
    /// they stand — and a device is built, prepared at its DEFAULTS, and only
    /// then handed the saved values through [`Self::set_param`], which (rightly,
    /// for a knob being dragged) glides. So every rebuild glided from the
    /// default to the saved setting: an `Wavelyne Compressor` saved at +12 dB of makeup came
    /// back twelve decibels low and climbed for the first few blocks, every
    /// time the graph was rebuilt — which is every edit.
    ///
    /// ⚠ **Called off the audio thread, by [`crate::registry::build_with`],
    /// after the saved values are applied**, and never from `process`: a
    /// running device's knob moves still glide. The default does nothing, for a
    /// device with nothing smoothed.
    fn settle(&mut self) {}

    /// ⛔ **What the graph has to delay everything else by**, exactly.
    ///
    /// § 4 gate 2 measures this against an impulse. *"A device that reports the
    /// wrong latency is worse than one with more of it."*
    fn latency_samples(&self) -> u32;

    /// Empty every buffer. For a transport stop or a preset recall.
    fn reset(&mut self);

    /// ⛔ **One block. The audio thread. No allocation, no lock, no `String`.**
    fn process(&mut self, block: &mut Block<'_>);

    /// ⛔⛔ **WHETHER IT MAY SOUND AGAIN WITH NOTHING COMING IN** — TASK-679D.
    ///
    /// ▶ With the transport stopped, the live stream rests a device that has been handed
    /// silence and no notes, and has answered silence, for a minute (`wavelyne-audio`'s
    /// `rack::REST_AFTER_SECONDS`): it is not run again until sound, a note, a moved control or
    /// the transport wakes it. That is right for anything whose sound is an answer to what
    /// comes in, and for a generator that never falls silent (it is never rested: it is
    /// heard). ⛔ **It is wrong for one that falls silent and then sounds again by itself** —
    /// a storm between two thunderclaps — so such a device answers `true` and is always run.
    /// ⚠ The default: `false`.
    fn sounds_alone(&self) -> bool {
        false
    }

    /// ⛔⛔ **WHETHER IT HAS A SIDE-CHAIN INPUT** — TASK-416, the ducker keyed by
    /// another track.
    ///
    /// ▶ A hosted plugin had one since TASK-361H (`wavelyne_audio`'s
    /// `ForeignDevice::takes_key`) and no stock device did, so a track's key
    /// (`InputRouting::key_from`) reached a VST 3 and never one of Wavelyne's
    /// own. ⚠ **`false` unless the device says so**, and the graph routes no key
    /// and holds nothing back for a device that says no. ⛔ Mirrored without a
    /// build by [`crate::registry::takes_key`], and the two are pinned together
    /// by a gate over the whole roster.
    fn takes_key(&self) -> bool {
        false
    }

    /// ⛔⛔ **ONE BLOCK, WITH ANOTHER TRACK'S AUDIO ON ITS SIDE CHAIN** —
    /// TASK-416. The audio thread: no allocation, no lock.
    ///
    /// ⚠ `key` is one lane per channel, each as long as the block's, and
    /// **already levelled** against it by the graph (`Mixer::to_graph`): what
    /// the key track played at the moment the block was played, whatever
    /// latency sits on either path. ⚠ The default ignores the key — the truth
    /// about a device with no side-chain input; see [`Self::takes_key`].
    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        let _ = key;
        self.process(block);
    }

    /// ⛔⛔ **WHETHER THIS AUDIO EFFECT HEARS ITS TRACK'S NOTES** — the routing the M12–M14
    /// effects were proved without.
    ///
    /// ▶ An instrument was the only device the graph handed notes to, so an effect that
    /// answers MIDI (`Wavelyne Compressor`'s note trigger, the Filter's and the Phaser's MIDI
    /// source, `Wavelyne Voice Changer`'s Monotone) ran every block with an empty
    /// [`Block::notes`] and its MIDI controls were dead in the app. ⚠ **`false` unless the device
    /// says so**: the graph hands notes only to a device that answers `true` — what reaches its
    /// track, after the note devices before it, in [`Block::notes`] on their frames, through
    /// [`Self::process`] and [`Self::process_keyed`] alike — and a track whose effects all
    /// answer `false` costs exactly what it did. Asked off the audio thread, when a plan is
    /// built. ⚠ An instrument hears its notes whatever this says.
    fn takes_notes(&self) -> bool {
        false
    }

    /// ⛔ **Which of a note's own expressions this instrument takes per note** — TASK-437T.
    /// See [`NoteAxes`]. ⚠ The default takes neither — the truth about every device that does
    /// not move one voice by a per-note [`NoteMessage::Timbre`] or [`NoteMessage::Pressure`].
    fn note_axes(&self) -> NoteAxes {
        NoteAxes::NONE
    }

    /// ⛔ **The gain reduction being applied right now**, in decibels, or
    /// `None` for a device that does not reduce gain.
    ///
    /// ▶ **§ 3.5: "the actual gain applied, sampled from the DSP, not an
    /// approximation drawn from the settings."** A gain-reduction trace drawn
    /// from the threshold and the ratio is a picture of the panel rather than
    /// of the audio, and it is right exactly when nothing interesting is
    /// happening.
    ///
    /// ⚠ **This is on the trait rather than on the six devices that have one**
    /// so the gate suite can walk the roster and check every one of them
    /// against a measurement. A readout each device exposed its own way would
    /// be six readouts nothing checks.
    fn reduction_db(&self) -> Option<f64> {
        None
    }

    /// ⛔ **A note device's whole job: notes in, notes out.**
    ///
    /// ⚠ **The default passes everything through**, so the sixty-odd devices
    /// that will never see a note do not have to say so. A `Domain::Note`
    /// device overrides this and usually leaves [`Self::process`] empty —
    /// there is no audio on a note chain, because it runs before the
    /// instrument that makes any.
    ///
    /// ⛔ Called on the audio thread. Allocates nothing, and what it may emit is
    /// bounded by the buffer it is handed — see [`NoteStream::emit`].
    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        stream.pass_through();
    }

    /// ⛔⛔ **HOW FAR AHEAD OF THE BLOCK THIS NOTE DEVICE WANTS THE ARRANGEMENT'S NOTES**, in
    /// frames — TASK-446. See [`ReadAhead`].
    ///
    /// ⚠ **Zero unless the device says so**, and the graph reads ahead only for the first
    /// device of a note chain. A device that answers more than zero must hold every note it is
    /// handed past [`NoteStream::frames`] until it is due — the graph will not hand it again.
    fn reads_ahead_frames(&self) -> u32 {
        0
    }

    /// ⛔ **How many notes this device has moved or dropped**, or `None` for a
    /// device that does not move any.
    ///
    /// ▶ **§ 2 gives `Wavelyne Range Avoid` a `Report` control and this is what it reports.**
    /// A note device that quietly rewrites a part needs a way to say how much
    /// it rewrote — a producer who hears something unexpected has no other way
    /// to tell whether the device did it.
    ///
    /// ⚠ **On the trait, beside `reduction_db` and `correlation`, and for the
    /// same reason**: one reading with two readers — the gate suite and the
    /// panel — rather than a number each device exposes its own way.
    ///
    /// ⚠ `None` when the device has one and it is switched off, so the panel
    /// shows nothing rather than a stale zero.
    fn moved_notes(&self) -> Option<u32> {
        None
    }

    /// ⛔ **How many notes this device refused for want of a voice**, or
    /// `None` for a device that never refuses one.
    ///
    /// ▶ **§ 2 asks `Wavelyne MPE Shaper` to report an overflow rather than steal a
    /// channel.** MPE gives every sounding note its own member channel and
    /// there are fifteen; the sixteenth cannot be shaped, and putting it on
    /// somebody else's channel would drag the older note's pitch to the newer
    /// one's. So it is refused — and a refusal nobody can see is indistinguishable
    /// from a bug in the instrument.
    ///
    /// ⚠ On the trait beside `reduction_db`, `correlation` and `moved_notes`,
    /// for the reason those give: one reading, two readers.
    fn voice_overflow(&self) -> Option<u32> {
        None
    }

    /// ⛔ **The correlation this device last measured**, `-1.0 ..= 1.0`, or
    /// `None` for a device that does not meter one.
    ///
    /// ⚠ **A reading, not a control.** It exists so a gate can assert the
    /// measurement against an analytic value today and AM-A3's meter can draw
    /// the same number tomorrow — one measurement with two readers, rather than
    /// a display that computes its own and disagrees with the DSP.
    fn correlation(&self) -> Option<f64> {
        None
    }

    /// ⛔ **A face's own live readings** — up to [`READINGS`] numbers whose meaning the device's
    /// face knows (`Wavelyne Sub`'s: the pitch Sub 1 hears, whether it hears one, each sub's
    /// level, where Sub 2 lands, Steady's cut, the meters in and out). The audio thread copies
    /// them after a shown device's block, as it does [`Self::correlation`]. ⚠ The default has none;
    /// ⛔ an implementation writes into `out` and allocates nothing.
    fn readings(&self, _out: &mut [f32; READINGS]) -> bool {
        false
    }

    /// ⛔ **A face's per-band readings** — TASK-635: up to [`READINGS`] bands of a multiband
    /// device, each the deepest gain its band took off in the last block, dB (0 or less;
    /// `Wavelyne Limiter`'s multiband mode, for its face's gain-over-frequency picture). Copied
    /// after a shown device's block beside [`Self::readings`]. ⚠ The default has none, and a
    /// device answers `false` while its bands are off; ⛔ it writes into `out` and allocates
    /// nothing.
    fn band_readings(&self, _out: &mut [f32; READINGS]) -> bool {
        false
    }

    /// ⛔ **Hand this device a sample.** ⚠ **Called OFF the audio thread**, and
    /// that is not a convention — it is the contract.
    ///
    /// ▶ **The swap is cheap and the DROP is not.** Installing an
    /// [`Arc<SampleData>`](crate::sample::SampleData) is a pointer write, which
    /// would be safe anywhere; releasing the last reference to the arena it
    /// replaced **frees forty megabytes**, and a free is an allocator call. So
    /// the old arena leaves through this method's caller, on the thread that
    /// called it, rather than through `process`.
    ///
    /// ⚠ `slot` indexes [`DeviceSpec::samples`]. A slot the device does not
    /// have is ignored rather than panicking, exactly as
    /// [`Self::set_param`] ignores an index it does not have and for the same
    /// reason: it arrives from a `.wavelyne` file written by another version.
    ///
    /// ⛔ **The default does nothing and answers nothing**, because sixty-eight
    /// of the seventy-five devices have no slots to fill.
    fn load_sample(&mut self, _slot: usize, _sample: Option<Arc<crate::sample::SampleData>>) {}

    /// ⛔⛔ **HAND THIS DEVICE ITS OWN DATA — WHAT ITS CONTROLS CANNOT HOLD** —
    /// TASK-378. ⚠ **Called OFF the audio thread**, like
    /// [`Self::load_sample`], and for the same reason: decoding allocates.
    ///
    /// ▶ A control is a number, and a drawn envelope is a list of points: the
    /// project keeps it in `Device::state` beside the controls, the rack hands
    /// it over when it builds the device, and a device that has none ignores
    /// it. ⛔ **Untrusted**: it arrives from a `.wavelyne` file or a room
    /// peer, so a device refuses what it cannot read whole — keeping what it
    /// had and answering `false` — rather than taking part of it.
    ///
    /// ⚠ The default reads nothing and answers `false`: no other device has
    /// data its controls cannot hold.
    fn load_state(&mut self, _state: &[u8]) -> bool {
        false
    }

    /// ⛔ **WHO THIS INSTANCE IS** — the project's `DeviceId`, its sixteen bytes, handed over
    /// once by the engine's one door when it builds the device (M12's TASK-629). ⚠ **Called OFF
    /// the audio thread**, before the first block, like [`Self::load_state`].
    ///
    /// ▶ A device whose sound is seeded per instance draws from it, so every new instance is a
    /// different one and the same one on every run and render of the project: `Wavelyne
    /// Channel Strip`'s console channel at its Auto (two tracks never match exactly), `Wavelyne
    /// Program EQ`'s variation seed at its Auto. ⛔ Never randomness: the id is in the file.
    ///
    /// ⚠ The default ignores it: no other device is seeded per instance. A device that takes
    /// it folds it with [`identity_seed`].
    fn set_identity(&mut self, _identity: [u8; 16]) {}

    /// ⛔ **What a recipe line of this device cannot carry, right now** — a key
    /// a panel says in words (`devices.recipeLeavesOut.<key>`), or `None`.
    ///
    /// ▶ A recipe is numbers (TASK-084), so a device whose sound rests on data
    /// it was handed through [`Self::load_state`] — `Wavelyne Modelled Synth`'s hand-drawn
    /// envelopes — makes a line that does not hold it. ⛔ Said, never dropped
    /// in silence.
    fn recipe_leaves_out(&self) -> Option<&'static str> {
        None
    }

    /// ⛔⛔ **WHY CONTROL `index` DOES NOTHING, AS THE DEVICE STANDS NOW**, or `None` while it
    /// is heard — the owner's rule for every release: no control may be dead, unwired or doing
    /// other than it says.
    ///
    /// ▶ A control another CHOICE silences — a mode, a model, a cabinet, an enclosure — is
    /// drawn disabled on the panel with this reason (`controlIdle.<key>`), so nothing on it
    /// moves without being heard. ⚠ A control behind its own section's switch — a pedal Off, a
    /// voice Off, a depth of nothing — is NOT idle: the switch is on the panel beside it and
    /// says so, and its knobs stay ready to set before it is switched on.
    ///
    /// ⛔ Held to its word by `tests/every_control_is_heard_or_idle.rs`: an idle control changes
    /// nothing, and a control that changes nothing is idle or has a switch that wakes it.
    /// ⚠ Read off the audio thread, by the panel, from the device it builds. The default:
    /// every control is heard.
    fn idle(&self, _index: usize) -> Option<Idle> {
        None
    }

    /// ⛔ **The curve this device applies at `freq_hz`**, in decibels, or `None`
    /// for a device that does not draw one.
    ///
    /// ▶ **This is gate 8 made structural.** *"When two pieces of code can
    /// answer the same question, add a test that they agree"* — so the panel's
    /// EQ curve, the analyser's overlay and the gate's measurement all come
    /// through here, and `the_gate_suite`'s
    /// `every_curve_a_device_draws_is_the_curve_it_applies` asserts the answer
    /// against an actual measurement for every device that gives one.
    fn curve_db_at(&self, _freq_hz: f64) -> Option<f64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAIN: ParamSpec = ParamSpec::new(
        "gain",
        "Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    );
    const FREQ: ParamSpec = ParamSpec::new(
        "freq",
        "Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        1_000.0,
        Taper::Logarithmic,
        0,
    );
    const MODE: ParamSpec = ParamSpec::choice("mode", "Mode", &["VCA", "Opto", "FET"], 0.0);

    #[test]
    fn travel_round_trips_through_every_taper() {
        for spec in [GAIN, FREQ, MODE] {
            for step in 0..=100 {
                let travel = f64::from(step) / 100.0;
                let value = spec.from_travel(travel);
                let back = spec.to_travel(value);
                let tolerance = if matches!(spec.taper, Taper::Stepped) {
                    0.51 / spec.max.max(1.0)
                } else {
                    1e-9
                };
                assert!(
                    (back - travel).abs() <= tolerance,
                    "{}: {travel} -> {value} -> {back}",
                    spec.id
                );
            }
        }
    }

    #[test]
    fn a_logarithmic_control_puts_the_middle_at_the_geometric_mean() {
        // ⚠ The point of the taper: 20 Hz to 20 kHz puts 632 Hz at the centre
        // of the travel, not 10 kHz. A linear one is a filter nobody can set.
        // ⚠ **The same figure, to the same precision, as the panel's own test
        // asserts** — `src/components/devices/panel.test.tsx`. Two languages,
        // one answer; a tolerance loose enough to hide a disagreement would be
        // two tests rather than one agreement.
        let middle = FREQ.from_travel(0.5);
        assert!((middle - 632.455_532_033_675_9).abs() < 1e-6, "{middle}");
    }

    #[test]
    fn both_ends_of_the_travel_are_both_ends_of_the_range() {
        for spec in [GAIN, FREQ] {
            assert!((spec.from_travel(0.0) - spec.min).abs() < 1e-9);
            assert!((spec.from_travel(1.0) - spec.max).abs() < 1e-9);
        }
    }

    #[test]
    fn a_nan_answers_the_default_rather_than_poisoning_the_filter() {
        // ⛔ One NaN in an integrator silences the track for the rest of the
        // session, and nothing on screen says why.
        assert!((GAIN.clamp(f64::NAN) - GAIN.default).abs() < f64::EPSILON);
        assert!(GAIN.from_travel(f64::NAN).is_finite());
        assert!(FREQ.to_travel(f64::NAN).is_finite());
    }

    #[test]
    fn clamping_happens_once_at_the_edge_and_the_readout_reflects_it() {
        let mut out = String::new();
        GAIN.format_into(999.0, false, &mut out).expect("writes");
        assert_eq!(out, "12.0 dB");
        out.clear();
        GAIN.format_into(-999.0, false, &mut out).expect("writes");
        assert_eq!(out, "-60.0 dB");
    }

    #[test]
    fn fine_mode_buys_a_decimal_place_and_shows_it() {
        // § 3.3: "the readout gains a decimal place so the producer can see the
        // precision they just bought."
        let mut coarse = String::new();
        let mut fine = String::new();
        GAIN.format_into(3.25, false, &mut coarse).expect("writes");
        GAIN.format_into(3.25, true, &mut fine).expect("writes");
        assert_eq!(coarse, "3.2 dB");
        assert_eq!(fine, "3.25 dB");
    }

    #[test]
    fn a_choice_reads_its_label_and_an_out_of_range_one_reads_a_dash() {
        let mut out = String::new();
        MODE.format_into(1.0, false, &mut out).expect("writes");
        assert_eq!(out, "Opto");
        out.clear();
        // ⚠ Clamped first, so this is "FET" rather than the dash. The dash is
        // for a spec whose choices list is empty, which is a bug in the spec.
        MODE.format_into(99.0, false, &mut out).expect("writes");
        assert_eq!(out, "FET");
    }

    #[test]
    fn a_stepped_control_lands_on_whole_numbers() {
        for step in 0..=20 {
            let value = MODE.from_travel(f64::from(step) / 20.0);
            assert!((value - value.round()).abs() < 1e-12, "{value}");
        }
    }

    #[test]
    fn a_logarithmic_spec_through_zero_falls_back_rather_than_answering_a_nan() {
        let broken = ParamSpec::new(
            "bad",
            "Bad",
            Unit::Hertz,
            0.0,
            100.0,
            10.0,
            Taper::Logarithmic,
            0,
        );
        for step in 0..=10 {
            assert!(broken.from_travel(f64::from(step) / 10.0).is_finite());
        }
        assert!(broken.to_travel(50.0).is_finite());
    }
}
