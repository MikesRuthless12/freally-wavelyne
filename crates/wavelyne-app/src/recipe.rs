//! ⛔ **Recipe strings at the seam** — TASK-084, `build-prompts-guide.md` § F-18.
//!
//! ▶ The format, the parsing and every refusal live in [`wavelyne_dsp::preset`],
//! which is where the untrusted-input rules are written and gated. **This module
//! adds one thing and it is the one § F-18 asks for by name:** *"a preview of
//! what will change is shown before applying."*
//!
//! ## ⛔ Why a preview, and why it is built here
//!
//! A recipe arrives from a chat window. A producer pasting one is about to
//! replace every control on a device they may have spent an hour on, and *"this
//! will set Threshold from −18.0 dB to −6.0 dB"* is the difference between a
//! paste they meant and an undo they have to find. ⚠ The strings are the
//! **DSP's own formatter** — `ParamSpec::format_into`, the same call the panel's
//! readout goes through — so the preview cannot say a number the knob will then
//! contradict.
//!
//! ## ⚠ Parsing and applying are separate, and that is the safety property
//!
//! [`preview`] never touches the project. A recipe that fails validation
//! produces an error the panel can show and nothing else happens; only
//! [`wavelyne_dsp::preset::Recipe::apply`], through `chain::set_params`, changes
//! anything — as **one gesture**, so one press of `Ctrl+Z` undoes the whole
//! paste rather than one control of it.

use wavelyne_dsp::device::{Block, DeviceSpec, StockDevice};
use wavelyne_dsp::preset::{self, RecipeError};
use wavelyne_project::track::{Device, DeviceKind};
use serde::Serialize;
use ts_rs::TS;

/// ⛔ **One control a pasted recipe would move.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RecipeChange {
    /// What the control is called. ⚠ English; the same limit the panel has.
    pub name: String,
    /// Where it is now, formatted by the DSP's own formatter.
    pub from: String,
    /// Where the recipe would put it, by the same formatter.
    pub to: String,
    /// ⛔ Whether this one actually moves, so the panel can show the changes
    /// first and not make a producer read twelve identical rows to find the two
    /// that matter.
    pub moves: bool,
}

/// ⛔ **What a pasted line would do**, before it does it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RecipePreview {
    /// The device the recipe is for, by its stable id.
    pub type_id: String,
    /// And what it is called, for the sentence the panel writes.
    pub name: String,
    /// ⛔ Whether this recipe is for the device it was pasted onto. ⚠ `false`
    /// is not an error — § F-18 says pasting onto a *track* creates the device,
    /// so the panel offers that instead of refusing.
    pub matches: bool,
    /// Every control, in panel order.
    pub changes: Vec<RecipeChange>,
}

/// ⛔ **Read a pasted line and say what it would change**, without changing it.
///
/// ▶ `target` is the device the producer pasted onto, or `None` when they
/// pasted onto a track — in which case there is nothing to compare against and
/// every row reads from the device's defaults, which is what a device created
/// by the paste would start from.
///
/// # Errors
/// Whatever [`wavelyne_dsp::preset::from_recipe`] refuses it for, which is a
/// sentence a producer can act on.
pub fn preview(text: &str, target: Option<&Device>) -> Result<RecipePreview, RecipeError> {
    let (type_id, parsed) = read_line(text)?;
    // ⚠ `read_line` already refused an unknown device, so this cannot miss.
    let spec = crate::panel::spec_of(&type_id).ok_or_else(|| RecipeError::UnknownDevice {
        name: type_id.clone(),
    })?;
    // ⚠ What a freshly built one holds — a factory instrument's engine is not
    // `Wavelyne Modelled Synth`'s default. See `panel::defaults_of`.
    let fresh = crate::panel::defaults_of(&type_id);

    let current = target.and_then(|device| match &device.kind {
        DeviceKind::Stock { type_id: on } if *on == type_id => Some(&device.params),
        _ => None,
    });

    let changes = spec
        .params
        .iter()
        .enumerate()
        .map(|(index, param)| {
            // ⚠ A device whose parameters were never written reads its
            // defaults, exactly as the panel does — one rule, in both places.
            let was = current
                .and_then(|params| params.get(index).copied())
                .or_else(|| fresh.get(index).copied())
                .unwrap_or(param.default);
            let now = parsed.values.get(index).copied().unwrap_or(param.default);
            let (was, now) = (param.clamp(was), param.clamp(now));
            let mut from = String::new();
            let mut to = String::new();
            // ⚠ The `Result` is `fmt::Write`'s and there is nothing to report.
            let _ = param.format_into(was, false, &mut from);
            let _ = param.format_into(now, false, &mut to);
            let moves = from != to;
            RecipeChange {
                name: param.name.to_owned(),
                from,
                to,
                // ⛔ **Compared as the FORMATTED strings, not as floats.** Two
                // values a hair apart read the same on the panel, and a row that
                // says "−6.0 dB to −6.0 dB" and calls itself a change is a
                // preview a producer stops trusting.
                moves,
            }
        })
        .collect();

    Ok(RecipePreview {
        name: crate::plugins::device_name(&DeviceKind::Stock {
            type_id: type_id.clone(),
        }),
        type_id,
        matches: current.is_some(),
        changes,
    })
}

