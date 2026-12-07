//! ⛔⛔ **NO GENERATOR IN THE APP: NOT ONE CALL INTO MIDI MASTER'S WRITERS** (TASK-401A).
//!
//! The charter, and *THE MERGE*'s rule 1 (the owner, 2026-10-27/28: *"keep the generators out of
//! Wavelyne"*): MIDI Master, bundled, is Wavelyne's generator; nothing in this workspace
//! generates. The workspace links MIDI Master's `engine` as a library (its pattern and song
//! types, the SMF reader and writer, theory, the novelty table), and the root `Cargo.toml` says
//! *"nothing in this workspace calls `engine::compose`'s writers, `engine::generators` or
//! `engine::dataset`"*. ▶ Until this test, nothing held it.
//!
//! So every `.rs` file of every workspace member (`src/`, `tests/`, `examples/`, `benches/`,
//! `build.rs`), its comments and strings set aside, is read for every path it names in the
//! `engine` crate — written out (`engine::generators::melody`), brought in by a `use` tree
//! (`use engine::{compose::{self, …}}`), or reached through what a `use` bound
//! (`compose::song(…)`) — and none may be:
//!
//! - **`engine::generators`** or **`engine::dataset`**, anything in them;
//! - **`engine::compose`** but its checks and its session blob (`check_*`, `session_*`):
//!   `pattern`, `song` and `reroll_section` are the generation doors, and the rest of it exists
//!   to feed them;
//! - the doors behind those doors: **`engine::arrange`**'s `generate*` and `reroll_section`
//!   (Song Mode's arranger), **`engine::parts`**' `render*`, `screened` and `chord_plan` (the
//!   part renderer), **`engine::skeleton::draw`**, and **`engine::vary`** (the variation rack).
//!
//! ⚠ And nothing the scan cannot follow: `engine` renamed (`use engine as e`, a dependency
//! named otherwise with `package = "engine"`), or a glob (`use engine::compose::*`).
//!
//! ⛔ **The one place MIDI Master's engine generates is `tools/bake-starts`**, which is not a
//! member: its own workspace, its own lock, excluded by the root manifest (the last test here).

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, and the helpers here
// read the tree a test reads.
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `compose`'s items the app may name: its export checks and the session blob's reader and
/// writer. Anything else in `compose` is generation's.
const COMPOSE_ALLOWED: &[&str] = &[
    "check_patterns",
    "check_refs",
    "check_song",
    "check_song_for_export",
    "session_blob_for_export",
    "session_blob_merging",
    "session_document",
    "session_in_file",
];

/// Why `path` (`engine::…`, in full) is a generator, or `None` when it is a library's.
fn generation(path: &str) -> Option<&'static str> {
    let segments: Vec<&str> = path.split("::").collect();
    match segments.as_slice() {
        ["engine", "generators", ..] => Some("MIDI Master's generators"),
        ["engine", "dataset", ..] => Some("MIDI Master's style dataset"),
        ["engine", "compose", item, ..] if !COMPOSE_ALLOWED.contains(item) => {
            Some("a generation door in `compose`")
        }
        ["engine", "arrange", item, ..]
            if item.starts_with("generate") || *item == "reroll_section" =>
        {
            Some("Song Mode's arranger")
        }
        ["engine", "parts", item, ..]
            if item.starts_with("render") || *item == "screened" || *item == "chord_plan" =>
        {
            Some("the part renderer")
        }
        ["engine", "skeleton", "draw", ..] => Some("the take draw"),
        ["engine", "vary", ..] => Some("the variation rack"),
        _ => None,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Reading Rust without its comments and strings

/// `text` with every comment and every string or character literal blanked to spaces (lines
/// kept), so a path in a doc comment or a message is not a call.
fn code_of(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0usize;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(blank(chars[i]));
                    i += 1;
                }
            }
        } else if c == 'r'
            && (next == Some('"') || next == Some('#'))
            && !chars
                .get(i.wrapping_sub(1))
                .is_some_and(|p| p.is_alphanumeric() || *p == '_')
        {
            // A raw string: r"…", r#"…"#, r##"…"##.
            let mut j = i + 1;
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) != Some(&'"') {
                out.push(c);
                i += 1;
                continue;
            }
            j += 1;
            loop {
                match chars.get(j) {
                    None => break,
                    Some('"') if (1..=hashes).all(|k| chars.get(j + k) == Some(&'#')) => {
                        j += 1 + hashes;
                        break;
                    }
                    _ => j += 1,
                }
            }
            for &skipped in &chars[i..j.min(chars.len())] {
                out.push(blank(skipped));
            }
            i = j;
        } else if c == '"' {
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    out.push(' ');
                    i += 1;
                }
                if i < chars.len() {
                    out.push(blank(chars[i]));
                    i += 1;
                }
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' {
            // A character literal ('x', '\n', '\''), or a lifetime ('a), which stays.
            if next == Some('\\') {
                let mut j = i + 2;
                while j < chars.len() && chars[j] != '\'' {
                    j += 1;
                }
                for _ in i..=j.min(chars.len() - 1) {
                    out.push(' ');
                }
                i = j + 1;
            } else if chars.get(i + 2) == Some(&'\'') {
                out.push_str("   ");
                i += 3;
            } else {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    squeezed(&out)
}

