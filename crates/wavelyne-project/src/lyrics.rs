//! ⛔ **The Lyric Lane's model** — TASK-118, FR-025, § F-14.
//!
//! *"Lyrics as a first-class timeline lane, not a floating window. They scroll
//! locked to the transport, syllable by syllable."*
//!
//! ⛔⛔ **§ F-14 SAYS TO REUSE FREALLY TELEPROMPT'S LINE-AND-SYLLABLE MODEL, AND
//! THAT INSTRUCTION COULD NOT BE FOLLOWED.** ▶ The tree was searched at
//! TASK-118 — `docs/`, `src/`, `crates/`, `src-tauri/`, `private/`, `e2e/`,
//! `scripts/` and `web/`. Freally Teleprompt appears in exactly five places and
//! every one of them is prose: `prd.md` § 99, `product-vision.md` § 38,
//! `unique-features-approval.md` § 2.6, `docs-site-plan.md` § 19 and the
//! spelling allowlist in `scripts/check-product-names.mjs`. **There is no
//! vendored code, no schema, no data file and no design note.** So the four
//! lines of § F-14's own *The model* block are the sole source for everything
//! below.
//!
//! ⚠ **That is worth saying out loud rather than leaving to be discovered.** If
//! Teleprompt's real model turns out to carry a field this one lacks — a per-line
//! speaker, a cue marker, a duration instead of an end tick — then aligning the
//! two later is a **wire break for the room protocol** ([`crate::op`] is the
//! collaboration format) *and* a schema change for the `.wavelyne` file. It is an
//! owner question, not an implementation detail.
//!
//! # ⛔ Ticks are the truth
//!
//! Nothing here is stored in seconds. A `.lrc` file's `[mm:ss.xx]` stamps are
//! seconds, and they are converted through [`crate::timeline::tick_at`] **at
//! import** and never again — for the reason `timeline`'s own header gives:
//! storing both is the bug that module exists to make unrepresentable. A lyric
//! sheet imported at 120 BPM and then re-tempoed to 84 stays on its bars.
//!
//! # ⛔ The highlight is COMPUTED, never stored
//!
//! There is no `activeSyllable` field and there must never be one. Build
//! Philosophy § 5: a readout that can lie will. [`line_at`] and [`syllable_at`]
//! are the **one answer** both the lane's drawing and the prompter ask, from the
//! same tick the playhead is drawn from — the same shape [`crate::takes::comp_at`]
//! has for "which take plays here".

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{LyricTrackId, TrackId};
use crate::project::TempoMark;
use crate::timeline::tick_at;

/// The most lines one lyric track may hold.
///
/// ⛔ **A `.wavelyne` is untrusted input and so is a `.lrc` off the internet.** The
/// lane walks this list to decide what to draw, per frame. A sheet of ten
/// million lines is a session that will not scroll. ⚠ Four thousand is about
/// forty songs' worth of words, which is far more than one vocal ever is.
pub const MAX_LINES: usize = 4_096;

/// The most lyric sheets one session may hold.
///
/// ⛔ **The list grows on purpose.** Rewriting a verse that takes already point
/// at forks a new sheet rather than overwriting the old one — § F-14: *"Never
/// lose the lyric a take was cut against"* — so a long session accumulates one
/// sheet per generation of takes. ⚠ A thousand is far beyond any real session
/// and small enough that a hostile file cannot make the lyric list a denial of
/// service on its own.
pub const MAX_LYRIC_TRACKS: usize = 1_024;

/// The most syllables one line may be split into.
///
/// ⚠ A bound rather than a product limit. A line a producer would sing is a
/// dozen syllables; two hundred and fifty-six is room for a rap verse crammed
/// onto one line, and small enough that the whole sheet stays a few hundred
/// kilobytes at the line bound above.
pub const MAX_SYLLABLES_PER_LINE: usize = 256;

/// The longest a line's — or a syllable's — text may be, in bytes.
///
/// ⚠ The same number [`crate::op::MAX_NAME_LEN`] uses, and for the same reason:
/// generous for anything a person types, small enough that the bound above times
/// this one is still nothing.
pub const MAX_LYRIC_TEXT: usize = 512;

/// The largest lyric file that will be taken in, in bytes.
///
/// ⛔ **Checked before the bytes reach a parser**, because a parser that walked
/// a gigabyte of text would be a file dialog that hung the application. ⚠ One
/// mebibyte is roughly a hundred and fifty thousand lines of sung words.
pub const MAX_LYRIC_FILE_BYTES: usize = 1024 * 1024;

