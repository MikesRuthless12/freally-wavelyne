//! ⛔⛔ **HANDSCORE'S LISTENING, ANSWERED FROM WAVELYNE'S OWN INPUT** — TASK-405 (PRD FR-115).
//!
//! Handscore's seven `listen_*` commands and Wavelyne's `listen_monitor`, through the shipped
//! bridge, over an engine of the test's own: its `Controls` (and the listening tap in them),
//! `engine::render_block` given the input a device's callback would drain into it — Phase MR's
//! dummy backend does not exist yet, and this is the seam it will feed — and the real listening
//! worker on its own thread. Every signal here is synthesized; nothing is recorded.
//!
//! - **The input**: the device Wavelyne has open, its lanes as mono inputs and stereo pairs; a
//!   device with no input answers none and names the device that needs one (PRD § 8.12).
//! - **The tuner** hears a 440 Hz tone on the lane chosen, against the A4 chosen.
//! - **A lesson hears its notes**, through the lessons' ears, on the song's ticks.
//! - **The calibration** loops the tap's own clicks back into the input and keeps the latency
//!   for that input alone.
//! - **Who may take the input**: a lesson's is never closed nor taken by the Listen dialog; a
//!   page that stops asking has it closed by the watchdog.
//! - **The Monitor switch** is remembered per course and never routes a producer's project.
//! - **The names are the page's**: every field `src/score/lib/bridge-types.ts` binds is sent.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wavelyne_app::score::listen::{InputInfo, LessonEars, Listening, Purpose};
use wavelyne_app::score::{Bridge, Ears};
use wavelyne_app::session::Session;
use wavelyne_audio::click::Metronome;
use wavelyne_audio::engine::{render_block, Block, Controls, Observed};
use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};
use wavelyne_audio::taps::Taps;
use wavelyne_audio::transport::{Timing, Transport};
use wavelyne_project::template::Template;
use wavelyne_project::AuthorId;
use wavelyne_score::listen::{Detected, ListenKind};
use serde_json::{json, Value};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

const RATE: f32 = 48_000.0;
const FRAMES: usize = 480;
const DEVICE: &str = "Test Interface (2 in)";

/// An engine of the test's own: the callback's state, and the controls the bridge hears.
struct Engine {
    controls: Arc<Controls>,
    audio: AudioSide<RenderPlan>,
    timing: AudioSide<Timing>,
    _plans: Scheduler<RenderPlan>,
    _timings: Scheduler<Timing>,
    transport: Transport,
    meters: Meters,
    click: Metronome,
}

impl Engine {
    fn new() -> Self {
        let (plans, audio) = schedule::channel();
        let (timings, timing) = schedule::channel();
        Self {
            controls: Arc::new(Controls::default()),
            audio,
            timing,
            _plans: plans,
            _timings: timings,
            transport: Transport::new(48_000),
            meters: Meters::new(2),
            click: Metronome::new(),
        }
    }

    /// One block, `input` interleaved over `channels`: the output back (stereo).
    fn block(&mut self, input: &[f32], channels: u16) -> Vec<f32> {
        let mut output = vec![0.0_f32; FRAMES * 2];
        render_block(
            &mut self.audio,
            &mut self.timing,
            &mut self.transport,
            &self.controls,
            &self.meters,
            &Taps::none(),
            Block {
                input,
                input_channels: channels,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut self.click,
        );
        output
    }
}

/// A device with `channels` inputs, as `src-tauri`'s health would say.
fn host(channels: u16) -> impl Fn() -> InputInfo + Send + Sync + 'static {
    move || InputInfo {
        device: (channels > 0).then(|| DEVICE.to_owned()),
        channels,
        rate: 48_000,
        output: Some(DEVICE.to_owned()),
    }
}

fn session() -> Session {
    Session::new(AuthorId::new(), &Template::factory(), 0, None)
}

/// The shipped bridge, listening to `listening`.
fn bridge(listening: &Arc<Listening>) -> Bridge {
    Bridge::shipped().with_listen(Arc::clone(listening))
}

fn reply(bridge: &Bridge, session: &mut Session, command: &str, args: Value) -> Value {
    let body = json!({ "id": 7, "command": command, "args": args }).to_string();
    let answer = bridge.handle(body.as_bytes(), session, &Observed::default(), 1);
    serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"))
}

