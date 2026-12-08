//! ⛔⛔ **LISTENING SAVES NO AUDIO** — TASK-405 (PRD FR-115: *no audio ever saved*; Handscore's
//! FR-165).
//!
//! A whole listening session — the input opened for the tuner, then for a lesson hearing its
//! notes, a calibration looped back and kept, the settings changed, the input closed — run with
//! this process's data folder and its temporary folder pointed at two empty folders of the
//! test's own. ⛔ Afterwards the temporary folder is still empty, and the data folder holds one
//! file, `listen.json`: numbers and names, no sound. `scripts/check-listen-private.mjs` holds the
//! code to the same rule; this holds what it does.
//!
//! ⚠ **One test in its own binary**, because it points the process's environment elsewhere —
//! no other test shares its process.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use wavelyne_app::score::lessons::keys::Played;
use wavelyne_app::score::listen::{InputInfo, LessonEars, Listening};
use wavelyne_app::score::{Bridge, Desk, Ears};
use wavelyne_app::session::Session;
use wavelyne_audio::click::Metronome;
use wavelyne_audio::engine::{render_block, Block, Controls, Observed};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::schedule;
use wavelyne_audio::taps::Taps;
use wavelyne_audio::transport::Transport;
use wavelyne_project::template::Template;
use wavelyne_project::AuthorId;
use wavelyne_score::listen::ListenKind;

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_studio as _;

const FRAMES: usize = 480;

/// Every file under `dir`, by its path from `dir`.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&at) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                found.push(path.strip_prefix(dir).unwrap_or(&path).to_path_buf());
            }
        }
    }
    found
}

/// The longest array anywhere in `value`: a sound kept as numbers would be one.
fn longest_array(value: &Value) -> usize {
    match value {
        Value::Array(items) => items
            .len()
            .max(items.iter().map(longest_array).max().unwrap_or(0)),
        Value::Object(map) => map.values().map(longest_array).max().unwrap_or(0),
        _ => 0,
    }
}

