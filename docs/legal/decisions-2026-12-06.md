# The owner's decisions, 2026-12-06 morning

The owner came back to the questions the night left for him (`docs/legal/decisions-2026-12-05.md`, § 12 and *Still to read*) and chose, in the session's chat. Each record says **theirs first** (what it is, its number, its owner, its dates and status, the claim that came near), **then ours** (what Freally Wavelyne's code does instead, how it differs, and his words). Not legal advice: the session's reading, kept so anyone can see what was found, what he chose and why.

## 1. MIDI Master's Generate: fixed rules, and moods named by music

**Theirs.**

- **Patent:** US 11,640,815 B2, Mixed In Key LLC; in force to about 2039-10-09 (read 2026-12-05). The claim that came near: a pitch assigned from a probability distribution of candidate pitches set by a pitch constraint.
- **Patent:** US 10,163,429 B2, *Automated music composition and generation system driven by emotion-type and style-type musical experience descriptors*, Shutterstock, Inc. (Amper Music); priority 2015-09-29, in force to about 2035-09-29 (read 2026-12-06, claims 1 and 18). The claim that came near: a user interface where the user picks emotion-type and style-type descriptors and time parameters, and an engine with rhythmic-landscape and pitch-landscape subsystems composing music that carries those emotional and stylistic characteristics.

**Ours.**

- *Freally MIDI Master*, inside *Freally Wavelyne*, by Freally. **Generate places every pitch by fixed rules**: the contour planned (the style's heaviest shape), a passing step of one scale degree, a strong beat on its nearest chord tone; the bass on its roots by rule; the chords' family the heaviest, and each chord's seventh or ninth by a fixed proportional schedule of the style's own shares across the progression (chord *n* is extended when the running share crosses a whole number, as a line is drawn pixel by pixel: nothing drawn, so lo-fi stays richer than boom bap); a counter note that would land on the melody's pitch at the same moment steps to the nearest free note of the key; the drum slides through their written intervals in order; the Arpeggiator's old *Random* order a fixed *Scatter*. Nothing is drawn from a distribution of candidate pitches. Rhythm, velocity and timing still vary. The code: `crates/midi-master/engine/src/generators/{melody,counter,bass,chords,drums}.rs`, `crates/wavelyne-dsp/src/devices/note.rs` (branch `legal/fixed-rule-pitches`, `516055fc`, merged with this decision).
- **The moods are named by what they are musically** (a feel, a scale, a density, an era or a place), never by an emotion, and nothing says the music carries an emotion: so no emotion-type descriptor is ever chosen, the element of Amper's claims MIDI Master lacks.
- **How it differs:** no probability distribution of candidate pitches (Mixed In Key); no emotion-type descriptor (Amper).
- **The cost, measured and told to him before he chose:** 18 tests that pinned MIDI Master's variety (a different melody, bass, harmony and counter for practically every seed) no longer hold; for one style, Generate writes nearly the same notes each time.
- **His decision:** *"Fixed rules, musical moods (Recommended)"* (2026-12-06).
- **Built (2026-12-06 evening):** the fixed rules merged into `merge/m12-eq-dynamics` (`402b3975`), every suite green; the tests that pinned seed-to-seed variety re-pinned to the fixed rules' measured floors, each with this decision as its reason. **The moods renamed** (step 2): 29 emotion-word mood names, 44 uses in 37 style files, renamed by what they are musically — *aggressive* → *hard-hitting*; *dark* → *minor-key*; *dark church* → *minor-key organ*; *dark neuro* → *neuro minor*; *early-2010s dark r&b* → *early-2010s minor-key r&b*; *early-2020s dark pop-rap* → *early-2020s minor-key pop-rap*; *dreamy* → *washed*; *euphoric* → *major-key lift*; *goofy* → *staccato novelty*; *horror* → *chromatic minor*; *sinister* → *low chromatic*; *menace* → *low minor*; *half-time menace* → *half-time low minor*; *moody* → *minor pads*; *romantic* → *slow-ballad*; *romantico* → *bachata-ballad*; *sexy* → *slow-groove*; *slimy* → *sliding-808*; *soulful* → *soul-chord*; *spacey* → *wide-reverb*; *sunny* → *bright major*; *sweet pop* → *major pop*; *swaggy* → *laid-back bounce*; *kawaii* → *high-register*; *cosmic* → *wide-synth*; *gray* → *muted*; *shadowy synth* → *low synth*; *inferno* → *fast heavy*; *lucid* → *clean*. The engine's test fixtures follow (*dark* → *minor-key*). **Kept, and why:** a scale's *dark*/*bright* (`ScaleCharacter`) is music theory's brightness of the modes (a flat or a major tonic third), its comments now say so; genre names that carry a word (*sexy drill*, *horrorcore*) are the style's own name, a style-type word, not an emotion chosen for the music; timbre words on presets and vocal chains (*dark*, *warm*, *airy*) describe a sound, not a composition, and nothing composes from them.

## 2. The Sheets reader: it follows the notes played, underlined

**Theirs.**

- **Patent:** US 7,790,975 B2, *Synchronizing a musical score with a source of time-based information*, Avid Technology Europe Ltd. (Sibelius); priority 2006-06-30, in force to 2028-12-12 (read 2026-12-06; independent claims 1, 13, 17, 26). The claim that came near: a mapping derived between rhythmic positions in the score and a reference time base by the specified tempos, and the score's playback synchronised with time-based media through it.

**Ours.**

- *Freally Wavelyne*'s **Sheets reader follows the notes the engine actually plays**: the engine reports the note ids it has just started and stopped (its own note events, as a MIDI monitor shows them), the reader **underlines** exactly those notes, and **turns the page when the page's last note has been played**. The reader holds no tempo and no clock, and maps nothing to time; it can only follow what really sounds. The section navigator still moves the playhead.
- **How it differs:** the sheet derives no mapping between rhythmic positions and a time base and synchronises nothing; it reacts to note events. The engine's own playback of notes with audio by the tempo map is what every DAW has done since about 1990, recorded as read outside.
- **Searched first** (Google Patents, in his Chrome, 2026-12-06): nothing in force found claiming a sheet that follows played note events. Texas Instruments' US 7,579,541 B2 (*automatic page sequencing*, by **analysing the audio of a live performance**) ends 2026-12-28 and is not what the reader does. Qualcomm's US 8,445,766 B2 (sheet-music display): expired, fees. A search can say only that nothing was found.
- **His words:** *"is there another way to follow the notes, not lit but underlined or any other way to tell where you are, and to turn the pages … i would also love to have a workaround that is not patented at all"*; then *"Follow the played notes (Recommended)"* and *"Underline the note (Recommended)"* (2026-12-06).
- **Built (2026-12-06 evening):** every note of the song goes to the audio thread under a tag — `note_tag` of its clip (one placement) and its note, FNV-1a, 53 bits (`crates/wavelyne-audio/src/notes.rs`) — and each track's note ring keeps the tag of the note down at each pitch and the last it started; a release or a silence lets them go. `NoteBank::heard` serves that on `meter://localhost/notes` (the meters' door). The sheet (`sheets_get`) and the stage (`stage_get`) give each note the same tag. **The Sheets reader, the stage's music stand and the stage's own reader** follow it alike (`src/sheets/played.ts`, `src/lib/notesBridge.ts`, `SheetReader.tsx`, `src/stage/Stage.ts`): they ask the engine only while the song plays, **underline** the notes it says it plays (a bar under the head, never a light), and stand at the score position of the last note started — the next page once that note is its page's last. **No playhead line** on any of them; none holds a tempo or a clock. The stage's hands still play from the transport's clock: they animate a performance and display no score. Tests: the worker's tags are the sheet's (one note placed twice is two notes); the ring holds and lets go; both sides read the same bytes; the reader's and the stand's tests rewritten to the rule and watched red on the old code.

