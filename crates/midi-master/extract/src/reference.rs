//! The reference song, read once (TASK-240, TASK-241).
//!
//! A producer drops a song on MIDI Master and gets back a kit rebuilt on the
//! app's own drum machine, its sounds rebuilt as patches, and its **pocket**:
//! tempo, meter, key, swing, bars, sections and a chord per bar. This module is
//! the reading all three start from: one pass over the song, held in memory.
//!
//! ⛔⛔ **The rules of Phase 6.7 that bind this module** (`docs/product-roadmap.md`):
//! - **In memory only (rule 2).** Nothing here writes to disk; the caller drops
//!   the [`ReferenceReading`] with the session.
//! - **No AI (rule 7).** Median-filter separation, onset detection, rule-based
//!   classification, pitch tracking and chroma, as the rest of this crate.
//! - **No voices (rule 8).** A line the lead band reads as sung is reported
//!   ([`ReferenceReading::vocal`]) and never offered as a sound to rebuild.
//!
//! What it does, in order:
//! 1. splits the song into its **percussive** and **harmonic** halves by median
//!    filtering the spectrogram (a hit is wide in frequency and short in time, a
//!    held note the other way round);
//! 2. finds the hits in the percussive half, fits the grid (tempo, meter, beat
//!    one) and reads the swing;
//! 3. sorts the hits into lanes, widened past the loop reader's to crash, ride
//!    and toms;
//! 4. reads the key and a chord per bar from the harmonic half;
//! 5. finds the sections, as lengths in bars, from where the bars stop
//!    resembling each other;
//! 6. tracks the bass, the lead and a counter-line, for the reference check and
//!    for the sounds;
//! 7. stacks each lane's cleanest hits into one estimate ([`stack`], TASK-241).

use std::collections::BTreeMap;

use engine::pattern::{Lane, LaneTrack};
use freally_encode::wav_probe::DecodedAudio;
use serde::Serialize;

use engine::context::SwingGrid;

use crate::grid::{self, Grid};
use crate::{chroma, counter, onsets, pitched, vocal};

/// The longest reference accepted, in seconds (TASK-239 (4): the owner's
/// *"10 min"*, 2026-11-02). A song is read whole, so it needs far more than a
/// loop's [`crate::decode::MAX_SECONDS`].
pub const MAX_REFERENCE_SECONDS: u32 = 600;

/// The rate the reading works at. Half of CD: everything it measures sits under
/// 11 kHz, and it halves the spectrogram a ten-minute song needs.
pub const RATE: u32 = 22_050;

/// One chord, on one bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarChord {
    pub bar: u32,
    /// Pitch class, 0 = C.
    pub root: u8,
    pub major: bool,
}

/// One drum hit, where it lands.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub lane: Lane,
    pub seconds: f32,
    /// 0..1, from the onset's strength.
    pub strength: f32,
}

/// Everything the reference was read as. In memory, never saved.
#[derive(Debug, Clone)]
pub struct ReferenceReading {
    pub seconds: f32,
    pub bpm: f32,
    pub bpm_measured: bool,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    /// Where the grid's first downbeat sits, in seconds.
    pub beat_one: f32,
    pub swing: f32,
    pub swing_grid: SwingGrid,
    pub bars: u32,
    /// `(root pitch class, minor)`, or none when the harmony did not settle.
    pub key: Option<(u8, bool)>,
    pub chords: Vec<BarChord>,
    /// Section lengths in bars, in order; they sum to [`Self::bars`].
    pub sections: Vec<u32>,
    pub hits: Vec<Hit>,
    /// The bass line, the lead and the counter-line, as the grid reads them.
    pub bass: Option<LaneTrack>,
    pub melody: Option<LaneTrack>,
    pub counter: Option<LaneTrack>,
    /// The drum lanes as notes on the grid, for the reference check.
    pub drums: Vec<LaneTrack>,
    /// The lead band read as a voice: never matched or rebuilt (rule 8).
    pub vocal: bool,
    /// The two halves of the song, at [`RATE`], for the stacks and the sounds.
    pub percussive: Vec<f32>,
    pub harmonic: Vec<f32>,
}

impl ReferenceReading {
    /// The time a bar starts, in seconds.
    #[must_use]
    pub fn bar_start(&self, bar: u32) -> f32 {
        self.beat_one + bar as f32 * self.bar_seconds()
    }

    /// One bar's length, in seconds.
    #[must_use]
    pub fn bar_seconds(&self) -> f32 {
        let beats = f32::from(self.time_sig_num) * 4.0 / f32::from(self.time_sig_den.max(1));
        beats * 60.0 / self.bpm.max(1.0)
    }
}

/// The pocket a reference sets (TASK-244): dials the producer could type, and
/// a chord track that constrains the generators (FMM-N65).
///
/// ⛔⛔ **Dials and a constraint, nothing else** (Phase 6.7, rule 3). The
/// melody, counter, bassline and drum patterns are written new by the style the
/// producer picks; the reference's own lines never reach a generator.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pocket {
    pub bpm: f32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_root: u8,
    pub scale: engine::pattern::Scale,
    pub swing: f32,
    pub swing_grid: SwingGrid,
    pub bars: u16,
    /// Section lengths in bars, named *Section 1*, *Section 2*... on screen.
    pub sections: Vec<u32>,
    /// One numeral a bar, in the key above.
    pub chord_track: Vec<String>,
}

