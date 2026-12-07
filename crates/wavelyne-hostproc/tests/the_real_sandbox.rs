//! ⛔ **The seam test: the REAL supervisor driving the REAL sandbox binary.**
//!
//! ⚠ **This exists because of what Phase Gate 5 found.** Sixteen defects in a
//! tree that was 17/17 green, and the worst of them shared one shape: *"tests
//! below the seam build their own plans and attach their own banks, because that
//! is what a test of the graph does. Nothing that assembles the real thing had a
//! test."*
//!
//! So this one assembles the real thing. It spawns
//! `target/<profile>/wavelyne-hostproc` — the binary the installer ships — over a
//! real pipe, and drives it through [`wavelyne_host::sandbox::Sandbox`], the object
//! the audio graph really holds. No mock transport, no in-process shortcut.
//!
//! ⛔ **What it cannot prove**: that a producer's favourite plugin loads. No
//! plugin is on a CI runner. `Live-To-Do.md` carries that matrix and
//! `scripts/host-conformance.mjs` (TASK-075) is where pinned free plugins are
//! rendered for real.

use std::process::{Child, Command, Stdio};
use std::time::Duration;

use wavelyne_host::device::{
    Activation, Device, DeviceError, EventList, ProcessBlock, TransportInfo,
};
use wavelyne_host::proto::AudioMessage;
use wavelyne_host::sandbox::Sandbox;
// ⚠ A dev-dependency for the unit tests' stand-in plugin; linked here too.
use wavelyne_project as _;

/// The sandbox binary this test was built alongside.
const HOSTPROC: &str = env!("CARGO_BIN_EXE_wavelyne-hostproc");

/// A watchdog short enough that a hung test fails rather than hanging CI.
const WATCHDOG: Duration = Duration::from_secs(20);

/// Spawn the real binary and attach the real supervisor, with nothing loaded.
///
/// ⚠ `Sandbox::spawn` loads a plugin as part of connecting, and there is no
/// plugin on a CI runner. `connect` is the same object with the same threads
/// over the same pipes — it is what `spawn` itself calls.
fn connect() -> (Sandbox, Child) {
    // ⚠ `match` rather than `expect`: `allow-expect-in-tests` in `clippy.toml`
    // covers `#[test]` functions and `#[cfg(test)]` modules, and an integration
    // test's free helper is neither — the same note `wavelyne-audio`'s
    // `audio_thread.rs` carries. The message is better anyway: it names the
    // spawn error rather than the word "spawns".
    let mut child = match spawn_hostproc() {
        Ok(child) => child,
        Err(error) => panic!("the sandbox binary would not start: {error}"),
    };
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        panic!("the sandbox was spawned without its pipes");
    };
    // ⚠ The `Child` is handed to the caller rather than to the sandbox so the
    // test can kill it by hand — which is the whole point of the crash test.
    (Sandbox::connect(stdout, stdin, None, WATCHDOG), child)
}

fn spawn_hostproc() -> std::io::Result<Child> {
    Command::new(HOSTPROC)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
}

fn silence_block(frames: usize, run: impl FnOnce(&mut ProcessBlock<'_, '_>)) -> Vec<f32> {
    let input = vec![0.25_f32; frames];
    let mut output = vec![9.0_f32; frames];
    let mut events_out = EventList::new();
    {
        let inputs: [&[f32]; 1] = [&input];
        let mut outputs: [&mut [f32]; 1] = [&mut output];
        let mut block = ProcessBlock {
            frames,
            inputs: &inputs,
            key: &[],
            outputs: &mut outputs,
            events_in: &[],
            events_out: &mut events_out,
            transport: TransportInfo::default(),
        };
        run(&mut block);
    }
    output
}

#[test]
fn the_shipped_binary_answers_a_ping_over_a_real_pipe() {
    let (mut sandbox, mut child) = connect();
    sandbox.ping().expect("the real sandbox answered");
    drop(sandbox);
    let _ = child.kill();
    let _ = child.wait();
}

