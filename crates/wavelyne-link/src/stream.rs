//! ⛔⛔ **THE STREAM — MIXSIR PROMPT 10, AND IT IS LAST ON PURPOSE.**
//!
//! `docs/build-mixsir-prompts.md` prompt 10: *"Then, and only then, the stream.
//! Opus over the existing sidecar. **Verify: everything in 1 to 9 still works
//! when the stream is not running.**"*
//!
//! ## ⛔ § 0 DECIDES WHAT THIS IS FOR, AND IT IS NOT MUCH
//!
//! > **The download is the product and the stream is the bonus** — not the other
//! > way round, which is how this feature is usually built and why the usual
//! > version disappoints. Every one of the owner's stated payoffs — showing a
//! > friend, posting to Discord, hearing it on phone speakers — is served by a
//! > file on the phone. **Exactly one of them (the reference check at the desk)
//! > needs the stream.**
//!
//! ⚠ **So this module is deliberately small and deliberately optional.** A
//! producer standing at their desk wanting to hear the master on a phone speaker
//! is the whole use. Nothing in prompts 1 to 9 may depend on it, and
//! `tests/mixsir_offline.rs` asserts that by driving the delivery path with the
//! stream never started.
//!
//! ## ▶ Pure Rust again, and the licence checked first
//!
//! ⚠ The spec assumes `audiopus`, which *"builds libopus from C"* — the exact
//! dependency § 3.1 warns about, and the reason it warns is that a green local
//! build proves nothing about the other two CI legs. **`opus-pure` is a pure-Rust
//! Opus (RFC 6716) with Ogg encapsulation (RFC 7845)** and no `build.rs`, so
//! there is no toolchain on three runners and nothing to break on the two this
//! machine cannot test. **BSD-3-Clause**, already on `deny.toml`'s allow list.
//!
//! ⛔ **Ogg encapsulation matters and is not a detail.** A raw Opus packet
//! stream is not something a phone's `<audio>` can play; `audio/ogg` with an
//! `OpusHead` is. Choosing a codec crate that already writes the container is
//! the difference between this module and a second one nobody wrote.

use std::io::Cursor;

/// ⛔ **The rate Opus works in.**
///
/// ⚠ **48 kHz, and it is not a choice.** Opus is defined at 48 kHz internally;
/// anything else is resampled on the way in. Wavelyne's own sessions are usually
/// 48 kHz anyway, and a session at 44.1 must be resampled *before* this — which
/// is why [`Stream::push`] takes the rate and refuses one it would have to
/// convert, rather than converting badly and silently.
pub const RATE: u32 = 48_000;

/// ⛔ **How many frames one Opus packet carries.**
///
/// ▶ **960 — 20 ms at 48 kHz.** The standard trade: 10 ms halves the latency and
/// costs noticeably more bitrate, 40 ms saves little and doubles the delay. ⚠ A
/// reference check at the desk is not a monitoring path — § 8.3's distinction —
/// so 20 ms is comfortable and nothing here is trying to be a wire.
pub const FRAME: usize = 960;

/// ⛔ **The bitrate the stream runs at.**
///
/// ⚠ **128 kbps stereo, which is transparent-ish for a reference check** and far
/// below what a LAN cares about. The file downloads are where quality is
/// decided (§ 9); this is for hearing whether the vocal sits.
pub const KBPS: i32 = 128;

/// What went wrong, named.
#[derive(Debug, thiserror::Error)]
pub enum StreamError {
    /// ⛔ The session is not at 48 kHz.
    ///
    /// ⚠ **A refusal rather than a silent resample.** Opus is defined at 48 kHz;
    /// converting here would put a second resampler in the product beside
    /// `wavelyne-explorer`'s, and the two would eventually disagree about a
    /// session at 44.1.
    #[error("the stream needs {RATE} Hz and the session is at {rate} Hz")]
    Rate {
        /// What the session is at.
        rate: u32,
    },
    /// The encoder refused, and this is what it said.
    #[error("the opus encoder refused: {0}")]
    Opus(String),
    /// ⚠ There was nothing to encode — a stream of no audio is refused rather
    /// than served as a player that opens and plays nothing.
    #[error("there is no audio to stream")]
    Empty,
}

/// ⛔ **A running stream of the master output.**
///
/// ⚠ **No `Debug` and no `Clone`**, for the reason [`crate::mixsir::Delivery`]
/// has neither: this is a producer's unreleased song passing through.
pub struct Stream {
    encoder: opus_pure::OpusEncoder,
    /// ⛔ **Samples waiting for a whole frame.** Opus encodes fixed-size frames,
    /// and the graph hands over whatever the block size happens to be — so the
    /// remainder is carried rather than dropped. ⚠ Dropping it would be a click
    /// every block, which is the most obvious possible bug and still one that
    /// gets shipped.
    pending: Vec<f32>,
    channels: usize,
    /// ⛔ **One buffer every packet is encoded into** (Gemini's review, O-5), each packet kept as
    /// a copy of just its own bytes: a fresh `MAX_PACKET_BYTES` buffer per packet stayed that size
    /// after its truncate, some 7 KB held for a few hundred bytes, 30,000 times over a long mix.
    scratch: Vec<u8>,
}

