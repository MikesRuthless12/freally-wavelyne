//! ⛔⛔ **WHAT A MIDI LOOP IS, TO FIND SIMILAR** — rhythm first (TASK-484; Doppel's § 8.2).
//!
//! A loop is read with Wavelyne's own reader ([`crate::smf::read_song`]) and put on a
//! **step grid** of sixteenths **in beats, never seconds**, so a groove at 90 BPM and the same
//! groove at 140 are one rhythm. A loop written out twice is folded to the period it repeats
//! at. Drums (channel 10) keep a lane per kind of drum — a kick pattern is compared with a kick
//! pattern — and everything else is one lane.
//!
//! - **The notes' hash (tier 1).** BLAKE3 of every note as *(its place in 480ths of a beat, its
//!   key, its velocity in eighths, its channel)*, sorted: a loop saved again as format 0, at
//!   another resolution or another tempo hashes the same — *identical notes*.
//! - **The step grid.** Compared under every rotation (a loop started on another step is the
//!   same loop), with a step of tolerance either way, at the same scale and at double and half
//!   time — the edit distance as a share of the onsets that agree.
//! - **The gaps (IOI DTW).** The inter-onset intervals, divided by their median, aligned by
//!   dynamic time warping: what tells a swung or pushed copy from a different groove that
//!   happens to share a few steps.
//! - **The accents and the density.** How the velocities and the onsets per beat line up.

use crate::smf;

/// ⛔ Sixteenths per beat: the grid.
pub const STEPS_PER_BEAT: u32 = 4;

/// ⛔ **The longest grid** — eight bars of 4/4. A longer loop is compared on its opening.
pub const MAX_STEPS: usize = 128;

/// ⛔ A file bigger than this is not read (Doppel § 13: huge MIDI skipped with a reason).
pub const MAX_MIDI_BYTES: usize = 4 * 1_024 * 1_024;

/// ⛔ **A loop's bytes from disk, never more than [`MAX_MIDI_BYTES`]** — `None` for a file that
/// will not open or is bigger. ⚠ The read itself is bounded (488.2, R7-4): the scan's door and
/// the audition's (`src-tauri/src/similar.rs`) both come through here, so neither holds a
/// gigabyte named `.mid` whole, nor one that grew since anything looked at it.
#[must_use]
pub fn read_bounded(path: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_MIDI_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= MAX_MIDI_BYTES).then_some(bytes)
}

/// ⛔ What an onset one step from its partner counts for, against 1 for one on it: a pushed
/// note in a real file, but not the same as one on the beat.
const NEAR_CREDIT: f32 = 0.5;

/// ⛔ The grid's agreement below which a loop is not the same rhythm whatever else agrees.
const GRID_GATE: f32 = 0.8;

/// The General MIDI drum channel, counted from 0.
const DRUMS: u8 = 9;

/// ⛔ **One lane of a grid**: which onsets it has and how hard each is played.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lane {
    /// The kind of drum, or `0` for a pitched lane.
    pub class: u8,
    /// Bit `n` set: an onset on step `n`.
    pub mask: u128,
    /// The loudest velocity on each step (0 where there is none).
    pub velocity: Vec<u8>,
}

/// ⛔⛔ **A LOOP'S PRINT.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MidiPrint {
    /// BLAKE3 of the file's bytes.
    pub file_hash: [u8; 32],
    /// BLAKE3 of its notes, normalised (see the module note).
    pub notes_hash: [u8; 32],
    /// The period's length in steps.
    pub steps: u16,
    /// The lanes, one when pitched; a lane per drum kind when it is drums.
    pub lanes: Vec<Lane>,
    /// All the lanes together.
    pub merged: u128,
    /// The lowest key on each onset of the period, in step order (for a transposition).
    pub keys: Vec<u8>,
    /// Whether it plays on channel 10.
    pub drums: bool,
    /// Its first tempo, in BPM.
    pub bpm: f32,
    /// ⛔ **The same lanes at thirty-seconds** (`2 × steps` long), kept only for a loop with
    /// onsets between the sixteenths — what a groove written at double time is. ⚠ The
    /// sixteenth grid rounds those onsets onto their neighbours, and the double-time comparison
    /// reads this instead, so nothing is rounded away. Empty otherwise.
    pub fine: Vec<Lane>,
}

