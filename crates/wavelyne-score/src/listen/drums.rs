//! ⛔⛔ **An acoustic kit's pieces are not told apart by their sound — retired 2026-12-05.**
//!
//! This module read each stroke of an acoustic kit (FR-160): the share of the energy its
//! attack added in five bands, how noise-like it was, its body's centroid and its decay, and
//! fixed rules over those — zones, one a piece — said whether it held the kick, the snare, the
//! hi-hat or something else. Sunhouse's US 10,283,101 B2 (in force to 2035-09-25; claims 1 and 3) claims an audio event classified by comparing its features with expected ones, zones among them: that is what the rules did.
//! Under the owner's rule (no live patent, ever) it was taken out, not changed: every way of
//! telling the pieces apart by their sound compares an event's features with what each piece
//! is expected to be.
//!
//! What the kit's listening does now ([`super::ListenKind::Kit`]): its onsets, kit-tuned (the
//! swells a soft hat leaves over a ringing tail), each `Detected::Onset` — when a stroke began,
//! never what was struck. A lesson listens to it only for a rhythm on one piece
//! (`lessons::Course::listens_to`); a groove on several pieces is heard from an electronic kit
//! or the pads. ⛔ Do not bring back a classifier of the kit's pieces before the patent ends
//! (2035-09-25), and only after a new search.
