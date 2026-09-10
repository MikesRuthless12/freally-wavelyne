//! ⛔⛔ **WHAT SETTINGS ▸ EXPORT OFFERS, AND WHAT A LONG BOUNCE REPORTS.**
//!
//! ▶ TASK-097A. [`wavelyne_audio::export`] builds the encoder; **this is where a
//! producer chooses what it does**, and it is a twelfth section in the Settings
//! modal.
//!
//! ## ⛔ THE LISTS COME FROM ONE PLACE, AND THAT IS THE POINT
//!
//! ▶ TASK-097A: the sample rates are *"the same list
//! `wavelyne-audio::device::PREFERRED_RATES` already names, **from that one place**
//! rather than typed a second time here."*
//!
//! ⚠ **A picker with its own copy of a list is a picker that will offer a rate
//! the engine refuses**, and the failure arrives at the end of a bounce rather
//! than in the menu. The same argument covers the formats and the depths:
//! `Format::ALL` and `Depth::ALL` are the encoder's own, and this module only
//! carries them across the seam.
//!
//! ## ⛔ AND THE PROGRESS IS TWO NUMBERS, NOT ONE
//!
//! ▶ *"Per-file progress **and** overall progress when writing stems, because
//! 'file 7 of 24' is the number a producer actually wants."*
//!
//! ⚠ **One number cannot say both.** A bar at 40 % during a 24-stem bounce is
//! ambiguous between *"most of the way through this stem"* and *"most of the
//! way through the job"*, and those are twenty minutes apart.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_audio::export::{Depth, Format};

/// ⛔ **One entry in the format picker.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct FormatRow {
    /// The format itself.
    pub format: Format,
    /// `wav`, for a test id and a stored setting.
    pub token: String,
    /// ⛔ **Whether this build can write it.**
    ///
    /// ⚠ **Shown DISABLED with a reason rather than omitted**, which is
    /// TASK-097A's own rule: a producer looking for a format they know exists
    /// and not finding it concludes the product cannot do it, and stops
    /// looking. All five are available as of TASK-097; AAC is not built and
    /// will arrive here as the first `false`.
    pub available: bool,
    /// ⚠ Whether bit depth means anything to it — see [`Options::depths`].
    pub lossless: bool,
}

/// ⛔ **Everything the export picker draws**, from the one place each list
/// already lives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Options {
    /// Every format, available or not.
    pub formats: Vec<FormatRow>,
    /// ⛔ **`PREFERRED_RATES`, carried rather than copied.**
    pub rates: Vec<u32>,
    /// 16, 24, 32-float — the encoder's own list.
    pub depths: Vec<u16>,
}

/// The options this build offers.
#[must_use]
pub fn options() -> Options {
    Options {
        formats: Format::ALL
            .iter()
            .map(|format| FormatRow {
                format: *format,
                token: format.token().to_owned(),
                available: format.available(),
                lossless: format.lossless(),
            })
            .collect(),
        // ⛔ **THE ONE PLACE.** See the module note.
        rates: wavelyne_audio::device::PREFERRED_RATES.to_vec(),
        depths: Depth::ALL.iter().map(|depth| depth.bits()).collect(),
    }
}

/// ⛔ **What a bounce writes.**
///
/// ⚠ **A set of flags rather than one choice**, because *"master, stems, MIDI,
/// **or a combination**"* is the requirement. A producer delivering a mix and
/// its stems in one pass is the ordinary case, not an unusual one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Writes {
    /// The summed mix.
    pub master: bool,
    /// One file per track.
    pub stems: bool,
    /// A `.mid` of the project's notes.
    pub midi: bool,
}

impl Default for Writes {
    fn default() -> Self {
        // ⚠ The master alone: the thing a producer means by *"export"* when
        // they have not said otherwise.
        Self {
            master: true,
            stems: false,
            midi: false,
        }
    }
}

impl Writes {
    /// ⛔ **Whether this asks for anything at all.**
    ///
    /// ⚠ A bounce with all three off is a button that runs and produces
    /// nothing, and the honest answer is a refusal before it starts.
    #[must_use]
    pub const fn any(self) -> bool {
        self.master || self.stems || self.midi
    }
}

/// ⛔ **How long to let the tail ring past the end.**
///
/// ▶ TASK-097A names it as *"the setting whose absence truncates every
/// bounce"*. ⚠ A reverb over the last chord is part of the music; a bounce that
/// stops at the final note cuts it dead, and the producer hears it as the file
/// being broken.
pub const DEFAULT_TAIL_SECONDS: f64 = 2.0;

