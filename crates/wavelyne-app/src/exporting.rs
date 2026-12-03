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
    /// ⛔ **The highest rate it can hold**, or `None` — `Format::max_rate`.
    ///
    /// ▶ Review item 7, 2026-09-25: MP3 stops at 48 kHz, and an MP3 export at
    /// 96 rendered the whole song and then failed at the encoder. It renders
    /// at this rate now ([`ExportSettings::render_rate`]), and the picker says
    /// so beside the rate rather than letting the file's header say it after.
    pub max_rate: Option<u32>,
    /// ⛔ **The depths at which dither does anything** — `Format::dithers_at`.
    ///
    /// ⚠ The picker's switch asks this rather than a rule of its own: FLAC
    /// asked for float is written at 24 bits, so dither applies there, and a
    /// copy of "not at 32" on the page disabled it (review item 16).
    pub dither_depths: Vec<u16>,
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
                max_rate: format.max_rate(),
                dither_depths: Depth::ALL
                    .iter()
                    .filter(|depth| format.dithers_at(**depth))
                    .map(|depth| depth.bits())
                    .collect(),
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
// ⛔ A switch not written — or written as the wrong type — reads as its default
// (`ExportSettings`' rule, see there: 425.5b and TASK-430A), one level further.
// ⚠ `Deserialize` is written by hand below, field by field. A `//` note, not a
// doc line: ts-rs copies doc comments into `src/bindings/`.
#[serde(rename_all = "camelCase", default)]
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
        // ⛔⛔ **ALL THREE, BECAUSE THE ONLY EXPORT THIS PRODUCT HAS IS THE
        // COMPANION FOLDER.**
        //
        // ▶ This was `master` alone — *"the thing a producer means by export
        // when they have not said otherwise"* — written for a bounce dialog that
        // was never built. ⛔ The export that DOES exist is § F-29's companion
        // folder, whose whole specification is *"a collaborator without Wavelyne
        // must never be stuck"*: stems, MIDI, a tempo map and a README. A
        // companion folder holding one mixed file is precisely the stuck the
        // feature exists to prevent.
        //
        // ⚠ Found by wiring these checkboxes up: seven existing gates went red
        // at once because the default they had always run under turned every
        // stem off. A default that no shipped feature agrees with is a default
        // that was describing something else.
        Self {
            master: true,
            stems: true,
            midi: true,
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

/// ⛔ **What *Normalise* brings a render up to**, as a linear sample value.
///
/// ⚠ −1 dBFS, not 0. The true peak between two samples can be higher than
/// either of them, so a file mastered to exactly full scale clips in the
/// converter of whatever plays it — audible, and invisible to a sample meter.
/// One decibel is the headroom every mastering guide asks for and costs nothing.
pub const TARGET_PEAK: f32 = 0.891_250_9;

/// ⛔ **The defaults a bounce starts from.**
///
/// ⚠ **Settings holds these; the export dialog starts from them and can
/// override per bounce.** That is TASK-097A's shape: the section is where a
/// producer says what they usually want, not where they say what this one
/// bounce does.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
// ⛔⛔ **AND A PART WRITTEN AS THE WRONG TYPE FALLS BACK ALONE** — TASK-430A
// (carried from 425.5b). ▶ `default` covered a missing part; a number where a
// string goes (`"folder": 7`) still failed the whole object, and every setting
// the producer had chosen went back to its default. ⚠ So `Deserialize` is
// written by hand (`impl Deserialize for ExportSettings`): each part read on
// its own, a part that does not read being that part's default.
// ⛔⛔ **A PART NOT WRITTEN READS AS ITS DEFAULT** — the closeout's
// release-window probe (425.5b). ▶ The page writes only the parts of `export`
// that moved (`partsChanged`, #15), so a fresh profile that chose a folder
// stored `{"folder": "…"}` and nothing else. Without `default` that failed to
// parse whole, `prefs::export_settings_in` fell back to every default — an
// empty folder — and the Final check's masters, the companion export and the
// audio drags asked for a folder the producer had already chosen. ⚠ Each
// missing field is `Self::default()`'s, the one the page's `DEFAULTS.export`
// is held to (`src/state/exportdefaults.test.ts`). A `//` note, not a doc
// line: ts-rs copies doc comments into `src/bindings/`.
#[serde(rename_all = "camelCase", default)]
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

/// ⛔ **One part of a stored object, read alone** (TASK-430A): its value when
/// it reads as `T`, else `fallback` — so one bad part never takes the others.
fn part<T: serde::de::DeserializeOwned>(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    fallback: T,
) -> T {
    object
        .get(key)
        .and_then(|value| T::deserialize(value).ok())
        .unwrap_or(fallback)
}

impl<'de> Deserialize<'de> for Writes {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let Some(object) = value.as_object() else {
            return Ok(Self::default());
        };
        let fallback = Self::default();
        Ok(Self {
            master: part(object, "master", fallback.master),
            stems: part(object, "stems", fallback.stems),
            midi: part(object, "midi", fallback.midi),
        })
    }
}