impl ReferenceReading {
    /// The pocket this reading sets.
    ///
    /// ⚠ A song whose harmony never settled reads as C minor; a bar with no
    /// chord read keeps the one before it (the tonic at the start).
    #[must_use]
    pub fn pocket(&self) -> Pocket {
        let (key_root, minor) = self.key.unwrap_or((0, true));
        let scale = if minor {
            engine::pattern::Scale::NaturalMinor
        } else {
            engine::pattern::Scale::Major
        };
        let tonic = engine::theory::numeral_for(key_root, scale, key_root, !minor);
        let mut held = tonic;
        let chord_track = (0..self.bars)
            .map(|bar| {
                if let Some(c) = self.chords.iter().find(|c| c.bar == bar) {
                    held = engine::theory::numeral_for(key_root, scale, c.root, c.major);
                }
                held.clone()
            })
            .collect();
        Pocket {
            bpm: self.bpm,
            time_sig_num: self.time_sig_num,
            time_sig_den: self.time_sig_den,
            key_root,
            scale,
            swing: self.swing,
            swing_grid: self.swing_grid,
            bars: u16::try_from(self.bars).unwrap_or(u16::MAX),
            sections: self.sections.clone(),
            chord_track,
        }
    }
}

/// Read a decoded song. `session_bpm` only breaks the octave tie in the tempo.
pub fn read(audio: &DecodedAudio, session_bpm: f32) -> Result<ReferenceReading, String> {
    if audio.sample_rate == 0 || audio.samples.is_empty() {
        return Err("that file decoded to no audio at all".to_owned());
    }
    let mono = resample(&audio.samples, audio.sample_rate, RATE);
    let seconds = mono.len() as f32 / RATE as f32;
    if seconds > MAX_REFERENCE_SECONDS as f32 + 0.5 {
        return Err(format!(
            "a reference may be up to {} minutes long",
            MAX_REFERENCE_SECONDS / 60
        ));
    }
    let (percussive, harmonic) = hpss(&mono);

    // ⚠ The hits from the percussive half, where a held chord no longer starts
    // "hits" of its own; the tempo from those, free of the bar-count assumption
    // a loop reader makes.
    let onsets = onsets::detect(&onsets::analyse(&percussive, RATE));
    let fitted = grid::fit_with(&onsets, seconds, session_bpm, 4, 4, true);
    let (swing_grid, swing) = grid::read_swing(&onsets, &fitted);

    let mut hits = band_hits(&mono, &percussive);
    let fitted = with_beat_one(fitted, &hits);
    backbeat_snares(&mut hits, &percussive, &fitted);
    let mut drum_tracks: BTreeMap<Lane, LaneTrack> = BTreeMap::new();
    for hit in &hits {
        drum_tracks
            .entry(hit.lane)
            .or_insert_with(|| LaneTrack {
                lane: hit.lane,
                notes: Vec::new(),
            })
            .notes
            .push(drum_note(hit, &fitted));
    }
    let bar_seconds = fitted.bar_seconds();
    // ⚠ Counted to where the song is still sounding: a fade or a render's
    // tail is not a bar of the song.
    let peak = mono.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    let sounding = mono
        .iter()
        .rposition(|x| x.abs() > peak * 0.01)
        .map_or(seconds, |at| at as f32 / RATE as f32);
    let bars = (((sounding - fitted.offset_seconds) / bar_seconds.max(1e-3)).round() as u32).max(1);
    let key = chroma::key(&harmonic, RATE).map(|k| (k.root, k.minor));
    let progression = chroma::progression(&harmonic, RATE);
    let chords: Vec<BarChord> = (0..bars)
        .filter_map(|bar| {
            let mid = fitted.offset_seconds + (bar as f32 + 0.5) * bar_seconds;
            progression
                .iter()
                .find(|c| c.from <= mid && mid < c.until)
                .map(|c| BarChord {
                    bar,
                    root: c.root,
                    major: c.major,
                })
        })
        .collect();
    let sections = sections_of(
        &mono,
        &onsets,
        &harmonic,
        fitted.offset_seconds,
        bar_seconds,
        bars,
    );
    let key = settle_key(key, &chords, &sections);

    let bass = pitched::part(&harmonic, RATE, &fitted, pitched::BASS);
    let lead = pitched::track(&harmonic, RATE, pitched::MELODY);
    let verdict = vocal::assess(&lead, &fitted, seconds);
    let (melody, counter_line) = if verdict.sung {
        (None, None)
    } else {
        match counter::lines(&harmonic, RATE, &fitted, &lead) {
            Some(two) => (Some(two.melody), Some(two.counter)),
            // ⚠ From the lead already tracked: `pitched::part` would track it
            // again over the whole song.
            None => {
                let notes = pitched::notes(&lead, &fitted);
                let melody = (!notes.is_empty()).then_some(LaneTrack {
                    lane: pitched::MELODY.lane,
                    notes,
                });
                (melody, None)
            }
        }
    };

    Ok(ReferenceReading {
        seconds,
        bpm: fitted.bpm,
        bpm_measured: fitted.measured,
        time_sig_num: fitted.time_sig_num,
        time_sig_den: fitted.time_sig_den,
        beat_one: fitted.offset_seconds,
        swing,
        swing_grid,
        bars,
        key,
        chords,
        sections,
        hits,
        bass,
        melody,
        counter: counter_line,
        drums: drum_tracks.into_values().collect(),
        vocal: verdict.sung,
        percussive,
        harmonic,
    })
}

