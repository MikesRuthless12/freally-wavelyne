//! ⛔⛔ **An oscillator's sample, ready to play** (TASK-664, TASK-665) — and the pure,
//! off-the-audio-thread operations behind it: the non-destructive edits, the root note read
//! from a file's name or its WAV instrument data, slicing by a threshold, and slices handed to
//! a clip as notes.
//!
//! ▶ A producer's file arrives through the oscillator's slot as [`SampleData`]; the device keeps
//! it as it came and builds a [`Source`] from it and the `SMPL` section — the edits applied to
//! a copy, the mip levels the grains read built once ([`LayerData::prepared`]) — and hands that
//! to the Sample and Granular kinds. ⛔ Nothing here runs on the audio thread.

use std::sync::Arc;

use wavelyne_wavetable::state::sample::{Operations, OscSample};

use crate::devices::grain_layers::grain::LayerData;
use crate::sample::SampleData;

/// ⛔ **What the Sample and Granular kinds play**: the sample as edited, its levels, its root
/// and its slices.
pub struct Source {
    /// The sample, edits applied.
    pub data: Arc<SampleData>,
    /// Its mip levels, for the grains.
    pub levels: Arc<LayerData>,
    /// The note it sounds at its own speed.
    pub root: f64,
    /// Where each slice starts, a share of [`Self::data`], rising.
    pub slices: Vec<f64>,
}

impl Source {
    /// ⛔ **A source from a file and its oscillator's data.** Off the audio thread.
    #[must_use]
    pub fn build(file: &Arc<SampleData>, data: &OscSample) -> Self {
        let edited = if data.operations.is_none() {
            Arc::clone(file)
        } else {
            Arc::new(apply(file, &data.operations))
        };
        let levels = LayerData::prepared(&edited);
        Self {
            data: edited,
            levels,
            root: f64::from(data.root).clamp(0.0, 127.0),
            slices: data.slices.iter().map(|start| f64::from(*start)).collect(),
        }
    }

    /// How many frames it holds.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.data.frames()
    }
}

/// ⛔⛔ **The non-destructive edits, applied to a copy**: trimmed to its markers
/// ([`Operations::trim_start`] to [`Operations::trim_end`]), reversed, normalised to a
/// full-scale peak, and faded at both ends — in that order, so a fade is at the edges of what
/// plays.
#[must_use]
pub fn apply(file: &SampleData, operations: &Operations) -> SampleData {
    let frames = file.frames();
    #[allow(clippy::cast_precision_loss)]
    let length = frames as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at =
        |share: f32| ((f64::from(share).clamp(0.0, 1.0) * length).round() as usize).min(frames);
    let (start, end) = (operations.trim_start, operations.trim_end);
    let (from, to) = (at(start.min(end)), at(start.max(end)));
    let mut lanes = [
        file.lane(0)[from..to].to_vec(),
        file.lane(1)[from..to].to_vec(),
    ];
    if operations.reverse {
        for lane in &mut lanes {
            lane.reverse();
        }
    }
    if operations.normalise {
        let peak = lanes
            .iter()
            .flat_map(|lane| lane.iter())
            .fold(0.0_f32, |top, sample| top.max(sample.abs()));
        if peak > 1e-9 {
            let gain = 1.0 / peak;
            for sample in lanes.iter_mut().flat_map(|lane| lane.iter_mut()) {
                *sample *= gain;
            }
        }
    }
    let length = lanes[0].len();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let span = |seconds: f32| {
        ((f64::from(seconds.max(0.0)) * file.source_rate()).round() as usize).min(length)
    };
    let (fade_in, fade_out) = (span(operations.fade_in), span(operations.fade_out));
    for lane in &mut lanes {
        for (n, sample) in lane.iter_mut().take(fade_in).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let gain = n as f32 / fade_in as f32;
            *sample *= gain;
        }
        for (n, sample) in lane.iter_mut().rev().take(fade_out).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let gain = n as f32 / fade_out as f32;
            *sample *= gain;
        }
    }
    let [left, right] = lanes;
    SampleData::from_lanes(left, right, file.source_rate())
}

// ── The root note ──────────────────────────────────────────────────────────────────