/// ⛔ **Why a loop has no print.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// Not a Standard MIDI File this reader takes, or too big.
    Unreadable,
    /// It has no notes.
    Empty,
}

/// ⛔⛔ **READ A LOOP'S PRINT** from its bytes.
///
/// # Errors
/// [`Unread`] — why there is none.
pub fn print_bytes(bytes: &[u8]) -> Result<MidiPrint, Unread> {
    if bytes.len() > MAX_MIDI_BYTES {
        return Err(Unread::Unreadable);
    }
    let song = smf::read_song(bytes).map_err(|_| Unread::Unreadable)?;
    let tpq = u64::from(song.ticks_per_quarter.max(1));
    let mut notes: Vec<smf::TickNote> = song
        .tracks
        .iter()
        .flat_map(|track| track.notes.iter().copied())
        .collect();
    if notes.is_empty() {
        return Err(Unread::Empty);
    }
    notes.sort_by_key(|note| (note.start_tick, note.key, note.channel));

    // ⛔ The notes' hash, in 480ths of a beat whatever the file's own resolution.
    let mut hasher = blake3::Hasher::new();
    for note in &notes {
        let place = (note.start_tick * 480 + tpq / 2) / tpq;
        hasher.update(&place.to_le_bytes());
        hasher.update(&[note.key, note.velocity / 8, note.channel]);
    }
    let notes_hash = *hasher.finalize().as_bytes();

    let per_bar = song
        .metres
        .first()
        .map_or(16, |metre| {
            u32::from(metre.numerator.max(1)) * 16 / u32::from(metre.denominator.max(1))
        })
        .clamp(4, 32) as usize;
    // ⚠ Counted from where the last onset IS, not where it rounds to: a thirty-second just
    // before the bar line rounds onto the next bar's downbeat, which is the first step again.
    let floor_of =
        |tick: u64| usize::try_from(tick * u64::from(STEPS_PER_BEAT) / tpq).unwrap_or(usize::MAX);
    let last_step = notes
        .iter()
        .map(|n| floor_of(n.start_tick))
        .max()
        .unwrap_or(0);
    // ⛔ **Whole bars**: the bar the last onset is in, or every bar the file spans in full — never
    // a bar made by a note's tail running past the line (the first measurement: a rotated or
    // repeated loop whose last note rang over the end read a bar longer, and matched nothing).
    let bars = (last_step / per_bar + 1)
        .max(floor_of(song.end_tick) / per_bar)
        .max(1);
    let total = (bars * per_bar)
        .min(MAX_STEPS - MAX_STEPS % per_bar)
        .max(per_bar);

    let drums = notes.iter().all(|note| note.channel == DRUMS);
    let (mut lanes, lowest) = lay(&notes, tpq, STEPS_PER_BEAT, total, drums);

    // ⛔ Folded to the period it repeats at.
    let period = period_of(&lanes, total, per_bar);
    fold(&mut lanes, period);
    let merged = lanes.iter().fold(0, |all, lane| all | lane.mask);
    let keys = (0..period)
        .filter(|step| merged >> step & 1 == 1)
        .map(|step| lowest[step])
        .collect();

    // ⛔ The thirty-second grid, for a loop with onsets between the sixteenths (a quarter of
    // a sixteenth or more off it — swing and a human hand are less).
    let between = notes.iter().any(|note| {
        let rest = (note.start_tick * u64::from(STEPS_PER_BEAT)) % tpq;
        rest * 4 > tpq && rest * 4 < 3 * tpq
    });
    let fine = if between && 2 * total <= MAX_STEPS {
        let (mut fine, _) = lay(&notes, tpq, 2 * STEPS_PER_BEAT, 2 * total, drums);
        fold(&mut fine, 2 * period);
        fine
    } else {
        Vec::new()
    };
    let bpm = song.tempo.first().map_or(120.0, smf::TempoChange::bpm);
    #[allow(clippy::cast_possible_truncation)]
    Ok(MidiPrint {
        file_hash: *blake3::hash(bytes).as_bytes(),
        notes_hash,
        steps: u16::try_from(period).unwrap_or(u16::MAX),
        lanes,
        merged,
        keys,
        drums,
        bpm: bpm as f32,
        fine,
    })
}

