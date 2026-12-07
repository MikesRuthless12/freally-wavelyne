//! ⛔ **No Tauri command may open a filesystem path the webview handed it.**
//!
//! # Why this is a source-level gate
//!
//! `SECURITY.md`: *a file path that arrives from the interface is only ever
//! accepted if Wavelyne already has a record of it* — the open project, the one
//! just chosen in a native dialog, or a recent row. A page can hand a command
//! any string; it cannot pick a file for somebody. `Session::knows` is what
//! enforces that, and it is enforced by being **called**, which no type can
//! require.
//!
//! ⚠ **This rule has now been broken twice, the same way both times.**
//!
//! 1. `project_save_as` took a path, wrote it with no check, and recorded it as
//!    *offered* — which is the list `knows` consults. One call with any string
//!    both clobbered that file and unlocked `project_open`, `project_reveal`
//!    and `project_open_read_only` for it. The gate was enforced on three
//!    commands of four and defeated by the fourth. The parameter was removed.
//! 2. `arrangement_import` (TASK-049, Phase 4) took `path: Option<String>` and
//!    used it with no check at all — and then **persisted it into the project**
//!    as `AudioSource.path`, where every later draw of that clip opens it
//!    again. Found by the Phase Gate 4 security review. The parameter was
//!    removed.
//!
//! 3. ⛔⛔ **AND THE GATE ITSELF HAD A BLIND SPOT, WHICH IS THE THIRD.** It
//!    selected commands whose parameter list contains the literal `path:` — so
//!    a command taking `rel: String`, `name: String` or `file: String` and
//!    handing it to `read_dir` **passed in silence**. ▶ Found while planning
//!    TASK-113, whose shared-folder browse is exactly a command that would have
//!    been named that way. ⚠ The rule was always *"a filesystem path from the
//!    page"*; only the **check** was about the word `path`.
//!
//! ⛔ Both of the first two parameters were **unused by Wavelyne's own front end**. `state/*.ts`
//! passed `null` or nothing in every case, because the drag source that would
//! have supplied one does not exist yet. They were pure attack surface, and
//! each survived a full phase because nothing looked.
//!
//! # The rule, stated so a machine can check it
//!
//! A command that takes a parameter named `path` **and reaches the disk or the
//! shell with it** must call `Session::knows` in its own body, or a helper of its
//! own file whose body does (R9-2: `wave1.rs`' `known`). ⚠ Everything else
//! must take no path at all and reach a native picker instead.
//!
//! ⚠ The rule is about reaching the disk, not about the parameter existing:
//! `project_recent_remove` takes a path and only drops a row out of an
//! in-memory list by name, which opens nothing and which a page could do by
//! other means anyway. Widening the rule to "no command may take a path" would
//! have flagged it, and a gate that cries about something harmless is a gate
//! people start editing to make quiet.
//!
//! ⚠ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15) — so this first asserts it found commands to check.

// ⛔ `webkit2gtk` is a dependency of this crate on Linux only, and
// `unused_crate_dependencies` is `-D warnings` — so EVERY test binary must
// name it or the Linux build fails. ⚠ The cfg must match the one in
// `Cargo.toml`, or this line will not resolve on Windows or macOS.
#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

// ⚠ Linked on every platform (TASK-367).
use freally_drag as _;
use freally_window_picture as _;

use std::fs;
use std::path::Path;

// ⛔ Every dependency this test crate links, acknowledged in one place — see
// `tests/common/mod.rs`. ⚠ `unused_crate_dependencies` is a per-crate lint, so a
// `use` inside this module satisfies it for the whole binary.
#[allow(unused_imports, dead_code)]
mod common;

