//! ⛔⛔ **THE PIANO REFERENCE, MEASURED AGAIN ON VCSL** (the legal register's
//! flag *MIDI Master's tuning constants*, re-measured 2026-12-05).
//!
//! `piano.rs`'s acoustic voice and the preset generator's piano damping were
//! fitted in September and October 2026 to recorded pianos from another DAW's
//! bundled library, which the owner's rules forbid in any statistic. The
//! owner chose the replacement (2026-12-04: *"use VCSL's pianos"*): the
//! **Versilian Community Sample Library**, **CC0**, its two grands and two
//! uprights. This prints the same figures the old comments quote, so each
//! constant is either confirmed by VCSL or re-set to it.
//!
//! ⛔ **Nothing from VCSL is in this repository.** The recordings are read at
//! development time from `FREALLY_REFERENCES` (`<it>/VCSL/Chordophones/Zithers/
//! …`, a folder outside every repository); the test is `#[ignore]`d and returns
//! silently when the folder is absent. Only the measured numbers cross into
//! the code. `scripts/reference-audio.test.mjs` holds that no reference
//! recording is ever tracked.
//!
//! Run: `FREALLY_REFERENCES=<folder> cargo test -p synth --test
//! reference_piano -- --ignored --nocapture`

use std::path::{Path, PathBuf};

use synth::fft::fft_inplace;
use synth::piano::{PianoKind, PianoParams, PianoVoice};
use synth::rng::Rng;

/// A mono buffer and its rate, from a PCM or float WAV.
fn wav(path: &Path) -> Option<(Vec<f32>, f32)> {
    let b = std::fs::read(path).ok()?;
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut fmt, mut channels, mut rate, mut bits) = (0u16, 0usize, 0u32, 0u16);
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes(b[i + 4..i + 8].try_into().ok()?) as usize;
        let body = &b[i + 8..(i + 8 + len).min(b.len())];
        if id == b"fmt " {
            fmt = u16::from_le_bytes(body[0..2].try_into().ok()?);
            channels = usize::from(u16::from_le_bytes(body[2..4].try_into().ok()?));
            rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
            bits = u16::from_le_bytes(body[14..16].try_into().ok()?);
            if fmt == 0xFFFE && body.len() >= 26 {
                fmt = u16::from_le_bytes(body[24..26].try_into().ok()?);
            }
        } else if id == b"data" {
            let width = usize::from(bits / 8);
            let frame = width * channels;
            if frame == 0 {
                return None;
            }
            let mut out = Vec::with_capacity(body.len() / frame);
            for f in body.chunks_exact(frame) {
                let mut sum = 0.0f32;
                for c in f.chunks_exact(width) {
                    #[allow(clippy::cast_precision_loss)]
                    let v = match (fmt, bits) {
                        (1, 16) => f32::from(i16::from_le_bytes([c[0], c[1]])) / 32_768.0,
                        (1, 24) => {
                            (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0
                        }
                        (1, 32) => {
                            i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2_147_483_648.0
                        }
                        (3, 32) => f32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                        _ => return None,
                    };
                    sum += v;
                }
                #[allow(clippy::cast_precision_loss)]
                out.push(sum / channels as f32);
            }
            #[allow(clippy::cast_precision_loss)]
            return Some((out, rate as f32));
        }
        i += 8 + len + (len & 1);
    }
    None
}

