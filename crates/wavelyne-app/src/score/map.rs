//! ⛔⛔ **THE COMMAND MAP: EVERY ONE OF HANDSCORE'S 176 COMMANDS, AND WHAT
//! BECOMES OF IT HERE** — TASK-351.
//!
//! `commands.json` beside this file is the decision, row by row, with a reason
//! a reader can check: answered now (`m2`), by a later task of this phase
//! (`m2-later`: the grade, the intake), with the stage, the sheets or the
//! lessons (`m3`, `m4`, `m5`), ⛔ **never** (generation — MIDI Master's, the
//! plugin Wavelyne ships with — and Song Mode, which stays there), Wavelyne's
//! own command already doing it (`wavelyne`), or a host's (`moot`).
//!
//! ⚠ **And, since Phase M3, Wavelyne's own bridge commands** — a row marked
//! `"handscore": false` ([`Row::handscore`]): `stage_get`, the one track the
//! stage follows (TASK-372), which Handscore's one song never needed.
//!
//! ⚠ **JSON rather than a Rust table, on purpose**: `scripts/check-commands.mjs`
//! reads the same file to count the bridge's answered set as the page's own, and
//! a gate that parsed Rust to find it would be one formatting change from
//! reading nothing. ⛔ Its rows are held to Handscore's own list
//! (`handscore-commands.txt`, a checked-in copy, because Handscore's repository
//! leaves at phase ME) by `tests/the_score_bridge_maps_every_command.rs`.

use std::sync::OnceLock;

use serde::Deserialize;

/// What becomes of one of Handscore's commands in Wavelyne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fate {
    /// Answered in Phase M2, by this task.
    M2,
    /// Answered by a later task of Phase M2 (TASK-362's intake, TASK-364's grade).
    M2Later,
    /// With the stage (Phase M3).
    M3,
    /// With the sheets (Phase M4).
    M4,
    /// With the lessons (Phase M5).
    M5,
    /// ⛔ **Never**: generation, and Song Mode, which stay in MIDI Master.
    Never,
    /// Wavelyne's own command already does it: the transport, the plugins, the
    /// files, the EULA, the mixer, the drags, the pads and the recording.
    Wavelyne,
    /// A host's concern, with no meaning in a DAW of its own.
    Moot,
}

impl Fate {
    /// The word the map spells it with — what a refusal names.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::M2 => "m2",
            Self::M2Later => "m2-later",
            Self::M3 => "m3",
            Self::M4 => "m4",
            Self::M5 => "m5",
            Self::Never => "never",
            Self::Wavelyne => "wavelyne",
            Self::Moot => "moot",
        }
    }

    /// ⛔ **Whether a command of this fate may ever be answered by the bridge.**
    /// Never generation, never what Wavelyne already answers itself, never a
    /// host's.
    #[must_use]
    pub const fn may_answer(self) -> bool {
        !matches!(self, Self::Never | Self::Wavelyne | Self::Moot)
    }
}

/// One row of the map.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Row {
    /// Handscore's command name, which the page still sends.
    pub name: String,
    /// What becomes of it.
    pub fate: Fate,
    /// ⛔ **The bridge answers it now.** Each phase sets it on its own rows as
    /// its view comes in; the registry must answer exactly these.
    #[serde(default)]
    pub answered: bool,
    /// ⛔ **Whether it changes the project** — said for every answered row, and
    /// held to the handler's kind: a mutation is one `Operation` (TASK-351).
    #[serde(default)]
    pub mutates: Option<bool>,
    /// ⛔ **Whether Handscore had it.** Every row did until Phase M3: then the
    /// stage came to follow one of Wavelyne's tracks, which Handscore's one song
    /// never asked for, and `stage_get` (TASK-372) is Wavelyne's own. ⚠ A row
    /// says `"handscore": false` to be one; the map's test holds every other row
    /// to Handscore's list, and this one off it.
    #[serde(default = "handscores")]
    pub handscore: bool,
    /// Why, in one line.
    pub reason: String,
}

/// A row is Handscore's unless it says otherwise.
const fn handscores() -> bool {
    true
}

/// The file's shape.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    /// What the file is, for a reader who opens it first.
    #[allow(dead_code)]
    about: String,
    /// The Handscore commit the rows were read at.
    #[allow(dead_code)]
    handscore: String,
    commands: Vec<Row>,
}

/// The map as checked in.
const TEXT: &str = include_str!("commands.json");

/// ⛔ **Every row, read once.**
///
/// ⚠ **An unreadable map is an empty one**, never a panic: the bridge then
/// refuses every command as unknown, which is safe, and the map's own test fails
/// loudly on the same file long before a build ships it.
#[must_use]
pub fn map() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        serde_json::from_str::<Document>(TEXT)
            .map(|document| document.commands)
            .unwrap_or_default()
    })
}

/// The row for `name`, if Handscore had such a command.
#[must_use]
pub fn row(name: &str) -> Option<&'static Row> {
    map().iter().find(|row| row.name == name)
}
