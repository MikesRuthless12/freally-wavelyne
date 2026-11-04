//! ⛔⛔ **WHAT A WINDOW DRAWS ITS LIVE FACES FROM** — TASK-414 (FR-122).
//!
//! ▶ The other half of [`crate::faces`]: the audio thread copies a shown
//! device's sound into its slot; this reads the slots a window asks for,
//! measures what the faces draw — the spectrum in and out, the vectorscope, the
//! correlation a device does not report, the gain a device took off where it
//! reports none — and hands back **bytes**.
//!
//! # ⛔ On the meter's own path, never through `invoke`
//!
//! The page reads this the way it reads the meters (`src/lib/meterBridge.ts`):
//! `GET meter://localhost/faces?d=…` on the scheme `src-tauri` already serves —
//! *"a meter through a JSON channel is a meter that lies under load,"* and a
//! needle is a meter. ⛔ **The request IS the watch.** A window lists the faces
//! it draws, each with the history cursor it last read and what it needs
//! (`d=<device>.<since>.<needs>,…`); the desk shows the union of every window's
//! list and lets a face go the moment no window asks for it — a window that
//! stops asking (closed, hidden, crashed) is let go after [`WINDOW_PATIENCE`].
//! So there is no command to forget to call and no watch to leak.
//!
//! ## The layout, mirrored by hand and checked from both sides
//!
//! Little-endian. Header ([`HEADER_BYTES`]): magic [`FACES_MAGIC`], version
//! [`FACES_LAYOUT_VERSION`], how many faces, flags ([`FLAG_FULL`]). Then each
//! face: its device id (16 bytes), the history cursor (`u64`), the counts of
//! entries, bands and scope points (`u32` each), the rate, the tempo (`f32`),
//! the time signature (`u32`, numerator high), the correlation (`f32`, NaN for
//! none) and the blocks lost (`u32`) — [`FACE_HEADER_BYTES`] — then the entries
//! (four `f32`: frames, level in, level out, reduction dB), the bands in, the
//! bands out (`f32` dBFS each) and the scope's points (`f32` mid, side).
//! `faces_layout_is_exactly_this` below asserts a literal buffer and
//! `src/lib/faceBridge.test.ts` decodes the same one.
//!
//! ⚠ **A spectrum here is calibrated, not pretty**: each 1/6-octave band
//! reads its LOUDEST bin (`wavelyne_studio::analysis::Spectrum`, Hann, 4,096
//! points), so a −20 dBFS sine reads −20 dB in its band, within the window's
//! 1.42 dB scalloping. The roadmap's check 9: *"the difference between a
//! calibrated analyser and a moving picture."* The fall is the page's — this
//! sends what was measured, and the ballistics are a drawing decision.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use wavelyne_studio::analysis::{band_centre_hz, Spectrum, BANDS};

use crate::faces::{Entry, FaceBank, FaceSlot, MAX_SHOWN};
use crate::rack::DeviceKey;

/// `RFAC`, read as a little-endian `u32`.
pub const FACES_MAGIC: u32 = 0x5246_4143;
/// ⛔ The layout this writes. The page refuses one it does not know.
pub const FACES_LAYOUT_VERSION: u32 = 1;
/// Bytes before the first face.
pub const HEADER_BYTES: usize = 16;
/// Bytes of one face before its entries.
pub const FACE_HEADER_BYTES: usize = 56;
/// Bytes per history entry.
pub const ENTRY_BYTES: usize = 16;
/// How many bands a spectrum carries: 1/6-octave, 20 Hz to 20 kHz.
pub const SPECTRUM_BANDS: usize = BANDS;
/// How many points the scope carries.
pub const SCOPE_POINTS: usize = 128;
/// ⛔ The most history entries one answer carries — a window back from a
/// long hide takes the newest, and is told how many it lost.
pub const HISTORY_SENT: usize = 512;

/// ⛔ A face asks for its spectrum, in and out.
pub const NEED_SPECTRUM: u32 = 1;
/// ⛔ A face asks for its stereo field: the scope and the correlation.
pub const NEED_STEREO: u32 = 2;