fn call(bridge: &Bridge, session: &mut Session, command: &str, args: Value) -> Value {
    let reply = reply(bridge, session, command, args);
    assert!(
        reply.get("error").is_none(),
        "{command} was refused: {reply}"
    );
    reply["ok"].clone()
}

fn refused(bridge: &Bridge, session: &mut Session, command: &str, args: Value) -> Value {
    let reply = reply(bridge, session, command, args.clone());
    assert!(
        reply.get("ok").is_none(),
        "{command} {args} should be refused: {reply}"
    );
    reply["error"].clone()
}

/// A tone at `hz` on lane 0 of a two-lane input, block `n` of it.
fn tone_block(hz: f64, n: usize, level: f32) -> Vec<f32> {
    (0..FRAMES)
        .flat_map(|i| {
            let t = (n * FRAMES + i) as f64 / f64::from(RATE);
            #[allow(clippy::cast_possible_truncation)]
            let s = ((std::f64::consts::TAU * hz * t).sin() as f32) * level;
            [s, 0.0]
        })
        .collect()
}

/// Blocks played and the worker given time, until `done` says so (or five seconds pass).
fn until(
    engine: &mut Engine,
    mut input: impl FnMut(usize) -> Vec<f32>,
    mut done: impl FnMut() -> bool,
) -> bool {
    let start = Instant::now();
    let mut n = 0;
    while start.elapsed() < Duration::from_secs(10) {
        for _ in 0..4 {
            let block = input(n);
            engine.block(&block, 2);
            n += 1;
        }
        std::thread::sleep(Duration::from_millis(4));
        if done() {
            return true;
        }
    }
    false
}

#[test]
fn the_input_is_closed_until_something_opens_it_and_lists_its_lanes() {
    let engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let bridge = bridge(&listening);
    let mut session = session();
    let status = call(&bridge, &mut session, "listen_status", Value::Null);
    assert_eq!(status["open"], false, "{status}");
    assert_eq!(status["latencyMs"], Value::Null);
    let devices = call(&bridge, &mut session, "listen_devices", Value::Null);
    assert_eq!(devices["sidechain"], false);
    assert_eq!(
        devices["devices"],
        json!([{ "name": DEVICE, "channels": 2, "default": true }])
    );
    assert_eq!(
        devices["inputs"],
        json!([
            { "channel": 1, "pair": false },
            { "channel": 1, "pair": true },
            { "channel": 2, "pair": false },
        ]),
        "every lane, and each stereo pair"
    );
    assert_eq!(devices["settings"]["device"], DEVICE);
    assert_eq!(devices["needsInput"], false);
    assert!(
        !engine.controls.listen.is_open(),
        "listing never opens the input"
    );
}

/// PRD § 8.12's error state: a device with no input names the device that needs one, and a
/// lesson that would listen is told why.
#[test]
fn a_device_with_no_input_names_the_device_that_needs_one() {
    let engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(0), None));
    let bridge = bridge(&listening);
    let mut session = session();
    let devices = call(&bridge, &mut session, "listen_devices", Value::Null);
    assert_eq!(devices["devices"], json!([]));
    assert_eq!(devices["needsInput"], true);
    assert_eq!(devices["output"], DEVICE);
    let error = refused(
        &bridge,
        &mut session,
        "listen_open",
        json!({ "purpose": "tuner" }),
    );
    assert_eq!(error["key"], "listen.failed");
    assert_eq!(error["args"]["reason"], "no input device");
    assert_eq!(error["args"]["device"], DEVICE, "{error}");
    let mut ears = LessonEars::on(Arc::clone(&listening));
    let error = ears
        .open(ListenKind::Notes)
        .expect_err("no input: the run is on the keys");
    assert_eq!(error.key, "listen.failed");
    assert!(!engine.controls.listen.is_open());
}

