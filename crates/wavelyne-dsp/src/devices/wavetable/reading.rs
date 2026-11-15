//! ⛔⛔ **What the face reads of the synth now** (TASK-674) — the engine's [`Glance`] packed into
//! the eight readings a shown face is handed after each block (`StockDevice::readings`).
//!
//! ▶ Eight numbers are too few for a synth: a voice count, a note, three positions, four
//! envelopes, ten LFOs and two cutoffs. So each reading carries three bytes, as an integer under
//! 2²⁴ — exact in an `f32`, never a bit pattern a float could bend (Wavelyne EQ's movements ride
//! the same way). The app unpacks them with [`unpack`]; nothing else reads them.
//!
//! | reading | bytes |
//! |---|---|
//! | 0 | voices (0–63) · the newest note (7 bits) and whether there is one · oscillators on (3 bits) · filters on (2 bits) · envelopes 2–4 run (3 bits) |
//! | 1 | oscillators 1–3's positions, `0 ..= 1` over `0 ..= 255` |
//! | 2 | envelopes 1–3's levels, `0 ..= 1` |
//! | 3 | envelope 4's level · filter 1's and 2's cutoffs, 20 Hz–20 kHz on a log scale |
//! | 4–6 | LFOs 1–9, `−1 ..= 1` |
//! | 7 | LFO 10 · which LFOs run (10 bits) |
//!
//! ⚠ A byte is a 256th of its range: plenty to draw a line where a voice is, never a value a
//! control is read back from.

use wavelyne_wavetable::{Glance, OSCILLATORS};

use crate::device::READINGS;

/// The lowest cutoff a byte says, Hz.
const LOW_HZ: f64 = 20.0;
/// The highest.
const HIGH_HZ: f64 = 20_000.0;

/// A `0 ..= 1` value as a byte.
fn byte(value: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    step.min(255)
}

/// A byte as its `0 ..= 1` value.
fn unit(step: u32) -> f64 {
    f64::from(step & 0xFF) / 255.0
}

/// A `−1 ..= 1` value as a byte.
fn bipolar(value: f64) -> u32 {
    byte(value * 0.5 + 0.5)
}

/// A byte as its `−1 ..= 1` value.
fn from_bipolar(step: u32) -> f64 {
    unit(step) * 2.0 - 1.0
}

/// A cutoff as a byte across 20 Hz–20 kHz, log.
fn hertz(hz: f64) -> u32 {
    let share = (hz.max(LOW_HZ) / LOW_HZ).ln() / (HIGH_HZ / LOW_HZ).ln();
    byte(share)
}

/// A byte as its cutoff.
fn from_hertz(step: u32) -> f64 {
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(unit(step))
}

/// Three bytes as one reading.
fn three(a: u32, b: u32, c: u32) -> f32 {
    let packed = (a & 0xFF) | ((b & 0xFF) << 8) | ((c & 0xFF) << 16);
    #[allow(clippy::cast_precision_loss)]
    let reading = packed as f32;
    reading
}

/// A reading as its 24 bits.
fn bits(reading: f32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let packed = if reading.is_finite() {
        reading.clamp(0.0, 16_777_215.0) as u32
    } else {
        0
    };
    packed
}

/// The bits of `flags` that are set, `count` of them.
fn mask(flags: impl Iterator<Item = bool>) -> u32 {
    flags
        .enumerate()
        .fold(0, |mask, (at, on)| if on { mask | (1 << at) } else { mask })
}

/// ⛔ **The glance as the eight readings.** The audio thread: arithmetic only.
pub fn pack(glance: &Glance, out: &mut [f32; READINGS]) {
    let voices = u32::try_from(glance.voices).unwrap_or(u32::MAX).min(63);
    let note = glance
        .note
        .map_or(0, |note| u32::from(note.min(127)) | 0x80);
    let oscillators = mask(glance.positions.iter().map(Option::is_some));
    let filters = mask(glance.cutoffs.iter().map(Option::is_some));
    let envelopes = mask(glance.envelopes[1..].iter().map(Option::is_some));
    let lfos = mask(glance.lfos.iter().map(Option::is_some));
    let flags = oscillators | (filters << 3) | (envelopes << 5);
    out[0] = three(voices, note, flags);
    let position = |n: usize| byte(glance.positions[n].unwrap_or(0.0));
    out[1] = three(position(0), position(1), position(2));
    let envelope = |n: usize| byte(glance.envelopes[n].unwrap_or(0.0));
    out[2] = three(envelope(0), envelope(1), envelope(2));
    let cutoff = |n: usize| hertz(glance.cutoffs[n].unwrap_or(LOW_HZ));
    out[3] = three(envelope(3), cutoff(0), cutoff(1));
    let lfo = |n: usize| bipolar(glance.lfos[n].unwrap_or(0.0));
    for (reading, first) in [(4, 0), (5, 3), (6, 6)] {
        out[reading] = three(lfo(first), lfo(first + 1), lfo(first + 2));
    }
    out[7] = three(lfo(9), lfos & 0xFF, lfos >> 8);
}

