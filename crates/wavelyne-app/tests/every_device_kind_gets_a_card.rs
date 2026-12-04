//! ⛔⛔ **A CARD PER DEVICE, PER LANE — AND THE EFFECTS GET ONE TOO.**
//!
//! ▶ Two owner instructions, 2026-09-02:
//!
//! - *"the UI cards should read and persist per arrangement view lane, so that
//!   way you can have 3 plugins on vocals, 2 on drums, etc."*
//! - *"the audio/midi effects should have their own UI cards as well, don't you
//!   think?"*
//!
//! ⚠ **Both of these look true from the front end and neither was proved.** The
//! rack draws whatever `rack_view` hands it for whichever track is selected, so
//! a bug where two tracks shared a chain, or where an effect came back with no
//! controls, would draw perfectly and be wrong. These read the model.
//!
//! ⛔ **And the third assertion is the one that would actually have shipped
//! broken**: a hosted plugin must come back with **no** knobs of ours. Its
//! parameters are the vendor's and its window is the vendor's, and drawing our
//! own over them is a second opinion about the plugin's state.

use wavelyne_app::plugins::card;
use wavelyne_host::scan::PluginIndex;
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// One of Wavelyne's own, with no parameters written — which is what a device a
/// producer has just dropped on a lane actually is.
fn stock(type_id: &str, domain: Domain) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain,
        enabled: true,
        params: Vec::new(),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    }
}

#[test]
fn an_audio_effect_gets_a_card_with_its_own_knobs_on_it() {
    // ⛔ Owner: *"the audio/midi effects should have their own UI cards as
    // well"*. ⚠ `Wavelyne EQ` is the EQ — the first device in AM-B1 — and its
    // panel order puts its headline controls first, which is why "the first four
    // continuous controls" is the specification's own opinion rather than an
    // arbitrary slice.
    let index = PluginIndex::default();
    let built = card(&stock("eq", Domain::Audio), &index, 48_000);

    assert_eq!(built.badge, "STOCK");
    assert_eq!(built.domain, "audio");
    assert!(
        !built.knobs.is_empty(),
        "an audio effect came back with no knobs — the card would draw a name \
         and nothing to turn"
    );
    assert!(
        built.knobs.len() <= 4,
        "a card carrying {} controls is the panel, not a card",
        built.knobs.len()
    );
    // ⚠ **Every knob has a range to move through.** A control whose min equals
    // its max draws as a knob that cannot turn, which is worse than no knob.
    for knob in &built.knobs {
        assert!(
            knob.param.max > knob.param.min,
            "{} has no range: {} to {}",
            knob.param.id,
            knob.param.min,
            knob.param.max
        );
        assert!(
            !knob.param.label_key.is_empty(),
            "{} has no locale key",
            knob.param.id
        );
        // ⛔ **And it carries the DEVICE's index, not the card's.**
        assert!(
            knob.at != u32::MAX,
            "{} lost its parameter index",
            knob.param.id
        );
    }
}

#[test]
fn a_note_device_gets_one_too() {
    // ⛔ The other half of the same instruction. `Wavelyne Arpeggiator` is the arpeggiator.
    let index = PluginIndex::default();
    let built = card(&stock("arpeggiator", Domain::Note), &index, 48_000);
    assert_eq!(built.domain, "note");
    assert!(
        !built.knobs.is_empty(),
        "a note device came back with no knobs"
    );
}

#[test]
fn a_factory_instrument_gets_one_too() {
    // ⚠ All 248 route through `Wavelyne Modelled Synth`'s spec, so one is the whole set.
    let index = PluginIndex::default();
    let built = card(&stock("factory.cello", Domain::Instrument), &index, 48_000);
    assert_eq!(built.domain, "instrument");
    assert!(!built.knobs.is_empty(), "an instrument came back with none");
}

#[test]
fn no_knobs_of_ours_on_somebody_elses_plugin() {
    // ⛔⛔ **THE ONE THAT WOULD HAVE SHIPPED BROKEN.** A VST3's parameters are
    // the vendor's, and its window is the vendor's. Knobs of ours over them
    // would be a second opinion about the plugin's state — the same reason
    // `Open` sends a hosted plugin to its own window rather than a panel.
    let index = PluginIndex::default();
    let hosted = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Vst3 {
            identity: PluginIdentity {
                uid: "example-uid".to_owned(),
                name: "Example Reverb".to_owned(),
                vendor: "Example".to_owned(),
                version: "1.0.0".to_owned(),
            },
        },
        domain: Domain::Audio,
        enabled: true,
        params: Vec::new(),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    let built = card(&hosted, &index, 48_000);
    assert_eq!(built.badge, "VST3");
    assert!(
        built.knobs.is_empty(),
        "we drew {} knobs over somebody else's plugin",
        built.knobs.len()
    );
}

#[test]
fn a_knob_reads_the_value_the_device_actually_has() {
    // ⚠ **Not the spec's default.** A card that always drew defaults would look
    // right on a fresh device and lie about every one a producer had touched —
    // and nothing about it would look wrong.
    //
    // ⛔⛔ **AND IT WRITES THROUGH THE DEVICE'S OWN INDEX**, which is the bug
    // this test found the first time it ran. `Wavelyne EQ`'s panel opens with a
    // *choice*, so its first knob is at index 1 — and the first draft of the
    // card used each knob's position on the card as the parameter index. Every
    // knob moved the parameter above the one it was labelled with.
    let index = PluginIndex::default();
    let mut tweaked = stock("eq", Domain::Audio);
    let fresh = card(&tweaked, &index, 48_000);
    let first = fresh.knobs.first().expect("no knobs").clone();

    // Move that control — at ITS index — to the far end of its own range.
    let at = first.at as usize;
    let mut params = vec![0.0; at + 1];
    params[at] = first.param.max;
    tweaked.params = params;

    let after = card(&tweaked, &index, 48_000);
    let moved = after.knobs.first().expect("no knobs");

    assert_eq!(moved.at, first.at, "the knob moved to a different index");
    assert!(
        (moved.param.value - first.param.max).abs() < f64::EPSILON,
        "the card drew {} where the device holds {}",
        moved.param.value,
        first.param.max
    );
    assert!(
        (moved.param.travel - first.param.travel).abs() > f64::EPSILON,
        "the knob's position did not follow its value"
    );
}