/// ⛔ **One syllable, and the tick it is sung on.**
///
/// ⚠ **A tick, not a duration.** A syllable lasts until the next one starts and
/// the last one lasts until its line ends — which is what makes a sheet
/// editable by dragging *one* handle instead of two, and what makes it
/// impossible for two syllables to disagree about the gap between them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricSyllable {
    /// When it is sung, in ticks from the start of the session.
    #[ts(type = "number")]
    pub tick: u64,
    /// The syllable itself — `"ver"`, `"ses"`.
    pub text: String,
}

/// ⛔ **One line of the sheet.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricLine {
    /// Where it starts, in ticks.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// Where it ends. ⚠ Exclusive, for the reason [`crate::clip::Clip::covers`]
    /// is: two lines butted end to end must not both claim one tick.
    #[ts(type = "number")]
    pub end_tick: u64,
    /// The whole line, as a vocalist reads it.
    ///
    /// ⚠ **Kept even when the syllables are filled in.** The prompter draws the
    /// line; the syllables only say which part of it is lit. Rebuilding the line
    /// by joining the syllables would lose the spaces and the punctuation a
    /// singer needs to phrase it.
    pub text: String,
    /// Where each syllable falls, in tick order.
    ///
    /// ⚠ Empty is ordinary: an imported `.txt` has no timings at all, and a line
    /// with no syllables highlights as a whole.
    pub syllables: Vec<LyricSyllable>,
}

impl LyricLine {
    /// Whether this line covers the given tick. ⚠ Half-open, as everywhere.
    #[must_use]
    pub const fn covers(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }
}

/// ⛔ **The words for one vocal.**
///
/// ⚠ **It names a track rather than living on one.** § F-14's model is
/// `LyricTrack { linkedTrackId, lines }`, and the link points that way because a
/// take's snapshot ([`crate::clip::Clip::lyric_snapshot`]) refers to the *sheet*
/// by id: a sheet nested inside a track could not be referred to after the take
/// moved to another lane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricTrack {
    /// Its identity. ⛔ What a take's snapshot refers to — never its words.
    pub id: LyricTrackId,
    /// Which track's vocal these are the words for.
    pub linked_track_id: TrackId,
    /// What the producer calls it — *"Verse A"*, *"Chorus, second pass"*.
    pub name: String,
    /// The sheet, in tick order.
    pub lines: Vec<LyricLine>,
}

/// ⛔ **Which line is being sung at a tick**, as an index into `lines`.
///
/// ⛔ **One answer, and both the lane and the prompter ask it.** Build
/// Philosophy § 5. A second rule written on the front end would be a second
/// answer to *"what word is it now"*, and the two would disagree at exactly the
/// boundaries a vocalist is watching.
///
/// ⚠ `None` in a gap between lines. That is not a failure — it is the bar of
/// silence before the next verse, and a prompter that kept the last line lit
/// through it would be telling the singer to sing.
///
/// ⚠ Binary search rather than a walk: this is asked once per frame over a sheet
/// that may be four thousand lines.
#[must_use]
pub fn line_at(lines: &[LyricLine], tick: u64) -> Option<usize> {
    let at = lines.partition_point(|line| line.start_tick <= tick);
    let index = at.checked_sub(1)?;
    let line = lines.get(index)?;
    line.covers(tick).then_some(index)
}

/// ⛔ **Which syllable of a line is lit at a tick**, as an index into
/// `line.syllables`.
///
/// ⛔ **`<=`, not `<`.** A syllable is lit from the tick it is sung on. Sung
/// with `<` the highlight is one syllable behind at every exact boundary — which
/// is every boundary a `.lrc` file ever produces, because its stamps land on
/// ticks the transport hits.
///
/// ⚠ `None` outside the line, and `None` before the first syllable: a line whose
/// first syllable is stamped later than its own start has a lead-in, and
/// pretending the first word is already lit through it is the prompter lying.
#[must_use]
pub fn syllable_at(line: &LyricLine, tick: u64) -> Option<usize> {
    if !line.covers(tick) {
        return None;
    }
    let at = line
        .syllables
        .partition_point(|syllable| syllable.tick <= tick);
    let index = at.checked_sub(1)?;
    // ⚠ The lookup itself, so a caller cannot be handed an index that is not
    // there — the sheet came out of an untrusted file.
    line.syllables.get(index).map(|_| index)
}