/// The commands allowed to take a `path` **and act on it**, and why.
///
/// ⛔ Adding a name here is a security decision. Each of these calls
/// `Session::knows` on the string before it acts, and the test proves the call
/// is there rather than trusting this list.
const GATED: &[&str] = &[
    // Refuses a path Wavelyne has no record of, then opens it.
    "project_open",
    // The follow-up to `project_open`'s refusal, on a file it already recorded.
    "project_open_read_only",
    // Hands the path to the OS shell to show the containing folder.
    "project_reveal",
    // ⛔ **The browser's preview player**, Phase 7. Both consult
    // `preview::Roots::knows`, whose record is a folder the producer chose in a
    // NATIVE dialog — the same argument `Session::knows` makes about a project,
    // and for the same reason: a page cannot open a picker or choose a folder
    // for somebody. ⚠ `Roots::knows` canonicalises before comparing, so `..`
    // and a symlink out of the tree are both refused; the tests for that are in
    // `wavelyne_app::preview`.
    "preview_file",
    "preview_browse",
    // ⛔ **TASK-092's indexer**, and it is registered here LATE. It shipped in
    // `3a8e2db` calling `Roots::knows` correctly and never being added to this
    // list, so this gate was red for a commit — which is the gate doing its job
    // and nobody reading it. ⚠ Recorded rather than quietly fixed: a list that
    // grows without anyone noticing is the list this file exists to prevent.
    "preview_index",
    // ⛔⛔ **AND THIS ONE WAS NEVER CHECKED AT ALL UNTIL 2026-09-05.** It has
    // taken a `path: String` and read the file since Phase 7, and the parser
    // above could not see it — `#[tauri::command]` followed by `async fn`, which
    // `commands` matched only as `\nfn `. ⚠ **It calls `Roots::knows` and always
    // has**, so nothing was ever exploitable; what was missing is the thing that
    // would have said so if it stopped. ▶ Found by a security review reading the
    // parser rather than its output.
    "preview_midi",
    // ⛔ **TASK-362's intake from an explorer row** (2026-10-29). It takes the
    // row's path and lets it in only through `Roots::knows`, as the preview
    // does; the read itself happens on the intake's worker, behind
    // `intake_begin(`, which is why that is listed below.
    "intake_browsed",
    // ⛔ **TASK-380D's one-shots panel** (2026-10-31): a drum pack's file put on
    // a pad of the drum machine. It lets the row's path in only through
    // `Roots::knows`, the record the browser's preview keeps, before
    // `samples::prepare` scans and decodes it. ⚠ *Add samples…* takes no path:
    // its files come from the system's own dialog.
    "device_sample_load",
    // ⛔ **TASK-484's Find Similar** (2026-11-04): the reference a search reads,
    // and the pair an A/B audition decodes, are explorer rows — each let in only
    // through `Roots::knows`, the record the browser's preview keeps, before
    // `Reference::of` prints it or `sounded` decodes it. ⚠ Named `file` and
    // `other_file` so `PATH_NAMES` sees them: a `reference: String` is a path
    // this gate would never have looked at. Its scan takes no path at all — it
    // walks `Roots::searchable`, the producer's own folders.
    "find_similar_search",
    "find_similar_audition",
    // ⛔ **TASK-466's Wavelyne Grain Layers** (2026-11-04): the explorer's previewed file put on
    // a layer. Let in only through `Roots::knows`, as `device_sample_load` lets a pack's file onto
    // a pad, before `samples::prepare` scans and decodes it. ⚠ Its *Choose a file…* takes no
    // path (the system's own dialog), and *Find it again* walks `Roots::searchable` alone.
    "grain_layers_take",
    // ⛔ **TASK-444's Kick and Bass Match** (2026-11-04), registered LATE — R9-2, 488.2's review:
    // its kick and basses are explorer rows, each let in only through `Roots::knows` (wave1.rs'
    // `known`) before `kickbass::rank_files` or `kickbass::audition` decodes it. ⚠ Named `kick`,
    // `bass` and `basses`, which `PATH_NAMES` did not have, so this gate never looked at either.
    "kick_bass_match",
    "kick_bass_audition",
    // ⛔ **TASK-654's Wavelyne Shaper** (2026-11-14): a curve read off the explorer's previewed
    // recording. Let in only through `Roots::knows`, as `grain_layers_take` lets a previewed file
    // onto a layer, before `shaperview::from_recording` decodes it.
    "shaper_curve_from_audio",
];