/// MIDI note from a name such as `C4`, `A#0`, `A-1` (C4 = 60).
fn midi_of(name: &str) -> Option<i32> {
    let b = name.as_bytes();
    let base = match b.first()? {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let (sharp, rest) = if b.get(1) == Some(&b'#') {
        (1, &name[2..])
    } else {
        (0, &name[1..])
    };
    let octave: i32 = rest.parse().ok()?;
    Some(12 * (octave + 1) + base + sharp)
}

fn hz(midi: i32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let m = midi as f32;
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

/// One reference note: which piano, its MIDI note (corrected to the pitch it
/// plays), its layer (1 = softest present), the file.
struct Note {
    piano: &'static str,
    midi: i32,
    layer: u8,
    path: PathBuf,
}

/// A file name's note (`C4`, `A#0`, `A-1`) and velocity layer (`vl2`, `v3`),
/// wherever they sit among its `_`-separated parts.
fn note_and_layer(file: &str) -> Option<(String, u8)> {
    let stem = file
        .strip_suffix(".wav")
        .or_else(|| file.strip_suffix(".WAV"))?;
    let parts: Vec<&str> = stem.split('_').collect();
    let note = parts.iter().find(|p| midi_of(p).is_some())?;
    let layer = parts.iter().find_map(|p| {
        let digits = p.strip_prefix("vl").or_else(|| p.strip_prefix('v'))?;
        digits.parse::<u8>().ok()
    })?;
    Some(((*note).to_owned(), layer))
}

/// Every sustain-phase note of VCSL's pianos: each `Grand Piano, …` and
/// `Upright Piano, …` folder (not the legacy sets), its no-pedal or sustain
/// samples. ⚠ Found by kind, never by name: the folders are named for their
/// makers, and no maker's name is written here.
fn notes(root: &Path) -> Vec<Note> {
    let z = root.join("VCSL").join("Chordophones").join("Zithers");
    let Ok(dirs) = std::fs::read_dir(&z) else {
        return Vec::new();
    };
    let mut sets: Vec<(String, PathBuf)> = dirs
        .filter_map(Result::ok)
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(n, _)| {
            (n.starts_with("Grand Piano") || n.starts_with("Upright Piano"))
                && !n.contains("Legacy")
        })
        .collect();
    sets.sort();
    let (mut grands, mut uprights) = (0, 0);
    let mut out = Vec::new();
    for (name, dir) in sets {
        let piano: &'static str = if name.starts_with("Grand") {
            grands += 1;
            if grands == 1 {
                "grand-1"
            } else {
                "grand-2"
            }
        } else {
            uprights += 1;
            if uprights == 1 {
                "upright-1"
            } else {
                "upright-2"
            }
        };
        // The no-pedal samples where a set has them, else its sustains.
        let sub = ["NoSus", "Sustains"]
            .iter()
            .map(|s| dir.join(s))
            .find(|d| d.is_dir());
        let Some(sub) = sub else { continue };
        let Ok(entries) = std::fs::read_dir(&sub) else {
            continue;
        };
        let mut found: Vec<(i32, u8, PathBuf)> = Vec::new();
        for e in entries.filter_map(Result::ok) {
            let file = e.file_name().to_string_lossy().into_owned();
            if let Some((note, layer)) = note_and_layer(&file) {
                if let Some(m) = midi_of(&note) {
                    found.push((m, layer, e.path()));
                }
            }
        }
        // ⚠ Three of the four name middle C `C3`, and one samples a whole-tone
        // scale from A, so it has no C at all. Decide by ear, not by label: the
        // file named nearest middle C has its fundamental at the named pitch
        // or at twice it.
        let offset = found
            .iter()
            .min_by_key(|(m, _, _)| (m - 60).abs())
            .and_then(|(m, _, p)| wav(p).map(|w| (*m, w)))
            .map_or(0, |(m, (x, rate))| {
                let named = hz(m);
                let f = strongest(&x, rate, 0.75 * named, 2.5 * named);
                if (f / (2.0 * named) - 1.0).abs() < (f / named - 1.0).abs() {
                    12
                } else {
                    0
                }
            });
        for (m, layer, path) in found {
            out.push(Note {
                piano,
                midi: m + offset,
                layer,
                path,
            });
        }
    }
    out
}

/// Power spectrum of `x[from..from+len]`, Hann-windowed, zero-padded to `n`.
fn power(x: &[f32], from: usize, len: usize, n: usize) -> Vec<f32> {
    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    let len = len.min(x.len().saturating_sub(from)).min(n);
    for i in 0..len {
        #[allow(clippy::cast_precision_loss)]
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / len as f32).cos();
        re[i] = x[from + i] * w;
    }
    fft_inplace(&mut re, &mut im, false);
    re.iter()
        .zip(&im)
        .take(n / 2)
        .map(|(a, b)| a * a + b * b)
        .collect()
}

/// The frequency of the strongest bin between `lo` and `hi` Hz, refined.
fn strongest(x: &[f32], rate: f32, lo: f32, hi: f32) -> f32 {
    let n = 1 << 16;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let from = (0.05 * rate) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = power(x, from, (0.5 * rate) as usize, n);
    peak_in(&p, rate, n, lo, hi).0
}

/// The refined frequency and power of the strongest bin between `lo` and `hi`.
fn peak_in(p: &[f32], rate: f32, n: usize, lo: f32, hi: f32) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let bin = rate / n as f32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (a, b) = (
        ((lo / bin) as usize).max(1),
        ((hi / bin) as usize).min(p.len() - 2),
    );
    if a >= b {
        return (0.0, 0.0);
    }
    let k = (a..=b).max_by(|&i, &j| p[i].total_cmp(&p[j])).unwrap_or(a);
    let (l, c, r) = (
        p[k - 1].max(1e-30).ln(),
        p[k].max(1e-30).ln(),
        p[k + 1].max(1e-30).ln(),
    );
    let d = 0.5 * (l - r) / (l - 2.0 * c + r).min(-1e-12);
    #[allow(clippy::cast_precision_loss)]
    ((k as f32 + d) * bin, p[k])
}

/// Inharmonicity `B` from the partials' frequencies: `(f_n / n)² = f0² (1 + B n²)`.
fn inharmonicity(x: &[f32], rate: f32, f0: f32) -> Option<f32> {
    let n = 1 << 18;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let from = (0.03 * rate) as usize;
    let span = if f0 < 200.0 { 1.5 } else { 0.7 };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = power(x, from, (span * rate) as usize, n);
    let mut b = 3.0e-4 * (f0 / 261.6).powf(1.5);
    let mut fit = None;
    for _ in 0..3 {
        let mut pts: Vec<(f32, f32)> = Vec::new();
        for k in 1..=24 {
            #[allow(clippy::cast_precision_loss)]
            let kf = k as f32;
            let predicted = kf * f0 * (1.0 + b * kf * kf).sqrt();
            if predicted > 7_000.0 || predicted > rate * 0.4 {
                break;
            }
            let (f, _) = peak_in(&p, rate, n, predicted - 0.3 * f0, predicted + 0.3 * f0);
            if f > 0.0 {
                pts.push((kf * kf, (f / kf) * (f / kf)));
            }
        }
        if pts.len() < 5 {
            return fit;
        }
        #[allow(clippy::cast_precision_loss)]
        let m = pts.len() as f32;
        let (sx, sy) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        let (mx, my) = (sx / m, sy / m);
        let (sxy, sxx) = pts.iter().fold((0.0, 0.0), |a, p| {
            (a.0 + (p.0 - mx) * (p.1 - my), a.1 + (p.0 - mx) * (p.0 - mx))
        });
        let slope = sxy / sxx;
        let intercept = my - slope * mx;
        let raw = slope / intercept;
        if !(2e-6..0.02).contains(&raw) {
            return None;
        }
        b = raw;
        fit = Some(b);
    }
    fit
}

