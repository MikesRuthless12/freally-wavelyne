//! ⛔⛔ **THE LOUDNESS STAIRCASE** — Phase M6, TASK-419 (PRD FR-127), Freally
//! Finalcheck's plan (FR-020–FR-026) made Wavelyne's.
//!
//! ▶ *"Per-section loudness from the arrangement's sections (target, tolerance,
//! the chorus-over-verse margin)."* One integrated number hides a song's shape:
//! a chorus that does not lift over its verse reads the same as one that does.
//!
//! # ⛔ The sections are the arrangement's markers
//!
//! A section runs from one marker to the next (the last to the song's end);
//! before the first marker, if there is anything, is a section of its own. Its
//! KIND comes from its name, by keyword (`verse`, `chorus` / `hook` / `drop`,
//! `intro`, `outro`, `bridge` / `breakdown`, `pre-chorus` / `build`), as
//! Finalcheck's importers guessed it (TASK-064) — ⚠ English keywords: a marker
//! named in another language reads as *other*, and keeps the *other* target.
//!
//! # ⛔ What is measured, and against what
//!
//! - **The mix as it plays** — the session's master, rendered offline as an
//!   export renders it, streamed (TASK-422): nothing is held but a block.
//! - **Each section's own gated integrated loudness** (BS.1770-5, the studio's
//!   `PrintMeter`, one per section) — Finalcheck TASK-056's default — against
//!   its kind's target, ± the tolerance.
//! - **The chorus-over-verse margin** (Finalcheck FR-022): each chorus against
//!   the nearest verse before it; flagged when it does not lift by the margin.
//!   No verse before it: nothing to compare, and it says so.
//! - **The line**: the whole song's short-term loudness once a second, for the
//!   stairs to be drawn against.
//!
//! ⛔ Measuring changes nothing in the project.

use wavelyne_audio::mixer::Mixer;
use wavelyne_project::project::Project;
use wavelyne_studio::loudness::PrintMeter;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::reading;
use crate::bounce::{BounceError, Plugins, Reading};
use crate::mixer::Projection;

/// The rate the staircase renders the mix at.
pub const RATE: u32 = 48_000;

/// What part of a song a section is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum SectionKind {
    /// The opening.
    Intro,
    /// A verse.
    Verse,
    /// The lift into a chorus.
    PreChorus,
    /// A chorus (a hook, a drop).
    Chorus,
    /// A bridge or a breakdown.
    Bridge,
    /// The ending.
    Outro,
    /// Anything else.
    Other,
}

/// ⛔ **A section's kind, from its marker's name** — see the module's note.
#[must_use]
pub fn kind_of(name: &str) -> SectionKind {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    // ⚠ Before "chorus": a pre-chorus names a chorus too.
    if has(&["pre-chorus", "prechorus", "pre chorus", "build", "lift"]) {
        SectionKind::PreChorus
    } else if has(&["chorus", "hook", "drop", "refrain"]) {
        SectionKind::Chorus
    } else if has(&["verse"]) {
        SectionKind::Verse
    } else if has(&["intro"]) {
        SectionKind::Intro
    } else if has(&["outro", "ending", "coda"]) {
        SectionKind::Outro
    } else if has(&["bridge", "breakdown", "middle 8", "middle eight"]) {
        SectionKind::Bridge
    } else {
        SectionKind::Other
    }
}

/// ⛔ **The staircase's settings** — a target for each kind of section, one
/// tolerance, and the chorus-over-verse margin. Kept on this machine
/// (`super::state`), never in the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase", default)]
pub struct StaircaseSettings {
    /// An intro's target, LUFS.
    pub intro: f64,
    /// A verse's.
    pub verse: f64,
    /// A pre-chorus's.
    pub pre_chorus: f64,
    /// A chorus's.
    pub chorus: f64,
    /// A bridge's.
    pub bridge: f64,
    /// An outro's.
    pub outro: f64,
    /// Any other section's.
    pub other: f64,
    /// How far from its target a section may sit and still be on its step, LU.
    pub tolerance: f64,
    /// How much a chorus must lift over the verse before it, LU (Finalcheck
    /// FR-022's default: 1.0).
    pub margin: f64,
}

impl Default for StaircaseSettings {
    /// ⚠ Working values for a master headed to streaming at about −14 LUFS: a
    /// verse a step under it, a chorus a step over. Every one is editable.
    fn default() -> Self {
        Self {
            intro: -17.0,
            verse: -15.0,
            pre_chorus: -14.5,
            chorus: -13.0,
            bridge: -15.0,
            outro: -17.0,
            other: -15.0,
            tolerance: 2.0,
            margin: 1.0,
        }
    }
}

