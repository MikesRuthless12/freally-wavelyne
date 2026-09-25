//! Crash reporting — § F-28.
//!
//! ⛔ **The rule, and it is charter rule 3:** a report is written **locally**,
//! shown to the user **in full**, and leaves the machine **only if they choose
//! to send it**. Nothing is ever transmitted automatically. Wavelyne does not make
//! the request even when the user does — it hands a URL to their browser.
//!
//! ## The two failure classes
//!
//! | What happened | What the user sees | What is written |
//! |---|---|---|
//! | A Rust panic | The application closes | `panic-<epoch-seconds>.txt` |
//! | A React render throw | A panel becomes a dead rectangle | `page-<epoch-seconds>.txt` |
//!
//! ⚠ The second one is not described as a crash by the person it happens to.
//! They say *"the panel went blank"* — the audio thread runs none of that code,
//! so playback keeps going and the project keeps its state. Settings → General
//! is how they learn otherwise.
//!
//! ## ⛔ What a report must never contain
//!
//! Never the project, never a file path from the user's disk, never a room
//! code, never a peer's address, never anything about anyone else in the room.
//! [`redact`] is the only thing standing between a backtrace and a username, and
//! it is tested against the shapes that actually appear rather than against the
//! ones that are easy to write a test for.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use ts_rs::TS;

use crate::store;

/// ⚠ Twenty, and the cap is short on purpose: § F-28 says **do not ask a user
/// to reproduce before collecting the file**, because an afternoon's work
/// pushes the one you want out of the window.
pub const KEEP: usize = 20;

/// Which of the two failure classes a report is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "lowercase")]
pub enum CrashKind {
    /// The application closed.
    Panic,
    /// A panel went blank and playback carried on.
    Page,
}

impl CrashKind {
    /// The filename prefix, which is also how a report is recognised later.
    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Panic => "panic",
            Self::Page => "page",
        }
    }
}

/// One report on disk, as the front end needs to list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct CrashReport {
    /// The file's name. ⚠ Also the **identity** a dismissal is recorded against.
    pub name: String,
    /// Epoch seconds, parsed from the name.
    #[ts(type = "number")]
    pub at: i64,
    /// `panic` or `page`.
    pub kind: CrashKind,
}

/// Now, in epoch seconds. ⚠ Zero if the clock is before 1970, which is a
/// machine problem rather than a reason to lose the report.
fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0))
}

/// Is this the start of an absolute path?
fn starts_absolute_path(rest: &str) -> bool {
    // `/home/…`, `\\server\share`, `C:\…`, `C:/…`
    if rest.starts_with('/') || rest.starts_with("\\\\") {
        return true;
    }
    let bytes = rest.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

/// How many bytes at the start of `token` are an address, if any.
///
/// ⛔ **A length, not a yes/no.** The old rule asked "is this whole token an
/// address?", and the token runs to the next space — so `10.0.0.5 failed.`
/// carried the full stop, split into five parts instead of four, and **failed
/// open**. Answering with a length redacts the address and leaves the sentence.
fn address_len(token: &str) -> Option<usize> {
    ipv4_len(token).or_else(|| ipv6_len(token))
}

/// Counts the digits at `from`, up to `most` of them.
fn digit_run(token: &str, from: usize, most: usize) -> usize {
    token[from..]
        .bytes()
        .take_while(u8::is_ascii_digit)
        .take(most)
        .count()
}

/// `1.2.3.4`, and `1.2.3.4:8080` — ⛔ **the port too.** `SocketAddr`'s own
/// `Display` writes `host:port`, which is the single likeliest way a peer
/// address reaches a backtrace, and half an address is still an address.
fn ipv4_len(token: &str) -> Option<usize> {
    let mut consumed = 0;
    for group in 0..4 {
        if group > 0 {
            if token.as_bytes().get(consumed) != Some(&b'.') {
                return None;
            }
            consumed += 1;
        }
        let digits = digit_run(token, consumed, 4);
        if digits == 0 || digits > 3 {
            return None;
        }
        consumed += digits;
    }
    if token.as_bytes().get(consumed) == Some(&b':') {
        let digits = digit_run(token, consumed + 1, 6);
        if (1..=5).contains(&digits) {
            consumed += 1 + digits;
        }
    }
    Some(consumed)
}

/// `fe80::1`, `2001:db8:…:7334`, and the `::1` inside `[::1]:9000`.
///
/// ⚠ Either a `::` or a full eight groups is required, so a clock reading
/// `10:30:45` is not mistaken for an address — a report whose timestamps are
/// scrubbed is not a report.
fn ipv6_len(token: &str) -> Option<usize> {
    let end = token
        .bytes()
        .take_while(|b| b.is_ascii_hexdigit() || *b == b':')
        .count();
    let candidate = token.get(..end)?;
    let colons = candidate.matches(':').count();
    if !candidate.contains("::") && colons != 7 {
        return None;
    }
    if colons < 2 || !candidate.bytes().any(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(end)
}

/// Where a token ends: at whitespace, or at a quote or bracket.
fn token_end(text: &str, from: usize) -> usize {
    text[from..]
        .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | ']' | '>' | ','))
        .map_or(text.len(), |offset| from + offset)
}

