//! ⛔ **WHAT A TRACK IS, FOR A SUGGESTION** — its role in the mix, read from its name and kind by
//! a written table (Handscore's FR-183: *"its loudness against its role's place in the mix"*).
//!
//! ▶ A compressor on a vocal takes more than one on a pad; a high-pass under a hi-hat sits higher
//! than under a bass; *Mix it for me* puts a kick and a vocal near the top and a pad under them.
//! Every one of those is a number per role, and the role is read here: **by rule, never by a
//! model** — the first row whose word is in the track's name (case folded, whole words or the
//! start of one), else a drum kit is `Drums`, else `Other`. The same name is the same role, every
//! time.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::track::{Track, TrackKind};

/// ⛔ **A track's place in the mix.**
///
/// ⚠ **`MixRole` across the seam**: the page already has a `Role` — a part's
/// musical job in the library's tags (`tags.rs`) — and two bindings of one name
/// would write over each other's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "MixRole")]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// The lead voice.
    Vocal,
    /// Doubles, harmonies, ad-libs, a choir.
    Backing,
    /// The kick drum.
    Kick,
    /// A snare or a clap.
    Snare,
    /// Hats, cymbals, shakers, percussion.
    Percussion,
    /// A whole kit, a beat, a loop.
    Drums,
    /// The bass, a sub, an 808.
    Bass,
    /// A lead line: a synth lead, a solo.
    Lead,
    /// Keys, a piano, a guitar, plucks.
    Keys,
    /// Pads, strings, textures.
    Pad,
    /// Risers, sweeps, impacts, noise.
    Effects,
    /// Anything the table does not name.
    Other,
}

/// ⛔ **The table**: each role's words, in the order they are tried — a "bass drum" is a kick
/// before it is a bass, a "vocal pad" a pad after it is a vocal.
const WORDS: &[(Role, &[&str])] = &[
    (Role::Kick, &["kick", "bd", "bassdrum", "bass drum", "kik"]),
    (Role::Snare, &["snare", "clap", "rim", "sd"]),
    (
        Role::Percussion,
        &[
            "hat", "hats", "hihat", "hh", "cymbal", "crash", "ride", "shaker", "tamb", "perc",
            "conga", "bongo", "tom", "toms",
        ],
    ),
    (Role::Bass, &["bass", "sub", "808"]),
    (
        Role::Backing,
        &[
            "bv",
            "bvs",
            "backing",
            "harmony",
            "harmonies",
            "adlib",
            "adlibs",
            "double",
            "choir",
            "backs",
        ],
    ),
    (
        Role::Vocal,
        &[
            "vocal", "vocals", "vox", "voice", "lead vox", "rap", "verse", "singer", "vo",
        ],
    ),
    (
        Role::Drums,
        &["drum", "drums", "beat", "loop", "kit", "break"],
    ),
    (Role::Lead, &["lead", "solo", "melody", "hook"]),
    (
        Role::Keys,
        &[
            "piano", "keys", "rhodes", "organ", "guitar", "gtr", "pluck", "plucks", "synth",
            "bell", "bells", "epiano", "chords",
        ],
    ),
    (
        Role::Pad,
        &[
            "pad", "pads", "string", "strings", "atmos", "ambient", "texture", "drone", "choirpad",
        ],
    ),
    (
        Role::Effects,
        &[
            "fx",
            "sfx",
            "riser",
            "sweep",
            "impact",
            "noise",
            "whoosh",
            "uplifter",
            "downlifter",
        ],
    ),
];

impl Role {
    /// ⛔ **The role a name reads as** — the table, else `Other`.
    #[must_use]
    pub fn of_name(name: &str) -> Option<Self> {
        let folded = name.to_lowercase();
        let words: Vec<&str> = folded
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        WORDS.iter().find_map(|(role, names)| {
            names
                .iter()
                .any(|wanted| {
                    if wanted.contains(' ') {
                        folded.contains(wanted)
                    } else {
                        words.iter().any(|word| {
                            word == wanted || (wanted.len() >= 3 && word.starts_with(wanted))
                        })
                    }
                })
                .then_some(*role)
        })
    }

    /// ⛔ **A track's role**: its name's, else a drum kit's, else `Other`.
    #[must_use]
    pub fn of(track: &Track) -> Self {
        Self::of_name(&track.name).unwrap_or(if track.drum_kit {
            Self::Drums
        } else {
            Self::Other
        })
    }