/// dB envelope in 10 ms frames.
fn env_db(x: &[f32], rate: f32) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let hop = (0.010 * rate) as usize;
    x.chunks(hop)
        .map(|c| {
            #[allow(clippy::cast_precision_loss)]
            let ms = c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32;
            10.0 * ms.max(1e-20).log10()
        })
        .collect()
}

/// The prompt sound's T60: a line through the envelope from 3 to 15 dB under
/// its peak (the prompt sound, before the aftersound takes over), extended to
/// 60 dB. And the time to fall 60 dB (or the file's end).
fn t60(x: &[f32], rate: f32) -> (f32, f32) {
    let e = env_db(x, rate);
    let (pk, top) = e
        .iter()
        .enumerate()
        .fold((0, f32::MIN), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
    let pts: Vec<(f32, f32)> = e
        .iter()
        .enumerate()
        .skip(pk)
        .take_while(|(_, &v)| v > top - 15.0)
        .filter(|(_, &v)| v < top - 3.0)
        .map(|(i, &v)| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32 * 0.01;
            (t, v)
        })
        .collect();
    let slope = if pts.len() >= 3 {
        #[allow(clippy::cast_precision_loss)]
        let m = pts.len() as f32;
        let mx = pts.iter().map(|p| p.0).sum::<f32>() / m;
        let my = pts.iter().map(|p| p.1).sum::<f32>() / m;
        let sxy: f32 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let sxx: f32 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
        sxy / sxx
    } else {
        f32::NAN
    };
    #[allow(clippy::cast_precision_loss)]
    let ring = e
        .iter()
        .enumerate()
        .skip(pk)
        .find(|(_, &v)| v < top - 60.0)
        .map_or(e.len() as f32 * 0.01, |(i, _)| i as f32 * 0.01);
    (-60.0 / slope, ring)
}

/// One-pole high-pass, as the old bench's `highpass`.
fn highpass(x: &[f32], rate: f32, cutoff: f32) -> Vec<f32> {
    let rc = 1.0 / (std::f32::consts::TAU * cutoff);
    let dt = 1.0 / rate;
    let a = rc / (rc + dt);
    let mut out = Vec::with_capacity(x.len());
    let (mut prev_x, mut prev_y) = (0.0f32, 0.0f32);
    for &v in x {
        let y = a * (prev_y + v - prev_x);
        out.push(y);
        prev_x = v;
        prev_y = y;
    }
    out
}

fn rms(x: &[f32], rate: f32, from_ms: f32, to_ms: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (a, b) = (
        ((from_ms / 1000.0 * rate) as usize).min(x.len()),
        ((to_ms / 1000.0 * rate) as usize).min(x.len()),
    );
    if b <= a {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let ms = x[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32;
    ms.sqrt()
}

/// The first sample over 2 % of the first 50 ms's peak: the strike.
fn onset(x: &[f32], rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let look = ((rate * 0.2) as usize).min(x.len());
    let peak = x[..look]
        .iter()
        .fold(0.0f32, |w, s| w.max(s.abs()))
        .max(1e-9);
    x[..look]
        .iter()
        .position(|s| s.abs() > 0.02 * peak)
        .unwrap_or(0)
}

/// The partials' levels (dB under the fundamental's) in the first 100 ms.
fn partial_levels(x: &[f32], rate: f32, f0: f32, b: f32) -> Vec<(f32, f32)> {
    let n = 1 << 15;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = power(x, (0.005 * rate) as usize, (0.12 * rate) as usize, n);
    let mut out = Vec::new();
    let mut fund = 0.0f32;
    for k in 1..=40 {
        #[allow(clippy::cast_precision_loss)]
        let kf = k as f32;
        let f = kf * f0 * (1.0 + b * kf * kf).sqrt();
        if f > 9_000.0 {
            break;
        }
        let (_, pw) = peak_in(&p, rate, n, f - 0.25 * f0, f + 0.25 * f0);
        if k == 1 {
            fund = pw.max(1e-30);
        }
        out.push((f, 10.0 * (pw.max(1e-30) / fund).log10()));
    }
    out
}

/// Slope of the partials' levels against log2(frequency), above `from` Hz: dB
/// per octave, which the hammer law calls `−6·s`.
fn hammer_slope(levels: &[(f32, f32)], from: f32) -> f32 {
    let pts: Vec<(f32, f32)> = levels
        .iter()
        .filter(|(f, _)| *f >= from)
        .map(|(f, l)| (f.log2(), *l))
        .collect();
    if pts.len() < 3 {
        return f32::NAN;
    }
    #[allow(clippy::cast_precision_loss)]
    let m = pts.len() as f32;
    let mx = pts.iter().map(|p| p.0).sum::<f32>() / m;
    let my = pts.iter().map(|p| p.1).sum::<f32>() / m;
    let sxy: f32 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sxx: f32 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
    sxy / sxx
}

/// The knock: in the first 30 ms, the median level between the partials from
/// 100 Hz to 1.4 kHz, in dB under the strongest partial there.
fn knock(x: &[f32], rate: f32, f0: f32, b: f32) -> f32 {
    let n = 1 << 13;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = power(x, 0, (0.030 * rate) as usize, n);
    #[allow(clippy::cast_precision_loss)]
    let bin = rate / n as f32;
    let partials: Vec<f32> = (1..=60)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let kf = k as f32;
            kf * f0 * (1.0 + b * kf * kf).sqrt()
        })
        .collect();
    let mut between = Vec::new();
    let mut top = 0.0f32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (lo, hi) = (
        ((100.0 / bin) as usize).min(p.len()),
        ((1_400.0 / bin) as usize).min(p.len()),
    );
    for (i, &pw) in p.iter().enumerate().take(hi).skip(lo) {
        #[allow(clippy::cast_precision_loss)]
        let f = i as f32 * bin;
        top = top.max(pw);
        let gap = partials
            .iter()
            .map(|q| (q - f).abs())
            .fold(f32::MAX, f32::min);
        if gap > (0.3 * f0).max(3.0 * bin) {
            between.push(pw);
        }
    }
    if between.is_empty() {
        return f32::NAN;
    }
    between.sort_by(f32::total_cmp);
    10.0 * (between[between.len() / 2].max(1e-30) / top.max(1e-30)).log10()
}