/// Removes everything a report must never carry.
///
/// ⛔ **Absolute paths, and IP addresses.** A Rust backtrace is full of
/// `C:\Users\<name>\.cargo\registry\…`, and a username is personal data that
/// nobody consented to send when they pressed *Copy*. ⚠ **Relative paths are
/// kept** — `src/main.rs:42` is ours, it names no one, and without it a report
/// is a list of addresses.
///
/// ⛔ **An absolute path is redacted to the end of its line.** The obvious rule
/// — stop at whitespace — is wrong, and wrong in the worst direction: real paths
/// have spaces in them (`C:\Users\Ægir Þórsson\Music\my track (final).wavelyne`),
/// so stopping at the first space redacts the drive letter and leaks the
/// surname, the folder and the project's name. ⚠ The cost is any prose that
/// happens to follow a path on the same line. That is a real cost and it is
/// paid deliberately: a backtrace puts one frame per line, and losing a few
/// words is not comparable to publishing somebody's name.
///
/// ⚠ Hand-written rather than a regex crate: it is three rules, it runs on the
/// panic path where a dependency's own allocation is a second way to fail, and
/// the tests below fuzz it with the shapes that actually appear.
#[must_use]
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    let mut previous: Option<char> = None;

    while index < text.len() {
        // ⚠ Only ever slice at a character boundary; a backtrace can carry
        // any UTF-8 at all, including inside a path.
        if !text.is_char_boundary(index) {
            index += 1;
            continue;
        }
        let rest = &text[index..];

        // ⛔ A path only starts at a **boundary**. Without this the `/` in
        // `src/main.rs:42` reads as the start of an absolute path and the
        // scanner eats the rest of the line — taking with it the one frame in
        // the backtrace that is actually ours. Watched happening.
        let at_boundary = match previous {
            None => true,
            Some(c) => c.is_whitespace() || "\"'(=[<".contains(c),
        };

        if at_boundary && starts_absolute_path(rest) {
            out.push_str("<path>");
            // ⛔ To the end of the line, not to the next space — see above.
            index = rest.find('\n').map_or(text.len(), |offset| index + offset);
            previous = Some('\n');
            continue;
        }

        let end = token_end(text, index);
        if at_boundary && end > index {
            if let Some(length) = address_len(&text[index..end]) {
                out.push_str("<address>");
                // ⚠ Only the address, so the prose after it survives.
                index += length;
                previous = Some(' ');
                continue;
            }
        }

        let ch = rest.chars().next().unwrap_or(' ');
        out.push(ch);
        index += ch.len_utf8();
        previous = Some(ch);
    }

    out
}