/// What "acting on a path" looks like in this file.
///
/// ⚠ A command may take a path and never touch the filesystem with it —
/// `project_recent_remove` drops a row out of an in-memory list by name, which
/// a page can already do and which opens nothing. The rule is about **reaching
/// the disk or the shell**, not about the parameter existing.
const REACHES_THE_DISK: &[&str] = &[
    "File::open",
    "scan(",
    "open_path(",
    "reveal_path(",
    "session.open",
    "fs::read",
    "fs::write",
    "fs::remove",
    // ⛔ **Added because a refactor quietly removed this gate's coverage.**
    // The disk-reaching call for an import used to be `peaks::scan` inside
    // `arrangement_import`, which `scan(` matched. TASK-053A moved it into the
    // private `place_recording`, so the command's body no longer contained any
    // marker — and a future command that took a `path` from the page and handed
    // it to `place_recording` would have passed this gate in silence. Found by
    // the Phase Gate security review. ⚠ A gate that matches call names has to
    // be told when a call gets a new name.
    "place_recording(",
    "Source::open(",
    // ⛔ **Phase 6 added three new ways to reach the disk WITH A PATH, and two
    // of them reach the SHELL.** A scan spawns a process on a file; a sandbox
    // spawns one and hands it a plugin to `dlopen`. Nothing in this branch
    // takes such a path from the page — every one comes out of the scan index
    // or a native picker — but this gate matches call names, and its own
    // comment above records what happens when a call gets a new name and the
    // list is not told: a future command that took `path: String` and handed it
    // to `describe_one` would have passed in silence.
    "describe_one(",
    "Sandbox::spawn(",
    "Command::new(",
    // ⛔⛔ **PHASE 7 ADDED TWO MORE, AND ONE OF THEM NEARLY SLIPPED THROUGH.**
    //
    // ▶ `Source::open(` was already listed; the browser preview decodes at the
    // session rate and so calls **`Source::open_at`**, which the old entry did
    // not match. `preview_file` took a `path` straight from the page, opened
    // it, and this gate stayed green — which is precisely what the comment
    // above predicts happens when a call gets a new name and the list is not
    // told. Caught while writing the command, not by the gate.
    "Source::open_at(",
    // ⛔ **The intake hands its path to a worker** (TASK-362), so the command
    // body never opens the file itself: the hand-off is the marker.
    "intake_begin(",
    // ⚠ Browsing a folder reaches the disk just as opening a file does. A
    // listing is a directory read, and a directory read of a path from the page
    // is a directory listing of anywhere on the machine.
    "read_dir(",
    // ⛔ **The `place_recording` shape again, immediately.** `preview_browse`
    // does not call `read_dir` itself — it calls `listing_for`, which does. The
    // command therefore contained no marker and this gate selected four
    // commands while claiming to check five. ⚠ This is the second time a
    // private helper has hidden a disk call from this list, which is the
    // argument for the list rather than against it.
    "listing_for(",
    // ⛔⛔ **THE THIRD TIME A PRIVATE HELPER HAS HIDDEN A DISK CALL FROM THIS
    // LIST**, and it was found by the security review rather than by the gate.
    // `arrangement_drop` (TASK-049) reads every dropped file through
    // `landing_for`, which calls `peaks::scan` and `fs::read` — so the command's
    // own body contains no marker. ⚠ It passes today only because this parser's
    // notion of a command "body" runs to the NEXT command and `landing_for` sits
    // inside that span; a future command elsewhere in the file that handed a
    // page-supplied path to it would pass in silence.
    "landing_for(",
    // ⛔ **TASK-380D's samplers read a file through `samples::prepare`** — a
    // scan and a decode behind one private helper, so the command body names
    // neither; this is its marker, written with the helper rather than after
    // a review found it missing.
    "samples::prepare(",
    // ⛔ **TASK-484's Find Similar reads behind two helpers too**: `Reference::of`
    // hashes, decodes and prints a sound or a loop, and `sounded` decodes the
    // A/B pair — written with the commands, so neither hides a read from this list.
    "Reference::of(",
    "sounded(",
    // ⛔ **TASK-444's Kick and Bass Match reads behind two more** (R9-2): `rank_files` decodes the
    // kick and every bass on a pool, and `audition` decodes the pair it plays.
    "kickbass::rank_files(",
    "kickbass::audition(",
    // ⛔ **TASK-654's Wavelyne Shaper reads behind one helper**: `from_recording` decodes the
    // previewed file into a curve — written with the command, so it hides no read from this list.
    "shaperview::from_recording(",
];