/// Share of the energy above 1.5·f0 in a 100 ms window at `at_s`.
fn bright_share(x: &[f32], rate: f32, f0: f32, at_s: f32) -> f32 {
    let n = 1 << 14;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = power(x, (at_s * rate) as usize, (0.1 * rate) as usize, n);
    #[allow(clippy::cast_precision_loss)]
    let bin = rate / n as f32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let split = ((1.5 * f0) / bin) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let lo = ((0.5 * f0) / bin) as usize;
    let all: f32 = p[lo..].iter().sum();
    let hi: f32 = p[split..].iter().sum();
    hi / all.max(1e-30)
}

fn median(mut v: Vec<f32>) -> f32 {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// The level at `at_s`, in dB under the note's loudest 10 ms.
fn level_at(x: &[f32], rate: f32, at_s: f32) -> f32 {
    let e = env_db(x, rate);
    let top = e.iter().copied().fold(f32::MIN, f32::max);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = (at_s / 0.01) as usize;
    e.get(i).map_or(f32::NAN, |v| v - top)
}

/// `piano.rs`'s pulse index: std/mean of the 0.5 ms RMS from 0.1 s to 0.4 s.
fn pulse_index(x: &[f32], rate: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (w, a, b) = (
        (rate * 0.0005) as usize,
        (rate * 0.1) as usize,
        (rate * 0.4) as usize,
    );
    if x.len() < b {
        return f32::NAN;
    }
    let r: Vec<f32> = x[a..b]
        .chunks(w)
        .map(|c| {
            #[allow(clippy::cast_precision_loss)]
            let n = c.len() as f32;
            (c.iter().map(|v| v * v).sum::<f32>() / n).sqrt()
        })
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let n = r.len() as f32;
    let mean = r.iter().sum::<f32>() / n;
    let var = r.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n;
    var.sqrt() / mean.max(1e-9)
}

/// Our own acoustic voice, rendered for the same comparison: `kind` at `midi`,
/// velocity `vel`, eight seconds at 48 kHz.
fn ours(kind: PianoKind, midi: i32, vel: f32) -> (Vec<f32>, f32) {
    const SR: f32 = 48_000.0;
    // As the preset library plays them (`generator.rs`'s acoustic block).
    let p = PianoParams {
        kind,
        acoustic: true,
        hammer_noise: 1.0,
        repedal: true,
        ..Default::default()
    };
    let mut v = PianoVoice::new(SR);
    let mut rng = Rng::new(0x00C0_FFEE);
    v.note_on(hz(midi), vel, &p, &mut rng);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (SR * 8.0) as usize;
    ((0..n).map(|_| v.render(&p)).collect(), SR)
}

/// What one reference note measures.
struct Measured {
    piano: &'static str,
    midi: i32,
    layer: u8,
    top_layer: bool,
    b: f32,
    t60: f32,
    ring: f32,
    hf_fall: f32,
    slope: f32,
    knock: f32,
    bright_strike: f32,
    bright_two: f32,
    fund_vs_second: f32,
    at1: f32,
    at2: f32,
    at4: f32,
    pulse: f32,
    knee: f32,
}

fn measure(
    piano: &'static str,
    midi: i32,
    layer: u8,
    top_layer: bool,
    x: &[f32],
    rate: f32,
) -> Measured {
    let f0 = hz(midi);
    let b = inharmonicity(x, rate, f0).unwrap_or(f32::NAN);
    let bb = if b.is_finite() { b } else { 3e-4 };
    let (t, ring) = t60(x, rate);
    let hf = highpass(x, rate, 2000.0);
    let hf_fall = 20.0
        * (rms(&hf, rate, 0.0, 20.0).max(1e-9) / rms(&hf, rate, 250.0, 350.0).max(1e-9)).log10();
    let lv = partial_levels(x, rate, f0, bb);
    Measured {
        piano,
        midi,
        layer,
        top_layer,
        b,
        t60: t,
        ring,
        hf_fall,
        slope: hammer_slope(&lv, 1_000.0_f32.max(2.0 * f0)),
        knock: knock(x, rate, f0, bb),
        bright_strike: bright_share(x, rate, f0, 0.03),
        bright_two: bright_share(x, rate, f0, 2.0),
        fund_vs_second: if lv.len() >= 2 {
            lv[0].1 - lv[1].1
        } else {
            f32::NAN
        },
        at1: level_at(x, rate, 1.0),
        at2: level_at(x, rate, 2.0),
        at4: level_at(x, rate, 4.0),
        pulse: pulse_index(x, rate),
        knee: rms(x, rate, 0.0, 25.0) / rms(x, rate, 75.0, 125.0).max(1e-9),
    }
}

#[test]
#[ignore = "measures VCSL on this machine (FREALLY_REFERENCES)"]
fn zz_vcsl_piano_figures() {
    let Some(root) = std::env::var("FREALLY_REFERENCES").ok().map(PathBuf::from) else {
        println!("set FREALLY_REFERENCES to the folder holding VCSL/");
        return;
    };
    let all = notes(&root);
    let mut rows: Vec<Measured> = Vec::new();
    for note in &all {
        let Some((raw, rate)) = wav(&note.path) else {
            continue;
        };
        let x = &raw[onset(&raw, rate)..];
        let top_layer = all
            .iter()
            .filter(|n| n.piano == note.piano && n.midi == note.midi)
            .all(|n| n.layer <= note.layer);
        rows.push(measure(
            note.piano, note.midi, note.layer, top_layer, x, rate,
        ));
    }
    // ▶ Ours, through the same measurements: soft (layer 1) and hard (top).
    for (piano, kind) in [
        ("ours-grand", PianoKind::GrandPiano),
        ("ours-upright", PianoKind::UprightPiano),
    ] {
        for midi in [31, 33, 36, 48, 58, 60, 62, 72, 82, 84, 86] {
            for (layer, vel, top) in [(1u8, 0.3f32, false), (3, 0.85, true)] {
                let (x, rate) = ours(kind, midi, vel);
                rows.push(measure(piano, midi, layer, top, &x, rate));
            }
        }
    }
    println!("\n{} reference notes measured", rows.len());
    let pick = |kind: &str, lo: i32, hi: i32, layer: Option<bool>, f: fn(&Measured) -> f32| {
        median(
            rows.iter()
                .filter(|r| r.piano.starts_with(kind) && r.midi >= lo && r.midi <= hi)
                .filter(|r| layer.is_none_or(|top| if top { r.top_layer } else { r.layer == 1 }))
                .map(f)
                .collect(),
        )
    };
    for kind in [
        "grand-1",
        "grand-2",
        "upright-1",
        "upright-2",
        "grand",
        "upright",
        "ours-grand",
        "ours-upright",
    ] {
        println!("\n== {kind}");
        println!(
            " B         A1±2 {:.2e}  C2±1 {:.2e}  C4±1 {:.2e}  C5±1 {:.2e}  C6±1 {:.2e}",
            pick(kind, 31, 35, None, |r| r.b),
            pick(kind, 35, 37, None, |r| r.b),
            pick(kind, 59, 61, None, |r| r.b),
            pick(kind, 71, 73, None, |r| r.b),
            pick(kind, 83, 85, None, |r| r.b)
        );
        println!(
            " T60 (s)   A1±2 {:.2}  C4±1 {:.2}  C5±1 {:.2}  C6±1 {:.2}",
            pick(kind, 31, 35, None, |r| r.t60),
            pick(kind, 59, 61, None, |r| r.t60),
            pick(kind, 71, 73, None, |r| r.t60),
            pick(kind, 83, 85, None, |r| r.t60)
        );
        println!(
            " ring to -60 dB (s)  C4±1 {:.2}   hf fall C4±2: softest {:.1} dB, loudest {:.1} dB",
            pick(kind, 59, 61, None, |r| r.ring),
            pick(kind, 58, 62, Some(false), |r| r.hf_fall),
            pick(kind, 58, 62, Some(true), |r| r.hf_fall)
        );
        println!(
            " hammer slope C4±2 (dB/oct): softest {:.1}, loudest {:.1};  C6±2 loudest {:.1}",
            pick(kind, 58, 62, Some(false), |r| r.slope),
            pick(kind, 58, 62, Some(true), |r| r.slope),
            pick(kind, 82, 86, Some(true), |r| r.slope)
        );
        println!(
            " knock (dB under the tone, first 30 ms): C4±2 {:.1}  C6±2 {:.1}",
            pick(kind, 58, 62, None, |r| r.knock),
            pick(kind, 82, 86, None, |r| r.knock)
        );
        println!(
            " bright share C4±2 loudest: strike {:.2}, 2 s {:.2}",
            pick(kind, 58, 62, Some(true), |r| r.bright_strike),
            pick(kind, 58, 62, Some(true), |r| r.bright_two)
        );
        println!(
            " level under the peak at 1 / 2 / 4 s, C4±2 loudest: {:.1} / {:.1} / {:.1}   A1±2: {:.1} / {:.1} / {:.1}   C6±2: {:.1} / {:.1}",
            pick(kind, 58, 62, Some(true), |r| r.at1),
            pick(kind, 58, 62, Some(true), |r| r.at2),
            pick(kind, 58, 62, Some(true), |r| r.at4),
            pick(kind, 31, 35, Some(true), |r| r.at1),
            pick(kind, 31, 35, Some(true), |r| r.at2),
            pick(kind, 31, 35, Some(true), |r| r.at4),
            pick(kind, 82, 86, Some(true), |r| r.at1),
            pick(kind, 82, 86, Some(true), |r| r.at2)
        );
        println!(
            " knee (0-25 ms over 75-125 ms): all notes p50 {:.2}; C4±2 {:.2}",
            pick(kind, 21, 108, None, |r| r.knee),
            pick(kind, 58, 62, None, |r| r.knee)
        );
        println!(
            " pulse index (0.1-0.4 s): C2±1 {:.2}  C4±2 {:.2}",
            pick(kind, 35, 37, None, |r| r.pulse),
            pick(kind, 58, 62, None, |r| r.pulse)
        );
        println!(
            " fundamental vs 2nd partial (dB): G1±1 {:.1}  A1±1 {:.1}  C2±1 {:.1}  C3±1 {:.1}",
            pick(kind, 30, 32, None, |r| r.fund_vs_second),
            pick(kind, 32, 34, None, |r| r.fund_vs_second),
            pick(kind, 35, 37, None, |r| r.fund_vs_second),
            pick(kind, 47, 49, None, |r| r.fund_vs_second)
        );
    }
}

/// Every WAV under `dir`, recursively.
fn wavs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            wavs(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")) {
            out.push(p);
        }
    }
}

