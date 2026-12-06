//! ⛔⛔ **A drum loop's hits are not sorted into pieces by their sound — retired 2026-12-05.**
//!
//! This module (TASK-058F, TASK-058H) read each hit's share of its energy in four bands and
//! how fast it fell, proposed a piece from fixed zones over those (a kick under 120 Hz, a snare
//! broadband, the hats up top, closed or open by their decay), gated a loop as percussion by
//! how many of its hits looked like a kit's, and then moved the proposals by where they fell in
//! the bar. Sunhouse's US 10,283,101 B2 (in force to 2035-09-25; claims 1 and 3) claims an
//! audio event classified by comparing its features with expected ones, zones among them:
//! that is what the proposals and the gate did. Under the owner's rule (no live patent, ever)
//! it was taken out, not changed: every way of telling the pieces apart by their sound compares
//! a hit's features with what each piece is expected to be.
//!
//! What remains: [`crate::split`] makes no drum part from audio (the bass, the lead and the
//! chords as before); a drum part still comes from a MIDI file, whose notes say what was
//! struck. ⛔ Do not bring back a classifier of a loop's pieces before the patent ends, and only
//! after a new search.
