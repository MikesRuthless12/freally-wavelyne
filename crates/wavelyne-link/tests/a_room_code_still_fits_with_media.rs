//! ⛔⛔ **THREE MEDIA SECTIONS STILL FIT IN A ROOM CODE** — TASK-109A.
//!
//! ▶ TASK-109A declares **three transceivers in the very first offer** — voice,
//! camera and screen — whether or not anything will ever be sent on them,
//! because this product has no renegotiation path and a slot missing from the
//! first offer can never carry anything.
//!
//! ⚠ **That makes the offer bigger, and the offer is what a producer pastes
//! into Discord.** A room code that outgrows its bound is not a subtle
//! regression: `code::encode` refuses, `Create a room code` fails, and the whole
//! feature is unreachable.
//!
//! # ⛔⛔ WHY THE BOUND HERE IS TIGHT AND NOT `MAX_PLAIN_BYTES`
//!
//! `MAX_PLAIN_BYTES` is 64 KiB. A real four-section offer is about 12.7 KB, so
//! asserting against 64 KiB would leave **fifty kilobytes of headroom** — a gate
//! that cannot go red for any change anybody would actually make. ⛔ That is the
//! shape this tree already corrected once, when `MAX_EDITS` came down from 4096
//! to 1024 for exactly this reason.
//!
//! ▶ So the bound is near the measurement: enough room for more ICE candidates
//! on a machine with more interfaces, and **not** enough for a fourth media
//! section or a second SDP to be added without somebody having this conversation.
//!
//! # ⚠ THE FIXTURE IS A REAL GATHERED OFFER, NOT A HAND-WRITTEN ONE
//!
//! `tests/fixtures/offer_with_media.sdp` was captured from **Chromium** — the
//! same engine WebView2 runs — with the exact sequence `peer.ts` uses, gathered
//! to completion against a real STUN server: 4 `m=` lines and 16 candidates. ⛔ A
//! hand-written SDP would measure whatever its author imagined, which is the one
//! thing this file must not do.

use wavelyne_link::code;

// ⚠ The workspace's `unused_crate_dependencies` lint sees an integration test as
// its own crate, so every one of `wavelyne-link`'s dependencies has to be
// acknowledged here whether this file uses it or not.
use miniz_oxide as _;
use opus_pure as _;
use rusty_mp3 as _;
use thiserror as _;
use wavelyne_audio as _;

/// A real gathered offer carrying the three TASK-109A transceivers.
const OFFER: &str = include_str!("fixtures/offer_with_media.sdp");

/// ⛔ **The tight bound, in plain bytes before compression.**
///
/// ⚠ Roughly 1.6× the measured offer: room for a machine with several more
/// network interfaces, and **not** room for another media section.
const PLAIN_CEILING: usize = 20 * 1024;

/// ⛔ **The tight bound on what a producer actually copies.**
///
/// ⚠ The code is deflated and base64url'd, so it is much smaller than the SDP —
/// and this is the number that has to survive a paste into a chat box.
const CODE_CEILING: usize = 8 * 1024;

#[test]
fn the_fixture_is_the_shape_this_test_claims() {
    // ⛔⛔ **ANTI-VACUITY, AND IT IS THE WHOLE FILE'S FOUNDATION.** ▶ A fixture
    // that lost its media sections would sail under every bound below and the
    // three tests would go green over exactly the regression they exist to
    // catch — the SDP getting smaller because the transceivers stopped being
    // declared.
    let media = OFFER.lines().filter(|line| line.starts_with("m=")).count();
    assert_eq!(
        media, 4,
        "⛔⛔ the fixture should carry the data channel plus THREE media \
         sections; {media} means it is not the offer TASK-109A produces"
    );
    assert_eq!(
        OFFER.matches("m=video").count(),
        2,
        "⛔ two video sections — camera AND screen. One means the screen slot \
         was dropped and TASK-111 can never send."
    );
    assert_eq!(OFFER.matches("m=audio").count(), 1, "⛔ one audio section");
    assert!(
        OFFER
            .lines()
            .filter(|l| l.starts_with("a=candidate"))
            .count()
            >= 4,
        "⛔ the fixture must be GATHERED — an offer with no candidates is a \
         fraction of the size and can never connect"
    );
}

#[test]
fn a_gathered_offer_with_media_is_well_under_the_plain_bound() {
    let bytes = OFFER.len();
    assert!(
        bytes <= PLAIN_CEILING,
        "⛔⛔ a gathered offer with three media sections is {bytes} bytes, over \
         the {PLAIN_CEILING}-byte ceiling. ▶ Something added to the SDP — a \
         fourth transceiver, another codec set — and a room code is what a \
         producer pastes into Discord."
    );
    // ⚠ And it is not trivially small either, which would mean the fixture is
    // not what this file says it is.
    assert!(
        bytes > 4 * 1024,
        "the fixture is suspiciously small: {bytes} bytes"
    );
}

#[test]
fn the_code_a_producer_copies_still_encodes_and_decodes() {
    // ⛔ **Through the REAL encoder**, not an estimate of it: deflate, the
    // header, base64url and the bound check are all things that could refuse.
    let code = match code::encode(OFFER) {
        Ok(code) => code,
        Err(error) => panic!(
            "⛔⛔ a gathered offer with TASK-109A's three media sections could \
             not be encoded at all: {error}"
        ),
    };

    assert!(
        code.len() <= CODE_CEILING,
        "⛔ the room code is {} characters, over the {CODE_CEILING} ceiling — \
         that is what somebody has to paste into a chat box",
        code.len()
    );

    // ⛔⛔ **AND IT COMES BACK.** A code that encodes and does not decode is
    // well formed and can never connect, which is the failure this whole module
    // was written around.
    let back = match code::decode(&code) {
        Ok(back) => back,
        Err(error) => panic!("⛔⛔ the code this build made, this build cannot read: {error}"),
    };
    assert_eq!(back, OFFER, "⛔ the offer did not survive the round trip");
}
