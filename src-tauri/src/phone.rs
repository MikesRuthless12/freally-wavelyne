//! ⛔⛔ **MIXSIR, PAIRED: THE PHONE'S COMMANDS** — TASK-437, FR-131.
//!
//! ▶ *Send to my phone*: the song rendered with the producer's own plugins
//! (`bounce::stems_hosted`, at the phone's 48 kHz), the `wavelyne-mixsir`
//! sidecar started, a one-session secret from the operating system and the
//! stems written to its `stdin`, and — once it says it is serving — the URL and
//! its QR answered to the page. The phone opens it in a browser; the downloads
//! still play off the network, and the mixer and its export are the phone's.
//!
//! ## ⛔ The process is the pairing
//!
//! - ⛔ **No pairing, no process, no port.** The sidecar starts on the press
//!   and nowhere else, so a DAW that is never paired never trips a firewall
//!   prompt (`wavelyne-mixsir`'s header).
//! - ⛔ **A new pairing ends the old one** (`pair.rs` rule 1): its sidecar is
//!   stopped before the next starts, so the old QR is dead and the port free.
//! - ⛔ **Its `stdin` is its life.** Dropping it — *Stop*, the main window
//!   closing, the application ending or crashing — ends the sidecar; `kill` is
//!   the backstop for one that does not go.
//! - ⚠ **Five bad tokens end it from the inside** (`pair::MAX_ATTEMPTS`):
//!   [`phone_state`] sees the process gone and the page says *Stopped*.
//!
//! ⚠ **Every refusal is a catalogue key** (`wavelyne_app::phone::refused`),
//! said in the producer's language with no path in it — the sidecar's file
//! name and the OS's reason go to `stderr` only, as `room.rs` does.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;

use wavelyne_app::bounce::{self, BounceError};
use wavelyne_app::phone::{self, refused, PhonePairing};
use wavelyne_app::refusal;

use crate::{
    mixer_snapshot, publish_exported, publish_exporting, start_offline_voices, with_session, Audio,
    Plugins, Project,
};

/// ⛔ The sidecar, without a platform's extension — the name `externalBin`,
/// `scripts/build-hostproc.mjs` and the lookup share (`room.rs`'s rule).
pub const MIXSIR_BINARY: &str = "wavelyne-mixsir";

/// ⚠ An override for a conformance run or a moved layout, named the way
/// `WAVELYNE_ROOM` and `WAVELYNE_HOSTPROC` are.
pub const MIXSIR_ENV: &str = "WAVELYNE_MIXSIR";

/// ⚠ How long a sidecar is given to leave on its own once its `stdin` closed,
/// before it is killed.
const GRACE: std::time::Duration = std::time::Duration::from_millis(1_000);

/// The sidecar, while it runs.
struct Serving {
    child: Child,
    /// ⛔ Its life: dropped, the sidecar ends. `None` while the payload is
    /// being written, which happens outside the lock.
    stdin: Option<ChildStdin>,
    /// What the page was told, once the sidecar said it is serving.
    answer: Option<PhonePairing>,
    /// ⚠ Which pairing this is, so a stop or a newer pairing in the middle of
    /// one starting is told from that one finishing.
    generation: u64,
}

/// ⛔⛔ **THE PHONE'S PAIRING, OR NONE** — managed state.
#[derive(Default)]
pub struct Phone {
    held: Mutex<(u64, Option<Serving>)>,
}

impl std::fmt::Debug for Phone {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Phone").finish_non_exhaustive()
    }
}

impl Phone {
    /// ⛔ **Stops the pairing, if there is one** — the old QR dies with it.
    pub fn stop(&self) {
        let taken = self.held.lock().ok().and_then(|mut held| held.1.take());
        if let Some(serving) = taken {
            end(serving);
        }
    }

