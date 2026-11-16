//! ⛔⛔ **THE LOOK SAMPLES' PICTURES: A TIME DEVICE'S OWN ANSWER TO A HIT** — TASK-679C.
//!
//! What Wavelyne Reverb's and Wavelyne Delay's faces draw as their one large display, and their
//! cards in small: the device built with the producer's stored controls and sent one hit
//! (`wavelyne_dsp::devices::time_picture`) — its energy over time in three bands each side, the
//! moments it peaks (each echo, with its own bands), and a reverb's early reflections where it
//! designed them. ⛔ Asked of the device; never drawn from the knobs.
//!
//! ⚠ The session's lock is held for a copy of the controls and the opening tempo; the device is
//! built and rendered after it is given back.

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::{time_picture, Bands, Picture, FINE_S, SPLITS_HZ, STEP_S};
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{DeviceKind, Track};

use crate::plugins::device_in;

/// ⛔ **The devices drawn this way**: the time and space family. Any other is `None`.
pub const TIME_DEVICES: [&str; 8] = [
    "reverb",
    "plate",
    "room",
    "spring",
    "echo_reverb",
    "delay",
    "tape_echo",
    "pitch_delay",
];

/// One side's energy in three bands, dB re the hit, a value per bin.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct BandsView {
    /// Under the first split.
    pub low: Vec<f32>,
    /// Between the splits.
    pub mid: Vec<f32>,
    /// Over the second split.
    pub high: Vec<f32>,
}

/// ⛔ One echo: when, which side, how loud, and its three bands (low, middle, high).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct EchoView {
    /// Seconds after the hit.
    pub at_s: f32,
    /// 0 the left, 1 the right.
    pub side: u8,
    /// dB re the hit.
    pub db: f32,
    /// Its low, middle and high bands, dB re the hit.
    pub bands_db: Vec<f32>,
}

/// ⛔ One early reflection: when it arrives, how loud, on which side.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct EarlyTapView {
    /// Seconds after the hit.
    pub at_s: f32,
    /// dB re the hit.
    pub db: f32,
    /// 0 the left, 1 the right.
    pub side: u8,
}

/// ⛔⛔ **A time device's picture, as its face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TimeView {
    /// What `coarse` spans, seconds.
    pub span_s: f32,
    /// What `fine` spans, seconds — a millisecond a bin.
    pub fine_s: f32,
    /// One millisecond a bin over the first `fine_s`: the left, then the right.
    pub fine: Vec<BandsView>,
    /// The whole answer over `span_s`: the left, then the right.
    pub coarse: Vec<BandsView>,
    /// Every echo, in time order within each side.
    pub echoes: Vec<EchoView>,
    /// A reverb's early reflections, in time order; empty for the rest.
    pub early: Vec<EarlyTapView>,
    /// Where the bands split, Hz.
    pub splits_hz: Vec<f32>,
    /// One bin of `fine`, seconds.
    pub step_s: f32,
    /// The tempo it was drawn at.
    pub tempo_bpm: f32,
}

#[allow(clippy::cast_possible_truncation)]
fn bands_view(bands: &Bands) -> BandsView {
    let narrow = |values: &[f64]| values.iter().map(|value| *value as f32).collect();
    BandsView {
        low: narrow(&bands.low),
        mid: narrow(&bands.mid),
        high: narrow(&bands.high),
    }
}

#[allow(clippy::cast_possible_truncation)]
fn view_of(picture: &Picture, tempo_bpm: f64) -> TimeView {
    TimeView {
        span_s: picture.span_s as f32,
        fine_s: FINE_S as f32,
        fine: picture.fine.iter().map(bands_view).collect(),
        coarse: picture.coarse.iter().map(bands_view).collect(),
        echoes: picture
            .echoes
            .iter()
            .map(|echo| EchoView {
                at_s: echo.at_s as f32,
                side: u8::try_from(echo.side).unwrap_or(0),
                db: echo.db as f32,
                bands_db: echo.bands_db.iter().map(|db| *db as f32).collect(),
            })
            .collect(),
        early: picture
            .early
            .iter()
            .map(|tap| EarlyTapView {
                at_s: tap.at_s as f32,
                db: tap.db as f32,
                side: u8::try_from(tap.side).unwrap_or(0),
            })
            .collect(),
        splits_hz: SPLITS_HZ.iter().map(|hz| *hz as f32).collect(),
        step_s: STEP_S as f32,
        tempo_bpm: tempo_bpm as f32,
    }
}