/// ⛔ **The notes laid on a grid** of `per_beat` steps a beat, `total` long — a lane per kind
/// of drum (one lane when pitched) — and the lowest key on each step.
fn lay(
    notes: &[smf::TickNote],
    tpq: u64,
    per_beat: u32,
    total: usize,
    drums: bool,
) -> (Vec<Lane>, Vec<u8>) {
    let mut lanes: Vec<Lane> = Vec::new();
    let mut lowest = vec![u8::MAX; total];
    for note in notes {
        // ⚠ An onset past the grid's end wraps onto it: the loop repeats.
        let step = usize::try_from((note.start_tick * u64::from(per_beat) + tpq / 2) / tpq)
            .unwrap_or(0)
            % total;
        let class = if drums { drum_class(note.key) } else { 0 };
        let at = if let Some(at) = lanes.iter().position(|lane| lane.class == class) {
            at
        } else {
            lanes.push(Lane {
                class,
                mask: 0,
                velocity: vec![0; total],
            });
            lanes.len() - 1
        };
        let lane = &mut lanes[at];
        lane.mask |= 1 << step;
        lane.velocity[step] = lane.velocity[step].max(note.velocity);
        lowest[step] = lowest[step].min(note.key);
    }
    lanes.sort_by_key(|lane| lane.class);
    (lanes, lowest)
}

/// The lanes cut to one `period`, and any left empty dropped.
fn fold(lanes: &mut Vec<Lane>, period: usize) {
    for lane in lanes.iter_mut() {
        lane.mask &= mask_of(period);
        lane.velocity.truncate(period);
    }
    lanes.retain(|lane| lane.mask != 0);
}

/// ⛔ **The kind of drum a key is** — General MIDI's kit in six groups.
fn drum_class(key: u8) -> u8 {
    match key {
        35 | 36 => 1,                          // kicks
        37..=40 => 2,                          // snares, side stick, claps
        42 | 44 | 46 => 3,                     // hi-hats
        41 | 43 | 45 | 47 | 48 | 50 => 4,      // toms
        49 | 51 | 52 | 53 | 55 | 57 | 59 => 5, // cymbals
        _ => 6,                                // everything else
    }
}

/// The low `steps` bits set.
fn mask_of(steps: usize) -> u128 {
    if steps >= 128 {
        u128::MAX
    } else {
        (1_u128 << steps) - 1
    }
}

/// ⛔ **The shortest whole number of bars the grid repeats at** (every lane, onset for onset).
fn period_of(lanes: &[Lane], total: usize, per_bar: usize) -> usize {
    let bars = total / per_bar;
    for count in 1..bars {
        if !bars.is_multiple_of(count) {
            continue;
        }
        let period = count * per_bar;
        let repeats = lanes.iter().all(|lane| {
            let first = lane.mask & mask_of(period);
            (1..bars / count).all(|n| (lane.mask >> (n * period)) & mask_of(period) == first)
        });
        if repeats {
            return period;
        }
    }
    total
}

/// `mask` (of `steps` steps) turned `by` steps later, round the loop.
fn rotate(mask: u128, by: usize, steps: usize) -> u128 {
    let by = by % steps;
    if by == 0 {
        return mask;
    }
    ((mask << by) | (mask >> (steps - by))) & mask_of(steps)
}