/// ⛔⛔ **A STATE NEAR THE LIMIT CROSSES THE REAL PIPE, AND THE SANDBOX LIVES**
/// — H1, review item 2.
///
/// ▶ The state crossed as a JSON array of numbers, about 3.6 characters a
/// byte, so a state past ~19 MB was larger than `MAX_FRAME_BYTES` once
/// encoded: the writer thread's `write_frame` refused it and RETURNED, which
/// closed the child's stdin — reopening a project with a big sampler killed the
/// sandbox that was being handed its state.
///
/// ⚠ Nothing is loaded here, so the honest answer is a refusal; what must not
/// happen is the pipe dying under it.
#[test]
fn a_state_near_the_limit_crosses_the_real_pipe_and_the_sandbox_lives() {
    let (mut sandbox, mut child) = connect();
    let state = vec![0xA5_u8; wavelyne_host::device::MAX_STATE_BYTES];
    let answered = sandbox.load_state(&state);
    assert!(
        matches!(answered, Err(DeviceError::StateRefused)),
        "a state of {} bytes did not reach the sandbox: {answered:?}",
        state.len()
    );
    assert!(
        sandbox.ping().is_ok(),
        "the sandbox died carrying a state inside the limit"
    );
    drop(sandbox);
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn a_plugin_that_is_not_there_comes_back_named_and_the_sandbox_survives_it() {
    let missing = std::env::temp_dir().join("wavelyne-seam-no-such-plugin.clap");
    let _ = std::fs::remove_file(&missing);

    let error = Sandbox::spawn(
        wavelyne_host::device::PluginFormat::Clap,
        &missing,
        "",
        WATCHDOG,
    )
    .map(|_| ())
    .expect_err("there is no plugin there");

    match error {
        DeviceError::NotLoadable { path, reason } => {
            assert!(path.contains("wavelyne-seam-no-such-plugin"), "{path}");
            assert!(!reason.is_empty(), "a refusal has to say why");
        }
        // ⚠ `NotFound` means `wavelyne-hostproc` itself is missing, which is a
        // broken build rather than a broken plugin. Naming the difference here
        // is the point of the two variants.
        other => panic!("{other}"),
    }
}

#[test]
fn a_block_with_no_plugin_loaded_is_silence_and_not_last_blocks_audio() {
    let (mut sandbox, mut child) = connect();
    // ⚠ The output buffer starts full of 9.0 on purpose: a device that writes
    // nothing leaves last block's samples playing, which is a buzz at block
    // rate and is exactly the bug `silence_outputs` exists to prevent.
    let first = silence_block(64, |block| sandbox.process(block));
    assert_eq!(
        first,
        vec![0.0; 64],
        "the first block is the one of latency"
    );

    drop(sandbox);
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn a_sandbox_that_dies_greys_out_and_the_error_names_the_pipe() {
    let (mut sandbox, mut child) = connect();
    sandbox.ping().expect("alive");

    // ⛔ **This is FR-042.** Kill the process the way Task Manager would.
    child.kill().expect("kills");
    let _ = child.wait();

    // ⚠ The read thread notices the closed pipe and the next control call
    // fails. Which of the two it reports depends on the race between the kill
    // and the write, and both are honest — what must NOT happen is a hang or a
    // panic.
    let error = sandbox.ping().expect_err("the sandbox is gone");
    assert!(
        matches!(
            error,
            DeviceError::Crashed(_) | DeviceError::TimedOut { .. }
        ),
        "{error}"
    );
    assert!(
        sandbox.fault().is_some(),
        "the card greys out and stays grey"
    );

    // ⛔ And the audio path keeps running: silence, no panic, no block.
    let after = silence_block(64, |block| sandbox.process(block));
    assert_eq!(after, vec![0.0; 64]);
}

#[test]
fn a_hostile_block_does_not_take_the_sandbox_down() {
    // ⚠ Driven at the protocol level rather than through `Sandbox`, because
    // `Sandbox` cannot be made to send a malformed block — which is the point:
    // the sandbox has to survive one anyway, because the thing on the other end
    // of a pipe is not always the thing you shipped.
    use std::io::Write;
    use wavelyne_host::proto::{self, ControlRequest, ControlResponse, FrameKind};

    let mut child = spawn_hostproc().expect("spawns");
    let mut stdin = child.stdin.take().expect("piped");
    let mut stdout = child.stdout.take().expect("piped");

    // Four billion frames of two channels: a terabyte, if anybody believed it.
    let mut payload = Vec::new();
    payload.extend_from_slice(&u32::MAX.to_le_bytes());
    payload.extend_from_slice(&2_u32.to_le_bytes());
    payload.extend_from_slice(&0_u32.to_le_bytes());
    payload.extend_from_slice(&0_u32.to_le_bytes());
    payload.resize(64, 0);
    proto::write_frame(&mut stdin, FrameKind::ProcessRequest, &payload).expect("writes");

    let ping = proto::encode_control(&ControlRequest::Ping).expect("encodes");
    proto::write_frame(&mut stdin, FrameKind::ControlRequest, &ping).expect("writes");
    stdin.flush().expect("flushes");

    let mut buffer = Vec::new();
    let mut answers = Vec::new();
    for _ in 0..2 {
        let kind = proto::read_frame(&mut stdout, &mut buffer).expect("reads");
        assert_eq!(kind, FrameKind::ControlResponse);
        answers.push(proto::decode_control::<ControlResponse>(&buffer).expect("decodes"));
    }
    assert!(
        matches!(answers[0], ControlResponse::Failed { .. }),
        "{answers:?}"
    );
    assert_eq!(
        answers[1],
        ControlResponse::Pong,
        "a hostile block must not end the process"
    );

    drop(stdin);
    let _ = child.wait();
}

#[test]
fn activating_without_a_plugin_is_refused_rather_than_pretended() {
    let (mut sandbox, mut child) = connect();
    let error = sandbox
        .activate(Activation {
            sample_rate: 48_000.0,
            max_block_frames: 512,
        })
        .expect_err("nothing is loaded");
    assert!(
        matches!(error, DeviceError::ActivationRefused { .. }),
        "{error}"
    );
    assert!(!sandbox.is_active());
    drop(sandbox);
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn an_audio_message_the_supervisor_writes_is_one_the_sandbox_reads() {
    // ⛔ Both ends of the packed codec, in the two crates that use it. A change
    // to `EVENT_BYTES` or to the header layout that only one side agreed with
    // is a silent mis-decode at ninety-four blocks a second.
    let original = AudioMessage {
        frames: 16,
        channels: 2,
        samples: (0..32).map(|index| index as f32 * 0.01).collect(),
        // ⛔⛔ **EVENTS, AND THE LIST USED TO BE EMPTY** — TASK-088B. A codec
        // test that round-trips no events proves the header and the samples and
        // says nothing at all about the twenty bytes an event occupies, which
        // is the half this task exists for: the notes a plugin emits come back
        // this way and nothing else carries them.
        events: vec![
            wavelyne_host::device::Event::NoteOn {
                sample_offset: 5,
                channel: 2,
                key: 64,
                velocity: 0.625,
            },
            wavelyne_host::device::Event::NoteOff {
                sample_offset: 511,
                channel: 2,
                key: 64,
                velocity: 0.25,
            },
            wavelyne_host::device::Event::NoteChoke {
                sample_offset: 0,
                channel: 15,
                key: 127,
            },
        ],
        transport: TransportInfo {
            playing: true,
            tempo: 92.5,
            time_sig_numerator: 5,
            time_sig_denominator: 8,
            ..TransportInfo::default()
        },
        latency_samples: 128,
        key_channels: 0,
    };
    let mut bytes = Vec::new();
    original.encode_into(&mut bytes);
    let mut decoded = AudioMessage::default();
    decoded.decode_into(&bytes).expect("well formed");
    assert_eq!(decoded, original);
    assert_eq!(decoded.channel(1).map(<[f32]>::len), Some(16));
}
