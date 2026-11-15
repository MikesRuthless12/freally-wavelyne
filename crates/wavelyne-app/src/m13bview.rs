//! ⛔⛔ **THE FACES OF WAVELYNE REVERB, PLATE, ROOM AND VOICE CHANGER: WHAT THEY READ, AND THE
//! ONE GESTURE THEY MAKE** — TASK-654 (Phase M13's faces).
//!
//! - **A space device's curves** ([`space_view`]): how long each frequency rings and what its tone
//!   stages do there, at [`POINTS`] log-spaced points across 20 Hz–20 kHz — asked of the device
//!   itself, built with the producer's stored controls (`wavelyne_dsp::devices::space_curves`).
//! - **Wavelyne Voice Changer's scale** ([`voice_scale`]): the twelve pitch classes Snap to
//!   Scale keeps, from the device's own table.
//! - **Wavelyne Reverb's settings matched from the producer's own impulse-response file**
//!   ([`match_impulse`]): the file read, measured (`wavelyne_dsp::analysis::impulse`), and every
//!   setting it names written as ONE undo step. ⛔ Nothing of the file is kept or played: the
//!   reverb that sounds is the algorithm. A sweep or a reversed file is refused, in words the face
//!   translates ([`Refused`]).
//!
//! ⚠ Their live readings come through the generic `device_readings`, by the places
//! `wavelyne_dsp::devices::m13b_readings` names — the faces' fixture carries those places to the
//! page (`write_the_faces_fixture`).

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::analysis::impulse::{self, match_reverb};
use wavelyne_dsp::devices::{space_curves, voice_changer_scale};
use wavelyne_dsp::registry;
use wavelyne_project::chain;
use wavelyne_project::id::DeviceId;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, DeviceKind, Track};

use crate::plugins::device_in;

/// The curves' range, Hz: the panel's drawn axis.
pub const LOW_HZ: f64 = 20.0;
/// See [`LOW_HZ`].
pub const HIGH_HZ: f64 = 20_000.0;
/// ⛔ How many points each curve is drawn at.
pub const POINTS: usize = 96;
/// The rate a stored device is drawn at. ⚠ A decay is a time and a tone is a curve: neither
/// moves with the session's rate inside the audible band.
const DRAWN_RATE: f64 = 48_000.0;
/// ⛔ The longest impulse response read, in seconds — past Wavelyne Reverb's longest decay
/// worth measuring; a longer file is read to here.
pub const LONGEST_IMPULSE_S: f64 = 30.0;
/// The devices [`space_view`] draws.
pub const SPACES: [&str; 3] = ["reverb", "plate", "room"];

/// The frequency of point `at` of [`POINTS`], log-spaced across the range.
#[must_use]
pub fn point_hz(at: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let share = at as f64 / (POINTS - 1) as f64;
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(share)
}

/// ⛔ **A space device's two curves, as its face draws them.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SpaceView {
    /// Each point's frequency, Hz.
    pub hz: Vec<f32>,
    /// How long each rings, seconds — `None` where it never dies (frozen, or held for ever).
    pub decay_s: Vec<Option<f32>>,
    /// What the tone stages do there, dB.
    pub tone_db: Vec<f32>,
}

/// The stock type of `device`, if it is one.
fn stock_type(device: &Device) -> Option<&str> {
    match &device.kind {
        DeviceKind::Stock { type_id } => Some(type_id.as_str()),
        _ => None,
    }
}

/// ⛔ **`device`'s stored controls, if it is the space `type_id`** — what the lock is held for:
/// a copy, and nothing built (`space_view_of` builds, after the lock is given back). `Ok(None)` for
/// a device that is not that one of Wavelyne Reverb, Plate or Room.
///
/// # Errors
///
/// The sentence that says the device is not on the track.
pub fn space_params(
    track: &Track,
    device: DeviceId,
    type_id: &str,
) -> Result<Option<Vec<f64>>, String> {
    let held = device_in(track, device)?;
    Ok(
        (SPACES.contains(&type_id) && stock_type(held) == Some(type_id))
            .then(|| held.params.clone()),
    )
}