/// The hits of a song's percussive half, each in its lane, by band.
///
/// ⛔ **Not the loop reader's classes.** `drums::classify` (retired 2026-12-05) judged a hit by how
/// its energy splits across four bands at the onset, which is right for a drum
/// loop and wrong for a song: under a pad and a bass the low and body bands are
/// full all the time, so a hat's share tips into "pitched". Here each band
/// finds its own rises (TASK-240's *onsets per band*):
/// - a rise below 150 Hz of the mix is a **kick**;
/// - a rise above 7 kHz of the percussive half is a **hat**: closed, open or a
///   **crash** by how far it falls in its first 50 ms; the ones on two and four
///   that carry a snare's crack become **snares** ([`backbeat_snares`]).
///
/// A kick and a hat struck together are two hits, as they were played.
#[must_use]
pub fn band_hits(mix: &[f32], percussive: &[f32]) -> Vec<Hit> {
    // ⚠ The kick from the whole mix, where its body is (an 808's long boom is
    // tonal, and the split sends it harmonic); the hats from the percussive
    // half, where nothing held sits on top of them.
    let low = rises(&crate::bands::band(mix, RATE, None, Some(150.0)), 9.0);
    // ⚠ The snares are found among these by the backbeat, once beat one is
    // known ([`backbeat_snares`]).
    let top_band = crate::bands::band(percussive, RATE, Some(7_000.0), None);
    let top_env = envelope(&top_band);
    let top = rises(&top_band, 9.0);
    let loudest = low
        .iter()
        .chain(&top)
        .map(|r| r.1)
        .fold(0.0f32, f32::max)
        .max(1e-9);
    let mut hits = Vec::new();
    for &(t, rise) in &low {
        hits.push(Hit {
            lane: Lane::Kick,
            seconds: t,
            strength: (rise / loudest).min(1.0),
        });
    }
    for &(t, rise) in &top {
        // ⚠ How far it falls in its first 50 ms, not how long it rings: a hat
        // every sixteenth never falls silent before the next one, and at 140
        // BPM the next one is 107 ms away.
        let fall = fall_in(&top_env, t, 0.05);
        let lane = if fall < 1.4 {
            Lane::Crash
        } else if fall < 4.0 {
            Lane::OpenHat
        } else {
            Lane::ClosedHat
        };
        hits.push(Hit {
            lane,
            seconds: t,
            strength: (rise / loudest).min(1.0),
        });
    }
    hits.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    hits
}

/// One envelope frame, in samples: 5 ms at [`RATE`], rounded to a whole sample.
const HOP_SAMPLES: usize = 110;
/// [`HOP_SAMPLES`] in seconds, **exactly**. ⛔ Writing `0.005` here while
/// stepping 110 samples (110.25 truncated) put every hit 0.23 % late: 28 ms by
/// the eighth bar, past any tolerance a hit is judged by.
const ENV_HOP: f32 = HOP_SAMPLES as f32 / RATE as f32;

/// The RMS over 20 ms, every [`ENV_HOP`]. ⚠ A window shorter than a cycle of
/// the band's lowest note ripples: a 50 Hz kick read in 5 ms frames
/// "re-attacks" every cycle of its own decay.
fn envelope(signal: &[f32]) -> Vec<f32> {
    let hop = HOP_SAMPLES;
    let window = (0.020 * RATE as f32) as usize;
    (0..signal.len() / hop)
        .map(|f| {
            let from = (f * hop).saturating_sub(window / 2);
            let to = (from + window).min(signal.len());
            let c = &signal[from..to];
            (c.iter().map(|s| s * s).sum::<f32>() / c.len().max(1) as f32).sqrt()
        })
        .collect()
}

/// A band's rises: `(seconds, level)` where its envelope jumps at least `jump_db`
/// over its quietest point in the last 30 ms, within 20 dB of the band's loud
/// level, at least 60 ms apart.
///
/// ⚠ **In decibels, not in linear steps.** A bowed pad's noise and a bass's
/// pluck wander a few dB; a drum jumps tens. A linear threshold over the band's
/// median fired on both (the first cut read 153 kicks in a song with 56).
fn rises(signal: &[f32], jump_db: f32) -> Vec<(f32, f32)> {
    const WITHIN_DB: f32 = 20.0;
    let env = envelope(signal);
    if env.len() < 8 {
        return Vec::new();
    }
    let mut sorted = env.clone();
    sorted.sort_by(f32::total_cmp);
    let loud = sorted[sorted.len() * 99 / 100].max(1e-9);
    let db = |v: f32| 20.0 * (v.max(1e-9)).log10();
    let floor_db = db(loud) - WITHIN_DB;
    let look = (0.03 / ENV_HOP) as usize;
    let jump: Vec<f32> = (0..env.len())
        .map(|i| {
            let quiet = env[i.saturating_sub(look)..=i]
                .iter()
                .copied()
                .fold(f32::INFINITY, f32::min);
            if db(env[i]) < floor_db {
                0.0
            } else {
                db(env[i]) - db(quiet)
            }
        })
        .collect();
    let gap = (0.06 / ENV_HOP) as usize;
    let mut out: Vec<(f32, f32)> = Vec::new();
    let mut last: Option<usize> = None;
    for i in 1..jump.len().saturating_sub(1) {
        if jump[i] < jump_db || jump[i] < jump[i - 1] || jump[i] <= jump[i + 1] {
            continue;
        }
        if let Some(prev) = last {
            if i - prev < gap {
                continue;
            }
        }
        // ⚠ The hit starts where the rise began, two frames back.
        out.push((i.saturating_sub(2) as f32 * ENV_HOP, env[i]));
        last = Some(i);
    }
    out
}