    /// ⛔ **A new sidecar, in place of any before it** (rule 1): the old one is
    /// ended first — its port freed — and the new one spawned under the same
    /// lock, so two `phone_pair`s can never both hold a process.
    fn start(&self) -> Result<(u64, ChildStdin, ChildStdout), String> {
        let mut held = self
            .held
            .lock()
            .map_err(|_| refusal::keyed(refused::FAILED, &[]))?;
        if let Some(old) = held.1.take() {
            end(old);
        }
        let mut child = spawn()?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(refusal::keyed(refused::NOT_STARTED, &[]));
        };
        held.0 += 1;
        let generation = held.0;
        held.1 = Some(Serving {
            child,
            stdin: None,
            answer: None,
            generation,
        });
        Ok((generation, stdin, stdout))
    }

    /// ⚠ **The sidecar said it is serving**: its `stdin` and the answer kept —
    /// `false` when this pairing was stopped or replaced meanwhile.
    fn serving(&self, generation: u64, stdin: ChildStdin, answer: &PhonePairing) -> bool {
        let Ok(mut held) = self.held.lock() else {
            return false;
        };
        match held.1.as_mut() {
            Some(serving) if serving.generation == generation => {
                serving.stdin = Some(stdin);
                serving.answer = Some(answer.clone());
                true
            }
            _ => false,
        }
    }

    /// ⚠ **The sidecar ended without serving**: reaped, and its exit code —
    /// `Err` when this pairing was stopped or replaced meanwhile.
    fn ended(&self, generation: u64) -> Result<Option<i32>, ()> {
        let mut held = self.held.lock().map_err(|_| ())?;
        match held.1.take() {
            Some(mut serving) if serving.generation == generation => {
                drop(serving.stdin.take());
                let code = serving.child.wait().ok().and_then(|status| status.code());
                Ok(code)
            }
            other => {
                held.1 = other;
                Err(())
            }
        }
    }

    /// ⛔ **What the page shows**: the pairing while its sidecar runs, `None`
    /// otherwise — ⚠ including after five bad tokens ended it from the inside.
    fn state(&self) -> Option<PhonePairing> {
        let mut held = self.held.lock().ok()?;
        let serving = held.1.as_mut()?;
        if matches!(serving.child.try_wait(), Ok(None)) {
            return serving.answer.clone();
        }
        if let Some(gone) = held.1.take() {
            end(gone);
        }
        None
    }
}