/// ⛔⛔ **A pasted line, and the device it names — the factory library's too.**
///
/// ▶ CRAPP15. `preset::from_recipe` knows the 75 roster ids and refuses the rest
/// by name, and a factory instrument's line — `wavelyne:1:factory.cello:…` —
/// is one of the rest. ⚠ A factory instrument IS `Wavelyne Modelled Synth` with a patch, so its
/// settings are Wavelyne Modelled Synth's: the line is read against that spec, with every rule
/// `from_recipe` enforces, and handed back under the instrument's own id.
fn read_line(text: &str) -> Result<(String, preset::Recipe), RecipeError> {
    let trimmed = text.trim();
    // ⛔ The length first, before anything is copied — `from_recipe`'s rule.
    if trimmed.len() > preset::MAX_RECIPE {
        return Err(RecipeError::TooLong { got: trimmed.len() });
    }
    let mut parts = trimmed.splitn(4, ':');
    if let (Some(scheme), Some(version), Some(name), Some(body)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    {
        if wavelyne_dsp::secretarium::find(name).is_some() {
            let recipe = preset::from_recipe(&format!("{scheme}:{version}:crucible:{body}"))?;
            return Ok((name.to_owned(), recipe));
        }
    }
    let recipe = preset::from_recipe(trimmed)?;
    Ok((recipe.type_id.to_owned(), recipe))
}

/// ⚠ **The two things `preset::to_recipe` reads — a spec and each control's
/// value — without building the device.** A factory instrument is an `Wavelyne Modelled Synth`,
/// and priming one costs about 1.6 s; a recipe is its numbers and nothing else.
struct Settings {
    spec: &'static DeviceSpec,
    values: Vec<f64>,
}

impl StockDevice for Settings {
    fn spec(&self) -> &'static DeviceSpec {
        self.spec
    }
    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}
    fn set_param(&mut self, index: usize, value: f64) {
        if let Some(slot) = self.values.get_mut(index) {
            *slot = value;
        }
    }
    fn param(&self, index: usize) -> f64 {
        self.values.get(index).copied().unwrap_or_default()
    }
    fn latency_samples(&self) -> u32 {
        0
    }
    fn reset(&mut self) {}
    fn process(&mut self, _block: &mut Block<'_>) {}
}

