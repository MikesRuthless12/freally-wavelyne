//! A making step's work, checked (PRD FR-127, FR-133, FR-134): each target run on what the
//! learner made — their notebook page, their working song, or the lesson loop's mix and its
//! print — and said in craft terms: what was found, and what the target asks. ⛔ Describes,
//! never judges; a target the learner marked *intended* passes (the plugin's to apply).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::make::{word, Band, Fx, Move, PanAt, Strip, Target, TitleAt};
use crate::grade::{self, Outcome};
use crate::lyrics::craft::{self, Line, Person, Rhyme};
use crate::model::bar_ticks;
use crate::song::craft::{self as song_craft, Measure, Read};
use crate::song::{SectionKind, SongDoc};

/// One strip of the lesson loop's mix, as set.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StripState {
    pub level: f32,
    pub pan: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    pub comp: bool,
    pub room: f32,
    pub echo: f32,
    pub muted: bool,
}

/// The loop's print, measured.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measured {
    pub peak_db: f64,
    pub lufs: Option<f64>,
    pub true_peak_db: f64,
    /// Each strip's print alone, its loudness.
    pub stems: Vec<(Strip, Option<f64>)>,
}

/// The lesson loop's mix.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixWork {
    pub strips: Vec<(Strip, StripState)>,
    pub measured: Option<Measured>,
}

/// What a making step checks.
#[derive(Clone, Debug, Default)]
pub struct Work<'a> {
    pub notebook: &'a str,
    /// Seconds the step was open, and its timer.
    pub open_seconds: u32,
    pub minutes: Option<u8>,
    pub song: Option<&'a SongDoc>,
    pub mix: Option<&'a MixWork>,
    /// The last take rapped over the song (PRD FR-161): its syllables' onsets, ticks — all
    /// that is kept of it, and only until it is checked.
    pub rapped: Option<&'a [u32]>,
}

/// One target's finding: whether it passes, and what to say — a catalog key under
/// `lessons.found.` and its values, `words` naming those that are themselves catalog words
/// (`lessons.word.*`: a section, a strip, a rhyme type …), said in the learner's language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub target: String,
    pub pass: bool,
    pub key: String,
    pub args: BTreeMap<String, String>,
    pub words: Vec<String>,
}