/// ⛔ A face the window asked for found no slot — the bank is full. Said, so
/// the face draws "not live" rather than a still picture that looks live.
pub const FLAG_FULL: u32 = 1;

/// ⛔ How long a window may stop asking before its faces are let go.
pub const WINDOW_PATIENCE: Duration = Duration::from_secs(2);

/// The spectrum's size: 85 ms and 11.7 Hz a bin at 48 kHz.
const FFT_SIZE: usize = 4_096;
/// The stretch the scope and the measured correlation are taken over.
const SCOPE_WINDOW: usize = 1_024;
/// ⚠ A level below this (−60 dBFS) has nothing to take off: a device that
/// reports no reduction reads 0 there rather than the gap to its noise floor.
const GAP_FLOOR: f32 = 0.001;

/// ⛔ **One face a window draws**, as its request names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want {
    /// The device, its id's sixteen bytes.
    pub device: [u8; 16],
    /// The history cursor this window last read; `0` the first time.
    pub since: u64,
    /// [`NEED_SPECTRUM`], [`NEED_STEREO`], or neither.
    pub needs: u32,
}

/// ⛔ **A request's faces**, from `d=<id>.<since>.<needs>,…`.
///
/// ⚠ **Untrusted** — it arrives from a page. An item that does not parse is
/// dropped, never guessed at; at most [`MAX_SHOWN`] are read; anything after
/// the `d=` list is ignored.
#[must_use]
pub fn parse_query(query: &str) -> Vec<Want> {
    let Some(list) = query.split('&').find_map(|pair| pair.strip_prefix("d=")) else {
        return Vec::new();
    };
    list.split(',')
        .filter_map(|item| {
            let mut parts = item.split('.');
            let device = parse_id(parts.next()?)?;
            let since = parts.next().map_or(Some(0), |text| text.parse().ok())?;
            let needs = parts.next().map_or(Some(0), |text| text.parse().ok())?;
            parts.next().is_none().then_some(Want {
                device,
                since,
                needs: needs & (NEED_SPECTRUM | NEED_STEREO),
            })
        })
        .take(MAX_SHOWN)
        .collect()
}

/// A hyphenated (or bare) UUID's sixteen bytes. ⚠ Exactly 32 hex digits.
fn parse_id(text: &str) -> Option<[u8; 16]> {
    let digits: Vec<u8> = text.bytes().filter(|byte| *byte != b'-').collect();
    if digits.len() != 32 || text.len() > 36 {
        return None;
    }
    let mut bytes = [0_u8; 16];
    for (at, pair) in digits.chunks(2).enumerate() {
        let high = char::from(pair[0]).to_digit(16)?;
        let low = char::from(pair[1]).to_digit(16)?;
        bytes[at] = u8::try_from(high * 16 + low).ok()?;
    }
    Some(bytes)
}

/// One window, and what it last asked for.
#[derive(Debug)]
struct Window {
    label: String,
    wants: Vec<Want>,
    seen: Instant,
}

/// Everything the desk keeps, behind its one lock.
struct Desk {
    windows: Vec<Window>,
    /// What the bank was last told to show.
    shown: Vec<DeviceKey>,
    /// ⚠ Built the first time a face asks for a spectrum — 4,096 points of
    /// tables a session that never opens an EQ never pays for.
    spectrum: Option<Spectrum>,
    bins: Vec<f32>,
    output: Vec<f32>,
    side: Vec<f32>,
    input: Vec<f32>,
    entries: Vec<Entry>,
}

/// ⛔⛔ **The desk the faces are served from** — one per process, beside the
/// meter's `Fanout`. ⚠ A `Mutex`, and the audio thread never touches it.
pub struct FaceDesk<'bank> {
    bank: &'bank FaceBank,
    inside: Mutex<Desk>,
}

impl std::fmt::Debug for FaceDesk<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FaceDesk")
            .field("bank", self.bank)
            .finish_non_exhaustive()
    }
}