/// ⛔ **The root note a file's name says**, as a MIDI note (A4 = 69, C4 = 60): the last note
/// name in it (`Piano_C#3`, `pad-Eb2-soft`, `bass A1`) or, failing one, a lone MIDI number
/// 0–127 (`strings_60`). `None` when it says neither.
///
/// ⚠ A note name is a letter A–G, an optional `#` or `b`, and an octave −1 to 9, standing
/// alone: not inside a word (`Bad2` is not B♭… it is not a note at all).
#[must_use]
pub fn root_from_name(name: &str) -> Option<u8> {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let bytes = stem.as_bytes();
    let mut found = None;
    let mut at = 0;
    while at < bytes.len() {
        let starts_word = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        if starts_word {
            if let Some((note, length)) = note_at(&bytes[at..]) {
                let ends_word = bytes
                    .get(at + length)
                    .is_none_or(|next| !next.is_ascii_alphanumeric());
                if ends_word {
                    found = Some(note);
                }
            }
        }
        at += 1;
    }
    if found.is_some() {
        return found;
    }
    // A lone number 0–127 — a word of its own, not digits inside one — the last one.
    stem.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| {
            !word.is_empty() && word.len() <= 3 && word.bytes().all(|b| b.is_ascii_digit())
        })
        .filter_map(|word| word.parse::<u8>().ok())
        .rfind(|number| *number <= 127)
}

/// A note name at the start of `bytes`: its MIDI note and how many bytes it took.
fn note_at(bytes: &[u8]) -> Option<(u8, usize)> {
    let letter = bytes.first()?.to_ascii_uppercase();
    let base: i32 = match letter {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let mut at = 1;
    let accidental = match bytes.get(at) {
        Some(b'#') => {
            at += 1;
            1
        }
        Some(b'b') => {
            at += 1;
            -1
        }
        _ => 0,
    };
    let negative = bytes.get(at) == Some(&b'-');
    if negative {
        at += 1;
    }
    let digit = *bytes.get(at)?;
    if !digit.is_ascii_digit() {
        return None;
    }
    at += 1;
    let mut octave = i32::from(digit - b'0');
    if negative {
        octave = -octave;
    }
    if !(-1..=9).contains(&octave) {
        return None;
    }
    let note = (octave + 1) * 12 + base + accidental;
    u8::try_from(note)
        .ok()
        .filter(|note| *note <= 127)
        .map(|note| (note, at))
}

/// ⛔ **The root a WAV file's own instrument data says** — the `smpl` chunk's unity note and
/// pitch fraction — as a MIDI note, fractional for a recording a little sharp. `None` for a file
/// that is not a RIFF WAVE or carries no `smpl` chunk.
///
/// ⛔ Untrusted bytes: every chunk length is bounded by what is there, and a walk stops at the
/// first one that is not.
#[must_use]
pub fn root_from_wav(bytes: &[u8]) -> Option<f64> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return None;
    }
    let mut at = 12_usize;
    while let Some(header) = bytes.get(at..at + 8) {
        let id = &header[0..4];
        let length = usize::try_from(u32::from_le_bytes([
            header[4], header[5], header[6], header[7],
        ]))
        .ok()?;
        let body = bytes.get(at + 8..at.checked_add(8)?.checked_add(length)?)?;
        if id == b"smpl" {
            // Manufacturer, product, period, then the unity note and its pitch fraction.
            let note = u32::from_le_bytes(body.get(12..16)?.try_into().ok()?);
            let fraction = u32::from_le_bytes(body.get(16..20)?.try_into().ok()?);
            if note > 127 {
                return None;
            }
            // ⚠ The fraction is a share of a semitone ABOVE the unity note: a root that high.
            return Some(f64::from(note) + f64::from(fraction) / 4_294_967_296.0);
        }
        // ⚠ Chunks are padded to an even length.
        at = at.checked_add(8)?.checked_add(length + (length & 1))?;
    }
    None
}

// ── Snapping a marker ──────────────────────────────────────────────────────────────