/// Whether a lyric track is one the model will accept.
///
/// ⚠ Public so the seam can refuse an import before an operation is built rather
/// than after — a producer picking a broken `.lrc` should be told at once.
///
/// ⛔ **Order and containment are both checked.** Lines out of order would make
/// [`line_at`]'s binary search answer nonsense, and a syllable outside its own
/// line would be a highlight that could never light.
#[must_use]
pub fn is_valid(lyrics: &LyricTrack) -> bool {
    if lyrics.lines.len() > MAX_LINES {
        return false;
    }
    if lyrics
        .lines
        .windows(2)
        .any(|pair| pair[0].end_tick > pair[1].start_tick)
    {
        return false;
    }
    lyrics.lines.iter().all(|line| {
        line.end_tick > line.start_tick
            && line.text.len() <= MAX_LYRIC_TEXT
            && line.syllables.len() <= MAX_SYLLABLES_PER_LINE
            && line
                .syllables
                .windows(2)
                .all(|pair| pair[0].tick <= pair[1].tick)
            && line.syllables.iter().all(|syllable| {
                syllable.text.len() <= MAX_LYRIC_TEXT
                    && syllable.tick >= line.start_tick
                    && syllable.tick < line.end_tick
            })
    })
}

/// Why a lyric file could not be read.
///
/// ⚠ **A sentence, not a code**, for the reason `wavelyne_app::arrangement`'s
/// `EditError` is one: every one of these is shown to a producer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricReadError {
    /// The file is larger than [`MAX_LYRIC_FILE_BYTES`].
    TooBig,
    /// The bytes are not text.
    NotText,
    /// There were no words in it.
    Empty,
}

impl core::fmt::Display for LyricReadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TooBig => write!(f, "that lyric file is too large to take in"),
            Self::NotText => write!(f, "that file is not text"),
            Self::Empty => write!(f, "there were no words in that file"),
        }
    }
}

/// ⛔ **Reads a lyric file's bytes into lines**, `.lrc` timings and all.
///
/// ⛔⛔ **NOTHING HERE ALLOCATES FROM A LENGTH READ OUT OF THE FILE.** `file/mod.rs`'s
/// header records why: an untrusted `u64` handed to `Vec::with_capacity` is a
/// process *abort* that no handler can catch. Every collection below grows from
/// what was actually parsed, and the whole input is refused above
/// [`MAX_LYRIC_FILE_BYTES`] before a parser sees a byte of it.
///
/// `timed` chooses the parser — `true` for `.lrc`, `false` for `.txt`. The span
/// is only used by the untimed parser; § F-14: *"Untimed text distributes across
/// the section and is then dragged into place."*
///
/// # Errors
/// Says what was wrong with the file, in the producer's words.
pub fn read(
    bytes: &[u8],
    timed: bool,
    from_tick: u64,
    to_tick: u64,
    ppq: u32,
    map: &[TempoMark],
) -> Result<Vec<LyricLine>, LyricReadError> {
    if bytes.len() > MAX_LYRIC_FILE_BYTES {
        return Err(LyricReadError::TooBig);
    }
    // ⛔ Refused rather than lossily decoded. A sheet with a replacement
    // character in the middle of a word is a sheet a vocalist reads wrong, and
    // "that file is not text" is something they can act on.
    let text = core::str::from_utf8(bytes).map_err(|_| LyricReadError::NotText)?;
    let lines = if timed {
        parse_lrc(text, ppq, map)
    } else {
        parse_txt(text, from_tick, to_tick)
    };
    if lines.is_empty() {
        return Err(LyricReadError::Empty);
    }
    Ok(lines)
}

/// ⛔ **Untimed text, spread evenly across a span** — § F-14's `.txt` import.
///
/// ⚠ **Evenly, and that is a deliberate lie the producer then corrects.** There
/// is no way to know where a line falls without hearing it; an even spread puts
/// every line somewhere reachable so they can be dragged into place, which is
/// exactly what § F-14 asks for. The alternative — stacking them all at
/// `from_tick` — is a sheet nobody can grab.
///
/// ⚠ Blank lines separate verses and are dropped rather than becoming empty
/// blocks. A blank block would be a thing to drag that says nothing.
#[must_use]
pub fn parse_txt(text: &str, from_tick: u64, to_tick: u64) -> Vec<LyricLine> {
    let words: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(MAX_LINES)
        .collect();
    if words.is_empty() || to_tick <= from_tick {
        return Vec::new();
    }
    let span = to_tick - from_tick;
    let count = words.len() as u64;
    words
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let at = index as u64;
            // ⚠ Computed from the ends rather than accumulated, so the last line
            // ends exactly on `to_tick` however the division rounded — a sheet
            // whose last word fell a tick past the section is one whose
            // highlight never lights on the final line.
            let start = from_tick + span * at / count;
            let end = from_tick + span * (at + 1) / count;
            LyricLine {
                start_tick: start,
                // ⚠ At least one tick, so a section shorter than its line count
                // still yields lines `line_at` can find.
                end_tick: end.max(start + 1),
                text: clip_text(line),
                // ⚠ No syllables: nothing in a `.txt` says where they fall, and
                // inventing them by hyphenation is a language-dependent guess
                // that would be wrong in eighteen locales. The producer splits
                // them by hand — `LyricEdit::SplitSyllables`.
                syllables: Vec::new(),
            }
        })
        .collect()
}