/// ⛔⛔ **The space `type_id` with `params` its stored controls, drawn** — the device built and
/// asked (`wavelyne_dsp::devices::space_curves`). ⚠ Off the session's lock: it allocates a
/// device and runs a block through it.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn space_view_of(type_id: &str, params: &[f64]) -> Option<SpaceView> {
    let hz: Vec<f64> = (0..POINTS).map(point_hz).collect();
    space_curves(type_id, params, &hz, DRAWN_RATE).map(|curves| SpaceView {
        hz: hz.iter().map(|each| *each as f32).collect(),
        decay_s: curves
            .decay_s
            .iter()
            .map(|seconds| seconds.is_finite().then_some(*seconds as f32))
            .collect(),
        tone_db: curves.tone_db.iter().map(|db| *db as f32).collect(),
    })
}

/// ⛔ **`device` on `track` drawn as the space `type_id`** — [`space_params`], then
/// [`space_view_of`].
///
/// # Errors
///
/// The sentence that says the device is not on the track.
pub fn space_view(
    track: &Track,
    device: DeviceId,
    type_id: &str,
) -> Result<Option<SpaceView>, String> {
    Ok(space_params(track, device, type_id)?.and_then(|params| space_view_of(type_id, &params)))
}

/// ⛔ **The twelve pitch classes Wavelyne Voice Changer's Snap to Scale keeps**, C first.
#[must_use]
pub fn voice_scale(root: usize, scale: usize) -> Vec<bool> {
    voice_changer_scale(root, scale).to_vec()
}

/// ⛔ **Why an impulse file was not matched** — each a word the face says in the producer's
/// language (`m13b.impulse.refused.<word>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The file could not be opened or read as audio.
    Unreadable,
    /// Under a twentieth of a second.
    TooShort,
    /// It holds a sample that is not a number.
    NotFinite,
    /// Nothing in it.
    Silent,
    /// Not an impulse response: a sweep, a reversed file, a recording.
    NotAnImpulse,
    /// The device is not an Wavelyne Reverb on this track.
    NotAReverb,
}

impl Refused {
    /// ⛔ **The word the face translates** — what the command answers in its error.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Unreadable => "impulse:unreadable",
            Self::TooShort => "impulse:tooShort",
            Self::NotFinite => "impulse:notFinite",
            Self::Silent => "impulse:silent",
            Self::NotAnImpulse => "impulse:notAnImpulse",
            Self::NotAReverb => "impulse:notAReverb",
        }
    }
}

impl From<impulse::Refused> for Refused {
    fn from(refused: impulse::Refused) -> Self {
        match refused {
            impulse::Refused::TooShort => Self::TooShort,
            impulse::Refused::NotFinite => Self::NotFinite,
            impulse::Refused::Silent => Self::Silent,
            impulse::Refused::NotAnImpulse => Self::NotAnImpulse,
        }
    }
}