/// Splits one source file into `(name, body)` for every `#[tauri::command]`
/// ([`every_command`] runs it over every file).
///
/// ⛔⛔ **IT COULD NOT SEE AN `async fn`, AND THREE COMMANDS ARE ONE.**
///
/// ▶ Found by the security review on 2026-09-05. The parser looked only for
/// `\nfn `, so `#[tauri::command]\nasync fn preview_midi(…)` was skipped — and
/// skipped **silently**, because the next `\nfn ` in the chunk is some later
/// top-level helper, whose name and body were then filed under the wrong
/// command. `preview_midi` takes a `path: String`, so the one command most in
/// need of this gate was the one it was not checking. ⚠ It calls `knows` and is
/// correct today; **the gate would not have caught it becoming incorrect**,
/// which is the whole failure this file exists to prevent.
///
/// ⚠ **Every shape now** — `fn`, `async fn`, each `pub` or `pub(crate)` — and
/// [`every_command_was_parsed`] refuses to let another be skipped in silence
/// rather than reported.
fn commands(source: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    // ⛔⛔ **THE ATTRIBUTE AT THE START OF A LINE, NOT THE WORDS ANYWHERE.**
    // `split("#[tauri::command")` also splits on this module's own header, which
    // talks *about* the attribute, and on seven doc comments that mention it —
    // and each of those chunks then found the next real `fn` and filed it under
    // a command name that does not exist. ⚠ The same shape as the gates that
    // matched their own text.
    for (at, _) in source.match_indices("\n#[tauri::command") {
        // ⛔⛔ **TRUNCATED AT THE NEXT COMMAND, AND THAT IS LOAD-BEARING.**
        // `split` used to do this for free; rewriting the scan as `match_indices`
        // dropped it, every "body" ran to the end of the file, and the gate
        // instantly reported `browser_forget` — which opens nothing — because
        // some later command's `read_dir` was inside its span. ⚠ A gate that
        // suddenly finds a new violation in code nobody touched is reporting on
        // itself.
        let rest = &source[at + 1..];
        let chunk = match rest[1..].find("\n#[tauri::command") {
            Some(next) => &rest[..next + 1],
            None => rest,
        };
        // ⚠ **Both shapes.** `#[tauri::command]\nasync fn preview_midi(…)` was
        // skipped in silence from Phase 7 until a review read this parser rather
        // than its output — and `preview_midi` takes a path, so the one command
        // most in need of this gate was the one it was not checking.
        // ⛔ **And `pub` / `pub(crate)`** (425.2, 2026-11-04): the commands outside
        // `main.rs` are declared so for its `generate_handler!`, and this parser
        // found none of the fifteen ([`sources`]).
        let opening = [
            "\nasync fn ",
            "\nfn ",
            "\npub fn ",
            "\npub async fn ",
            "\npub(crate) fn ",
            "\npub(crate) async fn ",
        ]
        .iter()
        .filter_map(|shape| chunk.find(shape).map(|found| (found, shape.len())))
        .min_by_key(|(found, _)| *found);
        let Some((opens, width)) = opening else {
            continue;
        };
        let after = &chunk[opens + width..];
        let Some(paren) = after.find('(') else {
            continue;
        };
        let name = after[..paren].trim().to_owned();
        // ⚠ The body runs to the next command, which is enough: a path used
        // after that belongs to a different function.
        found.push((name, after.to_owned()));
    }
    found
}

/// ⛔⛔ **EVERY `#[tauri::command]` IN THE FILE WAS PARSED.**
///
/// ▶ **The gate that guards the gate.** A command whose shape [`commands`] does
/// not recognise is not reported — it is *skipped*, and the checks below then run
/// over a list that quietly does not contain it. That is how `async fn` went
/// unchecked from Phase 7 until a review read the parser rather than its output.
///
/// ⚠ **Counting is the whole of it.** The attribute appears once per command,
/// so the number of attributes and the number of parsed commands must agree, and
/// a future `pub async fn` or a macro-generated shape becomes a red test with a
/// number in it instead of a silence.
///
/// ⛔ **The count is of ATTRIBUTES, at the start of a line** — not of the words
/// `#[tauri::command` anywhere in the file. This module's own header talks
/// *about* the attribute twice and a doc comment mentions it five more times;
/// counting those made this gate red over seven things that are prose. ⚠ The
/// same shape as the gates that matched their own text.
///
/// ⛔ **In every file, not only `main.rs`** — see [`sources`], and the count is
/// per file, so the message names the file the parser lost a command in.
#[test]
fn every_command_was_parsed() {
    let mut wrong = Vec::new();
    for (file, source) in sources() {
        let declared = source
            .lines()
            .filter(|line| line.starts_with("#[tauri::command"))
            .count();
        let parsed = commands(&source).len();
        if parsed != declared {
            wrong.push(format!("{file}: {declared} declared, {parsed} parsed"));
        }
    }
    assert!(
        wrong.is_empty(),
        "⛔ {}. A parser that finds FEWER is not checking the difference; one that \
         finds MORE is checking something that is not a command, and both are a gate \
         reporting about a list nobody wrote.",
        wrong.join("; ")
    );
}