impl<'de> Deserialize<'de> for ExportSettings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let Some(object) = value.as_object() else {
            return Ok(Self::default());
        };
        let fallback = Self::default();
        // ⚠ The keys are the camelCase names `Serialize` writes (`rename_all`).
        Ok(Self {
            format: part(object, "format", fallback.format),
            sample_rate: part(object, "sampleRate", fallback.sample_rate),
            depth: part(object, "depth", fallback.depth),
            dither: part(object, "dither", fallback.dither),
            writes: part(object, "writes", fallback.writes),
            stem_pattern: part(object, "stemPattern", fallback.stem_pattern),
            folder: part(object, "folder", fallback.folder),
            normalise: part(object, "normalise", fallback.normalise),
            tail_seconds: part(object, "tailSeconds", fallback.tail_seconds),
        })
    }
}

impl ExportSettings {
    /// The folder Settings ▸ Export names, when it is one to write into: set, on this
    /// machine, and a directory.
    ///
    /// ⛔ **Asked whether it is local before anything touches it** (Gemini's review,
    /// S-8): a stored path on a network share was used as soon as it was a directory,
    /// and on Windows the asking is an SMB session that hands over the producer's
    /// NetNTLMv2 hash. One rule for the three exports that read it.
    #[must_use]
    pub fn stored_folder(&self) -> Option<std::path::PathBuf> {
        let stored = std::path::PathBuf::from(&self.folder);
        (!self.folder.trim().is_empty()
            && wavelyne_explorer::peaks::is_local_file(&stored)
            && stored.is_dir())
        .then_some(stored)
    }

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
        if Format::from_token(&self.format).is_none() {
            self.format = Format::Wav.token().to_owned();
        }
        if !wavelyne_audio::device::PREFERRED_RATES.contains(&self.sample_rate) {
            self.sample_rate = 48_000;
        }
        if Depth::from_bits(self.depth).is_none() {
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
        Format::from_token(&self.format).unwrap_or(Format::Wav)
    }

    /// ⛔⛔ **THE RATE AN EXPORT RENDERS AT** — IA6.
    ///
    /// ▶ `sample_rate` had no production reader: Settings ▸ Export offered 44.1
    /// to 192 kHz and every file came out at the interface's rate. ⚠ One of
    /// `PREFERRED_RATES` or 48 kHz — the rule [`Self::sanitised`] applies, asked
    /// here too so an unsanitised value can never reach the renderer as a
    /// division by zero.
    ///
    /// ⛔⛔ **AND NEVER ABOVE WHAT THE FORMAT CAN HOLD** — review item 7,
    /// 2026-09-25. ▶ MPEG-1 Layer III stops at 48 kHz: an MP3 export at 96
    /// rendered the whole song at 96 and then the encoder refused it, every
    /// time, after the wait. ⚠ Rendered AT the format's ceiling rather than
    /// resampled down to it — the render already runs at any rate, so this is
    /// the same song through the same devices with no second resampler. The
    /// picker says so beside the rate (`FormatRow::max_rate`).
    #[must_use]
    pub fn render_rate(&self) -> u32 {
        let chosen = if wavelyne_audio::device::PREFERRED_RATES.contains(&self.sample_rate) {
            self.sample_rate
        } else {
            48_000
        };
        self.chosen_format()
            .max_rate()
            .map_or(chosen, |max| chosen.min(max))
    }