/// ⛔ **A `.lrc` file's `[mm:ss.xx]` stamps, converted to ticks.**
///
/// ⛔ **Through [`tick_at`], never by dividing by an average tempo.** That
/// function walks the tempo map, so a sheet imported into a song that changes
/// from 120 to 84 at bar nine lands on the bars it was sung on rather than
/// drifting further wrong with every stamp.
///
/// ⚠ **Enhanced `.lrc` is understood**: `<mm:ss.xx>` markers *inside* a line
/// give the syllables. A plain `.lrc` with no inline markers gives lines with no
/// syllables, which is honest — nothing in the file says where the words fall.
///
/// ⚠ A bracket that is not a timestamp is a metadata tag (`[ti:…]`, `[ar:…]`)
/// and the line is skipped, rather than becoming a lyric line reading `ti:`.
#[must_use]
pub fn parse_lrc(text: &str, ppq: u32, map: &[TempoMark]) -> Vec<LyricLine> {
    let mut stamped: Vec<(u64, String, Vec<LyricSyllable>)> = Vec::new();

    for raw in text.lines() {
        if stamped.len() >= MAX_LINES {
            break;
        }
        let mut rest = raw.trim();
        let mut heads: Vec<f64> = Vec::new();
        // ⚠ A line may carry several stamps — that is how a `.lrc` says "this
        // chorus is sung three times" — and each one becomes its own line.
        while let Some((seconds, tail)) = leading_stamp(rest) {
            heads.push(seconds);
            rest = tail.trim_start();
        }
        if heads.is_empty() {
            continue;
        }
        let (body, marks) = split_inline(rest);
        if body.is_empty() {
            continue;
        }
        for head in heads {
            let start = tick_at(head, ppq, map);
            let syllables = marks
                .iter()
                .map(|(at, word)| LyricSyllable {
                    tick: tick_at(*at, ppq, map),
                    text: clip_text(word),
                })
                .collect();
            stamped.push((start, clip_text(&body), syllables));
        }
    }

    // ⚠ Sorted, because repeated stamps above are appended out of order by
    // construction and `line_at` binary-searches.
    stamped.sort_by_key(|(start, _, _)| *start);

    let mut lines: Vec<LyricLine> = Vec::with_capacity(stamped.len());
    for index in 0..stamped.len() {
        let (start, text, syllables) = stamped[index].clone();
        // ⛔ **A line lasts until the next one starts.** § F-14's model carries
        // an `endTick`, and a `.lrc` has no end stamps — so the end is derived
        // once, here, rather than stored as a duration that could disagree with
        // the next line's start.
        let end = stamped
            .get(index + 1)
            .map_or(start + LAST_LINE_TICKS, |(next, _, _)| *next);
        if end <= start {
            continue;
        }
        lines.push(LyricLine {
            start_tick: start,
            end_tick: end,
            text,
            // ⚠ Only the syllables that actually fall inside the line survive.
            // A file whose inline markers ran past the next stamp would
            // otherwise fail `is_valid` and refuse the whole import.
            syllables: syllables
                .into_iter()
                .filter(|syllable| syllable.tick >= start && syllable.tick < end)
                .take(MAX_SYLLABLES_PER_LINE)
                .collect(),
        });
    }
    lines
}

/// How long the last line of a `.lrc` is held, in ticks.
///
/// ⚠ **Two bars of 4/4 at the project's own PPQ is not knowable here** — this
/// module has no metre — so it is four beats at the standard 960 PPQ, which is
/// one bar of 4/4 and is what a final line is usually held for. The producer
/// drags it; the number only decides where the drag starts.
const LAST_LINE_TICKS: u64 = 3_840;