/// The body of a report: what happened, and what this build is.
///
/// ⛔ App version, OS, architecture, and the message. **Nothing about the
/// machine's owner** — § F-28's list stops exactly where personal data starts,
/// and the audio device, plugin list and buffer size join it in Phase 2 and
/// Phase 6 **by name and version only**.
#[must_use]
pub fn compose(kind: CrashKind, message: &str, detail: &str) -> String {
    let mut report = String::new();
    let _ = writeln!(report, "Freally Wavelyne crash report");
    let _ = writeln!(report, "kind:      {}", kind.prefix());
    let _ = writeln!(report, "version:   {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(report, "target:    {}", crate::BuildInfo::current().target);
    let _ = writeln!(report, "at:        {} (epoch seconds)", now_seconds());
    let _ = writeln!(report);
    let _ = writeln!(report, "{}", redact(message));
    if !detail.trim().is_empty() {
        let _ = writeln!(report);
        let _ = writeln!(report, "{}", redact(detail));
    }
    report
}

/// Writes a report and prunes the folder back to [`KEEP`].
///
/// # Errors
/// Any filesystem failure. ⚠ On the panic path the caller ignores it: there is
/// nowhere left to report a failure to report.
pub fn write(kind: CrashKind, message: &str, detail: &str) -> io::Result<PathBuf> {
    let dir = store::crash_dir().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "this machine has no data directory",
        )
    })?;
    let path = write_in(&dir, kind, message, detail)?;
    prune(KEEP);
    Ok(path)
}

/// The same, into a directory the caller names.
///
/// ⚠ Exists so retention and naming can be tested against a temporary folder
/// rather than against a developer's real crashes.
///
/// # Errors
/// Any filesystem failure.
pub fn write_in(dir: &Path, kind: CrashKind, message: &str, detail: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;

    // ⛔ **The second is not unique enough.** A boundary catch whose retry
    // render throws again is two page reports in the same second, and two
    // threads can panic together — with the timestamp alone the second one
    // silently replaced the first, on a feature whose whole rule is "never ask
    // a user to reproduce before collecting the file".
    let at = now_seconds();
    let report = compose(kind, message, detail);

    // ⛔⛔ IA9 — **THE NAME IS CLAIMED AND CREATED IN ONE CALL.** It was chosen
    // with `exists()` and then written with `fs::write`, and two threads
    // panicking together both passed the check before either wrote — so the
    // second silently replaced the first. `create_new` makes the check and the
    // claim one operation, and the loser of a race simply takes the next name.
    //
    // ⛔ A plain write, not the atomic sibling-and-rename `store` uses. On a
    // panic the process is going: a rename is a second syscall that may not
    // happen, and half a report is worth more than no report. Nothing reads
    // these while they are being written.
    for suffix in 1..=MAX_SAME_SECOND {
        let path = if suffix == 1 {
            dir.join(format!("{}-{}.txt", kind.prefix(), at))
        } else {
            dir.join(format!("{}-{}-{}.txt", kind.prefix(), at, suffix))
        };
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                use std::io::Write as _;
                file.write_all(report.as_bytes())?;
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "every name for a report in this second is taken",
    ))
}

/// ⚠ **How many reports one second may hold** — a bound on the name search, far
/// past any real burst: [`KEEP`] prunes to twenty anyway.
const MAX_SAME_SECOND: u32 = 10_000;

/// Every report on disk, newest first.
#[must_use]
pub fn list() -> Vec<CrashReport> {
    store::crash_dir()
        .map(|dir| list_in(&dir))
        .unwrap_or_default()
}

/// The same, for a directory the caller names.
///
/// ⚠ Split out so retention can be tested against a temporary directory.
/// ⛔ A retention test that ran against the real crash folder would delete a
/// developer's actual reports, which is the one thing this module exists to
/// avoid doing.
#[must_use]
pub fn list_in(dir: &Path) -> Vec<CrashReport> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut reports: Vec<CrashReport> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (prefix, rest) = name.split_once('-')?;
            let kind = match prefix {
                "panic" => CrashKind::Panic,
                "page" => CrashKind::Page,
                _ => return None,
            };
            // ⛔ `<at>` or `<at>-<n>`, and nothing else. The counter exists
            // because two reports can share a second; a listing that could not
            // read the name would leave the second one invisible to Settings
            // and beyond the reach of the prune — written, and lost.
            let stem = rest.strip_suffix(".txt")?;
            let (at, counter) = match stem.split_once('-') {
                None => (stem, None),
                Some((at, counter)) => (at, Some(counter)),
            };
            if let Some(counter) = counter {
                counter.parse::<u32>().ok()?;
            }
            let at = at.parse::<i64>().ok()?;
            Some(CrashReport { name, at, kind })
        })
        .collect();

    // ⚠ Newest first, so `list().first()` is the report Settings names and
    // `skip(KEEP)` is the tail to drop.
    reports.sort_by_key(|report| std::cmp::Reverse(report.at));
    reports
}

