//! ⛔⛔ **The export: a table as a `.wav` in the common layout** (TASK-663) — and the one thing
//! the import needs from a table file that its audio does not say: its frame size.
//!
//! ## What is written ([`encode`])
//!
//! A RIFF/WAVE file of one channel of **32-bit floats** — the very bits the editor holds, so a
//! table exported and imported again comes back to the bit (`Frames::samples`) — its frames of
//! [`FRAME`] samples end to end, with:
//!
//! - `fmt ` — IEEE float, one channel, 32 bits, at [`RATE`] (a table has no rate of its own; any
//!   rate plays it the same, frame by frame), with its 18-byte extension as the format asks of a
//!   float file;
//! - `fact` — the sample count, as the format asks of a non-integer file;
//! - a **frame-size marker** chunk ([`MARKER`]) — `<!>` and the frame size in digits — the
//!   marker other wavetable synths write to say how long a frame is, so they read ours with the
//!   right frame size too;
//! - `data` — the samples, little-endian.
//!
//! ## What is read ([`frame_size`])
//!
//! Only the marker: the app decodes a file's audio through its one decoder, and the editor reads
//! the frame size here so a table of 4,096-sample frames (or any other size) comes in as frames,
//! resampled (`import::layout`). ⛔ The bytes are untrusted: every chunk length is bounded by
//! what is there, and anything malformed is simply no marker.

use super::Frames;
use crate::table::FRAME;

/// ⛔ The rate written in the header.
pub const RATE: u32 = 48_000;

/// ⛔ The frame-size marker chunk's id.
pub const MARKER: [u8; 4] = *b"clm ";

/// The most digits a frame size is read from.
const DIGITS: usize = 6;