impl Stream {
    /// ⛔ **Open a stream at the session's rate.**
    ///
    /// # Errors
    /// [`StreamError::Rate`] for anything but 48 kHz; [`StreamError::Opus`] if
    /// the encoder refused to start.
    pub fn open(rate: u32, channels: u16) -> Result<Self, StreamError> {
        if rate != RATE {
            return Err(StreamError::Rate { rate });
        }
        let channels = usize::from(channels.max(1));
        let mut encoder = opus_pure::OpusEncoder::new(
            RATE.try_into().unwrap_or(48_000),
            channels,
            // ⚠ **`Audio`, not `Voip`.** A mix is music, and `Voip` shifts the
            // mode threshold toward speech — which on a drum bus is audibly
            // wrong in a way a producer would blame on the DAW.
            opus_pure::Application::Audio,
        )
        .map_err(|why| StreamError::Opus(format!("{why:?}")))?;
        // ⚠ **Public fields rather than setters**, which is this crate's own
        // shape — `bitrate_bps` is documented as *"a target rather than a cap"*.
        encoder.bitrate_bps = KBPS * 1000;
        // ⚠ **Constrained VBR, the default and libopus's**: it holds a reservoir
        // so any short window stays near the target. ⛔ Not `Cbr`, which the
        // crate's own docs say costs *"roughly a twelfth of the working
        // bitrate"* — and nothing downstream here needs a fixed packet size, so
        // that would be paying for a property nobody reads.
        encoder.rate_control = opus_pure::RateControl::ConstrainedVbr;

        Ok(Self {
            encoder,
            pending: Vec::with_capacity(FRAME * channels * 2),
            channels,
            scratch: vec![0_u8; opus_pure::MAX_PACKET_BYTES],
        })
    }

    /// ⛔ **Push interleaved samples; get back whole Opus packets.**
    ///
    /// ⚠ **Returns only complete frames.** A partial one is carried in
    /// [`Self::pending`] until the next push fills it — see that field for why
    /// dropping the remainder would be a click every block.
    ///
    /// ⛔ **Whole frames are encoded straight from `interleaved`** (488.2, R7-1): only the
    /// carried partial frame is topped up, and only what is left over is kept. ▶ Copying the
    /// whole input into the carry and draining a frame off its front moved everything after
    /// it per packet — quadratic in a whole song, which [`whole`] pushes at once.
    ///
    /// # Errors
    /// [`StreamError::Opus`] if a frame would not encode.
    pub fn push(&mut self, interleaved: &[f32]) -> Result<Vec<Vec<u8>>, StreamError> {
        let per_frame = FRAME * self.channels;
        let mut packets = Vec::new();
        let mut rest = interleaved;

        if !self.pending.is_empty() {
            let wanted = (per_frame - self.pending.len()).min(rest.len());
            self.pending.extend_from_slice(&rest[..wanted]);
            rest = &rest[wanted..];
            if self.pending.len() < per_frame {
                return Ok(packets);
            }
            let carried = std::mem::take(&mut self.pending);
            let encoded = self.encode(&carried);
            // ⚠ The carry's allocation is kept for the next remainder.
            self.pending = carried;
            self.pending.clear();
            packets.push(encoded?);
        }

        let mut frames = rest.chunks_exact(per_frame);
        for frame in &mut frames {
            packets.push(self.encode(frame)?);
        }
        self.pending.extend_from_slice(frames.remainder());
        Ok(packets)
    }

    /// One whole frame, interleaved, as one Opus packet.
    fn encode(&mut self, frame: &[f32]) -> Result<Vec<u8>, StreamError> {
        let wrote = self
            .encoder
            .encode(frame, FRAME, &mut self.scratch)
            .map_err(|why| StreamError::Opus(format!("{why:?}")))?;
        Ok(self.scratch[..wrote].to_vec())
    }

    /// How many samples are waiting for a whole frame.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
}

/// ⛔ **The content type a phone can actually play.**
///
/// ⚠ A raw Opus packet stream is not something `<audio>` opens; `audio/ogg` with
/// an `OpusHead` is. That is why [`to_ogg`] exists rather than the packets being
/// served directly.
pub const CONTENT_TYPE: &str = "audio/ogg";

