# The owner's decisions of 2026-12-05, and the workaround each one made

Kept for good, committed and pushed (the owner, 2026-12-05 night: *"ensure that the last new fix
patent item is in my documents as task as the recorded decision and why we are holding it in case
i ever get a subpoena or something"*; *"i need recorded reasons for my workarounds, what my code
will do, does do and how it is different and not the same as any copyright, trademark, or patent
… along with the original patent/copyright/trademarked "name/code/company/dates starting and
ending for the claim" and my workaround after it on a separate paragraph/line telling my current
app name, brand name, etc. the same and what i used, the code behind it"*; *"after my decisions
have been made"*).

Each entry says **theirs** first, then **ours** on its own lines. Every reading here is the
session's, written down so the owner can say otherwise; none of it is legal advice. The register,
`docs/legal-review.md`, holds the same verdicts in its *Patents* row and its own rows. A date
marked *estimated* comes from the expiry (a US patent runs 20 years from its earliest non-provisional
filing, plus any term adjustment); ⏳ marks a date to confirm from the patent's own page.

**Ours, in every entry:** the app is **Freally Wavelyne** (brand *Freally*, freallyproducts.com),
free, AGPL-3.0-only with a commercial licence on request; Freally MIDI Master is bundled inside it
as a stock plugin. "Wavelyne" in an entry means both.

---

## 1. Mix it for me read a track's name — Landr's semantic production patent

**Theirs.**
- Type: utility patent, granted; family members abroad.
- Title: *System and method for performing automatic audio production using semantic data.*
- Numbers: **US 9,304,988 B2**; EP 3,039,674 B1; CN 105612510 B; JP 6585049 B2; CA 2887124 C; BR 112016004029 B1.
- Owner: Landr Audio Inc.
- Dates: filed about 2014-08 (*estimated* from the expiry ⏳); in force to **2034-08-30** (US), 2034-08-28 (EP).
- Status when read (2026-12-05): in force.
- The claim that came near: claim 1 (with 3 and 16). Semantic information about the audio, such as classification features taken from the user interface, picks a stored reference record, whose production data (processing actions, their settings, target features) is used to process the audio. Its description's own example is a static rule tagged by instrument, read from the tracks' names.

**Ours.**
- What it did: *Mix it for me* and the suggestions read a track's **name** against a list of words (kick, vocal, bass, pad …). Each role had stored numbers: target loudness per part, a high-pass, a ducker. That was `suggest/role.rs` (TASK-420).
- What it does now: it reads only what the audio measures. The lowest band within 18 dB of the loudest gives the high-pass (`floor_hz`). Whether half the energy lies under 120 Hz says it lives low (`lives_low`). The mean gap between onsets sets the echo division and the room (`onset_gap`). The crest factor sets the reduction (`reduction_for`). Nothing reads what a track is called, and *Mix it for me* moves no fader.
- What it uses: Wavelyne's own measurements (band energies, onsets, crest factor), no stored per-instrument record.
- The code: `crates/wavelyne-app/src/suggest/{rules.rs, mod.rs, mixit.rs}`, `crates/wavelyne-studio/src/suggest.rs`, commit `2819c7d9`; tests `a_suggestion_never_reads_what_the_track_is_called`, `mix_it_for_me_moves_no_fader`.
- How it is different: no semantic or classification information about the audio, no database of reference records, no record picked by such information. Every number comes from the track's own measured sound.
- Decision: by the owner's rule *no live patent* (2026-12-05: *"anything to do with something someone patented i do not want in any of my apps from now on"*), changed the same evening without a separate question, because the claim plainly read.

## 2. A lesson scored the best of two plays — Ubisoft's timing patent

**Theirs.**
- Type: utility patent, granted.
- Number: **US 9,132,348 B2**. Owner: Ubisoft Entertainment.
- Dates: filed about 2007-10 (*estimated* ⏳); in force to **2027-10-01**.
- Status when read (2026-12-05): in force.
- The claim that came near: claims 1 and 7. When a note is played at least twice inside its time window, it is scored by the shorter of the plays' distances from the exact time.

**Ours.**
- What it did: the lessons' score follower (`follow::timed`) took the play nearest the beat.
- What it does now: the **first** play of a pitch inside reach is the one scored. A second play is an extra, never a better try.
- The code: `crates/wavelyne-score/src/follow/mod.rs` (the first unused play, ordered by onset), commit `4e4fa647`; test `a_note_played_twice_is_scored_by_its_first_play`, watched failing first.
- How it is different: no choice between plays by their distance from the time; order alone decides.
- Decision: *no live patent* (2026-12-05), changed the same night.

## 3. Sounds classified against stored ones — Sunhouse's audio-event patent

**Theirs.**
- Type: utility patent, granted; EP 3,889,954 B1 is narrower (a blend of zones' sounds), its other members are about sensors.
- Number: **US 10,283,101 B2**. Owner: Sunhouse Technologies, Inc.
- Dates: priority about 2015-09 (*estimated* ⏳); in force to **2035-09-25**.
- Status when read (2026-12-05): in force.
- The claim that came near: claim 1 (and 3, zones). An audio event is classified by comparing its n-dimensional representation with expected representations of several kinds of event.

**Ours.**
- What it did:
  - (a) the lessons' acoustic-kit listener gave each stroke a piece by comparing its bands, flatness, centroid and decay with fixed zones;
  - (b) MIDI Master's extractor sorted a loop's hits into drum lanes the same way, and gated a loop as drums by how many hits looked like a kit's;
  - (c) chords were named from a chroma against 24 templates, and keys against key profiles: the lessons' readout, the extractor's chords part, the intake's key;
  - (d) MIDI Master's Reference reading sorted a song's hits into lanes, read its key and chords, and the library rebuilt a kit and patches from it by matching sounds to the nearest factory instrument.
- What it does now:
  - a kit is heard by its **onsets only**: no piece named from a sound;
  - no drum part is made from a recording, and a drum loop alone comes in as nothing heard;
  - **no chord or key is named from a recording.** The Listen dialog shows the notes heard, from the bass up (*Notes heard: A C E G*, 18 languages), and a lesson checks the asked chord's notes one by one;
  - the Reference reading and the kit and sound rebuilds are out, their files kept with the reason.
- What it keeps: notes named by their **measured pitch** (the tuner, note listening, a melody or bass to MIDI). The owner kept these, being a measurement and not a comparison with stored kinds.
- The code:
  - `crates/wavelyne-score/src/listen/{mod.rs, drums.rs, chords.rs}`;
  - `crates/wavelyne-app/src/score/listen/mod.rs` (`notes_heard`);
  - `crates/midi-master/extract/src/{lib.rs, drums.rs, chroma.rs, reference.rs}`;
  - `crates/midi-master/library/src/{reference_kit.rs, reference_sounds.rs}`;
  - `crates/wavelyne-app/src/intake.rs`;
  - commits `4e4fa647`, `0222be36`, `f027e163` and the commit holding this file;
  - tests `a_held_chord_is_never_named_from_audio`, `the_readout_says_the_notes_from_the_bass_up`, `a_drum_loop_alone_is_refused_as_nothing_heard`, `a_beat_led_loop_keeps_its_bassline`.
  - **Wavelyne Tune** (found by the whole-codebase check the same night): its Auto Key named the key a voice sang in, matching its pitch classes against key profiles, and its sidechain key named a beat's key from chord templates. Both are out (`crates/wavelyne-tune/src/{key.rs, sidechain.rs, tuner.rs}`): a fresh Tune pulls to every semitone until the producer chooses a key (`a_fresh_tune_is_chromatic_and_hears_no_key`).
- How it is different: nothing compares a sound's features with stored or expected representations to say what kind of event it is.
- Decision: the drums by the rule *no live patent* (2026-12-05). How far the claim reaches into chords and keys was put to the owner, and he chose **"Chords, key, Reference out (Recommended)"** (2026-12-05 night, in chat).

## 4. The guitar course's fretting search — Apple's chord-difficulty patent (⏳ being changed)

**Theirs.**
- Type: utility patent, granted; its sibling US 8,269,094 B2 (a chord grid with a displayed difficulty for two chords in a row) was read and does not reach Wavelyne.
- Number: **US 8,759,658 B2**. Owner: Apple Inc.
- Dates: filed about 2009 (*estimated* ⏳); in force to **2029-07-20**.
- Status when read (2026-12-05): in force.
- The claim that came near: claims 1 and 8. A difficulty rating of a chord's fingering, computed from physical fingering criteria and the strings' tuning.

**Ours.**
- What it does today: the course's fretting search (`crates/wavelyne-score/src/frets/search.rs`) prices each way of placing a slice's notes with sixteen rules (stretch, open strings, the little finger, position height …) and keeps the cheapest. For a chord, that price is a difficulty measure of its fingering.
- What it will do: a chord a lesson does not write out is placed by **fixed rules, with no difficulty measure**:
  1. the table's shape, if one plays it (`arrange::shapes::SHAPES`, in table order);
  2. else the placement at the position the hand already holds;
  3. else the lowest position.

  Single notes and a line's legato keep today's search.
- How it will be different: no rating of a chord's fingering is computed, and no chord is chosen by comparing ratings.
- Decision: the owner chose **"Fixed rules until 2029 (Recommended)"** (2026-12-05 night, in chat).
- **Done (2026-12-06):** `crates/wavelyne-score/src/frets/search.rs` — a chord's ways carry no price (a lesson's written chord, the table's shape — the first in table order — and every other placement, the lowest position first), and the search takes ONE way per path for a chord: the one at the position the hand holds, else the first. A line's single notes keep the search.
- **Measured against what it replaced:** every fretting suite (`fret_fixtures`, `guitar_lessons`, `guitar_sweep`, `song_hands`, `bass_fixtures`, `bass_lessons`) chose exactly the placements it chose before: the fixed rules lose nothing on the course's own material. ⚠ So no test could be watched failing first: no fixture changed.

## 5. Every reverb's Size control — a room-size patent

**Theirs.**
- Type: utility patent, granted. Number: **US 10,559,295 B1**. Owner: an individual inventor.
- Dates: priority **2017-12-08**; in force to **2038-12-07**.
- Status when read: in force.
- The claims that came near: 1, 5, 8, 10, 13. A perceived-room-size control that:
  - adjusts a nominal impulse before convolution;
  - adjusts the length of a reverberation network's delay lines from their nominal length;
  - sets a decay time from the size, taking air absorption into account;
  - or scales a modal bank's decay rates.

**Ours.**
- What it did: Size controls on Wavelyne Reverb, Plate, Spring, the Room device, the cabinet, Stutter, Shaper and the rack convolver's Stretch. Each moved the network's lines or resampled the impulse.
- What it does now:
  - the shared network has no size setter (`crate::fdn`: `set_size` removed; `Fdn::at_scale` builds at fixed lengths), and an impulse is never resampled (`Impulse::stretched` removed);
  - the controls are **retired, their places kept**: drawn nowhere, read by nothing, an old project's value read past;
  - modes, chambers and ambience types no longer scale a tank.
- The code: `crates/wavelyne-dsp` (fdn, reverb, plate, spring, room, cabinet, convolver); test `tests/a_retired_control_changes_nothing.rs`.
- How it is different: no control sets a room size, moves a delay line from its nominal length, or stretches an impulse. Each device's lines are its old default's.
- Decision: *no live patent* (2026-12-05: *"including the one's that await my decision"*).

## 6. Width's low split — Dolby's stereophonic widening patent

**Theirs.**
- Type: utility patent, granted. Number: **US 8,391,498 B2**, *Stereophonic widening*. Owner: Dolby Laboratories.
- Dates: in force to **2029-11-23**; filed about 2009 (*estimated* ⏳).
- The claims that came near: 1, 4, 10, 11, 14. Widening by decorrelating only the range above a split between 300 Hz and 3 kHz, the lows left alone, for loudspeakers close together.

**Ours.**
- What it did: Wavelyne Width left everything under 400 Hz unwidened by default.
- What it does now: no Wavelyne device holds the lows back from a widening anywhere between **150 Hz and 6 kHz**:
  - Width's Crossover 1 runs 40–150 Hz (default 120 Hz), and its Crossover 2 runs 6–16 kHz;
  - Sub's and the pair's floor, Bass Unison's crossover and Chorus's Low Keep are held the same;
  - Utility's Spread runs after its Width and mono fold.
- The code: `crates/wavelyne-dsp` (width, sub, pair, bass unison, chorus, utility); tests `no_split_holds_the_lows_back_between_150_hz_and_6_khz`, `the_default_widens_at_250_hz`, `the_stages_run_in_the_order_written_down`.
- How it is different: the claimed split range is never used; any split sits at least an octave clear of it.
- Decision: *no live patent* (2026-12-05).

## 7. AAC decoding — a patent-pool codec

**Theirs.**
- Type: a codec whose patents are licensed through a paid pool (AAC). Not one licence free to all.

**Ours.**
- What it did: MIDI Master's extractor could decode AAC through symphonia's `aac` feature.
- What it does now: the feature is removed. An `.m4a` holding ALAC still opens; one holding AAC is refused as a codec this build has not got.
- The code: `crates/midi-master/extract/Cargo.toml`; test `decode::tests::no_aac_decoder_is_compiled_in`; commit `a5ee231d`.
- Decision: the owner chose (2026-12-04 late) to take it out first rather than search it. Since 2026-12-05 night, only patents licensed free to everyone are allowed (*"Allowed if free to all"*), and AAC is not one of them.

## 8. "808" as a name — Roland's TR-808 mark

**Theirs.**
- Type: registered trademark (word mark).
- Mark: **TR-808**. Owner: Roland Corporation.
- Number: US reg. **6,082,363**, serial 79/262,957, classes 9 (including software) and 25. Filed 2019-01, registered 2020-06, live. These come from third-party mirrors of the USPTO record ⏳ (to confirm on TSDR).
- No registration for *808* alone was found (a web search of trademark mirrors, 2026-12-05).

**Ours.**
- What it did: "808" was a **name** a user read in 21 factory presets (*808 Weight*, *Hard Knock 808* …), the kit piece in all 11 kits, a preset tag, two instrument phrases in 18 languages, 186 MIDI Master style names and the lessons' prose.
- What it does now: every such name says **Sub** / **Sub bass**, in all 18 languages:
  - the preset names (*Sub Weight*, *Hard Knock Sub* …);
  - the tag, merged into the existing *sub bass*;
  - the kit piece, named *Sub*;
  - the instrument words, the style names and the lessons.
- What stays: code names (ids, file names, identifiers) and the reading of a user's own MIDI track names (a track the user called "808" is still read as bass), since neither is a name Wavelyne shows.
- The code: `crates/wavelyne-dsp/presets/*.toml` and their generators under `scripts/presets/`, `src/i18n/tags/*.json`, `src/i18n/score/*.json`, `crates/midi-master/data/**`, `crates/wavelyne-score/data/lessons/**`; the commit holding this file.
- How it is different: no other company's model number is used as a name.
- ⏳ The docs site's three lines change at its next build, because its keys are hashes of the English. The changelog's past entries stay as the record.
- Decision: the owner chose **"Rename to plain words (Recommended)"** (2026-12-05 night, in chat).
- **Applied by the same rule to the rest of the family and to keyboard brands:**
  - **TR-909**: Roland's live US registration 6,039,352 (serial 79/262,901, registered 2020-04-28, class 9 including software plug-ins; ⏳ TSDR).
  - **TR-707 and TR-606**: the same family's model numbers.
  - **RHODES**: live US registrations 2,236,471 (electronic pianos) and 3,010,911 (music software).
  - **WURLITZER** and **HOHNER CLAVINET**: US registrations cancelled (2019, 2020), but each is still a maker's name.
  - **Ours:** the four machines' voices are *Deep Analog*, *Punchy Analog*, *Early Digital* and *Small Analog* (`crates/midi-master/library/src/{presets/taxonomy.rs, drumkit.rs}`, `crates/midi-master/synth/src/drummachine.rs`). The keyboards are *Tine Electric Piano*, *Reed Electric Piano* and *Clav* (`synth/src/piano.rs`, `taxonomy.rs`). The *clavinet* tag is gone (its six presets carry *keys*).
  - **Kept as generic, recorded as cleared:** *Melodica* (US registrations cancelled 2021; a later registration disclaimed the word) and *Kalimba* (expired 1992).

## 9. "Leslie" in a preset name — a rotating-speaker brand

**Theirs.**
- Type: a product brand (a rotating speaker cabinet's maker's name), used here as a name.

**Ours.**
- What it did: the factory preset *Organ Leslie Even* (the Compressor's library), and the organ synth's comments.
- What it does now: the preset is **Organ Rotary Even**, and the comments say *rotary speaker*.
- The code: `crates/wavelyne-dsp/presets/compressor.toml`, `scripts/presets/m12/compressor.mjs`, `scripts/presets/m12-levels.json`, `crates/midi-master/synth/src/reed.rs`.
- Decision: under his rule that another's mark appears only as a factual mention (*Nothing of anyone else's › Trademarks*), changed in the whole-codebase check.

## 10. The split sheet's company names — other companies' marks

**Theirs.**
- Type: 192 company names and marks: 99 record labels and 93 sample and loop companies. One is built on an artist's stage name, and a few on a person's nickname or persona.

**Ours.**
- What it was: two suggestion lists for the PDF's credit fields, carried from Freally Handscore (`crates/wavelyne-score/data/credits/`).
- What it does now: **Wavelyne offers no list of other companies' names.**
  - Nothing in Wavelyne read them: the credits come from the Ledger, and the label field is left out (`src/pdf/credits.ts`).
  - The files are kept as the record, each marked *never offer it again*.
  - The person-derived entries go with the pre-public name scan.
- Decision: the owner chose **"Take both lists out (Recommended)"** (2026-12-05 night, in chat).

## 11. The headphone model list — the AutoEq project's names (copyright, credited)

**Theirs.**
- Type: copyright, under licence. Work: the AutoEq project, **MIT**, Copyright (c) 2018-2022 Jaakko Pasanen, at commit `7ae0f56d53074872b028649617a22bbb4232feb7`.

**Ours.**
- What it is: 522 over-ear model names the headphone correction dialog offers (`crates/wavelyne-app/data/headphones-autoeq.txt`). Names only: no measurement is in the repository. A curve is fetched from that commit only when the producer asks for it and has allowed it (`crates/wavelyne-app/src/headphones.rs`).
- What changed: it is now credited in `THIRD-PARTY-NOTICES.md` and the credits (`scripts/check-licences.mjs`), as MIT requires. A measurement reviewer's online handle left the comments for a description (the owner's rule: no person's name in a public repository but in a licence notice). Headphone names are their makers' marks, used only to say which headphone a curve is for.
- Decision: found uncredited by the whole-codebase check (2026-12-05) and credited; no choice was needed.

---

# The patent check's findings, and the owner's choices (later the same night)

Two background agents ran together (the owner's rule): one listed what is built and planned, one read
the patents in force against it. Google Patents refused both agents about halfway (503), so a claim
not read word for word is marked so; the rest were read on Google Patents or the EPO's publication
server. Each finding went to the owner with several workarounds, his recommended-first and free-first;
his answers are below in his words. **Each workaround's measured cost against what it replaces** (the
owner's *"as good as theirs, or close, and measured"*) is written once it is built: ⏳ marks one not built.

## 12. MIDI Master's pitch generators — Mixed In Key's melody patent (⏳ written, HELD for the owner)

**Theirs.**
- Type: utility patents, granted.
- **US 11,640,815 B2**, *Lane- and rhythm-based melody generation*, Mixed In Key LLC. Priority 2019-03-22, filed 2020-12-29, granted 2023-05-02. In force to **2039-10-09** (adjusted).
- Its parent, **US 10,896,663 B2**: granted 2021-01-19, in force to about 2039-07 (*estimated* ⏳).
- Status when read (2026-12-05): both in force.
- The claims that came near: claims 1, 10 and 20 of '815. Machine-readable constraints are received (rhythm and pitch), and a sequence of elements is generated, each a pitch or a silence with a duration. A pitch is assigned **from a probability distribution of candidate pitches determined by the pitch constraint**, and the result is rendered. Claim 5 builds the distribution from whether a pitch is allowed times its distance from the last note; 8 and 9 cover a step and a leap. The parent's claims 1, 10 and 12 take the constraints from a user through an interface.

**Ours.**
- What it does today (the session's reading: it reads):
  - the melody (`crates/midi-master/engine/src/generators/melody.rs`) draws step, third or leap by weight over the key's scale degrees, with chord-tone snaps and colour tones at random;
  - the counter-melody (`counter.rs`), the bass (`bass.rs`) and the sub-bass slides in the drum part (`drums.rs`) pick degrees, approaches and intervals at random;
  - close by the same reading: the chord progressions chosen by weight (`chords.rs`), and Wavelyne Arpeggiator's Random mode (`crates/wavelyne-dsp/src/devices/note.rs`).
- What it will do: **every pitch follows fixed rules.** A contour plan sets the line's shape; strong beats take chord tones; the notes between move by step toward the next chord tone. Randomness stays only in rhythm, velocity and timing. The chord progressions and the Arpeggiator's Random mode get the same treatment.
- How it will be different: no pitch is drawn from a distribution over candidate pitches.
- Measured once built ⏳: the same style and coherence tests the generators pass today, and how many distinct melodies a hundred Generates give.
- Decision: the owner chose **"Fixed-rule pitches (Recommended)"** (2026-12-05 night). Held as TASK-LEGAL4 (a) until done.
- ⚠ **And Amper's US 10,163,429 B2 reaches the same generators** (read 2026-12-06: emotion-type and style-type descriptors driving composition; see *Still to read* › 2026-12-06): whichever way § 12 goes, the moods become musical facts, never emotions, or the generators stay out.
- **Written, not merged — held for the owner (2026-12-06):** the change is on the branch `legal/fixed-rule-pitches` (`516055fc`). Measured against what it replaced, it loses most of MIDI Master's variety: 18 tests that pin it fail — a different melody, bassline, harmony and counter for practically every seed; every mood's variety floor; no part collapsing to a handful of outputs; two artists never writing the same part; a second Chords press drawing another progression; the copy guard redrawing a part that copies a known hook. By his rule *"as good as theirs, or close, and measured"*, he is told the gap before it lands. Options for him: (1) land it as is, MIDI Master's Generate giving nearly the same notes each time for a style; (2) vary by rule rather than by draw — the seed choosing among a few fixed contour plans and progression families, which is a construction question (is choosing a stored plan by seed a "distribution of candidate pitches"?); (3) leave MIDI Master's pitched generators out until 2039; (4) a licence, for later, if money allows. Until he chooses, the current generators stay as they are and the register's *Patents* row stays flagged for them.

## 13. Mix it for me across tracks — Landr's multitrack patent (⏳ being changed)

**Theirs.**
- **US 9,654,869 B2**, *autonomous multi-track audio processing*. Landr Audio (from MixGenius; assigned from Queen Mary, University of London). Priority 2012-05-08, granted 2017. In force to **2033-10-10**, fees paid; GB 2503867 B also in force.
- Claim 1: tracks received; a feature extracted from each; a processing function per track, set from its features under rules, **at least one for one track and at least one for several tracks**; the tracks processed and output.

**Ours.**
- Today: *Mix it for me* sets each card from its own track. Its Ducker reads another track (the key: `crates/wavelyne-app/src/suggest/rules.rs`), and the master is landed over the whole mix.
- Will do: **one track at a time.** Each card is set from its own track only, on the producer's press. The Ducker's threshold is never set from the key track; the producer sets it. Landing the master stays its own press.
- Different: no rule spans several tracks.
- Decision: **"One track at a time (Recommended)"** (2026-12-05 night). TASK-LEGAL4 (b).
- **Done (part 1):** the Ducker's suggestion reads no other track and moves nothing; the producer sets it (`crates/wavelyne-app/src/suggest/rules.rs` `ducker`, `mod.rs` `rule_for`; test `the_ducker_suggests_nothing_and_reads_no_other_track`). **Done (part 2, 2026-12-06):** *Mix it for me* sets the cards only; *Land the master* is its own press (`mixit::Press::{Cards, Land}`, `finalcheck_land_master`); tests `mix_it_for_me_sets_the_cards_never_the_master_and_one_undo_puts_them_back`, `no_press_both_sets_the_cards_and_lands_the_master`, and the page's two-press tests.

## 14. The strip compressor's Source picker — Landr's semantic patent, claim 3 (⏳ being changed)

**Theirs.** **US 9,304,988 B2** (§ 1 above), claim 3: the semantic information, such as an instrument, entered in the interface picks a stored record whose production data then processes the audio.

**Ours.**
- Today: the strip compressor's *Source* (General / Vocal / Guitar / Bass / Synth / Drums: `crates/wavelyne-dsp/src/strip.rs`, `devices/dynamics/compressor.rs` `StripSource`) picks a stored voicing by instrument name.
- Will do: the six voicings stay, **named by how the compressor behaves** (General, Levelling, Optical, Slow optical, Clean, Fast). No instrument word, so nothing about the audio is given. Old projects keep their choice by its place in the list.
- Decision: **"Name by what they do (Recommended)"** (2026-12-05 night). TASK-LEGAL4 (c).
- **Done:** General, Levelling, Optical, Slow optical, Clean, Fast, in 18 languages; the control is *Style* (`crates/wavelyne-dsp/src/strip.rs` `Source`, `src/components/mixer/stripFx.ts`); a project keeps its choice by its place. Tests: `the_compressor_styles_name_no_instrument` and the mixer's picker test (watched failing first on the old names). Measured: the six voicings are the same numbers as before, so the sound is identical; only the words changed.

## 15. Headphone correction's model list — Sonarworks' composite-curve patent (⏳ being changed)

**Theirs.** **US 10,021,484 B2**, Sonarworks. In force to **2035-02-25**. Claims 12, 13 and 18: an EQ set from a composite curve averaged from measurements at several positions spanning the headphone's driver.

**Ours.**
- Today: the dialog offers 522 models whose curves come from the AutoEq project (§ 11). Whether its reviewer averaged several re-seatings is a construction question.
- Will do: **the producer's own curve file only** (*Load a curve file…*). The model list leaves the dialog; its file is kept with the reason; the correction itself stays.
- Decision: **"Your own curve file only (Recommended)"** (2026-12-05 night). TASK-LEGAL4 (d).
- **Done:** the dialog offers *Load a curve file…* and says Wavelyne downloads nothing; the model list, its address, its download permission and its three commands are gone (`crates/wavelyne-app/src/headphones.rs`, `src-tauri/src/headphones.rs`, `src/components/mixer/HeadphonesDialog.tsx`); the reviewer's handle left the credit line with it. Test: `offers no model and downloads nothing` (watched failing first). Measured: a loaded curve plays exactly as before (the same parser and fit); what is lost is the convenience of a list.

## 16. A master's target by platform — Landr's semantic patent, the destination (⏳ being changed)

**Theirs.** **US 9,304,988 B2** again. Its description counts the output destination as information about the audio, though it also says the destination is not stored in its database.

**Ours.**
- Today: *Mix it for me*'s master and the masters export pick a target loudness and ceiling by platform name.
- Will do: **the producer sets the target loudness and the ceiling as numbers**; the platforms' published figures are shown beside them as text, and nothing picks settings by a platform's name.
- Decision: **"Numbers you set (Recommended)"** (2026-12-05 night). TASK-LEGAL4 (e).
- **Done (2026-12-06):** the Final Check keeps the masters the producer sets (`finalcheck::state::MasterTarget`: name, loudness, ceiling, tolerance, file), the masters are made from them and *Land the master* uses the first; the platform table is text for reference, nothing set from it; a file's old ticked platforms are read past (`ticked_platforms_from_before_never_become_numbers`). Measured: a master lands exactly as before for the same numbers (the same search and limiter); what changes is that the producer types them.

## 17. Wavelyne Harmony — Singtrix's harmony patent (kept, its limits written)

**Theirs.** **US 9,626,946 B2**, Singtrix. In force to **2033-10-21**. Claim 10: a pre-recorded song analysed for its chord information; the accompaniment sent out delayed by at least that analysis; the singer's melody taken in; harmony notes made from the chord and the melody. Its family (US 8,847,056, 9,123,319, 9,418,642, 10,283,099) needs the accompaniment's audio analysed: does not read.

**Ours.**
- Harmony (`crates/wavelyne-dsp/src/devices/spectral.rs`) reads the chord from the notes on a MIDI track the producer names, up to 2 beats ahead. It never analyses audio and adds no delay for the chord.
- **Its limits, written:** never chords from audio, never the whole song analysed ahead, and no delay added for the chord.
- Decision: **"Keep, limits written (Recommended)"** (2026-12-05 night).

## 18. Planned features — the limits that keep each outside (accepted)

The owner chose **"Accept all (Recommended)"** (2026-12-05 night). Each limit is written in its roadmap task.

| Theirs (number, owner, in force to) | Ours: the planned task and its limit |
|---|---|
| US 8,428,270 B2 (Dolby, to 2027-03-30); US 9,450,551 B2 (to 2029-07-19) | TASK-1254, clip gain a word or hit at a time: the producer draws the segment; no automatic finder before 2029-07-19. |
| US 9,489,938 B2 (Yamaha, to 2034-05-16) | TASK-764: no keyboard that sings the next syllable per key before 2034. |
| US 10,354,627 B2 (Yamaha, to 2038-09-28) | TASK-761, 768: never the sung waveform or the phonemes drawn on the roll at their sung time; note blocks with their syllable text. |
| US 9,324,330, 9,666,199, 10,290,307, 11,127,407, 12,033,644 (Smule, to 2033–2034) | TASK-766: syllables found from the lyrics and placed on the producer's MIDI notes, never a beat grid; re-pitched and stretched to fill each note, no silence padding. |
| EP 2,926,571 B1, EP 3,028,476 B1 / US 9,712,939 (Dolby, to 2034) | TASK-898: classic vector-based amplitude panning; an object's size from virtual sources that move with it; never a cost function on a centre of loudness. |
| EP 2,296,145 B1 (Fraunhofer, to about 2029-02-17) | TASK-815's beats mode: slices re-timed, each played from its own start at its own speed; never a stretch between pasted transients. |
| EP 3,608,903 B1 (Spotify, to about 2039) | TASK-723A: the separator predicts each stem's spectrogram directly; no mask stored or applied. |
| EP 4,005,243 B1 (algoriddim) | TASK-723, 851, 726: separation offline onto tracks only; never decomposed while playing, never transitions between decomposed songs. |
| US 10,396,744 B2, 10,972,065 B2, 10,763,812 B2, 11,469,731 B2 (iZotope, now Native Instruments; to about 2038) | Frequency Carve and every carve: never a track's loudness alone compared with its loudness beside others; the Masking Radar stays as it is (a symmetric overlap score, read as outside). |
| US 8,022,286 B2 (Celemony, to 2029-06-15) | Retake (TASK-700–718): no Fourier transform anywhere in the polyphonic path, the note finder included, and never impulsive event objects matched to notes. |
| US 10,714,065 B2, 10,971,122 B2, 12,300,203 B2 (Mixed In Key, to 2038) | The chord track and its devices: never running parts linked so a chord change rewrites them, never a chord-tone or tension display between a part and the chord track. |
| US 11,211,039 B2 / EP 3,786,942 B1 (Yousician) | TASK-172, 843: a strobe drawn from the measured cents only, never waveform segments cut at the target period. |
| US 11,609,737 B2 (Dolby, to 2039-07-04); US 9,111,580 B2 (Harman, to 2033-10-31) | TASK-819: alignment by waveform correlation alone, one search and a sub-sample peak; no attack-envelope correlation, no successive coarse shifts. |
| US 9,263,016 B2 (Roland; claims not read) | The Strummer: no sorting by pitch until its claims are read. |

## 19. Other people's files — Pro Tools sessions and a Downloads page (plan changed)

**Theirs.** Pro Tools' `.ptx` is encrypted (the roadmap's own word), and US anti-circumvention law forbids getting past such a protection, for interoperability too in most cases. TASK-872's Downloads page would have shown other makers' screenshots and text and accepted their licences on the user's behalf.

**Ours.** TASK-999: Pro Tools sessions come in through **AAF**, the open exchange format Pro Tools itself exports; no `.ptx` reader. TASK-872: Downloads becomes **links to each maker's own page**; the user installs and accepts their licence themselves.

Decision: **"AAF only; links only (Recommended)"** (2026-12-05 night).

## Still to read (Google Patents refused the agents; the next pass, when it answers or through the owner's Chrome)

**Added 2026-12-06, before building, HELD:** *a visible cue when a person in a shared room is talking* (TASK-1343 (4), the accessibility rule's *"every sound has a visible counterpart"*), a mark beside their name in the roster when their voice's level passes the room gate's threshold. A web search found a crowded field: US 9,210,269 B2 (*Active speaker indicator for conference participants*, publication 2014/0118472; likely in force), US 2012/0182381 A1 / WO 2012/049320 A1 (*Auto Focus*: a sound-level comparator with a minimum time marks the active participant), US 2005/0075885 A1 (*Visual indication of current voice speaker*: icons beside speakers' names), US 2008/0117838 A1 (*Conference roll call*: an icon near the current speaker's name) and EP 2,439,945 B1 (per-participant level beside each icon; its claims are about panning). None of their claims was read, so nothing is built until they are; the clean alternatives to weigh then: a level meter per person (a VU meter, a 1939 technique, with no "is talking" decision), captions, or no room cue (the room is audio the person chose to join). Until then a remote voice in a room has no visible cue; every other sound the app makes has one (the metronome's beat dots, the count-in's own Record state, the announcer).

**▶ Claims read the same night (Google Patents, in the owner's Chrome; not legal advice):** **Cisco's US 9,210,269 B2** (*Active speaker indicator for conference participants*, priority 2012-10-31, **active**, adjusted expiration 2033-12-21): every independent claim (1, 6, 11, 16) needs requests to join from **a plurality of user devices proximate one endpoint**, their audio energy values (or registration audio) received, and the active speaker **among those co-located people** identified and sent to the far endpoint — Wavelyne's room has one producer per machine, and a remote voice's level is measured from that person's own received track: no co-located devices, nothing identified among them, nothing sent. Not read. **Microsoft's US 8,848,020 B2** (granted from US 2012/0182381 A1, *Auto Focus*, priority 2010-10-14, **active** to 2032-10-09): every independent claim (1, 30, 34, 45, 46, 47) displays an active participant in a **first, larger area** and an inactive one in a **second, smaller area**, with a manual override (claim 1: ended by a play button) — a mark beside a name moves nobody between areas. Not read. **Microsoft's US 8,885,298 B2** (granted from US 2008/0117838 A1, *Conference roll call*, priority 2006-11-22, **active** to 2030-03-07): every independent claim (1, 7, 11) needs **two computerized roll attendants** each keeping a roll call, and participants **authenticated by a verifiable digital signature** with a mark that each is authenticated — the room's names are user-typed and unverified (`src/state/room.ts`), and nothing is signed. Not read. **Microsoft's US 2005/0075885 A1** (*Visual indication of current voice speaker*: icons beside speakers' names in a participant list): **expired** 2025-02-28 (Expired – Lifetime). **Apple's EP 2,439,945 B1**: **expired** (Expired – Lifetime). **So the cue is built** (2026-12-06): a *talking* word beside a remote person's name in the roster while their received voice is over the room gate's own thresholds (open −45 dBFS, close −51, `lib/room/gate.ts`: the hysteresis of a voice-operated switch, a decades-old technique), measured on this machine from the track it receives. What it does not do, on purpose: no areas, no reordering, no layout chosen by who speaks, no identity sent anywhere.

**▶ Read 2026-12-06, the night session (Google Patents in the owner's Chrome; status from each patent's own page; not legal advice):**

- **Fallen away:** EP 3,608,902 (**withdrawn**); Apple's US 8,990,737 and US 9,678,926 (**expired**, lifetime), US 9,934,201 and US 7,917,360 (**expired**, fees unpaid); Howling Technology's US 8,729,374 and Oben's US 10,008,193 (**expired**, fees unpaid): Retake's singer is clear of both.
- **Roland's US 9,263,016 B2** (*Sorting a plurality of inputted sound generation instructions*, active to 2033-01-28; claims 1, 8, 16, 24 read): every independent claim needs a chord's notes **sorted into an ascending or descending pitch order** *and* that order **switched by time thresholds** between consecutive groups (claim 1: the latter group reversed when the two groups' reference times are within a second period; 8, 16, 24: the order flipped when the latest note comes within a second threshold of the start note). **Wavelyne Strummer** plays a chord in the order its notes arrive (it never sorts) and its *Alternate* turns every chord with no time test: not read. **The limit stands, now with its reason:** the Strummer never sorts by pitch while *Alternate* exists; to sort by pitch one day, the turn by timing must not come with it.
- **Avid's US 8,829,322 B2** (*Metrical grid inference for free rhythm musical input*, active to 2033-03-12; claims 1, 16, 17): a metrical grid chosen for played notes **based in part on an a priori probability of that grid, independent of the notes**, then annotated and stored. Wavelyne infers no tempo from freely played MIDI (imports adopt the session tempo); MIDI Master's loop fit (`extract/src/grid.rs`) scores candidate bar counts only by how well the hits sit on them, with an absolute threshold, and breaks an octave tie by the session's tempo — no probability of a grid anywhere: not read. **Design rule D15: never weight a tempo or a grid by how common it is.**
- **Apple's US 9,251,255 B2** (*Fast search in a music sharing environment*: a fast-search server): outside, Wavelyne has no server. **Qualcomm's US 8,865,991 B1** (*Portable music player*): outside, Wavelyne is not one.
- **Fraunhofer's US 9,230,558 B2, US 9,236,062 B2, US 9,275,652 B2** (*Device and method for manipulating an audio signal having a transient event*; active to 2029-02-17, 2029-09-29, 2031-11-16; claim 1 of the first read): a stretch of the part holding a transient, then an **unstretched copy of the transient (with a little before or after it) inserted where the transient lies**. Wavelyne's built stretch is WSOLA (`wavelyne-studio/src/stretch.rs`: frames laid by waveform similarity, nothing cut out or pasted back): not read. The planned beats mode keeps its accepted limit (EP 2,296,145 B1 above): slices re-timed, never a stretch between pasted transients.
- **algoriddim's US 10,887,033, 11,216,244, 11,347,475, 11,462,197, 11,488,568, 11,740,862** (live decomposition, its playback and visualisation, transitions between decomposed signals, an effect on a decomposed part, transport control, accelerated decomposing; **all active, to 2040–2042**): separation is not built (TASK-723 is open); its accepted limit stands (offline onto tracks only, never decomposed while playing, never transitions between decomposed songs), and **their claims are read before TASK-723's first code**.
- **Apple's US 7,514,620 B2** (*Method for shifting pitches of audio signals to a desired pitch relationship*, **active, adjusted expiration 2027-04-04**, not lapsed as once thought; claim 1 read): two or more received audio signals, one chosen as the reference, each other one tuned to a desired pitch relationship with it. No Wavelyne feature does: Tune corrects one voice to a scale, Harmony makes copies of one voice, nothing tunes a recording to another track. **Design rule D16: never tune one recording to another's pitch** until 2027-04-04.
- **M14's follow-ups, searched:** **image as spectrum** (the wavetable's image import: columns are time, rows the harmonics from the fundamental up, brightness the level over 60 dB — the way image synthesisers have read a picture since the 1950s): two targeted searches after 2005 found nothing claiming it. They turned up **Simply's (JoyTunes') US 11,972,693 B2** (*creating and/or selecting exercises for learning playing a music instrument*, active to 2041-07-29; claims 1 and 11): the learner heard, the parts that miss classed as a **recurring error** (the same pattern missed in two places) or a random one, and **exercises presented to fix the recurring one** — Wavelyne's Lessons are a fixed course and never choose an exercise from the learner's mistakes: not read. **Design rule D17: Lessons never pick practice from a learner's recurring errors** (to 2041).
- ⚠⚠ **The wavetable's Tiny Room filter reaches the room-size patent** (US 10,559,295 B1, active to 2038-12-07; claim 10 read again tonight: *a system for artificial reverberation comprising a perceived room size control … and a network of delay lines, each having a nominal length associated with the nominal room size, … the length of at least one of the delay lines adjusted from the nominal length according to the perceived room size control*). `crates/wavelyne-wavetable/src/filter/room.rs`'s **Tiny Room** is four delays in a feedback delay network whose lengths **the cutoff sets** (its period × 1, 2^⅓, 1.498, 1.782): a little room whose size the cutoff moves. It was not among the devices changed on 2026-12-05. **By that night's rule and precedent** (every control that is a room size in effect taken out), it changed (**TASK-LEGAL5, done 2026-12-06**): its lines fixed at one nominal room, the cutoff no longer moving them (the cutoff then sets its damping, its brightness), presets that use it re-rendered with the reason. **Read as outside, written down so the owner can say otherwise:** the **Pitched Room** (the same network at the period's 1, ½, ⅓, ¼, so its modes sit on the note's harmonics: a resonator tuned to the note, the cutoff a pitch) and the **Diffuser** (series all-passes at unity, a smear, no room).
- **The lost list's lower-risk techniques, named again from the code and searched** (each a Google Patents query after 2005, active results read; a search can say only that nothing was found):
  - **antiderivative anti-aliasing** of the drives and shapers (17 files): nothing claiming it; the hits were a communications patent (US 11,050,591 B2) and a pending application that **models a real audio system from captured signals** (US 2025/0111843 A1) — Wavelyne captures nothing (D8);
  - **zero-delay-feedback filters** (the wavetable's 111 types, the studio's filters): no results;
  - **bucket-brigade delays** and **tape** (wow, flutter, hysteresis): only neural-network processing (US 12,334,043 B2, JP 7,629,152 B2) — Wavelyne's effects use no network; and **Teac's CN 108,962,292 A** (granted, to 2038-02-26): an echo made by **starting several media-player applications** on one file, one delayed — not a delay line, outside;
  - ⚠ **spring reverberation: Universal Audio's US 8,391,504 B1** (*artificial reverberation employing dispersive delays*, **active to 2031-11-05**; claims 1, 16, 21 read): **more than one propagation mode of a spring** identified and all of them modelled with their dispersive delays (16, 21: a first and a second waveguide section, one per mode). **Wavelyne Spring** models each of its one to three springs as **one** dispersive all-pass chain (120 stages, `devices/reverb/spring.rs`): one path per spring, so not read. **Design rule D18: a modelled spring is one dispersive path; never two propagation modes within one spring** (to 2031-11-05). The Dispersion Delay and the wavetable's all-pass chirp model no spring.
- **The bass patents (Guoguang's and the virtual-bass field), against Wavelyne Sub** (`devices/sub/`: a sine at the source's fundamental, a band moved *down* by octaves or semitones, and **Tone**, fixed saturation curves with a fixed make-up "so a phone hears it"): **Guoguang Electric's** family (EP 3,163,905 B1 active to 2036-07-18; EP 3,163,906 B1 not in force; US 9,794,688 B2 and 9,794,689 B2 **expired**, fees; **US 10,405,094 B2** to 2035-11-04 and **US 10,893,362 B2** to 2035-10-30 active) — every claim read **shifts an octave-wide bass band *up* by a positive whole multiple of its estimated fundamental** (a frequency translator) and adds it back: Sub never translates anything up, so not read. **Sony's US 8,229,135 B2** (harmonics by down-sampling and repeating): **expired**, fees. **Apple's US 10,382,857 B1** (*Automatic level control for psychoacoustic bass enhancement*, active to 2038-03-28; claims 1, 6, 10): a gain set from the bass's **time-varying level**, its **inverse applied before the harmonics generator** and the gain after — Tone's curves are fixed, its make-up a constant: not read. The rest of the field the search returned (Creative's adaptive bass processing, Waves' content-adaptive enhancement, DTS's distortion sensing, Dirac's level-proportional harmonics, a source-separation one) is adaptive, sensing or separating, none of which Sub does. **Design rule D19: Sub never shifts its bass up by the fundamental, and Tone never wraps its curve in a level-following gain.** The NTU patents named in the lost list did not turn up by name; the field search above stands in for them.
- **The latency family** (the lost list's "DTS latency family"), against Wavelyne's delay compensation (every device reports its latency and the graph levels the tracks): a search for plug-in delay compensation in a mixer after 2005 returned two, both **abandoned** — US 2007/0043804 A1 (a hub of configurable processing nodes) and Syncdna's US 2024/0267312 A1 (collaborators' inputs synchronised over the Internet by round-trip timing packets); DTS's own active patents the search returned are spatial audio, room and loudspeaker calibration and object streaming, none of which Wavelyne does — and **DTS's US 9,236,842 B2** (*Bass enhancement system*, active to 2033-12-14; claims 1, 8, 15, 18) needs, in every independent claim, an **early-reflections module: a tapped delay line with randomised taps or coefficients** beside its harmonic generator. Wavelyne Sub has none: not read.
- **Apple's US 8,117,548 B1** (*Image preview*, **active to 2027-09-29**; all eight independent claims read, no longer on its description alone): a preview of a drawing, image, database, text, download, presentation, spreadsheet, email, project or PDF file, shown without opening its application, **on a pointer rollover** (claims 1, 5, 11), **in a window sized by the amount of data the preview has** (21, 22, 25), or **with more of the content added the longer the pointer stays** (18, 21, 25). Wavelyne's browser previews only audio, in a fixed panel, on a press (`explorer/PreviewPlayer.tsx`): not read. **Design rule D20: no preview of a file on hover, and no preview window sized by its file's data**, until 2027-09-29.
- **The rooms** (task 14: features beyond M12–M14), searched for collaborative music production: **Apple's US 8,490,012 B2** (*Collaborative media production*, active to 2028-07-10; claims 1, 14, 27) needs the originator to **pick a subset of the project's media items to share** — a room sends the whole project as one snapshot (`lib/room/relay.ts`): not read. **An individual inventor's US 9,195,965 B2** (to 2032-09-23) and **US 10,387,836 B2** (to 2035-11-24): each user's **annotations on a shared display**, stored per user and assembled in order — Wavelyne has no annotations: not read. An individual inventor's US 8,006,189 B2 (a motion picture from content bins along a script outline): outside. US 2011/0026898 A1: abandoned.
- **Editing** (task 14): Apple's US 8,165,321 B2 (*Intelligent clip mixing*): expired, fees. Ableton's patents: Push hardware (a control element, a button); its DE 10 2013 109 979 A1 (*dynamic diatonic musical instrument*): withdrawn.
- **Warping and editing: Apple's 2009 DAW family** (task 14; all independent claims read): **US 7,952,012 B2** (*adjusting a variable tempo of an audio file independent of a global tempo*, active to 2029-12-03): an audio file in the arrangement with **its own tempo, ramping from a start tempo to an end tempo**, independent of the song's — a Wavelyne clip is fitted to the one tempo map (Off, Repitch, Stretch; its material's tempo fixed by its warp bars): not read; **D21: a clip never ramps a tempo of its own.** **US 8,415,549 B2** (*time compression/expansion of selected audio segments*, active to 2029-07-20; claims 1, 7, 12, 15): a position picked on the waveform, a segment shown between **predetermined boundaries** around it, and the adjusted waveform shown with **one part of the segment marked compressed and the other expanded** — Wavelyne's warp markers are set by fitting a clip, and no page edits them or marks parts compressed or expanded: not read; **D22: an editor for warp markers, when one is built, never shows a segment's two sides as compressed and expanded around a picked position.** **US 9,213,466 B2** (*recently used functions in context-sensitive menus*, active to 2031-01-24): recently used sub-functions kept **per kind of object across sessions** and offered in that object's context menu — Wavelyne's only recent list is File ▸ recent projects: not read; **D23: no context menu offers the functions recently used on that kind of object.** US 8,198,525 B2 (collectively adjusting tracks) and US 2011/0015766 A1's grant (transient detection): **expired**, fees. The family's other hits (Shazam's media-synchronising patents) concern identifying a stream's content: outside.
- **The Explorer beyond Find Similar** (task 14): **Kick and Bass Match** (`wavelyne-studio/src/kickbass.rs`: the kick's settled pitch against the bass's root, fifth or octave, a 1990s roughness curve over the first partials, the low-end overlap and the decay fit; no key, no model) — searches for ranking samples by how well they fit together found nothing (the hits were rhythm games); **the instrument audition** (moving onto an instrument plays the selected track's notes) — nothing found; on the way, **Music Mastermind's US 9,177,540 B2** (*conforming an audio input to a musical key*, a key determined from the input): **expired**, fees.
- ⚠ **For the owner — a reading that turns on how far a claim reaches: Avid's US 7,790,975 B2** (*Synchronizing a musical score with a source of time-based information*, Avid Technology Europe, i.e. Sibelius; priority 2006-06-30, **active to 2028-12-12**; independent claims 1, 13, 17, 26): claim 1 is short — *a mapping derived between rhythmic positions in the musical score and a reference time base by the specified tempos, and the score's playback synchronised with the playback of the time-based information through it*; claim 17 is *a music notation computer program product*, and the abstract and description are about a notation program's score played in sync with video. **Where Wavelyne meets it:** (a) **the Sheets reader** (`components/sheets/SheetReader.tsx`): engraved notation of a track that **follows the song as it plays** — the sounding notes lit and the pages turned on the playhead's tick, through the tempo map; (b) read at its widest, any sequencer's tempo map playing notes with audio, which every DAW has done since about 1990 (so far older than the patent that such a reading would be a question of validity, a lawyer's). **Options, the recommended first:** (1) *recommended, free:* until 2028-12-12 the Sheets reader **stops following playback** — a sheet is read as a static page (no lit notes, no turning by itself; the section navigator still moves the playhead), and (b) is recorded as read outside, a notation program's claim, with the 1990 sequencers named; (2) keep the reader following and record both as outside (his call, as with Sunhouse's and Apple's readings); (3) a licence from Avid, *for later, if money allows*. Nothing changed tonight; his choice first.
- **Modartt's US 7,915,515 B2** (the piano's soundboard): **active, adjusted expiration 2027-10-20** — the piano's soundboard stays a fixed body filter until then (as EP 2,047,455 B1 already said).
- ⚠⚠ **Shutterstock's (Amper Music's) US 10,163,429 B2** (*Automated music composition and generation system driven by emotion-type and style-type musical experience descriptors*, active to about 2035-09-29; claims 1 and 18 read): a user interface where the user picks **emotion-type descriptors**, **style-type descriptors** and time parameters, and an engine with a rhythmic-landscape, a pitch-landscape and a piece-creation subsystem that composes and synthesizes music carrying those emotional and stylistic characteristics. **MIDI Master's Generate is close:** a genre (style) and a *mood* chosen together (its 187 mood names include emotion words: euphoric, dark, moody, aggressive, sunny, soulful, menace), drums, chords and melody generated, rendered with its instruments. **Nothing in Wavelyne exposes it today** (MIDI Master's panel is not ported, no app code calls its composer), and its generators are already held for the owner (§ 12). **Workarounds for him, with § 12's choice:** (1) *recommended, free:* MIDI Master's choices are **style and musical facts only** — every mood renamed by what it is musically (a feel, a scale, a density, an era or a place: *half-time, minor, sparse*), no emotion word anywhere and nothing that says the music carries an emotion; (2) leave MIDI Master's generators out until about 2035; (3) a licence from Shutterstock, *for later, if money allows*. ⚠ Amper's family is large (about twenty US patents from one 2015 priority); before (1) is built, the family's other independent claims are read for any that need a style descriptor alone.