impl StaircaseSettings {
    /// A kind's target, LUFS.
    #[must_use]
    pub fn target(&self, kind: SectionKind) -> f64 {
        match kind {
            SectionKind::Intro => self.intro,
            SectionKind::Verse => self.verse,
            SectionKind::PreChorus => self.pre_chorus,
            SectionKind::Chorus => self.chorus,
            SectionKind::Bridge => self.bridge,
            SectionKind::Outro => self.outro,
            SectionKind::Other => self.other,
        }
    }

    /// Every field held to a range a meter reads; a value that is not a number
    /// is its default.
    #[must_use]
    pub fn clamped(self) -> Self {
        let d = Self::default();
        let held = |value: f64, lo: f64, hi: f64, fallback: f64| {
            if value.is_finite() {
                value.clamp(lo, hi)
            } else {
                fallback
            }
        };
        let lufs = |value: f64, fallback: f64| held(value, -60.0, 0.0, fallback);
        Self {
            intro: lufs(self.intro, d.intro),
            verse: lufs(self.verse, d.verse),
            pre_chorus: lufs(self.pre_chorus, d.pre_chorus),
            chorus: lufs(self.chorus, d.chorus),
            bridge: lufs(self.bridge, d.bridge),
            outro: lufs(self.outro, d.outro),
            other: lufs(self.other, d.other),
            tolerance: held(self.tolerance, 0.1, 12.0, d.tolerance),
            margin: held(self.margin, 0.0, 6.0, d.margin),
        }
    }
}

/// A section of the song, in frames at [`RATE`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// Its marker's name (empty before the first marker).
    pub name: String,
    /// What part of the song it is.
    pub kind: SectionKind,
    /// Its first frame.
    pub start: u64,
    /// The frame after its last.
    pub end: u64,
}

/// ⛔ **The song's sections, from its markers** — see the module's note.
/// `length` is the song's length in frames at `rate`. A song with no markers
/// is one section.
#[must_use]
pub fn sections(project: &Project, rate: u32, length: u64) -> Vec<Section> {
    let at = |tick: u64| crate::clipwindow::frames_between(project, 0, tick, rate);
    let mut marks: Vec<(u64, &str)> = project
        .markers()
        .iter()
        .map(|marker| (at(marker.tick), marker.name.as_str()))
        .filter(|&(frame, _)| frame < length)
        .collect();
    marks.sort_by_key(|&(frame, _)| frame);
    marks.dedup_by_key(|&mut (frame, _)| frame);
    let mut out = Vec::new();
    let first = marks.first().map_or(length, |&(frame, _)| frame);
    if first > 0 {
        out.push(Section {
            name: String::new(),
            kind: SectionKind::Other,
            start: 0,
            end: first,
        });
    }
    for (index, &(start, name)) in marks.iter().enumerate() {
        let end = marks.get(index + 1).map_or(length, |&(next, _)| next);
        out.push(Section {
            name: name.to_owned(),
            kind: kind_of(name),
            start,
            end,
        });
    }
    out
}

/// Where a section stands against its step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum StairStep {
    /// Within the tolerance of its target.
    On,
    /// Louder than its target allows.
    Over,
    /// Quieter.
    Under,
    /// Too short or too quiet to measure (under 400 ms, or under the gate).
    Unmeasured,
}

/// ⛔ **A chorus against the verse before it** (Finalcheck FR-022).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Lift {
    /// The verse it was compared with, by its marker's name; `null` when there
    /// is no measured verse before it, so nothing to compare.
    pub verse: Option<String>,
    /// How much louder the chorus is, LU.
    pub lift_lu: Option<f64>,
    /// The margin it had to clear, LU.
    pub wanted_lu: f64,
    /// ⛔ It did not lift by the margin.
    pub flagged: bool,
}

/// ⛔ **One section, measured.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SectionResult {
    /// Its marker's name (empty before the first marker).
    pub name: String,
    /// What part of the song it is.
    pub kind: SectionKind,
    /// Where it starts and ends, seconds.
    pub start_seconds: f64,
    /// See `start_seconds`.
    pub end_seconds: f64,
    /// Its target, LUFS, and the tolerance, LU.
    pub target_lufs: f64,
    /// See `target_lufs`.
    pub tolerance_lu: f64,
    /// ⛔ Its own gated integrated loudness, LUFS; `null` when unmeasured.
    pub measured_lufs: Option<f64>,
    /// Measured less target, LU.
    pub delta_lu: Option<f64>,
    /// Where it stands.
    pub step: StairStep,
    /// A chorus's lift over its verse; `null` for every other kind.
    pub lift: Option<Lift>,
}

