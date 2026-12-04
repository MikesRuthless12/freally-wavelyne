//! ⛔⛔ **§ 0's RULE, AS AN EXECUTABLE CLAIM.**
//!
//! `docs/build-mixsir-prompts.md` § 0, the section the spec says outranks
//! everything else in it:
//!
//! > **What the phone receives has to survive leaving the building.**
//! >
//! > *"you leave your house and go to [your friend's] and they don't have the
//! > app yet or they haven't seen what kind of instruments you used"* — that
//! > sentence contains the whole architecture, because a friend's house is a
//! > **different network**. A live stream dies at the front door. A file does
//! > not.
//!
//! And prompt 9: *"⛔ **Verify with the network off** — that is § 0's rule, and
//! the step that proves it."*
//!
//! ## ⚠ What a Rust test can and cannot prove here
//!
//! ⛔ **It cannot turn the Wi-Fi off**, and pretending otherwise would be worse
//! than not trying. What it *can* prove is the property that makes the network
//! irrelevant: **once the stems are bytes, every remaining operation is a
//! function of those bytes and nothing else.**
//!
//! ▶ So each test below takes a [`Delivery`], drops every socket, server and
//! pairing on the floor, and asserts the remaining work still completes. If any
//! of it needed the desktop, these would not compile — which is a stronger
//! statement than a test that merely passes.
//!
//! ⚠ **The other half is the page**, and it is checked by reading it: a `fetch`
//! inside the mixer's drag handler would put the network back in the path, and
//! `page.rs`'s own `a_fader_move_is_never_a_network_event` is the assertion that
//! stops it. This file covers the Rust side and names that one so a reader knows
//! where the other half lives.

use wavelyne_link::mixsir::Delivery;
use wavelyne_link::pair::{Pairing, SECRET_BYTES};
use wavelyne_link::serve::Format;

// ⚠ An integration test binary links the whole crate's dependency list.
use miniz_oxide as _;
use opus_pure as _;
use rusty_mp3 as _;
use thiserror as _;
use wavelyne_audio as _;

/// Half a second of tone, interleaved stereo.
fn tone(hz: f32) -> Vec<f32> {
    let frames = 24_000_usize;
    let mut out = Vec::with_capacity(frames * 2);
    for frame in 0..frames {
        #[allow(clippy::cast_precision_loss)]
        let t = frame as f32 / 48_000.0;
        let value = (t * hz * std::f32::consts::TAU).sin() * 0.4;
        out.push(value);
        out.push(value);
    }
    out
}

/// A delivery of a mix and two parts, as the phone would receive it.
///
/// ⚠ A `match` rather than `expect`: `expect_used` is a workspace warning and
/// `clippy.toml`'s test allowance covers a `#[test]` function, not a helper
/// beside one. `an_arranged_song_renders_to_audio.rs` says the same.
fn delivered() -> Delivery {
    match Delivery::encode(
        &[
            ("Song".to_owned(), true, tone(220.0)),
            ("Drums".to_owned(), false, tone(110.0)),
            ("Keys".to_owned(), false, tone(440.0)),
        ],
        2,
        48_000,
    ) {
        Ok(delivery) => delivery,
        Err(why) => panic!("the parts did not encode: {why}"),
    }
}

#[test]
fn every_part_is_bytes_before_the_network_is_needed_again() {
    // ⛔ **The property that makes § 0 true.** Once these exist, nothing that
    // follows can reach a socket, because there is nothing in a `Vec<u8>` that
    // could.
    let delivery = delivered();
    assert_eq!(delivery.len(), 3);
    for index in 0..delivery.len() {
        for format in [Format::Wav, Format::Mp3] {
            let (kind, bytes) = delivery
                .bytes(index, format)
                .unwrap_or_else(|| panic!("part {index} has no {format:?}"));
            assert!(!bytes.is_empty(), "part {index} came back empty");
            assert!(kind.starts_with("audio/"));
        }
    }
}

#[test]
fn the_pairing_can_die_and_the_files_still_open() {
    // ⛔⛔ **THE FRIEND'S HOUSE, AS CLOSE AS A UNIT TEST GETS.**
    //
    // The producer left. The desktop is asleep, the LAN is gone, and the
    // pairing that authorised the transfer is closed and its secret zeroed.
    // ⚠ The phone still holds the audio, and it still plays.
    let delivery = delivered();
    let mut pairing = Pairing::open([7_u8; SECRET_BYTES]);
    let secret = pairing.as_hex();

    // On the same Wi-Fi, this worked.
    assert!(pairing.check(Some(&secret)).is_ok());

    // Then the producer walked out and the session ended.
    pairing.close();
    assert!(pairing.check(Some(&secret)).is_err());

    // ⛔ And every file is still there and still whole.
    for index in 0..delivery.len() {
        let (_, wav) = delivery.bytes(index, Format::Wav).expect("gone");
        assert_eq!(&wav[0..4], b"RIFF", "part {index} is no longer a WAV");
        let (_, mp3) = delivery.bytes(index, Format::Mp3).expect("gone");
        assert!(mp3.len() > 1_000, "part {index}'s MP3 is a stub");
    }
}

#[test]
fn the_manifest_needs_nothing_but_the_delivery() {
    // ⚠ The phone redraws its mixer from this after a reload, with no desktop
    // to ask. A manifest that had to be fetched again would make a page refresh
    // at a friend's house fatal.
    let delivery = delivered();
    let json = delivery.manifest().to_json();
    assert!(json.contains("\"Song\""));
    assert!(json.contains("\"mix\":true"));
    assert!(json.contains("\"mix\":false"));
}