/// A leading `[mm:ss.xx]`, in seconds, and what is left of the line.
fn leading_stamp(text: &str) -> Option<(f64, &str)> {
    let rest = text.strip_prefix('[')?;
    let (inside, tail) = rest.split_once(']')?;
    stamp_seconds(inside).map(|seconds| (seconds, tail))
}

/// `mm:ss.xx` as seconds, or `None` when it is a metadata tag.
///
/// ⚠ **Seconds below sixty and minutes below a thousand.** A `[99:99.99]` is not
/// a time; treating it as one would put a line six thousand seconds into a
/// session and the producer would never find it. It is refused here and the line
/// is skipped, which is what a metadata tag gets too.
fn stamp_seconds(inside: &str) -> Option<f64> {
    let (mins, rest) = inside.split_once(':')?;
    let mins: u32 = mins.trim().parse().ok()?;
    if mins >= 1_000 {
        return None;
    }
    // ⚠ Either separator: `.` is the common one and `:` appears in files written
    // by players that never read their own spec.
    let (secs, cents) = rest
        .split_once(['.', ':'])
        .map_or((rest, "0"), |(secs, cents)| (secs, cents));
    let secs: u32 = secs.trim().parse().ok()?;
    if secs >= 60 {
        return None;
    }
    let cents = cents.trim();
    if !cents.chars().all(|c| c.is_ascii_digit()) || cents.is_empty() {
        return None;
    }
    let fraction: f64 = format!("0.{cents}").parse().ok()?;
    Some(f64::from(mins) * 60.0 + f64::from(secs) + fraction)
}

/// A line's plain text, and its inline `<mm:ss.xx>` syllable markers.
fn split_inline(text: &str) -> (String, Vec<(f64, String)>) {
    let mut body = String::new();
    let mut marks: Vec<(f64, String)> = Vec::new();
    let mut rest = text;
    let mut pending: Option<f64> = None;

    while let Some(open) = rest.find('<') {
        let (before, after) = rest.split_at(open);
        // ⚠ The text between one marker and the next belongs to the marker
        // BEFORE it — that is what an enhanced `.lrc` means by a word stamp.
        if let Some(at) = pending.take() {
            if !before.is_empty() {
                marks.push((at, before.to_owned()));
            }
        }
        body.push_str(before);
        let Some((inside, tail)) = after[1..].split_once('>') else {
            // ⚠ An unclosed `<` is ordinary text — a lyric may contain one.
            body.push_str(after);
            return (body.trim().to_owned(), marks);
        };
        match stamp_seconds(inside) {
            Some(seconds) => pending = Some(seconds),
            None => {
                body.push('<');
                body.push_str(inside);
                body.push('>');
            }
        }
        rest = tail;
    }
    if let Some(at) = pending {
        if !rest.is_empty() {
            marks.push((at, rest.to_owned()));
        }
    }
    body.push_str(rest);
    (body.trim().to_owned(), marks)
}

