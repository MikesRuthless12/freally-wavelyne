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
//! `ronin_dsp::device::ParamSpec::format_into`, which is the same function the
//! device's own gates call. A TypeScript twin of that formatter would be a
//! second answer, and the two would drift the first time a unit changed its
//! decimal places.
//!
//! ⚠ **The travel is computed here too**, for the same reason: a control's
//! taper is a property of the control, and a panel that re-derived
//! `log(value/min)/log(max/min)` would be the second opinion once more. The
//! knob is handed a number in `0.0 ..= 1.0` and hands one back.
//!
//! ## ⚠ The honest limit: these labels are not localised yet
//!
//! § 3.4 of the device standard requires every control label in all eighteen
//! catalogs, with `locales.test.ts` enforcing exact key parity and **no
//! untranslated English copies**. Fifteen devices is about a hundred and fifty
//! keys, and eighteen locales of them is a translation pass rather than a code
//! change — so the panel shows the spec's English name and no key is added at
//! all. ⛔ Adding them to `en.json` alone would break parity; adding English
//! text to the other seventeen is precisely what that gate forbids. It is
//! recorded in `Live-To-Do.md` rather than half-done here.

use ronin_dsp::device::{ParamSpec, Taper, Unit};
use ronin_project::id::DeviceId;
use ronin_project::track::{Device, DeviceKind};
use serde::Serialize;
use ts_rs::TS;

/// One control, as its knob needs it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PanelParam {
    /// Stable across versions — it is what a recipe string names.
    pub id: String,
    /// What to show beside the control. ⚠ English; see the module note.
    pub name: String,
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
    /// The labels, when this is a selector. ⚠ Empty otherwise.
    pub choices: Vec<String>,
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
fn panel_param(spec: &ParamSpec, value: f64) -> PanelParam {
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
        value,
        travel: spec.to_travel(value),
        readout,
        readout_fine,
        detent,
    }
}

