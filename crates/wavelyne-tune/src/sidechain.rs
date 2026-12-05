//! Auto Key from the sidechain (PRD FR-043, P1; roadmap TASK-073): the key
//! the beat is in, heard from the host's sidechain rather than the voice.
//!
//! ⛔ **Consumed, never forked.** The beat's harmony is read by Freally MIDI
//! Master's shared extractor — `freally_extract::chroma::progression`, the
//! chords and when they change, from a Goertzel bank tuned to the notes — and
//! its chords, held for their durations, are the pitch classes Auto Key
//! weighs ([`AutoKey::add_profile`], Krumhansl–Schmuckler through the shared
//! `key_fits`). A chord sounds its root, third and fifth.
//!
//! It runs off the audio thread, a chunk of [`CHUNK_SECONDS`] at a time (the
//! audio thread only copies the sidechain onto a line: `plugin/src/core.rs`).

use freally_extract::chroma::{progression, Chord};

use crate::key::AutoKey;
use crate::scale::Key;

/// How much of the sidechain is read at once, in seconds.
pub const CHUNK_SECONDS: f32 = 2.0;
/// A chunk quieter than this RMS (−60 dBFS) is silence: no harmony to read.
const QUIET: f32 = 0.001;

/// What the chords `chords` sound, by pitch class, each held for its length.
pub fn profile_of(chords: &[Chord]) -> [f32; 12] {
    let mut profile = [0.0; 12];
    for c in chords {
        let third = if c.major { 4 } else { 3 };
        for step in [0, third, 7] {
            profile[usize::from((c.root + step) % 12)] += (c.until - c.from).max(0.0);
        }
    }
    profile
}

/// The beat's key, heard chunk by chunk.
#[derive(Debug, Clone, Default)]
pub struct SidechainKey {
    auto: AutoKey,
}

impl SidechainKey {
    /// Hear one chunk of the sidechain (mono) at `rate`: its chords weighed,
    /// or — silent — only the time passing. `true` when it carried harmony:
    /// ⛔ a loud chunk with no chord in it (a drum loop) is nothing to hear, so
    /// Tune falls back to the voice (code review, Phase 4.5).
    pub fn hear(&mut self, chunk: &[f32], rate: f32) -> bool {
        let seconds = chunk.len() as f32 / rate;
        let power = chunk.iter().map(|v| v * v).sum::<f32>() / chunk.len().max(1) as f32;
        if power.sqrt() < QUIET {
            self.auto.add_profile(&[0.0; 12], seconds);
            return false;
        }
        let profile = profile_of(&progression(chunk, rate as u32));
        self.auto.add_profile(&profile, seconds);
        profile.iter().any(|&weight| weight > 0.0)
    }

    /// The key, once settled.
    pub fn key(&self) -> Option<Key> {
        self.auto.key()
    }

    /// Seconds heard with no key settled (the "No key heard yet" hint).
    pub fn unsettled(&self) -> f32 {
        self.auto.unsettled()
    }
}
