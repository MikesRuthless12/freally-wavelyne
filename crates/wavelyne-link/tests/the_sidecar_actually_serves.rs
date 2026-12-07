//! ⛔⛔ **THE SHIPPED BINARY, DRIVEN — NOT THE LIBRARY IT IS BUILT FROM.**
//!
//! ▶ This project's own most expensive lesson, twice recorded: *"no plugin was
//! ever loaded by it — every error path driven against the shipped binary, every
//! success path untested"*, and *"drive the SHIPPED app over CDP … the only
//! check that catches a green suite over a broken product"*.
//!
//! ⚠ **`wavelyne-link` has 72 passing tests and none of them starts a process.** A
//! sidecar that never binds, never reads its stems, or exits before it serves
//! anything would leave every one of them green — so this file spawns
//! `wavelyne-mixsir`, feeds it a real framed payload on `stdin`, and makes real
//! HTTP requests against the port it opens.
//!
//! ## ⚠ Why this test uses a raw `TcpStream` rather than an HTTP client
//!
//! ⛔ `scripts/check-denylist.mjs` refuses an HTTP **client** anywhere outside
//! `wavelyne-link`, and adding one *inside* it to test a server would put a client
//! in the shipped dependency graph to satisfy a test. A `GET` line and a read is
//! six lines of `std::net`.
//!
//! ⚠ **Skipped, loudly, when the binary is not built.** `cargo test` builds test
//! targets but not sibling binaries, so a bare `cargo test -p wavelyne-link` on a
//! clean tree has nothing to drive — and `HANDOFF.md` trap 15 says a gate that
//! selects nothing must never look like a pass.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

use wavelyne_link::pair::SECRET_BYTES;
use wavelyne_link::serve::PORT;

// ⚠ An integration test binary links the whole crate's dependency list.
use miniz_oxide as _;
use opus_pure as _;
use rusty_mp3 as _;
use thiserror as _;
use wavelyne_audio as _;

/// The secret the test pairs with. ⚠ Fixed, so the requests can present it.
const SECRET: [u8; SECRET_BYTES] = [0xAB; SECRET_BYTES];