/// `code` with the whitespace around every `::` taken out (`engine :: dataset` is
/// `engine::dataset` to rustc). ⚠ A line break beside a `::` goes too, so a line number can
/// read one early there; nothing is written that way in this tree.
fn squeezed(code: &str) -> String {
    let chars: Vec<char> = code.chars().collect();
    let mut out = String::with_capacity(code.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let before = out.ends_with("::");
            let after = chars.get(j) == Some(&':') && chars.get(j + 1) == Some(&':');
            if !(before || after) {
                out.extend(&chars[i..j]);
            }
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Is `code[at]` the start of a path's first segment (not `x::engine`, not `my_engine`)?
fn starts_a_path(code: &str, at: usize) -> bool {
    let before = code[..at].chars().next_back();
    !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':')
}

/// A path's segments from `code[at..]`: identifiers joined by `::`, whitespace allowed.
fn path_at(code: &str, at: usize) -> String {
    let mut path = String::new();
    let mut rest = &code[at..];
    loop {
        let ident: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if ident.is_empty() {
            break;
        }
        path.push_str(&ident);
        rest = rest[ident.len()..].trim_start();
        match rest.strip_prefix("::") {
            Some(after)
                if after
                    .trim_start()
                    .starts_with(|c: char| c.is_alphanumeric() || c == '_') =>
            {
                path.push_str("::");
                rest = after.trim_start();
            }
            _ => break,
        }
    }
    path
}

/// A `use` tree's paths, each with the name it binds: `engine::{compose::{self, check_song},
/// pattern::Song as S}` → `engine::compose` as `compose`, `engine::compose::check_song` as
/// `check_song`, `engine::pattern::Song` as `S`. A glob is the path `<prefix>::*`.
fn expand(tree: &str, prefix: &str, out: &mut Vec<(String, String)>) {
    let tree = tree.split_whitespace().collect::<Vec<_>>().join(" ");
    let tree = tree.as_str();
    if let Some(open) = tree.find('{') {
        let head = tree[..open].trim().trim_end_matches("::").trim();
        let base = join(prefix, head);
        let close = tree.rfind('}').unwrap_or(tree.len());
        for branch in split_top(&tree[open + 1..close]) {
            expand(branch, &base, out);
        }
        return;
    }
    let (path, alias) = match tree.split_once(" as ") {
        Some((path, alias)) => (path.trim(), Some(alias.trim())),
        None => (tree, None),
    };
    if path.is_empty() {
        return;
    }
    let path: String = path.split_whitespace().collect();
    let full = if path == "self" {
        prefix.to_owned()
    } else {
        join(prefix, &path)
    };
    let bound = alias
        .map(str::to_owned)
        .unwrap_or_else(|| full.rsplit("::").next().unwrap_or_default().to_owned());
    out.push((full, bound));
}

fn join(prefix: &str, rest: &str) -> String {
    match (prefix.is_empty(), rest.is_empty()) {
        (true, _) => rest.to_owned(),
        (_, true) => prefix.to_owned(),
        _ => format!("{prefix}::{rest}"),
    }
}

/// `a, b::{c, d}, e` split at its top-level commas.
fn split_top(list: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0usize, 0usize);
    for (at, c) in list.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(&list[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    out.push(&list[from..]);
    out.into_iter().filter(|s| !s.trim().is_empty()).collect()
}

/// ⛔ **What `text` (one Rust file) reaches in the generators**, each said with its line.
fn findings(text: &str) -> Vec<String> {
    let code = code_of(text);
    let line = |at: usize| code[..at].matches('\n').count() + 1;
    let mut found = Vec::new();
    // Every name a `use engine::…` bound, to the path it stands for.
    let mut bound: BTreeMap<String, String> = BTreeMap::new();
    let mut paths: Vec<(usize, String)> = Vec::new();

    // `use` trees rooted at `engine`.
    let mut search = 0;
    while let Some(off) = code[search..].find("use ") {
        let at = search + off;
        search = at + 4;
        if !starts_a_path(&code, at) {
            continue;
        }
        let tree_at = at + 4;
        let Some(end) = code[tree_at..].find(';').map(|e| tree_at + e) else {
            continue;
        };
        let tree = code[tree_at..end].trim();
        let root_word: String = tree
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if root_word != "engine" {
            continue;
        }
        let rest = tree[root_word.len()..].trim_start();
        if let Some(alias) = rest.strip_prefix("as") {
            if alias.trim() != "_" {
                found.push(format!("line {}: `engine` renamed: `use {tree}`", line(at)));
            }
            continue;
        }
        let mut expanded = Vec::new();
        expand(tree, "", &mut expanded);
        for (full, name) in expanded {
            if full.ends_with('*') {
                found.push(format!(
                    "line {}: a glob the scan cannot follow: `{full}`",
                    line(at)
                ));
                continue;
            }
            paths.push((at, full.clone()));
            bound.insert(name, full);
        }
    }
    if code.contains("extern crate engine") {
        found.push("`extern crate engine`".to_owned());
    }

    // Paths written out from `engine`, and through every name a `use` bound.
    let mut roots: Vec<(String, String)> = vec![("engine".to_owned(), "engine".to_owned())];
    roots.extend(
        bound
            .iter()
            .map(|(name, full)| (name.clone(), full.clone())),
    );
    for (name, full) in &roots {
        let needle = format!("{name}::");
        let mut search = 0;
        while let Some(off) = code[search..].find(&needle) {
            let at = search + off;
            search = at + needle.len();
            if !starts_a_path(&code, at) {
                continue;
            }
            let written = path_at(&code, at);
            let tail = written.strip_prefix(name.as_str()).unwrap_or_default();
            paths.push((at, format!("{full}{tail}")));
        }
    }

    let mut said = BTreeSet::new();
    for (at, path) in paths {
        if let Some(why) = generation(&path) {
            if said.insert((line(at), path.clone())) {
                found.push(format!("line {}: `{path}` — {why}", line(at)));
            }
        }
    }
    found
}

// ─────────────────────────────────────────────────────────────────────────────
// The workspace

/// The root manifest's `[workspace] members`.
fn members() -> Vec<String> {
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).expect("the root Cargo.toml");
    let list = manifest
        .split_once("members = [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(list, _)| list)
        .expect("a [workspace] members list");
    list.lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim())
        .filter_map(|l| l.strip_prefix('"').and_then(|l| l.split('"').next()))
        .map(str::to_owned)
        .collect()
}

/// Every `.rs` file a member compiles: under `src/`, `tests/`, `examples/`, `benches/`, and
/// its `build.rs`.
fn sources(member: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    for dir in ["src", "tests", "examples", "benches"] {
        walk(&member.join(dir), &mut out);
    }
    if member.join("build.rs").is_file() {
        out.push(member.join("build.rs"));
    }
    out.sort();
    out
}

/// ⛔⛔ **No member calls a generator.**
#[test]
fn no_workspace_crate_calls_a_generator() {
    let members = members();
    assert!(members.len() >= 10, "the members list read as {members:?}");
    let mut scanned = 0usize;
    let mut wrong = Vec::new();
    for member in &members {
        // ▶ **Freally MIDI Master's own crates are the generator** (TASK-1340.9, 2026-12-04:
        // the owner made MIDI Master Wavelyne's stock plugin, built inside it). They join the
        // workspace as its engine, so they are not held to a rule about calling it; Wavelyne's
        // own crates still are, until the MIDI Master panel is wired (TASK-1340.9's next step).
        if member.starts_with("crates/midi-master/") {
            continue;
        }
        let dir = root().join(member);
        // A dependency on the engine under another name would hide every call from this scan.
        if let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) {
            for l in manifest.lines() {
                let l = l.trim();
                if l.contains("package = \"engine\"")
                    && !l.starts_with("engine ")
                    && !l.starts_with("engine=")
                {
                    wrong.push(format!(
                        "{member}/Cargo.toml: `engine` under another name: {l}"
                    ));
                }
            }
        }
        for file in sources(&dir) {
            let text = std::fs::read_to_string(&file).expect("a source file reads");
            scanned += 1;
            let shown = file
                .strip_prefix(root())
                .unwrap_or(&file)
                .display()
                .to_string();
            wrong.extend(findings(&text).into_iter().map(|f| format!("{shown}: {f}")));
        }
    }
    assert!(
        scanned > 500,
        "only {scanned} files scanned: the walk lost the tree"
    );
    assert!(
        wrong.is_empty(),
        "⛔ Wavelyne builds in no generator (THE MERGE, rule 1; TASK-401A). A start or a part \
         the app needs is baked by `tools/bake-starts`, never generated here:\n  {}",
        wrong.join("\n  ")
    );
}