    /// The chosen depth, or `None` for a bit count no encoder writes —
    /// [`Self::sanitised`] replaces one of those with 24.
    #[must_use]
    pub fn chosen_depth(&self) -> Option<Depth> {
        Depth::from_bits(self.depth)
    }

    /// ⛔ **Whether dither would do anything at the chosen depth and format.**
    ///
    /// ⚠ Answered here so the interface and the encoder cannot disagree: the
    /// checkbox is disabled by the same question the encoder asks —
    /// `Format::dithers_at`, which `FormatRow::dither_depths` carries.
    ///
    /// ⛔ **Of the depth WRITTEN** — review item 16, 2026-09-25. ▶ This asked
    /// the picker's label, so a FLAC asked for as 32-bit float — which FLAC
    /// writes at 24, throwing bits away — was refused dither, and the dither
    /// the encoder applies there was unreachable from the product. ⚠ A lossy
    /// format never takes one: it re-quantises to its own representation.
    #[must_use]
    pub fn dither_applies(&self) -> bool {
        self.chosen_depth()
            .is_some_and(|depth| self.chosen_format().dithers_at(depth))
    }

    /// ⛔⛔ **WHETHER THIS EXPORT IS DITHERED** — the switch AND whether it
    /// does anything. What the encoder is told.
    ///
    /// ▶ `companion::write_stem` passed [`Self::dither_applies`] — *"would
    /// dither do anything here"*, the question that greys the switch — and
    /// never asked the switch itself. So every 16- and 24-bit export was
    /// dithered whether the producer ticked it or not, and it defaults to OFF.
    /// ⚠ Found 2026-09-25 when dither was seeded per file (review item 16) and
    /// a mix and a stem of the same audio stopped matching byte for byte.
    #[must_use]
    pub fn dithers(&self) -> bool {
        self.dither && self.dither_applies()
    }

    /// ⛔⛔ **THE GAIN THAT BRINGS A RENDER TO THE TARGET PEAK** — `normalise`.
    ///
    /// ▶ The switch is *"whether to bring the result to a target peak"* and it
    /// had **no reader**: a producer ticked Normalise and got exactly the same
    /// file. Answers `1.0` when the switch is off, when the render is silent,
    /// and when it already peaks at the target.
    ///
    /// ⛔ **It never turns anything UP past the target and never pushes a
    /// quiet mix to full scale by surprise** — the factor is applied as given,
    /// so a mix peaking at −20 dBFS does reach −1, which is what normalising
    /// means. ⚠ What it will not do is exceed the target: the factor is
    /// computed FROM the peak, so the result is the target by construction.
    ///
    /// ⚠ `TARGET_PEAK` is −1 dBFS rather than 0. True peak between samples can
    /// exceed the sample peak, and a file mastered to exactly 0 clips in the
    /// converter of whatever plays it back — which a producer hears and a meter
    /// does not show.
    #[must_use]
    pub fn normalise_gain(&self, peak: f32) -> f32 {
        if !self.normalise || !peak.is_finite() || peak <= f32::EPSILON {
            return 1.0;
        }
        TARGET_PEAK / peak
    }