/// ⛔⛔ **EVERY FILE A COMMAND CAN LIVE IN, NOT ONLY `main.rs` — THIS GATE'S
/// FOURTH BLIND SPOT** (425.2's review, 2026-11-04).
///
/// ▶ Phase M6 put fourteen commands in `src/finalcheck.rs` and `src/suggest.rs`
/// — the Final check's file picker, its report's save, its Spec Gate's file
/// among them — and M4 put Handscore's bridge in `src/score.rs`; `check-commands`
/// counts all three files. This gate read `main.rs` alone, so not one of those
/// fifteen was checked. Nothing there takes a path from the page today; what was
/// missing is the check that would say so if one did.
///
/// ⚠ Every `.rs` under `src/`, sorted, so a module moved into a folder of its own
/// is still read; and `main.rs` must be among them, or this reads nothing.
fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        let entries = fs::read_dir(&folder)
            .unwrap_or_else(|error| panic!("{} could not be listed: {error}", folder.display()));
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let name = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{name} could not be read: {error}"));
                found.push((name, text));
            }
        }
    }
    found.sort();
    assert!(
        found.iter().any(|(name, _)| name == "main.rs"),
        "⚠ src/main.rs was not found — this gate is reading nothing"
    );
    found
}

/// Every `#[tauri::command]` in every file: `(name, body)`, as [`commands`]
/// splits one file.
fn every_command() -> Vec<(String, String)> {
    sources()
        .iter()
        .flat_map(|(_, source)| commands(source))
        .collect()
}

/// ⛔⛔ **EVERY NAME A FILESYSTEM PATH ARRIVES UNDER, NOT JUST `path`.**
///
/// ▶ **This gate's own third instance.** It used to ask for the literal `path:`,
/// so a command taking `rel: String` and calling `read_dir` was invisible to it
/// — the rule was always *"a filesystem path from the page"* and only the check
/// was about the word.
///
/// ⚠ **`String`-typed parameters only.** A `track: TrackId` is parsed into a
/// UUID and cannot name a file; flagging it would be a gate crying about
/// something harmless, *"and a gate that cries about something harmless is a
/// gate people start editing to make quiet"*.
const PATH_NAMES: &[&str] = &[
    "path:",
    // ⚠ A relative path is still a path — and `Path::join` with an absolute
    // right-hand side REPLACES the left entirely, so `root.join(rel)` where
    // `rel` is `C:\\Windows\\System32\\config\\SAM` **is** that path, with no
    // error and no clue.
    "rel:",
    "relative:",
    "file:",
    "filename:",
    "file_name:",
    "folder:",
    "dir:",
    "directory:",
    "target:",
    "destination:",
    "dest:",
    "location:",
    "root:",
    // ⛔ R9-2: **Kick and Bass Match's files** (TASK-444) — a sound named for what it is, and
    // read as a file. ⚠ `basses:` is its own entry: `bass:` is not inside it.
    "kick:",
    "bass:",
    "basses:",
];

/// ⚠ Whether a parameter list names something that could be a filesystem path.
///
/// ⛔ **A `String` (or `Option<String>`), because that is what a page can send.**
/// ▶ `id: String` is excluded by name rather than by type — it is parsed into a
/// UUID by every command that takes one, and `PATH_NAMES` is the allow-list of
/// names that actually reach a filesystem call.
fn names_a_path(signature: &str) -> bool {
    PATH_NAMES.iter().any(|name| signature.contains(name))
}