/// Text cut to [`MAX_LYRIC_TEXT`] **on a character boundary**.
///
/// ⛔ A byte-wise truncation of UTF-8 panics, and every one of these strings came
/// out of a file this machine did not write.
fn clip_text(text: &str) -> String {
    let text = text.trim();
    if text.len() <= MAX_LYRIC_TEXT {
        return text.to_owned();
    }
    let mut end = MAX_LYRIC_TEXT;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::TempoCurve;

    const PPQ: u32 = 960;

    fn map() -> Vec<TempoMark> {
        vec![TempoMark {
            tick: 0,
            bpm: 120.0,
            curve: TempoCurve::Instant,
        }]
    }

    fn line(start: u64, end: u64, at: &[(u64, &str)]) -> LyricLine {
        LyricLine {
            start_tick: start,
            end_tick: end,
            text: at
                .iter()
                .map(|(_, word)| *word)
                .collect::<Vec<_>>()
                .join(""),
            syllables: at
                .iter()
                .map(|(tick, word)| LyricSyllable {
                    tick: *tick,
                    text: (*word).to_owned(),
                })
                .collect(),
        }
    }

    #[test]
    fn a_gap_between_two_lines_lights_nothing() {
        // ⛔ The bar of silence before the next verse. A prompter that kept the
        // last line lit through it is telling the singer to sing.
        let lines = vec![
            line(0, 960, &[(0, "one")]),
            line(1920, 2880, &[(1920, "two")]),
        ];
        assert_eq!(line_at(&lines, 0), Some(0));
        assert_eq!(line_at(&lines, 959), Some(0));
        assert_eq!(line_at(&lines, 960), None);
        assert_eq!(line_at(&lines, 1919), None);
        assert_eq!(line_at(&lines, 1920), Some(1));
    }

    #[test]
    fn a_syllable_lights_on_its_own_tick_and_not_one_after() {
        // ⛔ The `<=`. With `<` the highlight is one behind at every exact
        // boundary, which is every boundary a `.lrc` produces.
        let one = line(0, 1920, &[(0, "ver"), (480, "ses"), (960, "here")]);
        assert_eq!(syllable_at(&one, 0), Some(0));
        assert_eq!(syllable_at(&one, 479), Some(0));
        assert_eq!(syllable_at(&one, 480), Some(1));
        assert_eq!(syllable_at(&one, 960), Some(2));
        assert_eq!(syllable_at(&one, 1919), Some(2));
        // ⚠ And nothing past the line's own end.
        assert_eq!(syllable_at(&one, 1920), None);
    }

    #[test]
    fn a_lead_in_before_the_first_syllable_lights_nothing() {
        let one = line(0, 1920, &[(480, "late")]);
        assert_eq!(syllable_at(&one, 0), None);
        assert_eq!(syllable_at(&one, 479), None);
        assert_eq!(syllable_at(&one, 480), Some(0));
    }

    #[test]
    fn a_metadata_tag_is_not_a_lyric_line() {
        let lines = parse_lrc(
            "[ti:Pale Hymnal]\n[ar:Somebody]\n[00:01.00]First\n",
            PPQ,
            &map(),
        );
        assert_eq!(lines.len(), 1, "a metadata tag became a lyric: {lines:?}");
        assert_eq!(lines[0].text, "First");
    }

    #[test]
    fn an_impossible_stamp_is_refused_rather_than_placed_an_hour_in() {
        // ⛔ `[99:99.99]` is not a time. Six thousand seconds into the session is
        // a line the producer would never find.
        let lines = parse_lrc("[99:99.99]Nowhere\n", PPQ, &map());
        assert!(lines.is_empty(), "an impossible stamp became a line");
    }

    #[test]
    fn inline_markers_become_the_syllables() {
        let lines = parse_lrc(
            "[00:00.00]<00:00.00>Osc<00:00.50>illate\n[00:02.00]End\n",
            PPQ,
            &map(),
        );
        assert_eq!(lines[0].text, "Wavelyne");
        assert_eq!(lines[0].syllables.len(), 2);
        assert_eq!(lines[0].syllables[0].text, "Osc");
        assert_eq!(lines[0].syllables[1].text, "illate");
        // ⚠ Half a second at 120 BPM is one beat, which is `ppq` ticks.
        assert_eq!(lines[0].syllables[1].tick, u64::from(PPQ));
    }

    #[test]
    fn untimed_text_lands_inside_the_span_it_was_given() {
        // § F-14: *"Untimed text distributes across the section."*
        let lines = parse_txt("one\n\ntwo\nthree\n", 3840, 3840 + 2880);
        assert_eq!(lines.len(), 3, "a blank line became a block");
        assert_eq!(lines[0].start_tick, 3840);
        assert_eq!(lines[2].end_tick, 3840 + 2880);
    }

    #[test]
    fn a_hostile_file_is_refused_and_never_panics() {
        // ⛔ The `.wavelyne` rule applied to a `.lrc` off the internet.
        assert_eq!(
            read(
                &vec![b'a'; MAX_LYRIC_FILE_BYTES + 1],
                true,
                0,
                100,
                PPQ,
                &map()
            ),
            Err(LyricReadError::TooBig)
        );
        assert_eq!(
            read(&[0xff, 0xfe, 0x00], false, 0, 100, PPQ, &map()),
            Err(LyricReadError::NotText)
        );
        assert_eq!(
            read(b"[ti:only a tag]\n", true, 0, 100, PPQ, &map()),
            Err(LyricReadError::Empty)
        );
    }

    #[test]
    fn a_line_longer_than_the_bound_is_cut_on_a_character_boundary() {
        // ⛔ A byte-wise cut of UTF-8 panics, and this text came out of a file
        // this machine did not write.
        let long = "é".repeat(MAX_LYRIC_TEXT);
        let lines = parse_txt(&long, 0, 960);
        assert!(lines[0].text.len() <= MAX_LYRIC_TEXT);
        assert!(!lines[0].text.is_empty());
    }
}