/// ⛔ **A file, decoded to mono at its own rate** — its first [`LONGEST_IMPULSE_S`] seconds.
///
/// # Errors
///
/// [`Refused::Unreadable`] for a file the reader cannot open or read.
pub fn read_impulse(path: &Path) -> Result<(Vec<f64>, f64), Refused> {
    let mut source =
        wavelyne_explorer::stream::Source::open(path).map_err(|_| Refused::Unreadable)?;
    let rate = source.sample_rate();
    let channels = usize::from(source.channels().max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let longest = (LONGEST_IMPULSE_S * f64::from(rate)) as u64;
    let frames = usize::try_from(source.frames_out().min(longest)).unwrap_or(0);
    let mut interleaved = vec![0.0_f32; frames * channels];
    let read = source
        .read_at(0, &mut interleaved)
        .map_err(|_| Refused::Unreadable)?;
    #[allow(clippy::cast_precision_loss)]
    let mono = (0..read.min(frames))
        .map(|frame| {
            let at = frame * channels;
            f64::from(interleaved[at..at + channels].iter().sum::<f32>()) / channels as f64
        })
        .collect();
    Ok((mono, f64::from(rate)))
}

/// ⛔ **The reverb's settings that match `response`** (mono, at `sample_rate`) — the analysis,
/// by control id. ⚠ Off the session's lock: it filters the whole file seven times.
///
/// # Errors
///
/// [`Refused`] for a file that is not an impulse response the analysis can read.
pub fn matched_settings(
    response: &[f64],
    sample_rate: f64,
) -> Result<Vec<(&'static str, f64)>, Refused> {
    Ok(match_reverb(response, sample_rate)?)
}

/// ⛔⛔ **Wavelyne Reverb `device` on `track` set to `settings`** — every setting the analysis
/// named written over the device's own, ONE undo step.
///
/// # Errors
///
/// [`Refused::NotAReverb`] when the device is not an Wavelyne Reverb on this track.
pub fn apply_match(
    track: &Track,
    device: DeviceId,
    settings: &[(&'static str, f64)],
) -> Result<Gesture, Refused> {
    let held = device_in(track, device).map_err(|_| Refused::NotAReverb)?;
    if stock_type(held) != Some("reverb") {
        return Err(Refused::NotAReverb);
    }
    let spec = registry::find("reverb").ok_or(Refused::NotAReverb)?;
    // ⚠ The device's own values first (a short list from an old project filled with defaults),
    // then each matched setting over its control, clamped to the control's range.
    let mut values: Vec<f64> = spec
        .params
        .iter()
        .enumerate()
        .map(|(at, param)| held.params.get(at).copied().unwrap_or(param.default))
        .collect();
    for (id, value) in settings {
        if let Some(at) = spec.index_of(id) {
            values[at] = spec.params[at].clamp(*value);
        }
    }
    chain::set_params(track, device, values).ok_or(Refused::NotAReverb)
}

/// ⛔ **Wavelyne Reverb `device` on `track` set to match `response`** — [`matched_settings`],
/// then [`apply_match`].
///
/// # Errors
///
/// [`Refused`]: the file is not an impulse response the analysis can read, or the device is not
/// a reverb on this track.
pub fn match_impulse(
    track: &Track,
    device: DeviceId,
    response: &[f64],
    sample_rate: f64,
) -> Result<Gesture, Refused> {
    let held = device_in(track, device).map_err(|_| Refused::NotAReverb)?;
    if stock_type(held) != Some("reverb") {
        return Err(Refused::NotAReverb);
    }
    apply_match(track, device, &matched_settings(response, sample_rate)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_dsp::devices::m13b_readings;
    use wavelyne_project::track::TrackKind;

    const RATE: f64 = 48_000.0;

    fn track_with(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let device = stock_device(type_id).expect("on the roster");
        let id = device.id;
        track.chain.devices.push(device);
        (track, id)
    }

    /// Seeded noise falling 60 dB in `rt60` seconds after `gap` seconds of silence.
    fn response(gap: f64, rt60: f64) -> Vec<f64> {
        let mut seed = 0x2545_f491_u32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (silent, frames) = ((gap * RATE) as usize, ((gap + rt60 * 1.3) * RATE) as usize);
        (0..frames)
            .map(|frame| {
                if frame < silent {
                    return 0.0;
                }
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                #[allow(clippy::cast_precision_loss)]
                let (noise, t) = (
                    f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0,
                    (frame - silent) as f64 / RATE,
                );
                noise * 10.0_f64.powf(-3.0 * t / rt60)
            })
            .collect()
    }

    /// ⛔ The space views draw each device and nothing else; a decay that never ends is `None`.
    #[test]
    fn a_space_view_draws_the_three_spaces_and_nothing_else() {
        for type_id in SPACES {
            let (track, id) = track_with(type_id);
            let view = space_view(&track, id, type_id)
                .expect("on the track")
                .expect("a space");
            assert_eq!(view.hz.len(), POINTS);
            assert_eq!(view.decay_s.len(), POINTS);
            assert_eq!(view.tone_db.len(), POINTS);
            assert!(
                view.decay_s.iter().all(|s| s.is_some_and(|s| s > 0.0)),
                "{type_id}: {view:?}"
            );
        }
        let (mut track, id) = track_with("reverb");
        let freeze = registry::find("reverb")
            .and_then(|spec| spec.index_of("freeze"))
            .expect("freeze");
        let reverb = track
            .chain
            .devices
            .iter_mut()
            .find(|d| d.id == id)
            .expect("there");
        reverb.params.resize(freeze + 1, 0.0);
        reverb.params[freeze] = 1.0;
        let frozen = space_view(&track, id, "reverb")
            .expect("there")
            .expect("a space");
        assert!(
            frozen.decay_s.iter().all(Option::is_none),
            "frozen never dies"
        );
        assert_eq!(space_view(&track, id, "plate"), Ok(None), "not a plate");
        let (track, id) = track_with("compressor");
        assert_eq!(space_view(&track, id, "compressor"), Ok(None));
        assert!(space_view(&track, DeviceId::new(), "reverb").is_err());
    }

    /// ⛔ A response of our own is read into the reverb's settings as one undo step; a sweep and
    /// another device are refused.
    #[test]
    fn an_impulse_is_matched_in_one_step_and_a_sweep_is_refused() {
        let (track, id) = track_with("reverb");
        let gesture = match_impulse(&track, id, &response(0.04, 2.5), RATE).expect("matched");
        let (_, edits) = &gesture;
        assert_eq!(edits.len(), 1, "one undo step, one write");
        let sweep: Vec<f64> = (0..96_000)
            .map(|frame| {
                #[allow(clippy::cast_precision_loss)]
                let t = frame as f64 / RATE;
                (core::f64::consts::TAU * (20.0 * t + 2_000.0 * t * t)).sin() * 0.5
            })
            .collect();
        assert_eq!(
            match_impulse(&track, id, &sweep, RATE).err(),
            Some(Refused::NotAnImpulse)
        );
        assert_eq!(
            match_impulse(&track, id, &[0.0; 10], RATE).err(),
            Some(Refused::TooShort)
        );
        let (plate, plate_id) = track_with("plate");
        assert_eq!(
            match_impulse(&plate, plate_id, &response(0.0, 1.0), RATE).err(),
            Some(Refused::NotAReverb)
        );
        assert_eq!(Refused::NotAnImpulse.word(), "impulse:notAnImpulse");
    }

    /// ⛔ What the match writes is the analysis's own: the decay, the gap and the mode, each in
    /// the control it names.
    #[test]
    fn the_match_writes_the_decay_and_the_gap_it_read() {
        let (track, id) = track_with("reverb");
        let (_, edits) = match_impulse(&track, id, &response(0.03, 1.5), RATE).expect("matched");
        let Some(wavelyne_project::op::Value::Track(written)) = edits.first().map(|e| &e.after)
        else {
            panic!("the track, written whole");
        };
        let spec = registry::find("reverb").expect("reverb");
        let reverb = written
            .chain
            .devices
            .iter()
            .find(|d| d.id == id)
            .expect("there");
        let value = |key: &str| reverb.params[spec.index_of(key).expect(key)];
        assert!(
            (value("decay") - 1.5).abs() / 1.5 < 0.15,
            "{}",
            value("decay")
        );
        assert!(
            (value("predelay") - 30.0).abs() < 3.0,
            "{}",
            value("predelay")
        );
        assert!(value("mode").abs() < 1e-9 && value("decay_mode").abs() < 1e-9);
    }

    #[test]
    fn the_voice_changers_scale_reaches_the_face() {
        assert_eq!(voice_scale(0, 7), vec![true; 12]);
        assert_eq!(voice_scale(2, 0).iter().filter(|class| **class).count(), 7);
    }

    /// The faces' test fixture: each device's panel controls at their defaults, as the page
    /// receives them, and where each reading sits
    /// (`src/components/devices/m13b/controls.fixture.json`).
    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/m13b/controls.fixture.json")
    }

    /// The four devices the faces draw.
    const FACED: [&str; 4] = ["voice_changer", "reverb", "plate", "room"];

    /// Where each device's readings sit, by name.
    fn readings_of(type_id: &str) -> serde_json::Value {
        use m13b_readings as r;
        match type_id {
            "voice_changer" => serde_json::json!({
                "heardHz": r::voice_changer::HEARD_HZ,
                "sungHz": r::voice_changer::SUNG_HZ,
                "shift": r::voice_changer::SHIFT,
                "formant": r::voice_changer::FORMANT,
                "voiced": r::voice_changer::VOICED,
                "key": r::voice_changer::KEY,
                "latencyMs": r::voice_changer::LATENCY_MS,
                "note": r::voice_changer::NOTE,
            }),
            "reverb" => serde_json::json!({
                "rt60": r::reverb::RT60,
                "early": r::reverb::EARLY,
                "dynamicsDb": r::reverb::DYNAMICS_DB,
                "gate": r::reverb::GATE,
                "inPeak": r::reverb::IN_PEAK,
                "outPeak": r::reverb::OUT_PEAK,
                "mode": r::reverb::MODE,
                "era": r::reverb::ERA,
            }),
            "plate" => serde_json::json!({
                "rt60": r::plate::RT60,
                "inPeak": r::plate::IN_PEAK,
                "outPeak": r::plate::OUT_PEAK,
                "pull": r::plate::PULL,
                "hold": r::plate::HOLD,
            }),
            _ => serde_json::json!({
                "inPeak": r::room::IN_PEAK,
                "outPeak": r::room::OUT_PEAK,
                "inClip": r::room::IN_CLIP,
                "outClip": r::room::OUT_CLIP,
                "rt60": r::room::RT60,
            }),
        }
    }

    /// The fixture as it should be now.
    fn fixture_now() -> serde_json::Value {
        let mut out = serde_json::Map::new();
        for type_id in FACED {
            let device = stock_device(type_id).expect("on the roster");
            let panel = crate::panel::device_panel(&device, 48_000).expect("a panel");
            out.insert(
                type_id.to_owned(),
                serde_json::json!({
                    "params": serde_json::to_value(&panel.params).expect("serialised"),
                    "readings": readings_of(type_id),
                }),
            );
        }
        serde_json::Value::Object(out)
    }

    /// ⚠ Writes the fixture. Run by hand when a device's controls or readings change:
    /// `cargo test -p wavelyne-app --lib m13bview::tests::write_the_faces_fixture -- --ignored`.
    #[test]
    #[ignore = "writes the faces' fixture"]
    fn write_the_faces_fixture() {
        let text = serde_json::to_string_pretty(&fixture_now()).expect("serialised");
        std::fs::write(fixture_path(), format!("{text}\n")).expect("written");
    }

    /// ⛔ The faces' fixture is the roster's: each device's controls, in order, and its
    /// readings' places — so the faces' tests that every control is reachable test the controls
    /// the device has, and every reading is read from its own place.
    #[test]
    fn the_faces_fixture_is_the_rosters() {
        let text = std::fs::read_to_string(fixture_path()).expect("the fixture");
        let held: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(
            rounded(&held),
            rounded(&fixture_now()),
            "a device's controls or readings moved: write the fixture again"
        );
    }

    /// ⚠ `value` with every real rounded to nine places: JSON's text of a float reads back a
    /// unit in the last place away, which is no change to a control.
    fn rounded(value: &serde_json::Value) -> serde_json::Value {
        use serde_json::Value;
        match value {
            Value::Number(number) if number.is_f64() => {
                let real = number.as_f64().unwrap_or(f64::NAN);
                serde_json::json!((real * 1e9).round() / 1e9)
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