fn args(pairs: &[(&str, String)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

fn kind_name(kind: SectionKind) -> String {
    match kind {
        SectionKind::Intro => "intro",
        SectionKind::Verse => "verse",
        SectionKind::PreChorus => "pre-chorus",
        SectionKind::Hook => "hook",
        SectionKind::Bridge => "bridge",
        SectionKind::Outro => "outro",
    }
    .into()
}

/// The values of a finding that are catalog words: its section kinds, strip, band, effect,
/// rhyme type, form and place — and a point of view's and a peak's findings (a person, a
/// section). A grade finding is said as the grade panel says it.
fn words_of(key: &str, a: &[(&str, String)]) -> Vec<String> {
    const WORDS: [&str; 9] = [
        "kind", "a", "b", "strip", "band", "fx", "type", "form", "place",
    ];
    let named = matches!(key, "pov" | "peak");
    a.iter()
        .filter(|(k, v)| {
            key != "grade"
                && !v.is_empty()
                && (WORDS.contains(k) || (named && matches!(*k, "found" | "need")))
        })
        .map(|(k, _)| (*k).to_string())
        .collect()
}

fn plain(text: &str) -> String {
    craft::words_of(text).join(" ").to_lowercase()
}

/// Check every target of a step on `work`, in order.
pub fn check(targets: &[Target], texts: &[String], work: &Work<'_>) -> Vec<Found> {
    let read = work.song.and_then(Read::of);
    targets
        .iter()
        .zip(texts)
        .map(|(t, text)| one(t, text, work, read.as_ref()))
        .collect()
}

#[allow(clippy::too_many_lines)]
fn one(t: &Target, text: &str, work: &Work<'_>, read: Option<&Read<'_>>) -> Found {
    let found = |pass: bool, key: &str, a: &[(&str, String)]| Found {
        target: text.to_string(),
        pass,
        key: key.to_string(),
        args: args(a),
        words: words_of(key, a),
    };
    let no_song = || found(false, "noSong", &[]);
    let no_section = |k: SectionKind| found(false, "noSection", &[("kind", kind_name(k))]);
    match t {
        Target::Words(n) => {
            let have = work.notebook.split_whitespace().count();
            found(
                have >= usize::from(*n),
                "words",
                &[("found", have.to_string()), ("need", n.to_string())],
            )
        }
        Target::Items(n) => {
            let have = work
                .notebook
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count();
            found(
                have >= usize::from(*n),
                "items",
                &[("found", have.to_string()), ("need", n.to_string())],
            )
        }
        Target::Timer => {
            let need = u32::from(work.minutes.unwrap_or(0)) * 60;
            found(
                work.open_seconds >= need,
                "timer",
                &[
                    ("found", (work.open_seconds / 60).to_string()),
                    ("need", (need / 60).to_string()),
                ],
            )
        }
        Target::Song => {
            let n = work.song.map_or(0, |d| d.song.sections.len());
            found(n > 0, "song", &[("found", n.to_string())])
        }
        Target::Sections(n) => {
            let have = work.song.map_or(0, |d| d.song.sections.len());
            found(
                have >= usize::from(*n),
                "sections",
                &[("found", have.to_string()), ("need", n.to_string())],
            )
        }
        Target::Has(k) => {
            let has = work
                .song
                .is_some_and(|d| d.song.sections.iter().any(|s| s.kind == *k));
            found(has, "has", &[("kind", kind_name(*k))])
        }
        Target::Form(f) => {
            let Some(doc) = work.song else {
                return no_song();
            };
            found(song_craft::is_form(doc, *f), "form", &[("form", word(f))])
        }
        Target::Bars(k, n) => {
            let Some(doc) = work.song else {
                return no_song();
            };
            let of: Vec<u16> = doc
                .song
                .sections
                .iter()
                .filter(|s| s.kind == *k)
                .map(|s| s.bars)
                .collect();
            if of.is_empty() {
                return no_section(*k);
            }
            let off = of.iter().find(|b| **b != *n).copied();
            found(
                off.is_none(),
                "bars",
                &[
                    ("kind", kind_name(*k)),
                    ("need", n.to_string()),
                    ("found", off.unwrap_or(*n).to_string()),
                ],
            )
        }
        Target::Fours => {
            let Some(doc) = work.song else {
                return no_song();
            };
            let off = doc.song.sections.iter().position(|s| s.bars % 4 != 0);
            found(
                off.is_none(),
                "fours",
                &[(
                    "section",
                    off.map_or(String::new(), |i| (i + 1).to_string()),
                )],
            )
        }
        Target::Intro(n) => {
            let Some(doc) = work.song else {
                return no_song();
            };
            let longest = doc
                .song
                .sections
                .iter()
                .filter(|s| s.kind == SectionKind::Intro)
                .map(|s| s.bars)
                .max()
                .unwrap_or(0);
            found(
                longest <= *n,
                "intro",
                &[("found", longest.to_string()), ("need", n.to_string())],
            )
        }
        Target::Melody(k) => {
            let Some(r) = read else { return no_song() };
            let Some(m) = r.first(*k) else {
                return no_section(*k);
            };
            let n = song_craft::melody_in(&r.stage, m).len();
            found(
                n > 0,
                "melody",
                &[("kind", kind_name(*k)), ("found", n.to_string())],
            )
        }
        Target::EndsHome(k) => {
            let Some(r) = read else { return no_song() };
            let Some(m) = r.first(*k) else {
                return no_section(*k);
            };
            found(
                song_craft::ends_home(&r.stage, m),
                "endsHome",
                &[("kind", kind_name(*k))],
            )
        }
        Target::Phrases(k, n) => {
            let Some(r) = read else { return no_song() };
            let Some(m) = r.first(*k) else {
                return no_section(*k);
            };
            let beat = crate::model::beat_ticks(r.stage.time_sig);
            let have = song_craft::phrases(&song_craft::melody_in(&r.stage, m), beat);
            found(
                have == usize::from(*n),
                "phrases",
                &[
                    ("kind", kind_name(*k)),
                    ("found", have.to_string()),
                    ("need", n.to_string()),
                ],
            )
        }
        Target::ChordTones(p) => {
            let Some(r) = read else { return no_song() };
            let share = song_craft::chord_tone_share(&r.stage);
            found(
                share.is_some_and(|s| s >= *p),
                "chordTones",
                &[
                    ("found", share.map_or("—".into(), |s| s.to_string())),
                    ("need", p.to_string()),
                ],
            )
        }
        Target::Peak(k) => {
            let Some(r) = read else { return no_song() };
            let at = song_craft::peak(&r.stage, &r.measures);
            found(
                at == Some(*k),
                "peak",
                &[
                    ("kind", kind_name(*k)),
                    ("found", at.map_or(String::new(), kind_name)),
                ],
            )
        }
        Target::Range(lo, hi) => {
            let Some(r) = read else { return no_song() };
            let have = song_craft::range(&r.stage);
            found(
                have.is_some_and(|h| (*lo..=*hi).contains(&h)),
                "range",
                &[
                    ("found", have.map_or("—".into(), |h| h.to_string())),
                    ("low", lo.to_string()),
                    ("high", hi.to_string()),
                ],
            )
        }
        Target::Parts(k, n) => {
            let Some(r) = read else { return no_song() };
            let of: Vec<&Measure> = r.measures.iter().filter(|m| m.kind == *k).collect();
            if of.is_empty() {
                return no_section(*k);
            }
            let most = of.iter().map(|m| m.parts.len()).max().unwrap_or(0);
            found(
                most <= usize::from(*n),
                "parts",
                &[
                    ("kind", kind_name(*k)),
                    ("found", most.to_string()),
                    ("need", n.to_string()),
                ],
            )
        }
        Target::MoreParts(a, b) | Target::Energy(a, b) => {
            let Some(r) = read else { return no_song() };
            let (Some(ma), Some(mb)) = (r.first(*a), r.first(*b)) else {
                return no_section(if r.first(*a).is_none() { *a } else { *b });
            };
            let energy = matches!(t, Target::Energy(..));
            let (x, y) = if energy {
                (usize::from(ma.energy), usize::from(mb.energy))
            } else {
                (ma.parts.len(), mb.parts.len())
            };
            found(
                x > y,
                if energy { "energy" } else { "moreParts" },
                &[
                    ("a", kind_name(*a)),
                    ("b", kind_name(*b)),
                    ("foundA", x.to_string()),
                    ("foundB", y.to_string()),
                ],
            )
        }
        Target::DropOut => {
            let Some(r) = read else { return no_song() };
            found(song_craft::drop_out(&r.measures), "dropOut", &[])
        }
        Target::Lines(k, n) => {
            let Some(r) = read else { return no_song() };
            let Some(m) = r.first(*k) else {
                return no_section(*k);
            };
            let have = r.lines(m).len();
            found(
                have == usize::from(*n),
                "lines",
                &[
                    ("kind", kind_name(*k)),
                    ("found", have.to_string()),
                    ("need", n.to_string()),
                ],
            )
        }
        Target::Fits => {
            let Some(r) = read else { return no_song() };
            let has_words = r.doc.words.as_deref().is_some_and(|w| !w.trim().is_empty());
            found(
                has_words && r.fits,
                if has_words { "fits" } else { "noWords" },
                &[],
            )
        }
        Target::Title(at) => {
            let Some(r) = read else { return no_song() };
            let title = plain(r.doc.title.as_deref().unwrap_or_default());
            if title.is_empty() {
                return found(false, "noTitle", &[]);
            }
            let Some(m) = r.first(SectionKind::Hook) else {
                return no_section(SectionKind::Hook);
            };
            let lines: Vec<String> = r.lines(m).iter().map(|l| plain(&l.text)).collect();
            let pass = match at {
                TitleAt::Hook => lines.iter().any(|l| l.contains(&title)),
                TitleAt::First => lines.first().is_some_and(|l| l.contains(&title)),
                TitleAt::Last => lines.last().is_some_and(|l| l.contains(&title)),
            };
            found(
                pass,
                "title",
                &[("place", format!("place-{}", word(at))), ("title", title)],
            )
        }
        Target::Stress(p) => {
            let Some(r) = read else { return no_song() };
            let prosody = r.prosody();
            let share = prosody.percent();
            let weak = prosody
                .weak
                .iter()
                .take(3)
                .map(|(w, bar)| format!("{w} ({})", bar + 1))
                .collect::<Vec<_>>()
                .join(", ");
            found(
                share >= *p,
                "stress",
                &[
                    ("found", share.to_string()),
                    ("need", p.to_string()),
                    ("weak", weak),
                ],
            )
        }
        Target::Scheme(k, letters) => {
            let Some(r) = read else { return no_song() };
            let Some(m) = r.first(*k) else {
                return no_section(*k);
            };
            let have = craft::scheme(&r.lines(m));
            found(
                have == *letters,
                "scheme",
                &[
                    ("kind", kind_name(*k)),
                    ("found", have),
                    ("need", letters.clone()),
                ],
            )
        }
        Target::Rhyme(want) => {
            let Some(r) = read else { return no_song() };
            let mut pair = None;
            'sections: for lines in r.all_lines() {
                let ends: Vec<String> = lines.iter().filter_map(Line::last_word).collect();
                for i in 0..ends.len() {
                    for j in i + 1..ends.len() {
                        if craft::rhyme(&ends[i], &ends[j]) == Some(*want) {
                            pair = Some(format!("{} / {}", ends[i], ends[j]));
                            break 'sections;
                        }
                    }
                }
            }
            found(
                pair.is_some(),
                "rhyme",
                &[("type", word(want)), ("found", pair.unwrap_or_default())],
            )
        }
        Target::Cliches(n) => {
            let Some(r) = read else { return no_song() };
            let stock: Vec<String> = r
                .all_lines()
                .iter()
                .flat_map(|l| craft::cliches(l))
                .map(|s| s.phrase)
                .collect();
            found(
                stock.len() <= usize::from(*n),
                "cliches",
                &[
                    ("found", stock.len().to_string()),
                    ("need", n.to_string()),
                    (
                        "which",
                        stock.into_iter().take(3).collect::<Vec<_>>().join(", "),
                    ),
                ],
            )
        }
        Target::Pov(k, want) => {
            let Some(r) = read else { return no_song() };
            let Some(m) = r.first(*k) else {
                return no_section(*k);
            };
            let have = craft::person(&r.lines(m));
            let name = |p: Option<Person>| p.map_or("none".to_string(), |p| word(&p));
            found(
                have == Some(*want),
                "pov",
                &[
                    ("kind", kind_name(*k)),
                    ("found", name(have)),
                    ("need", word(want)),
                ],
            )
        }
        Target::Syllables(lo, hi) => {
            let Some(r) = read else { return no_song() };
            let bar = bar_ticks(r.stage.time_sig);
            let mut counts: BTreeMap<u32, u16> = BTreeMap::new();
            for p in &r.placed {
                *counts.entry(p.tick / bar).or_default() += 1;
            }
            let off = counts
                .iter()
                .find(|(_, n)| !(u16::from(*lo)..=u16::from(*hi)).contains(*n));
            let (low, high) = (("low", lo.to_string()), ("high", hi.to_string()));
            match off {
                // The first bar outside the range, and what it has.
                Some((b, n)) => found(
                    false,
                    "syllablesOff",
                    &[
                        low,
                        high,
                        ("bar", (b + 1).to_string()),
                        ("found", n.to_string()),
                    ],
                ),
                None => found(!counts.is_empty(), "syllables", &[low, high]),
            }
        }
        Target::OnFour(n) => {
            let Some(r) = read else { return no_song() };
            let mut count = 0usize;
            for m in &r.measures {
                let flow = r.flow(m);
                let lines = r.lines(m);
                let ends: Vec<(u16, String)> = lines
                    .iter()
                    .filter_map(|l| l.last_word().map(|w| (l.last_bar, w)))
                    .collect();
                for (bar, word) in &ends {
                    let rhymes = ends.iter().any(|(b, w)| {
                        b != bar && craft::rhyme(word, w).is_some_and(|r| r != Rhyme::Consonance)
                    });
                    let on_four = flow.iter().any(|f| f.bar == *bar && f.ends_on_four);
                    if rhymes && on_four {
                        count += 1;
                    }
                }
            }
            found(
                count >= usize::from(*n),
                "onFour",
                &[("found", count.to_string()), ("need", n.to_string())],
            )
        }
        Target::Multis(n) => {
            let Some(r) = read else { return no_song() };
            let have: usize = r.all_lines().iter().map(|l| craft::multis(l)).sum();
            found(
                have >= usize::from(*n),
                "multis",
                &[("found", have.to_string()), ("need", n.to_string())],
            )
        }
        Target::Pocket(ms) => {
            let Some(r) = read else { return no_song() };
            let onsets: Vec<u32> = r.placed.iter().map(|p| p.tick).collect();
            if onsets.is_empty() {
                return found(false, "noWords", &[]);
            }
            // A take rapped over it: the pocket it was rapped in (FR-161); else the placed
            // syllables' own.
            let (mean, abs) = match work.rapped {
                Some(heard) => {
                    let rapped = craft::pocket_against(&onsets, heard, r.stage.bpm);
                    // Nothing heard has no pocket: said as such, never as 0 ms off.
                    if rapped.matched == 0 {
                        return found(false, "rapNotHeard", &[]);
                    }
                    (rapped.lean, rapped.off)
                }
                None => craft::pocket(&onsets, r.stage.bpm),
            };
            found(
                abs <= f32::from(*ms),
                "pocket",
                &[
                    ("found", format!("{abs:.0}")),
                    ("need", ms.to_string()),
                    ("lean", format!("{mean:+.0}")),
                ],
            )
        }
        Target::Grade(id) => {
            let Some(r) = read else { return no_song() };
            // ⚠ No style tempo: Handscore read it from its style roster, which did not
            // come into Wavelyne (TASK-315), so a lesson's tempo check is not graded.
            let g = grade::grade(r.doc, None);
            let check = g
                .as_ref()
                .and_then(|g| g.checks.iter().find(|c| c.id == *id));
            let word = |v: serde_json::Value| v.as_str().map(str::to_owned).unwrap_or_default();
            let name = serde_json::to_value(id).map(word).unwrap_or_default();
            // The check's own reasons (what it measured, or what it lacked) are the feedback,
            // said as the grade panel says them (FR-133).
            let mut said: Vec<(&str, String)> = vec![("check", name)];
            if let Some(c) = check {
                if let Some(m) = c.missing {
                    said.push((
                        "missing",
                        serde_json::to_value(m).map(word).unwrap_or_default(),
                    ));
                }
                said.extend(c.found.iter().map(|(k, v)| (k.as_str(), v.to_string())));
            }
            found(
                check.is_some_and(|c| c.outcome == Outcome::Pass),
                "grade",
                &said,
            )
        }
        Target::PeakDb(_)
        | Target::Lead(..)
        | Target::Pan(..)
        | Target::Eq(..)
        | Target::Comp(_)
        | Target::Send(..)
        | Target::Muted(_)
        | Target::Lufs(..)
        | Target::TruePeak(_) => mix_one(t, work.mix, found),
    }
}

fn mix_one(
    t: &Target,
    mix: Option<&MixWork>,
    found: impl Fn(bool, &str, &[(&str, String)]) -> Found,
) -> Found {
    let Some(mix) = mix else {
        return found(false, "noMix", &[]);
    };
    let strip = |s: Strip| mix.strips.iter().find(|(x, _)| *x == s).map(|(_, st)| *st);
    let one_db = |v: f64| format!("{v:.1}");
    match t {
        Target::PeakDb(n) => {
            let Some(m) = &mix.measured else {
                return found(false, "noPrint", &[]);
            };
            found(
                m.peak_db <= f64::from(*n),
                "peakDb",
                &[("found", one_db(m.peak_db)), ("need", n.to_string())],
            )
        }
        Target::TruePeak(n) => {
            let Some(m) = &mix.measured else {
                return found(false, "noPrint", &[]);
            };
            found(
                m.true_peak_db <= f64::from(*n),
                "truePeak",
                &[("found", one_db(m.true_peak_db)), ("need", n.to_string())],
            )
        }
        Target::Lufs(n, tol) => {
            let Some(m) = &mix.measured else {
                return found(false, "noPrint", &[]);
            };
            let pass = m
                .lufs
                .is_some_and(|l| (l - f64::from(*n)).abs() <= f64::from(*tol));
            found(
                pass,
                "lufs",
                &[
                    ("found", m.lufs.map_or("—".into(), one_db)),
                    ("need", n.to_string()),
                    ("tolerance", tol.to_string()),
                ],
            )
        }
        Target::Lead(s, lu) => {
            let Some(m) = &mix.measured else {
                return found(false, "noPrint", &[]);
            };
            let of = |x: Strip| m.stems.iter().find(|(y, _)| *y == x).and_then(|(_, l)| *l);
            let Some(lead) = of(*s) else {
                return found(false, "silent", &[("strip", word(s))]);
            };
            let next = m
                .stems
                .iter()
                .filter(|(x, _)| x != s)
                .filter_map(|(_, l)| *l)
                .fold(f64::NEG_INFINITY, f64::max);
            let by = lead - next;
            found(
                by >= f64::from(*lu),
                "lead",
                &[
                    ("strip", word(s)),
                    ("found", one_db(by)),
                    ("need", lu.to_string()),
                ],
            )
        }
        Target::Pan(s, at) => {
            let Some(st) = strip(*s) else {
                return found(false, "silent", &[("strip", word(s))]);
            };
            let pass = match at {
                PanAt::Centre => st.pan.abs() < 0.05,
                PanAt::Left => st.pan <= -0.05,
                PanAt::Right => st.pan >= 0.05,
                PanAt::Wide => st.pan.abs() >= 0.3,
            };
            found(
                pass,
                "pan",
                &[
                    ("strip", word(s)),
                    ("place", word(at)),
                    ("found", format!("{:.0}", st.pan * 100.0)),
                ],
            )
        }
        Target::Eq(s, band, way) => {
            let Some(st) = strip(*s) else {
                return found(false, "silent", &[("strip", word(s))]);
            };
            let db = match band {
                Band::Low => st.low,
                Band::Mid => st.mid,
                Band::High => st.high,
            };
            let pass = match way {
                Move::Cut => db <= -1.0,
                Move::Boost => db >= 1.0,
            };
            found(
                pass,
                if *way == Move::Cut {
                    "eqCut"
                } else {
                    "eqBoost"
                },
                &[
                    ("strip", word(s)),
                    ("band", word(band)),
                    ("found", format!("{db:+.1}")),
                ],
            )
        }
        Target::Comp(s) => {
            let on = strip(*s).is_some_and(|st| st.comp);
            found(on, "comp", &[("strip", word(s))])
        }
        Target::Send(s, fx) => {
            let st = strip(*s).unwrap_or_default();
            let amount = match fx {
                Fx::Room => st.room,
                Fx::Echo => st.echo,
            };
            found(
                amount >= 0.05,
                "send",
                &[
                    ("strip", word(s)),
                    ("fx", word(fx)),
                    ("found", format!("{:.0}", amount * 100.0)),
                ],
            )
        }
        Target::Muted(s) => found(
            strip(*s).is_some_and(|st| st.muted),
            "muted",
            &[("strip", word(s))],
        ),
        _ => found(false, "noMix", &[]),
    }
}