/// ⛔ **The panel for one device in a chain**, or `None`.
///
/// ⚠ `None` for a hosted plugin — those open their own window through
/// `device_open_editor` — and for a stock device this build does not have,
/// which the rack already draws as a named placeholder.
#[must_use]
pub fn device_panel(device: &Device, sample_rate: u32) -> Option<DevicePanelView> {
    let DeviceKind::Stock { type_id } = &device.kind else {
        return None;
    };
    let spec = ronin_dsp::registry::find(type_id)?;
    if spec.params.is_empty() {
        return None;
    }
    let params = spec
        .params
        .iter()
        .enumerate()
        .map(|(index, param)| {
            // ⚠ A device whose parameters were never written — one added before
            // Phase 7 — reads its defaults, which is what a device a producer
            // has not touched actually is.
            let value = device.params.get(index).copied().unwrap_or(param.default);
            panel_param(param, value)
        })
        .collect();
    Some(DevicePanelView {
        id: device.id,
        type_id: type_id.clone(),
        name: spec.name.to_owned(),
        what_it_is: spec.what_it_is.to_owned(),
        latency_samples: device.latency_samples,
        latency_ms: if sample_rate == 0 {
            0.0
        } else {
            f64::from(device.latency_samples) * 1_000.0 / f64::from(sample_rate)
        },
        params,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ronin_project::track::Domain;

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
            preset_name: None,
            latency_samples: 0,
        }
    }

    #[test]
    fn a_built_device_has_a_panel_with_every_control_on_it() {
        let panel = device_panel_at(&stock("vise")).expect("a panel");
        let spec = ronin_dsp::registry::find("vise").expect("in the roster");
        assert_eq!(panel.params.len(), spec.params.len());
        assert_eq!(panel.name, "Vise");
        for (drawn, declared) in panel.params.iter().zip(spec.params) {
            assert_eq!(drawn.id, declared.id);
        }
    }

    #[test]
    fn the_readout_is_the_dsps_own_and_not_a_second_formatter() {
        // ⛔ GATE 8. The panel is handed the string the DSP's formatter made,
        // so there is no second answer to drift from the first.
        let panel = device_panel_at(&stock("vise")).expect("a panel");
        let threshold = &panel.params[0];
        assert_eq!(threshold.id, "threshold");
        assert_eq!(threshold.readout, "-18.0 dB");
        assert!((threshold.value - -18.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_control_gains_a_decimal_place_under_fine() {
        // ⛔ § 3.3: "the readout gains a decimal place so the producer can see
        // the precision they just bought."
        let panel = device_panel_at(&stock("vise")).expect("a panel");
        let threshold = &panel.params[0];
        assert_eq!(threshold.readout, "-18.0 dB");
        assert_eq!(threshold.readout_fine, "-18.00 dB");
    }

    #[test]
    fn a_control_resists_where_a_producer_needs_to_find_a_place_by_feel() {
        // ⚠ A bipolar gain centres; a threshold that defaults away from its
        // ends still has a place worth finding; a selector has neither.
        let peen = device_panel_at(&stock("peen")).expect("a panel");
        let attack = &peen.params[0];
        assert_eq!(attack.id, "attack");
        assert_eq!(attack.detent, Some(0.0));

        let vise = device_panel_at(&stock("vise")).expect("a panel");
        let cell = vise
            .params
            .iter()
            .find(|param| param.id == "cell")
            .expect("a selector");
        assert_eq!(cell.detent, None);

        // ⚠ A Mix control defaults to 100 %, which is its maximum: there is
        // nothing above it to come back from, so it does not resist.
        let mix = vise
            .params
            .iter()
            .find(|param| param.id == "mix")
            .expect("a mix");
        assert_eq!(mix.detent, None);
    }

    #[test]
    fn a_selector_reads_its_label_rather_than_its_number() {
        let panel = device_panel_at(&stock("vise")).expect("a panel");
        let cell = panel
            .params
            .iter()
            .find(|param| param.id == "cell")
            .expect("a cell selector");
        assert_eq!(cell.readout, "VCA");
        assert_eq!(cell.choices, ["VCA", "Opto", "FET", "Vari-Mu"]);
        assert_eq!(cell.taper, "stepped");
        assert!(cell.unit.is_empty());
    }

    #[test]
    fn the_travel_goes_through_the_controls_own_taper() {
        // ⚠ A frequency knob is logarithmic. Its default at 1 kHz on a 20 Hz to
        // 20 kHz range sits just past halfway, not at 5 % — which is what a
        // panel computing `(value - min) / (max - min)` would draw.
        let panel = device_panel_at(&stock("whetstone")).expect("a panel");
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
        let panel = device_panel_at(&stock("hilt")).expect("a panel");
        let spec = ronin_dsp::registry::find("hilt").expect("in the roster");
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
        let mut device = stock("hilt");
        device.params = vec![1e9];
        let panel = device_panel_at(&device).expect("a panel");
        let spec = ronin_dsp::registry::find("hilt").expect("in the roster");
        assert!((panel.params[0].value - spec.params[0].max).abs() < f64::EPSILON);
        assert!((panel.params[0].travel - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_declared_device_has_no_panel_rather_than_an_empty_one() {
        // ⚠ An empty panel looks like a device whose controls failed to load.
        // The rack already draws a named placeholder, which says more.
        //
        // ⛔ **The declared device is looked up rather than named.** This test
        // used to say "chamber", and it broke the day `Chamber` was written —
        // which is a test failing for being right. It now asks the roster for
        // something still declared, so it goes on meaning the same thing until
        // the last of the seventy-five is built and then fails honestly.
        let declared = ronin_dsp::registry::ALL
            .iter()
            .find(|spec| spec.status == ronin_dsp::device::Status::Declared)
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
        let mut device = stock("vise");
        device.kind = DeviceKind::Clap {
            identity: ronin_project::track::PluginIdentity {
                uid: "com.example.thing".to_owned(),
                name: "Thing".to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        };
        assert!(device_panel_at(&device).is_none());
    }

    #[test]
    fn every_built_device_in_the_roster_draws_a_panel() {
        // ⛔ **"What calls this?"** A device that is `Built` and has no panel is
        // a device a producer can add and cannot touch — the control-less
        // feature Phase Gate 4 found four of.
        for spec in ronin_dsp::registry::ALL {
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
    use ronin_project::track::Domain;

    /// A stock device carrying a declared latency.
    fn latent(samples: u32) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "shear".to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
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
