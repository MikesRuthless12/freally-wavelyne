//! ⛔⛔ **THE CORPUS'S LOOPS** — drum beats, bass lines, arpeggios, chord rhythms, melodies and
//! odd-metre grooves, drawn from a seed, and every variant Doppel § 9 lists (transposed,
//! rotated, at double and half time, at another tempo, swung, humanised, re-voiced in
//! velocity, written twice, saved as format 0).
//!
//! ⛔ **"Unrelated" is the corpus's own rule, not the matcher's**: two loops are related when,
//! at some rotation and at the same, double or half scale, three quarters or more of their
//! onsets land on the very same step, key by key for drums ([`related`], Dice ≥ 0.75). Every
//! base is unrelated to every other, and every negative to every base. ⚠ Exact steps, no
//! tolerance: with a step either way allowed, any two busy grooves cover each other.

use super::det::Rng;

/// One note on the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ev {
    /// In sixteenths from the start.
    pub step: u32,
    /// In sixteenths.
    pub len: u32,
    /// MIDI key.
    pub key: u8,
    /// 1–127.
    pub vel: u8,
}

/// ⛔ **A loop.**
#[derive(Clone, Debug)]
pub struct Pattern {
    /// What it is ("drums", "bass", …).
    pub kind: &'static str,
    /// Grid units in a bar (16 sixteenths in 4/4, 12 in 3/4; twice that at double time).
    pub per_bar: u32,
    /// Grid units a sixteenth: 1, or 2 when written at half values (double time).
    pub unit: u32,
    /// How many bars.
    pub bars: u32,
    /// Its notes.
    pub notes: Vec<Ev>,
    /// Channel 10.
    pub drums: bool,
    /// Its tempo.
    pub bpm: f64,
}

impl Pattern {
    /// Its length in sixteenths.
    pub fn steps(&self) -> u32 {
        self.per_bar * self.bars
    }
}

/// The kinds a seed picks from.
const KINDS: [&str; 6] = ["drums", "bass", "arp", "chords", "melody", "waltz"];

/// ⛔ **Draw a loop.**
pub fn draw(rng: &mut Rng) -> Pattern {
    let kind = KINDS[usize::try_from(rng.int(0, 5)).unwrap_or(0)];
    let per_bar = if kind == "waltz" { 12 } else { 16 };
    let bars = u32::try_from(rng.int(1, 2)).unwrap_or(1);
    let steps = per_bar * bars;
    let bpm = rng.range(80.0, 160.0).round();
    let drums = kind == "drums" || (kind == "waltz" && rng.chance(0.5));
    let mut notes = Vec::new();
    let vel = |rng: &mut Rng| u8::try_from(rng.int(50, 120)).unwrap_or(100);
    if drums {
        let perc = [39_u8, 45, 50, 56, 75][usize::try_from(rng.int(0, 4)).unwrap_or(0)];
        for (key, low, high) in [
            (36_u8, 0.1, 0.25),
            (38, 0.06, 0.16),
            (42, 0.15, 0.45),
            (perc, 0.0, 0.12),
        ] {
            let density = rng.range(low, high);
            let mut any = false;
            for step in 0..steps {
                if rng.chance(density) {
                    notes.push(Ev {
                        step,
                        len: 1,
                        key,
                        vel: vel(rng),
                    });
                    any = true;
                }
            }
            if !any && key != perc {
                let step = u32::try_from(rng.int(0, i64::from(steps) - 1)).unwrap_or(0);
                notes.push(Ev {
                    step,
                    len: 1,
                    key,
                    vel: vel(rng),
                });
            }
        }
    } else {
        let density = rng.range(0.18, 0.45);
        let root = match kind {
            "bass" => rng.int(33, 45),
            "arp" | "chords" => rng.int(52, 64),
            _ => rng.int(60, 72),
        };
        let root = u8::try_from(root).unwrap_or(60);
        let scale = [0_u8, 2, 3, 5, 7, 8, 10, 12];
        let mut walk = 0_i64;
        let mut at = 0_usize;
        for step in 0..steps {
            if !rng.chance(density) {
                continue;
            }
            let len = u32::try_from(rng.int(1, 3)).unwrap_or(1);
            match kind {
                "chords" => {
                    for offset in [0_u8, 3, 7] {
                        notes.push(Ev {
                            step,
                            len,
                            key: root + offset,
                            vel: vel(rng),
                        });
                    }
                }
                "arp" => {
                    let tones = [0_u8, 4, 7, 12, 7, 4];
                    notes.push(Ev {
                        step,
                        len: 1,
                        key: root + tones[at % tones.len()],
                        vel: vel(rng),
                    });
                    at += 1;
                }
                _ => {
                    walk = (walk + rng.int(-2, 2)).clamp(0, 7);
                    let degree = scale[usize::try_from(walk).unwrap_or(0)];
                    notes.push(Ev {
                        step,
                        len,
                        key: root + degree,
                        vel: vel(rng),
                    });
                }
            }
        }
        if notes.len() < 4 {
            for step in [0, steps / 4, steps / 2 + 1, steps - 2] {
                notes.push(Ev {
                    step,
                    len: 1,
                    key: root,
                    vel: 100,
                });
            }
        }
    }
    notes.sort_by_key(|n| (n.step, n.key));
    notes.dedup_by_key(|n| (n.step, n.key));
    Pattern {
        kind,
        per_bar,
        bars,
        unit: 1,
        notes,
        drums,
        bpm,
    }
}