    /// ⛔ **Where *Mix it for me* puts it**, LUFS before the master: the lead voice and the kick
    /// at the top, the bass and the snare just under, the body of the arrangement under them, the
    /// textures and effects furthest back. ⚠ The anchor leaves the master's limiter room to land
    /// any destination from −8 to −24 LUFS.
    #[must_use]
    pub const fn level_lufs(self) -> f64 {
        match self {
            Self::Vocal => -24.0,
            Self::Kick => -25.0,
            Self::Bass | Self::Drums => -26.0,
            Self::Snare | Self::Lead => -27.0,
            Self::Keys | Self::Other => -29.0,
            Self::Backing => -30.0,
            Self::Pad | Self::Percussion => -32.0,
            Self::Effects => -34.0,
        }
    }

    /// ⛔ **Its floor**, Hz: below it this part carries nothing but rumble, so a high-pass sits
    /// there (Handscore's FR-183: *"a high-pass under its role's floor"*). `None`: the part lives
    /// down there.
    #[must_use]
    pub const fn floor_hz(self) -> Option<f32> {
        match self {
            Self::Kick | Self::Bass | Self::Drums | Self::Other => None,
            Self::Vocal | Self::Backing | Self::Lead => Some(80.0),
            Self::Keys | Self::Pad => Some(60.0),
            Self::Snare => Some(100.0),
            Self::Percussion => Some(200.0),
            Self::Effects => Some(40.0),
        }
    }

    /// ⛔ **How much a compressor should take off its loud moments**, dB.
    #[must_use]
    pub const fn reduction_db(self) -> f64 {
        match self {
            Self::Vocal | Self::Backing => 6.0,
            Self::Bass | Self::Kick | Self::Snare | Self::Lead => 4.0,
            Self::Drums | Self::Keys | Self::Other | Self::Percussion => 3.0,
            Self::Pad | Self::Effects => 2.0,
        }
    }

    /// ⛔ **How long its echoes ring and its room lasts, in beats.**
    #[must_use]
    pub const fn space_beats(self) -> f64 {
        match self {
            Self::Kick => 1.0,
            Self::Snare | Self::Percussion | Self::Drums | Self::Bass => 2.0,
            Self::Vocal | Self::Backing | Self::Lead | Self::Keys | Self::Other => 4.0,
            Self::Pad | Self::Effects => 8.0,
        }
    }

    /// ⛔ **The note value its echo lands on**, as a label of a delay's sync selector.
    #[must_use]
    pub const fn echo_division(self) -> &'static str {
        match self {
            Self::Vocal | Self::Backing | Self::Lead => "1/4",
            Self::Keys | Self::Other | Self::Bass => "1/8",
            Self::Snare | Self::Percussion | Self::Drums | Self::Kick => "1/16",
            Self::Pad | Self::Effects => "1/2",
        }
    }

    /// Whether its low end is its job (a high shelf's boom is not a fault on it).
    #[must_use]
    pub const fn lives_low(self) -> bool {
        matches!(self, Self::Kick | Self::Bass | Self::Drums)
    }
}

/// ⛔ **Whether *Mix it for me* sets this track's level**: a part that plays (audio or MIDI).
#[must_use]
pub const fn is_a_part(kind: TrackKind) -> bool {
    matches!(kind, TrackKind::Audio | TrackKind::Midi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_its_role_by_the_table() {
        for (name, role) in [
            ("Kick", Role::Kick),
            ("Bass Drum", Role::Kick),
            ("Lead Vox", Role::Vocal),
            ("vocals_main", Role::Vocal),
            ("BVs", Role::Backing),
            ("Sub Bass", Role::Bass),
            ("808", Role::Bass),
            ("Hi-Hat", Role::Percussion),
            ("Snare 2", Role::Snare),
            ("Rhodes", Role::Keys),
            ("Warm Pad", Role::Pad),
            ("Riser FX", Role::Effects),
            ("Synth Lead", Role::Lead),
        ] {
            assert_eq!(Role::of_name(name), Some(role), "{name}");
        }
        assert_eq!(Role::of_name("Track 7"), None);
        assert_eq!(Role::of_name("Glockenspiel"), None);
    }

    #[test]
    fn a_track_with_no_word_is_its_kit_or_other() {
        let mut track = Track::new(TrackKind::Midi, "Track 3");
        assert_eq!(Role::of(&track), Role::Other);
        track.drum_kit = true;
        assert_eq!(Role::of(&track), Role::Drums);
    }
}