/// The nearest MIDI note to the strongest partial between 80 Hz and 5 kHz:
/// a struck bar's fundamental, read by ear rather than from a file name whose
/// octave convention differs from set to set.
fn heard_midi(x: &[f32], rate: f32) -> i32 {
    let f = strongest(x, rate, 80.0, 5_000.0).max(1.0);
    #[allow(clippy::cast_possible_truncation)]
    let m = (69.0 + 12.0 * (f / 440.0).log2()).round() as i32;
    m
}

/// ⛔⛔ **THE STRUCK BARS, BELLS AND TINES, MEASURED AGAIN ON VCSL.** `modal.rs`'s
/// `base_t60` is each instrument's ring at middle C. This reads each VCSL
/// instrument's notes nearest middle C (by the pitch they sound, ±7
/// semitones), and ours at C4 through the same envelope fit, so each
/// `base_t60` can be set by the ratio. Also the electric pianos, whose
/// reference was a recording no clean library offers: they are checked
/// against the physics instead (see the printout).
#[test]
#[ignore = "measures VCSL on this machine (FREALLY_REFERENCES)"]
fn zz_vcsl_mallet_figures() {
    use synth::modal::{ModalKind, ModalParams, ModalVoice};
    let Some(root) = std::env::var("FREALLY_REFERENCES").ok().map(PathBuf::from) else {
        println!("set FREALLY_REFERENCES to the folder holding VCSL/");
        return;
    };
    let v = root.join("VCSL");
    let struck = v.join("Idiophones").join("Struck Idiophones");
    let sets: [(&str, PathBuf, Option<ModalKind>); 9] = [
        ("Marimba", struck.join("Marimba"), Some(ModalKind::Marimba)),
        (
            "Xylophone",
            struck.join("Xylophone"),
            Some(ModalKind::Xylophone),
        ),
        (
            "Vibraphone (struck)",
            struck.join("Vibraphone").join("Hard Mallets"),
            Some(ModalKind::Vibraphone),
        ),
        (
            "Glockenspiel",
            struck.join("Glockenspiel"),
            Some(ModalKind::Glockenspiel),
        ),
        (
            "Tubular bells",
            struck.join("Tubular Bells 1"),
            Some(ModalKind::TubularBell),
        ),
        (
            "Hand chimes",
            struck.join("Hand Chimes"),
            Some(ModalKind::HandBell),
        ),
        ("Gong", struck.join("Gong 1"), Some(ModalKind::Gong)),
        (
            "Kalimba",
            v.join("Idiophones")
                .join("Plucked Idiophones")
                .join("Kalimba, Kenya"),
            Some(ModalKind::Kalimba),
        ),
        (
            "Timpani",
            v.join("Membranophones")
                .join("Struck Membranophones")
                .join("Timpani 1"),
            Some(ModalKind::Timpani),
        ),
    ];
    println!("\ninstrument             n   heard  T60(s)  ring(s)  hf_fall(dB)  |  ours@C4 T60  ring  hf_fall   ratio(VCSL/ours T60)");
    for (name, dir, kind) in sets {
        let mut files = Vec::new();
        wavs(&dir, &mut files);
        let mut t = Vec::new();
        let mut ring = Vec::new();
        let mut hf = Vec::new();
        let mut heard = Vec::new();
        for f in &files {
            let Some((raw, rate)) = wav(f) else { continue };
            let x = &raw[onset(&raw, rate)..];
            let m = heard_midi(x, rate);
            if (m - 60).abs() > 7 && name != "Gong" {
                continue;
            }
            let (a, b) = t60(x, rate);
            let h = highpass(x, rate, 2000.0);
            hf.push(
                20.0 * (rms(&h, rate, 0.0, 20.0).max(1e-9) / rms(&h, rate, 250.0, 350.0).max(1e-9))
                    .log10(),
            );
            t.push(a);
            ring.push(b);
            #[allow(clippy::cast_precision_loss)]
            heard.push(m as f32);
        }
        let n = t.len();
        let (rt, rr, rh, hm) = (median(t), median(ring), median(hf), median(heard));
        let (ot, or, oh) = kind.map_or((f32::NAN, f32::NAN, f32::NAN), |k| {
            const SR: f32 = 48_000.0;
            let p = ModalParams {
                kind: k,
                ..ModalParams::for_kind(k)
            };
            let mut voice = ModalVoice::new(SR);
            let mut rng = Rng::new(0x00C0_FFEE);
            voice.note_on(hz(60), 0.8, &p, &mut rng);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let x: Vec<f32> = (0..(SR * 12.0) as usize)
                .map(|_| voice.render(&p))
                .collect();
            let (a, b) = t60(&x, SR);
            let h = highpass(&x, SR, 2000.0);
            (
                a,
                b,
                20.0 * (rms(&h, SR, 0.0, 20.0).max(1e-9) / rms(&h, SR, 250.0, 350.0).max(1e-9))
                    .log10(),
            )
        });
        println!(
            "{name:<20} {n:4}  {hm:>5.0}  {rt:>6.2}  {rr:>6.2}   {rh:>8.1}     |  {ot:>9.2}  {or:>5.2}  {oh:>6.1}    {:.2}",
            rt / ot
        );
    }

    // ▶ The electric pianos and the two struck-metal keyboards: no CC0
    // recording of a Rhodes or a Wurlitzer exists in the references, so the
    // check is physical. A tine's or a reed's overtones are made by the
    // pickup from the fundamental's motion, so they fall WITH the note: over
    // the first 300 ms the top end (above 2 kHz) should fall about as far as
    // the whole note does, never much further (a plucked string's top end
    // falls 13 dB there).
    println!("\nkind        damp   whole-note fall (dB, 0-20 ms vs 250-350 ms)   top-end fall (dB)   difference");
    for (kind, damp, decay) in [
        (PianoKind::RhodesEP, 0.15f32, 2.4f32),
        (PianoKind::WurlitzerEP, 0.10, 2.4),
        (PianoKind::Celeste, 0.30, 1.8),
        (PianoKind::ToyPiano, 0.18, 1.8),
    ] {
        const SR: f32 = 48_000.0;
        let p = PianoParams {
            kind,
            damp,
            decay,
            prompt_decay: 1.1,
            hammer_noise: 1.0,
            ..Default::default()
        };
        let mut voice = PianoVoice::new(SR);
        let mut rng = Rng::new(0x00C0_FFEE);
        voice.note_on(hz(60), 0.8, &p, &mut rng);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let x: Vec<f32> = (0..(SR * 2.0) as usize).map(|_| voice.render(&p)).collect();
        let whole =
            20.0 * (rms(&x, SR, 0.0, 20.0).max(1e-9) / rms(&x, SR, 250.0, 350.0).max(1e-9)).log10();
        let h = highpass(&x, SR, 2000.0);
        let top =
            20.0 * (rms(&h, SR, 0.0, 20.0).max(1e-9) / rms(&h, SR, 250.0, 350.0).max(1e-9)).log10();
        println!("{kind:<11?} {damp:.2}   {whole:>8.1}                                 {top:>8.1}         {:>6.1}", top - whole);
    }
}