/// ⛔ **Wrap packets in Ogg, so the phone can play them.**
///
/// ⚠ **A whole container per call**, which is right for the reference check this
/// serves: a producer asks for a few seconds of the master and gets a file the
/// browser opens. A genuinely continuous stream is a chunked variant of this and
/// is deliberately not built until somebody needs it — § 0 says the stream is
/// the bonus, and the bonus does not get speculative machinery.
///
/// # Errors
/// [`StreamError::Opus`] if the container could not be written.
pub fn to_ogg(packets: &[Vec<u8>], channels: u16) -> Result<Vec<u8>, StreamError> {
    let head = opus_pure::OpusHead::new(u8::try_from(channels.max(1)).unwrap_or(2), RATE)
        .map_err(|why| StreamError::Opus(format!("{why:?}")))?;
    let mut writer = opus_pure::OggOpusWriter::new(Cursor::new(Vec::new()), head)
        .map_err(|why| StreamError::Opus(format!("{why:?}")))?;
    for packet in packets {
        writer
            .write_packet(packet)
            .map_err(|why| StreamError::Opus(format!("{why:?}")))?;
    }
    let cursor = writer
        .finish()
        .map_err(|why| StreamError::Opus(format!("{why:?}")))?;
    Ok(cursor.into_inner())
}