#[test]
fn a_whole_listening_session_leaves_nothing_but_its_settings() {
    // ── This process's data folder and temporary folder: two empty folders of the test's. ──
    let base = std::env::temp_dir().join(format!(
        "wavelyne-listening-keeps-nothing-{}",
        std::process::id()
    ));
    let (data_root, temp_root) = (base.join("data"), base.join("temp"));
    std::fs::create_dir_all(&data_root).unwrap();
    std::fs::create_dir_all(&temp_root).unwrap();
    for var in ["APPDATA", "HOME", "XDG_DATA_HOME"] {
        std::env::set_var(var, &data_root);
    }
    for var in ["TMP", "TEMP", "TMPDIR"] {
        std::env::set_var(var, &temp_root);
    }
    assert_eq!(
        std::env::temp_dir(),
        temp_root,
        "the temporary folder is the test's"
    );
    let data = wavelyne_app::store::data_dir().expect("a data folder");
    assert!(
        data.starts_with(&data_root),
        "the data folder is the test's: {data:?}"
    );

    // ── An engine, its listening keeping its settings in that data folder. ──
    let controls = Arc::new(Controls::default());
    let host = || InputInfo {
        device: Some("Test Interface".to_owned()),
        channels: 2,
        rate: 48_000,
        output: Some("Test Interface".to_owned()),
    };
    let listening = Arc::new(Listening::new(
        Arc::clone(&controls),
        host,
        Some(data.clone()),
    ));
    // ⚠ The lessons' desk in memory: what is held here is listening's, alone.
    let bridge = Bridge::with_desk(Desk::at(None, None, Box::new(Played::default())))
        .with_listen(Arc::clone(&listening));
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let mut call = |command: &str, args: Value| -> Value {
        let body = json!({ "id": 1, "command": command, "args": args }).to_string();
        let answer = bridge.handle(body.as_bytes(), &mut session, &Observed::default(), 1);
        let reply = serde_json::to_value(answer.response).unwrap();
        assert!(reply.get("error").is_none(), "{command}: {reply}");
        reply["ok"].clone()
    };
    let (plans, mut audio) = schedule::channel::<wavelyne_audio::graph::RenderPlan>();
    let (timings, mut timing) = schedule::channel();
    let _keep = (plans, timings);
    let mut transport = Transport::new(48_000);
    transport.play();
    let meters = Meters::new(2);
    let mut click = Metronome::new();
    let mut wire = vec![0.0_f32; 960];
    let mut n = 0_usize;
    let mut block = |controls: &Controls, loopback: bool| {
        let input: Vec<f32> = (0..FRAMES)
            .flat_map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = (n * FRAMES + i) as f32 / 48_000.0;
                let tone = (std::f32::consts::TAU * 440.0 * t).sin() * 0.4;
                let back = wire.get(i).copied().unwrap_or(0.0);
                [if loopback { back } else { tone }, 0.0]
            })
            .collect();
        let mut output = vec![0.0_f32; FRAMES * 2];
        render_block(
            &mut audio,
            &mut timing,
            &mut transport,
            controls,
            &meters,
            &Taps::none(),
            Block {
                input: &input,
                input_channels: 2,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut click,
        );
        wire.drain(..FRAMES);
        wire.extend(output.chunks_exact(2).map(|frame| frame[0]));
        n += 1;
    };

    // ── The session. ──
    call(
        "listen_set",
        json!({ "channel": 1, "a4": 441.0, "courses": { "piano": true } }),
    );
    call("listen_open", json!({ "purpose": "tuner" }));
    for _ in 0..200 {
        block(&controls, false);
    }
    std::thread::sleep(Duration::from_millis(50));
    call("listen_status", Value::Null);
    let mut ears = LessonEars::on(Arc::clone(&listening));
    ears.open(ListenKind::Notes).expect("a lesson listens");
    for _ in 0..200 {
        block(&controls, false);
    }
    let mut heard = Vec::new();
    ears.drain(0, &mut heard);
    ears.close();
    call("listen_set", json!({ "channel": null }));
    call("listen_calibrate", json!({ "method": "loop" }));
    let start = Instant::now();
    let mut played = Duration::ZERO;
    let mut state = Value::Null;
    while start.elapsed() < Duration::from_secs(20) {
        for _ in 0..8 {
            block(&controls, true);
        }
        // ⚠ Kept to the audio clock: eight blocks of 10 ms, then a sleep only until that sound
        // is due. Played forty times faster, the listening worker fell behind its ring on
        // GitHub's shared Windows runner and found fewer than six of the eight clicks (run
        // 47977809415); a fixed 80 ms after each eight, on GitHub's Mac, whose timers fire late,
        // cost ~145 ms a round and ran the 5.5 s of sound past the 10 s give-up (run
        // 47984484207). Slept to a deadline, a late wake is taken back by the next sleep.
        played += Duration::from_secs_f64(8.0 * FRAMES as f64 / 48_000.0);
        if let Some(wait) = played.checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
        state = call("listen_status", Value::Null)["calibration"]["state"].clone();
        if state != "running" {
            break;
        }
    }
    assert_eq!(state, "done", "the calibration ran to its end");
    call("listen_calibrate_keep", json!({ "today": 20_400 }));
    call("listen_close", Value::Null);
    drop(bridge);
    drop(listening);

    // ⛔ Nothing in the temporary folder.
    let temporary = files(&temp_root);
    assert!(
        temporary.is_empty(),
        "⛔ listening left files in the temporary folder: {temporary:?}"
    );
    // ⛔ One file in the data folder, `listen.json` — numbers and names. Where the data folder
    // sits under the test's root is the platform's (`Freally Wavelyne` on Windows and Linux,
    // `Library/Application Support/Freally Wavelyne` on macOS: GitHub's macOS runner,
    // 2026-12-07), so the one file is named from the data folder the app reported.
    let kept = files(&data_root);
    let listen = data
        .join("listen.json")
        .strip_prefix(&data_root)
        .expect("the data folder is under the test's root")
        .to_path_buf();
    assert_eq!(kept, [listen], "⛔ listening kept other files");
    let text = std::fs::read_to_string(data.join("listen.json")).unwrap();
    assert!(text.len() < 8 * 1024, "listen.json is {} bytes", text.len());
    let json: Value = serde_json::from_str(&text).unwrap();
    assert!(
        longest_array(&json) <= 16,
        "⛔ listen.json holds a list of {} values: {text}",
        longest_array(&json)
    );
    assert_eq!(json["a4"], 441.0);
    assert_eq!(json["courses"], json!({ "piano": true }));
    assert_eq!(
        json["latency"].as_object().map(serde_json::Map::len),
        Some(1)
    );
    let _ = std::fs::remove_dir_all(&base);
}
