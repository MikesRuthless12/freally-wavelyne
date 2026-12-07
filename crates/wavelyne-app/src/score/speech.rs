//! ⛔⛔ **READ ALOUD'S VOICE ON LINUX** — Phase M5, TASK-404 (Handscore's PRD FR-101; its owner
//! instruction 38). `tts_speak` and `tts_stop`, Handscore's two commands under its names.
//!
//! Windows and macOS speak from the page, through the web view's `speechSynthesis` — a front end
//! for the voices the system has (SAPI and OneCore, AVSpeechSynthesis). WebKitGTK usually has
//! none, so on Linux the page asks the bridge, which runs the user's own Speech Dispatcher
//! (`spd-say`) or `espeak-ng`; with neither, the reader bar says no voice is installed.
//!
//! ▶ **Carried from Freally Handscore's `plugin/src/speech.rs` at `7949472`** (itself Freally
//! Teleprompt's `src-tauri/src/tts.rs`), unchanged but for the bridge's own argument reading. ⛔ It
//! needs **no new dependency**: `std::process` runs the programs.
//!
//! - ⛔ **Never bundled, and no voice model ships** (charter rule 2): both programs are the user's
//!   own, and GPL — calling what the user installed keeps the licence's line at the process's edge.
//! - ⛔ **Never the audio thread, never the mix**: the system speaks on its own output, and a
//!   program is never left running — `spd-say` (which hands its text over and exits) is run and
//!   waited for on the dispatcher's own thread, in order (`Dispatch`, 425.2), espeak-ng (which
//!   speaks until it is done) held until Stop or the next reading ends it (`Speaker`, 425.2).
//! - ⛔ **Never waited for under the session's lock** (425.2, AR14): the bridge answers both
//!   commands holding it, so nothing here waits on a program but espeak-ng's own end, which a
//!   kill makes at once.
//! - ⚠ Reads, in the registry's terms: neither changes the project.

use serde::Deserialize;
use serde_json::Value;

use super::registry::Reading;
use super::wire::BridgeError;

/// The most text one call speaks (a lesson step is a few hundred characters).
pub const MAX_TEXT: usize = 20_000;

/// The user's own speech programs: Speech Dispatcher's, then espeak-ng.
pub const PROGRAMS: (&str, &str) = ("spd-say", "espeak-ng");

/// The refusal a speech that could not start answers with (Handscore's key, already in the
/// page's catalogues: *"Speech could not start: {{reason}}"*).
const SPEECH_FAILED: &str = "error.speechFailed";

/// `tts_speak`'s arguments: the text, and the Web Speech rate (1.0 a voice's own pace).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TtsSpeak {
    text: String,
    rate: f32,
}

/// Speak `text` at `rate` (the Web Speech multiplier: 1.0 is a voice's own pace). Linux only;
/// elsewhere it refuses, so a page that asked by mistake speaks through `speechSynthesis`.
///
/// # Errors
/// Neither program could be started (or this is not Linux): why, in words.
pub fn speak(text: &str, rate: f32) -> Result<(), String> {
    speak_with(PROGRAMS, text, rate)
}

/// [`speak`] through `programs` (the tests' stand-ins).
///
/// # Errors
/// As [`speak`].
pub fn speak_with(programs: (&str, &str), text: &str, rate: f32) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let (spd_say, espeak) = programs;
        // A new reading replaces the one before rather than queueing after it —
        // or speaking over it: an espeak-ng still talking is stopped first.
        let _ = SPEAKER.hush();
        // ⛔ 425.2 (AR14): Speech Dispatcher's cancel is STARTED here — which is how
        // its absence is learnt — and waited for on the dispatcher's thread, the
        // reading run there after it: never waited for under the session's lock,
        // and never cancelled by the very cancel sent before it.
        if let Ok(cancel) = Command::new(spd_say).arg("-C").spawn() {
            DISPATCH.send(Job::Reap(cancel));
            let mut reading = Command::new(spd_say);
            reading.args(spd_reading(text, rate));
            DISPATCH.send(Job::Run(reading));
            return Ok(());
        }
        // ⛔ Held, not only reaped: it speaks until Stop or the next reading.
        Command::new(espeak)
            .args(espeak_reading(text, rate))
            .spawn()
            .map(|child| {
                let _ = SPEAKER.hold(child);
            })
            .map_err(|e| format!("no speech program (speech-dispatcher or espeak-ng): {e}"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (programs, text, rate);
        Err("speech here is the page's own (speechSynthesis)".into())
    }
}