/// ⛔ **The lanes of a loop on the grid** — a mask per key, over `length` steps (tiled).
fn lanes(pattern: &Pattern, length: u32) -> Vec<(u8, u128)> {
    let steps = pattern.steps();
    let mut out: Vec<(u8, u128)> = Vec::new();
    for note in &pattern.notes {
        // ⚠ Pitched loops are one lane: their rhythm, whatever the keys.
        let key = if pattern.drums { note.key } else { 0 };
        let mut mask = 0_u128;
        let mut at = note.step % steps;
        while at < length {
            mask |= 1 << at;
            at += steps;
        }
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, m)) => *m |= mask,
            None => out.push((key, mask)),
        }
    }
    out
}

fn rotate(mask: u128, by: u32, length: u32) -> u128 {
    let by = by % length;
    let all = if length >= 128 {
        u128::MAX
    } else {
        (1_u128 << length) - 1
    };
    if by == 0 {
        return mask & all;
    }
    ((mask << by) | (mask >> (length - by))) & all
}

/// ⛔⛔ **WHETHER TWO LOOPS ARE RELATED** — the corpus's own definition (see the module note).
pub fn related(a: &Pattern, b: &Pattern) -> bool {
    if a.drums != b.drums {
        return false;
    }
    for (num, den) in [(1_u32, 1_u32), (2, 1), (1, 2)] {
        let b_steps = b.steps() * num;
        if !b_steps.is_multiple_of(den) {
            continue;
        }
        let b_steps = b_steps / den;
        let scaled = Pattern {
            notes: b
                .notes
                .iter()
                .filter(|n| (n.step * num) % den == 0)
                .map(|n| Ev {
                    step: n.step * num / den,
                    ..*n
                })
                .collect(),
            bars: 1,
            per_bar: b_steps,
            ..b.clone()
        };
        let length = a.steps().max(b_steps);
        if length > 128 || !length.is_multiple_of(a.steps()) || !length.is_multiple_of(b_steps) {
            continue;
        }
        let (la, lb) = (lanes(a, length), lanes(&scaled, length));
        let count = |lanes: &[(u8, u128)]| lanes.iter().map(|(_, m)| m.count_ones()).sum::<u32>();
        let (ca, cb) = (count(&la), count(&lb));
        if ca + cb == 0 {
            continue;
        }
        for by in 0..length {
            let mut matched = 0;
            for (key, ma) in &la {
                if let Some((_, mb)) = lb.iter().find(|(k, _)| k == key) {
                    matched += (ma & rotate(*mb, by, length)).count_ones();
                }
            }
            if 2 * matched * 100 >= 75 * (ca + cb) {
                return true;
            }
        }
    }
    false
}

/// How a loop is written out.
#[derive(Clone, Debug)]
pub struct Writing {
    /// Ticks per quarter.
    pub ppq: u16,
    /// 0 or 1.
    pub format: u16,
    /// Its tempo.
    pub bpm: f64,
    /// Each note's start moved by up to this many milliseconds, from this seed.
    pub jitter: Option<(f64, u64)>,
    /// Odd sixteenths pushed late by this share of a sixteenth.
    pub swing: f64,
    /// Velocities times this.
    pub velocity: f64,
}

impl Writing {
    /// How a base is written: format 1, 480 a quarter, its own tempo, played straight.
    pub fn plain(bpm: f64) -> Self {
        Self {
            ppq: 480,
            format: 1,
            bpm,
            jitter: None,
            swing: 0.0,
            velocity: 1.0,
        }
    }
}

fn varlen(out: &mut Vec<u8>, mut value: u32) {
    let mut bytes = vec![u8::try_from(value & 0x7F).unwrap_or(0)];
    value >>= 7;
    while value > 0 {
        bytes.push(u8::try_from(value & 0x7F).unwrap_or(0) | 0x80);
        value >>= 7;
    }
    bytes.reverse();
    out.extend_from_slice(&bytes);
}

fn chunk(out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(body);
}