    /// ⛔⛔ **THE TAIL, IN FRAMES OF THIS SESSION.**
    ///
    /// ▶ `tail_seconds` is *"how much reverb to let ring past the end"* and
    /// had **no reader** — so every export ended on the song's last frame and
    /// cut every reverb and delay tail off mid-ring. `bounce::render` takes this
    /// and keeps processing that many frames after the last clip.
    ///
    /// ⚠ Clamped by `sanitised` to [`MAX_TAIL_SECONDS`] before it ever gets
    /// here; the saturating conversion is the second lock on a hand-edited
    /// document carrying an hour.
    #[must_use]
    pub fn tail_frames(&self, sample_rate: u32) -> usize {
        let seconds = self.tail_seconds.clamp(0.0, MAX_TAIL_SECONDS);
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let frames = (seconds * f64::from(sample_rate)) as usize;
        frames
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

/// ⛔ **How a long render says how far through the current file it is**, in
/// parts per thousand.
///
/// ⚠ **A closure the CALLER supplies, never a channel this crate owns.**
/// `bounce` and `companion` run on a worker thread and already hold everything
/// they need; the one thing they must not decide is *where* the figure goes.
/// ▶ `src-tauri` supplies one that writes the meter courier — the only channel
/// that reaches this product's webview at all — and every test supplies one
/// that ignores it.
pub type Permille<'a> = &'a dyn Fn(u32);

/// ⛔ **A reporter that goes nowhere**, for every caller that wants no bar.
///
/// ⚠ Named rather than written as `&|_| {}` at each site, so "this render
/// reports nothing" is a thing a reader can see rather than infer from an empty
/// closure body.
///
/// ⚠ No `#[must_use]`: the return type is a reference, which already carries
/// one, and a doubled attribute is a `-D warnings` failure.
pub fn silent() -> Permille<'static> {
    &|_| {}
}

/// ⛔⛔ **WHAT A BOUNCE IN FLIGHT REPORTS — TWO NUMBERS.**
///
/// ▶ *"Per-file progress AND overall progress when writing stems, because
/// 'file 7 of 24' is the number a producer actually wants."*
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Bouncing {
    /// Which file this is, 1-based. ⚠ 1-based because it is read by a person,
    /// and because `0` is how the courier says *no export is running*.
    pub file: u32,
    /// How many files the whole job writes.
    pub files: u32,
    /// ⛔ **How far through the current file**, in parts per thousand.
    ///
    /// ⚠ **Permille rather than frames, and that is the courier's doing.**
    /// This travelled as `done`/`total` frames and a `name` — and then nothing
    /// carried it, because `app.emit` reaches nobody in this product and the
    /// meter snapshot is the only channel that works. ⛔ The snapshot carries
    /// fixed-width words; a track name cannot ride it at all. ▶ So the type is
    /// now exactly what can travel, which is what stopped it being a shape with
    /// no producer and no consumer for two phases. See
    /// `wavelyne_audio::meter::Signals::export_permille`.
    pub permille: u32,
}

impl Bouncing {
    /// ⛔ **Whether an export is running at all.** ⚠ `file` is 1-based, so a
    /// zero is the off state rather than the first file.
    #[must_use]
    pub const fn running(&self) -> bool {
        self.file > 0 && self.files > 0
    }