/// FR-163: a 440 Hz tone on the lane chosen, through the tap and the worker — A, in tune; and
/// against an A4 of 442, flat.
#[test]
fn the_tuner_hears_a_tone_through_the_input() {
    let mut engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let bridge = bridge(&listening);
    let mut session = session();
    call(
        &bridge,
        &mut session,
        "listen_set",
        json!({ "channel": 1, "strings": "guitar" }),
    );
    let status = call(
        &bridge,
        &mut session,
        "listen_open",
        json!({ "purpose": "tuner" }),
    );
    assert_eq!(status["open"], true, "{status}");
    assert_eq!(status["purpose"], "tuner");
    assert_eq!(status["kind"], "tuner");
    assert_eq!(status["input"], format!("device:{DEVICE}#1@48000/0"));
    let mut tuner = Value::Null;
    let heard = until(
        &mut engine,
        |n| tone_block(440.0, n, 0.5),
        || {
            tuner = call(&bridge, &mut session, "listen_status", Value::Null)["tuner"].clone();
            tuner["midi"] == 69
        },
    );
    assert!(heard, "the tuner never heard the A: {tuner}");
    assert!(
        tuner["cents"].as_i64().is_some_and(|c| c.abs() <= 3),
        "{tuner}"
    );
    assert_eq!(
        tuner["string"]["midi"], 64,
        "the guitar's nearest open string: {tuner}"
    );
    let set = call(&bridge, &mut session, "listen_set", json!({ "a4": 442.0 }));
    assert_eq!(set["a4"], 442.0);
    let flat = until(
        &mut engine,
        |n| tone_block(440.0, n + 10_000, 0.5),
        || {
            tuner = call(&bridge, &mut session, "listen_status", Value::Null)["tuner"].clone();
            tuner["cents"]
                .as_i64()
                .is_some_and(|c| (-10..=-6).contains(&c))
        },
    );
    assert!(
        flat,
        "against A4 = 442 Hz a 440 Hz A reads 8 cents flat: {tuner}"
    );
    // The meter: the peak since the last ask, so a few blocks more first.
    for n in 0..8 {
        engine.block(&tone_block(440.0, n, 0.5), 2);
    }
    std::thread::sleep(Duration::from_millis(60));
    let status = call(&bridge, &mut session, "listen_status", Value::Null);
    assert!(
        status["peak"].as_f64().is_some_and(|p| p > 0.4),
        "the meter: {status}"
    );
    let closed = call(&bridge, &mut session, "listen_close", Value::Null);
    assert_eq!(closed["open"], false);
    assert!(
        !engine.controls.listen.is_open(),
        "the light is the tap's own open"
    );
}

/// One synthesized key: three partials under a 5 ms attack and a decay, `hz` its pitch.
fn key(hz: f64, at: usize) -> f32 {
    let t = at as f64 / f64::from(RATE);
    let attack = (t / 0.005).min(1.0);
    let decay = (-t / 0.6).exp();
    let tone: f64 = [(1.0, 1.0), (2.0, 0.5), (3.0, 0.25)]
        .iter()
        .map(|(k, a)| a * (std::f64::consts::TAU * hz * k * t).sin())
        .sum();
    #[allow(clippy::cast_possible_truncation)]
    let s = (0.3 * attack * decay * tone) as f32;
    s
}

/// FR-164: a lesson listening for notes hears C4, E4 and G4 played into the input, on the
/// song's ticks — through the lessons' ears, as the lesson run drains them.
#[test]
fn a_lesson_hears_its_notes_through_the_input() {
    let mut engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let mut ears = LessonEars::on(Arc::clone(&listening));
    ears.open(ListenKind::Notes)
        .expect("the input opens for a lesson");
    assert_eq!(listening.purpose(), Some(Purpose::Lesson));
    engine.transport.play();
    // Three keys, half a second each, from 0.25 s.
    let notes = [(0.25, 261.63, 60_u8), (0.75, 329.63, 64), (1.25, 392.0, 67)];
    let input = |n: usize| -> Vec<f32> {
        (0..FRAMES)
            .flat_map(|i| {
                let at = n * FRAMES + i;
                let s: f32 = notes
                    .iter()
                    .map(|&(from, hz, _)| {
                        let start = (from * f64::from(RATE)) as usize;
                        let end = start + (0.5 * f64::from(RATE)) as usize;
                        if (start..end).contains(&at) {
                            key(hz, at - start)
                        } else {
                            0.0
                        }
                    })
                    .sum();
                [s, 0.0]
            })
            .collect()
    };
    let mut heard = Vec::new();
    let all = until(&mut engine, input, || {
        ears.drain(0, &mut heard);
        heard
            .iter()
            .filter(|d| matches!(d.detected, Detected::Note { .. }))
            .count()
            >= 3
    });
    let pitches: Vec<(u8, Option<u32>)> = heard
        .iter()
        .filter_map(|d| match d.detected {
            Detected::Note { midi, .. } => Some((midi, d.tick)),
            _ => None,
        })
        .collect();
    assert!(all, "the three keys were not all heard: {pitches:?}");
    assert_eq!(
        pitches.iter().map(|p| p.0).collect::<Vec<_>>()[..3],
        [60, 64, 67],
        "{pitches:?}"
    );
    // ⚠ On the song's ticks (120 BPM: 960 a half second), less the estimated latency — each
    // within a sixteenth (240 ticks) of where it was played, in order.
    let latency = listening.latency_ms();
    for (k, &(from, _, _)) in notes.iter().enumerate() {
        let tick = pitches[k].1.expect("heard while the song played");
        let played = (from * 1_920.0) as i64;
        assert!(
            (i64::from(tick) - played).abs() <= 240,
            "the key at {from} s heard on tick {tick} (played on {played}, latency {latency} ms)"
        );
    }
    ears.close();
    assert!(
        !engine.controls.listen.is_open(),
        "the lesson's input closed"
    );
}