impl<'bank> FaceDesk<'bank> {
    /// A desk over `bank`, with no window asking yet.
    #[must_use]
    pub fn new(bank: &'bank FaceBank) -> Self {
        Self {
            bank,
            inside: Mutex::new(Desk {
                windows: Vec::new(),
                shown: Vec::new(),
                spectrum: None,
                bins: Vec::new(),
                output: Vec::new(),
                side: Vec::new(),
                input: Vec::new(),
                entries: Vec::new(),
            }),
        }
    }

    /// ⛔⛔ **One window's poll: its faces, shown and measured, as bytes.**
    ///
    /// `label` is the webview's own (Tauri's, never the page's); `query` the
    /// request's. ⚠ Off the audio thread — on the thread that serves the
    /// window's requests — and short: the analyses run only for the faces this
    /// window asked for, and only what each asked for.
    #[must_use]
    pub fn serve(&self, label: &str, query: &str, now: Instant) -> Vec<u8> {
        let wants = parse_query(query);
        let mut desk = match self.inside.lock() {
            Ok(desk) => desk,
            // ⚠ A panic in another poll is not a reason to stop drawing.
            Err(poisoned) => poisoned.into_inner(),
        };
        match desk.windows.iter_mut().find(|window| window.label == label) {
            Some(window) => {
                window.wants.clone_from(&wants);
                window.seen = now;
            }
            None => desk.windows.push(Window {
                label: label.to_owned(),
                wants: wants.clone(),
                seen: now,
            }),
        }
        // ⛔ A window that stopped asking, or asks for nothing, shows nothing.
        desk.windows.retain(|window| {
            !window.wants.is_empty()
                && now.saturating_duration_since(window.seen) <= WINDOW_PATIENCE
        });
        let mut union: Vec<DeviceKey> = Vec::new();
        for want in desk.windows.iter().flat_map(|window| &window.wants) {
            let key = DeviceKey::Device(want.device);
            if !union.contains(&key) {
                union.push(key);
            }
        }
        if union != desk.shown {
            self.bank.show(&union);
            desk.shown = union;
        }

        let mut out = Vec::with_capacity(HEADER_BYTES + wants.len() * 2_048);
        put_u32(&mut out, FACES_MAGIC);
        put_u32(&mut out, FACES_LAYOUT_VERSION);
        put_u32(&mut out, 0);
        put_u32(&mut out, 0);
        let mut count = 0_u32;
        let mut flags = 0_u32;
        for want in &wants {
            match self.bank.face(DeviceKey::Device(want.device)) {
                Some(face) => {
                    write_face(&mut out, &mut desk, face, want);
                    count += 1;
                }
                None => flags |= FLAG_FULL,
            }
        }
        out[8..12].copy_from_slice(&count.to_le_bytes());
        out[12..16].copy_from_slice(&flags.to_le_bytes());
        out
    }
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// A linear level in dBFS.
fn db(level: f32) -> f32 {
    20.0 * level.max(1e-9).log10()
}

/// ⛔ **The gain a device took off, read from what went in and what came out**
/// — for one that reports none (a gate, a de-esser, a transient shaper). ⚠ An
/// amount, never negative; nothing below [`GAP_FLOOR`] in is nothing to take.
#[must_use]
pub fn level_gap_db(level_in: f32, level_out: f32) -> f32 {
    if level_in <= GAP_FLOOR {
        0.0
    } else {
        (db(level_in) - db(level_out)).max(0.0)
    }
}

/// One face's record — see the module's layout.
fn write_face(out: &mut Vec<u8>, desk: &mut Desk, face: &FaceSlot, want: &Want) {
    let Desk {
        spectrum,
        bins,
        output,
        side,
        input,
        entries,
        ..
    } = desk;
    entries.resize(HISTORY_SENT, Entry::default());
    let read = face.history(want.since, entries);
    for entry in &mut entries[..read.filled] {
        if entry.reduction_db.is_nan() {
            entry.reduction_db = level_gap_db(entry.level_in, entry.level_out);
        }
    }

    let rate = face.sample_rate();
    // ⛔ The spectrum, in and out, where the face draws one.
    let mut bands_in = [0.0_f32; SPECTRUM_BANDS];
    let mut bands_out = [0.0_f32; SPECTRUM_BANDS];
    let mut has_spectrum = false;
    if want.needs & NEED_SPECTRUM != 0 && rate > 0.0 {
        for buffer in [&mut *output, &mut *side, &mut *input] {
            buffer.resize(FFT_SIZE, 0.0);
        }
        let filled = face.signal(output, side, input);
        if filled > 0 {
            let analyser = spectrum.get_or_insert_with(|| Spectrum::new(FFT_SIZE));
            bins.resize(analyser.bins(), 0.0);
            analyser.analyze(&input[..filled], bins);
            band_peaks(bins, rate, FFT_SIZE, &mut bands_in);
            analyser.analyze(&output[..filled], bins);
            band_peaks(bins, rate, FFT_SIZE, &mut bands_out);
            has_spectrum = true;
        }
    }
    // ⛔ The stereo field: the scope's points and, where the device reports
    // no correlation, the one measured from what came out.
    let mut scope = [(0.0_f32, 0.0_f32); SCOPE_POINTS];
    let mut points = 0;
    let mut correlation = face.correlation();
    if want.needs & NEED_STEREO != 0 {
        for buffer in [&mut *output, &mut *side, &mut *input] {
            buffer.resize(SCOPE_WINDOW, 0.0);
        }
        let filled = face.signal(
            &mut output[..SCOPE_WINDOW],
            &mut side[..SCOPE_WINDOW],
            &mut input[..SCOPE_WINDOW],
        );
        if filled > 0 {
            let step = (filled / SCOPE_POINTS).max(1);
            for (point, at) in scope.iter_mut().zip((0..filled).step_by(step)) {
                *point = (output[at], side[at]);
                points += 1;
            }
            if correlation.is_none() {
                correlation = measured_correlation(&output[..filled], &side[..filled]);
            }
        }
    }

    out.extend_from_slice(&want.device);
    out.extend_from_slice(&read.cursor.to_le_bytes());
    put_u32(out, u32::try_from(read.filled).unwrap_or(u32::MAX));
    put_u32(
        out,
        if has_spectrum {
            u32::try_from(SPECTRUM_BANDS).unwrap_or(0)
        } else {
            0
        },
    );
    put_u32(out, u32::try_from(points).unwrap_or(0));
    put_f32(out, rate);
    put_f32(out, face.tempo());
    let (numerator, denominator) = face.time_sig();
    put_u32(out, (u32::from(numerator) << 16) | u32::from(denominator));
    put_f32(out, correlation.unwrap_or(f32::NAN));
    put_u32(out, u32::try_from(read.lost).unwrap_or(u32::MAX));
    for entry in &entries[..read.filled] {
        put_f32(out, entry.frames);
        put_f32(out, entry.level_in);
        put_f32(out, entry.level_out);
        put_f32(out, entry.reduction_db);
    }
    if has_spectrum {
        for value in bands_in.iter().chain(&bands_out) {
            put_f32(out, *value);
        }
    }
    for (mid, side) in &scope[..points] {
        put_f32(out, *mid);
        put_f32(out, *side);
    }
}

/// ⛔ **Each band's loudest bin**, so a sine reads its own level in its band
/// (the analysis' bins read a bin-centred full-scale sine at 0 dB). ⚠ A band
/// narrower than a bin — the lowest few at 4,096 points — reads the spectrum
/// interpolated at its centre, never a hole.
fn band_peaks(bin_db: &[f32], rate: f32, size: usize, out: &mut [f32; SPECTRUM_BANDS]) {
    #[allow(clippy::cast_precision_loss)]
    let width = rate / size as f32;
    let edge = 10_f32.powf(1.0 / 40.0);
    for (band, value) in out.iter_mut().enumerate() {
        let centre = band_centre_hz(band);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (first, end) = (
            ((centre / edge) / width).ceil() as usize,
            (((centre * edge) / width).ceil() as usize).min(bin_db.len()),
        );
        *value = if first < end {
            bin_db[first..end]
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max)
        } else {
            let at = centre / width;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let below = (at.floor() as usize).min(bin_db.len().saturating_sub(1));
            let above = (below + 1).min(bin_db.len().saturating_sub(1));
            #[allow(clippy::cast_precision_loss)]
            let share = at - below as f32;
            match (bin_db.get(below), bin_db.get(above)) {
                (Some(low), Some(high)) => low + (high - low) * share,
                _ => wavelyne_studio::util::FLOOR_DB,
            }
        };
    }
}