/// How many times quieter a band is `after` seconds past a hit's peak than at
/// it (the peak sought in the hit's first 30 ms).
fn fall_in(env: &[f32], t: f32, after: f32) -> f32 {
    let from = ((t / ENV_HOP) as usize).min(env.len());
    let to = (from + (0.03 / ENV_HOP) as usize).min(env.len());
    let Some((peak_at, peak)) = env[from..to]
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return f32::INFINITY;
    };
    let later = env
        .get(from + peak_at + (after / ENV_HOP) as usize)
        .copied()
        .unwrap_or(0.0);
    peak / later.max(1e-9)
}

/// The snares, by the backbeat.
///
/// ⚠ An 808 snare's body is tonal and its noise is a hat's noise, so in a mix
/// neither its spectrum nor its body tells it from a hat (measured on the
/// reading test's song: crack-to-air 1.65 against the hats' 1.98, body jump
/// 2.1 dB against 1.4–1.7). What a song does tell is where it sits: on two and
/// four. When the top-band hits there carry at least 3 dB more crack (1.5–5
/// kHz) than the hits between them, those are the snares, as the loop reader's
/// own backbeat rule decides.
fn backbeat_snares(hits: &mut [Hit], percussive: &[f32], grid: &Grid) {
    let beats = usize::from(grid.time_sig_num.max(1));
    if beats < 2 {
        return;
    }
    let crack = envelope(&crate::bands::band(
        percussive,
        RATE,
        Some(1_500.0),
        Some(5_000.0),
    ));
    let level = |t: f32| {
        let from = ((t / ENV_HOP) as usize).min(crack.len());
        let to = (from + (0.03 / ENV_HOP) as usize).min(crack.len());
        crack[from..to].iter().copied().fold(0.0f32, f32::max)
    };
    let beat = 60.0 / grid.bpm.max(1.0);
    let bar = beat * beats as f32;
    let on_backbeat = |t: f32| {
        let phase = (t - grid.offset_seconds).rem_euclid(bar) / beat;
        (1..beats)
            .step_by(2)
            .any(|b| (phase - b as f32).abs() < 0.12)
    };
    let is_hat = |lane: Lane| matches!(lane, Lane::ClosedHat | Lane::OpenHat | Lane::Crash);
    let median = |mut v: Vec<f32>| {
        if v.is_empty() {
            return 0.0;
        }
        let mid = v.len() / 2;
        v.select_nth_unstable_by(mid, f32::total_cmp);
        v[mid]
    };
    let back = median(
        hits.iter()
            .filter(|h| is_hat(h.lane) && on_backbeat(h.seconds))
            .map(|h| level(h.seconds))
            .collect(),
    );
    let rest = median(
        hits.iter()
            .filter(|h| is_hat(h.lane) && !on_backbeat(h.seconds))
            .map(|h| level(h.seconds))
            .collect(),
    );
    if back <= 1.41 * rest.max(1e-9) {
        return;
    }
    for hit in hits.iter_mut() {
        if is_hat(hit.lane) && on_backbeat(hit.seconds) && level(hit.seconds) > 1.2 * rest {
            hit.lane = Lane::Snare;
        }
    }
}

/// The grid with its beat one moved to the phase the drums say is the one.
///
/// ⚠ A tempo fit finds the beats but not which of them starts the bar. A song
/// puts its kicks on the one and its snares on two and four, so of the bar's
/// beats, the one where that reads best is beat one (ask 9's beat one).
fn with_beat_one(mut grid: Grid, hits: &[Hit]) -> Grid {
    let beats = usize::from(grid.time_sig_num.max(1));
    let beat = 60.0 / grid.bpm.max(1.0);
    let bar = beat * beats as f32;
    let score = |offset: f32| -> i32 {
        let mut score = 0;
        for hit in hits {
            let phase = (hit.seconds - offset).rem_euclid(bar) / beat;
            let on = |b: f32| (phase - b).abs() < 0.12 || (phase - b - beats as f32).abs() < 0.12;
            match hit.lane {
                Lane::Kick if on(0.0) => score += 2,
                Lane::Snare | Lane::Clap if (1..beats).step_by(2).any(|b| on(b as f32)) => {
                    score += 2;
                }
                Lane::Snare | Lane::Clap if on(0.0) => score -= 1,
                _ => {}
            }
        }
        score
    };
    let best = (0..beats)
        .map(|k| grid.offset_seconds + k as f32 * beat)
        .max_by_key(|&offset| score(offset))
        .unwrap_or(grid.offset_seconds);
    grid.offset_seconds = best.rem_euclid(bar);
    grid
}