/// FR-162: the tap's own eight clicks looped back into the input 25 ms late — measured,
/// kept for that input alone, and taken off every detection from then on.
#[test]
fn a_calibration_is_measured_and_kept_for_its_input() {
    let mut engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let bridge = bridge(&listening);
    let mut session = session();
    let status = call(
        &bridge,
        &mut session,
        "listen_calibrate",
        json!({ "method": "loop" }),
    );
    assert_eq!(status["purpose"], "calibrate");
    assert_eq!(status["kind"], "latency");
    assert_eq!(status["calibration"]["state"], "running");
    assert_eq!(status["latencySource"], "estimated");
    const LATE: usize = 1_200;
    let mut wire = vec![0.0_f32; LATE];
    let mut calibration = Value::Null;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        for _ in 0..4 {
            let input: Vec<f32> = wire.drain(..FRAMES).flat_map(|s| [s, 0.0]).collect();
            let output = engine.block(&input, 2);
            wire.extend(output.chunks_exact(2).map(|frame| frame[0]));
        }
        std::thread::sleep(Duration::from_millis(2));
        calibration =
            call(&bridge, &mut session, "listen_status", Value::Null)["calibration"].clone();
        if calibration["state"] != "running" {
            break;
        }
    }
    assert_eq!(calibration["state"], "done", "{calibration}");
    assert_eq!(calibration["found"], 8, "{calibration}");
    let ms = calibration["ms"].as_f64().expect("measured");
    assert!((ms - 25.0).abs() <= 1.0, "a 25 ms loop measured {ms} ms");
    let kept = call(
        &bridge,
        &mut session,
        "listen_calibrate_keep",
        json!({ "today": 20_400 }),
    );
    // ⚠ Keyed as the input was when it opened: every lane, at the rate and the block then.
    let key = status["input"].as_str().expect("the input open").to_owned();
    assert!(
        key.starts_with(&format!("device:{DEVICE}#all@48000/")),
        "{key}"
    );
    assert_eq!(kept["latency"][&key]["method"], "loop", "{kept}");
    assert_eq!(kept["latency"][&key]["day"], 20_400);
    let status = call(&bridge, &mut session, "listen_status", Value::Null);
    assert_eq!(status["latencySource"], "measured", "{status}");
    assert!(
        (status["latencyMs"].as_f64().unwrap() - ms).abs() < 0.11,
        "{status}"
    );
    assert_eq!(
        refused(
            &bridge,
            &mut session,
            "listen_calibrate_keep",
            json!({ "today": 1 })
        )["key"],
        "bridge.badArgs",
        "nothing measured to keep"
    );
}

/// Handscore's rule: a lesson's input is never taken nor closed by the Listen dialog — and a
/// page that stops asking for the status has its input closed by the watchdog.
#[test]
fn a_lessons_input_is_its_own_and_nobody_asking_closes_it() {
    let engine = Engine::new();
    let listening = Arc::new(
        Listening::new(Arc::clone(&engine.controls), host(2), None)
            .with_timeout(Duration::from_millis(150)),
    );
    let bridge = bridge(&listening);
    let mut session = session();
    let mut ears = LessonEars::on(Arc::clone(&listening));
    ears.open(ListenKind::Kit).expect("opens");
    let status = call(
        &bridge,
        &mut session,
        "listen_open",
        json!({ "purpose": "dialog" }),
    );
    assert_eq!(
        status["purpose"], "lesson",
        "the dialog shows the lesson's input as it is"
    );
    assert_eq!(status["kind"], "kit");
    call(
        &bridge,
        &mut session,
        "listen_close",
        json!({ "purpose": "dialog" }),
    );
    assert!(
        listening.is_open(),
        "the dialog never closes a lesson's input"
    );
    call(
        &bridge,
        &mut session,
        "listen_close",
        json!({ "purpose": "lesson" }),
    );
    assert!(!listening.is_open());
    // The dialog's own, then nobody asking.
    call(
        &bridge,
        &mut session,
        "listen_open",
        json!({ "purpose": "dialog" }),
    );
    assert!(engine.controls.listen.is_open());
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        !engine.controls.listen.is_open(),
        "the watchdog closed the input"
    );
    let status = call(&bridge, &mut session, "listen_status", Value::Null);
    assert_eq!(status["open"], false, "{status}");
}