/// The old bench's knee: the first 25 ms's RMS over 75–125 ms's.
fn knee(x: &[f32], rate: f32) -> f32 {
    rms(x, rate, 0.0, 25.0) / rms(x, rate, 75.0, 125.0).max(1e-9)
}

/// The old bench's t20: 10 ms frames, from the loudest, the first under a
/// tenth of it, in ms.
fn t20_ms(x: &[f32], rate: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let hop = ((rate * 0.010) as usize).max(1);
    let frames: Vec<f32> = x
        .chunks(hop)
        .map(|c| {
            #[allow(clippy::cast_precision_loss)]
            let n = c.len() as f32;
            (c.iter().map(|v| v * v).sum::<f32>() / n).sqrt()
        })
        .collect();
    let top = frames.iter().copied().fold(0.0f32, f32::max).max(1e-9);
    let apex = frames
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i);
    #[allow(clippy::cast_precision_loss)]
    frames
        .iter()
        .skip(apex)
        .position(|&f| f < top * 0.1)
        .map_or(frames.len() as f32 * 10.0, |i| (i + apex) as f32 * 10.0)
}

/// The old bench's centroid at `at_ms`: a 2,048-point Hann magnitude spectrum,
/// weighted to 12 kHz.
fn centroid_at(x: &[f32], rate: f32, at_ms: f32) -> f32 {
    const N: usize = 2048;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let start = (rate * at_ms / 1000.0) as usize;
    if start + N > x.len() {
        return f32::NAN;
    }
    #[allow(clippy::cast_precision_loss)]
    let win: Vec<f32> = (0..N)
        .map(|i| {
            x[start + i] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N - 1) as f32).cos())
        })
        .collect();
    let mag = synth::fft::magnitude_spectrum(&win);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let top = (((12_000.0 / rate) * N as f32) as usize).min(mag.len());
    let (mut num, mut den) = (0.0f64, 0.0f64);
    for (k, &m) in mag.iter().enumerate().take(top).skip(1) {
        #[allow(clippy::cast_precision_loss)]
        let f = f64::from(k as f32 * rate / N as f32);
        num += f64::from(m) * f;
        den += f64::from(m);
    }
    #[allow(clippy::cast_possible_truncation)]
    let out = if den <= 1e-12 {
        0.0
    } else {
        (num / den) as f32
    };
    out
}