/// ⛔⛔ **The table as a `.wav`**, in the common layout.
#[must_use]
pub fn encode(frames: &Frames) -> Vec<u8> {
    let samples = frames.samples();
    let data = u32::try_from(samples.len() * 4).unwrap_or(u32::MAX);
    let marker = format!("<!>{FRAME}");
    let marker_len = u32::try_from(marker.len()).unwrap_or(0);
    let pad = marker.len() % 2;
    // RIFF size: "WAVE" + fmt (8 + 18) + fact (8 + 4) + marker (8 + len + pad) + data (8 + n).
    let riff = 4 + 26 + 12 + 8 + marker_len + u32::try_from(pad).unwrap_or(0) + 8 + data;
    let mut out = Vec::with_capacity(riff as usize + 8);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    // fmt: IEEE float, mono, RATE, 4 bytes a frame, 32 bits, no extra.
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&18_u32.to_le_bytes());
    out.extend_from_slice(&3_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4_u16.to_le_bytes());
    out.extend_from_slice(&32_u16.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    // fact: the sample count.
    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(
        &u32::try_from(samples.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    // The frame-size marker.
    out.extend_from_slice(&MARKER);
    out.extend_from_slice(&marker_len.to_le_bytes());
    out.extend_from_slice(marker.as_bytes());
    if pad == 1 {
        out.push(0);
    }
    // data.
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// ⛔ **A table file's frame size, from its marker** — `None` for a file without one (or with
/// one this does not read), which the editor then takes as the common [`FRAME`].
#[must_use]
pub fn frame_size(bytes: &[u8]) -> Option<usize> {
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return None;
    }
    let mut at = 12_usize;
    while let Some(header) = bytes.get(at..at + 8) {
        let id = &header[..4];
        let length = usize::try_from(u32::from_le_bytes([
            header[4], header[5], header[6], header[7],
        ]))
        .ok()?;
        let start = at + 8;
        let end = start.checked_add(length)?;
        if id == MARKER {
            let payload = bytes.get(start..end)?;
            let digits = payload.strip_prefix(b"<!>")?;
            let digits: Vec<u8> = digits
                .iter()
                .copied()
                .take_while(u8::is_ascii_digit)
                .take(DIGITS)
                .collect();
            let size: usize = core::str::from_utf8(&digits).ok()?.parse().ok()?;
            return (size > 0).then_some(size);
        }
        // Chunks sit on even offsets: an odd length has a pad byte after it.
        at = end.checked_add(length % 2)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::edit::import::layout;
    use crate::testing::TestFourier;

    /// ⚠ A test's own reading of what [`encode`] writes: the `data` chunk's floats. (The app
    /// reads exports through its one decoder; `wavelyne-app`'s test does that round trip too.)
    fn data_of(bytes: &[u8]) -> Vec<f32> {
        let mut at = 12;
        while at + 8 <= bytes.len() {
            let length =
                u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]])
                    as usize;
            if &bytes[at..at + 4] == b"data" {
                return bytes[at + 8..at + 8 + length]
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    .collect();
            }
            at += 8 + length + length % 2;
        }
        Vec::new()
    }

    /// A table of every kind of value a float can be that a table holds.
    fn awkward() -> Frames {
        let samples: Vec<f32> = (0..FRAME * 3)
            .map(|n| match n % 7 {
                0 => f32::MIN_POSITIVE,
                1 => -0.0,
                2 => 1.0 - f32::EPSILON,
                3 => -1.0,
                4 => 1e-40, // subnormal
                _ => ((n * 2_654_435_761) % 1_000_003) as f32 / 500_001.5 - 1.0,
            })
            .collect();
        Frames::from_samples(&samples).expect("whole frames")
    }

    #[test]
    fn a_table_exported_and_imported_round_trips_bit_identical() {
        // ⛔⛔ TASK-663's Verify.
        let table = awkward();
        let bytes = encode(&table);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        let riff = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        assert_eq!(riff + 8, bytes.len());
        assert_eq!(frame_size(&bytes), Some(FRAME));
        let back = layout(
            &data_of(&bytes),
            frame_size(&bytes).unwrap_or(FRAME),
            &mut TestFourier,
        )
        .expect("whole frames");
        assert_eq!(back.count(), table.count());
        for (a, b) in back.samples().iter().zip(table.samples()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        // …and so does the table the oscillator plays from it.
        assert_eq!(back.build(&mut TestFourier), table.build(&mut TestFourier));
    }

    #[test]
    fn the_header_says_what_a_float_file_must() {
        let bytes = encode(&Frames::silent(1));
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(
            u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
            18
        );
        assert_eq!(u16::from_le_bytes([bytes[20], bytes[21]]), 3, "IEEE float");
        assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 1, "one channel");
        assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 32, "32 bits");
        assert_eq!(&bytes[38..42], b"fact");
        assert_eq!(data_of(&bytes).len(), FRAME);
    }

    #[test]
    fn a_marker_says_the_frame_size_and_anything_malformed_says_nothing() {
        let with = |payload: &[u8]| {
            let mut bytes = b"RIFF\0\0\0\0WAVE".to_vec();
            bytes.extend_from_slice(b"junk");
            bytes.extend_from_slice(&3_u32.to_le_bytes());
            bytes.extend_from_slice(b"abc\0");
            bytes.extend_from_slice(&MARKER);
            bytes.extend_from_slice(&u32::try_from(payload.len()).expect("small").to_le_bytes());
            bytes.extend_from_slice(payload);
            bytes
        };
        assert_eq!(frame_size(&with(b"<!>4096 01000000 table")), Some(4_096));
        assert_eq!(frame_size(&with(b"<!>256")), Some(256));
        assert_eq!(frame_size(&with(b"<!>")), None);
        assert_eq!(frame_size(&with(b"<!>0")), None);
        assert_eq!(frame_size(&with(b"2048")), None);
        assert_eq!(frame_size(&with(b"<!>99999999999999999999")), Some(999_999));
        assert_eq!(frame_size(b"RIFF"), None);
        assert_eq!(frame_size(b"not a wave file at all"), None);
        // A length past the end, or a huge one, is no marker and no panic.
        let mut long = with(b"<!>512");
        let at = long.len() - 10;
        long[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(frame_size(&long), None);
        let mut cut = with(b"<!>512");
        cut.truncate(cut.len() - 2);
        assert_eq!(frame_size(&cut), None);
    }
}