/// A drum hit as a note on the grid, for the reference check.
fn drum_note(hit: &Hit, grid: &Grid) -> engine::pattern::Note {
    engine::pattern::Note {
        start_tick: grid.tick_of(hit.seconds),
        len_ticks: grid::division_ticks(grid.time_sig_num, grid.time_sig_den),
        pitch: engine::midi::gm_drum_note(hit.lane),
        vel: (40.0 + 87.0 * hit.strength) as u8,
        model_vel: None,
        slide_to_pitch: None,
        slide_ms: None,
        slide_overlap_ticks: None,
        timing_locked: false,
        articulation: None,
        reversed: false,
        chance: None,
        vel_range: None,
    }
}

/// A key and its relative share every note (F minor and A♭ major), so the
/// pitch profile alone cannot tell them apart; the chords can. Whichever tonic
/// chord the song leans on — counted over every bar, and double on the first
/// bar of each section, where a song states its home — is the key.
fn settle_key(
    key: Option<(u8, bool)>,
    chords: &[BarChord],
    sections: &[u32],
) -> Option<(u8, bool)> {
    let (root, minor) = key?;
    let (major_root, minor_root) = if minor {
        ((root + 3) % 12, root)
    } else {
        (root, (root + 9) % 12)
    };
    let mut starts = std::collections::BTreeSet::new();
    let mut at = 0u32;
    for length in sections {
        starts.insert(at);
        at += length;
    }
    let (mut as_major, mut as_minor) = (0u32, 0u32);
    for chord in chords {
        let weight = if starts.contains(&chord.bar) { 2 } else { 1 };
        if chord.major && chord.root == major_root {
            as_major += weight;
        } else if !chord.major && chord.root == minor_root {
            as_minor += weight;
        }
    }
    Some(match as_minor.cmp(&as_major) {
        std::cmp::Ordering::Greater => (minor_root, true),
        std::cmp::Ordering::Less => (major_root, false),
        std::cmp::Ordering::Equal => (root, minor),
    })
}

/// Section lengths in bars, where the bars stop resembling each other.
///
/// Each bar is a vector: its harmony (a 12-bin chroma), its loudness, how much
/// of it is low end, and how many hits it holds. Every feature is put on one
/// scale across the song (z-scored), so a section that only gets louder and
/// busier, over the same chords, still moves. A checkerboard kernel slid down
/// the bars' distance matrix peaks where the bars on either side of a point are
/// near each other and far from the other side: a boundary. Boundaries are at
/// least four bars apart; a song with none is one section.
fn sections_of(
    mix: &[f32],
    hits: &[onsets::Onset],
    harmonic: &[f32],
    start: f32,
    bar_seconds: f32,
    bars: u32,
) -> Vec<u32> {
    const KERNEL: usize = 2;
    const MIN_SECTION: usize = 4;
    let n = bars as usize;
    if n < 2 * MIN_SECTION {
        return vec![bars];
    }
    let span = |bar: usize| {
        let from = ((start + bar as f32 * bar_seconds) * RATE as f32).max(0.0) as usize;
        let to = ((start + (bar + 1) as f32 * bar_seconds) * RATE as f32) as usize;
        (from.min(mix.len()), to.min(mix.len()))
    };
    let low = crate::bands::band(mix, RATE, None, Some(150.0));
    let mut features: Vec<Vec<f32>> = (0..n)
        .map(|bar| {
            let (from, to) = span(bar);
            let mut v =
                pitch_class_profile(&harmonic[from.min(harmonic.len())..to.min(harmonic.len())]);
            let energy = |x: &[f32]| x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32;
            let all = energy(&mix[from..to]);
            v.push((all.sqrt() + 1e-6).ln());
            v.push(energy(&low[from.min(low.len())..to.min(low.len())]) / all.max(1e-12));
            let (t0, t1) = (from as f32 / RATE as f32, to as f32 / RATE as f32);
            v.push(hits.iter().filter(|h| h.at >= t0 && h.at < t1).count() as f32);
            v
        })
        .collect();
    let dims = features[0].len();
    for d in 0..dims {
        let mean = features.iter().map(|v| v[d]).sum::<f32>() / n as f32;
        let sd = (features.iter().map(|v| (v[d] - mean).powi(2)).sum::<f32>() / n as f32).sqrt();
        for v in &mut features {
            v[d] = if sd > 1e-9 { (v[d] - mean) / sd } else { 0.0 };
        }
    }
    let distance = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f32>()
            .sqrt()
    };
    let novelty: Vec<f32> = (0..n)
        .map(|at| {
            if at < KERNEL || at + KERNEL > n {
                return 0.0;
            }
            let (mut across, mut within) = (0.0f32, 0.0f32);
            for i in at - KERNEL..at + KERNEL {
                for j in at - KERNEL..at + KERNEL {
                    let d = distance(&features[i], &features[j]);
                    if (i < at) == (j < at) {
                        within += d;
                    } else {
                        across += d;
                    }
                }
            }
            (across - within) / (2 * KERNEL * KERNEL) as f32
        })
        .collect();
    // ⚠ Over the bars the kernel can judge: the edges are zero by construction
    // and would pull the mean down and the spread up.
    let judged = &novelty[KERNEL..n + 1 - KERNEL];
    let mean = judged.iter().sum::<f32>() / judged.len() as f32;
    let spread =
        (judged.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / judged.len() as f32).sqrt();
    let mut cuts: Vec<usize> = Vec::new();
    let mut order: Vec<usize> = (MIN_SECTION..=n - MIN_SECTION).collect();
    order.sort_by(|a, b| novelty[*b].total_cmp(&novelty[*a]));
    for at in order {
        if novelty[at] <= mean + 1.5 * spread || novelty[at] <= 0.5 {
            break;
        }
        if cuts.iter().all(|c| c.abs_diff(at) >= MIN_SECTION) {
            cuts.push(at);
        }
    }
    cuts.sort_unstable();
    let mut lengths = Vec::new();
    let mut last = 0usize;
    for cut in cuts {
        lengths.push((cut - last) as u32);
        last = cut;
    }
    lengths.push((n - last) as u32);
    lengths
}

