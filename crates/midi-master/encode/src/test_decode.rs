//! Reading this crate's compressed files back with a decoder nobody here wrote.
//!
//! ⛔ **The point of the round trips.** A FLAC or an MP3 checked only against
//! its own encoder proves the two agree, not that a DAW can open the file.
//! Symphonia is what MIDI Master's plugin already trusts with untrusted files,
//! and it is a dev-dependency, so none of this reaches a consumer.

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

/// What came back out.
pub(crate) struct Decoded {
    /// Interleaved, `-1.0..1.0`.
    pub samples: Vec<f32>,
    pub rate: u32,
    pub channels: usize,
    /// The file's own depth, where it declares one.
    pub bits: Option<u32>,
    /// Every tag symphonia found, key and value.
    pub tags: Vec<(String, String)>,
}

/// Decode `bytes`, hinting the format by `extension`. Panics on anything a
/// DAW could not read, which is what a test wants.
pub(crate) fn decode(bytes: &[u8], extension: &str) -> Decoded {
    let stream = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(bytes.to_vec())),
        MediaSourceStreamOptions::default(),
    );
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let mut reader = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .unwrap_or_else(|why| panic!("symphonia could not open the {extension}: {why}"));

    let mut tags = Vec::new();
    if let Some(revision) = reader.metadata().current() {
        for tag in &revision.media.tags {
            tags.push((tag.raw.key.clone(), tag.raw.value.to_string()));
        }
    }

    let track = reader
        .first_track_known_codec(TrackType::Audio)
        .expect("an audio track");
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        panic!("the track is not audio");
    };
    let bits = params.bits_per_sample;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .expect("a decoder for it");

    let mut samples = Vec::new();
    let mut interleaved: Vec<f32> = Vec::new();
    let mut rate = params.sample_rate.unwrap_or(0);
    let mut channels = 0;
    while let Some(packet) = reader.next_packet().expect("the packets read") {
        if packet.track_id != track_id {
            continue;
        }
        let decoded = decoder.decode(&packet).expect("every packet decodes");
        channels = decoded.num_planes().max(1);
        rate = decoded.spec().rate();
        decoded.copy_to_vec_interleaved(&mut interleaved);
        samples.extend_from_slice(&interleaved);
    }
    Decoded {
        samples,
        rate,
        channels,
        bits,
        tags,
    }
}