/// ⛔ **A marker snapped to the nearest zero crossing** — the face's "snap to zero crossings"
/// for the start, end and loop points: `share` (of the sample) moved to the nearest frame where
/// the two channels' sum changes sign, within `reach` frames either way; where there is none,
/// `share` as it was.
#[must_use]
pub fn snap_to_zero_crossing(data: &SampleData, share: f64, reach: usize) -> f64 {
    let frames = data.frames();
    if frames < 2 {
        return share;
    }
    #[allow(clippy::cast_precision_loss)]
    let length = frames as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = ((share.clamp(0.0, 1.0) * length).round() as usize).min(frames - 1);
    let sum = |n: usize| f64::from(data.lane(0)[n]) + f64::from(data.lane(1)[n]);
    let crosses = |n: usize| n + 1 < frames && (sum(n) <= 0.0) != (sum(n + 1) <= 0.0);
    for distance in 0..=reach {
        for n in [at.checked_sub(distance), at.checked_add(distance)]
            .into_iter()
            .flatten()
        {
            if crosses(n) {
                // ⚠ The frame of the pair nearer nought.
                let frame = if sum(n).abs() <= sum(n + 1).abs() {
                    n
                } else {
                    n + 1
                };
                #[allow(clippy::cast_precision_loss)]
                return frame as f64 / length;
            }
        }
    }
    share
}

/// ⛔ **A marker snapped to the song's beats** — the face's "snap to beats": `share` (of a
/// region `beats` long at the song's tempo) moved to the nearest whole beat.
#[must_use]
pub fn snap_to_beat(share: f64, beats: f64) -> f64 {
    if !(beats.is_finite() && beats > 0.0) {
        return share;
    }
    ((share.clamp(0.0, 1.0) * beats).round() / beats).clamp(0.0, 1.0)
}

// ── Slicing ────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **Slices found by a threshold** — where the sample's level jumps by more than
/// `threshold` (0–1: low finds every small onset, high only the hardest hits), as shares of the
/// sample, rising, the first at 0. ⚠ Off the audio thread; at most `MAX_SLICES` (256), and no
/// two closer than `min_gap_s` seconds.
///
/// ▶ The onset function: each 5 ms window's energy against the louder of the two before it, in
/// decibels. A jump of `6 + 24 · threshold` dB marks an onset — a drum loop's hits at the
/// default 0.5 (18 dB), a sustained pad nowhere.
#[must_use]
pub fn detect_slices(data: &SampleData, threshold: f64, min_gap_s: f64) -> Vec<f64> {
    let frames = data.frames();
    let mut slices = vec![0.0];
    if frames == 0 {
        return slices;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let window = ((data.source_rate() * 0.005).round() as usize).max(8);
    let jump_db = 6.0 + 24.0 * threshold.clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let gap = ((min_gap_s.max(0.0) * data.source_rate()).round() as usize).max(window);
    let energy = |at: usize| {
        let end = (at + window).min(frames);
        let sum: f64 = (at..end)
            .map(|n| {
                let (l, r) = (f64::from(data.lane(0)[n]), f64::from(data.lane(1)[n]));
                0.5 * (l * l + r * r)
            })
            .sum();
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / (end - at).max(1) as f64;
        mean
    };
    let floor: f64 = 1e-8; // −80 dB: silence is not an onset's reference
    let (mut before, mut last) = (floor, floor);
    let mut previous_cut = 0;
    let mut at = 0;
    while at < frames {
        let now = energy(at);
        let reference = before.max(last).max(floor);
        let rise = 10.0 * (now.max(floor) / reference).log10();
        if at > 0 && rise >= jump_db && at - previous_cut >= gap && slices.len() < 256 {
            #[allow(clippy::cast_precision_loss)]
            slices.push(at as f64 / frames as f64);
            previous_cut = at;
        }
        before = last;
        last = now;
        at += window;
    }
    slices
}

/// ⛔ **One slice as a note of a clip** — what "slices to a clip" hands the clip sequencer
/// (TASK-670): the slice's key (By Key mode plays slice `k` from [`SLICE_KEY`] + `k`), where it
/// starts in beats, and how long it lasts, at the tempo the region plays at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliceNote {
    /// The key that plays it.
    pub note: u8,
    /// Where it starts, in beats from the clip's start.
    pub beat: f64,
    /// How long, in beats.
    pub beats: f64,
}

/// ⛔ The key that plays slice 0 in By Key mode: middle C.
pub const SLICE_KEY: u8 = 60;