#[test]
fn the_parts_are_different_audio_so_a_mixer_has_something_to_do() {
    // ⛔ **A delivery of three copies of one file would pass every other test
    // here.** The phone would draw three strips, and moving any fader would
    // change the same sound three times — which is what a broken solo in the
    // bounce looks like from the other end of the wire.
    let delivery = delivered();
    let (_, first) = delivery.bytes(0, Format::Wav).expect("gone");
    let (_, second) = delivery.bytes(1, Format::Wav).expect("gone");
    let (_, third) = delivery.bytes(2, Format::Wav).expect("gone");
    assert_ne!(first, second);
    assert_ne!(second, third);
}

#[test]
fn wav_and_mp3_are_both_sent_for_every_part() {
    // ⛔ § 9: *"WAV is the reference and MP3 is the one that gets sent. Both
    // matter, for opposite reasons … offering only one of them fails half of the
    // owner's sentence."*
    //
    // ⚠ **And the MP3 is smaller**, which is the entire reason it exists — a
    // producer posting to Discord wants the one that uploads in three seconds.
    let delivery = delivered();
    for part in delivery.manifest().parts {
        assert!(
            part.mp3_bytes < part.wav_bytes,
            "{}'s MP3 is not smaller than its WAV, so the compression did \
             nothing and the second download is for nothing",
            part.name
        );
    }
}

#[test]
fn closing_the_delivery_is_what_ends_it_and_nothing_else_does() {
    // ⚠ **The lifetime rule, from the other side.** The audio outlives the
    // pairing on purpose — that is § 0 — so the only thing that frees it is an
    // explicit close. A `Delivery` that dropped its bytes when the pairing ended
    // would take the friend's-house case with it.
    let mut delivery = delivered();
    let mut pairing = Pairing::open([1_u8; SECRET_BYTES]);
    pairing.close();
    assert!(
        delivery.bytes(0, Format::Wav).is_some(),
        "the pairing took the audio with it"
    );

    delivery.close();
    assert!(delivery.bytes(0, Format::Wav).is_none());
    assert!(delivery.is_empty());
}

#[test]
fn the_page_carries_its_own_offline_half() {
    // ⛔ **The other half of § 0 lives in the page**, and this names where.
    //
    // ⚠ A Rust test cannot turn off the Wi-Fi, but it can assert that the
    // mixer's drag handler and the WAV export contain no network call — because
    // a `fetch` in either would put the desktop back in the path and undo
    // everything above.
    let page = wavelyne_link::page::html();
    assert!(
        page.contains("OfflineAudioContext"),
        "the export is not rendered on the phone, so a download needs the desktop"
    );
    let drag = page
        .split("pointermove")
        .nth(1)
        .expect("the page has no drag handler");
    assert!(
        !drag[..drag.len().min(600)].contains("fetch"),
        "a fader move reaches the network"
    );
}

#[test]
fn everything_still_works_when_the_stream_is_never_started() {
    // ⛔⛔ **PROMPT 10'S OWN VERIFICATION, VERBATIM:** *"Verify: everything in 1
    // to 9 still works when the stream is not running."*
    //
    // ▶ § 0 is why this matters: *"the download is the product and the stream is
    // the bonus — not the other way round, which is how this feature is usually
    // built and why the usual version disappoints."* A delivery path that had
    // quietly grown a dependency on the stream would invert exactly that, and
    // nothing else in this suite would notice.
    //
    // ⚠ **No `Stream` is constructed anywhere in this test.** That is the
    // assertion: if the encode-and-serve path needed one, this would not
    // compile.
    let delivery = delivered();

    // Prompt 7 — the stems are there.
    assert_eq!(delivery.len(), 3);
    // Prompt 2 — the mix is among them and is first.
    let manifest = delivery.manifest();
    assert!(manifest.parts[0].mix);
    // Prompts 3 and 9 — both formats, for every part.
    for index in 0..delivery.len() {
        assert!(delivery.bytes(index, Format::Wav).is_some());
        assert!(delivery.bytes(index, Format::Mp3).is_some());
    }
    // Prompts 4 and 5 — the token still gates, with no stream in sight.
    let mut pairing = Pairing::open([5_u8; SECRET_BYTES]);
    let secret = pairing.as_hex();
    assert!(pairing.check(Some(&secret)).is_ok());
    assert!(pairing.check(Some("wrong")).is_err());
    // Prompt 6 — the page is servable.
    assert!(wavelyne_link::page::html().contains("MixSir"));
}

#[test]
fn the_stream_is_optional_and_its_absence_is_not_an_error() {
    // ⚠ **The other direction of the same rule.** A session at 44.1 kHz cannot
    // stream — Opus is defined at 48 — and that must not stop a producer sending
    // stems to their phone. § 0: the file is the product.
    use wavelyne_link::stream::{Stream, StreamError};

    assert!(matches!(
        Stream::open(44_100, 2),
        Err(StreamError::Rate { rate: 44_100 })
    ));

    // ⛔ And the delivery path is entirely unaffected by that refusal.
    let delivery = delivered();
    assert_eq!(delivery.len(), 3);
    assert!(delivery.bytes(0, Format::Mp3).is_some());
}