#[test]
fn listen_args_out_of_bounds_are_refused() {
    let engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let bridge = bridge(&listening);
    let mut session = session();
    for args in [
        json!({ "a4": 400.0 }),
        json!({ "a4": 470.0 }),
        json!({ "courses": { "nothing": true } }),
        json!({ "loudness": 3 }),
        json!({ "channel": 0 }),
        json!({ "channel": 65 }),
        // ⚠ The device is Settings ▸ Audio's: only the one open may be named.
        json!({ "device": "Another Microphone" }),
        json!({ "monitor": { "guitar": true } }),
    ] {
        assert_eq!(
            refused(&bridge, &mut session, "listen_set", args.clone())["key"],
            "bridge.badArgs",
            "{args}"
        );
    }
    call(
        &bridge,
        &mut session,
        "listen_set",
        json!({ "device": DEVICE, "channel": null }),
    );
    for args in [
        json!({ "purpose": "party" }),
        json!({ "purpose": "dialog", "kind": "whistle" }),
        json!({ "purpose": "dialog", "extra": 1 }),
        json!(null),
    ] {
        assert_eq!(
            refused(&bridge, &mut session, "listen_open", args.clone())["key"],
            "bridge.badArgs",
            "{args}"
        );
    }
    for args in [json!({ "purpose": "party" }), json!({ "extra": 1 })] {
        assert_eq!(
            refused(&bridge, &mut session, "listen_close", args.clone())["key"],
            "bridge.badArgs",
            "{args}"
        );
    }
    for args in [json!(null), json!({ "method": "guess" })] {
        assert_eq!(
            refused(&bridge, &mut session, "listen_calibrate", args.clone())["key"],
            "bridge.badArgs",
            "{args}"
        );
    }
    // A course's Listen switched on and off again leaves the settings as they were.
    call(
        &bridge,
        &mut session,
        "listen_set",
        json!({ "courses": { "piano": true } }),
    );
    let set = call(
        &bridge,
        &mut session,
        "listen_set",
        json!({ "courses": { "piano": false } }),
    );
    assert_eq!(set["courses"], json!({}));
    assert!(
        !engine.controls.listen.is_open(),
        "setting never opens the input"
    );
}

/// TASK-400's answer: the Monitor switch is remembered per course, off by default — and with no
/// lesson open it routes nothing: never a producer's project.
#[test]
fn the_monitor_switch_is_remembered_and_never_routes_a_producers_project() {
    let engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let bridge = bridge(&listening);
    let mut session = session();
    assert!(!listening.monitor_on("guitar"), "off by default");
    let before = session.project().clone();
    let error = refused(
        &bridge,
        &mut session,
        "listen_monitor",
        json!({ "course": "guitar", "on": true }),
    );
    assert_eq!(error["key"], "listen.failed");
    assert_eq!(error["args"]["reason"], "no lesson is open");
    assert!(
        listening.monitor_on("guitar"),
        "the switch is remembered either way"
    );
    assert_eq!(
        *session.project(),
        before,
        "⛔ the producer's project was touched"
    );
    for args in [
        json!({ "course": "nothing", "on": true }),
        json!({ "course": "guitar" }),
        json!(null),
    ] {
        assert_eq!(
            refused(&bridge, &mut session, "listen_monitor", args.clone())["key"],
            "bridge.badArgs",
            "{args}"
        );
    }
    let devices = call(&bridge, &mut session, "listen_devices", Value::Null);
    assert_eq!(devices["settings"]["monitor"], json!({ "guitar": true }));
}

