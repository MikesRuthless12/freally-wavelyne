# The novelty guard's reference table

⛔ **This note lives here, not in `hooks.hash`**, because `engine/src/novelty.rs`
embeds `hooks.hash` whole (`include_str!`) in the plugin and the web app, and
nothing the app ships says how it was made (owner, 2026-10-13). Keep
`hooks.hash` to hashes only — which is all `datasetc novelty` emits.

```text
# Freally MIDI Master - the novelty guard's reference table (FR-011, TASK-039)
#
# DO NOT HAND-EDIT. HASHES ONLY. Each line is a 64-bit fingerprint of a
# *contour* - a run of (interval, onset-gap) steps - and there is no way back
# from one to a note. Nothing here names a pitch, a key, a tempo or a title.
# That is the point: this table ships inside a product that must never carry
# somebody else's notes.
#
# Rebuild it:
#
#     cargo run -p datasetc -- novelty <contours>/ > engine/data/novelty/hooks.hash
#
# where <contours>/ holds one `*.contour` listing per melody. Those listings
# are an input and are deliberately NOT in this repo - see
# docs/dataset-protocol.md section 8, which records the format, the melody list
# this file was built from, and why the inputs stay out. The command emits
# hashes only; this note stays in README.md.
#
# Built at fingerprint scheme 1, at both widths the guard looks up: n = 8
# (the screen every take must pass) and n = 12 (the loosened screen).
#
# 47 public-domain melodies - traditional, hymn, carol and classical - giving
# 834 distinct fingerprints. This replaces the 7-melody, 104-fingerprint
# starter set the guard shipped with.
#
# NOTE ON WHAT THE SCREEN CAN AND CANNOT COVER. Every melody in here is public
# domain, and that is a permanent limit rather than a stage of growth: a
# contour listing IS note data, so a commercial hook can never enter this
# table without the repo holding the thing it exists to avoid holding. The
# guard therefore catches an accidental quotation of a *well-known* melody -
# which is the embarrassment case, and a real one - and is NOT the product's
# defence against a copyright claim. That defence is that generation is
# procedural from hand-authored style parameters with no recording anywhere in
# the chain, plus the FMM-M12 provenance receipt written beside every export.
# docs/legal/disclaimer.md is the statement of it.
```
