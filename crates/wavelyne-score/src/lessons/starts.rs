//! ⛔⛔ **A MAKING STEP'S START, BAKED ONCE AND SHIPPED AS MIDI** — TASK-401A's
//! files, read for TASK-402 (owner, 2026-11-04: *"Baked once, shipped as
//! MIDI"*).
//!
//! Handscore generated a making step's starting song or loop on the spot from a
//! style and a seed. ⛔ **Wavelyne has no generator** (THE MERGE, rule 1): each
//! start was made once by MIDI Master's engine (`tools/bake-starts`, dev-only)
//! and lives here as data — `data/lesson-starts/<style>-<seed>-<song|bars4|
//! bars8|bars16>.mid`, listed by `index.json` — each a type-1 SMF exactly like
//! MIDI Master's Song Mode drag. The app lands one through its own drop path.
//!
//! ⚠ **A start the bake has not made is `None`**, never a panic: the step then
//! says its starting song is missing.

use std::sync::OnceLock;

use include_dir::{include_dir, Dir};
use serde::Deserialize;

/// The baked starts and their index, compiled in.
static STARTS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lesson-starts");

/// The index's name.
const INDEX: &str = "index.json";

/// What a start opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The style's whole song.
    Song,
    /// Its loop, this many bars (4, 8 or 16).
    Loop(u8),
}

impl Shape {
    /// ⛔ **What a making step's start opens, by its tool** — the bake's own
    /// rule: the Song view's three tools (`song`, `lyrics`, `flow`) the whole
    /// song, the mixer the loop `bars` long (8 when unsaid). A chart charts the
    /// whole song.
    #[must_use]
    pub fn for_tool(tool: super::day::Tool, bars: Option<u8>) -> Self {
        match tool {
            super::day::Tool::Mixer => Self::Loop(bars.unwrap_or(8)),
            _ => Self::Song,
        }
    }
}

/// `<style>-<seed>-<song|bars4|bars8|bars16>`, the file's name without `.mid`.
#[must_use]
pub fn stem(style: &str, seed: u64, shape: Shape) -> String {
    match shape {
        Shape::Song => format!("{style}-{seed}-song"),
        Shape::Loop(bars) => format!("{style}-{seed}-bars{bars}"),
    }
}

/// One file the index lists.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Entry {
    /// `<stem>.mid`.
    pub file: String,
    /// The style.
    pub style: String,
    /// The seed.
    pub seed: u64,
}

/// The index's shape — what this reader needs of it.
#[derive(Debug, Deserialize)]
struct Index {
    #[serde(default)]
    starts: Vec<Entry>,
}

/// ⛔ **Every start the index lists**, read once. ⚠ An unreadable index lists
/// none: every start is then missing, which each step says.
#[must_use]
pub fn index() -> &'static [Entry] {
    static LISTED: OnceLock<Vec<Entry>> = OnceLock::new();
    LISTED.get_or_init(|| {
        STARTS
            .get_file(INDEX)
            .and_then(|file| file.contents_utf8())
            .and_then(|text| serde_json::from_str::<Index>(text).ok())
            .map(|index| index.starts)
            .unwrap_or_default()
    })
}

/// ⛔ **The start's bytes**, or `None` when the bake has not made it.
#[must_use]
pub fn bytes(style: &str, seed: u64, shape: Shape) -> Option<&'static [u8]> {
    let name = format!("{}.mid", stem(style, seed, shape));
    STARTS.get_file(&name).map(include_dir::File::contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stem_is_the_bakes_own_name() {
        assert_eq!(stem("boom-bap", 7, Shape::Song), "boom-bap-7-song");
        assert_eq!(stem("boom-bap", 7, Shape::Loop(16)), "boom-bap-7-bars16");
        assert_eq!(
            Shape::for_tool(super::super::day::Tool::Mixer, None),
            Shape::Loop(8)
        );
        assert_eq!(
            Shape::for_tool(super::super::day::Tool::Lyrics, Some(4)),
            Shape::Song
        );
    }

    /// ⛔ **Whatever the index holds is there, and is a song file** — and a
    /// start it does not hold is `None`, never a panic.
    #[test]
    fn every_start_the_index_lists_is_a_midi_file() {
        for entry in index() {
            let file = STARTS
                .get_file(&entry.file)
                .unwrap_or_else(|| panic!("{} is listed and not there", entry.file));
            assert!(
                file.contents().starts_with(b"MThd"),
                "{} is a MIDI file",
                entry.file
            );
            assert!(entry
                .file
                .starts_with(&format!("{}-{}-", entry.style, entry.seed)));
        }
        assert_eq!(bytes("no-such-style", 1, Shape::Song), None);
    }
}