#[test]
fn a_headline_knob_its_device_cannot_hear_is_drawn_idle_on_the_card() {
    // ⛔⛔ The owner's rule: no control may be dead — on a rack card as on the panel. A card is
    // never built (a rack of twelve would pay for twelve builds on every refresh), so the
    // registry answers from the settings: Wavelyne Cabinet's Port Tune does nothing in its
    // closed box, and its own-box knobs do nothing once a cabinet is chosen.
    let index = PluginIndex::default();
    let idle = |device: &Device, id: &str| {
        card(device, &index, 48_000)
            .knobs
            .iter()
            .find(|knob| knob.param.id == id)
            .map(|knob| knob.param.idle_key.clone())
            .expect("a headline knob")
    };
    let mut cabinet = stock("cabinet", Domain::Audio);
    assert!(
        idle(&cabinet, "port_tune").is_some(),
        "Port Tune is live in a closed box"
    );
    assert_eq!(
        idle(&cabinet, "driver_size"),
        None,
        "the Custom box hears its driver"
    );
    let spec = wavelyne_dsp::registry::find("cabinet").expect("in the roster");
    let chosen = spec.index_of("cabinet").expect("a Cabinet control");
    cabinet.params = spec.defaults();
    cabinet.params[chosen] = 12.0;
    assert!(
        idle(&cabinet, "driver_size").is_some(),
        "a chosen cabinet's own driver ignores the knob"
    );
}

#[test]
fn each_lane_keeps_its_own_cards_and_the_file_remembers_them() {
    // ⛔⛔ **THE OWNER'S INSTRUCTION OF 2026-09-02**, in full: *"the UI cards
    // should read and persist per arrangement view lane, so that way you can
    // have 3 plugins on vocals, 2 on drums, etc."*
    //
    // ⚠ **This looks true from the front end and was never proved.** The rack
    // asks `rack()` for whichever track is selected, so two tracks sharing a
    // chain — or a chain that did not survive a save — would draw perfectly and
    // be wrong. This reads the model and then reads the file.
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::ops;
    use wavelyne_project::project::Project;
    use wavelyne_project::track::{Track, TrackKind};

    let mut project = Project::new(AuthorId::new(), "Two lanes", 0);

    let mut vocals = Track::new(TrackKind::Audio, "Vocals");
    // Three on vocals, exactly as the instruction says.
    vocals.chain.devices = vec![
        stock("eq", Domain::Audio),
        stock("compressor", Domain::Audio),
        stock("reverb", Domain::Audio),
    ];
    let vocals_id = vocals.id;

    let mut drums = Track::new(TrackKind::Midi, "Drums");
    // Two on drums.
    drums.chain.devices = vec![
        stock("factory.acoustickick", Domain::Instrument),
        stock("channel_strip", Domain::Audio),
    ];
    let drums_id = drums.id;

    // ⚠ **Committed as gestures**, not pushed — a track that reached the model
    // any other way would not exercise the path a producer's does.
    project
        .commit(ops::add_track(vocals), 1)
        .expect("adding Vocals was refused");
    project
        .commit(ops::add_track(drums), 2)
        .expect("adding Drums was refused");

    let index = PluginIndex::default();

    // ⛔ **Each lane answers with its own**, and the counts are the owner's.
    let on_vocals = wavelyne_app::plugins::rack(&project, vocals_id, &index, 48_000);
    let on_drums = wavelyne_app::plugins::rack(&project, drums_id, &index, 48_000);
    assert_eq!(on_vocals.cards.len(), 3, "vocals lost a device");
    assert_eq!(on_drums.cards.len(), 2, "drums lost a device");
    assert_eq!(on_vocals.track, Some(vocals_id));
    assert_eq!(on_drums.track, Some(drums_id));

    // ⚠ **And they are DIFFERENT devices**, not one chain drawn twice. A shared
    // chain would produce the right counts here only by accident, so the ids are
    // compared rather than the lengths alone.
    for card in &on_vocals.cards {
        assert!(
            !on_drums.cards.iter().any(|other| other.id == card.id),
            "{} is on both lanes — the chains are shared",
            card.name
        );
    }

    // ⛔ **And the file remembers.** A rack that was right in memory and empty
    // after a reopen is the failure a producer only finds tomorrow.
    let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let reopened = wavelyne_project::file::from_bytes(&bytes).expect("the project did not reopen");

    let after_vocals = wavelyne_app::plugins::rack(&reopened.project, vocals_id, &index, 48_000);
    let after_drums = wavelyne_app::plugins::rack(&reopened.project, drums_id, &index, 48_000);
    assert_eq!(
        after_vocals.cards.len(),
        3,
        "vocals lost a device on reopen"
    );
    assert_eq!(after_drums.cards.len(), 2, "drums lost a device on reopen");

    // ⚠ And each card still knows what it is, which is what makes it reloadable.
    let names: Vec<&str> = after_vocals
        .cards
        .iter()
        .map(|card| card.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Wavelyne EQ", "Wavelyne Compressor", "Wavelyne Reverb"],
        "order or identity moved"
    );
}