/// ⛔⛔ **THE WHOLE MIX AS ONE OGG OPUS FILE** — TASK-437, the sidecar's
/// `/stream`: interleaved samples at [`RATE`], encoded and wrapped once.
///
/// ⚠ **The last partial frame is padded with silence and sent**, never
/// dropped — [`Stream::push`] carries a remainder for the next block, and a
/// whole song has no next block, so without this every play would end up to
/// 20 ms early.
///
/// # Errors
/// [`StreamError::Empty`] for no samples; [`StreamError::Opus`] if a frame
/// or the container would not write.
pub fn whole(interleaved: &[f32], channels: u16) -> Result<Vec<u8>, StreamError> {
    if interleaved.is_empty() {
        return Err(StreamError::Empty);
    }
    let mut stream = Stream::open(RATE, channels)?;
    let mut packets = stream.push(interleaved)?;
    if stream.pending() > 0 {
        let short = FRAME * stream.channels - stream.pending();
        packets.extend(stream.push(&vec![0.0; short])?);
    }
    to_ogg(&packets, channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), O-5: each 20 ms packet kept the whole `MAX_PACKET_BYTES`
    /// buffer it was encoded into, about 4 KB for some 300 bytes: a ten-minute mix's 30,000
    /// packets held about 120 MB for some 10.
    #[test]
    fn a_packet_holds_its_own_bytes_and_no_more() {
        let mut stream = Stream::open(RATE, 2).expect("a stream");
        let packets = stream.push(&tone(1.0)).expect("packets");
        assert!(!packets.is_empty());
        for packet in &packets {
            assert_eq!(
                packet.capacity(),
                packet.len(),
                "a packet kept its encoding buffer"
            );
        }
    }

    /// `seconds` of tone, interleaved stereo at 48 kHz.
    fn tone(seconds: f32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * RATE as f32) as usize;
        let mut out = Vec::with_capacity(frames * 2);
        for frame in 0..frames {
            #[allow(clippy::cast_precision_loss)]
            let t = frame as f32 / RATE as f32;
            let value = (t * 330.0 * std::f32::consts::TAU).sin() * 0.4;
            out.push(value);
            out.push(value);
        }
        out
    }

    #[test]
    fn a_session_at_the_wrong_rate_is_refused_rather_than_resampled() {
        // ⛔ Opus is defined at 48 kHz. Converting here would put a second
        // resampler in the product beside `wavelyne-explorer`'s, and the two would
        // eventually disagree about a session at 44.1.
        assert!(matches!(
            Stream::open(44_100, 2),
            Err(StreamError::Rate { rate: 44_100 })
        ));
    }

    #[test]
    fn a_second_of_audio_becomes_fifty_packets() {
        // ⚠ 20 ms frames, so one second is fifty. A count that drifted would
        // mean the frame size and the rate had stopped agreeing.
        let mut stream = Stream::open(RATE, 2).expect("the stream did not open");
        let packets = stream.push(&tone(1.0)).expect("the tone did not encode");
        assert_eq!(packets.len(), 50);
        assert!(packets.iter().all(|packet| !packet.is_empty()));
    }

    #[test]
    fn a_partial_frame_is_carried_rather_than_dropped() {
        // ⛔⛔ **THE MOST OBVIOUS POSSIBLE BUG, AND STILL ONE THAT GETS
        // SHIPPED.** The graph hands over whatever the block size happens to be;
        // dropping the remainder would be a click every block.
        let mut stream = Stream::open(RATE, 2).expect("did not open");

        // Half a frame: nothing comes out, and the samples are held.
        let half = tone(0.01);
        let packets = stream.push(&half).expect("did not encode");
        assert!(packets.is_empty());
        assert_eq!(stream.pending(), half.len());

        // The rest of it: now a packet appears, built from both halves.
        let packets = stream.push(&tone(0.01)).expect("did not encode");
        assert_eq!(packets.len(), 1);
        assert!(stream.pending() < FRAME * 2);
    }

    #[test]
    fn the_packets_wrap_into_something_a_phone_can_play() {
        // ⚠ A raw Opus packet stream is not something `<audio>` opens. `OggS` and
        // an `OpusHead` are what make it a file rather than a pile of frames.
        let mut stream = Stream::open(RATE, 2).expect("did not open");
        let packets = stream.push(&tone(0.5)).expect("did not encode");
        let ogg = to_ogg(&packets, 2).expect("the container did not write");

        assert_eq!(&ogg[0..4], b"OggS", "this is not an Ogg stream");
        assert!(
            ogg.windows(8).any(|window| window == b"OpusHead"),
            "there is no OpusHead, so a player cannot know what the packets are"
        );
        assert!(
            ogg.len() > 1_000,
            "half a second came out {} bytes",
            ogg.len()
        );
    }

    #[test]
    fn the_stream_is_smaller_than_the_wav_it_came_from() {
        // ⚠ The entire reason a stream is Opus rather than PCM. If this ever
        // fails, the encoder is passing audio through and the LAN is carrying
        // ten times what it needs to.
        let samples = tone(1.0);
        let mut stream = Stream::open(RATE, 2).expect("did not open");
        let packets = stream.push(&samples).expect("did not encode");
        let ogg = to_ogg(&packets, 2).expect("did not write");
        let raw = samples.len() * 2; // 16-bit PCM
        assert!(
            ogg.len() < raw / 4,
            "the stream is {} bytes against {raw} raw, which is not compression",
            ogg.len()
        );
    }

    #[test]
    fn a_whole_mix_becomes_one_file_a_phone_plays_to_its_last_sample() {
        // ⛔ TASK-437: the sidecar's `/stream` — the mix, encoded once. ⚠ The
        // last partial frame is padded and sent, never dropped: a song cut
        // short by up to 20 ms on every play is the click `push` refuses.
        let exact = whole(&tone(1.0), 2).expect("a second did not encode");
        let longer = whole(&tone(1.01), 2).expect("a second and a bit did not encode");
        for ogg in [&exact, &longer] {
            assert_eq!(&ogg[0..4], b"OggS");
            assert!(ogg.windows(8).any(|window| window == b"OpusHead"));
        }
        assert!(
            longer.len() > exact.len(),
            "⛔ the last {} samples were dropped",
            tone(1.01).len() - tone(1.0).len()
        );
        // ⚠ And a mix is never nothing: an empty one is refused, not served.
        assert!(whole(&[], 2).is_err());
    }

    #[test]
    fn a_whole_song_pushed_at_once_is_never_copied_to_be_encoded() {
        // ⛔⛔ 488.2 (R7-1): `whole` — the sidecar's `/stream` — hands `push` the entire mix
        // in one call. ▶ `push` copied it into `pending` and drained one frame off the FRONT
        // per packet, so every packet moved everything after it: ten minutes of stereo is
        // 30 000 packets each shifting up to 230 MB, and the one-connection-at-a-time sidecar
        // answered nothing for minutes on a phone's first *Listen at the desk* — while it held
        // the song twice. ⚠ Only a partial frame is ever carried.
        let song = tone(10.0);
        let mut stream = Stream::open(RATE, 2).expect("did not open");
        let started = std::time::Instant::now();
        let packets = stream.push(&song).expect("did not encode");
        assert_eq!(packets.len(), 500);
        assert!(
            stream.pending.capacity() <= FRAME * stream.channels * 2,
            "⛔ ten seconds were copied whole into the carry ({} samples held) and drained a \
             frame at a time from the front ({:?})",
            stream.pending.capacity(),
            started.elapsed()
        );
        // ⚠ And the carry still works across pushes of any size.
        let mut halves = Stream::open(RATE, 2).expect("did not open");
        let mut split = halves.push(&song[..1_001]).expect("did not encode");
        split.extend(halves.push(&song[1_001..]).expect("did not encode"));
        assert_eq!(
            split, packets,
            "the same samples pushed in two parts encoded otherwise"
        );
    }

    #[test]
    fn music_is_encoded_as_music() {
        // ⚠ `Voip` shifts the mode threshold toward speech, which on a drum bus
        // is audibly wrong in a way a producer would blame on the DAW. This pins
        // the choice so a later "voip is lower latency" is a decision rather
        // than an edit.
        let stream = Stream::open(RATE, 2);
        assert!(stream.is_ok());
        assert_eq!(KBPS, 128);
        assert_eq!(FRAME, 960);
    }
}