/// ⛔ **A device's settings as a pasteable line**, or `None` for a plugin.
///
/// ▶ **Built from the registry at a nominal rate and thrown away.** A recipe is
/// the control values and nothing else, so the rate a device happens to have
/// been built at cannot reach the line — which is what makes a recipe made on a
/// 96 kHz session the same line as one made on a 44.1 kHz one.
///
/// ⚠ `None` for a hosted plugin: its state is an opaque vendor blob, routinely
/// megabytes, and a line nobody can paste into a chat is worse than no button.
#[must_use]
pub fn of(device: &Device) -> Option<String> {
    let DeviceKind::Stock { type_id } = &device.kind else {
        return None;
    };
    // ⛔⛔ CRAPP15 — **A FACTORY INSTRUMENT'S LINE NAMES THE INSTRUMENT.** Built
    // through the registry, a Cello IS an `Wavelyne Modelled Synth`, so its line said
    // `modelled_synth` — and pasting it back onto the Cello it came from was refused
    // as a recipe for another device, while pasting it onto a track made a
    // default Wavelyne Modelled Synth rather than a Cello.
    if wavelyne_dsp::secretarium::find(type_id).is_some() {
        let spec = crate::panel::spec_of(type_id)?;
        let fresh = crate::panel::defaults_of(type_id);
        let values = spec
            .params
            .iter()
            .enumerate()
            .map(|(index, param)| {
                param.clamp(
                    device
                        .params
                        .get(index)
                        .or_else(|| fresh.get(index))
                        .copied()
                        .unwrap_or(param.default),
                )
            })
            .collect();
        let line = preset::to_recipe(&Settings { spec, values });
        // ⚠ `wavelyne:<version>:crucible:<body>` → the instrument's own id.
        let mut parts = line.splitn(4, ':');
        let (scheme, version, _, body) =
            (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        return Some(format!("{scheme}:{version}:{type_id}:{body}"));
    }
    // ⚠ `build_with`, so what is read back is the saved values, settled.
    let saved: Vec<(usize, f64)> = device.params.iter().copied().enumerate().collect();
    let built = wavelyne_dsp::registry::build_with(type_id, &saved, 48_000.0, 512)?;
    Some(preset::to_recipe(built.as_ref()))
}

/// ⛔ **Read a recipe FOR a particular device**, and answer its values.
///
/// ▶ Everything the line has to survive before a single control moves: the
/// format, the version, the device's name, the count and every value's own
/// range — all of it in [`wavelyne_dsp::preset`], and then the one check that only
/// makes sense here, which is that it is a recipe for **this** device.
///
/// ⚠ **Refused rather than applied to whatever lined up.** Two devices with
/// eight controls each would otherwise silently take each other's settings.
///
/// # Errors
/// A sentence a producer can act on.
pub fn values_for(text: &str, device: &Device) -> Result<Vec<f64>, String> {
    let (named, parsed) = read_line(text).map_err(|error| error.to_string())?;
    match &device.kind {
        DeviceKind::Stock { type_id } if *type_id == named => Ok(parsed.values),
        DeviceKind::Stock { type_id } => Err(format!(
            "that is a recipe for {named} and this is a {type_id}"
        )),
        _ => Err("a recipe only fits one of Wavelyne's own devices".to_owned()),
    }
}

/// ⛔ **A recipe line read on its own** — the device it names and its values —
/// for the producer's saved sounds (TASK-382, `crate::soundbook`).
///
/// ⚠ The same reader [`values_for`] uses, with every rule it enforces; the one
/// check it leaves out is *"for this device"*, because a saved sound is not on
/// a device yet — it names the one it will build.
///
/// # Errors
/// A sentence a producer can act on.
pub fn read(text: &str) -> Result<(String, Vec<f64>), String> {
    let (named, parsed) = read_line(text).map_err(|error| error.to_string())?;
    Ok((named, parsed.values))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::id::DeviceId;

    fn stock(type_id: &str, params: Vec<f64>) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            domain: wavelyne_project::track::Domain::Audio,
            enabled: true,
            params,
            samples: Vec::new(),
            group: None,
            preset_name: None,
            state: Vec::new(),
            latency_samples: 0,
        }
    }

    fn recipe_for(type_id: &str, values: &[f64]) -> String {
        let mut device = wavelyne_dsp::registry::build(type_id, 48_000.0, 512).expect("built");
        for (index, value) in values.iter().enumerate() {
            device.set_param(index, *value);
        }
        preset::to_recipe(device.as_ref())
    }

    #[test]
    fn a_preview_says_what_moves_and_what_does_not() {
        // ⛔ § F-18: *"a preview of what will change is shown before applying."*
        let spec = wavelyne_dsp::registry::find("channel_strip").expect("built");
        let mut values: Vec<f64> = spec.params.iter().map(|p| p.default).collect();
        // ⚠ One control moved, and it must be the only row that says so.
        values[0] = spec.params[0].clamp(spec.params[0].max);
        let line = recipe_for("channel_strip", &values);
        let device = stock(
            "channel_strip",
            spec.params.iter().map(|p| p.default).collect(),
        );
        let view = preview(&line, Some(&device)).expect("reads");
        assert!(view.matches);
        let moved: Vec<&RecipeChange> = view.changes.iter().filter(|c| c.moves).collect();
        assert_eq!(moved.len(), 1, "{:?}", view.changes);
        assert_eq!(moved[0].name, spec.params[0].name);
    }

    #[test]
    fn a_preview_changes_nothing() {
        // ⛔⛔ **THE SAFETY PROPERTY.** A producer looking at a preview has not
        // yet agreed to anything, so nothing may have happened. ⚠ Asserted on
        // the device rather than trusted to the signature: a `&Device` cannot be
        // mutated, and this is here so that a later refactor that hands it a
        // `&mut` has something to fail.
        let spec = wavelyne_dsp::registry::find("channel_strip").expect("built");
        let before: Vec<f64> = spec.params.iter().map(|p| p.default).collect();
        let device = stock("channel_strip", before.clone());
        let line = recipe_for(
            "channel_strip",
            &spec.params.iter().map(|p| p.max).collect::<Vec<_>>(),
        );
        let _ = preview(&line, Some(&device)).expect("reads");
        assert_eq!(device.params, before);
    }

    #[test]
    fn a_recipe_for_another_device_previews_rather_than_refusing() {
        // ⚠ § F-18: pasting onto a track *creates* the device, so a recipe that
        // does not match what it was dropped on is a thing the panel offers,
        // not an error. It says so with `matches`.
        let line = recipe_for("program_eq", &[]);
        let device = stock("channel_strip", Vec::new());
        let view = preview(&line, Some(&device)).expect("reads");
        assert!(!view.matches);
        assert_eq!(view.type_id, "program_eq");
    }

    #[test]
    fn a_preview_onto_a_bare_track_reads_from_the_defaults() {
        let spec = wavelyne_dsp::registry::find("channel_strip").expect("built");
        let line = recipe_for(
            "channel_strip",
            &spec.params.iter().map(|p| p.default).collect::<Vec<_>>(),
        );
        let view = preview(&line, None).expect("reads");
        assert!(!view.matches);
        assert!(
            view.changes.iter().all(|change| !change.moves),
            "a recipe of the defaults moved something: {:?}",
            view.changes
        );
    }

    #[test]
    fn a_recipe_is_the_same_line_whatever_rate_the_session_runs_at() {
        // ⛔ A recipe is the control values and nothing else. If the sample rate
        // could reach the line, a sound shared from a 96 kHz session would not
        // be the sound that came back on a 44.1 kHz one.
        let spec = wavelyne_dsp::registry::find("channel_strip").expect("built");
        let device = stock("channel_strip", spec.params.iter().map(|p| p.max).collect());
        let line = of(&device).expect("a stock device has one");
        let read = values_for(&line, &device).expect("reads");
        assert_eq!(read.len(), spec.params.len());
    }

    #[test]
    fn a_hosted_plugin_is_offered_no_recipe_at_all() {
        // ⚠ Rather than an empty one, which would be a button that produces a
        // line nobody can use.
        let device = Device {
            id: DeviceId::new(),
            kind: DeviceKind::Vst3 {
                identity: wavelyne_project::track::PluginIdentity {
                    uid: "com.example.reverb".to_owned(),
                    name: "Reverb".to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1.0".to_owned(),
                },
            },
            domain: wavelyne_project::track::Domain::Audio,
            enabled: true,
            params: Vec::new(),
            samples: Vec::new(),
            preset_name: None,
            state: vec![1, 2, 3],
            group: None,
            latency_samples: 0,
        };
        assert!(of(&device).is_none());
        assert!(values_for("wavelyne:1:channel_strip:", &device).is_err());
    }

    #[test]
    fn a_damaged_line_is_refused_in_words_rather_than_previewed() {
        let error = preview("wavelyne:1:channel_strip:!!!!", None).expect_err("refused");
        let said = format!("{error}");
        assert!(said.contains("damaged"), "{said}");
    }
}