/// ⛔ **A grid at another scale**: each onset's step times `num / den`.
fn scaled(lane: &Lane, steps: usize, num: usize, den: usize) -> Option<(Lane, usize)> {
    let length = steps * num / den;
    if length == 0 || length > MAX_STEPS || !(steps * num).is_multiple_of(den) {
        return None;
    }
    let mut out = Lane {
        class: lane.class,
        mask: 0,
        velocity: vec![0; length],
    };
    for step in 0..steps {
        if lane.mask >> step & 1 == 1 {
            if !(step * num).is_multiple_of(den) {
                return None;
            }
            let to = step * num / den;
            out.mask |= 1 << to;
            out.velocity[to] = out.velocity[to].max(lane.velocity[step]);
        }
    }
    Some((out, length))
}

/// A grid tiled to `length` steps.
fn tiled(lane: &Lane, steps: usize, length: usize) -> Lane {
    let mut out = Lane {
        class: lane.class,
        mask: 0,
        velocity: vec![0; length],
    };
    for step in 0..length {
        let from = step % steps;
        if lane.mask >> from & 1 == 1 {
            out.mask |= 1 << step;
            out.velocity[step] = lane.velocity[from];
        }
    }
    out
}

/// ⛔⛔ **HOW TWO LOOPS COMPARE** — what [`compare`] measured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rhythm {
    /// 0…1: the weighted similarity (grid 0.45, gaps 0.25, density 0.15, accents 0.15), less
    /// 0.03 at double or half time.
    pub score: f32,
    /// The onsets that agree, and how many the reference has.
    pub matched: u16,
    /// The reference's onsets.
    pub onsets: u16,
    /// How many steps the candidate is turned against the reference.
    pub rotated: u16,
    /// `2` at double time, `-2` at half time, `1` at the same.
    pub scale: i8,
    /// Every key moved by the same number of semitones (`Some(0)`: the same keys).
    pub transposed: Option<i8>,
}

/// ⛔⛔ **COMPARE TWO LOOPS' RHYTHMS** — the best of every rotation and of three scales.
#[must_use]
pub fn compare(reference: &MidiPrint, candidate: &MidiPrint) -> Rhythm {
    let mut best = Rhythm::default();
    // ⚠ A candidate whose steps must be doubled to line up was written in half the values —
    // it is the groove at DOUBLE time; one whose steps must be halved is at HALF time.
    for (num, den, scale) in [(1, 1, 1_i8), (2, 1, 2), (1, 2, -2)] {
        if let Some(found) = compare_at(reference, candidate, num, den) {
            let found = Rhythm {
                score: found.score - if scale == 1 { 0.0 } else { 0.03 },
                scale,
                ..found
            };
            if found.score > best.score {
                best = found;
            }
        }
    }
    best
}

