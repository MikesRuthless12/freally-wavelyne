# The night's legal check, 2026-12-06/07: Phases M14.2 and M14.7, checked before any code

The owner, 2026-12-06 ~23:30 CST, in the Wavelyne session's chat: *"start the next two roadmap phases, Phase M14.2 (the stage's other families) and Phase M14.7 (every DAW's changelog, where it stopped), and put their tasks in the task list. Before any code, run the patent, copyright and trademark check on the whole task list, with both agents at the same time. If a live patent reads on an item, redesign it or leave it out. Any question only I can answer gets written down for the morning, that item waits, and the rest go on."* And ~23:40: *"for patent/copyright/trademark questions consult the global and fleet-wide and repo-wide rules and if you are still unsure, including the other coding sesion (File Manager) then don't act on it and leave any fully unsure questions for me for the morning"*.

**How it was run:** two background agents at the same time (the global rule *How the check is run*): one read the code, the docs and the plan (62 items of M14.2 and M14.7: features, techniques, copyright, trademarks); the other searched the patents in force (about 40 techniques, 120+ queries, about 90 patents read on their own pages, in the owner's Chrome). The register (`docs/legal-review.md`) and the records of 2026-12-05 and 2026-12-06 were read first, so what they had settled passed. Not legal advice: claims read and compared by the session, and a search can say only that nothing was found.

**The result:** 45 items passed or clear; one live patent reads on **built** code and was changed tonight (§ 1); one live patent reaches a planned list and the plan was changed (§ 2); ten new design rules keep other live patents outside (§ 3); the plan's names and limits were brought into line with the rules (§ 4); six questions only the owner can answer wait for his morning (§ 5, and the session's handoff).

## 1. Round robins kept per note — Fable Sounds' round-robin patent (changed in the code)

**Theirs.**

- **Patent:** US 8,404,958 B2, *Advanced MIDI and audio processing system and method*, Fable Sounds LLC. Priority 2008-01-17; filed 2011-03-02 (US 13/039,092); granted 2013-03-26; anticipated expiration **2028-01-17**. Status on 2026-12-06: **active** (Google Patents). Its continuation, US 2013/0160633 A1, is abandoned.
- **The claim that came near:** claim 1, its only independent claim: a set of alternate samples for a first note (its pitch, articulation and dynamic layer) and another for a second note; each set cycled through **independently**, **a position stored for each note's cycle**, each position **updated when its own note is played, independently of the other**.

**Where Wavelyne met it (before tonight).** Wavelyne Drums kept a turn counter per MIDI note (`turns: [u8; 128]`, moved when that note played); the Wavelyne Multisampler a cursor per zone (`next_alternate(zone)`); the wavetable synth's Multisample oscillator, *Round Robin* = *Cycle*, a cursor per zone group. Each element read on its face; the one arguable element (*articulation*) is met by any recorded note. By the owner's rule (*a live patent that plainly reads is changed or taken out; he is told*), changed tonight.

**Ours.**

- *Wavelyne Drums*, *Wavelyne Multisampler* and *Wavelyne Wavetable*'s Multisample oscillator, in *Freally Wavelyne*, by Freally. **Each device keeps one round-robin counter**, `devices::robin::SharedRobin`, which every note reads: a pad or zone plays take `turn mod its own count`. The counter steps **once per onset instant**: notes that start at the same instant share a step (a chord is one step, so a repeated chord walks its takes exactly as a repeated note does), and a note struck twice at one instant takes a new step for its second strike.
- **How it is different:** no position is stored per note or per zone, and no note's step is its own: every start moves the one counter on, so *"each position updated when its own note is played, independently of the other"* — the element the claim needs — is gone. This is a sampler's long-standing group-wide round robin (one cycle shared across the keys), used in the open for many years.
- **What it changes, measured** (pinned by `robin.rs`'s `the_shared_cycle_measured`: the share of a note's hits that repeat its previous take, 16 bars of each; per-note cycles gave 0 % everywhere):

  | Material | Two takes (the kits') | Three takes | Eight takes | A seeded random take instead (two / three / eight) |
  |---|---|---|---|---|
  | A repeated note, a roll, a repeated chord, four on the floor | 0 % | 0 % | 0 % | about 50 / 33 / 13 % |
  | Eighth-note hats, kick on 1 and 3, snare on 2 and 4 | **32.8 %** (the kick and the snare keep one take; the hats walk) | 0 % | 0 % | 47 / 41 / 12 % |
  | Sixteenth-note hats, kick and snare | 13.8 % | 0 % | 13.8 % | 45 / 35 / 10 % |
  | Two notes alternating (C, D, C, D) | 100 % | 0 % | 0 % | 43 / 33 / 17 % |

  So the shared cycle is the closer of the two free ways everywhere but the two-take drum groove, where its kick and snare stop alternating. **The gap closes with an odd number of takes:** at three takes every groove above walks its takes with no repeat (offered to the owner as **M7**: the kits rendered with three takes a sound, about half again the kits' memory).
- **The other workarounds offered to him** (free first): (2) a take chosen from a seeded hash of the onset, the pitch and the project's seed, nothing kept (immediate repeats 1 in n: 50 % at two takes, 25 % at four); (3) per-note cycles back after 2028-01-17 (not before: making and using count too); (4) for later, if money allows: a licence from Fable Sounds. Only (1) and (2) are good free ones; (1) is the closer to before (measured below). **He may choose (2) in the morning; the change is one function.**
- **His decision:** the rule of his global instructions, applied unattended (*"If a live patent reads on an item, redesign it or leave it out"*, 2026-12-06 night); told to him in the session's handoff for the morning.
- **Its sibling,** Fable Sounds US 7,915,514 B1 (three keyswitch behaviours together, to 2028-02-23): no claim reads today; **D30** keeps it away.

## 2. A list of sections that navigates the arrangement — Apple's segment-outline patent (changed in the plan)

**Theirs.**

- **Patent:** US 8,769,421 B2, a graphical user interface for a media-editing application with user-defined segments, Apple Inc. Priority 2009-04-30; granted 2014-07-01; adjusted expiration **2030-12-05**. Status on 2026-12-06: **active**.
- **The claim that came near:** independent claims 1, 15 and 26: a timeline with user-defined segments in an order, clips assigned to the segments (a segment holding two non-overlapping clips, a boundary at no clip's boundary), and **an outline area listing the segments whose navigation changes how the segments are displayed in the timeline** without touching the timeline.

**Ours.**

- *Freally Wavelyne*'s arrangement sections (a planned *"list of every section and scene, to pick, play or loop over"*; sections typed and laid on lanes). **Changed in the plan:** **no separate list of sections.** A section is picked, played and looped **in its own lane**, by a click on it (direct interaction with the timeline, which the claim's list lacks) or by the marker keys. Every function stays, a click or a key away. The Sheets reader's section navigator is notation (no clips, no timeline) and is outside.
- **The other workarounds:** (2) a list that only moves the playhead and the loop, never the view (weaker: the playhead is still drawn); (3) the list after 2030-12-05; (4) for later, if money allows: a licence from Apple.
- **His decision:** the rule, applied to the plan (nothing was built); in the morning list for his word.

## 3. New design rules, D24–D33 (each keeps a live patent outside; no claim reads today)

- **D24** — the stage's motion is never driven by a trained model, a camera or a tracked player: hands are pure functions of the notes and the plan (Yamaha US 11,557,269 B2, to 2039-08-12; pending Yamaha and ROLI filings watched).
- **D25** — no course reports how consistent a player's hits are from the audio, and none names a stroke type from the sound (RT Sixty US 11,790,801 B2, to 2041-11-14).
- **D26** — a track's serial plug-in chain is never pipelined across cores with a private task queue per plug-in (BandLab US 10,275,206 B2, to 2037-03-24).
- **D27** — the radial menu (touch and pen editing) only chooses a tool; it never sets a value by the pointer's angle (Wacom US 7,941,765 B2, to 2030-02-03).
- **D28** — pen pressure never chooses an operation through a rise and fall with a delayed confirmation (Apple EP 3,329,356 B1, to 2037-07-12).
- **D29** — the cursor ring is never sized by how far the pointer moved (Intellitact US 10,228,833 B2, to 2033-09-10).
- **D30** — no keyswitch ever reassigns other keyswitches (Fable Sounds US 7,915,514 B1, to 2028-02-23; articulations and the sampler's groups).
- **D31** — a clip dropped on a section's marker is refused, never placed into the section (Apple US 9,317,172 B2, to 2030-05-21).
- **D32** — tags and section types never set the arrangement's vertical order (Apple US 10,372,306 B2, to 2037-07-22).
- **D33** — lessons never draw per-note results onto the notation (an education company's US 11,880,507 B1, to 2042-09-29; the lessons already check held lengths, so the drawing is the element we lack, and keep lacking).

Already in force and applied to the new items: D10 (never sort spectral peaks into tonal and transient streams), D15 (never weight a tempo or grid by how common it is), D16 (nothing tunes one recording to another), D21 (no clip-own tempo ramp on audio), D22 (a drag never shows a segment's two sides as compressed and expanded), the Sunhouse rule (no drum part from a recording; slices cut, never classified), the Landr rule (no name or class mapped to settings), the Avid rule (the reader follows the notes the engine plays), the Apple fretting rule (fixed rules, no difficulty measure, to 2029).

**Leads for the next whole-codebase pass** (outside these phases, not read in full tonight): MAGIX/Bellevue Investments' generator patents (US 12,327,539 B2, EP 3,792,909 B1, EP 3,937,163 B1) against MIDI Master; iZotope's US 9,076,264 B1 (a step-sequencer pattern matrix, to 2031-10-15) against the built drum grid and pattern views; Magic Sheet's pending US 2024/0274022 A1 (score alignment), watched.

## 4. The plan brought into line with the rules (names and limits; no decision needed)

Each is the global rule applied: another's mark only as a plain factual mention, never the name of our own instrument, device, preset, feature or mode; no person's name in anything public (technique names kept, his word of 2026-12-05); nothing signed with a vendor; the design rules above.

- **The phase's closeout** gains a first step, **the merge**: `phase/m14-2-stage-families` (cut 2026-11-18) holds none of the 2026-12-04…06 legal changes; in every file a legal decision touched the working line's side wins (above all the reader that follows the notes played: no playhead, no clock); after the merge the legal tests run (the role table, first play scored, no chord from audio, the retired controls, no AAC, the fretting suites, the reader) and the merged tree is searched for brand words.
- **The keys family and its course — instrument names the user sees:** *Wurlitzer* → **Reed Electric Piano**, *Clavinet* → **Clav**, the electric piano → **Tine Electric Piano** (MIDI Master's names on the working line); the keys course's "the rhodes sound" → "the tine electric piano sound", "clavinet" → "clav". Code ids and file names stay (the 808 precedent).
- **The synth keyboard:** it is "in the classic analog class", never named after a maker (his own quote stays as the record).
- **The bowed strings:** the double bass's *Simandl fingering* **keeps its name**: a technique name, kept by his decision of 2026-12-05 (*Keep technique names*).
- **Slicing to pads (and the slices from Bitwig's additions):** slices are cut, never classified as kick, snare or hat; no drum part from a recording (the Sunhouse rule). **Live sampling** the same.
- **Racks' spectral splits and the *learn*:** transients from tones only by the median-filter method already read as outside; never spectral peaks sorted into tonal and transient streams (D10); never an event marked in the device's own input past a threshold with a gain applied from that mark (Dolby's audio-event family, to 2027-03-30 and 2029-08-17); the loudness split a continuous function of level against fixed thresholds; the wet/dry *learn* measures once and sets one static gain.
- **Network tempo sync:** the Link library is GPLv2-or-later (Ableton also offers its own licence): a separable, optional build feature, credited in `THIRD-PARTY-NOTICES.md`, never in a closed commercial licence (as ASIO's GPL option is); named only as a fact ("works with Ableton Link"), no logo.
- **Beat analysis and tempo detection:** D15 written into both.
- **The sampler following a sample's pitch:** a root from a file's name only as an explicit note name or MIDI number, never an instrument word mapped to settings (the Landr rule); harmonics pulled to the scale, never to another recording (D16); the tape and vintage-digital modes have plain names, never a hardware sampler's or drum machine's model.
- **Editing time (Bitwig's and Cubase's additions):** D22 (a drag never shows a segment's two sides as compressed and expanded); ritardando and accelerando for MIDI notes only, never an audio clip's own tempo ramp (D21); and § 2 (no section list).
- **Matched levels:** the compressor's learned make-up is one static gain, measured once.
- **MIDI 2.0:** built only on Windows MIDI Services (MIT) and openly licensed code; no midi.org account and no logo agreement are signed; "MIDI 2.0" said only as a fact.
- **Clip gain a word at a time:** its check tested *"each detected word's boundary"*, against its own limit (the producer draws the segment): rewritten to test a drawn segment.
- **SF2 import:** the interface says "SF2 files", never another's mark for the format.
- **Ardour's additions:** linear timecode from public descriptions of the signal, never from an LGPL library's code, the standards body's name only as a generic phrase; network discovery by mDNS only if its standard's patent disclosures prove royalty-free to all (else the producer types the address), never a vendor's name for it; any bundled MIDI name file written here; another DAW's names for its modes ("spill", "solo in front") renamed in our own words. **Ardour's small ones:** the ripple mode named in our own words, never another DAW's.
- **The ASIO driver (Cakewalk's addition):** the interface names no third-party wrapper driver; it says "a generic wrapper driver" and offers WASAPI.
- **A naming guard for both phases:** never another vendor's feature name as ours (their anticipative-processing name, their loop-format name, their discovery service's name, a format's trade name, a sampler's model number); trademarks only as factual compatibility mentions, never a logo.
- **Bookkeeping:** the patents task ticked (the Patents row closed 2026-12-06, `fc80255a`); the changelog study's table says REAPER is read (done 2026-12-01).

## 5. Waiting for the owner (each item waits; the rest goes on)

Written in the session's handoff › *FOR THE OWNER IN THE MORNING*, with options and a recommendation each: **M1** the classics' credits that name their composers (✅ decided the next morning: kept, § 6); **M2** four built keyboard models that each carry one product's signature look; **M3** the handpan's model; **M4** the picture track's video export (paid-pool codecs); **M5** Pro Tools 12.0's *What's New* PDF (and Cubase's older version-history PDFs), with his OK to download; **M6** the `private/` folder's old versions in the repository's history (✅ decided the next morning: dropped from the history, § 6); **M7** the drum kits rendered with three takes a sound, so the shared round robin walks every groove (§ 1's table).

## 6. The owner's answers, the morning of 2026-12-07

### M1. The classics keep their composers' and lyricists' names

**Theirs.** Not a patent or a mark but other people's names and works: the 62 classics' melodies and words, and the composers and lyricists who wrote them. Copyright: every work is in the US public domain (published 1917 or earlier; the latest words used, 1924; published before 1931); the credited people died between 1595 and 1949 where their deaths are recorded, and the two whose deaths are not recorded (*Molly Malone*'s author, 1883; *Clementine*'s attributed author, 1884) published more than 140 years ago. No mark is used as one: a name appears only in the sentence that says who wrote the work. No publicity or endorsement use: no name is a style, a preset, a voice or a label, and no living person is named. No patent is involved.

**Ours.** Freally Wavelyne, by Freally. Each classic, a melody in the public domain in the owner's own arrangement (`art/classics/*.abc` through `scripts/build-classics.mjs`), carries a `credit` line (`crates/wavelyne-score/src/classics/<id>.json`), shown with the lesson (`crates/wavelyne-app/src/score/lessons/classics.rs`): who wrote it and when, for example *"Ludwig van Beethoven (composed 1810, first published 1867)"*. Two titles carry a composer's name, as the works have always been known (*Brahms' Lullaby*, *Pachelbel's Canon (simplified)*). The provenance with sources stays in `crates/wavelyne-score/src/classics/SOURCES.md` (never shipped). **How it differs from what the no-names rule keeps out:** these are factual credits of the people who wrote public-domain works, the same kind of statement as a licence notice's copyright holder, never a person's name used to sell, to describe a style, or to name a preset. **His decision, 2026-12-07:** *"as long as the names for M1 are actually okay to use, not just producer names, but if names are not against patent/copyright/trademarks/not 100% legal to use, i can still use them within my app/project, and that should be a global rule no matter what, that include's song titles as well like "Mary Had a Little Lamb", etc., if it is 100% free, costs me or my end users nothing, breaks no current/past laws/patents/copyrights/trademarks/no issues whatsoever, then go ahead and keep it"*; then *"that should be a global and fleet-wide rule"* and *"and for any future app development by myself"*. The rule, *Names that are free and legal to use stay*, is in the global rules; the register (`docs/legal-review.md` › *Data*) carries each name's basis, and every legal review checks the kept names again.

### M6. `private/` comes out of the history

**What it is.** Not anyone else's right: the owner's own private notes, the sessions' scratch and studies, kept in `private/` until 2026-12-05 and in old versions of 25 commits. **His decision, 2026-12-07:** *"Drop from history (Recommended)"*, to the question whether those old versions should come out of the history before the repository goes public. **What is done:** history rewrite #13 takes `private/` out of every branch and tag, nothing else changed, the whole old history kept first as a bundle on his PC; every file stays whole in `freally-private-docs`. The register's *The history* says what was done and when.

### The phone memo, and other companies' app and feature names

**The phone memo (one of his picks of the day).** The design he chose, 2026-12-07: Wavelyne's own phone link over the user's own Wi-Fi (the pairing that already sends a mix to the phone) serves a local page; the phone opens it in its own browser, the person records with the phone's own recorder and uploads the file there, and a saved file dragged into Wavelyne always works too. No app to install, no account, no cloud, nothing signed. It is called a *phone memo* or a *voice note*, never another company's app name. **His condition, in his words:** *"when that goes in the roadmap as a task, that before you code it that it is a clear workaround just for that phone memo option"*. So the task's first step, before any code, is the check: the technique searched and read for patents in force, the names checked, the result written here and in the register; only then is it built, and it can be checked again at any time.

**Other companies' app and feature names never name anything of ours.** His words: *"i know not to keep another companys app name, and we need to ensure we check for that as well throughout my journey"*. The product-name gate (`scripts/check-product-names.mjs`, run by `ci:local` and by GitHub's Linux job on every push) gained a fourth check the same day: a list of other companies' app and feature names (a phone recorder app's, a mobile companion's, several DAWs' editing, timing, pitch and pattern features') may not appear in the app's own words (every catalogue under `src/i18n/`) or the device registry's names; a plain fact that must stand there is listed with its reason. The rule proves itself on every run (two ordinary lines pass, two with such a name fail), watched failing with a blind matcher first. The same day the owner's research found a planned task named like a feature of another DAW released this year, and he gave it a name of his own.