/// ⛔ **The most tail anybody may ask for.**
///
/// ⚠ A bound against a stored file rather than a product limit — the same
/// distinction as `MAX_ROOTS_CARRIED`. Thirty seconds is longer than any real
/// reverb tail and short enough that a corrupt settings file cannot turn a
/// three-minute bounce into an hour of silence.
pub const MAX_TAIL_SECONDS: f64 = 30.0;

/// ⛔ **The defaults a bounce starts from.**
///
/// ⚠ **Settings holds these; the export dialog starts from them and can
/// override per bounce.** That is TASK-097A's shape: the section is where a
/// producer says what they usually want, not where they say what this one
/// bounce does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ExportSettings {
    /// `wav` — the token, so an unknown one from a later version reads as the
    /// default rather than failing to parse the whole document.
    pub format: String,
    /// Hz.
    pub sample_rate: u32,
    /// Bits.
    pub depth: u16,
    /// ⚠ Applies only when reducing depth — [`Depth::takes_dither`].
    pub dither: bool,
    /// Master, stems, MIDI, or a combination.
    pub writes: Writes,
    /// ⛔ **How a stem is named**, with `{track}` and `{project}`.
    pub stem_pattern: String,
    /// Where to write. ⚠ Empty means *ask each time*.
    pub folder: String,
    /// Whether to bring the result to a target peak.
    pub normalise: bool,
    /// How much reverb to let ring past the end.
    pub tail_seconds: f64,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: Format::Wav.token().to_owned(),
            // ⚠ 48 kHz rather than 44.1: it is what every interface this
            // product opens defaults to, and what the engine runs at.
            sample_rate: 48_000,
            depth: 24,
            // ⛔ **Off by default.** Dither is a decision about the audio, and
            // one a producer should make deliberately rather than discover.
            dither: false,
            writes: Writes::default(),
            stem_pattern: "{project} - {track}".to_owned(),
            folder: String::new(),
            normalise: false,
            tail_seconds: DEFAULT_TAIL_SECONDS,
        }
    }
}

impl ExportSettings {
    /// ⛔⛔ **A STORED DOCUMENT IS UNTRUSTED, SO EVERY FIELD IS CHECKED ON THE
    /// WAY IN.**
    ///
    /// ⚠ **Clamped and defaulted rather than refused.** A settings file with
    /// one bad field should not stop the application opening — the same rule
    /// `read_template` follows. ⛔ But a bad field must not survive either: a
    /// rate of zero is a division, and a format token nothing knows is a picker
    /// with nothing selected.
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        if !Format::ALL.iter().any(|f| f.token() == self.format) {
            self.format = Format::Wav.token().to_owned();
        }
        if !wavelyne_audio::device::PREFERRED_RATES.contains(&self.sample_rate) {
            self.sample_rate = 48_000;
        }
        if !Depth::ALL.iter().any(|d| d.bits() == self.depth) {
            self.depth = 24;
        }
        if self.stem_pattern.trim().is_empty() {
            self.stem_pattern = Self::default().stem_pattern;
        }
        self.tail_seconds = self.tail_seconds.clamp(0.0, MAX_TAIL_SECONDS);
        self
    }

    /// The chosen format, or WAV.
    #[must_use]
    pub fn chosen_format(&self) -> Format {
        Format::ALL
            .iter()
            .copied()
            .find(|f| f.token() == self.format)
            .unwrap_or(Format::Wav)
    }

    /// ⛔ **Whether dither would do anything at the chosen depth and format.**
    ///
    /// ⚠ Answered here so the interface and the encoder cannot disagree: the
    /// checkbox is disabled by the same question the encoder asks.
    #[must_use]
    pub fn dither_applies(&self) -> bool {
        if !self.chosen_format().lossless() {
            // ⚠ A lossy format re-quantises to its own representation; a dither
            // aimed at a bit depth it does not have is noise for nothing.
            return false;
        }
        Depth::ALL
            .iter()
            .find(|d| d.bits() == self.depth)
            .is_some_and(|d| d.takes_dither())
    }

    /// ⛔ **What one stem is called**, with the pattern filled in.
    ///
    /// ⚠ **The separator is stripped from the parts, not from the result.** A
    /// track called `Kick/Snare` would otherwise put a stem in a folder that
    /// does not exist — or, on Windows, fail the write with a message about a
    /// path rather than about a name.
    #[must_use]
    pub fn stem_name(&self, project: &str, track: &str) -> String {
        let safe = |text: &str| -> String {
            text.chars()
                .map(|c| if FORBIDDEN.contains(&c) { '-' } else { c })
                .collect::<String>()
                .trim()
                .to_owned()
        };
        self.stem_pattern
            .replace("{project}", &safe(project))
            .replace("{track}", &safe(track))
    }
}

/// ⚠ The union of what Windows, macOS and Linux refuse in a file name. ⛔ The
/// strictest of the three, everywhere, because a project made on one is opened
/// on another.
const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0'];