/// ⛔⛔ **THE GATE THAT PROVES THE GATE ABOVE STILL SEES ANYTHING.**
///
/// ⚠ **HANDOFF trap 15: a selector that selects nothing must never look like a
/// pass.** ▶ `names_a_path` is a list of strings, and a list of strings is
/// exactly the kind of check that quietly stops matching — a rename from
/// `path` to `at` costs nothing and this file would go green for ever.
///
/// ⛔ So this drives the predicate directly, including the shapes that were
/// invisible before.
#[test]
fn the_path_selector_sees_more_than_the_word_path() {
    assert!(names_a_path("app: AppHandle, path: String"));
    assert!(
        names_a_path("state: tauri::State<'_, Project>, rel: String"),
        "⛔⛔ THE BLIND SPOT IS BACK — a command taking `rel` and calling read_dir \
         is invisible to this gate again"
    );
    assert!(names_a_path("folder: String"));
    assert!(names_a_path("destination: Option<String>"));
    // ⛔ R9-2: **Kick and Bass Match's files** (TASK-444) arrive as `kick`, `bass` and
    // `basses` — explorer rows the page names — and this selector saw none of them.
    assert!(
        names_a_path("audio: tauri::State<'_, Audio>, kick: String, basses: Vec<String>"),
        "⛔ Kick and Bass Match's kick and basses are paths this gate cannot see"
    );
    assert!(names_a_path("kick: String, bass: String, cents: f64"));
    // ⚠ **The negative control.** A gate that answered `true` for everything
    // would satisfy every assertion above and flag all fifty commands, which is
    // the version people delete.
    assert!(!names_a_path("id: String, gain: f32"));
    assert!(!names_a_path("track: String, holder: String"));
}

/// ⛔ **The helpers in one file that call `knows(` in their own body** — R9-2. `wave1.rs` lets
/// its kick and basses in through one `known(&audio, &kick)` (`Roots::knows` inside), so a
/// command that calls such a helper calls `knows` as surely as one that writes it out.
///
/// ⚠ Free functions only, read to their closing `}` at the start of a line, and never a command
/// itself: a command's own `knows(` is read in its own body.
fn knowing_helpers(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut previous = "";
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        let after = ["fn ", "pub fn ", "pub(crate) fn "]
            .iter()
            .find_map(|shape| line.strip_prefix(shape));
        let command = previous.starts_with("#[tauri::command");
        previous = line;
        let Some(after) = after else {
            continue;
        };
        if command {
            continue;
        }
        let Some(name) = after
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .next()
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        // ⚠ A body on its own line (`fn x() -> u8 { 1 }`) ends there; any other runs to its `}`.
        let mut body = String::new();
        if line.trim_end().ends_with('}') {
            body.push_str(line);
        } else {
            for inner in lines.by_ref() {
                if inner == "}" {
                    break;
                }
                body.push_str(inner);
                body.push('\n');
            }
        }
        if body.contains("knows(") {
            found.push(name.to_owned());
        }
    }
    found
}

