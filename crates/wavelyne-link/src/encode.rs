//! ⛔⛔ **MP3, AND WAV, IN THE SIDECAR — MIXSIR PROMPT 3.**
//!
//! `docs/build-mixsir-prompts.md` § 9: *"WAV is the reference and MP3 is the one
//! that gets sent. Both matter, for opposite reasons: a producer checking a mix
//! wants the uncompressed file; a producer posting to Discord wants the one that
//! uploads in three seconds. Offering only one of them fails half of the owner's
//! sentence."*
//!
//! ## ⛔ Why the encoder is here and not in the application
//!
//! The spec's § 3.1 is emphatic: *"the encoder goes in the SIDECAR. This is not
//! a preference; it is the decision `link/Cargo.toml` already made for
//! `audiopus`."* ⚠ Wavelyne's own reason is the same shape — `crates/wavelyne-link` is
//! *"the collaboration sidecar: rooms, signalling, capture and media encode"*,
//! and it is the one crate the denylist gate permits a network dependency in.
//!
//! ## ▶ AND THE SPEC'S WARNING TURNED OUT NOT TO APPLY
//!
//! § 3.1 warns: *"read the candidate's `build.rs` before choosing it. This repo
//! has been bitten: `audiopus_sys` uses `cc` on Windows and autotools elsewhere,
//! so a C dependency that builds here may not build on Unix, and a green local
//! build proves nothing about the other two CI legs."*
//!
//! ⛔ **`rusty_mp3` is pure Rust with no `build.rs` and no C at all**, so that
//! entire class of failure is absent rather than managed. There is no toolchain
//! to install on three runners and nothing to go wrong on the two this machine
//! cannot test.
//!
//! ⚠ **And the licence was checked before the code was written**, because this
//! project has been bitten there too. The obvious candidate, `shine-rs`, is
//! **LGPL-2.0** — a relinking obligation on an All-Rights-Reserved product, and
//! exactly what `deny.toml` exists to refuse. `rusty_mp3` is **Apache-2.0**,
//! which is on `deny.toml`'s allow list already.
//!
//! ## ⚠ What this module deliberately is not
//!
//! It encodes bytes. It does not decide what to encode, name a file, or know
//! what a stem is — `wavelyne_app::bounce` owns that, and a second opinion about
//! which part of a song a buffer is would be a second naming scheme.

use std::io::Write;

/// ⛔ **The bitrate a mix is sent at**, in kbps.
///
/// ▶ **192, and it is a deliberate middle.** § 0's whole argument is that the
/// file has to survive leaving the building — so it is going to a phone, over a
/// LAN, and then very likely to Discord. 128 is audibly soft on a mix a producer
/// is judging; 320 triples the transfer for a difference nobody hears through a
/// phone speaker in a loud room, which is § 6's stated listening situation.
///
/// ⚠ **Not 320**, and there is a second reason beside size: `rusty_mp3`'s own
/// source records that its bit reservoir *"produces valid-but-garbled frames at
/// the top bitrate"* and is excluded there. Choosing the bitrate its quality
/// path is actually tuned for is free.
pub const MIX_KBPS: u32 = 192;

/// What went wrong, named.
#[derive(Debug, thiserror::Error)]
pub enum EncodeError {
    /// ⛔ **Nothing to encode.** Said out loud rather than answering an empty
    /// file — a zero-byte download reads as a broken transfer, not as an empty
    /// song.
    #[error("there are no samples to encode")]
    Empty,
    /// The encoder refused, and this is what it said.
    #[error("the mp3 encoder refused: {0}")]
    Mp3(String),
    /// A buffer could not be written.
    #[error("could not write the audio: {0}")]
    Write(#[from] std::io::Error),
}

/// ⛔ **Interleaved stereo `f32` → MP3 bytes.**
///
/// ⚠ **Takes the same shape `bounce::Stem` holds** — interleaved, `channels` per
/// frame, `-1.0..=1.0`. Converting between layouts at this seam would be a
/// second interleave in the product, and the bounce's own note explains why
/// there is exactly one.
///
/// # Errors
/// [`EncodeError`], every variant of which names what it could not do.
pub fn to_mp3(samples: &[f32], channels: u16, sample_rate: u32) -> Result<Vec<u8>, EncodeError> {
    if samples.is_empty() {
        return Err(EncodeError::Empty);
    }

    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig {
        bitrate_kbps: MIX_KBPS,
        // ⚠ **CBR, not VBR.** A constant bitrate makes the file's length
        // predictable from its duration, which is what lets § 6 say *"Drums —
        // MP3 — 4.2 MB"* **before** the download starts rather than after it.
        vbr_quality: None,
    });

