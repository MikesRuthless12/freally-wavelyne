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

use wavelyne_dsp::devices::{
    time_picture, Bands, Picture, PictureKind, FINE_S, SPLITS_HZ, STEP_S,
};
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{DeviceKind, Track};

use crate::panel::CurvePoint;
use crate::plugins::device_in;

/// ⛔ **The devices the picture was built for**: the time and space family, whose answer to a
/// hit is their whole character. ⚠ Not the gate: [`draws_time`] is.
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

/// ⛔⛔ **Whether `type_id` can be drawn by its own answer to a hit** — TASK-990 to 992 (the
/// owner, 2026-11-16: *"make all my plugins look that good for the ui card and the main ui"*):
/// **every stock audio effect.** Sound goes in and sound comes out of each, so each can be sent
/// one hit and measured — the picture it can ALWAYS draw, from its stored controls.
///
/// ▶ **Which picture a card draws is one rule, the page's** (`look/registry.ts`): an instrument
/// its note (`crate::noteview`); an audio effect the picture it declares where its engine
/// answers one — a curve, a transfer, its levels (`crate::shapeview`) — **else its hit**. So a
/// device whose declared picture is live (a scope, a stereo field, a spectrum: nothing to show on
/// a card, or on a face while nothing plays), one that declares none (Wavelyne Utility), and
/// one whose declared picture its engine cannot answer alone (Wavelyne Ducker's levels need a
/// key; an amp's curve is not its engine's) all still draw. The time devices the picture was
/// built for ([`TIME_DEVICES`]) are simply the ones whose hit says the most.
#[must_use]
pub fn draws_time(type_id: &str) -> bool {
    wavelyne_dsp::registry::find(type_id)
        .is_some_and(|spec| spec.domain == wavelyne_dsp::device::Domain::Audio)
}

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

/// ⛔⛔ **How a device's answer to a hit is best drawn** — the engine's word
/// (`wavelyne_dsp::devices::PictureKind`), so no face works it out a second way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum TimeKind {
    /// Discrete repeats: a delay's time line.
    Echoes,
    /// Energy that rings on: its three bands over time.
    Tail,
    /// Over in a blink: what it does at each frequency (`TimeView::response`).
    Response,
}

/// ⛔⛔ **A device's own answer to a hit, as its face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TimeView {
    /// ⛔ How the answer is best drawn.
    pub kind: TimeKind,
    /// How long the answer rings, seconds — its latency left out.
    pub rings_s: f32,
    /// ⛔ **What a short answer does at each frequency**, dB re the hit, on the axis every curve
    /// in the product is drawn on — a phaser's notches, a flanger's comb, a gain's level. Empty
    /// unless `kind` is `response`.
    pub response: Vec<CurvePoint>,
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
        kind: match picture.kind {
            PictureKind::Echoes => TimeKind::Echoes,
            PictureKind::Tail => TimeKind::Tail,
            PictureKind::Response => TimeKind::Response,
        },
        rings_s: picture.rings_s as f32,
        response: picture
            .response
            .iter()
            .map(|(hz, db)| CurvePoint { hz: *hz, db: *db })
            .collect(),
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

/// ⛔ **`device`'s type and stored controls, if it is a stock audio effect** — what the lock is
/// held for: a copy, nothing built. `Ok(None)` for an instrument, a note device or a hosted
/// plugin.
///
/// # Errors
///
/// The sentence that says the device is not on the track.
pub fn time_params(track: &Track, device: DeviceId) -> Result<Option<(String, Vec<f64>)>, String> {
    let held = device_in(track, device)?;
    Ok(match &held.kind {
        DeviceKind::Stock { type_id } if draws_time(type_id) => {
            Some((type_id.clone(), held.params.clone()))
        }
        _ => None,
    })
}