    /// How far through the current file, `0…1`.
    #[must_use]
    pub fn file_fraction(&self) -> f64 {
        f64::from(self.permille.min(1_000)) / 1_000.0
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

    /// ⛔ Gemini's review (2026-12-01), S-8: the stored export folder was used if it was a
    /// directory, wherever it was. A path on a network share is an SMB session that hands
    /// over the producer's NetNTLMv2 hash, and a device path reaches past the file
    /// system; neither is a folder to export into. (`\\.\C:\Windows` is a directory to
    /// Windows and not a local path to `is_local_file`, which is the difference.)
    #[test]
    fn only_a_local_folder_is_the_stored_export_folder() {
        let at = |folder: &str| ExportSettings {
            folder: folder.to_owned(),
            ..ExportSettings::default()
        };
        assert_eq!(at("").stored_folder(), None);
        let here = std::env::temp_dir();
        assert_eq!(at(&here.to_string_lossy()).stored_folder(), Some(here));
        if cfg!(windows) {
            assert_eq!(at(r"\\.\C:\Windows").stored_folder(), None, "a device path");
            assert_eq!(
                at(r"\\127.0.0.1\no-such-share-freally").stored_folder(),
                None
            );
        }
    }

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

    /// ⛔ **The picker's two rules are the encoder's, carried rather than
    /// copied** — the ceiling a format has, and the depths dither means
    /// anything at.
    #[test]
    fn every_row_carries_its_formats_own_limits() {
        for row in options().formats {
            assert_eq!(row.max_rate, row.format.max_rate(), "{}", row.token);
            let dithers: Vec<u16> = Depth::ALL
                .iter()
                .filter(|depth| row.format.dithers_at(**depth))
                .map(|depth| depth.bits())
                .collect();
            assert_eq!(row.dither_depths, dithers, "{}", row.token);
        }
        let mp3 = options()
            .formats
            .into_iter()
            .find(|row| row.format == Format::Mp3)
            .expect("MP3 is offered");
        assert_eq!(mp3.max_rate, Some(48_000));
        assert!(mp3.dither_depths.is_empty());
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

    /// ⛔⛔ **Review item 16 — FLAC ASKED FOR AS FLOAT IS WRITTEN AT 24 BITS,
    /// SO DITHER APPLIES.** The question is the depth WRITTEN, which is the
    /// rule the encoder already follows; asked of the picker's label, the
    /// encoder's dither for that case was unreachable from the product.
    #[test]
    fn dither_applies_to_a_flac_asked_for_as_float() {
        let flac = ExportSettings {
            format: "flac".to_owned(),
            depth: 32,
            ..ExportSettings::default()
        };
        assert!(
            flac.dither_applies(),
            "⛔ a float-asked FLAC is written at 24 bits and was refused dither"
        );
        // ⚠ And a float WAV still is not: it keeps every bit.
        let wav = ExportSettings {
            format: "wav".to_owned(),
            depth: 32,
            ..ExportSettings::default()
        };
        assert!(!wav.dither_applies());
    }

    /// ⛔⛔ **The switch OFF never dithers**, and ON dithers only where dither
    /// does anything — see `ExportSettings::dithers`.
    #[test]
    fn the_switch_off_never_dithers() {
        let at = |format: &str, depth: u16, dither: bool| {
            ExportSettings {
                format: format.to_owned(),
                depth,
                dither,
                ..ExportSettings::default()
            }
            .dithers()
        };
        assert!(!at("wav", 24, false), "⛔ the default — OFF — dithered");
        assert!(!at("wav", 16, false), "⛔ OFF dithered at 16 bits");
        assert!(at("wav", 16, true));
        assert!(at("flac", 32, true), "FLAC writes float at 24");
        assert!(!at("wav", 32, true), "a float WAV keeps every bit");
        assert!(!at("mp3", 16, true), "a lossy format never");
    }

    /// ⛔⛔ **Review item 7 — AN MP3 RENDERS AT 48 kHz AT MOST.** MPEG-1 Layer
    /// III stops there and the encoder refuses above it, so a 96 kHz MP3
    /// rendered the whole song and then failed.
    #[test]
    fn an_mp3_renders_at_48_khz_at_most() {
        for (rate, expected) in [
            (44_100, 44_100),
            (48_000, 48_000),
            (88_200, 48_000),
            (96_000, 48_000),
            (176_400, 48_000),
            (192_000, 48_000),
        ] {
            let mp3 = ExportSettings {
                format: "mp3".to_owned(),
                sample_rate: rate,
                ..ExportSettings::default()
            };
            assert_eq!(
                mp3.render_rate(),
                expected,
                "⛔ an MP3 asked for at {rate} Hz renders at {}",
                mp3.render_rate()
            );
        }
        // ⚠ And nothing else is touched: a WAV at 192 kHz is a WAV at 192 kHz.
        let wav = ExportSettings {
            sample_rate: 192_000,
            ..ExportSettings::default()
        };
        assert_eq!(wav.render_rate(), 192_000);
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
            permille: 500,
        };
        assert!((half_way_through_the_first.overall_fraction() - 0.125).abs() < 1e-9);

        let starting_the_first = Bouncing {
            file: 1,
            files: 4,
            permille: 0,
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
            permille: 1_000,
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
            permille: 500,
        };
        assert!((seventh.file_fraction() - 0.5).abs() < 1e-9);
        assert!((seventh.overall_fraction() - 0.270_833).abs() < 1e-5);
        assert!(seventh.file_fraction() > seventh.overall_fraction());
    }

    #[test]
    fn an_empty_job_is_finished_rather_than_stuck_at_zero() {
        assert!((Bouncing::default().overall_fraction() - 1.0).abs() < 1e-9);
        // ⚠ The default is the OFF state, and it must read as such rather than
        // as a job that is stuck at the start.
        assert!(!Bouncing::default().running());
    }
}