/// The field names of `export interface <name> {` in the page's hand-written types.
fn interface_fields(text: &str, name: &str) -> BTreeSet<String> {
    let start = text
        .find(&format!("export interface {name} "))
        .unwrap_or_else(|| panic!("no interface {name}"));
    let body = &text[start..];
    let open = body
        .find('{')
        .unwrap_or_else(|| panic!("interface {name} has no body"));
    let mut depth = 0;
    let mut fields = BTreeSet::new();
    let mut line = String::new();
    for c in body[open..].chars() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            '\n' => {
                let trimmed = line.trim();
                if depth == 1
                    && !trimmed.starts_with("//")
                    && !trimmed.starts_with('*')
                    && !trimmed.starts_with("/*")
                {
                    if let Some((field, _)) = trimmed.split_once(':') {
                        fields.insert(field.trim_end_matches('?').trim().to_owned());
                    }
                }
                line.clear();
                continue;
            }
            _ => {}
        }
        if depth >= 1 {
            line.push(c);
        }
    }
    fields
}

fn keys_of(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

/// ⛔ The page binds by hand: every field `bridge-types.ts` reads of a listening answer is one
/// the bridge sends (Wavelyne's own additions beside them).
#[test]
fn every_listening_field_the_page_binds_is_sent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let types = std::fs::read_to_string(root.join("src/score/lib/bridge-types.ts"))
        .expect("the page's types");
    let engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let bridge = bridge(&listening);
    let mut session = session();
    let status = call(
        &bridge,
        &mut session,
        "listen_open",
        json!({ "purpose": "dialog" }),
    );
    let devices = call(&bridge, &mut session, "listen_devices", Value::Null);
    for (name, sent) in [
        ("ListenStatus", keys_of(&status)),
        ("CalibrationStatus", keys_of(&status["calibration"])),
        ("ListenDevices", keys_of(&devices)),
        ("ListenSettings", keys_of(&devices["settings"])),
        ("InputDevice", keys_of(&devices["devices"][0])),
    ] {
        let wanted = interface_fields(&types, name);
        let missing: Vec<&String> = wanted.difference(&sent).collect();
        assert!(
            missing.is_empty(),
            "{name}: the page binds {missing:?}, which the bridge does not send ({sent:?})"
        );
    }
    call(&bridge, &mut session, "listen_close", Value::Null);
}