/// A 12-bin pitch-class profile of a stretch of audio at [`RATE`], by Goertzel
/// over five octaves (C2..B6), normalised to sum to one.
#[must_use]
pub fn pitch_class_profile(samples: &[f32]) -> Vec<f32> {
    let mut profile = vec![0.0f32; 12];
    if samples.is_empty() {
        return profile;
    }
    // ⚠ A quarter-second window from the bar's middle is enough to name its
    // harmony and keeps a ten-minute song's sections cheap.
    let window = (RATE as usize / 4).min(samples.len());
    let mid = samples.len() / 2;
    let from = mid.saturating_sub(window / 2);
    let part = &samples[from..(from + window).min(samples.len())];
    for midi in 36..96u8 {
        let hz = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
        let w = std::f32::consts::TAU * hz / RATE as f32;
        let coeff = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for &v in part {
            let s0 = v + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
        profile[usize::from(midi % 12)] += power.sqrt();
    }
    let total: f32 = profile.iter().sum::<f32>().max(1e-12);
    profile.iter().map(|p| p / total).collect()
}

/// Linear-interpolated resampling to `to` Hz, after a one-pole low-pass at the
/// new Nyquist when going down. Enough for a reading; never for a render.
#[must_use]
pub fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 {
        return samples.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let mut source = samples.to_vec();
    if ratio > 1.0 {
        let cut = 0.45 * to as f32;
        let a = (-std::f32::consts::TAU * cut / from as f32).exp();
        let mut y = 0.0f32;
        for s in &mut source {
            y = (1.0 - a) * *s + a * y;
            *s = y;
        }
    }
    let len = (samples.len() as f64 / ratio) as usize;
    (0..len)
        .map(|i| {
            let at = i as f64 * ratio;
            let j = at as usize;
            let frac = (at - j as f64) as f32;
            let a = source.get(j).copied().unwrap_or(0.0);
            let b = source.get(j + 1).copied().unwrap_or(0.0);
            a + (b - a) * frac
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Percussive / harmonic separation by median filtering (Fitzgerald, 2010).
// ---------------------------------------------------------------------------

const FRAME: usize = 1024;
const HOP: usize = 256;
/// Median length across time (a held note) and across frequency (a hit).
const MEDIAN: usize = 17;
/// Frames processed together, with [`MEDIAN`] of context either side, so a
/// ten-minute song never holds its whole spectrogram.
const CHUNK: usize = 1024;

/// The song's percussive and harmonic halves, the same length as `mono`.
#[must_use]
pub fn hpss(mono: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let window: Vec<f32> = (0..FRAME)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / FRAME as f32).cos())
        .collect();
    let frames = mono.len() / HOP + 1;
    let mut percussive = vec![0.0f32; mono.len() + FRAME];
    let mut harmonic = vec![0.0f32; mono.len() + FRAME];
    let mut norm = vec![0.0f32; mono.len() + FRAME];
    let bins = FRAME / 2 + 1;
    let half = MEDIAN / 2;

    let spectrum = |frame: usize| -> (Vec<f32>, Vec<f32>) {
        let start = frame * HOP;
        let mut re: Vec<f32> = (0..FRAME)
            .map(|i| {
                let at = (start + i).wrapping_sub(FRAME / 2);
                mono.get(at).copied().unwrap_or(0.0) * window[i]
            })
            .collect();
        let mut im = vec![0.0f32; FRAME];
        fft(&mut re, &mut im, false);
        (re, im)
    };

    let mut first = 0usize;
    while first < frames {
        let last = (first + CHUNK).min(frames);
        let from = first.saturating_sub(half);
        let to = (last + half).min(frames);
        let spectra: Vec<(Vec<f32>, Vec<f32>)> = (from..to).map(&spectrum).collect();
        let mags: Vec<Vec<f32>> = spectra
            .iter()
            .map(|(re, im)| {
                (0..bins)
                    .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
                    .collect()
            })
            .collect();
        let mut column = Vec::with_capacity(MEDIAN);
        for frame in first..last {
            let local = frame - from;
            let (re, im) = &spectra[local];
            let mut mask = vec![0.0f32; bins];
            for k in 0..bins {
                // Across time: a held note is steady here.
                column.clear();
                let around = local.saturating_sub(half)..(local + half + 1).min(mags.len());
                column.extend(mags[around].iter().map(|frame| frame[k]));
                let h = median(&mut column);
                // Across frequency: a hit is flat here.
                column.clear();
                column.extend_from_slice(
                    &mags[local][k.saturating_sub(half)..(k + half + 1).min(bins)],
                );
                let p = median(&mut column);
                let (h2, p2) = (h * h, p * p);
                mask[k] = if h2 + p2 <= 1e-20 {
                    0.5
                } else {
                    p2 / (h2 + p2)
                };
            }
            for (out, keep) in [(&mut percussive, true), (&mut harmonic, false)] {
                let mut r = re.clone();
                let mut i = im.clone();
                for k in 0..bins {
                    let m = if keep { mask[k] } else { 1.0 - mask[k] };
                    r[k] *= m;
                    i[k] *= m;
                    if k > 0 && k < FRAME / 2 {
                        r[FRAME - k] *= m;
                        i[FRAME - k] *= m;
                    }
                }
                fft(&mut r, &mut i, true);
                let start = frame * HOP;
                for (n, (value, w)) in r.iter().zip(&window).enumerate() {
                    let at = (start + n).wrapping_sub(FRAME / 2);
                    if at < out.len() {
                        out[at] += value * w;
                    }
                }
            }
            let start = frame * HOP;
            for (n, w) in window.iter().enumerate() {
                let at = (start + n).wrapping_sub(FRAME / 2);
                if at < norm.len() {
                    norm[at] += w * w;
                }
            }
        }
        first = last;
    }
    let finish = |signal: Vec<f32>| -> Vec<f32> {
        signal
            .into_iter()
            .zip(&norm)
            .take(mono.len())
            .map(|(s, w)| if *w > 1e-6 { s / w } else { 0.0 })
            .collect()
    };
    (finish(percussive), finish(harmonic))
}

fn median(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mid = values.len() / 2;
    values.select_nth_unstable_by(mid, f32::total_cmp);
    values[mid]
}

/// In-place radix-2 FFT (`inverse` scales by 1/n). `re.len()` must be a power
/// of two.
pub fn fft(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = std::f32::consts::TAU / len as f32 * if inverse { 1.0 } else { -1.0 };
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
    if inverse {
        let scale = 1.0 / n as f32;
        for v in re.iter_mut().chain(im.iter_mut()) {
            *v *= scale;
        }
    }
}

// ---------------------------------------------------------------------------
// TASK-241: clean hits, by stacking.
// ---------------------------------------------------------------------------

/// One lane's cleanest hits, aligned and median-stacked into one estimate.
#[derive(Debug, Clone)]
pub struct Stacked {
    pub lane: Lane,
    /// The estimate, at [`RATE`], mono.
    pub samples: Vec<f32>,
    /// How many hits went into it.
    pub hits: usize,
}

/// The top of the band a kick is stacked from: its body, under a pad's.
pub const KICK_BAND: f32 = 200.0;

/// How far another lane's onset must be from a hit for the hit to count as
/// clean: ±30 ms (the roadmap's TASK-241).
const CLEAR: f32 = 0.030;
/// The longest a stacked hit is cut, in seconds.
const STACK_SECONDS: f32 = 0.6;
/// How far a hit may be slid to line up with the others, in samples (~5 ms).
const ALIGN: usize = 110;
/// The most hits stacked per lane.
const MAX_STACK: usize = 32;

/// Each lane's stacked hit, from `source` (the whole song at [`RATE`]).
///
/// Per lane: the hits with the least overlap (ideally no other lane's onset
/// within ±30 ms; in a song a kick usually has a hat on it, so the fewest
/// there are), aligned to the first by cross-correlation and median-stacked
/// sample by sample. What sits under them (the bass, a chord, a voice) differs
/// from hit to hit, so the median throws it away; the drum is the same every
/// time, so it stays.
///
/// ⚠ **Each lane from its own band**, so what rides on a kick does not ride
/// into it: a kick below [`KICK_BAND`], everything else above 1.5 kHz. ⛔ A
/// median only cancels what *varies* from hit to hit, and a song's chords
/// repeat: on the reading test's song, stacked below 1.5 kHz, the four-bar
/// cycle's pads survived the median and the kick read 18 dB off.
#[must_use]
pub fn stack(reading: &ReferenceReading, source: &[f32]) -> Vec<Stacked> {
    let overlap = |hit: &Hit| {
        reading
            .hits
            .iter()
            .filter(|other| other.lane != hit.lane && (other.seconds - hit.seconds).abs() <= CLEAR)
            .count()
    };
    let mut by_lane: BTreeMap<Lane, Vec<(usize, f32)>> = BTreeMap::new();
    for hit in &reading.hits {
        by_lane
            .entry(hit.lane)
            .or_default()
            .push((overlap(hit), hit.seconds));
    }
    let low = crate::bands::band(source, RATE, None, Some(KICK_BAND));
    let high = crate::bands::band(source, RATE, Some(1_500.0), None);
    let length = (STACK_SECONDS * RATE as f32) as usize;
    let mut out = Vec::new();
    for (lane, hits) in by_lane {
        let fewest = hits.iter().map(|h| h.0).min().unwrap_or(0);
        let band = if lane == Lane::Kick { &low } else { &high };
        let cuts: Vec<Vec<f32>> = hits
            .iter()
            .filter(|h| h.0 == fewest)
            .take(MAX_STACK)
            .filter_map(|&(_, t)| {
                let from = ((t * RATE as f32) as usize).saturating_sub(ALIGN);
                let to = from + length + 2 * ALIGN;
                (to <= band.len()).then(|| band[from..to].to_vec())
            })
            .collect();
        let Some(first) = cuts.first() else { continue };
        let anchor = &first[ALIGN..ALIGN + length];
        let aligned: Vec<&[f32]> = cuts
            .iter()
            .map(|cut| {
                // Each offset scored once, then the best taken.
                let best = (0..=2 * ALIGN)
                    .map(|at| (at, correlation(anchor, &cut[at..at + length])))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(ALIGN, |(at, _)| at);
                &cut[best..best + length]
            })
            .collect();
        let mut column = Vec::with_capacity(aligned.len());
        let samples = (0..length)
            .map(|i| {
                column.clear();
                column.extend(aligned.iter().map(|a| a[i]));
                median(&mut column)
            })
            .collect();
        out.push(Stacked {
            lane,
            samples,
            hits: aligned.len(),
        });
    }
    out
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fft_inverts_itself() {
        let mut re: Vec<f32> = (0..64).map(|i| (i as f32 * 0.3).sin()).collect();
        let original = re.clone();
        let mut im = vec![0.0; 64];
        fft(&mut re, &mut im, false);
        fft(&mut re, &mut im, true);
        for (a, b) in re.iter().zip(&original) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    /// ⛔ The split's own proof: a click train lands in the percussive half and
    /// a held sine in the harmonic one.
    #[test]
    fn a_hit_goes_percussive_and_a_held_note_harmonic() {
        let n = RATE as usize * 2;
        let tone: Vec<f32> = (0..n)
            .map(|i| 0.3 * (std::f32::consts::TAU * 220.0 * i as f32 / RATE as f32).sin())
            .collect();
        let mut clicks = vec![0.0f32; n];
        for at in (0..n - 64).step_by(RATE as usize / 4) {
            for k in 0..40 {
                clicks[at + k] = if k % 2 == 0 { 0.8 } else { -0.8 } * (1.0 - k as f32 / 40.0);
            }
        }
        let energy = |x: &[f32]| x.iter().map(|s| s * s).sum::<f32>();
        let (p, h) = hpss(&tone);
        assert!(
            energy(&h) > 20.0 * energy(&p),
            "a held tone came out percussive"
        );
        let (p, h) = hpss(&clicks);
        assert!(energy(&p) > 3.0 * energy(&h), "clicks came out harmonic");
    }

    #[test]
    fn a_stack_of_one_drum_under_changing_noise_keeps_the_drum() {
        // Eight identical kicks, each under different noise: the median keeps
        // the kick and loses the noise.
        //
        // ⚠ A kick at 60 Hz, inside the band a kick is stacked from
        // (`KICK_BAND`), and held to the stack of the same song without the
        // noise: the band's own filtering is not noise, and a hit outside the
        // band would leave nothing to compare.
        let hit: Vec<f32> = (0..2000)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                (-(i as f32) / 600.0).exp() * (std::f32::consts::TAU * 60.0 * t).sin()
            })
            .collect();
        let mut source = vec![0.0f32; RATE as usize * 8];
        let mut clean = vec![0.0f32; RATE as usize * 8];
        let mut hits = Vec::new();
        let mut seed = 7u32;
        for k in 0..8 {
            let at = (k as f32 + 0.5) * RATE as f32;
            for (i, h) in hit.iter().enumerate() {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5;
                source[at as usize + i] = h + 0.3 * noise;
                clean[at as usize + i] = *h;
            }
            hits.push(Hit {
                lane: Lane::Kick,
                seconds: at / RATE as f32,
                strength: 1.0,
            });
        }
        let reading = ReferenceReading {
            seconds: 8.0,
            bpm: 120.0,
            bpm_measured: true,
            time_sig_num: 4,
            time_sig_den: 4,
            beat_one: 0.0,
            swing: 0.5,
            swing_grid: SwingGrid::Sixteenth,
            bars: 4,
            key: None,
            chords: vec![],
            sections: vec![4],
            hits,
            bass: None,
            melody: None,
            counter: None,
            drums: vec![],
            vocal: false,
            percussive: vec![],
            harmonic: vec![],
        };
        let stacked = stack(&reading, &source);
        assert_eq!(stacked.len(), 1);
        let est = &stacked[0].samples;
        let truth = &stack(&reading, &clean)[0].samples;
        let power = truth.iter().map(|x| x * x).sum::<f32>() / truth.len() as f32;
        assert!(
            power > 0.01,
            "the kick did not survive its own band: {power}"
        );
        let err: f32 = truth
            .iter()
            .zip(est)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>()
            / truth.len() as f32;
        // ⛔ Held to ONE noisy cut in the same band, not to the full-band noise:
        // the band alone takes most of white noise away, so a bound on that
        // would pass with no median at all.
        let low = |x: &[f32]| crate::bands::band(x, RATE, None, Some(KICK_BAND));
        let (noisy_band, clean_band) = (low(&source), low(&clean));
        let at = (0.5 * RATE as f32) as usize;
        let one: f32 = noisy_band[at..at + truth.len()]
            .iter()
            .zip(&clean_band[at..at + truth.len()])
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>()
            / truth.len() as f32;
        // A median of eight takes the noise down about threefold.
        assert!(
            err < one / 2.0,
            "the stack kept the noise: {err} against one cut's {one}"
        );
    }
}