/// `spd-say`'s arguments for `text` at `rate`: ⛔ in English (`-l en`) — the
/// lesson's text is English (the owner, 2026-11-04), and the system's own
/// language read it in another voice (425.2, BR10's twin on Linux). Speech
/// Dispatcher's rate runs −100..=100 around a voice's own pace; ⛔ `--` ends
/// the options, so a text starting with a dash is said, never read as a flag.
#[cfg(any(target_os = "linux", test))]
fn spd_reading(text: &str, rate: f32) -> Vec<String> {
    #[allow(clippy::cast_possible_truncation)]
    let spd = ((rate - 1.0) * 50.0).round().clamp(-100.0, 100.0) as i32;
    ["-l", "en", "-r", &spd.to_string(), "--", text]
        .map(str::to_owned)
        .to_vec()
}

/// `espeak-ng`'s arguments for `text` at `rate`: ⛔ its English voice (`-v en`,
/// as [`spd_reading`]); words a minute, about 175 at a voice's own pace; ⛔ `--`
/// ends the options, as for [`spd_reading`].
#[cfg(any(target_os = "linux", test))]
fn espeak_reading(text: &str, rate: f32) -> Vec<String> {
    #[allow(clippy::cast_possible_truncation)]
    let wpm = (rate * 175.0).round().clamp(80.0, 500.0) as i32;
    ["-v", "en", "-s", &wpm.to_string(), "--", text]
        .map(str::to_owned)
        .to_vec()
}

/// ⛔⛔ **SPEECH DISPATCHER'S COMMANDS, RUN IN ORDER ON A THREAD OF THEIR OWN** —
/// 425.2's `/code-review` (AR14). ▶ `spd-say -C` was run with `.status()` by
/// `tts_stop` and `tts_speak`, which the bridge answers holding the session's
/// lock: a Speech Dispatcher slow to answer held every command of every window
/// until it did. ⛔ Each command is handed here and run on this thread, one after
/// another — so nobody waits for one, and a cancel still lands after the reading
/// before it and before the reading after it.
/// ⚠ Started the first time it is handed something; with no thread (one could
/// not be started), a command handed to it is not run.
#[cfg(any(target_os = "linux", test))]
struct Dispatch(std::sync::OnceLock<Option<std::sync::mpsc::Sender<Job>>>);

/// One thing for the dispatcher to do.
#[cfg(any(target_os = "linux", test))]
enum Job {
    /// A program run, and waited for.
    Run(std::process::Command),
    /// A program already started, waited for — so it is never a zombie.
    /// ⚠ Started only on Linux (`speak_with`).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Reap(std::process::Child),
    /// Told once every job handed before it has run.
    Settled(std::sync::mpsc::Sender<()>),
}

#[cfg(any(target_os = "linux", test))]
impl Job {
    fn run(self) {
        match self {
            Self::Run(mut command) => {
                let _ = command.status();
            }
            Self::Reap(mut child) => {
                let _ = child.wait();
            }
            Self::Settled(told) => {
                let _ = told.send(());
            }
        }
    }
}

/// The one dispatching for the application.
#[cfg(target_os = "linux")]
static DISPATCH: Dispatch = Dispatch::new();

#[cfg(any(target_os = "linux", test))]
impl Dispatch {
    const fn new() -> Self {
        Self(std::sync::OnceLock::new())
    }