/// Where `cargo` put the binary, or `None` if it was not built.
fn binary() -> Option<std::path::PathBuf> {
    // ⚠ The test binary lives in `target/<profile>/deps/`, so the sibling is two
    // levels up. Both names, because Windows adds the extension.
    let mut here = std::env::current_exe().ok()?;
    here.pop();
    here.pop();
    for name in ["wavelyne-mixsir", "wavelyne-mixsir.exe"] {
        let candidate = here.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Half a second of tone, interleaved stereo.
fn tone(hz: f32) -> Vec<f32> {
    (0..48_000_usize)
        .map(|at| {
            #[allow(clippy::cast_precision_loss)]
            let t = at as f32 / 96_000.0;
            (t * hz * std::f32::consts::TAU).sin() * 0.4
        })
        .collect()
}

/// ⛔ **The framing the application writes**, byte for byte as `read_stems`
/// expects it. ⚠ Written here independently rather than shared, so a change to
/// one side is a failure rather than two files agreeing about the wrong thing.
fn payload() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SECRET);
    for (name, mix, samples) in [("Song", true, tone(220.0)), ("Drums", false, tone(110.0))] {
        let bytes = name.as_bytes();
        out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(0).to_le_bytes());
        out.extend_from_slice(bytes);
        out.push(u8::from(mix));
        out.extend_from_slice(&u32::try_from(samples.len()).unwrap_or(0).to_le_bytes());
        for sample in samples {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    // ⛔ A zero-length name says "no more parts" — the application's own end
    // marker, so the sidecar does not have to guess from a closed pipe.
    out.extend_from_slice(&0_u32.to_le_bytes());
    out
}

/// ⛔⛔ **The running sidecar, stopped when the test ends — passed OR panicked.**
///
/// ▶ It used to be stopped only by the last two lines of the test, so any
/// failed assertion above them left `wavelyne-mixsir` running with the test's
/// output handles inherited (Windows hands a child every inheritable handle).
/// The runner then waited for a pipe nobody would close: on 2026-10-10 one red
/// assertion held `ci:local` for a quarter of an hour instead of failing it.
struct Sidecar(Child, std::sync::mpsc::Receiver<String>);

impl Drop for Sidecar {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// ⛔ **How long the sidecar may take to say it is serving.** Encoding two
/// half-second parts to WAV and MP3 in a debug build is a second or two; this is
/// the patience of a loaded machine, not a schedule.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

/// ⛔ **Every line the sidecar writes on `stdout`, as it writes them** — read
/// on a thread, so a sidecar that never speaks fails the test instead of
/// hanging it. ⚠ After `ready`, the phone's presses come down the same pipe
/// (TASK-617).
fn lines(child: &mut Child) -> Option<std::sync::mpsc::Receiver<String>> {
    let stdout = child.stdout.take()?;
    let (said, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(stdout);
        loop {
            let mut line = String::new();
            match std::io::BufRead::read_line(&mut reader, &mut line) {
                Ok(count) if count > 0 => {
                    if said.send(line).is_err() {
                        return;
                    }
                }
                _ => return,
            }
        }
    });
    Some(heard)
}

/// ⛔ **The first line the sidecar writes on `stdout`, or `None` if it closed
/// the pipe (or said nothing) within [`PATIENCE`]**, with the rest still to come.
fn first_line(child: &mut Child) -> (Option<String>, Option<std::sync::mpsc::Receiver<String>>) {
    let Some(heard) = lines(child) else {
        return (None, None);
    };
    (heard.recv_timeout(PATIENCE).ok(), Some(heard))
}

/// Spawn the sidecar with its pipes and the payload on its `stdin`. ⚠ `stdin`
/// stays open: its end is the sidecar's exit signal.
fn spawn(path: &std::path::Path) -> Option<Child> {
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // ⚠ A sidecar that refused early may have closed its end already; whether
    // the payload went is the caller's question, answered by what it says.
    let _ = child.stdin.as_mut()?.write_all(&payload());
    Some(child)
}

/// ⛔ **Start the sidecar and wait until it says it is serving** — `ready` on
/// its `stdout`, the line the application waits for before it shows a QR.
fn start(path: &std::path::Path) -> Option<Sidecar> {
    let mut child = spawn(path)?;
    match first_line(&mut child) {
        (Some(line), Some(rest)) if line.trim() == wavelyne_link::mixsir::READY => {
            Some(Sidecar(child, rest))
        }
        (other, _) => {
            eprintln!("⛔ the sidecar said {other:?} where `ready` was expected");
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

/// How the process ended, waiting at most [`PATIENCE`]. `None`: still running.
fn ended(child: &mut Child) -> Option<std::process::ExitStatus> {
    let until = std::time::Instant::now() + PATIENCE;
    while std::time::Instant::now() < until {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    None
}

/// One `GET`, answered. Returns `(status, body)`.
fn get(target: &str) -> Option<(u16, Vec<u8>)> {
    exchange(target).map(|(status, _, body)| (status, body))
}

/// One `GET`, answered with its head. Returns `(status, head, body)`.
fn exchange(target: &str) -> Option<(u16, String, Vec<u8>)> {
    let mut stream = TcpStream::connect(("127.0.0.1", PORT)).ok()?;
    stream
        .write_all(format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
        .ok()?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).ok()?;

    let head_end = raw.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    let head = String::from_utf8_lossy(&raw[..head_end]).into_owned();
    let status: u16 = head.split_whitespace().nth(1)?.parse().ok()?;
    Some((status, head, raw[head_end..].to_vec()))
}

/// ⚠ Where a served file lives in the repository, read at test time — so the
/// process is held to the files on disk, not only to the table it was built
/// from. The kit is under `src/`, the renders under `public/`.
fn repository_file(path: &str) -> Vec<u8> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tree = if path.starts_with("/ui-kit/") {
        "src"
    } else {
        "public"
    };
    let file = root.join(tree).join(path.trim_start_matches('/'));
    match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(why) => panic!("{} is not in the repository: {why}", file.display()),
    }
}

#[test]
fn the_shipped_sidecar_binds_serves_and_refuses() {
    let Some(path) = binary() else {
        eprintln!(
            "⚠ `wavelyne-mixsir` is not built, so the sidecar was not driven. Build it \
             with `cargo build -p wavelyne-link --bin wavelyne-mixsir`. The library tests \
             in this crate say nothing about whether the process works."
        );
        return;
    };
    // ⚠ Held to the end of the test: dropping it stops the sidecar.
    let Some(mut sidecar) = start(&path) else {
        panic!(
            "⛔ the sidecar never said it was serving on port {PORT} — it binds nothing, \
             it exited, or it does not say `ready`"
        );
    };

    let secret: String = SECRET.iter().map(|byte| format!("{byte:02x}")).collect();

    // ⛔ **The page is served without a token**, because a phone has to load it
    // before it can present one.
    let (status, body) = get("/").expect("the page did not answer");
    assert_eq!(status, 200);
    assert!(
        String::from_utf8_lossy(&body).contains("MixSir"),
        "the page came back but is not the page"
    );

    // ⛔⛔ **AND EVERYTHING ELSE IS REFUSED WITHOUT ONE.** § 5's whole rule,
    // asserted against the running process rather than against the function.
    let (status, _) = get("/manifest").expect("no answer");
    assert_eq!(status, 403, "the manifest was served with no token");
    let (status, _) = get("/stem/0.wav").expect("no answer");
    assert_eq!(status, 403, "a stem was served with no token");

    // ⚠ And with the secret, the real thing comes back.
    let (status, body) = get(&format!("/manifest?t={secret}")).expect("no answer");
    assert_eq!(status, 200);
    let manifest = String::from_utf8_lossy(&body).into_owned();
    assert!(manifest.contains("\"Song\""), "{manifest}");
    assert!(manifest.contains("\"Drums\""), "{manifest}");

    // ⛔ **A real WAV, from a real process, over a real socket.**
    let (status, body) = get(&format!("/stem/0.wav?t={secret}")).expect("no answer");
    assert_eq!(status, 200);
    assert_eq!(&body[0..4], b"RIFF", "the stem is not a WAV");
    assert!(body.len() > 10_000, "the stem is {} bytes", body.len());

    // ⛔ And a real MP3, which is the one that gets sent (§ 9).
    let (status, mp3) = get(&format!("/stem/1.mp3?t={secret}")).expect("no answer");
    assert_eq!(status, 200);
    assert!(mp3.len() > 1_000, "the mp3 is {} bytes", mp3.len());
    assert!(
        mp3.len() < body.len(),
        "the mp3 is not smaller than the wav, so the encode did nothing"
    );

    // ⚠ A stem index past the end is refused the same way an unknown route is,
    // so a phone probing indices learns nothing about how many parts there are.
    let (status, _) = get(&format!("/stem/99.wav?t={secret}")).expect("no answer");
    assert_eq!(status, 403);

    // ⛔⛔ **THE FAMILY'S LOOK, FROM THE PROCESS.** Every render and the kit's
    // sheet, without a token (the page needs them before it can present one),
    // with the right type, and byte for byte the files in the repository.
    for asset in wavelyne_link::assets::ASSETS {
        let (status, head, body) = exchange(asset.path).expect("no answer");
        assert_eq!(status, 200, "{} was not served", asset.path);
        assert!(
            head.contains(&format!("Content-Type: {}\r\n", asset.content_type)),
            "{} came back as {head}",
            asset.path
        );
        assert!(
            body == repository_file(asset.path),
            "{} is not the repository's file",
            asset.path
        );
    }
    let (_, head, _) = exchange("/ui-kit/theme.css").expect("no answer");
    assert!(
        head.contains("Content-Type: text/css; charset=utf-8\r\n"),
        "{head}"
    );
    let (_, head, _) = exchange("/ui/fader/dark/knob_atlas.webp").expect("no answer");
    assert!(head.contains("Content-Type: image/webp\r\n"), "{head}");

    // ⚠ And a path beside them that is not one of them is refused like any
    // other unknown route — nothing near the art is a directory.
    for unknown in [
        "/ui/fader/dark/fader_track.webp",
        "/ui/fader/dark/../../../Cargo.toml",
        "/ui-kit/manifest.json",
    ] {
        let (status, _) = get(unknown).expect("no answer");
        assert_eq!(status, 403, "{unknown} was answered");
    }

    // ⛔⛔ **THE LIVE STREAM AT THE DESK — TASK-437.** The mix as Ogg Opus, which
    // a phone's `<audio>` plays; ⚠ behind the secret like every other session
    // route, so a stranger on the Wi-Fi hears nothing.
    let (status, _) = get("/stream").expect("no answer");
    assert_eq!(status, 403, "the stream was served with no token");
    let (status, head, ogg) = exchange(&format!("/stream?t={secret}")).expect("no answer");
    assert_eq!(status, 200, "the stream was refused with the secret");
    assert!(head.contains("Content-Type: audio/ogg\r\n"), "{head}");
    assert_eq!(&ogg[0..4], b"OggS", "the stream is not an Ogg file");
    assert!(
        ogg.windows(8).any(|window| window == b"OpusHead"),
        "the stream carries no OpusHead, so no player knows what it is"
    );
    // ⚠ Encoded once: the second ask is the same bytes, not a second encode.
    let (_, again) = get(&format!("/stream?t={secret}")).expect("no answer");
    assert!(
        again == ogg,
        "the stream came back different the second time"
    );

    // ⛔⛔ **THE PHONE'S *GENERATE* — TASK-617 (TASK-437N).** Shut until the
    // application says the desk's MIDI Master has the door; a press is refused
    // while it is shut, refused without the secret, and — open — passed back
    // to the application as one line on `stdout`.
    let door = |secret: &str| {
        let (status, body) = get(&format!("/door?t={secret}")).expect("no answer");
        assert_eq!(status, 200, "the door was refused with the secret");
        String::from_utf8_lossy(&body).into_owned()
    };
    assert_eq!(
        door(&secret),
        "{\"generate\":false}",
        "the door was open before anyone said so"
    );
    let (status, _) = get(&format!("/generate?t={secret}")).expect("no answer");
    assert_eq!(status, 403, "⛔ a press was taken with the door shut");
    let tell = |sidecar: &mut Sidecar, line: &str| {
        let stdin = sidecar.0.stdin.as_mut().expect("the sidecar's stdin");
        writeln!(stdin, "{line}")
            .and_then(|()| stdin.flush())
            .expect("the door word went");
    };
    tell(&mut sidecar, wavelyne_link::mixsir::DOOR_OPEN);
    let until = std::time::Instant::now() + PATIENCE;
    while door(&secret) != "{\"generate\":true}" {
        assert!(
            std::time::Instant::now() < until,
            "⛔ the door never opened"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // ⛔ No secret, no press — and nothing comes down the pipe for it.
    let (status, _) = get("/generate").expect("no answer");
    assert_eq!(status, 403, "⛔ a press was taken with no token");
    let (status, body) = get(&format!("/generate?t={secret}")).expect("no answer");
    assert_eq!(status, 200, "the press was refused with the door open");
    assert_eq!(body, wavelyne_link::mixsir::PRESS_JSON.as_bytes());
    let pressed = sidecar
        .1
        .recv_timeout(PATIENCE)
        .expect("⛔ the press never reached stdout");
    assert_eq!(pressed.trim(), wavelyne_link::mixsir::PRESSED);
    assert!(
        sidecar.1.try_recv().is_err(),
        "⛔ one press said more than once, or the press without a token was passed on"
    );
    // ⚠ And shut again, it is refused again.
    tell(&mut sidecar, wavelyne_link::mixsir::DOOR_SHUT);
    let until = std::time::Instant::now() + PATIENCE;
    while door(&secret) != "{\"generate\":false}" {
        assert!(std::time::Instant::now() < until, "⛔ the door never shut");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (status, _) = get(&format!("/generate?t={secret}")).expect("no answer");
    assert_eq!(status, 403, "⛔ a press was taken after the door shut");

    // ⛔ **A SECOND SIDECAR ON A TAKEN PORT SAYS SO, BY ITS EXIT CODE** — the
    // application turns it into *another program is using the port* rather than
    // a QR that leads nowhere. ⚠ While the first one still holds the port.
    let mut second = spawn(&path).expect("the second sidecar did not start");
    let (said, _) = first_line(&mut second);
    let status = ended(&mut second).expect("⛔ a sidecar on a taken port kept running");
    assert_eq!(
        status.code(),
        Some(wavelyne_link::mixsir::exit::PORT_TAKEN),
        "a sidecar on a taken port ended with {status:?}"
    );
    assert_eq!(said, None, "a sidecar on a taken port said it was ready");

    // ⛔⛔ **THE PIPE CLOSING IS THE EXIT SIGNAL — WHILE IT SERVES, TOO.** Its
    // header promises no sidecar outlives the application holding a port open;
    // the application closing `stdin` is what an exit, a crash or *Stop* does.
    drop(sidecar.0.stdin.take());
    assert!(
        ended(&mut sidecar.0).is_some(),
        "⛔⛔ the sidecar kept serving after its stdin closed — a phone could go on \
         pulling the song off a laptop whose DAW has gone"
    );
}
