//! A render as a WAV file: 48 kHz, 24-bit PCM, little-endian, the canonical
//! 44-byte header — what `drumsynth render` writes and `drumsynth manifest`
//! hashes.
//!
//! Each sample is rounded plainly (no dither: dither is noise, and noise
//! from a generator would be one more thing to seed) and clamped to 24 bits.

use crate::{Render, RATE};

/// The largest 24-bit sample.
const FULL: f64 = 8_388_607.0;

/// `render` as a 24-bit PCM WAV file's bytes.
pub fn encode_24(render: &Render) -> Vec<u8> {
    let channels = render.channels.len();
    let frames = render.channels.first().map_or(0, Vec::len);
    let data = (frames * channels * 3) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&(channels as u16).to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * channels as u32 * 3).to_le_bytes());
    out.extend_from_slice(&(channels as u16 * 3).to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for i in 0..frames {
        for ch in &render.channels {
            let s = libm::round(f64::from(ch[i]) * FULL).clamp(-FULL - 1.0, FULL) as i32;
            out.extend_from_slice(&s.to_le_bytes()[..3]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_has_the_canonical_header_and_24_bit_samples() {
        let r = Render {
            channels: vec![vec![0.0, 1.0, -1.0, 0.5], vec![2.0, -2.0, 0.25, -0.25]],
        };
        let b = encode_24(&r);
        assert_eq!(b.len(), 44 + 4 * 2 * 3);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 36 + 24);
        assert_eq!(&b[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes([b[22], b[23]]), 2);
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), 48_000);
        assert_eq!(
            u32::from_le_bytes(b[28..32].try_into().unwrap()),
            48_000 * 6
        );
        assert_eq!(u16::from_le_bytes([b[32], b[33]]), 6);
        assert_eq!(u16::from_le_bytes([b[34], b[35]]), 24);
        assert_eq!(&b[36..40], b"data");
        let sample = |k: usize| {
            let o = 44 + k * 3;
            i32::from_le_bytes([b[o], b[o + 1], b[o + 2], 0]) << 8 >> 8
        };
        // Interleaved: L0 R0 L1 R1 …; ±2.0 clamped to the 24-bit limits.
        assert_eq!(sample(0), 0);
        assert_eq!(sample(1), 8_388_607);
        assert_eq!(sample(2), 8_388_607);
        assert_eq!(sample(3), -8_388_608);
        assert_eq!(sample(4), -8_388_607);
        assert_eq!(sample(6), 4_194_304);
    }
}