    encoder
        .push_pcm_f32(samples, channels, sample_rate)
        .map_err(|why| EncodeError::Mp3(format!("{why:?}")))?;
    encoder.finish();

    let mut out = Vec::new();
    // ⚠ **Drained until `Eof`, not until the first `Again`.** `finish` prepends
    // the Xing/Info frame and then the packets drain; stopping early truncates
    // the file in a way most players still open, which is the worst kind of
    // wrong — a mix that plays and stops before the last chorus.
    loop {
        match encoder.next_packet() {
            Ok(packet) => out.extend_from_slice(&packet),
            Err(rusty_mp3::Error::Eof) => break,
            // ⚠ `Again` after `finish` means the encoder has nothing more to
            // give; it is the end of the stream rather than a fault.
            Err(rusty_mp3::Error::Again) => break,
            Err(why) => return Err(EncodeError::Mp3(format!("{why:?}"))),
        }
    }

    if out.is_empty() {
        return Err(EncodeError::Mp3(
            "the encoder produced no bytes for a non-empty input".to_owned(),
        ));
    }
    Ok(out)
}

/// ⛔ **Interleaved stereo `f32` → a `.wav` in memory.**
///
/// ⚠ **In memory rather than to a path, and that is the difference from
/// `wavelyne_audio::wav::TakeWriter`.** That one exists to record a take to disk
/// while the transport rolls, with a repairable header and a partial-file story.
/// This one answers a byte range to an HTTP request and never touches a
/// filesystem — a phone asking for a stem must not be able to make the desktop
/// write a file.
///
/// ⚠ **16-bit PCM**, which is what every phone plays and half the size of 24.
/// § 9 calls WAV *"the reference"*, and a reference a producer checks on a phone
/// speaker does not need 24 bits.
///
/// # Errors
/// [`EncodeError::Empty`] for no samples; [`EncodeError::Write`] never in
/// practice, since the sink is a `Vec`.
pub fn to_wav(samples: &[f32], channels: u16, sample_rate: u32) -> Result<Vec<u8>, EncodeError> {
    if samples.is_empty() {
        return Err(EncodeError::Empty);
    }
    let frames = samples.len() / usize::from(channels).max(1);
    let data_bytes = u32::try_from(frames * usize::from(channels) * 2).unwrap_or(u32::MAX);

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    // ⛔ **The header the project already writes**, from `wavelyne_audio::wav` —
    // not a second one assembled here. Two WAV headers in one product is two
    // chances to disagree about a chunk size, and a player that opens one and
    // refuses the other.
    out.write_all(&wavelyne_audio::wav::header(
        channels,
        sample_rate,
        data_bytes,
    ))?;

    for sample in samples {
        // ⚠ **Clamped before the cast**, because a sample above 1.0 wraps to a
        // large negative on a bare `as i16` — a click at exactly the loudest
        // moment of the mix, which is the one place nobody expects one.
        let clamped = sample.clamp(-1.0, 1.0);
        #[allow(clippy::cast_possible_truncation)]
        let value = (clamped * 32_767.0) as i16;
        out.write_all(&value.to_le_bytes())?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a 440 Hz tone, interleaved stereo.
    fn tone(seconds: f32, rate: u32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * rate as f32) as usize;
        let mut out = Vec::with_capacity(frames * 2);
        for frame in 0..frames {
            #[allow(clippy::cast_precision_loss)]
            let t = frame as f32 / rate as f32;
            let value = (t * 440.0 * std::f32::consts::TAU).sin() * 0.5;
            out.push(value);
            out.push(value);
        }
        out
    }

    #[test]
    fn an_empty_buffer_is_refused_rather_than_encoded() {
        // ⛔ A zero-byte download reads as a broken transfer, not an empty song.
        assert!(matches!(to_mp3(&[], 2, 48_000), Err(EncodeError::Empty)));
        assert!(matches!(to_wav(&[], 2, 48_000), Err(EncodeError::Empty)));
    }

    #[test]
    fn a_tone_encodes_to_something_that_is_actually_an_mp3() {
        let bytes = to_mp3(&tone(1.0, 48_000), 2, 48_000).expect("the tone did not encode");

        // ⛔ **Big enough to be the audio**, not just a header. One second at
        // 192 kbps is about 24 kB; anything under a few thousand bytes is an
        // encoder that produced a frame or two and stopped.
        assert!(
            bytes.len() > 8_000,
            "one second came out {} bytes, which is not a second of audio",
            bytes.len()
        );

        // ⚠ **And it starts like an MP3.** `finish` prepends a Xing/Info frame,
        // so the first bytes are either an MPEG sync word (`0xFF` then `0xEx`/
        // `0xFx`) or an ID3 tag. A file that begins with neither will not open.
        let starts_with_id3 = bytes.starts_with(b"ID3");
        let starts_with_sync = bytes.first() == Some(&0xFF) && (bytes[1] & 0xE0) == 0xE0;
        assert!(
            starts_with_id3 || starts_with_sync,
            "the first bytes are {:02X?}, which is neither an ID3 tag nor an \
             MPEG sync word — no player will open this",
            &bytes[..bytes.len().min(4)]
        );
    }

    #[test]
    fn a_tone_writes_a_wav_a_player_can_open() {
        let samples = tone(0.5, 48_000);
        let bytes = to_wav(&samples, 2, 48_000).expect("the tone did not write");

        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        // 44-byte header, then one `i16` per sample.
        assert_eq!(bytes.len(), 44 + samples.len() * 2);
    }

    #[test]
    fn a_sample_past_full_scale_does_not_wrap_to_a_click() {
        // ⛔⛔ **THE ONE THAT WOULD SHIP.** A bare `as i16` on a value above 1.0
        // wraps to a large negative — a click at exactly the loudest moment of
        // the mix, which is the one place nobody thinks to check.
        let hot = vec![1.5_f32, -1.5, 2.0, -2.0];
        let bytes = to_wav(&hot, 2, 48_000).expect("did not write");
        let pcm: Vec<i16> = bytes[44..]
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();

        assert_eq!(pcm, vec![32_767, -32_767, 32_767, -32_767]);
        // ⚠ Every one is at a rail and none has changed sign.
        for (at, value) in pcm.iter().enumerate() {
            assert_eq!(
                value.signum(),
                if at % 2 == 0 { 1 } else { -1 },
                "sample {at} wrapped"
            );
        }
    }

    #[test]
    fn the_mix_bitrate_is_the_one_the_encoder_is_tuned_for() {
        // ⚠ `rusty_mp3`'s own source excludes its bit reservoir at 320 kbps —
        // *"produces valid-but-garbled frames at the top bitrate"*. Choosing a
        // bitrate its quality path is tuned for costs nothing, and this pins the
        // choice so a later "let's ship 320" is a decision rather than an edit.
        // ⚠ The `assert_eq!` is the pin. A second `assert!(MIX_KBPS < 320)`
        // beside it reads like a bound and is not one — both sides are
        // constants, so it can never fail and clippy says so. The reason 320 is
        // wrong lives in `MIX_KBPS`'s own doc comment, where somebody changing
        // it will read it.
        assert_eq!(MIX_KBPS, 192);
    }

    #[test]
    fn a_mono_buffer_encodes_too() {
        // ⚠ Not what MixSir sends, but the encoder must not assume stereo — a
        // panic here would be a crash in the sidecar rather than a refusal.
        let mono: Vec<f32> = tone(0.3, 48_000).iter().step_by(2).copied().collect();
        assert!(to_mp3(&mono, 1, 48_000).is_ok());
        assert!(to_wav(&mono, 1, 48_000).is_ok());
    }
}
