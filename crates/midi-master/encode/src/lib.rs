//! Writing audio files — the one writer every Freally product shares.
//!
//! ⛔⛔ **CARVED OUT OF FREALLY MIDI MASTER AS A PURE MOVE (Unloop TASK-059,
//! tag `shared-v2`).** The WAV/AIFF writers came from `freally_library::encoder`
//! (and before that from `plugin/`, for FMM-X01), the reader from
//! `freally_library::wav_probe`, the resampler and its door from
//! `plugin/src/audio/{resample,encoder}.rs`, and the `acid` chunk's layout from
//! `plugin/src/audio/render.rs::write_acid`. Every one of those paths still
//! resolves in MIDI Master, by re-export, so no call site there changed.
//! Freally Unloop consumes this crate at the tag instead of copying it — two
//! writers of the same WAV is how a loop comes to play at 96 BPM in one product
//! and 120 in the other.
//!
//! | here | what |
//! |---|---|
//! | [`format`](mod@format) | [`AudioFormat`], [`wav`], [`aiff`] — the shipped writers — and [`pcm16`]/[`pcm24`], the one float-to-integer rule |
//! | [`chunks`] | the `acid` tempo chunk and the `LIST/INFO` title, as bytes for `wav`'s `extra` |
//! | [`wav_probe`] | reading one of those WAVs back |
//! | `resample` | band-limited rate conversion, the [`encode`] doors and `resampled`, the door's first half *(feature `resample`)* |
//! | `flac` | FLAC 16/24 with a `BPM` comment *(feature `flac`)* |
//! | `mp3` | MP3 CBR with an ID3v2 `TBPM` *(feature `mp3`)* |
//!
//! ⚠ **New capabilities land here once and both products get them** — FLAC and
//! MP3 were added for Unloop, behind features, so MIDI Master's tree is
//! unchanged until it asks for them.
//!
//! ⛔ **Nothing here touches the filesystem, the network or a thread.** Bytes in,
//! bytes out: which is what lets `freally-library` take this crate into a browser
//! tab, and what makes a print byte-identical twice.

pub mod chunks;

/// ⛔ The sample rates audio is recorded at, generously: 4 kHz telephony to 768 kHz
/// (Gemini's review, S-22). A file claiming any other is refused, and never resampled.
pub const AUDIO_RATES: std::ops::RangeInclusive<u32> = 4_000..=768_000;
pub mod format;
pub mod wav_probe;

#[cfg(feature = "flac")]
pub mod flac;
#[cfg(feature = "mp3")]
pub mod mp3;
#[cfg(feature = "resample")]
pub mod resample;

#[cfg(feature = "resample")]
mod door;
#[cfg(all(test, any(feature = "flac", feature = "mp3")))]
mod test_decode;

pub use format::{
    aiff, pcm16, pcm24, wav, AudioFormat, Container, Depth, PCM16_SCALE, PCM24_SCALE, RATE, RATES,
};

#[cfg(all(feature = "resample", feature = "flac"))]
pub use door::encode_flac;
#[cfg(all(feature = "resample", feature = "mp3"))]
pub use door::encode_mp3;
#[cfg(feature = "resample")]
pub use door::{encode, resampled};

/// What a compressed file says about itself beyond its samples.
///
/// ⚠ **The tempo is the one that matters**, for the reason the `acid` chunk
/// exists: a loop that does not say how fast its *music* is gets warped by
/// guess. FLAC carries it as a Vorbis `BPM=` comment and MP3 as an ID3v2
/// `TBPM` frame; a WAV carries it in [`chunks::acid_chunk`] instead, and AIFF
/// has nowhere to put it at all ([`AudioFormat::carries_tempo`]).
///
/// ⛔ **Never an artist's name.** A title is whatever the caller's naming rule
/// produced — Unloop's default names carry genre, mode, BPM and key only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tags {
    /// Beats per minute. `None`, or anything [`is_usable_tempo`] refuses,
    /// writes no tempo rather than a tempo nobody chose.
    pub bpm: Option<f32>,
    /// The track's title.
    pub title: Option<String>,
}

/// The tempo a file may declare must be faster than this, in BPM.
///
/// ⛔⛔ **MIRRORS `engine::midi::usable_tempo`'s `> 1.0`, AND A TEST HOLDS THE
/// TWO TOGETHER.** This crate depends on nothing of `engine`'s (it reaches a
/// browser tab and Freally Unloop, neither of which needs the engine), so it
/// cannot call that function — `freally-library`'s
/// `the_encoders_tempo_rule_is_the_engines` sees both and fails if they part.
/// It used to be `> 0`, so a corrupt 0.4-BPM project tagged its FLAC `BPM=0.4`
/// and its MP3 `TBPM` `0` beside a `.mid` that declared 120.
pub const MIN_TEMPO: f32 = 1.0;

/// Is `bpm` a tempo a file may declare? Finite and faster than [`MIN_TEMPO`] —
/// the one rule every writer here asks, the `acid` chunk included.
pub fn is_usable_tempo(bpm: f32) -> bool {
    bpm.is_finite() && bpm > MIN_TEMPO
}

impl Tags {
    /// The tempo, if there is one worth writing — the one rule every writer
    /// here asks, so a FLAC and an MP3 of one print never disagree about
    /// whether it had a tempo.
    pub fn tempo(&self) -> Option<f32> {
        self.bpm.filter(|bpm| is_usable_tempo(*bpm))
    }

    /// The title, if it has anything in it — with control characters dropped,
    /// trimmed and capped exactly as the WAV's `INAM` is ([`chunks::info_chunk`]),
    /// because a NUL ends a Latin-1 `TIT2` early for every C reader.
    pub fn name(&self) -> Option<String> {
        self.title.as_deref().and_then(chunks::clean_title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tempo_is_kept_only_past_one_beat_a_minute() {
        // ⛔ The rule is `engine::midi::usable_tempo`'s `> 1`, not `> 0`: at
        // 0.5 BPM a four-bar loop is eight minutes long, and a file declaring it
        // beside audio rendered at 120 describes different music.
        for (bpm, kept) in [
            (120.0, true),
            (1.5, true),
            (1.0, false),
            (0.4, false),
            (0.0, false),
            (-1.0, false),
            (f32::NAN, false),
            (f32::INFINITY, false),
        ] {
            let tags = Tags {
                bpm: Some(bpm),
                title: None,
            };
            assert_eq!(tags.tempo().is_some(), kept, "{bpm}");
        }
    }

    #[test]
    fn a_title_loses_its_control_characters_as_the_wav_title_does() {
        // ⛔ One rule for all three writers: a NUL in a Latin-1 `TIT2` ends
        // the text early, and `info_chunk` already drops it for the WAV.
        let tags = |title: &str| Tags {
            bpm: None,
            title: Some(title.to_owned()),
        };
        assert_eq!(tags(" a\0b\nc ").name().as_deref(), Some("abc"));
        assert_eq!(tags("\0\n\t ").name(), None);
    }
}