/// ⛔ **A calibration is judged on what the worker has HEARD**, not on where the audio thread
/// has played to. ▶ Found by `listening_keeps_nothing.rs`: blocks played faster than the clock
/// had the bridge measure as soon as the tap's position passed the last click's tail, while
/// the worker — a moment behind on its own thread — had not yet heard the last clicks, and the
/// run was measured (or refused) short of them. ⚠ The loop is played in bursts of 1.2 s here
/// and the status asked the instant each ends, before the worker can have heard it: all eight
/// clicks must still be found.
#[test]
fn a_calibration_is_judged_on_what_was_heard() {
    let mut engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let bridge = bridge(&listening);
    let mut session = session();
    call(
        &bridge,
        &mut session,
        "listen_calibrate",
        json!({ "method": "loop" }),
    );
    const LATE: usize = 960;
    let mut wire = vec![0.0_f32; LATE];
    let mut calibration = Value::Null;
    for _ in 0..12 {
        for _ in 0..120 {
            let input: Vec<f32> = wire.drain(..FRAMES).flat_map(|s| [s, 0.0]).collect();
            let output = engine.block(&input, 2);
            wire.extend(output.chunks_exact(2).map(|frame| frame[0]));
        }
        calibration =
            call(&bridge, &mut session, "listen_status", Value::Null)["calibration"].clone();
        if calibration["state"] != "running" {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    // Asked again once the worker has caught up, in case the last burst ended it.
    let start = Instant::now();
    while calibration["state"] == "running" && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
        calibration =
            call(&bridge, &mut session, "listen_status", Value::Null)["calibration"].clone();
    }
    assert_eq!(calibration["state"], "done", "{calibration}");
    assert_eq!(
        calibration["found"], 8,
        "⛔ measured before the worker heard every click: {calibration}"
    );
    let ms = calibration["ms"].as_f64().expect("measured");
    assert!((ms - 20.0).abs() <= 1.0, "a 20 ms loop measured {ms} ms");
}

/// The first Day of `course` whose gate is played by the learner alone, and its gate's item.
fn played_day(course: &'static wavelyne_score::lessons::Course) -> Option<(u16, String)> {
    use wavelyne_score::lessons::Step;
    course.days().iter().find_map(|d| {
        let played = d.steps.iter().any(|s| {
            matches!(
                s,
                Step::Try { .. } | Step::Timed { .. } | Step::Perform { .. }
            ) && s.exercise() == Some(d.gate.as_str())
        });
        let exercise = d.exercise(&d.gate)?;
        (played && exercise.ear.is_none() && exercise.along.is_none())
            .then(|| (d.day, course.item_of(d.day, &d.gate)))
    })
}

/// Whether `track` has the stock Wavelyne Guitar Amp on its chain.
fn amped(track: &wavelyne_project::Track) -> bool {
    track.chain.devices.iter().any(|d| {
        matches!(
            &d.kind,
            wavelyne_project::track::DeviceKind::Stock { type_id }
                if type_id == wavelyne_app::score::listen::AMP
        )
    })
}

/// ⛔ TASK-405, TASK-400's answer (the lessons-integration gaps, item 7): with Monitor on for a
/// course, the lesson's map says so, and a new exercise track is staged **monitored** — the input
/// patched and monitored, the stock amp on a guitar's — in the same `Operation` that stages it;
/// the switch turned off takes away the amp it put on.
#[test]
fn a_lesson_stages_its_track_monitored_while_monitor_is_on() {
    let engine = Engine::new();
    let listening = Arc::new(Listening::new(Arc::clone(&engine.controls), host(2), None));
    let dir =
        std::env::temp_dir().join(format!("wavelyne-listens-monitor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let desk = wavelyne_app::score::Desk::at(
        Some(dir.clone()),
        None,
        Box::new(wavelyne_app::score::lessons::Played::default()),
    )
    .with_ears(Box::new(LessonEars::on(Arc::clone(&listening))));
    let bridge = Bridge::with_desk(desk).with_listen(Arc::clone(&listening));
    let mut session = session();
    // Switched on before any lesson: remembered, nothing routed.
    let _ = reply(
        &bridge,
        &mut session,
        "listen_monitor",
        json!({ "course": "guitar", "on": true }),
    );
    assert!(listening.monitor_on("guitar"));
    call(&bridge, &mut session, "lessons_enter", Value::Null);
    let guitar = call(
        &bridge,
        &mut session,
        "lessons_course",
        json!({ "course": "guitar" }),
    );
    assert_eq!(
        guitar["monitor"], true,
        "⛔ the lesson's map does not say Monitor is on: {guitar}"
    );
    let piano = call(
        &bridge,
        &mut session,
        "lessons_course",
        json!({ "course": "piano" }),
    );
    assert_eq!(piano["monitor"], false, "off by default");

    let course = wavelyne_score::lessons::course("guitar").expect("the guitar course");
    let (day, item) = played_day(course).expect("a played guitar Day");
    let tracks = session.project().track_count();
    call(
        &bridge,
        &mut session,
        "lessons_show",
        json!({ "day": day, "item": item, "mode": "wait" }),
    );
    let armed = session
        .project()
        .tracks()
        .into_iter()
        .find(|t| t.armed)
        .cloned()
        .expect("the learner's track");
    assert!(
        armed.monitor,
        "⛔ the new exercise track was staged unmonitored with Monitor on"
    );
    assert_eq!(
        armed.input.device_input,
        Some(0),
        "the input listening hears"
    );
    assert!(
        amped(&armed),
        "⛔ a guitar's monitored input goes through the stock amp"
    );

    // ⛔ One Operation: undone, the exercise and its routing go together.
    session.undo(2).expect("an undo").expect("one step");
    assert!(
        session.project().track(armed.id).is_none(),
        "the exercise and its routing are one step"
    );
    assert_eq!(session.project().track_count(), tracks);
    session.redo(3).expect("a redo").expect("one step");

    // The switch turned off takes the amp it put on away again.
    let off = call(
        &bridge,
        &mut session,
        "listen_monitor",
        json!({ "course": "guitar", "on": false }),
    );
    assert_eq!(off["monitoring"], false, "{off}");
    let now = session
        .project()
        .track(armed.id)
        .cloned()
        .expect("the learner's track");
    assert!(!now.monitor);
    assert!(
        !amped(&now),
        "⛔ the amp the lesson put on stayed when Monitor went off"
    );
    call(&bridge, &mut session, "lessons_exit", Value::Null);
    let _ = std::fs::remove_dir_all(dir);
}
