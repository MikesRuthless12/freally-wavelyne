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
use wavelyne_audio as _;
use rusty_mp3 as _;
use thiserror as _;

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
struct Sidecar(Child);

impl Drop for Sidecar {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Start the sidecar with the payload on its `stdin`, and wait for the port.
fn start(path: &std::path::Path) -> Option<Sidecar> {
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.as_mut()?.write_all(&payload()).ok()?;

    // ⚠ **Poll for the port rather than sleeping a fixed time.** Encoding two
    // parts to MP3 takes as long as it takes, and a fixed wait is either slow or
    // flaky on a loaded machine.
    for _ in 0..200 {
        if TcpStream::connect(("127.0.0.1", PORT)).is_ok() {
            return Some(Sidecar(child));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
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
    let Some(_sidecar) = start(&path) else {
        panic!("⛔ the sidecar did not open port {PORT} — it binds nothing, or it exited");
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
}