    /// `job` handed over: run on the dispatcher's thread after every one before it,
    /// never waited for here.
    fn send(&self, job: Job) {
        let dispatcher = self.0.get_or_init(|| {
            let (sender, jobs) = std::sync::mpsc::channel::<Job>();
            std::thread::Builder::new()
                .name("wavelyne-speech".to_owned())
                .spawn(move || {
                    // ⚠ Ends when the last sender goes (a test's own dispatcher).
                    for job in jobs {
                        job.run();
                    }
                })
                .ok()
                .map(|_| sender)
        });
        if let Some(sender) = dispatcher {
            let _ = sender.send(job);
        }
    }

    /// Whether every job handed so far has run, waiting at most `patience`.
    fn settle(&self, patience: std::time::Duration) -> bool {
        let (told, settled) = std::sync::mpsc::channel();
        self.send(Job::Settled(told));
        settled.recv_timeout(patience).is_ok()
    }
}

/// ⛔⛔ **THE PROGRAM SPEAKING NOW** — 425.2's `/code-review`. ▶ espeak-ng speaks
/// until it is done: up to [`MAX_TEXT`] characters, minutes of speech. It was
/// only waited for, on a thread — so Stop (which asked Speech Dispatcher alone)
/// left it talking, a new reading talked over it, and quitting Wavelyne left it
/// running. ⛔ It is held here instead: the next reading and Stop end it, and
/// wait for it, so it is never left running and never a zombie past the next —
/// ⚠ and quitting ends it where the application calls [`stop`] on its way out
/// (`score::stop_speaking`).
/// ⚠ Speech Dispatcher's `spd-say` hands its text to the daemon and exits at
/// once — that one is run on the dispatcher's thread (`Dispatch`), and stopped
/// with `-C`.
#[cfg(any(target_os = "linux", test))]
struct Speaker(std::sync::Mutex<Option<std::process::Child>>);

/// The one speaking for the application.
#[cfg(target_os = "linux")]
static SPEAKER: Speaker = Speaker::new();

#[cfg(any(target_os = "linux", test))]
impl Speaker {
    const fn new() -> Self {
        Self(std::sync::Mutex::new(None))
    }

    /// `child` held as the one speaking — what spoke before it stopped first:
    /// that one's end, `None` when nothing was speaking.
    fn hold(&self, child: std::process::Child) -> Option<std::process::ExitStatus> {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = held.take().and_then(end);
        *held = Some(child);
        before
    }

    /// What is speaking, stopped and waited for: its end, `None` when nothing was.
    fn hush(&self) -> Option<std::process::ExitStatus> {
        let child = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        child.and_then(end)
    }
}

/// A speech program stopped — whether or not it had finished — and waited for.
#[cfg(any(target_os = "linux", test))]
fn end(mut child: std::process::Child) -> Option<std::process::ExitStatus> {
    // ⚠ One that already finished is only waited for: the kill finds nothing.
    let _ = child.kill();
    child.wait().ok()
}

/// Stop what is being said: espeak-ng's reading ended, Speech Dispatcher's
/// cancelled — ⛔ never waited for (AR14): the bridge's `tts_stop` holds the
/// session's lock.
pub fn stop() {
    #[cfg(target_os = "linux")]
    {
        let mut cancel = std::process::Command::new(PROGRAMS.0);
        cancel.arg("-C");
        stop_through(&DISPATCH, &SPEAKER, cancel);
    }
}

/// How long the application's way out waits for Speech Dispatcher's cancel.
#[cfg(target_os = "linux")]
const EXIT_PATIENCE: std::time::Duration = std::time::Duration::from_secs(1);

/// ⛔ **What the application calls on its way out** (`score::stop_speaking`,
/// 425.2's AR10): [`stop`], and Speech Dispatcher's cancel waited for — at most
/// a second — so it reaches the daemon before the process is gone and a reading
/// never outlives Wavelyne. ⚠ Called holding no lock.
pub fn stop_for_good() {
    stop();
    #[cfg(target_os = "linux")]
    {
        let _ = DISPATCH.settle(EXIT_PATIENCE);
    }
}

