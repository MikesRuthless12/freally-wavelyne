//! Pitch / note helpers.

/// MIDI note (may be fractional for pitch bend / glide) to frequency in Hz.
/// A4 (MIDI 69) = 440 Hz.
#[inline]
pub fn note_to_hz(note: f32) -> f32 {
    440.0 * (2.0f32).powf((note - 69.0) / 12.0)
}

/// Cents offset to a frequency multiplier.
#[inline]
pub fn cents_to_ratio(cents: f32) -> f32 {
    (2.0f32).powf(cents / 1200.0)
}

/// Semitone offset to a frequency multiplier.
///
/// ⚠ **Exactly 1.0 at 0**, which the modelled engines' bend guards rely on to
/// tell "unbent" from "bent by nothing": `powf(0.0)` is exactly 1.0 in IEEE
/// 754, so an untouched wheel produces a ratio that compares equal and skips
/// every retune.
#[inline]
pub fn semitones_to_ratio(semis: f32) -> f32 {
    (2.0f32).powf(semis / 12.0)
}

/// Human-readable note name for a MIDI note number (e.g. 60 -> "C3").
/// Uses the yamaha/Serum convention where C3 = MIDI 60.
pub fn note_name(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = midi as i32 / 12 - 2;
    format!("{}{}", NAMES[(midi % 12) as usize], octave)
}