/// One scale of [`compare`]: the candidate's steps times `num / den`.
fn compare_at(
    reference: &MidiPrint,
    candidate: &MidiPrint,
    num: usize,
    den: usize,
) -> Option<Rhythm> {
    let (a_steps, b_steps) = (usize::from(reference.steps), usize::from(candidate.steps));
    if a_steps == 0 || b_steps == 0 {
        return None;
    }
    // ⛔ At double time a loop with a thirty-second grid is read on it, as it is.
    let scaled_lanes: Vec<(Lane, usize)> = if num == 2 && den == 1 && !candidate.fine.is_empty() {
        candidate
            .fine
            .iter()
            .map(|lane| (lane.clone(), 2 * b_steps))
            .collect()
    } else {
        candidate
            .lanes
            .iter()
            .map(|lane| scaled(lane, b_steps, num, den))
            .collect::<Option<_>>()?
    };
    let b_len = scaled_lanes.first().map(|(_, len)| *len)?;
    // ⚠ Brought to one length: the shorter tiled, when one divides the other.
    let length = a_steps.max(b_len);
    if length > MAX_STEPS || length % a_steps != 0 || length % b_len != 0 {
        return None;
    }
    let a_lanes: Vec<Lane> = reference
        .lanes
        .iter()
        .map(|l| tiled(l, a_steps, length))
        .collect();
    let b_lanes: Vec<Lane> = scaled_lanes
        .iter()
        .map(|(l, len)| tiled(l, *len, length))
        .collect();
    // ⚠ The lanes both loops have, paired once: a kick is compared with a kick.
    let pairs: Vec<(u128, u128)> = a_lanes
        .iter()
        .filter_map(|a| {
            b_lanes
                .iter()
                .find(|b| b.class == a.class)
                .map(|b| (a.mask, b.mask))
        })
        .collect();
    let a_count: u32 = a_lanes.iter().map(|l| l.mask.count_ones()).sum();
    let b_count: u32 = b_lanes.iter().map(|l| l.mask.count_ones()).sum();
    if a_count == 0 || b_count == 0 {
        return None;
    }

    // ⛔ The best rotation of the whole kit at once: every lane turned together.
    let mut best = (0.0_f32, 0_usize);
    for by in 0..length {
        let mut matched = 0.0_f32;
        for &(a, b) in &pairs {
            let turned = rotate(b, by, length);
            let exact = a & turned;
            // ⛔ **A step of tolerance only between onsets left over** — an onset of each that
            // found no exact partner. Counting every neighbour of every onset made any two busy
            // grooves cover each other.
            let (a_left, b_left) = (a & !exact, turned & !exact);
            let beside = rotate(b_left, 1, length) | rotate(b_left, length - 1, length);
            let near = (a_left & beside).count_ones().min(b_left.count_ones());
            #[allow(clippy::cast_precision_loss)]
            {
                matched += exact.count_ones() as f32 + NEAR_CREDIT * near as f32;
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let dice = 2.0 * matched / (a_count + b_count) as f32;
        if dice > best.0 + 1e-6 {
            best = (dice, by);
        }
    }
    let (dice, by) = best;

    // ⛔ **A grid that agrees on under four in five of its onsets is not the same rhythm**, and
    // its gaps, density and accents are not read: they could only lift a score that is not a
    // match. ▶ The first measurement: two sparse loops agreeing on two thirds of their onsets
    // were lifted to 82 by the rest and shown as the same rhythm.
    let score = if dice < GRID_GATE {
        0.45 * dice
    } else {
        let a_all = a_lanes.iter().fold(0, |m, l| m | l.mask);
        let b_all = rotate(b_lanes.iter().fold(0, |m, l| m | l.mask), by, length);
        let gaps = gaps_similarity(a_all, b_all, length);
        let density = density_similarity(a_all, b_all, length);
        let a_vel = velocities(&a_lanes, length, 0);
        let b_vel = velocities(&b_lanes, length, by);
        let accents = correlation(&a_vel, &b_vel).max(0.0);
        0.45 * dice.min(1.0) + 0.25 * gaps + 0.15 * density + 0.15 * accents
    };

    // ⚠ Said of the reference's own onsets, not of the copies it was tiled to.
    let tiles = u32::try_from(length / a_steps).unwrap_or(1).max(1);
    let onsets = a_count / tiles;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let matched = (dice.min(1.0) * onsets as f32).round() as u16;
    // ⛔ **Every rotation that lines the grids up exactly is tried for the keys**: a groove
    // that repeats inside its bar (3-3-2, twice) lines up at two turns, and only one of them
    // puts each note on its own.
    let mut rotated = by;
    let mut transposed = None;
    if num == den && a_steps == b_steps && reference.keys.len() == candidate.keys.len() {
        for turn in 0..a_steps {
            // ⚠ `None` for a turn that does not line the grids up exactly.
            if let Some(interval) = transposition(reference, candidate, turn) {
                transposed = Some(interval);
                rotated = turn;
                break;
            }
        }
    }
    Some(Rhythm {
        score,
        matched,
        onsets: u16::try_from(onsets).unwrap_or(u16::MAX),
        rotated: u16::try_from(rotated).unwrap_or(0),
        scale: 1,
        transposed,
    })
}

/// The loudest velocity on each step of all lanes, the grid turned `by`.
fn velocities(lanes: &[Lane], length: usize, by: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; length];
    for lane in lanes {
        for (step, velocity) in lane.velocity.iter().enumerate().take(length) {
            let to = (step + by) % length;
            out[to] = out[to].max(f32::from(*velocity));
        }
    }
    out
}

/// ⛔ **The gaps, compared**: inter-onset intervals over their median, aligned by DTW.
fn gaps_similarity(a: u128, b: u128, length: usize) -> f32 {
    let (ga, gb) = (gaps_of(a, length), gaps_of(b, length));
    if ga.is_empty() || gb.is_empty() {
        return 0.0;
    }
    let distance = dtw(&ga, &gb);
    1.0 / (1.0 + distance)
}

/// The gaps between a grid's onsets, round the loop, over their median.
fn gaps_of(mask: u128, length: usize) -> Vec<f32> {
    let onsets: Vec<usize> = (0..length).filter(|s| mask >> s & 1 == 1).collect();
    if onsets.is_empty() {
        return Vec::new();
    }
    let mut gaps: Vec<f32> = onsets
        .iter()
        .enumerate()
        .map(|(at, step)| {
            let next = onsets.get(at + 1).copied().unwrap_or(onsets[0] + length);
            #[allow(clippy::cast_precision_loss)]
            let gap = (next - step) as f32;
            gap
        })
        .collect();
    let mut sorted = gaps.clone();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[sorted.len() / 2].max(1.0);
    for gap in &mut gaps {
        *gap /= median;
    }
    gaps
}

/// ⛔ **Dynamic time warping**, the mean cost along the best path.
fn dtw(a: &[f32], b: &[f32]) -> f32 {
    let (n, m) = (a.len(), b.len());
    let mut cost = vec![f32::INFINITY; (n + 1) * (m + 1)];
    let mut steps = vec![0_u32; (n + 1) * (m + 1)];
    cost[0] = 0.0;
    for i in 1..=n {
        for j in 1..=m {
            let here = (a[i - 1] - b[j - 1]).abs();
            let options = [
                (
                    cost[(i - 1) * (m + 1) + j - 1],
                    steps[(i - 1) * (m + 1) + j - 1],
                ),
                (cost[(i - 1) * (m + 1) + j], steps[(i - 1) * (m + 1) + j]),
                (cost[i * (m + 1) + j - 1], steps[i * (m + 1) + j - 1]),
            ];
            let (prev, count) = options
                .iter()
                .copied()
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .unwrap_or((f32::INFINITY, 0));
            cost[i * (m + 1) + j] = prev + here;
            steps[i * (m + 1) + j] = count + 1;
        }
    }
    let total = cost[n * (m + 1) + m];
    let count = steps[n * (m + 1) + m].max(1);
    #[allow(clippy::cast_precision_loss)]
    let mean = total / count as f32;
    mean
}

/// ⛔ **Onsets per beat, compared** (a correlation of the two counts).
fn density_similarity(a: u128, b: u128, length: usize) -> f32 {
    let per = STEPS_PER_BEAT as usize;
    let beats = length.div_ceil(per);
    let count = |mask: u128| -> Vec<f32> {
        (0..beats)
            .map(|beat| {
                #[allow(clippy::cast_precision_loss)]
                let n = (beat * per..((beat + 1) * per).min(length))
                    .filter(|s| mask >> s & 1 == 1)
                    .count() as f32;
                n
            })
            .collect()
    };
    let (ca, cb) = (count(a), count(b));
    if ca == cb {
        return 1.0;
    }
    correlation(&ca, &cb).max(0.0)
}

/// Pearson's correlation of two equal-length series (0 when either is flat).
fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = n as f32;
    let (ma, mb) = (
        a[..n].iter().sum::<f32>() / count,
        b[..n].iter().sum::<f32>() / count,
    );
    let (mut ab, mut aa, mut bb) = (0.0_f32, 0.0_f32, 0.0_f32);
    for i in 0..n {
        let (x, y) = (a[i] - ma, b[i] - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa <= f32::EPSILON || bb <= f32::EPSILON {
        return if aa <= f32::EPSILON && bb <= f32::EPSILON {
            1.0
        } else {
            0.0
        };
    }
    ab / (aa * bb).sqrt()
}

/// ⛔ **The same keys moved by one interval**, when the candidate (turned `by`) plays every
/// onset of the reference.
fn transposition(reference: &MidiPrint, candidate: &MidiPrint, by: usize) -> Option<i8> {
    let length = usize::from(reference.steps);
    if candidate.merged.count_ones() != reference.merged.count_ones() {
        return None;
    }
    let turned = rotate(candidate.merged, by, length);
    if turned != reference.merged {
        return None;
    }
    // ⚠ The candidate's keys in its own step order, then turned to the reference's.
    let steps_b: Vec<usize> = (0..length)
        .filter(|s| candidate.merged >> s & 1 == 1)
        .collect();
    let mut placed: Vec<(usize, u8)> = steps_b
        .iter()
        .zip(&candidate.keys)
        .map(|(step, key)| ((step + by) % length, *key))
        .collect();
    placed.sort_by_key(|(step, _)| *step);
    let mut interval = None;
    for ((_, key_b), key_a) in placed.iter().zip(&reference.keys) {
        let moved = i16::from(*key_b) - i16::from(*key_a);
        match interval {
            None => interval = Some(moved),
            Some(seen) if seen != moved => return None,
            Some(_) => {}
        }
    }
    interval.and_then(|moved| i8::try_from(moved).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-track loop at `bpm`, notes as `(sixteenth, key)`, each a sixteenth long — so the
    /// file ends where its last note does.
    fn smf_of(notes: &[(u64, u8)], bpm: f64, ppq: u16) -> Vec<u8> {
        let tick = u64::from(ppq) / 4;
        smf::write(&smf::OutSong {
            ppq,
            tempo: vec![(0, bpm)],
            time_sig: vec![(0, 4, 4)],
            tracks: vec![smf::OutTrack {
                name: "loop".to_owned(),
                notes: notes
                    .iter()
                    .map(|&(step, key)| smf::OutNote {
                        start_tick: step * tick,
                        length_ticks: tick,
                        pitch: key,
                        velocity: 100,
                    })
                    .collect(),
            }],
        })
    }

    const GROOVE: [(u64, u8); 6] = [(0, 60), (3, 62), (6, 64), (8, 60), (11, 67), (14, 65)];

    #[test]
    fn a_loop_written_twice_folds_to_one_bar() {
        let mut twice = GROOVE.to_vec();
        twice.extend(GROOVE.iter().map(|(s, k)| (s + 16, *k)));
        let one = print_bytes(&smf_of(&GROOVE, 120.0, 480)).unwrap();
        let two = print_bytes(&smf_of(&twice, 120.0, 480)).unwrap();
        assert_eq!(one.steps, 16);
        assert_eq!(two.steps, 16, "the repeat was not folded");
    }

    #[test]
    fn the_same_notes_at_another_tempo_and_resolution_hash_the_same() {
        let a = print_bytes(&smf_of(&GROOVE, 90.0, 480)).unwrap();
        let b = print_bytes(&smf_of(&GROOVE, 140.0, 960)).unwrap();
        assert_eq!(a.notes_hash, b.notes_hash);
        assert_ne!(a.file_hash, b.file_hash);
    }

    #[test]
    fn a_transposed_and_rotated_loop_is_the_same_rhythm() {
        let moved: Vec<(u64, u8)> = GROOVE.iter().map(|(s, k)| ((s + 5) % 16, k + 3)).collect();
        let a = print_bytes(&smf_of(&GROOVE, 120.0, 480)).unwrap();
        // ⚠ Its last onset is step 15, so it is one bar long too.
        let b = print_bytes(&smf_of(&moved, 120.0, 480)).unwrap();
        let rhythm = compare(&a, &b);
        assert!(rhythm.score > 0.97, "{rhythm:?}");
        assert_eq!(rhythm.transposed, Some(3));
        assert_eq!(rhythm.matched, 6);
    }

    #[test]
    fn the_same_groove_at_double_time_is_found_and_said() {
        let doubled: Vec<(u64, u8)> = GROOVE.iter().map(|(s, k)| (s * 2, *k)).collect();
        let a = print_bytes(&smf_of(&GROOVE, 120.0, 480)).unwrap();
        let b = print_bytes(&smf_of(&doubled, 120.0, 480)).unwrap();
        let rhythm = compare(&a, &b);
        assert!(rhythm.score > 0.9, "{rhythm:?}");
        assert_eq!(rhythm.scale, -2, "the doubled values are half time");
    }

    #[test]
    fn a_groove_at_double_time_on_thirty_seconds_loses_nothing_to_the_grid() {
        // ⛔ Written in half its values (sixteenths become thirty-seconds) and twice over:
        // half its onsets fall between two sixteenths, which the coarse grid rounds away.
        let tick = 480 / 8;
        let notes: Vec<smf::OutNote> = (0..2)
            .flat_map(|copy| {
                GROOVE.iter().map(move |&(step, key)| smf::OutNote {
                    start_tick: (step + copy * 16) * tick,
                    length_ticks: tick,
                    pitch: key,
                    velocity: 100,
                })
            })
            .collect();
        let doubled = smf::write(&smf::OutSong {
            ppq: 480,
            tempo: vec![(0, 120.0)],
            time_sig: vec![(0, 4, 4)],
            tracks: vec![smf::OutTrack {
                name: "double".to_owned(),
                notes,
            }],
        });
        let a = print_bytes(&smf_of(&GROOVE, 120.0, 480)).unwrap();
        let b = print_bytes(&doubled).unwrap();
        assert!(
            !b.fine.is_empty(),
            "no thirty-second grid for a loop on thirty-seconds"
        );
        let rhythm = compare(&a, &b);
        assert_eq!(rhythm.scale, 2, "{rhythm:?}");
        assert_eq!(rhythm.matched, 6, "an onset was rounded away: {rhythm:?}");
        assert!(rhythm.score > 0.94, "{rhythm:?}");
        // ⚠ And a loop on sixteenths carries no second grid.
        assert!(a.fine.is_empty());
    }

    #[test]
    fn a_different_groove_is_not_the_same_rhythm() {
        let other: [(u64, u8); 6] = [(0, 60), (1, 60), (2, 60), (4, 60), (9, 60), (10, 60)];
        let a = print_bytes(&smf_of(&GROOVE, 120.0, 480)).unwrap();
        let b = print_bytes(&smf_of(&other, 120.0, 480)).unwrap();
        assert!(compare(&a, &b).score < 0.8, "{:?}", compare(&a, &b));
    }

    #[test]
    fn an_empty_or_broken_file_says_why() {
        assert_eq!(print_bytes(b"not a midi file"), Err(Unread::Unreadable));
        let empty = smf::write(&smf::OutSong {
            ppq: 480,
            tempo: vec![(0, 120.0)],
            time_sig: vec![],
            tracks: vec![smf::OutTrack {
                name: "empty".to_owned(),
                notes: vec![],
            }],
        });
        assert_eq!(print_bytes(&empty), Err(Unread::Empty));
    }
}