/// ⛔⛔ **The slices as a clip's notes**, so the clip plays the sample back as it was cut: slice
/// `k` at its own place in the sample, `seconds` long in all, at `tempo_bpm`. ⚠ The notes name
/// slices by their keys, so a sample re-sliced keeps the clip in step with its new slices.
#[must_use]
pub fn slices_to_notes(slices: &[f64], seconds: f64, tempo_bpm: f64) -> Vec<SliceNote> {
    let beats_per_second = tempo_bpm.max(1.0) / 60.0;
    let total = seconds.max(0.0) * beats_per_second;
    slices
        .iter()
        .enumerate()
        .filter_map(|(k, start)| {
            let note = u8::try_from(usize::from(SLICE_KEY) + k)
                .ok()
                .filter(|n| *n <= 127)?;
            let end = slices.get(k + 1).copied().unwrap_or(1.0);
            Some(SliceNote {
                note,
                beat: start * total,
                beats: (end - start).max(0.0) * total,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_name_says_its_root() {
        assert_eq!(root_from_name("Piano_C4.wav"), Some(60));
        assert_eq!(root_from_name("pad-Eb2-soft.wav"), Some(39));
        assert_eq!(root_from_name("bass A1"), Some(33));
        assert_eq!(root_from_name("lead_F#5_take2.wav"), Some(78));
        assert_eq!(root_from_name("sub C-1"), Some(0));
        assert_eq!(root_from_name("strings_60.wav"), Some(60));
        // ⚠ The last note wins: a library's group name comes first, the note last.
        assert_eq!(root_from_name("A1 strings G3.wav"), Some(55));
        // Inside a word is no note, and nothing is nothing.
        assert_eq!(root_from_name("Bad2Loop.wav"), None);
        assert_eq!(root_from_name("vocal take.wav"), None);
        assert_eq!(root_from_name("hit_999.wav"), None);
    }

    /// A RIFF WAVE with a `fmt ` chunk and, if asked, a `smpl` chunk.
    fn wav(unity: Option<(u32, u32)>) -> Vec<u8> {
        let mut chunks = Vec::new();
        chunks.extend_from_slice(b"fmt ");
        chunks.extend_from_slice(&16_u32.to_le_bytes());
        chunks.extend_from_slice(&[0; 16]);
        // An odd chunk, padded, before the one we want.
        chunks.extend_from_slice(b"junk");
        chunks.extend_from_slice(&3_u32.to_le_bytes());
        chunks.extend_from_slice(&[1, 2, 3, 0]);
        if let Some((note, fraction)) = unity {
            chunks.extend_from_slice(b"smpl");
            chunks.extend_from_slice(&36_u32.to_le_bytes());
            let mut body = vec![0; 36];
            body[12..16].copy_from_slice(&note.to_le_bytes());
            body[16..20].copy_from_slice(&fraction.to_le_bytes());
            chunks.extend_from_slice(&body);
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(u32::try_from(chunks.len() + 4).expect("small")).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(&chunks);
        out
    }

    #[test]
    fn a_wavs_instrument_data_says_its_root_and_a_hostile_file_says_nothing() {
        assert_eq!(root_from_wav(&wav(Some((57, 0)))), Some(57.0));
        let sharp = root_from_wav(&wav(Some((60, 1 << 31)))).expect("a root");
        assert!((sharp - 60.5).abs() < 1e-9, "{sharp}");
        assert_eq!(root_from_wav(&wav(None)), None);
        assert_eq!(root_from_wav(&wav(Some((200, 0)))), None);
        assert_eq!(root_from_wav(b"not a wave at all"), None);
        // A chunk that claims more than is there stops the walk rather than reading past it.
        let mut lying = wav(Some((60, 0)));
        lying[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(root_from_wav(&lying), None);
        for cut in 0..lying.len() {
            let _ = root_from_wav(&wav(Some((60, 0)))[..cut]);
        }
    }

    /// Four hits of a decaying tone, a quarter of a second apart, at 48 kHz.
    fn hits() -> SampleData {
        let rate = 48_000.0;
        let lane: Vec<f32> = (0..48_000)
            .map(|n| {
                let at = n % 12_000;
                #[allow(clippy::cast_precision_loss)]
                let t = f64::from(at) / rate;
                #[allow(clippy::cast_possible_truncation)]
                let value = ((core::f64::consts::TAU * 200.0 * t).sin() * (-t * 40.0).exp()) as f32;
                value
            })
            .collect();
        SampleData::from_lanes(lane.clone(), lane, rate)
    }

    #[test]
    fn a_threshold_finds_each_hit_and_a_steady_tone_has_none() {
        let slices = detect_slices(&hits(), 0.5, 0.05);
        assert_eq!(slices.len(), 4, "{slices:?}");
        for (k, start) in slices.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let want = k as f64 * 0.25;
            assert!((start - want).abs() < 0.01, "slice {k} at {start}");
        }
        let steady: Vec<f32> = (0..48_000)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation)]
                let value = (f64::from(n) * 0.05).sin() as f32 * 0.5;
                value
            })
            .collect();
        let pad = SampleData::from_lanes(steady.clone(), steady, 48_000.0);
        assert_eq!(detect_slices(&pad, 0.5, 0.05), vec![0.0]);
    }

    #[test]
    fn a_marker_snaps_to_the_nearest_zero_crossing_and_to_the_beat() {
        // A 100 Hz sine at 48 kHz crosses nought every 240 frames.
        let lane: Vec<f32> = (0..4_800)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation)]
                let value =
                    (core::f64::consts::TAU * 100.0 * f64::from(n) / 48_000.0 + 0.3).sin() as f32;
                value
            })
            .collect();
        let data = SampleData::from_lanes(lane.clone(), lane.clone(), 48_000.0);
        let snapped = snap_to_zero_crossing(&data, 1_000.0 / 4_800.0, 200);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frame = (snapped * 4_800.0).round() as usize;
        assert!(lane[frame].abs() < 0.02, "frame {frame}: {}", lane[frame]);
        assert!((frame as f64 - 1_000.0).abs() <= 120.0, "{frame}");
        // Nowhere to snap to within reach: unmoved.
        let flat = SampleData::from_lanes(vec![0.5; 100], vec![0.5; 100], 48_000.0);
        assert!((snap_to_zero_crossing(&flat, 0.37, 50) - 0.37).abs() < 1e-12);
        assert!((snap_to_beat(0.3, 4.0) - 0.25).abs() < 1e-12);
        assert!((snap_to_beat(0.4, 0.0) - 0.4).abs() < 1e-12);
    }

    #[test]
    fn the_slices_become_a_clips_notes_in_step() {
        let notes = slices_to_notes(&[0.0, 0.25, 0.5, 0.75], 2.0, 120.0);
        assert_eq!(notes.len(), 4);
        // Two seconds at 120 BPM is four beats: a beat a slice, keys from middle C.
        for (k, note) in notes.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let at = k as f64;
            assert_eq!(usize::from(note.note), 60 + k);
            assert!((note.beat - at).abs() < 1e-12);
            assert!((note.beats - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn the_edits_are_made_on_a_copy_in_their_order() {
        let ramp: Vec<f32> = (0..1_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let value = n as f32 / 2_000.0;
                value
            })
            .collect();
        let file = SampleData::from_lanes(ramp.clone(), ramp, 1_000.0);
        let edited = apply(
            &file,
            &Operations {
                normalise: true,
                reverse: true,
                trim_start: 0.5,
                ..Operations::default()
            },
        );
        // Trimmed to the second half, reversed (its loudest first), normalised to full scale.
        assert_eq!(edited.frames(), 500);
        assert!((edited.lane(0)[0] - 1.0).abs() < 1e-6);
        assert!(edited.lane(0)[499] < edited.lane(0)[0]);
        // ⚠ The file itself is untouched.
        assert!((file.lane(0)[999] - 0.4995).abs() < 1e-6);
        // A fade reaches silence at the very edge.
        let faded = apply(
            &file,
            &Operations {
                fade_in: 0.1,
                fade_out: 0.1,
                ..Operations::default()
            },
        );
        assert_eq!(faded.lane(0)[0], 0.0);
        assert_eq!(faded.lane(1)[999], 0.0);
        assert!((faded.lane(0)[500] - file.lane(0)[500]).abs() < 1e-9);
    }
}