/// ⛔⛔ **The audio effect `type_id` with `params` its stored controls, drawn at `tempo_bpm`** —
/// the device built and sent a hit. ⚠ Off the session's lock: it allocates a device and renders
/// seconds of sound. `None` for a device that is no audio effect, or that this build declares
/// and does not make yet.
#[must_use]
pub fn time_view_of(type_id: &str, params: &[f64], tempo_bpm: f64) -> Option<TimeView> {
    if !draws_time(type_id) {
        return None;
    }
    time_picture(type_id, params, tempo_bpm).map(|picture| view_of(&picture, tempo_bpm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_project::track::TrackKind;

    /// ⛔ A delay on a track is drawn, and so is any audio effect (an EQ answers a hit too); an
    /// instrument is not (its card draws its note); another track's id is refused.
    #[test]
    fn an_audio_effect_is_drawn_and_an_instrument_is_not() {
        let mut track = Track::new(TrackKind::Midi, "Keys");
        let delay = stock_device("delay").expect("on the roster");
        let delay_id = delay.id;
        let eq = stock_device("eq").expect("on the roster");
        let eq_id = eq.id;
        let synth = stock_device("modelled_synth").expect("on the roster");
        let synth_id = synth.id;
        track.chain.devices.push(synth);
        track.chain.devices.push(delay);
        track.chain.devices.push(eq);
        let (type_id, params) = time_params(&track, delay_id)
            .expect("on the track")
            .expect("an audio effect");
        assert_eq!(type_id, "delay");
        let view = time_view_of(&type_id, &params, 120.0).expect("drawn");
        assert_eq!(view.coarse.len(), 2);
        assert_eq!(view.fine.len(), 2);
        assert!(!view.echoes.is_empty(), "a delay at its defaults echoes");
        assert!(view.echoes.iter().all(|echo| echo.bands_db.len() == 3));
        // ⚠ Only the echo devices answer echoes: an EQ's hit is its ringing, nothing repeated.
        let (eq_type, eq_params) = time_params(&track, eq_id)
            .expect("on the track")
            .expect("an audio effect");
        let ring = time_view_of(&eq_type, &eq_params, 120.0).expect("drawn");
        assert!(ring.echoes.is_empty() && ring.early.is_empty());
        assert!(ring.span_s > 0.0);
        assert_eq!(time_params(&track, synth_id).expect("on the track"), None);
        assert!(time_view_of("modelled_synth", &[], 120.0).is_none());
        assert!(time_params(&track, DeviceId::new()).is_err());
    }

    /// ⛔ **What a stock device's card draws at its defaults** — the page's one rule
    /// (`look/pictureRule.ts`), said here for the roster so the page's tests hold every device to
    /// it: an instrument its note; an audio effect the picture it declares where its engine
    /// answers one, else its hit; a note device what it does to a played phrase (TASK-679L); a
    /// device this build does not make, none.
    fn picture_of(
        spec: &wavelyne_dsp::device::DeviceSpec,
        device: &wavelyne_project::track::Device,
    ) -> &'static str {
        use wavelyne_dsp::device::Domain;
        match spec.domain {
            Domain::Instrument => "note",
            Domain::Note => {
                if crate::phraseview::phrase_view_of(spec.type_id, &device.params, 120.0).is_some()
                {
                    "phrase"
                } else {
                    "none"
                }
            }
            Domain::Audio => {
                if wavelyne_dsp::registry::build(spec.type_id, 48_000.0, 512).is_none() {
                    "none"
                } else if crate::shapeview::shape_view_of(device, 48_000)
                    .is_some_and(|shape| shape.drawn)
                {
                    "shape"
                } else {
                    "time"
                }
            }
        }
    }

    /// The look samples' test fixture: each device's panel controls at their defaults, as the
    /// page receives them, its picture at its defaults, and where the delay's readings sit
    /// (`src/components/devices/look/look.fixture.json`).
    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/look/look.fixture.json")
    }

    /// ⛔ The look's roster (`src/components/devices/look/roster.json`): every stock device as
    /// the page's tests meet it — its type, name, domain, the picture and the headline it
    /// declares, whether this build makes it, and its controls at their defaults exactly as its
    /// panel hands them over. So a layout is held to every device's own controls, and a face is
    /// drawn in a test from what the app would draw it from.
    fn roster_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/look/roster.json")
    }

    /// The roster as it should be now, by device type (the registry's order kept in `order`).
    fn roster_now() -> serde_json::Value {
        let mut devices = serde_json::Map::new();
        let mut order = Vec::new();
        for spec in wavelyne_dsp::registry::ALL {
            let Some(device) = stock_device(spec.type_id) else {
                continue;
            };
            let Some(panel) = crate::panel::device_panel(&device, 48_000) else {
                continue;
            };
            order.push(serde_json::Value::String(spec.type_id.to_owned()));
            devices.insert(
                spec.type_id.to_owned(),
                serde_json::json!({
                    "name": spec.name,
                    "domain": crate::plugins::domain_name(match spec.domain {
                        wavelyne_dsp::device::Domain::Note => wavelyne_project::track::Domain::Note,
                        wavelyne_dsp::device::Domain::Instrument => {
                            wavelyne_project::track::Domain::Instrument
                        }
                        wavelyne_dsp::device::Domain::Audio => wavelyne_project::track::Domain::Audio,
                    }),
                    "face": serde_json::to_value(spec.face).expect("serialised"),
                    "built": wavelyne_dsp::registry::build(spec.type_id, 48_000.0, 512).is_some(),
                    "picture": picture_of(spec, &device),
                    // ⛔ The controls its rack card carries (`plugins::card`): the page holds
                    // each to its face's main row, so a card is its face in small.
                    "card": crate::plugins::card(
                        &device,
                        &wavelyne_host::scan::PluginIndex::default(),
                        48_000,
                    )
                    .knobs
                    .iter()
                    .map(|knob| knob.param.id.clone())
                    .collect::<Vec<_>>(),
                    "params": serde_json::to_value(&panel.params).expect("serialised"),
                }),
            );
        }
        serde_json::json!({ "order": order, "devices": devices })
    }

    /// ⚠ Writes the roster. Run by hand when a device joins, leaves or changes its controls:
    /// `cargo test -p wavelyne-app --lib lookview::tests::write_the_look_roster -- --ignored`.
    #[test]
    #[ignore = "writes the look's roster"]
    fn write_the_look_roster() {
        let text = serde_json::to_string(&rounded(&roster_now())).expect("serialised");
        std::fs::write(roster_path(), format!("{text}\n")).expect("written");
    }

    /// ⛔ The look's roster is the registry's: every device, and every control of each, in order.
    #[test]
    fn the_look_roster_is_the_registrys() {
        let text = std::fs::read_to_string(roster_path()).expect("the roster");
        let held = rounded(&serde_json::from_str::<serde_json::Value>(&text).expect("JSON"));
        let now = rounded(&roster_now());
        assert_eq!(
            held["order"], now["order"],
            "a device joined or left the roster: write the look's roster again"
        );
        for type_id in now["order"].as_array().expect("a list") {
            let type_id = type_id.as_str().expect("a type");
            assert_eq!(
                held["devices"][type_id], now["devices"][type_id],
                "{type_id} changed: write the look's roster again"
            );
        }
    }

    /// ⚠ Writes the gallery (`scratch/look-preview/gallery.json`, never committed): every stock
    /// device's panel, card and pictures at its defaults, for the preview page that photographs
    /// each face and card for the owner without a release build.
    /// `cargo test -p wavelyne-app --lib lookview::tests::write_the_look_gallery -- --ignored`.
    #[test]
    #[ignore = "writes the preview page's gallery"]
    fn write_the_look_gallery() {
        let index = wavelyne_host::scan::PluginIndex::default();
        let mut devices = serde_json::Map::new();
        for spec in wavelyne_dsp::registry::ALL {
            let Some(device) = stock_device(spec.type_id) else {
                continue;
            };
            let Some(panel) = crate::panel::device_panel(&device, 48_000) else {
                continue;
            };
            let card = crate::plugins::card(&device, &index, 48_000);
            let time = time_view_of(spec.type_id, &device.params, 120.0);
            let shape = crate::shapeview::shape_view_of(&device, 48_000);
            let note = crate::noteview::NoteAsk::of(&device, Vec::new())
                .map(|ask| crate::noteview::note_view_of(&ask));
            let phrase = crate::phraseview::phrase_view_of(spec.type_id, &device.params, 120.0);
            devices.insert(
                spec.type_id.to_owned(),
                rounded(&serde_json::json!({
                    "panel": serde_json::to_value(&panel).expect("serialised"),
                    "card": serde_json::to_value(&card).expect("serialised"),
                    "time": serde_json::to_value(&time).expect("serialised"),
                    "shape": serde_json::to_value(&shape).expect("serialised"),
                    "note": serde_json::to_value(&note).expect("serialised"),
                    "phrase": serde_json::to_value(&phrase).expect("serialised"),
                })),
            );
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scratch/look-preview/gallery.json");
        let text = serde_json::to_string(&serde_json::Value::Object(devices)).expect("serialised");
        std::fs::write(path, text).expect("written");
    }

    /// ⛔ Every audio effect this build makes answers a picture from its stored controls: the
    /// one it declares where its engine answers one, else its own answer to a hit — and EVERY
    /// one answers its hit, whatever it declares. A card that could ask for nothing is the
    /// empty body the owner sent back.
    #[test]
    fn every_audio_effect_answers_a_picture() {
        use wavelyne_dsp::device::Domain;
        let (mut shaped, mut hit) = (0, 0);
        for spec in wavelyne_dsp::registry::ALL
            .iter()
            .filter(|spec| spec.domain == Domain::Audio)
        {
            let Some(device) = stock_device(spec.type_id) else {
                continue;
            };
            // ⚠ A device this build declares and does not make yet has nothing to answer with.
            if wavelyne_dsp::registry::build(spec.type_id, 48_000.0, 512).is_none() {
                assert_eq!(picture_of(spec, &device), "none", "{}", spec.type_id);
                continue;
            }
            assert!(draws_time(spec.type_id), "{}", spec.type_id);
            let view = time_view_of(spec.type_id, &device.params, 120.0)
                .unwrap_or_else(|| panic!("{} did not answer its hit", spec.type_id));
            assert!(view.span_s > 0.0, "{}", spec.type_id);
            for side in view.coarse.iter().chain(&view.fine) {
                for band in [&side.low, &side.mid, &side.high] {
                    assert!(
                        band.iter().all(|level| level.is_finite()),
                        "{}",
                        spec.type_id
                    );
                }
            }
            match picture_of(spec, &device) {
                "shape" => shaped += 1,
                "time" => hit += 1,
                other => panic!("{} draws {other}", spec.type_id),
            }
        }
        // ⚠ Both halves of the rule are in use: a rule that sent every device one way would
        // pass the loop above and be the wrong rule.
        assert!(
            shaped > 10 && hit > 10,
            "{shaped} draw their shape, {hit} their hit"
        );
        // ⛔ And no device of another kind is sent a hit.
        for spec in wavelyne_dsp::registry::ALL
            .iter()
            .filter(|spec| spec.domain != Domain::Audio)
        {
            assert!(!draws_time(spec.type_id), "{}", spec.type_id);
        }
    }

    /// The notes the fixture carries: its key, and the factory instrument drawn.
    const NOTES: [(&str, &str); 2] = [("piano", "Grand Piano"), ("pad", "Warm Pad")];

    /// The declared pictures the fixture carries, by device.
    const SHAPES: [&str; 5] = ["cabinet", "filter", "drive", "compressor", "ducker"];

    /// The answers to a hit the fixture carries, by device.
    const HITS: [&str; 5] = ["ducker", "phaser", "flanger", "tape_echo", "spring"];

    /// The note devices' answers to the phrase the fixture carries (TASK-679L): one that turns a
    /// chord into a run, one that grows chords, one that moves notes onto a scale, one that
    /// repeats, one that changes only how hard.
    const PHRASES: [&str; 5] = [
        "arpeggiator",
        "chord_builder",
        "scale",
        "note_echo",
        "velocity",
    ];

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
        // ⛔ The pictures an effect declares, as its card draws them (`crate::shapeview`): a
        // curve that boosts and cuts, a filter's skirt, a transfer, a level curve — and one
        // whose declared picture has nothing to draw.
        let mut shapes = serde_json::Map::new();
        for type_id in SHAPES {
            let device = stock_device(type_id).expect("on the roster");
            let shape = crate::shapeview::shape_view_of(&device, 48_000).expect("a panel");
            shapes.insert(
                type_id.to_owned(),
                serde_json::to_value(&shape).expect("serialised"),
            );
        }
        out.insert("shape".to_owned(), serde_json::Value::Object(shapes));
        // ⛔ Any effect's answer to a hit, one of each kind the engine names: a device over in
        // a blink (its spectrum), two with notches or a comb in it, one that repeats, one that
        // rings on.
        let mut hits = serde_json::Map::new();
        for type_id in HITS {
            let device = stock_device(type_id).expect("on the roster");
            let view = time_view_of(type_id, &device.params, 120.0).expect("drawn");
            hits.insert(
                type_id.to_owned(),
                serde_json::to_value(&view).expect("serialised"),
            );
        }
        out.insert("hit".to_owned(), serde_json::Value::Object(hits));
        let mut phrases = serde_json::Map::new();
        for type_id in PHRASES {
            let device = stock_device(type_id).expect("on the roster");
            let view = crate::phraseview::phrase_view_of(type_id, &device.params, 120.0)
                .expect("a note device");
            phrases.insert(
                type_id.to_owned(),
                serde_json::to_value(&view).expect("serialised"),
            );
        }
        out.insert("phrase".to_owned(), serde_json::Value::Object(phrases));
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
        for (section, devices) in [
            ("shape", &SHAPES[..]),
            ("hit", &HITS[..]),
            ("phrase", &PHRASES[..]),
        ] {
            for type_id in devices {
                let mut worst = 0.0_f64;
                assert!(
                    close(
                        &held[section][*type_id],
                        &now[section][*type_id],
                        &mut worst
                    ),
                    "{type_id}'s {section} changed shape: write the fixture again"
                );
                assert!(
                    worst <= 0.5,
                    "{type_id}'s {section} moved by {worst}: write the fixture again"
                );
            }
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