/// ⛔ **A loop as a Standard MIDI File** — format 0 (one track) or 1 (a conductor and a part),
/// its End of Track on the last bar line.
pub fn smf(pattern: &Pattern, writing: &Writing) -> Vec<u8> {
    let ppq = u32::from(writing.ppq);
    // ⚠ Ticks per grid unit: a sixteenth, or a thirty-second at double time.
    let sixteenth = ppq / 4 / pattern.unit.max(1);
    let channel = if pattern.drums { 9_u8 } else { 0 };
    let mut jitter = writing.jitter.map(|(_, seed)| Rng::new(seed, 7));
    // Timed events: (tick, order, bytes) — order puts note-offs before note-ons on a tick.
    let mut events: Vec<(u32, u8, Vec<u8>)> = Vec::new();
    let micros = (60_000_000.0 / writing.bpm).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let micros = micros as u32;
    let m = micros.to_be_bytes();
    let tempo = vec![0xFF, 0x51, 0x03, m[1], m[2], m[3]];
    let metre = if pattern.per_bar / pattern.unit.max(1) == 12 {
        vec![0xFF, 0x58, 0x04, 3, 2, 24, 8]
    } else {
        vec![0xFF, 0x58, 0x04, 4, 2, 24, 8]
    };
    for note in &pattern.notes {
        let mut start = note.step * sixteenth;
        if pattern.unit == 1 && note.step % 2 == 1 && writing.swing > 0.0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let late = (writing.swing * f64::from(sixteenth)).round() as u32;
            start += late;
        }
        if let (Some(rng), Some((ms, _))) = (jitter.as_mut(), writing.jitter) {
            let ticks_per_ms = f64::from(ppq) * writing.bpm / 60_000.0;
            #[allow(clippy::cast_possible_truncation)]
            let moved = (rng.range(-ms, ms) * ticks_per_ms).round() as i64;
            start = u32::try_from((i64::from(start) + moved).max(0)).unwrap_or(0);
        }
        let end = start + (note.len * sixteenth).saturating_sub(1).max(1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let vel = (f64::from(note.vel) * writing.velocity)
            .round()
            .clamp(1.0, 127.0) as u8;
        events.push((start, 1, vec![0x90 | channel, note.key, vel]));
        events.push((end, 0, vec![0x80 | channel, note.key, 0]));
    }
    events.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let end_of_loop = pattern.steps() * sixteenth;
    let notes_body = |with_meta: bool| -> Vec<u8> {
        let mut body = Vec::new();
        if with_meta {
            body.push(0);
            body.extend_from_slice(&tempo);
            body.push(0);
            body.extend_from_slice(&metre);
        }
        let mut last = 0;
        for (tick, _, bytes) in &events {
            varlen(&mut body, tick - last);
            body.extend_from_slice(bytes);
            last = *tick;
        }
        varlen(&mut body, end_of_loop.saturating_sub(last));
        body.extend_from_slice(&[0xFF, 0x2F, 0x00]);
        body
    };
    let mut out = Vec::new();
    let tracks: u16 = if writing.format == 0 { 1 } else { 2 };
    let mut header = Vec::new();
    header.extend_from_slice(&writing.format.to_be_bytes());
    header.extend_from_slice(&tracks.to_be_bytes());
    header.extend_from_slice(&writing.ppq.to_be_bytes());
    chunk(&mut out, b"MThd", &header);
    if writing.format == 0 {
        chunk(&mut out, b"MTrk", &notes_body(true));
    } else {
        let mut conductor = vec![0];
        conductor.extend_from_slice(&tempo);
        conductor.push(0);
        conductor.extend_from_slice(&metre);
        varlen(&mut conductor, end_of_loop);
        conductor.extend_from_slice(&[0xFF, 0x2F, 0x00]);
        chunk(&mut out, b"MTrk", &conductor);
        chunk(&mut out, b"MTrk", &notes_body(false));
    }
    out
}

/// ⛔ **The loop turned `by` sixteenths** round itself.
pub fn rotated(pattern: &Pattern, by: u32) -> Pattern {
    let steps = pattern.steps();
    let mut out = pattern.clone();
    for note in &mut out.notes {
        note.step = (note.step + by) % steps;
    }
    out.notes.sort_by_key(|n| (n.step, n.key));
    out
}

/// ⛔ **The loop at DOUBLE time**: written in half its values (sixteenths become
/// thirty-seconds) and twice over, so it is still a loop of the same length.
pub fn double_time(pattern: &Pattern) -> Pattern {
    let steps = pattern.steps();
    let mut out = pattern.clone();
    out.unit = 2;
    out.per_bar *= 2;
    out.notes = (0..2)
        .flat_map(|copy| {
            pattern.notes.iter().map(move |n| Ev {
                step: n.step + copy * steps,
                ..*n
            })
        })
        .collect();
    out.notes.sort_by_key(|n| (n.step, n.key));
    out
}

/// ⛔ **The loop at HALF time**: every value doubled, so it lasts twice as many bars.
pub fn half_time(pattern: &Pattern) -> Pattern {
    let mut out = pattern.clone();
    for note in &mut out.notes {
        note.step *= 2;
        note.len *= 2;
    }
    out.bars *= 2;
    out
}

/// The loop written out `times` times.
pub fn repeated(pattern: &Pattern, times: u32) -> Pattern {
    let steps = pattern.steps();
    let mut out = pattern.clone();
    out.notes = (0..times)
        .flat_map(|t| {
            pattern.notes.iter().map(move |n| Ev {
                step: n.step + t * steps,
                ..*n
            })
        })
        .collect();
    out.bars *= times;
    out
}