/// ⛔ **The eight readings as the glance** — what the app hands the face. A reading that is not
/// one of [`pack`]'s reads as nothing.
#[must_use]
pub fn unpack(readings: &[f32; READINGS]) -> Glance {
    let word = |at: usize| bits(readings[at]);
    let part = |at: usize, which: u32| (word(at) >> (8 * which)) & 0xFF;
    let flags = part(0, 2);
    let note = part(0, 1);
    let lfos = part(7, 1) | (part(7, 2) << 8);
    let on = |set: u32, at: usize| set & (1 << at) != 0;
    let mut glance = Glance {
        voices: usize::try_from(part(0, 0) & 63).unwrap_or(0),
        note: (note & 0x80 != 0).then(|| u8::try_from(note & 0x7F).unwrap_or(0)),
        ..Glance::default()
    };
    for n in 0..OSCILLATORS {
        glance.positions[n] = on(flags, n).then(|| unit(part(1, n as u32)));
    }
    for n in 0..2 {
        glance.cutoffs[n] = on(flags >> 3, n).then(|| from_hertz(part(3, n as u32 + 1)));
    }
    glance.envelopes[0] = glance.note.map(|_| unit(part(2, 0)));
    glance.envelopes[1] = on(flags >> 5, 0).then(|| unit(part(2, 1)));
    glance.envelopes[2] = on(flags >> 5, 1).then(|| unit(part(2, 2)));
    glance.envelopes[3] = on(flags >> 5, 2).then(|| unit(part(3, 0)));
    for n in 0..10 {
        let step = if n == 9 {
            part(7, 0)
        } else {
            part(4 + n / 3, (n % 3) as u32)
        };
        glance.lfos[n] = on(lfos, n).then(|| from_bipolar(step));
    }
    glance
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ A glance survives the readings to within a byte of each range, and what is not there
    /// stays not there.
    #[test]
    fn a_glance_survives_the_readings() {
        let glance = Glance {
            voices: 5,
            note: Some(67),
            positions: [Some(0.25), None, Some(1.0)],
            envelopes: [Some(0.8), None, Some(0.1), Some(0.0)],
            lfos: [
                Some(-1.0),
                None,
                Some(0.5),
                None,
                None,
                None,
                None,
                None,
                Some(0.2),
                Some(1.0),
            ],
            cutoffs: [None, Some(1_000.0)],
        };
        let mut readings = [0.0_f32; READINGS];
        pack(&glance, &mut readings);
        let back = unpack(&readings);
        assert_eq!(back.voices, 5);
        assert_eq!(back.note, Some(67));
        let near = |a: Option<f64>, b: Option<f64>, by: f64| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() <= by,
            (None, None) => true,
            _ => false,
        };
        for n in 0..OSCILLATORS {
            assert!(
                near(back.positions[n], glance.positions[n], 0.5 / 255.0),
                "{n}"
            );
        }
        for n in 0..4 {
            assert!(
                near(back.envelopes[n], glance.envelopes[n], 0.5 / 255.0),
                "{n}"
            );
        }
        for n in 0..10 {
            assert!(near(back.lfos[n], glance.lfos[n], 1.0 / 255.0), "{n}");
        }
        assert_eq!(back.cutoffs[0], None);
        let hz = back.cutoffs[1].expect("filter 2");
        assert!((hz / 1_000.0).log2().abs() < 0.03, "{hz}");
        // ⚠ Every reading an exact integer under 2²⁴.
        assert!(readings
            .iter()
            .all(|r| r.fract() == 0.0 && *r >= 0.0 && *r < 16_777_216.0));
    }

    /// ⛔ Nothing sounding is nothing to draw — and readings that are not a glance's read as
    /// nothing rather than as a voice.
    #[test]
    fn nothing_sounding_reads_as_nothing() {
        let mut readings = [0.0_f32; READINGS];
        pack(&Glance::default(), &mut readings);
        assert_eq!(unpack(&readings), Glance::default());
        let hostile = [f32::NAN, -1.0, f32::INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0];
        let read = unpack(&hostile);
        assert_eq!(read.note, None);
        assert!(read.positions.iter().all(Option::is_none));
    }
}