/// ⛔ **The scan would catch each way in** (the control): a door written out, through a
/// `use`, through `self` in a group, a glob, a rename; and it lets the library through.
#[test]
fn the_scan_catches_every_way_in() {
    let caught = |code: &str| !findings(code).is_empty();
    assert!(caught("fn f() { engine::generators::melody::write(); }"));
    assert!(caught(
        "use engine::compose::{self, check_song};\nfn f() { compose::song(); }"
    ));
    assert!(caught("use engine::{compose::pattern};"));
    assert!(caught(
        "use engine::{\n    dataset::files::load_dir,\n    pattern::Song,\n};"
    ));
    assert!(caught("use engine::compose::pattern as make;"));
    assert!(caught(
        "use engine::arrange;\nfn f() { arrange::generate_shaped(); }"
    ));
    assert!(caught("use engine::parts::render_against;"));
    assert!(caught("fn f() { engine::vary::vary(); }"));
    assert!(caught("use engine::compose::*;"));
    assert!(caught("use engine as e;"));
    assert!(caught("fn f() { engine :: dataset :: load(); }"));

    let clean = |code: &str| findings(code).is_empty();
    assert!(clean("use engine::compose::{check_refs, check_song};"));
    assert!(clean(
        "use engine::pattern::{Lane, Part as EnginePart, Pattern};\nuse engine as _;"
    ));
    assert!(clean("use wavelyne_audio::engine::{render_block, Block};"));
    assert!(clean(
        "// engine::generators::melody is MIDI Master's\nfn f() {}"
    ));
    assert!(clean("/// `engine::compose::song`, never here\nfn f() {}"));
    assert!(clean(
        "fn f() { let s = \"engine::dataset\"; let r = r#\"engine::vary\"#; }"
    ));
    assert!(clean(
        "fn f<'a>(x: &'a str) -> char { let c = '\"'; engine::theory::degree(); c }"
    ));
    assert!(clean("fn my_engine() {} fn f() { self::my_engine(); }"));
}

/// ⛔ **The one place a generator runs is outside the workspace**: `tools/bake-starts` is its
/// own workspace, excluded by the root manifest, absent from the root lock.
#[test]
fn the_bake_is_not_a_member() {
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).expect("the root Cargo.toml");
    assert!(
        manifest.contains("exclude = [\"tools/bake-starts\"]"),
        "the root manifest excludes tools/bake-starts"
    );
    assert!(!members().iter().any(|m| m.contains("bake-starts")));
    let tool = std::fs::read_to_string(root().join("tools/bake-starts/Cargo.toml"))
        .expect("tools/bake-starts/Cargo.toml");
    assert!(
        tool.lines().any(|l| l.trim() == "[workspace]"),
        "tools/bake-starts is a workspace of its own"
    );
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).expect("the root Cargo.lock");
    assert!(
        !lock.contains("name = \"wavelyne-bake-starts\""),
        "the bake is in the app's dependency graph"
    );
}