/// ⛔ **The staircase of a song.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct StaircaseView {
    /// The settings it was judged by.
    pub settings: StaircaseSettings,
    /// Each section, in order.
    pub sections: Vec<SectionResult>,
    /// The whole song's integrated loudness, LUFS.
    pub integrated_lufs: Option<f64>,
    /// The whole song's short-term loudness once a second (`null` for a second
    /// under the gate), for the line the stairs are drawn against.
    pub line: Vec<Option<f64>>,
    /// The song's length, seconds.
    pub seconds: f64,
}

/// ⛔⛔ **THE STAIRCASE'S METER** — each section's own meter fed the frames
/// that are its, the whole song's for the integrated figure and the line.
/// Streamed: pushed a block at a time, holding nothing of the song.
pub struct StaircaseMeter {
    sections: Vec<Section>,
    meters: Vec<PrintMeter>,
    whole: PrintMeter,
    rate: u32,
    at: u64,
    line: Vec<Option<f64>>,
}

impl StaircaseMeter {
    /// A meter over `sections` (in frames at `rate`).
    #[must_use]
    pub fn new(sections: Vec<Section>, rate: u32) -> Self {
        let hz = super::hz(rate);
        Self {
            meters: sections.iter().map(|_| PrintMeter::new(hz)).collect(),
            sections,
            whole: PrintMeter::new(hz),
            rate,
            at: 0,
            line: Vec::new(),
        }
    }

    /// The next stretch of the song, any length.
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        let len = left.len().min(right.len());
        let mut done = 0;
        while done < len {
            // ⚠ Cut at the next section's edge and the next whole second, so
            // each meter gets exactly its frames and the line its seconds.
            let second = u64::from(self.rate);
            let next_second = (self.at / second + 1) * second;
            let next_edge = self
                .sections
                .iter()
                .map(|section| section.end)
                .find(|&end| end > self.at)
                .unwrap_or(u64::MAX);
            let room = next_second.min(next_edge).saturating_sub(self.at);
            let take = usize::try_from(room)
                .unwrap_or(usize::MAX)
                .min(len - done)
                .max(1);
            let (l, r) = (&left[done..done + take], &right[done..done + take]);
            if let Some(index) = self
                .sections
                .iter()
                .position(|section| section.start <= self.at && self.at < section.end)
            {
                self.meters[index].push(l, r);
            }
            self.whole.push(l, r);
            self.at += take as u64;
            done += take;
            if self.at.is_multiple_of(second) {
                self.line.push(reading(self.whole.short_term()));
            }
        }
    }

    /// The staircase, judged by `settings`.
    #[must_use]
    pub fn finish(self, settings: &StaircaseSettings) -> StaircaseView {
        let settings = settings.clone().clamped();
        let rate = f64::from(self.rate);
        #[allow(clippy::cast_precision_loss)]
        let seconds = |frame: u64| frame as f64 / rate;
        let measured: Vec<Option<f64>> = self
            .meters
            .into_iter()
            .map(|meter| reading(meter.finish().integrated))
            .collect();
        let mut out: Vec<SectionResult> = Vec::with_capacity(self.sections.len());
        for (index, section) in self.sections.iter().enumerate() {
            let target = settings.target(section.kind);
            let level = measured[index];
            let delta = level.map(|level| level - target);
            let step = match delta {
                None => StairStep::Unmeasured,
                Some(delta) if delta > settings.tolerance => StairStep::Over,
                Some(delta) if delta < -settings.tolerance => StairStep::Under,
                Some(_) => StairStep::On,
            };
            let lift = (section.kind == SectionKind::Chorus).then(|| {
                // ⛔ The NEAREST measured verse before it.
                let verse = (0..index).rev().find(|&before| {
                    self.sections[before].kind == SectionKind::Verse && measured[before].is_some()
                });
                let lift_lu = verse.and_then(|before| Some(level? - measured[before]?));
                Lift {
                    verse: verse.map(|before| self.sections[before].name.clone()),
                    lift_lu,
                    wanted_lu: settings.margin,
                    flagged: lift_lu.is_some_and(|lift| lift < settings.margin),
                }
            });
            out.push(SectionResult {
                name: section.name.clone(),
                kind: section.kind,
                start_seconds: seconds(section.start),
                end_seconds: seconds(section.end),
                target_lufs: target,
                tolerance_lu: settings.tolerance,
                measured_lufs: level,
                delta_lu: delta,
                step,
                lift,
            });
        }
        StaircaseView {
            sections: out,
            integrated_lufs: reading(self.whole.finish().integrated),
            line: self.line,
            seconds: seconds(self.at),
            settings,
        }
    }
}