/// Whether `body` calls `helper` — `helper(` with no identifier character in front.
fn calls(body: &str, helper: &str) -> bool {
    let needle = format!("{helper}(");
    body.match_indices(&needle).any(|(at, _)| {
        !body[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

/// ⛔ **The helper reader, its negative control first** — R9-2. A reader that took every helper
/// would accept a command whose helper only opens the file.
#[test]
fn a_helper_counts_only_when_it_calls_knows() {
    let source = "fn one() -> u8 { 1 }\n\n\
                  fn known(audio: &Audio, path: &str) -> Option<PathBuf> {\n    \
                  audio.roots.knows(path)\n}\n\nfn opened(path: &str) -> File {\n    \
                  File::open(path)\n}\n\n#[tauri::command]\npub fn guarded(path: String) {\n    \
                  roots.knows(&path);\n}\n";
    assert_eq!(
        knowing_helpers(source),
        vec!["known".to_owned()],
        "⛔ a one-line body ran on into the next helper's"
    );
    assert!(calls("let kick = known(&audio, &kick)", "known"));
    assert!(
        !calls("let kick = unknown(&audio, &kick)", "known"),
        "⛔ `unknown(` is not a call of `known`"
    );
    // ⚠ The real one: wave1.rs' commands reach `knows` through it.
    let wave1 = sources()
        .into_iter()
        .find(|(name, _)| name == "wave1.rs")
        .expect("⚠ wave1.rs is gone — Kick and Bass Match's commands moved");
    assert!(knowing_helpers(&wave1.1).contains(&"known".to_owned()));
}

#[test]
fn no_command_opens_a_path_the_page_supplied() {
    // ⛔ Every file's commands ([`sources`]), not `main.rs`'s alone — each with the helpers of
    // its own file that call `knows` ([`knowing_helpers`]).
    let all: Vec<(String, String, Vec<String>)> = sources()
        .iter()
        .flat_map(|(_, source)| {
            let knowing = knowing_helpers(source);
            commands(source)
                .into_iter()
                .map(move |(name, body)| (name, body, knowing.clone()))
        })
        .collect();
    assert!(
        all.len() > 20,
        "the parser found {} commands, which means it stopped parsing rather than passing",
        all.len()
    );

    let mut takes_path = Vec::new();
    for (name, body, knowing) in &all {
        let Some(close) = body.find(')') else {
            continue;
        };
        // ⚠ In the parameter list, not anywhere in the body — a local called
        // `path` is fine and is what most of these commands build.
        if names_a_path(&body[..close]) {
            takes_path.push((name.clone(), body.clone(), knowing.clone()));
        }
    }
    assert!(
        !takes_path.is_empty(),
        "no command takes a path at all, so this gate is checking nothing"
    );

    let mut acted = 0_usize;
    let mut selected = Vec::new();
    for (name, body, knowing) in &takes_path {
        if !REACHES_THE_DISK.iter().any(|call| body.contains(call)) {
            continue;
        }
        acted += 1;
        selected.push(name.as_str());
        assert!(
            GATED.contains(&name.as_str()),
            "⛔ `{name}` takes a `path` from the webview and reaches the disk with it, and it \
             is not gated. A page can hand a command any string; it cannot pick a file for \
             somebody. Either drop the parameter and use a native picker — which is what \
             `project_save_as` and `arrangement_import` both had to do — or call \
             `Session::knows` first and add it to `GATED` here, deliberately."
        );
        assert!(
            body.contains("knows(") || knowing.iter().any(|helper| calls(body, helper)),
            "⛔ `{name}` is listed as gated but never calls `Session::knows`, nor a helper of \
             its file that does. The list is not the gate; the call is."
        );
    }
    assert!(
        acted >= 5,
        "only {acted} path-taking commands were found to reach the disk, and there are five \
         — the classifier has stopped matching and this gate is passing by selecting nothing"
    );
    // ⛔⛔ **EVERY COMMAND ON THE LIST IS ONE THIS GATE ACTUALLY CHECKED** — R9-2. Kick and Bass
    // Match's two read the page's paths and the selector saw neither; a name on `GATED` that the
    // selector does not reach is a command nobody is checking, and the list says otherwise.
    let unchecked: Vec<&str> = GATED
        .iter()
        .copied()
        .filter(|name| !selected.contains(name))
        .collect();
    assert!(
        unchecked.is_empty(),
        "⛔ on `GATED` but never selected as taking a path and reaching the disk: {unchecked:?} — \
         its parameter's name is missing from `PATH_NAMES`, or its disk call from \
         `REACHES_THE_DISK`, or it is gone and its line should go with it"
    );
}

/// ⛔ The specific command the Phase Gate 4 security review found.
///
/// ⚠ Named on its own so a regression says what came back, rather than only
/// that the general rule broke.
#[test]
fn arrangement_import_takes_no_path() {
    let found = every_command();
    let (_, body) = found
        .iter()
        .find(|(name, _)| name == "arrangement_import")
        .expect("⚠ `arrangement_import` is gone — this gate now checks nothing");

    let signature = &body[..body.find(')').unwrap_or(body.len())];
    assert!(
        !names_a_path(signature),
        "⛔ `arrangement_import` takes a path again. It persists what it is given \
         into `AudioSource.path`, which every later draw of that clip re-opens — so a \
         string from the page becomes a file Wavelyne opens for the life of the project."
    );
    // ⚠ `pick_file` is the one native file picker; `pick_audio` was a copy of it
    // with the filter written in, until the eight copies were folded into one.
    assert!(
        body.contains("pick_file("),
        "⛔ `arrangement_import` no longer reaches the native picker, which is the only \
         thing that makes its path trustworthy"
    );
}