Still to read after this pass: EP 3,608,902; algoriddim's US 10,887,033, 11,216,244, 11,347,475, 11,462,197, 11,488,568, 11,740,862; Fraunhofer's US 9,230,558, 9,236,062, 9,275,652; Accusonus' (now Meta's) US 9,060,052, 9,414,158, 10,891,931, 9,799,318, 10,354,634, 10,650,796 (before any de-reverb is built); Apple's US 8,117,548 (image preview; read as outside on its description) and US 8,990,737, 9,678,926, 9,934,201; Shutterstock (Amper) US 10,163,429; Apple US 7,917,360, 8,829,322, 9,251,255 and Avid US 8,865,991 (tempo leads); Roland US 9,263,016; Apple US 8,759,658's claims again (task 16 proceeds on the owner's decision); Modartt US 7,915,515's expiry; the DTS latency family; the Guoguang and NTU bass patents; Howling Technology US 8,729,374 and Oben US 10,008,193 (Retake's singer). **Read and outside:** Microsoft US 9,171,386 B2 / EP 2,766,874 B1 (Wavelyne draws no glyphs itself); iZotope US 10,635,389 B2, 9,031,243 B2, 9,350,312 B1, 11,017,795 B2; Scored GB 2,602,118 B (lapsed 2025-10-23); Obeebo US 12,198,663 B2; Roland US 8,686,274 B2; Music Tribe US 7,667,126 B2; Smule US 8,996,364 B2, 9,147,385 B2, 8,868,411 B2; Northwestern US 9,390,695 B2; Harman US 10,104,485 B2; Yousician EP 4,270,374 B1; Modartt EP 2,047,455 B1 (the piano's soundboard stays a fixed body filter to 2027); Casio US 11,854,521 B2; Creative US 10,750,278 B2; Ableton's marked patents (Push hardware only).