/// ⛔⛔ **WHAT A BOUNCE IN FLIGHT REPORTS — TWO NUMBERS.**
///
/// ▶ *"Per-file progress AND overall progress when writing stems, because
/// 'file 7 of 24' is the number a producer actually wants."*
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Bouncing {
    /// Which file this is, 1-based. ⚠ 1-based because it is read by a person.
    pub file: u32,
    /// How many files the whole job writes.
    pub files: u32,
    /// What the current one is called.
    pub name: String,
    /// Frames written of the current file.
    #[ts(type = "number")]
    pub done: u64,
    /// Frames in the current file.
    #[ts(type = "number")]
    pub total: u64,
}

impl Bouncing {
    /// How far through the current file, `0…1`.
    #[must_use]
    pub fn file_fraction(&self) -> f64 {
        if self.total == 0 {
            return 1.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.done as f64 / self.total as f64
        }
    }

    /// ⛔⛔ **HOW FAR THROUGH THE WHOLE JOB, AND IT IS NOT `file / files`.**
    ///
    /// ⚠ **The completed files PLUS the fraction of this one.** `file / files`
    /// alone jumps in steps and reads as stuck for the whole of a long stem;
    /// worse, it shows 1/24 done the instant the first one *starts*, which is
    /// an overall bar that is ahead of the truth from its first frame.
    #[must_use]
    pub fn overall_fraction(&self) -> f64 {
        if self.files == 0 {
            return 1.0;
        }
        let finished = f64::from(self.file.saturating_sub(1));
        (finished + self.file_fraction()) / f64::from(self.files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rates_are_the_engines_own_list() {
        // ⛔⛔ **TASK-097A's rule, and the reason it exists.** A picker with its
        // own copy will offer a rate the engine refuses, and the failure lands
        // at the end of a bounce rather than in the menu.
        assert_eq!(
            options().rates,
            wavelyne_audio::device::PREFERRED_RATES.to_vec()
        );
        assert_eq!(options().rates.len(), 6);
    }

    #[test]
    fn every_format_is_offered_and_says_whether_it_can_be_written() {
        // ⚠ Shown DISABLED with a reason rather than omitted — a producer who
        // cannot find a format they know exists concludes the product cannot do
        // it, and stops looking.
        let rows = options().formats;
        assert_eq!(rows.len(), Format::ALL.len());
        for row in &rows {
            assert_eq!(row.available, row.format.available());
            assert_eq!(row.lossless, row.format.lossless());
            assert!(!row.token.is_empty());
        }
    }

    #[test]
    fn the_depths_are_the_encoders_own_list() {
        assert_eq!(options().depths, vec![16, 24, 32]);
    }

    // ── The stored document is untrusted ─────────────────────────────────

    #[test]
    fn a_rate_the_engine_will_not_open_is_replaced_rather_than_kept() {
        let settings = ExportSettings {
            sample_rate: 12_345,
            ..ExportSettings::default()
        }
        .sanitised();
        assert_eq!(settings.sample_rate, 48_000);
    }

    #[test]
    fn a_format_token_nothing_knows_falls_back_to_wav() {
        // ⚠ Otherwise the picker opens with nothing selected, which reads as a
        // broken screen rather than as a setting from a later version.
        let settings = ExportSettings {
            format: "aac".to_owned(),
            ..ExportSettings::default()
        }
        .sanitised();
        assert_eq!(settings.format, "wav");
        assert_eq!(settings.chosen_format(), Format::Wav);
    }

    #[test]
    fn a_depth_that_is_not_a_depth_is_replaced() {
        let settings = ExportSettings {
            depth: 7,
            ..ExportSettings::default()
        }
        .sanitised();
        assert_eq!(settings.depth, 24);
    }

    #[test]
    fn an_absurd_tail_is_clamped_rather_than_making_an_hour_of_silence() {
        let settings = ExportSettings {
            tail_seconds: 9_999.0,
            ..ExportSettings::default()
        }
        .sanitised();
        assert!((settings.tail_seconds - MAX_TAIL_SECONDS).abs() < 1e-9);

        let settings = ExportSettings {
            tail_seconds: -5.0,
            ..ExportSettings::default()
        }
        .sanitised();
        assert!(settings.tail_seconds >= 0.0);
    }

    #[test]
    fn an_empty_stem_pattern_becomes_the_default_rather_than_an_empty_name() {
        let settings = ExportSettings {
            stem_pattern: "   ".to_owned(),
            ..ExportSettings::default()
        }
        .sanitised();
        assert!(!settings.stem_pattern.trim().is_empty());
    }

    #[test]
    fn a_default_settings_document_survives_its_own_sanitiser() {
        // ⚠ The gate that catches a default which the checks would reject —
        // which would mean the product shipped unable to open its own settings.
        let default = ExportSettings::default();
        assert_eq!(default.clone().sanitised(), default);
    }

    // ── Naming ───────────────────────────────────────────────────────────

    #[test]
    fn a_track_name_with_a_slash_does_not_become_a_folder() {
        // ⛔ A track called `Kick/Snare` would otherwise put a stem in a folder
        // that does not exist, or fail the write with a message about a path
        // rather than about a name.
        let settings = ExportSettings::default();
        let name = settings.stem_name("Song", "Kick/Snare");
        assert!(!name.contains('/'), "{name}");
        assert!(name.contains("Kick-Snare"), "{name}");
    }

    #[test]
    fn every_character_the_three_platforms_refuse_is_replaced() {
        // ⚠ The strictest of the three, everywhere: a project made on one is
        // opened on another.
        let settings = ExportSettings::default();
        let name = settings.stem_name("P", "a/b\\c:d*e?f\"g<h>i|j");
        for bad in FORBIDDEN {
            assert!(!name.contains(*bad), "{name} still has {bad:?}");
        }
    }

    #[test]
    fn the_pattern_fills_in_both_names() {
        let settings = ExportSettings::default();
        assert_eq!(settings.stem_name("Nocturne", "Bass"), "Nocturne - Bass");
    }

    // ── Dither applies only where it means something ─────────────────────

    #[test]
    fn dither_is_offered_at_16_and_24_and_not_at_float() {
        let at = |depth| {
            ExportSettings {
                depth,
                ..ExportSettings::default()
            }
            .dither_applies()
        };
        assert!(at(16));
        assert!(at(24));
        assert!(
            !at(32),
            "dither was offered for a float export, which throws no bits away"
        );
    }

    #[test]
    fn dither_is_not_offered_for_a_lossy_format() {
        // ⚠ A lossy codec re-quantises to its own representation; a dither
        // aimed at a bit depth it does not have is noise for nothing.
        let settings = ExportSettings {
            format: "mp3".to_owned(),
            depth: 16,
            ..ExportSettings::default()
        };
        assert!(!settings.dither_applies());
    }

    // ── What to write ────────────────────────────────────────────────────

    #[test]
    fn a_bounce_that_writes_nothing_says_so() {
        // ⚠ A button that runs and produces nothing is worse than a refusal.
        assert!(!Writes {
            master: false,
            stems: false,
            midi: false
        }
        .any());
        assert!(Writes::default().any());
    }

    // ── The two progress numbers ─────────────────────────────────────────

    #[test]
    fn the_overall_bar_counts_finished_files_plus_this_one() {
        // ⛔⛔ **NOT `file / files`.** That jumps in steps, reads as stuck for
        // the whole of a long stem, and shows 1/24 done the instant the first
        // one STARTS — a bar ahead of the truth from its first frame.
        let half_way_through_the_first = Bouncing {
            file: 1,
            files: 4,
            name: "Kick".to_owned(),
            done: 50,
            total: 100,
        };
        assert!((half_way_through_the_first.overall_fraction() - 0.125).abs() < 1e-9);

        let starting_the_first = Bouncing {
            file: 1,
            files: 4,
            name: "Kick".to_owned(),
            done: 0,
            total: 100,
        };
        assert!(
            (starting_the_first.overall_fraction() - 0.0).abs() < 1e-9,
            "the overall bar was already ahead when the first file began"
        );
    }

    #[test]
    fn the_last_frame_of_the_last_file_is_the_whole_job_done() {
        let finishing = Bouncing {
            file: 4,
            files: 4,
            name: "Vox".to_owned(),
            done: 100,
            total: 100,
        };
        assert!((finishing.overall_fraction() - 1.0).abs() < 1e-9);
        assert!((finishing.file_fraction() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_two_numbers_are_different_and_both_are_needed() {
        // ⚠ **One number cannot say both.** Halfway through the seventh of
        // twenty-four is 50 % of a file and 27 % of the job — twenty minutes
        // apart, and a single bar is ambiguous between them.
        let seventh = Bouncing {
            file: 7,
            files: 24,
            name: "Gtr".to_owned(),
            done: 500,
            total: 1_000,
        };
        assert!((seventh.file_fraction() - 0.5).abs() < 1e-9);
        assert!((seventh.overall_fraction() - 0.270_833).abs() < 1e-5);
        assert!(seventh.file_fraction() > seventh.overall_fraction());
    }

    #[test]
    fn an_empty_job_is_finished_rather_than_stuck_at_zero() {
        assert!((Bouncing::default().overall_fraction() - 1.0).abs() < 1e-9);
        assert!((Bouncing::default().file_fraction() - 1.0).abs() < 1e-9);
    }
}