/// ⛔ **`device`'s type and stored controls, if it is a time device** — what the lock is held
/// for: a copy, nothing built. `Ok(None)` for a device of another family or a hosted plugin.
///
/// # Errors
///
/// The sentence that says the device is not on the track.
pub fn time_params(track: &Track, device: DeviceId) -> Result<Option<(String, Vec<f64>)>, String> {
    let held = device_in(track, device)?;
    Ok(match &held.kind {
        DeviceKind::Stock { type_id } if TIME_DEVICES.contains(&type_id.as_str()) => {
            Some((type_id.clone(), held.params.clone()))
        }
        _ => None,
    })
}

/// ⛔⛔ **The time device `type_id` with `params` its stored controls, drawn at `tempo_bpm`** —
/// the device built and sent a hit. ⚠ Off the session's lock: it allocates a device and renders
/// seconds of sound.
#[must_use]
pub fn time_view_of(type_id: &str, params: &[f64], tempo_bpm: f64) -> Option<TimeView> {
    if !TIME_DEVICES.contains(&type_id) {
        return None;
    }
    time_picture(type_id, params, tempo_bpm).map(|picture| view_of(&picture, tempo_bpm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_project::track::TrackKind;

    /// ⛔ A delay on a track is drawn; an EQ is not a time device; another track's id is refused.
    #[test]
    fn a_time_device_is_drawn_and_another_is_not() {
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let delay = stock_device("delay").expect("on the roster");
        let delay_id = delay.id;
        let eq = stock_device("eq").expect("on the roster");
        let eq_id = eq.id;
        track.chain.devices.push(delay);
        track.chain.devices.push(eq);
        let (type_id, params) = time_params(&track, delay_id)
            .expect("on the track")
            .expect("a time device");
        assert_eq!(type_id, "delay");
        let view = time_view_of(&type_id, &params, 120.0).expect("drawn");
        assert_eq!(view.coarse.len(), 2);
        assert_eq!(view.fine.len(), 2);
        assert!(!view.echoes.is_empty(), "a delay at its defaults echoes");
        assert!(view.echoes.iter().all(|echo| echo.bands_db.len() == 3));
        assert_eq!(time_params(&track, eq_id).expect("on the track"), None);
        assert!(time_view_of("eq", &[], 120.0).is_none());
        assert!(time_params(&track, DeviceId::new()).is_err());
    }

    /// The look samples' test fixture: each device's panel controls at their defaults, as the
    /// page receives them, its picture at its defaults, and where the delay's readings sit
    /// (`src/components/devices/look/look.fixture.json`).
    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/look/look.fixture.json")
    }

    /// The notes the fixture carries: its key, and the factory instrument drawn.
    const NOTES: [(&str, &str); 2] = [("piano", "Grand Piano"), ("pad", "Warm Pad")];

    /// The fixture as it should be now.
    fn fixture_now() -> serde_json::Value {
        use wavelyne_dsp::devices::delay_readings as r;
        let mut out = serde_json::Map::new();
        for type_id in ["reverb", "delay"] {
            let device = stock_device(type_id).expect("on the roster");
            let panel = crate::panel::device_panel(&device, 48_000).expect("a panel");
            let view = time_view_of(type_id, &device.params, 120.0).expect("drawn");
            out.insert(
                type_id.to_owned(),
                serde_json::json!({
                    "params": serde_json::to_value(&panel.params).expect("serialised"),
                    "view": serde_json::to_value(&view).expect("serialised"),
                }),
            );
        }
        // ⛔ An instrument's note as its card draws it (`crate::noteview`): one struck, one
        // that swells — the factory's own, at their defaults.
        let mut notes = serde_json::Map::new();
        for (key, name) in NOTES {
            let id = wavelyne_dsp::secretarium::all()
                .into_iter()
                .find(|row| row.name == name)
                .unwrap_or_else(|| panic!("no factory instrument is named {name}"))
                .id;
            let device = stock_device(&id).expect("on the roster");
            let ask = crate::noteview::NoteAsk::of(&device, Vec::new()).expect("an instrument");
            let view = crate::noteview::note_view_of(&ask);
            notes.insert(
                key.to_owned(),
                serde_json::to_value(&view).expect("serialised"),
            );
        }
        out.insert("note".to_owned(), serde_json::Value::Object(notes));
        out.insert(
            "delayReadings".to_owned(),
            serde_json::json!({
                "line1S": r::LINE1_S,
                "line2S": r::LINE2_S,
                "feed1": r::FEED1,
                "feed2": r::FEED2,
                "duckDb": r::DUCK_DB,
                "inPeak": r::IN_PEAK,
                "echoPeak": r::ECHO_PEAK,
                "frozen": r::FROZEN,
            }),
        );
        serde_json::Value::Object(out)
    }

    /// ⚠ Writes the fixture. Run by hand when a device's controls, picture or readings change:
    /// `cargo test -p wavelyne-app --lib lookview::tests::write_the_look_fixture -- --ignored`.
    #[test]
    #[ignore = "writes the look samples' fixture"]
    fn write_the_look_fixture() {
        let text = serde_json::to_string(&rounded(&fixture_now())).expect("serialised");
        std::fs::write(fixture_path(), format!("{text}\n")).expect("written");
    }

    /// ⛔ The look samples' fixture is the roster's: each device's controls in order, its
    /// picture, and the readings' places — so the faces' tests draw what the engine draws.
    ///
    /// ⚠ The controls and the readings' places exactly; the pictures to half a decibel and a
    /// millisecond, since a reverb's tail is a long sum another machine's maths rounds its own way.
    #[test]
    fn the_look_fixture_is_the_rosters() {
        let text = std::fs::read_to_string(fixture_path()).expect("the fixture");
        let held: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let now = rounded(&fixture_now());
        let held = rounded(&held);
        for type_id in ["reverb", "delay"] {
            assert_eq!(
                held[type_id]["params"], now[type_id]["params"],
                "{type_id}'s controls moved: write the fixture again"
            );
            let mut worst = 0.0_f64;
            assert!(
                close(&held[type_id]["view"], &now[type_id]["view"], &mut worst),
                "{type_id}'s picture changed shape: write the fixture again"
            );
            assert!(
                worst <= 0.5,
                "{type_id}'s picture moved by {worst}: write the fixture again"
            );
        }
        for (key, name) in NOTES {
            let mut worst = 0.0_f64;
            assert!(
                close(&held["note"][key], &now["note"][key], &mut worst),
                "{name}'s note changed shape: write the fixture again"
            );
            assert!(
                worst <= 0.5,
                "{name}'s note moved by {worst}: write the fixture again"
            );
        }
        assert_eq!(held["delayReadings"], now["delayReadings"]);
    }

    /// Whether `a` and `b` have one shape, the largest gap between their numbers kept in `worst`.
    fn close(a: &serde_json::Value, b: &serde_json::Value, worst: &mut f64) -> bool {
        use serde_json::Value;
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let gap = (x.as_f64().unwrap_or(f64::NAN) - y.as_f64().unwrap_or(f64::NAN)).abs();
                *worst = worst.max(if gap.is_nan() { f64::INFINITY } else { gap });
                true
            }
            (Value::Array(xs), Value::Array(ys)) => {
                xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| close(x, y, worst))
            }
            (Value::Object(xs), Value::Object(ys)) => {
                xs.len() == ys.len()
                    && xs
                        .iter()
                        .all(|(key, x)| ys.get(key).is_some_and(|y| close(x, y, worst)))
            }
            _ => a == b,
        }
    }

    /// ⚠ `value` with every real rounded to four places: a picture's decibels, and JSON's text
    /// of a float reading back a unit in the last place away, are no change to the drawing.
    fn rounded(value: &serde_json::Value) -> serde_json::Value {
        use serde_json::Value;
        match value {
            Value::Number(number) if number.is_f64() => {
                let real = number.as_f64().unwrap_or(f64::NAN);
                serde_json::json!((real * 1e4).round() / 1e4)
            }
            Value::Array(items) => Value::Array(items.iter().map(rounded).collect()),
            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(key, each)| (key.clone(), rounded(each)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}