/// ⛔ **The two modal settings the old reference set** (`ModalParams::for_kind`):
/// the marimba's mallet (decay and brightness, matched on knee and t20) and the
/// glockenspiel's (brightness and stretch, matched on the centroid at 15 ms).
/// Measured again on VCSL's marimba and glockenspiel, with our voice swept at
/// the same pitches so the nearest setting can be read off.
#[test]
#[ignore = "measures VCSL on this machine (FREALLY_REFERENCES)"]
fn zz_vcsl_marimba_and_glockenspiel() {
    use synth::modal::{ModalKind, ModalParams, ModalVoice};
    let Some(root) = std::env::var("FREALLY_REFERENCES").ok().map(PathBuf::from) else {
        println!("set FREALLY_REFERENCES to the folder holding VCSL/");
        return;
    };
    let struck = root
        .join("VCSL")
        .join("Idiophones")
        .join("Struck Idiophones");
    let render = |kind: ModalKind, decay: f32, brightness: f32, inharm: f32, midi: i32| {
        const SR: f32 = 48_000.0;
        let p = ModalParams {
            decay,
            brightness,
            inharmonicity: inharm,
            ..ModalParams::for_kind(kind)
        };
        let mut voice = ModalVoice::new(SR);
        let mut rng = Rng::new(0x00C0_FFEE);
        voice.note_on(hz(midi), 0.8, &p, &mut rng);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let x: Vec<f32> = (0..(SR * 4.0) as usize).map(|_| voice.render(&p)).collect();
        (x, SR)
    };
    for (name, dir, kind, near) in [
        (
            "Marimba",
            struck.join("Marimba"),
            ModalKind::Marimba,
            Some(60),
        ),
        (
            "Glockenspiel",
            struck.join("Glockenspiel"),
            ModalKind::Glockenspiel,
            None,
        ),
    ] {
        let mut files = Vec::new();
        wavs(&dir, &mut files);
        let (mut kn, mut t2, mut ce, mut pitches) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for f in &files {
            let Some((raw, rate)) = wav(f) else { continue };
            let x = &raw[onset(&raw, rate)..];
            let m = heard_midi(x, rate);
            if near.is_some_and(|c: i32| (m - c).abs() > 12) {
                continue;
            }
            kn.push(knee(x, rate));
            t2.push(t20_ms(x, rate));
            ce.push(centroid_at(x, rate, 15.0));
            pitches.push(m);
        }
        pitches.sort_unstable();
        pitches.dedup();
        println!(
            "\n{name}: VCSL n={} knee {:.2}  t20 {:.0} ms  centroid@15ms {:.0} Hz  (pitches {:?})",
            kn.len(),
            median(kn),
            median(t2),
            median(ce),
            pitches
        );
        let grid: Vec<(f32, f32, f32)> = match kind {
            ModalKind::Marimba => [1.0f32, 1.5, 2.2, 3.0, 4.0, 5.0]
                .iter()
                .flat_map(|&d| [0.2f32, 0.3, 0.45, 0.6].iter().map(move |&b| (d, b, 0.0)))
                .collect(),
            _ => [0.6f32, 0.8, 1.0]
                .iter()
                .flat_map(|&b| {
                    [0.0f32, 0.25, 0.45, 0.7, 1.0]
                        .iter()
                        .map(move |&i| (1.0, b, i))
                })
                .collect(),
        };
        for (d, b, i) in grid {
            let (mut kn, mut t2, mut ce) = (Vec::new(), Vec::new(), Vec::new());
            for &m in &pitches {
                let (x, rate) = render(kind, d, b, i, m);
                kn.push(knee(&x, rate));
                t2.push(t20_ms(&x, rate));
                ce.push(centroid_at(&x, rate, 15.0));
            }
            println!(
                "  ours decay {d:.1} brightness {b:.2} stretch {i:.2}: knee {:.2}  t20 {:.0}  centroid {:.0}",
                median(kn),
                median(t2),
                median(ce)
            );
        }
    }
}