/// [`stop`] through `dispatch` and `speaker`, `cancel` Speech Dispatcher's
/// cancel (the tests' stand-ins).
#[cfg(any(target_os = "linux", test))]
fn stop_through(dispatch: &Dispatch, speaker: &Speaker, cancel: std::process::Command) {
    let _ = speaker.hush();
    dispatch.send(Job::Run(cancel));
}

/// ⛔ **`tts_speak { text, rate }`** — the text said by the user's own speech program.
///
/// # Errors
/// Arguments it does not take (a text past [`MAX_TEXT`], a rate that is not a number);
/// `error.speechFailed` with why, where no program could start — and everywhere but Linux.
pub(super) fn tts_speak(
    _reading: &Reading<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked = args
        .and_then(|args| TtsSpeak::deserialize(args).ok())
        .filter(|asked| asked.text.len() <= MAX_TEXT && asked.rate.is_finite())
        .ok_or_else(|| BridgeError::bad_args("tts_speak"))?;
    speak(&asked.text, asked.rate.clamp(0.1, 10.0))
        .map_err(|reason| BridgeError::new(SPEECH_FAILED).with("reason", reason))?;
    Ok(Value::Null)
}

/// ⛔ **`tts_stop`** — what is being said, stopped. Never refuses.
///
/// # Errors
/// None: arguments are ignored, as Handscore's ignored them.
#[allow(clippy::unnecessary_wraps)]
pub(super) fn tts_stop(
    _reading: &Reading<'_>,
    _args: Option<&Value>,
) -> Result<Value, BridgeError> {
    stop();
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    /// A program that runs for half a minute unless it is stopped.
    fn long_running() -> std::process::Child {
        use std::process::{Command, Stdio};
        let mut command = if cfg!(windows) {
            let mut ping = Command::new("ping");
            ping.args(["-n", "30", "127.0.0.1"]);
            ping
        } else {
            let mut sleep = Command::new("sleep");
            sleep.arg("30");
            sleep
        };
        command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|error| panic!("a long-running program: {error}"))
    }

    /// ⛔ 425.2 (A-R): espeak-ng speaks until it is done — up to [`super::MAX_TEXT`]
    /// characters, minutes of speech. A new reading stops the one before (never
    /// two voices at once), Stop stops it, and each is waited for — never left
    /// running, never a zombie.
    #[test]
    fn a_voice_still_speaking_is_stopped_by_the_next_and_by_stop() {
        let speaker = super::Speaker::new();
        assert!(speaker.hush().is_none(), "nothing speaking yet");
        assert!(speaker.hold(long_running()).is_none(), "nothing before it");
        let stopped = speaker.hold(long_running());
        assert!(
            stopped.is_some_and(|status| !status.success()),
            "⛔ the reading before was left speaking: {stopped:?}"
        );
        let stopped = speaker.hush();
        assert!(
            stopped.is_some_and(|status| !status.success()),
            "⛔ Stop left it speaking: {stopped:?}"
        );
        assert!(speaker.hush().is_none(), "nothing left to stop");
    }

    /// ⛔⛔ 425.2 (BR10's twin on Linux): the lesson's text is English (the
    /// owner, 2026-11-04), and neither program was told — each read it in the
    /// system's own language, an English lesson in a German or Japanese voice.
    /// ⛔ English asked of both, before the `--` that ends the options.
    #[test]
    fn both_programs_read_the_lesson_in_english() {
        assert_eq!(
            super::spd_reading("-Sit tall.", 1.5),
            ["-l", "en", "-r", "25", "--", "-Sit tall."],
            "⛔ Speech Dispatcher is not asked for English"
        );
        assert_eq!(
            super::espeak_reading("-Sit tall.", 1.0),
            ["-v", "en", "-s", "175", "--", "-Sit tall."],
            "⛔ espeak-ng is not asked for English"
        );
    }

    /// A stand-in for a Speech Dispatcher slow to answer: about two seconds.
    fn slow() -> std::process::Command {
        use std::process::{Command, Stdio};
        let mut command = if cfg!(windows) {
            let mut ping = Command::new("ping");
            ping.args(["-n", "3", "127.0.0.1"]);
            ping
        } else {
            let mut sleep = Command::new("sleep");
            sleep.arg("2");
            sleep
        };
        command.stdout(Stdio::null()).stderr(Stdio::null());
        command
    }

    /// ⛔⛔ 425.2 (AR14): `tts_stop` and `tts_speak` are answered under the
    /// session's lock, and Speech Dispatcher's cancel was waited for there — a
    /// daemon slow to answer held every command of every window. Stop returns at
    /// once, espeak-ng's reading ended; the cancel still runs, and what is handed
    /// after it runs after it.
    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn stop_never_waits_for_speech_dispatcher() {
        use std::time::{Duration, Instant};
        let dispatch = super::Dispatch::new();
        let speaker = super::Speaker::new();
        let _ = speaker.hold(long_running());
        let started = Instant::now();
        super::stop_through(&dispatch, &speaker, slow());
        let waited = started.elapsed();
        assert!(
            waited < Duration::from_millis(800),
            "⛔ Stop waited {waited:?} for Speech Dispatcher's cancel"
        );
        assert!(speaker.hush().is_none(), "espeak-ng's reading was ended");
        assert!(
            dispatch.settle(Duration::from_secs(30)),
            "the cancel never ran"
        );
        assert!(
            started.elapsed() >= Duration::from_millis(1_500),
            "settled before the cancel handed first had run: {:?}",
            started.elapsed()
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn speaks_through_the_users_speech_dispatcher_at_its_rate() {
        use std::os::unix::fs::PermissionsExt;
        use std::{fs, thread, time::Duration};

        let dir = std::env::temp_dir().join(format!("wavelyne-speech-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let said = dir.join("said");
        let stub = dir.join("spd-say");
        fs::write(
            &stub,
            format!(
                "#!/bin/sh
[ \"$1\" = --ready ] && exit 0
echo \"$@\" >> '{}'
",
                said.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        // ⚠ 425.5 (`ci:linux`, a flake): a script written a moment ago can refuse
        // to start — *Text file busy* (ETXTBSY) — while a child another test's
        // thread forked during the write still holds it open, and the reading
        // then fell through to the missing espeak-ng. The stand-in is run until
        // it starts, before the test asks anything of it.
        for _ in 0..250 {
            match std::process::Command::new(&stub).arg("--ready").status() {
                Ok(_) => break,
                Err(error) if error.raw_os_error() == Some(26) => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(error) => panic!("the stand-in did not start: {error}"),
            }
        }
        let program = stub.to_str().unwrap();
        super::speak_with((program, "/nonexistent"), "-Sit tall.", 1.5).unwrap();
        let mut text = String::new();
        // ⚠ Up to 10 s: two programs run one after the other on the dispatcher's
        // thread, with the whole suite's lanes beside it.
        for _ in 0..500 {
            text = fs::read_to_string(&said).unwrap_or_default();
            if text.lines().count() >= 2 {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        // Cleared first, then said in English at +25 (1.5×), the leading dash
        // spoken, not an option.
        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            ["-C", "-l en -r 25 -- -Sit tall."]
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn with_neither_program_it_says_why() {
        let refused = super::speak_with(("/nonexistent/spd-say", "/nonexistent/espeak"), "Hi", 1.0)
            .unwrap_err();
        assert!(refused.contains("no speech program"), "{refused}");
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn elsewhere_the_page_speaks_and_the_bridge_refuses() {
        let refused = super::speak("Sit tall.", 1.0).unwrap_err();
        assert!(refused.contains("speechSynthesis"), "{refused}");
    }
}