/// ⛔⛔ **THE STAIRCASE OF THE SESSION'S MIX** — rendered as an export renders it
/// (its plugins, its master chain), streamed into [`StaircaseMeter`].
///
/// # Errors
/// [`BounceError`] — an empty arrangement, the graph's, the renderer's.
pub fn measure(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    plugins: &mut dyn Plugins,
    settings: &StaircaseSettings,
    report: crate::exporting::Permille<'_>,
) -> Result<StaircaseView, BounceError> {
    let length = crate::bounce::preflight_streaming(project, RATE, 0)? as u64;
    let mut meter = StaircaseMeter::new(sections(project, RATE, length), RATE);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    crate::bounce::render_streaming(
        project,
        mixer,
        projection,
        RATE,
        None,
        Reading::Audible,
        0,
        plugins,
        report,
        &mut |block| {
            super::split(block, &mut left, &mut right);
            meter.push(&left, &right);
            Ok(())
        },
    )?;
    Ok(meter.finish(settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `seconds` of a 1 kHz sine of `amplitude`, its phase carried on.
    fn sine(amplitude: f64, seconds: f64, phase: &mut f64) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (seconds * f64::from(RATE)).round() as usize;
        (0..n)
            .map(|_| {
                *phase += std::f64::consts::TAU * 1_000.0 / f64::from(RATE);
                #[allow(clippy::cast_possible_truncation)]
                let x = (amplitude * phase.sin()) as f32;
                x
            })
            .collect()
    }

    /// The amplitude of a 1 kHz stereo sine that reads `lufs` (measured once:
    /// the studio's meter is the reference here, BS.1770-5 to its own tests).
    fn amplitude_for(lufs: f64) -> f64 {
        let mut phase = 0.0;
        let probe = sine(0.1, 5.0, &mut phase);
        let measured =
            f64::from(wavelyne_studio::loudness::measure(&probe, &probe, 48_000.0).integrated);
        0.1 * 10f64.powf((lufs - measured) / 20.0)
    }

    /// A song of `(name, lufs, seconds)` sections, metered.
    fn song(parts: &[(&str, f64, f64)], settings: &StaircaseSettings) -> StaircaseView {
        let mut phase = 0.0;
        let mut sections = Vec::new();
        let mut samples = Vec::new();
        for &(name, lufs, seconds) in parts {
            let start = samples.len() as u64;
            samples.extend(sine(amplitude_for(lufs), seconds, &mut phase));
            sections.push(Section {
                name: name.to_owned(),
                kind: kind_of(name),
                start,
                end: samples.len() as u64,
            });
        }
        let mut meter = StaircaseMeter::new(sections, RATE);
        for piece in samples.chunks(4_801) {
            meter.push(piece, piece);
        }
        meter.finish(settings)
    }

    #[test]
    fn a_marker_names_its_kind() {
        assert_eq!(kind_of("Verse 2"), SectionKind::Verse);
        assert_eq!(kind_of("CHORUS"), SectionKind::Chorus);
        assert_eq!(kind_of("Pre-Chorus"), SectionKind::PreChorus);
        assert_eq!(kind_of("The drop"), SectionKind::Chorus);
        assert_eq!(kind_of("Intro"), SectionKind::Intro);
        assert_eq!(kind_of("Breakdown"), SectionKind::Bridge);
        assert_eq!(kind_of("Outro"), SectionKind::Outro);
        assert_eq!(kind_of("Strophe"), SectionKind::Other);
    }

    /// ⛔⛔ **TASK-419's own: a planted over-loud chorus is caught.**
    #[test]
    fn a_planted_over_loud_chorus_is_caught() {
        let settings = StaircaseSettings::default();
        let view = song(
            &[
                ("Intro", -17.0, 6.0),
                ("Verse", -15.0, 8.0),
                // ⚠ Planted: 6 LU over the chorus target of −13.
                ("Chorus", -7.0, 8.0),
                ("Outro", -17.0, 6.0),
            ],
            &settings,
        );
        let steps: Vec<StairStep> = view.sections.iter().map(|section| section.step).collect();
        assert_eq!(
            steps,
            [StairStep::On, StairStep::On, StairStep::Over, StairStep::On]
        );
        let chorus = &view.sections[2];
        let delta = chorus.delta_lu.expect("measured");
        assert!((delta - 6.0).abs() < 0.2, "the chorus is {delta} LU over");
        for section in &view.sections {
            let measured = section.measured_lufs.expect("every section is measured");
            let planted = [-17.0, -15.0, -7.0, -17.0]
                .iter()
                .any(|&lufs: &f64| (measured - lufs).abs() < 0.2);
            assert!(planted, "{} read {measured}", section.name);
        }
        assert_eq!(view.line.len(), 28, "a point a second");
        assert!((view.seconds - 28.0).abs() < 1e-9);
    }

    /// ⛔ Finalcheck TASK-057's case: a verse at −20 and a chorus at −18.5 lift
    /// 1.5 LU — clear of a 1.0 margin, flagged under a 2.0 one; a chorus with no
    /// verse before it has nothing to compare.
    #[test]
    fn a_chorus_that_does_not_lift_over_its_verse_is_flagged() {
        let parts = [
            ("Chorus", -19.0, 5.0),
            ("Verse", -20.0, 6.0),
            ("Chorus", -18.5, 6.0),
        ];
        let clear = song(&parts, &StaircaseSettings::default());
        let lift = clear.sections[2].lift.clone().expect("a chorus has a lift");
        assert_eq!(lift.verse.as_deref(), Some("Verse"));
        let lu = lift.lift_lu.expect("compared");
        assert!((lu - 1.5).abs() < 0.2, "lifted {lu}");
        assert!(!lift.flagged, "1.5 LU clears a 1.0 margin");
        let first = clear.sections[0].lift.clone().expect("a chorus has a lift");
        assert_eq!(
            (first.verse, first.lift_lu, first.flagged),
            (None, None, false)
        );

        let strict = StaircaseSettings {
            margin: 2.0,
            ..StaircaseSettings::default()
        };
        let flagged = song(&parts, &strict);
        assert!(flagged.sections[2]
            .lift
            .as_ref()
            .is_some_and(|lift| lift.flagged));
        assert!(clear.sections[1].lift.is_none(), "only a chorus has a lift");
    }

    #[test]
    fn a_section_too_short_to_measure_says_so() {
        let view = song(
            &[("Verse", -15.0, 0.3), ("Chorus", -13.0, 4.0)],
            &StaircaseSettings::default(),
        );
        assert_eq!(view.sections[0].step, StairStep::Unmeasured);
        assert_eq!(view.sections[0].measured_lufs, None);
        let lift = view.sections[1].lift.clone().expect("a chorus has a lift");
        assert_eq!(
            lift.verse, None,
            "an unmeasured verse is nothing to compare"
        );
    }

    #[test]
    fn the_settings_hold_their_ranges() {
        let wild = StaircaseSettings {
            chorus: f64::NAN,
            tolerance: 99.0,
            margin: -3.0,
            verse: 12.0,
            ..StaircaseSettings::default()
        }
        .clamped();
        assert_eq!(wild.chorus, StaircaseSettings::default().chorus);
        assert_eq!(wild.tolerance, 12.0);
        assert_eq!(wild.margin, 0.0);
        assert_eq!(wild.verse, 0.0);
    }

    #[test]
    fn the_markers_cut_the_song_into_sections() {
        use wavelyne_project::{ops, AuthorId};
        let mut project = Project::new(AuthorId::nil(), "Stairs", 0);
        let ppq = u64::from(project.ppq());
        let marker = |tick, name: &str| wavelyne_project::project::Marker {
            tick,
            name: name.to_owned(),
            color: 0,
            action: wavelyne_project::project::MarkerAction::None,
        };
        project
            .commit(
                ops::set_markers(vec![marker(8 * ppq, "Verse 1"), marker(24 * ppq, "Chorus")]),
                1,
            )
            .expect("valid")
            .expect("changed");
        // 120 BPM: a beat is half a second, 24 000 frames.
        let length = 40 * 24_000;
        let cut = sections(&project, RATE, length);
        let spans: Vec<(SectionKind, u64, u64)> = cut
            .iter()
            .map(|section| (section.kind, section.start, section.end))
            .collect();
        assert_eq!(
            spans,
            [
                (SectionKind::Other, 0, 8 * 24_000),
                (SectionKind::Verse, 8 * 24_000, 24 * 24_000),
                (SectionKind::Chorus, 24 * 24_000, length),
            ]
        );
        let none = sections(&Project::new(AuthorId::nil(), "Plain", 0), RATE, 1_000);
        assert_eq!(none.len(), 1, "no markers: the song is one section");
        assert_eq!((none[0].start, none[0].end), (0, 1_000));
    }
}