/// Reads one report back, by name.
///
/// ⛔ **The name is checked against the listing rather than joined onto the
/// directory.** A name that came from the front end is untrusted input, and
/// `../../../etc/passwd` joined onto a path is the oldest file-read bug there
/// is.
#[must_use]
pub fn read(name: &str) -> Option<String> {
    if !list().iter().any(|report| report.name == name) {
        return None;
    }
    fs::read_to_string(store::crash_dir()?.join(name)).ok()
}

/// Drops the oldest reports until only `keep` remain.
pub fn prune(keep: usize) {
    if let Some(dir) = store::crash_dir() {
        prune_in(&dir, keep);
    }
}

/// The same, for a directory the caller names.
///
/// ⚠ Deletion failures are ignored on purpose: a file that will not delete
/// is a locked file, and the alternative to leaving it is refusing to write the
/// report that prompted the prune.
pub fn prune_in(dir: &Path, keep: usize) {
    for report in list_in(dir).into_iter().skip(keep) {
        let _ = fs::remove_file(dir.join(&report.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_the_build_and_not_the_machine() {
        let report = compose(CrashKind::Page, "something went wrong", "");
        assert!(report.contains(env!("CARGO_PKG_VERSION")));
        assert!(report.contains("something went wrong"));
        // ⛔ § F-28's list stops where personal data starts.
        assert!(!report.to_lowercase().contains("user"));
    }

    #[test]
    fn redaction_removes_a_windows_path_and_keeps_the_relative_one() {
        // ⛔ The shape that actually appears in a Rust backtrace on Windows:
        // one frame per line, ours and the registry's interleaved.
        let text = concat!(
            "   1: wavelyne_app::mixer::render\n",
            "             at src/main.rs:42\n",
            "   2: core::ops::function::FnOnce\n",
            "             at C:\\Users\\somebody\\.cargo\\registry\\src\\lib.rs:12\n",
        );
        let clean = redact(text);
        assert!(!clean.contains("somebody"), "{clean}");
        assert!(!clean.contains("C:\\"), "{clean}");
        // ⚠ Ours is kept: without it a report is a list of addresses.
        assert!(clean.contains("src/main.rs:42"), "{clean}");
        assert!(clean.contains("wavelyne_app::mixer::render"), "{clean}");
    }

    #[test]
    fn redaction_removes_unix_home_directories() {
        for text in [
            "/home/somebody/projects/track.wavelyne",
            "/Users/somebody/Music/Freally/track.wavelyne",
        ] {
            let clean = redact(text);
            assert!(!clean.contains("somebody"), "{clean}");
            assert!(!clean.contains("track.wavelyne"), "{clean}");
        }
    }

    #[test]
    fn redaction_removes_peer_addresses() {
        let clean = redact("peer 192.168.1.44 disconnected");
        assert!(!clean.contains("192.168"), "{clean}");
        assert!(clean.contains("<address>"), "{clean}");
        assert!(clean.contains("disconnected"), "{clean}");
    }

    #[test]
    fn redaction_survives_long_and_unusual_paths() {
        // ⛔ § F-28: "Fuzz this with a project full of long, unusual paths."
        // Deterministic rather than random, so a failure is reproducible.
        let names = [
            "C:\\Users\\Ægir Þórsson\\Music\\my track (final) [2].wavelyne",
            "/home/用户/音乐/曲.wavelyne",
            "\\\\studio-nas\\shared\\sessions\\take 12.wav",
            "/Users/a.b-c_d/Library/Application Support/Freally Wavelyne/x.wavelyne",
        ];
        for name in names {
            // ⚠ The path last on its line, which is how a report reads. Anything
            // after it on the same line goes with it — the deliberate cost of
            // not leaking a surname to the first space.
            let clean = redact(&format!("failed to open {name}\nwhile rendering"));
            assert!(clean.contains("<path>"), "{name} -> {clean}");
            assert!(clean.contains("failed to open"), "{clean}");
            assert!(clean.contains("while rendering"), "{clean}");
            assert!(!clean.contains(".wavelyne"), "{name} -> {clean}");
            assert!(!clean.contains(".wav"), "{name} -> {clean}");
            // ⛔ Nothing between the drive letter and the end of the line
            // survives — that is where the surname and the project name live.
            for leak in ["Þórsson", "用户", "studio-nas", "a.b-c_d"] {
                assert!(!clean.contains(leak), "{leak} leaked: {clean}");
            }
        }
    }

    #[test]
    fn redaction_leaves_ordinary_prose_alone() {
        // ⚠ The other direction. A redactor that eats the message leaves a
        // report nobody can act on, which is the same as no report.
        let text = "the mixer panel failed to render: cannot read property of undefined";
        assert_eq!(redact(text), text);
    }

    #[test]
    fn redaction_does_not_split_a_multibyte_character() {
        // A backtrace can carry any UTF-8 at all. Slicing mid-character panics,
        // and panicking inside the panic handler loses the report entirely.
        let text = "поток аудио — путь /home/тест/файл.wavelyne\nконец";
        let clean = redact(text);
        assert!(clean.contains("<path>"), "{clean}");
        assert!(clean.contains("конец"), "{clean}");
        assert!(!clean.contains("тест"), "{clean}");
    }

    #[test]
    fn a_version_number_is_not_an_address() {
        // ⚠ Three dotted groups, not four. A redactor that ate "1.2.3" would
        // remove the version from every report.
        assert_eq!(redact("version 1.2.3 here"), "version 1.2.3 here");
    }

    #[test]
    fn the_two_kinds_have_distinct_prefixes() {
        // The prefix is how a report is recognised on the way back in, so the
        // two must not collide.
        assert_ne!(CrashKind::Panic.prefix(), CrashKind::Page.prefix());
    }

    #[test]
    fn retention_keeps_exactly_twenty_and_drops_the_oldest() {
        // ⛔ F-28: "Newest 20 kept, the rest dropped." The cap is short on
        // purpose, so getting it wrong in the other direction — keeping too few
        // — loses the report somebody is about to ask for.
        let dir = std::env::temp_dir().join("wavelyne-crash-retention-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp directory");

        for at in 1000..1030 {
            fs::write(dir.join(format!("page-{at}.txt")), "x").expect("write");
        }
        // ⚠ Something that is not a report, to prove the prune only counts
        // its own files. A folder a user has put something in is not a folder
        // this may empty.
        fs::write(dir.join("notes.txt"), "mine").expect("write");

        prune_in(&dir, KEEP);
        let left = list_in(&dir);
        assert_eq!(left.len(), KEEP);
        // Newest first, so the newest is 1029 and the oldest kept is 1010.
        assert_eq!(left.first().map(|r| r.at), Some(1029));
        assert_eq!(left.last().map(|r| r.at), Some(1010));
        assert!(
            dir.join("notes.txt").exists(),
            "the prune deleted a stranger's file"
        );

        fs::remove_dir_all(&dir).expect("clean up");
    }

    #[test]
    fn the_listing_is_newest_first_and_ignores_anything_else() {
        let dir = std::env::temp_dir().join("wavelyne-crash-listing-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp directory");
        for name in [
            "page-200.txt",
            "panic-100.txt",
            "page-300.txt",
            "readme.md",
            "page-.txt",
        ] {
            fs::write(dir.join(name), "x").expect("write");
        }

        let listed = list_in(&dir);
        assert_eq!(
            listed.iter().map(|r| r.at).collect::<Vec<_>>(),
            vec![300, 200, 100],
            "newest first, and nothing that is not a report"
        );
        assert_eq!(listed[2].kind, CrashKind::Panic);

        fs::remove_dir_all(&dir).expect("clean up");
    }

    #[test]
    fn a_name_that_is_not_in_the_listing_is_never_read() {
        // ⛔ Path traversal. The name comes from the front end and is checked
        // against the listing rather than joined onto the directory.
        assert!(read("../../../etc/passwd").is_none());
        assert!(read("panic-1.txt/../../secret").is_none());
    }

    // ── Addresses, in the shapes they actually arrive in ──────────────────────

    #[test]
    fn an_address_at_the_end_of_a_sentence_is_still_an_address() {
        // ⛔ The token runs to the next space, so it carried the full stop —
        // five dot-separated parts, not four, and the whole check failed open.
        let out = redact("connection to 10.0.0.5 failed.");
        assert!(!out.contains("10.0.0.5"), "{out}");
        let out = redact("peer 192.168.1.44. giving up");
        assert!(!out.contains("192.168.1.44"), "{out}");
    }

    #[test]
    fn an_address_with_a_port_is_still_an_address() {
        // ⛔ `SocketAddr`'s own `Display` — the single most likely shape for a
        // peer address to reach a backtrace in.
        let out = redact("dial 192.168.1.44:8080 timed out");
        assert!(!out.contains("192.168.1.44"), "{out}");
        assert!(!out.contains("8080"), "{out}");
    }

    #[test]
    fn ipv6_is_an_address_too() {
        for line in [
            "peer fe80::1 went away",
            "bound to 2001:db8:85a3:0:0:8a2e:370:7334 already",
            "listening on [::1]:9000",
        ] {
            let out = redact(line);
            assert!(out.contains("<address>"), "{line} -> {out}");
        }
    }

    #[test]
    fn ordinary_prose_and_numbers_are_still_left_alone() {
        // The other direction, and the one that makes the rule usable: a report
        // with its version and its timestamps scrubbed is not a report.
        for line in [
            "version 1.2.3 of the plugin",
            "took 10:30:45 to load",
            "buffer 128 frames at 48000 Hz",
            "at src/main.rs:42",
        ] {
            let out = redact(line);
            assert_eq!(out, line, "redacted something it should not have");
        }
    }

    /// ⛔⛔ **IA9 — TWO THREADS PANICKING AT ONCE KEEP BOTH REPORTS.** The name
    /// was chosen with `exists()` and then written with `fs::write`: two threads
    /// between those two calls both saw the same name free, and the second
    /// silently overwrote the first — on a feature whose rule is "never ask a
    /// user to reproduce before collecting the file".
    #[test]
    fn reports_written_at_the_same_moment_are_all_kept() {
        const THREADS: usize = 24;
        let dir = std::env::temp_dir().join("wavelyne-crash-race-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp directory");

        let start = std::sync::Arc::new(std::sync::Barrier::new(THREADS));
        let written: Vec<PathBuf> = (0..THREADS)
            .map(|at| {
                let start = std::sync::Arc::clone(&start);
                let dir = dir.clone();
                std::thread::spawn(move || {
                    start.wait();
                    write_in(&dir, CrashKind::Panic, &format!("report {at}"), "").expect("writes")
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|handle| handle.join().expect("the writer did not panic"))
            .collect();

        let distinct: std::collections::BTreeSet<&PathBuf> = written.iter().collect();
        assert_eq!(
            distinct.len(),
            THREADS,
            "⛔ {} of {THREADS} reports were written over another",
            THREADS - distinct.len()
        );
        assert_eq!(list_in(&dir).len(), THREADS);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_reports_in_the_same_second_do_not_overwrite_each_other() {
        // ⛔ A boundary catch whose retry throws again is two page reports in the
        // same second — and this feature's stated rule is "never ask a user to
        // reproduce before collecting the file".
        let dir = std::env::temp_dir().join("wavelyne-crash-same-second-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp directory");

        let first = write_in(&dir, CrashKind::Page, "first", "").expect("wrote the first");
        let second = write_in(&dir, CrashKind::Page, "second", "").expect("wrote the second");
        assert_ne!(first, second);
        assert_eq!(list_in(&dir).len(), 2);
        assert!(fs::read_to_string(&first).expect("first").contains("first"));
        assert!(fs::read_to_string(&second)
            .expect("second")
            .contains("second"));
        let _ = fs::remove_dir_all(&dir);
    }
}