/// ⛔ **A sidecar ended**: its pipe closed first — the polite exit — then
/// killed if it has not gone within [`GRACE`], and reaped either way (an
/// unwaited child is a zombie on Unix).
fn end(mut serving: Serving) {
    drop(serving.stdin.take());
    let until = std::time::Instant::now() + GRACE;
    while std::time::Instant::now() < until {
        if !matches!(serving.child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let _ = serving.child.kill();
    let _ = serving.child.wait();
}

/// Starts the sidecar with its pipes — `room.rs`'s shape.
fn spawn() -> Result<Child, String> {
    // ⛔ **Where the sidecar is**, with [`MIXSIR_ENV`] winning outright — see
    // `wavelyne_host::sandbox::sidecar_binary`.
    let binary =
        wavelyne_host::sandbox::sidecar_binary(MIXSIR_BINARY, MIXSIR_ENV).map_err(|error| {
            eprintln!("wavelyne: the phone sidecar has no place: {error}");
            refusal::keyed(refused::NOT_STARTED, &[])
        })?;
    let mut command = Command::new(&binary);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // ⚠ Inherited, so a sidecar that cannot bind says why in a developer's
        // terminal; the page is told by the exit code instead.
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    {
        // ⛔ **No console window** flashing up when a producer presses the key.
        use std::os::windows::process::CommandExt;
        command.creation_flags(wavelyne_host::CREATE_NO_WINDOW);
    }
    command.spawn().map_err(|error| {
        // ⛔ **The path goes to `stderr` only** — it carries the user's name on
        // Windows (`room.rs`, the Phase 9 security review).
        eprintln!(
            "wavelyne: the phone sidecar could not start ({}): {error}",
            binary.display()
        );
        refusal::keyed(refused::NOT_STARTED, &[])
    })
}

/// ⛔ **Whether the sidecar's first line is [`phone::READY`]** — `false` when
/// it ended (or was stopped) first. ⚠ Blocks until one or the other: the
/// encode takes as long as the song does, and `phone_stop` ends the wait by
/// ending the process.
fn says_ready(stdout: ChildStdout) -> bool {
    let mut line = String::new();
    // ⚠ Bounded: a line far longer than `ready` is not the sidecar speaking.
    matches!(
        BufReader::new(stdout.take(64)).read_line(&mut line),
        Ok(count) if count > 0
    ) && line.trim() == phone::READY
}

/// ⛔⛔ **SEND TO MY PHONE** — the render, the sidecar, the secret, and the
/// URL with its QR once it is serving.
///
/// ⚠ `async` (HR8): it renders the whole song once per part. The bar is the
/// export's own (`publish_exporting`), cleared on every path out.
///
/// # Errors
/// A catalogue-keyed refusal (`phone::refused`), or a render's own sentence.
#[tauri::command(async)]
pub fn phone_pair(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    paired: tauri::State<'_, Phone>,
) -> Result<PhonePairing, String> {
    // ⛔ Rule 1 first: the old QR is dead from this press, and the port free.
    paired.stop();

    // ⚠ Asked before a render: a machine with no network learns it in a
    // moment, not after the song has rendered.
    let address = phone::lan_ipv4().ok_or_else(|| refusal::keyed(refused::NO_NETWORK, &[]))?;

    let (mixer, projection) = mixer_snapshot(&audio)?;
    let copy = with_session(&project, |session| session.project().clone())?;
    if bounce::song_frames(&copy, phone::RATE) == 0 {
        return Err(refusal::keyed(refused::EMPTY, &[]));
    }
    if bounce::stem_count(&copy) > phone::MAX_PARTS {
        let most = (phone::MAX_PARTS - 1).to_string();
        return Err(refusal::keyed(refused::TOO_MANY_PARTS, &[("most", most)]));
    }

    // ⛔⛔ **THE PRODUCER'S PLUGINS, THE RENDER'S OWN INSTANCES** — TASK-368's
    // rule, as `export_companion` keeps it: a sandbox per plugin started from
    // what the session's holds now, at the phone's 48 kHz, closed when
    // `voices` drops below. ⚠ The export bar says so while they start.
    let mut voices = start_offline_voices(&app, &plugins, &copy, phone::RATE);
    let rendered = bounce::stems_hosted(
        &copy,
        &mixer,
        &projection,
        phone::RATE,
        &mut voices,
        &|progress| publish_exporting(&app, &progress),
    );
    publish_exported(&app);
    drop(voices);
    let stems = rendered.map_err(|error| match error {
        BounceError::Empty => refusal::keyed(refused::EMPTY, &[]),
        other => other.to_string(),
    })?;
    let parts: Vec<String> = stems
        .iter()
        .enumerate()
        .map(|(at, stem)| phone::part_name(stem, at))
        .collect();

    // ⛔ **The secret, from the operating system's own source** — the one place
    // that decides what random means (`pair::Pairing::open` takes bytes).
    let mut secret = [0_u8; phone::SECRET_BYTES];
    getrandom::fill(&mut secret).map_err(|_| refusal::keyed(refused::NO_RANDOM, &[]))?;

    let (generation, mut stdin, stdout) = paired.start()?;
    // ⚠ Outside the lock: a whole song through a pipe. A sidecar that ended
    // early (the port taken) closes it, and its exit code says why below.
    let wrote = phone::write_payload(&mut stdin, &secret, &stems);
    drop(stems);
    let ready = wrote.is_ok() && says_ready(stdout);
    if !ready {
        drop(stdin);
        return Err(match paired.ended(generation) {
            Ok(code) => refusal::keyed(phone::ended_why(code), &[]),
            Err(()) => refusal::keyed(refused::STOPPED, &[]),
        });
    }

    let url = phone::pairing_url(address, &secret);
    secret.fill(0);
    let answer = PhonePairing {
        qr: phone::qr(&url)?,
        url,
        parts,
    };
    if !paired.serving(generation, stdin, &answer) {
        return Err(refusal::keyed(refused::STOPPED, &[]));
    }
    Ok(answer)
}

/// ⛔ **Stop sending to the phone** — the sidecar ends and the QR is dead.
/// ⚠ `async`: ending a process may wait out its grace.
#[tauri::command(async)]
pub fn phone_stop(paired: tauri::State<'_, Phone>) {
    paired.stop();
}

/// ⛔ **The pairing while it serves, or `None`** — asked as the section opens
/// and while it shows a QR, so five bad tokens show as *Stopped*.
#[tauri::command(async)]
pub fn phone_state(paired: tauri::State<'_, Phone>) -> Option<PhonePairing> {
    paired.state()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where `cargo` put the sidecar, or `None` if it was not built.
    fn sidecar() -> Option<std::path::PathBuf> {
        let exe = std::env::current_exe().ok()?;
        wavelyne_host::sandbox::sidecar_candidates(exe.parent()?, MIXSIR_BINARY)
            .into_iter()
            .find(|candidate| candidate.is_file())
    }

    /// One stem of half a second, at the phone's rate.
    fn stems() -> Vec<bounce::Stem> {
        vec![bounce::Stem {
            track: None,
            name: "Song".to_owned(),
            #[allow(clippy::cast_precision_loss)]
            samples: (0..48_000)
                .map(|at| (at as f32 * 0.03).sin() * 0.3)
                .collect(),
            sample_rate: phone::RATE,
        }]
    }

    /// ⛔⛔ **A NEW PAIRING ENDS THE OLD ONE, AND STOP ENDS IT ALL** — against
    /// the real sidecar, because what is being proven is what happens to the
    /// processes and the port.
    #[test]
    #[ignore = "it listens on MixSir's fixed port 7434, so it is run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn a_new_pairing_ends_the_old_and_stop_ends_the_last() {
        if sidecar().is_none() {
            println!(
                "⚠ SKIPPED: wavelyne-mixsir is not built. \
                 Run `cargo build -p wavelyne-link --bin wavelyne-mixsir` first."
            );
            return;
        }
        let paired = Phone::default();
        let mut first_secret = [1_u8; phone::SECRET_BYTES];
        let mut pairs = Vec::new();
        for round in 0..2_u8 {
            let (generation, mut stdin, stdout) = paired.start().expect("the sidecar started");
            first_secret[0] = round;
            phone::write_payload(&mut stdin, &first_secret, &stems()).expect("the stems went");
            assert!(
                says_ready(stdout),
                "⛔ round {round}: the sidecar never said ready"
            );
            let answer = PhonePairing {
                url: format!("round {round}"),
                qr: phone::qr("x").expect("a QR"),
                parts: vec!["Song".to_owned()],
            };
            assert!(paired.serving(generation, stdin, &answer));
            assert_eq!(
                paired.state().map(|state| state.url),
                Some(answer.url.clone())
            );
            pairs.push(generation);
        }
        // ⚠ The second bound 7434 — so the first had gone, its port free.
        assert!(pairs[1] > pairs[0]);
        paired.stop();
        assert!(
            paired.state().is_none(),
            "⛔ a stopped pairing is still served"
        );
        // ⚠ And the port is free again: a stopped sidecar holds nothing.
        let free = std::net::TcpListener::bind(("0.0.0.0", phone::PORT));
        assert!(
            free.is_ok(),
            "⛔ port {} is still held after Stop",
            phone::PORT
        );
    }

    #[test]
    fn stopping_a_pairing_that_never_started_is_not_an_error() {
        // ⚠ The main window's close stops it whether a phone was paired or not.
        let paired = Phone::default();
        paired.stop();
        assert!(paired.state().is_none());
    }

    #[test]
    fn a_stale_pairing_cannot_claim_a_newer_ones_place() {
        // ⚠ A pairing stopped while it started must not put itself back.
        let paired = Phone::default();
        assert_eq!(paired.ended(7), Err(()));
    }
}