/// The correlation of `L = mid + side` and `R = mid − side`, as a phase meter
/// reads it — or `None` when there is nothing there to correlate.
fn measured_correlation(mid: &[f32], side: &[f32]) -> Option<f32> {
    let (mut lr, mut ll, mut rr) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (&m, &s) in mid.iter().zip(side) {
        let (left, right) = (f64::from(m + s), f64::from(m - s));
        lr += left * right;
        ll += left * left;
        rr += right * right;
    }
    let norm = (ll * rr).sqrt();
    #[allow(clippy::cast_possible_truncation)]
    let measured = (norm > 1e-12 && norm.is_finite()).then(|| (lr / norm).clamp(-1.0, 1.0) as f32);
    measured
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::faces::Shown;
    use wavelyne_dsp::device::Context;

    const ID: &str = "00112233-4455-6677-8899-aabbccddeeff";
    const BYTES: [u8; 16] = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];

    /// The `u32` at `at`, as a count.
    fn count(bytes: &[u8], at: usize) -> usize {
        let word = u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        usize::try_from(word).unwrap_or(usize::MAX)
    }

    /// The `f32` at `at`.
    fn float(bytes: &[u8], at: usize) -> f32 {
        f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
    }

    /// Runs one planar block of `left`/`right` through the face of `key`, as
    /// the rack does around a device that changes nothing.
    fn feed(bank: &FaceBank, key: DeviceKey, left: &[f64], right: &[f64], reduction: Option<f64>) {
        let mut shown = Shown::default();
        let Some(face) = shown.face(bank, Some(key)) else {
            panic!("the face is not shown");
        };
        let block: Vec<f64> = left.iter().chain(right).copied().collect();
        let context = Context {
            sample_rate: 48_000.0,
            tempo_bpm: 120.0,
            time_sig: (4, 4),
            ..Context::default()
        };
        let level = face.take_in(&block);
        face.take_out(&block, level, reduction, None, &context);
    }

    #[test]
    fn a_query_is_read_and_garbage_is_dropped() {
        let wants = parse_query(&format!("d={ID}.42.3,not-a-device.1.1,{ID}.x.1"));
        assert_eq!(
            wants,
            vec![Want {
                device: BYTES,
                since: 42,
                needs: NEED_SPECTRUM | NEED_STEREO,
            }]
        );
        // ⚠ A bare id is cursor 0 and needs nothing; unknown need bits drop.
        assert_eq!(
            parse_query(&format!("x=1&d={ID}")),
            vec![Want {
                device: BYTES,
                since: 0,
                needs: 0,
            }]
        );
        assert_eq!(parse_query(&format!("d={ID}.0.255"))[0].needs, 3);
        assert!(parse_query("").is_empty());
        assert!(parse_query("d=").is_empty());
        // ⛔ At most the bank's worth.
        let many = vec![ID; 40].join(",");
        assert_eq!(parse_query(&format!("d={many}")).len(), MAX_SHOWN);
    }

    #[test]
    fn faces_layout_is_exactly_this() {
        // ⛔ The literal `src/lib/faceBridge.test.ts` decodes. Move a field and
        // one of the two goes red.
        let bank = FaceBank::new();
        let desk = FaceDesk::new(&bank);
        // The first poll shows the face; nothing has run through it yet.
        let empty = desk.serve("main", &format!("d={ID}.0.0"), Instant::now());
        assert_eq!(empty.len(), HEADER_BYTES + FACE_HEADER_BYTES);
        feed(
            &bank,
            DeviceKey::Device(BYTES),
            &[0.5, -0.25],
            &[0.5, -0.25],
            Some(-3.0),
        );
        let bytes = desk.serve("main", &format!("d={ID}.0.0"), Instant::now());

        let mut expected: Vec<u8> = Vec::new();
        expected.extend_from_slice(&[0x43, 0x41, 0x46, 0x52]); // magic
        expected.extend_from_slice(&[1, 0, 0, 0]); // version
        expected.extend_from_slice(&[1, 0, 0, 0]); // one face
        expected.extend_from_slice(&[0, 0, 0, 0]); // flags
        expected.extend_from_slice(&BYTES); // the device
        expected.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0]); // cursor 1
        expected.extend_from_slice(&[1, 0, 0, 0]); // one entry
        expected.extend_from_slice(&[0, 0, 0, 0]); // no bands
        expected.extend_from_slice(&[0, 0, 0, 0]); // no scope
        expected.extend_from_slice(&48_000.0_f32.to_le_bytes());
        expected.extend_from_slice(&120.0_f32.to_le_bytes());
        expected.extend_from_slice(&[4, 0, 4, 0]); // 4/4
        expected.extend_from_slice(&f32::NAN.to_le_bytes()); // no correlation
        expected.extend_from_slice(&[0, 0, 0, 0]); // nothing lost
        expected.extend_from_slice(&2.0_f32.to_le_bytes()); // frames
        expected.extend_from_slice(&0.5_f32.to_le_bytes()); // level in
        expected.extend_from_slice(&0.5_f32.to_le_bytes()); // level out
        expected.extend_from_slice(&3.0_f32.to_le_bytes()); // reduction
        assert_eq!(bytes, expected);
        // ⚠ The literal, spelled out once more for the page's test to copy.
        assert_eq!(
            bytes
                .iter()
                .map(|byte| format!("{byte}"))
                .collect::<Vec<_>>()
                .join(","),
            "67,65,70,82,1,0,0,0,1,0,0,0,0,0,0,0,0,17,34,51,68,85,102,119,136,153,170,187,204,\
             221,238,255,1,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,128,59,71,0,0,240,66,4,0,4,\
             0,0,0,192,127,0,0,0,0,0,0,0,64,0,0,0,63,0,0,0,63,0,0,64,64"
        );
    }

    #[test]
    fn a_window_that_stops_asking_lets_its_faces_go() {
        let bank = FaceBank::new();
        let desk = FaceDesk::new(&bank);
        let start = Instant::now();
        let _ = desk.serve("detached", &format!("d={ID}"), start);
        assert_eq!(bank.shown(), 1);
        // Another window asks for nothing, well inside the patience: kept.
        let _ = desk.serve("main", "d=", start + Duration::from_millis(500));
        assert_eq!(bank.shown(), 1);
        // ⛔ Past it, the silent window's face is let go.
        let _ = desk.serve(
            "main",
            "d=",
            start + WINDOW_PATIENCE + Duration::from_millis(1),
        );
        assert_eq!(bank.shown(), 0);
        // ⛔ And asking for nothing lets go at once.
        let _ = desk.serve("main", &format!("d={ID}"), start);
        assert_eq!(bank.shown(), 1);
        let _ = desk.serve("main", "d=", start);
        assert_eq!(bank.shown(), 0);
    }

    #[test]
    fn a_face_past_the_bank_is_flagged_not_drawn() {
        let bank = FaceBank::new();
        let desk = FaceDesk::new(&bank);
        let ids: Vec<String> = (0..MAX_SHOWN).map(|n| format!("{n:032x}")).collect();
        let _ = desk.serve("one", &format!("d={}", ids.join(",")), Instant::now());
        let bytes = desk.serve("two", &format!("d={ID}"), Instant::now());
        assert_eq!(bytes[8..12], [0, 0, 0, 0], "a face was drawn with no slot");
        assert_eq!(bytes[12..16], FLAG_FULL.to_le_bytes());
    }

    #[test]
    fn a_device_that_reports_no_reduction_reads_it_from_its_levels() {
        assert!((level_gap_db(1.0, 0.5) - 6.0206).abs() < 1e-3);
        assert_eq!(level_gap_db(0.5, 1.0), 0.0, "a gain is not a reduction");
        assert_eq!(
            level_gap_db(0.0005, 0.0),
            0.0,
            "below −60 dBFS there is nothing to take"
        );
        let bank = FaceBank::new();
        let desk = FaceDesk::new(&bank);
        let _ = desk.serve("main", &format!("d={ID}"), Instant::now());
        let mut shown = Shown::default();
        let Some(face) = shown.face(&bank, Some(DeviceKey::Device(BYTES))) else {
            panic!("the face is not shown");
        };
        face.take_out(&[0.25, 0.25], 1.0, None, None, &Context::default());
        let bytes = desk.serve("main", &format!("d={ID}"), Instant::now());
        let reduction = float(&bytes, HEADER_BYTES + FACE_HEADER_BYTES + 12);
        assert!((reduction - 12.041).abs() < 1e-2, "read {reduction} dB");
    }

    #[test]
    fn a_sine_reads_its_own_level_in_its_band() {
        // ⛔ The roadmap's check 9: a −20 dBFS sine at 1 kHz reads −20 dB at
        // 1 kHz — a calibrated analyser rather than a moving picture.
        let bank = FaceBank::new();
        let desk = FaceDesk::new(&bank);
        let _ = desk.serve("main", &format!("d={ID}.0.1"), Instant::now());
        let amplitude = 10_f64.powf(-20.0 / 20.0);
        let sine: Vec<f64> = (0..FFT_SIZE)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / 48_000.0;
                amplitude * (std::f64::consts::TAU * 1_000.0 * t).sin()
            })
            .collect();
        feed(&bank, DeviceKey::Device(BYTES), &sine, &sine, None);
        let bytes = desk.serve("main", &format!("d={ID}.0.1"), Instant::now());
        let face = HEADER_BYTES;
        let entries = count(&bytes, face + 24);
        assert_eq!(count(&bytes, face + 28), SPECTRUM_BANDS);
        let base = face + FACE_HEADER_BYTES + entries * ENTRY_BYTES;
        // Band 34 is 1 kHz; two octaves down is far below it.
        let in_1k = float(&bytes, base + 34 * 4);
        let out_1k = float(&bytes, base + (SPECTRUM_BANDS + 34) * 4);
        assert!((in_1k + 20.0).abs() <= 1.5, "1 kHz read {in_1k} dBFS in");
        assert!((out_1k + 20.0).abs() <= 1.5, "1 kHz read {out_1k} dBFS out");
        let away = float(&bytes, base + (SPECTRUM_BANDS + 22) * 4);
        assert!(away < -60.0, "two octaves down read {away} dBFS");
    }

    #[test]
    fn a_mono_sound_is_one_line_and_correlates_fully() {
        let bank = FaceBank::new();
        let desk = FaceDesk::new(&bank);
        let _ = desk.serve("main", &format!("d={ID}.0.2"), Instant::now());
        let wave: Vec<f64> = (0..SCOPE_WINDOW)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / 48_000.0;
                0.5 * (std::f64::consts::TAU * 300.0 * t).sin()
            })
            .collect();
        let flipped: Vec<f64> = wave.iter().map(|s| -s).collect();
        feed(&bank, DeviceKey::Device(BYTES), &wave, &wave, None);
        let bytes = desk.serve("main", &format!("d={ID}.0.2"), Instant::now());
        let face = HEADER_BYTES;
        let mono = float(&bytes, face + 48);
        assert!((mono - 1.0).abs() < 1e-4, "mono correlated {mono}");
        let points = count(&bytes, face + 32);
        assert_eq!(points, SCOPE_POINTS);
        let base = bytes.len() - points * 8;
        for point in 0..points {
            assert!(
                float(&bytes, base + point * 8 + 4).abs() < 1e-6,
                "a mono point left the centre line"
            );
        }
        // ⚠ One side inverted: −1.
        feed(&bank, DeviceKey::Device(BYTES), &wave, &flipped, None);
        let bytes = desk.serve("main", &format!("d={ID}.0.2"), Instant::now());
        let inverted = float(&bytes, face + 48);
        assert!(
            (inverted + 1.0).abs() < 1e-4,
            "inverted correlated {inverted}"
        );
    }
}