## 3. Wavelyne Randomizer: its pitch axis retired

**Theirs.** US 11,640,815 B2 (Mixed In Key), as in § 1.

**Ours.**

- *Wavelyne Randomizer*, a note device of *Freally Wavelyne*. **Its pitch axis is retired**: no random semitone offset is drawn for any note. Its places are kept (`ParamSpec::retired`: no panel draws them, the device reads nothing from them, an old project's value is read past), as with the room-size controls of 2026-12-05. Its timing and velocity randomness stay.
- **How it differs:** no pitch is drawn from any distribution.
- **His decision:** *"Retire its pitch axis (Recommended)"* (2026-12-06).

## 4. The three files overwritten at 05:44

Not a patent. `TrackHeader.tsx` and `pdf.test.ts` had been overwritten by their own `*.recovered-stale-2026-11-26` copies, and `masters.rs` by an older version matching no commit, by something other than the night's session. **His decision:** *"Put committed versions back (Recommended)"*. Each overwritten copy was kept beside its file as `<name>.recovered-0544` first; nothing was lost.

## 5. Read, and not reached: the chord-progression link with a harmony indicator (the register's last open item)

**Theirs.**

- **Patent:** US 12,300,203 B2, *Apparatus, method, and computer-readable medium for generating musical pieces*, Mixed In Key LLC; family priority 2018-11-26 (US 15/929,065), this application filed 2023-05-18; **active**, anticipated expiration 2038-11-26 (read 2026-12-06 in the owner's Chrome, Google Patents). Every independent claim (1, 2, 4, 9, 11, 13) needs all of: on a chord selection change, a chord-progression sequence modified; a communication link to a second sequence so changes in the first are effectuated in the second automatically; **and** a displayed visual indicator of the harmonic relationship, or level of harmony, between an element of each (claims 1 and 2: overlaid on one of them).

**Ours.**

- *Freally Wavelyne*, with *Freally MIDI Master* inside it, by Freally. Wavelyne draws **no chord track and no chord-tone, tension or harmony indicator** between a part and a progression (the interface searched 2026-12-06; the design rule of 2026-12-05, `docs/legal/decisions-2026-12-05.md` › the chord track: never parts linked so a chord change rewrites them, never such a display). MIDI Master's parts follow a progression only when they are generated, by its fixed rules, never through a live link that carries a later chord change into them.
- **How it is different:** the displayed harmonic-relationship indicator, required by every independent claim, is not there, and no live link is either. Not legal advice; the session's reading of the claims.
- With this the register's *Patents, every feature* row is closed (2026-12-06), every item it held settled as that row lists.

