# Bug fixes: Freally Wavelyne

Every bug fixed in Freally Wavelyne, newest first: what broke, why, and how it was fixed, in the
words of the commit that fixed it, with its hash and date. Part of the changelog.

Gathered from the history by Freally Bugs' `fixes/harvest.py` (the owner, 2026-12-03:
*"i need all my repos/apps bug fixes to be somewhere and how i fixed them, like the
cause and everything as a part of my changelogs"*). It is run again after each fix;
a fix's commit says what broke, why, and how it was fixed.

With the fixes of Freally MIDI Master, Freally Takelight, Freally Handscore, Freally Unloop and Freally Flipcopy, part of Freally Wavelyne: each is marked with its
name, from its own history.

369 fixes, the newest on 2026-12-07.

## 2026-12

### Fix: GitHub's first public run red on stale skill credits and five Rust advisories

`cb786083`, 2026-12-07

was red on two gates that were green on the owner's PC.

1. Licences + credits drift. scripts/lib/repository-only.mjs still credited
   the three third-party Claude skills and .claude/commands/reticle.md,
   untracked on 2026-12-06 at the owner's word. Cause: vanished() asked the
   disk, not git, and the untracked files are still on his disk, so the gate
   passed locally while GitHub's fresh checkout has none of them. Fix:
   vanished() now asks git ls-files (what goes public is what is tracked);
   the four credits are gone; Reticle's entry keeps RETICLE.md only. Its
   Apache-2.0 text, which used to sit in the untracked skill folder, is now
   reproduced under the credit from LICENSES/Apache-2.0.txt (the official
   file, SHA-256 cfc7749b...bc523d30). Test: a file left on disk but never
   tracked is reported as vanished (watched failing first: [] returned).

(the rest: `git show cb786083`)

### M14.7's lessons read against the code: a take past 4 GiB keeps a saturated WAV header — found (KB-490, under TASK-033), the RF64 fix written for a session

`bdba90bd`, 2026-12-07

TASK-1220's method: a bug other DAWs fixed, checked in Wavelyne's code.
wavelyne-audio's TakeWriter streams 32-bit float WAV while recording and, at
finish, writes the data size through u32::try_from(..).unwrap_or(u32::MAX):
past 4 GiB (about 3 h 6 min of stereo at 48 kHz) the header saturates while
the file keeps growing, so a reader trusting it sees only the first 4 GiB.
Export already refuses past 4 GiB. The fix (RF64, EBU Tech 3306: a reserved
JUNK chunk promoted to ds64; every reader of takes and repair taught it; a
sparse-file test, red first) touches every WAV reader, so it is written in
the register's block for a session rather than built unattended.

### M14.7 (TASK-1212 done): Logic 10.0.1–13.0's and Pro Tools 12.5–2026.11's fixes filed under Wavelyne's features — the register counts 11 DAWs, 314 bugs under 78 tasks

`8094044f`, 2026-12-07

Two background agents read Apple's and Avid's own release notes (in our own
words, no vendor text kept): Logic adds its versions to 141 entries and 50
new ones (KB-400-449), Pro Tools to 97 and 49 new (KB-450-498; six versions no
longer served). The modules and evidence are in private/ (mirrored in
freally-private-docs, b4ec324); render_known_bugs.py rewrote the roadmap's
Known bugs blocks. The study table and TASK-1212 ticked.

### After the M14.2 merge, the red gates fixed: two tests to the merged design, two to today's intro, the records off the site's fingerprints, a line formatted

`327b7482`, 2026-12-07

ci:local on the merge (ci-local-full-20261207-0344.log): 29 of 41 green; the
red, each fixed:
- cargo test: the_stage_follows_one_track pinned the stage before Phase M14.2
  (a cello and the expansions' synthesized Starlight Piano stood the grand;
  harpsichord was refused). Since TASK-950/951 a cello stands its own model,
  a synth keys sound the synth keyboard, and the harpsichord is a stage
  instrument: three tests pin those now; the refusal is tested on an
  instrument the stage really lacks. 29/29.
- vitest: splash.order.test.ts (from the M14.2 branch) pinned the old intro's
  Skip setting and finish function; the intro is first-run only since
  2026-12-04 — the same checks on today's code (the hand-over after the fade,
  the decision from the app's own record before any intro window). 6/6.
- No private document is public: the dated legal records are on the site,
  which carries no task id or private file name; the 2026-12-05 record's later
  additions and tonight's now name features in words, as 2026-12-06's does.
- Product names: a coverage entry named a patent owner's company; it says "a
  headphone-curve patent" (the record keeps the detail).
- cargo fmt: one line of the …

(the rest: `git show 327b7482`)

### Step 2: MIDI Master's moods named by what they are musically, never an emotion (Amper US 10,163,429 B2; the owner's "Fixed rules, musical moods", 2026-12-06)

`6805c00d`, 2026-12-06

29 emotion-word mood names, 44 uses in 37 style files, renamed (euphoric -> major-key lift,
dark -> minor-key, sinister -> low chromatic, ...; the whole map in
docs/legal/decisions-2026-12-06.md § 1). The engine's fixtures follow (dark -> minor-key);
ScaleCharacter's comments say what it is, modal brightness (a flat or a major tonic third), and
the bindings follow. Kept, with the reason recorded: genre names (sexy drill, horrorcore) and
timbre words on presets and vocal chains. The decisions record also says the chord extension is
now a fixed proportional schedule (step 1). Engine 1,130/1,130, clippy clean, bindings match.

### Step 1: the look roster written again (the Arpeggiator's Scatter), clippy's reference fixed

`ec309d9f`, 2026-12-06

### Step 1: MIDI Master's engine green on the fixed rules — 1,130 tests; the extension schedule centred; the snapshots re-blessed (the fixed-rule pitches, the owner's choice of 2026-12-06)

`df9ef566`, 2026-12-06

The variety tests carry the fixed rules' measured floors (melodies 59, counters 320, basslines 8,
harmonies 5 per 1,000 seeds that day); melodic_variety's floor is that every part writes something,
and its identical-artists check is a report (two styles that differed only in retired pitch
weights now write the same part); a reroll may give the same progression (compose::host_meter);
the copy guard is proven on the melody (this style's bass is its plain roots); same seed, same
harmony; the counter steps off the melody's pitch; a chord's extension by a centred fixed
schedule of the model's shares (lo-fi, neo-soul, trap soul, future bass, sexy drill keep theirs).

### WIP step 1: the fixed rules' tests re-pinned (a–f partly) — leap deferred, sus4 by rule, extensions by a fixed proportional schedule, the counter steps off the melody, variety floors from the measured fixed rules, same seed same harmony — not yet built

`b7746d01`, 2026-12-06

### WIP: the fixed-rule merge's leftovers cleaned (unused seeds, constants, a colour and a helper); its 18 variety tests still to re-pin — not built (C: under the 200 GB rule)

`15933505`, 2026-12-06

### Records: the owner's choices of 2026-12-06 morning — MIDI Master by fixed rules with musical moods, the Sheets reader follows the notes played (underlined), the Randomizer's pitch axis retired, the overwritten files put back

`89df8b26`, 2026-12-06

docs/legal/decisions-2026-12-06.md: theirs first (Mixed In Key US 11,640,815 B2; Shutterstock/Amper
US 10,163,429 B2; Avid US 7,790,975 B2), then ours, his words and dates. The register's row, the
roadmap's TASK-LEGAL4 (a) decided and TASK-LEGAL6, and the handoff. The work itself follows in its
own commits.

### Patents: a chord is fretted by fixed rules with no difficulty measure — the chart's shape, else where the hand is, else the lowest position (Apple US 8,759,658 B2, task 16); MIDI Master's fixed-rule pitches held for the owner with the measured gap

`88b0c53d`, 2026-12-06

The owner's choice of 2026-12-05 night, "Fixed rules until 2029": crates/wavelyne-score/src/
frets/search.rs prices no chord (a lesson's written chord, the table's shape — the first in
table order — and every other placement, lowest position first) and takes ONE way per path for a
chord: the one at the position the hand holds, else the first. Single notes keep the search.
Every fretting suite chose the same placements as before, so no fixture changed.

MIDI Master's pitches by fixed rules (TASK-LEGAL4 (a)) are on branch legal/fixed-rule-pitches
(516055fc), not merged: 18 tests that pin its variety fail with every pitch fixed. His options
are in docs/legal/decisions-2026-12-05.md § 12.

### WIP, held for the owner: MIDI Master's pitches by fixed rules (Mixed In Key US 11,640,815 B2, TASK-LEGAL4 (a)) — not merged

`554d40d0`, 2026-12-06

Written to the owner's choice of 2026-12-05 night ("Fixed-rule pitches"): melody, counter,
bass, chords and the drum slides place every pitch by rule; the Arpeggiator's Random mode is a
fixed Scatter order. NOT merged: with pitches fixed, 18 tests that pin MIDI Master's variety
fail (a different melody, bassline, harmony and counter for practically every seed; the variety
floor; a second Chords press drawing another progression; the copy guard redrawing a part), and
clippy wants the now-unused seeds and constants cleaned. The owner's rule "as good as theirs,
or close, and measured" gives him the gap before he chooses; HANDOFF.md says what was measured.

### Fix: the no-plain-grid probe asked for the Spring's retired Tension on its face (a red on the release app) — it now asks for every control in use, and that no retired one is shown

`48e1297f`, 2026-12-05

missing). The morning's room-size work retired the Spring's Tension
(ParamSpec::retired: on no face), and the probe still asked for every
control the engine lists. It now skips retired controls and checks that
none of them is drawn. Re-run: 85 of 85; the four device probes 224 of 224.

### Fix: the four red gates of 2026-12-05's full ci:local (TypeScript, Prettier, cargo test, the docs site), each left by earlier work

`7a014432`, 2026-12-05

- TypeScript: the morning's retired-control filters read `spec.retired`
  on fixture entries whose inferred type does not always carry it
  (vitest does not type-check, so only tsc saw it). Narrowed with
  `'retired' in spec` in look.test.tsx and m13b.test.tsx.
- Prettier: e2e/smoke.spec.ts kept a line the night's title-bar fix left
  too long; written as Prettier writes it.
- cargo test, two left by the night:
  - wavelyne-score's lesson starts looked for `engine`'s git tag in the
    root manifest, but the fold made it the workspace's own copy
    (`path = "crates/midi-master/engine"`). Now it holds the manifest
    to that copy and reads the tag it was taken at, shared-v35, as
    smf_import's LIBRARY_TAG already does.
  - the macOS splash test still timed the old 1.95 s logo. The scanner
    intro's GIF is one 2 s sweep (25 frames of 80 ms, measured), and
    PLAY_MS is two of them, as the owner asked.
- The docs site: the commit-id map was a .txt under docs/, which the
  site would serve. It is Markdown now, which publish.py never serves.

The --only re-run of the four: TypeScript, Prettier and cargo test
green; the docs site green by its own check after the move.

### Fix the red tests and gate the night's DPW, re-measure and fold left behind (Siren's release golden, the bowed brightness line, the library tag test, the bindings scan, the 909 open hat's one-shot)

`c592f5a8`, 2026-12-05

- a_default_release_renders_bit_for_bit_as_before: Siren's golden. Cause: its oscillators
  by DPW, no longer PolyBLEP (a live patent). Fix: the new hash, with the reason.
- velocity_brightens_not_just_loudens: a hard violin note's centroid 1.197x a soft one's.
  Cause: DPW rolls the very top off where the aliasing used to add to it. Fix: the line
  at 1.15 with the reason; the sound not retuned without the owner's ear.
- the_library_tag_is_the_workspace_s: the workspace builds freally-library from its own
  copy since the genre fold. Fix: the test holds that path and the tag it was taken at.
- check:bindings: MIDI Master's engine exports its types into one named file
  (src/midi-master/ipc-types.ts), and the scan counted each as its own <Name>.ts,
  colliding with Wavelyne's Pattern, Note, Scale, Fade and SectionKind. Fix: a type
  exported into a named .ts file claims no file of its own name. Green: 573 types.
- the preset gate: House Machine Open Hat no longer fell 40 dB in its second. Cause: the
  909 open hat's tail measured again (VCSL, E-GMD) is longer, held at full sustain. Fix:
  it decays to nothing over 700 ms.

### Wavelyne Tune: the note's boundaries are always the fixed midpoints; a crossing is taken once it has lasted 80 ms (D14, the patents check; replaces the 20-cent hold)

`ec586f2b`, 2026-12-05

Why: a granted European claim (EP 2,747,074 B1, active to 2033) covers moving
a note's upper or lower capture boundary in response to earlier input notes.
Takelight's tuner, now `crates/wavelyne-tune`, held its current note while the
voice stayed within 20 cents of the midpoint, which is that. The owner's rule
for patents is replace and record (2026-12-04); Tune's device is not built
yet, so it is replaced before it ships.

The fix: the target is the key's note nearest the voice by the fixed
midpoints. A voice that crosses one is taken to the new note once it has
stayed past it for 80 ms (a 5-6 Hz vibrato's swing past a midpoint lasts
under 60 ms), and at once when it is a semitone or more from the note it was
on. Time decides how long a crossing must last; no boundary moves.

Tried first and refused by Tune's own corpus test: smoothing the pitch read
(80 ms, then 120 ms) before choosing the nearest note. A semitone step sung a
little off (0.65 semitones from the last reading) took ~180 ms to cross, so
`steady_notes_land_within_five_cents` read a note a semitone low.

(the rest: `git show ec586f2b`)

### Fix: four red gates of the night's full ci:local (ESLint, cargo fmt, Prettier, product names), and the pack-name guard kept off the public tree

`2f0afc33`, 2026-12-05

- ESLint (no-useless-escape): scripts/shared-crates.test.mjs built its regex
  from a template string with `\{`, an escape that does nothing there; it is
  `\{` now, so the regex gets the literal brace it always matched.
  Since c3856679 (MIDI Master's crates in).
- cargo fmt: two of tonight's own edits (redream.rs's function check,
  the drum synth's DPW) were not formatted; formatted.
- Prettier: the folded dataset (2,428 JSON files) and MIDI Master's golden
  snapshots are now ignored the way MIDI Master's own repository ignores them
  (hand-formatted models; snapshots compared byte for byte, its words);
  reference-audio.mjs formatted.
- Product names: five comment headers wrote the name in capitals with the
  rest of the line in mixed case, which the gate reads as a misspelling
  (now "Freally MIDI Master"); the Linux data folder's lowercase name is now
  built from the one spelling (`"Freally".to_lowercase()`, same folder); the
  hash test's input is "Freally" with its value recomputed (FNV-1a 64,
  checked against the old pair first); the smoke test's title regex allows
  the space before the version (`Wavelyne(?:\s*)v`). Since c3856679 and
  TASK-1341.
- .gitignore: the …

(the rest: `git show 2f0afc33`)

### Fix: the style gates refused the synced intro kit's own classes and properties (a red test left by 61b25ec8)

`c406ae4f`, 2026-12-05

landed: src/intro-kit/scan/scan.css declares freally-scan, freally-scan__frame
and freally-scan__logo (the fleet's namespace, not wavelyne-) and reads
--freally-scan-sweep and --freally-scan-accent, which its mountScan sets on
the element. Cause: the intro kit's sync brought a stylesheet the two gates had
never seen; the old kit was JS only. The intro commit was verified against
src/splash, src/state, src/components/settings and src/i18n, not src/styles.
Fix: the intro kit's folder is exempt the way the cursor, plot and EULA kits
are (check-intro-kit.mjs holds it to exactly the kit's files). src/styles: 357
of 357.

### Settings > Speed's hint says what Quick speeds now, not a title that no longer turns, in all 18 languages

`60e607a3`, 2026-12-04

time." Cause: the hint was written for the titlebar's turning wordmark (TASK-F01); since
TASK-679O (2026-11-22) the title stands still, and the owner's word of 2026-12-04 took the last
of its turn out (29a5defc). What Quick halves now is the stage's camera between views
(stage/camera/transition.ts, VIEW_MS) and a score's page turn (sheets/pace.ts).

Fix: "How fast the stage's camera moves between views and a score's pages turn. Quick takes
half the time.", translated into the 17 other catalogues; the component's comment with it.
appearance.speed.test.tsx pins the English (watched red first).

Verified: the new test and src/i18n (305 of 305), Prettier, ESLint.

### The updater asks this repository's own releases, MikesRuthless12/freally-wavelyne (owner, 2026-12-04)

`aae6acd2`, 2026-12-04

The owner, 2026-12-04: the updaters, like freallyproducts.com's download links, point to GitHub,
his AGPL-3.0 side's own releases. The app asked FreallyProducts/freally-wavelyne, a GitHub
organisation made 2026-09-02 that his account does not show as his, where nothing was ever
published (the legal register's flag on shell.updater).

Cause: build-updater-manifest.mjs wrote each installer's address under REPO =
FreallyProducts/freally-wavelyne, while release-upload.mjs uploads with `gh release` to this
checkout's own repository; nothing held the two together. Fix: both name
MikesRuthless12/freally-wavelyne, and a new test reads the script's REPO and tauri.conf.json's
endpoint and holds them to one repository.

(the rest: `git show aae6acd2`)

### Two source tests read their file without expect (clippy red: expect_used)

`2624e7da`, 2026-12-04

expect() on an Option value (and the grain-layer test the same way).

Cause: the B-9 and B-16 tests (15f39815, 93291d07) used .expect(), which the workspace's clippy
lints deny in tests; every_web_view_is_quiet reads its files with unwrap_or_else and a panic! that
names the file.

Fix: the same shape. clippy -D warnings green by itself (41 s).

### Five heavy checks get 30 s of their own: the two axe sweeps and the Grade sentences per language (recovery; they timed out beside a CI run)

`49fdfc2a`, 2026-12-04

axe sweeps in both themes timed out at 5 s (and a timed-out axe left 'Axe is already running' for
the next), and the Grade panel's sentences in pl.

Cause: each sweeps a whole face, or every key of a language from its file, which on a machine busy
with a CI run beside it takes longer than vitest's default. b5eecd4a (2026-11-23) gave the M13
faces' second axe check its own limit; the change was lost in the 2026-11-26 recovery.

Fix: 30 s each, the reason beside it; nothing they check changes. 167 of 167 pass.

### Shared crates at shared-v35, the tag whose MIDI Master plugin names its own library; the starts re-baked, the register and the credits with it (the last full run's cargo test and licences gates red)

`a14740b2`, 2026-12-04

another library than this build's": shared-v31 against shared-v34; FMM Chords played its
instrument's signature sound, not its preset), and the licences gate found the credits and the
third-party notices out of date.

Cause: at shared-v34 MIDI Master's plugin still writes `shared-v33` in a part carrier (its
SHARED_TAG lags one tag, as at v28), so a song it drags names a library this build calls another's
and every part falls back to its signature sound; and the dependency moves of the evening
(npm's cross-spawn and ws, the shared tag) were never written into the credits.

Fix: every shared crate, the baker's pins and TAG, and smf_import's LIBRARY_TAG at shared-v35
(618447ce), whose plugin names shared-v35; the drag test's copy read again there (dated note); the
starts baked again (271 files, --check reproducible); `npm run check:licences`; the legal
register's five mentions. v34 to v35 is 40 lines in freally-window-picture only, and what the
shared crates compile in is the same three files. Proof: the drag tests 2 of 2, lesson_starts 5 of
5, the import's tag test, shared-crates and release-linux tests pass, licences clean.

### Journal: the test-only sync count's comment is a plain comment (clippy red: unused doc comment on a macro call)

`0bf239a5`, 2026-12-04

Cause: dba61ccf (B-13) put a /// doc comment on the #[cfg(test)] thread_local! that counts syncs,
and a doc comment on a macro call documents nothing (rustc's unused_doc_comments).

Fix: a plain // comment. clippy on the crate clean.

### Renditions: a second asker waits for the rendition being made and takes it, never deleting it (Gemini's review, B-24)

`aa237c34`, 2026-12-04

export), the second could delete the file the first had just published, while playback might
already have it open, and make it again.

Cause: ensure() waited out only a sweep deleting the name. A second asker found no current file
(current() false while the first was still writing), then took any file there out of the way
(remove_file) and made its own: the first's, landing a moment later, went. (The .part names carry a
nanosecond stamp, so the collision Gemini also named does not happen.)

Fix: ensure() waits while the target is being made too (State::making), on the condvar the sweep
already uses; the maker wakes it at either end (found current, or made). The waiter then takes the
ready rendition. Test: a_second_asker_waits_for_the_rendition_being_made_and_takes_it (watched
failing first: the second asker made it while the first was making it); the renditions' 19 tests
pass.

### Audio editor: a waveform window and a clip's transients are read with the session's lock given back (Gemini's review, B-9)

`15f39815`, 2026-12-04

as long as the disk took: the playback worker (every 20 ms while the transport rolls) and every
other command waited behind a file being decoded.

Cause: audio_editor_window and audio_editor_transients called editor::wave_window and
editor::transients inside with_session, and both open and read the recording there.

Fix: each is split in two, the project's half under the lock (wave_window_plan, transient_scan:
the path, where the clip starts in it, how much plays) and the file's half after it
(wave_window_read, transients_in); the old names stay, the two halves in one, for callers that
hold no lock. The chop already worked this way (R9-1). Test: a_waveform_window_and_a_clips_
transients_are_read_after_the_lock_is_given_back, which reads the two commands' source (watched
failing first); the editor's tests pass.

### Grain layers: a layer found again is heard at once (Gemini's review, B-16)

`93291d07`, 2026-12-04

layer was found and playback stayed silent until some other edit rebuilt the engine's plan.

Cause: grain_layers_find committed the new path with apply_relink and returned, without
seam_state, which every other grain-layer command that changes the session ends in (put_on) or
reaches through commit_planned.

Fix: seam_state after the relink. Test: every_grain_layer_command_that_changes_the_session_
refreshes_the_engine, which reads the command's source as every_web_view_is_quiet does (watched
failing first: no seam_state after apply_relink).

### Masters: a mix whose loudness is not a number is nothing to master, never NaN gains (Gemini's review, B-23)

`4891950a`, 2026-12-04

measure) went on to be mastered, and every master took a gain that is not a number from it.

Cause: the silence guard was `mix.integrated <= FLOOR_DB`, and a comparison with NaN is false, so
NaN was taken as not silent.

Fix: audible() asks for a finite loudness above the floor; the guard refuses anything else as
Silent. Test: a_loudness_that_is_not_a_number_is_nothing_to_master (watched failing first: NaN
audible); the masters' tests pass.

### Retro take test: the bext description compared at the name's own length, not the old name's (red since the rename)

`1b60c9dc`, 2026-12-04

chunk's first 22 bytes were "Wavelyne Retro Record\0" against "Wavelyne Retro Record".

Cause: the test sliced 22 bytes, the length of "Oscillate Retro Record"; the rename made the name
one letter shorter, so the slice took the padding byte after it. The writer is right.

Fix: the slice is retro::NAME's own length, and the byte after it is pinned to 0. 3 of 3 pass.

### Lesson starts re-baked at shared-v34, and the import's library tag with them (three tests red after the shared crates moved)

`ddc1f87d`, 2026-12-04

shared crate moved to shared-v34 (0e21f83a): "the starts were baked at another tag than the
workspace's: re-bake them".

Cause: the lessons' making-step starts carry the tag the engine baked them at (a preset id at two
tags may be two sounds), and the baker's pins, its TAG and the import's LIBRARY_TAG each name it.

Fix: the three moved to shared-v34, and the starts baked again with the documented command
(cargo run --release --manifest-path tools/bake-starts/Cargo.toml --target-dir
target/bake-starts): 271 files. `-- --check` says every file and index.json is byte for byte the
bake's. lesson_starts 5 of 5; the import's tag test passes.

### Stutter library written whole by its own generator: the recovered copy was damaged throughout (the preset gate red, 180 findings); the two tag words come back with it

`f911b68d`, 2026-12-04

duplicated presets (DuplicateName, NearCopy) and a preset whose data the device refused; the
clean-room test failed before it on a state that is not base64.

Cause: stutter.toml came back in the 2026-11-30 recovery "from the snapshot alone, unconfirmed",
and a reused block put other text, and other presets' text, inside it. 9c1d90c6 replaced the one
preset that would not parse and kept the rest as recovered, reading the rest as later work the
scripts had lost; the gate shows that rest is the damage. And cd98a4d8, which took "colourful" and
"tonal" out of the tag catalogues because the recovered library no longer wrote them, read the same
damage as a revision: 3bf74a97 reverts it.

Fix: the library as its generator writes it (scripts/presets/m13b-libraries.mjs --only=stutter,
the table and its stored levels, at GitHub's version): 400 presets, no duplicate, every state a
real block. Proof: the_preset_gate passes (507 s), the_clean_room 3 of 3, the tags test 21 of 21.

### Stutter library: the one preset the recovery cut short, made again by its own generator (the clean-room test red: "its state is not base64")

`9c1d90c6`, 2026-12-04

refused the stutter library, preset "Tuned High Octaves Sparkle": "its state is not base64".

Cause: stutter.toml came back in the 2026-11-30 recovery "from the snapshot alone, unconfirmed"
(RECOVERED-INTEGRATION.md: a reused block can hold another file's text). That preset's state is
1,709 characters where every other is 3,088 or 4,156: cut short. The recovery drive's copy is
cut the same way, and GitHub's older library does not have the preset.

Fix: that one [[preset]] block replaced by what its own generator writes for it
(scripts/presets/m13b-libraries.mjs --only=stutter, the table's row and its stored level); the
other 399 presets stay exactly as recovered (the generator, at GitHub's 11-19 version, differs
from the 11-26 library in 90 of them, which are the lost work's and are kept). 400 presets parse;
the_clean_room passes (3 of 3): no name in any library.

### Shared crates: every one at shared-v34, the one tag a single checkout serves (three tests red after the merge); the register follows

`0e21f83a`, 2026-12-04

shared-v34 beside the other five at shared-v31, where one checkout of Freally MIDI Master serves
them all (sharedPin: "the shared crates disagree").

Cause: the merge took the integration line's shared-v31 for engine, synth, freally-library,
freally-extract and freally-drag, while freally-window-picture (2026-12-03) exists only from
shared-v34.

Fix: all six at shared-v34 (v31 is its ancestor). v31 to v34 also brings MIDI Master's real names
turned into descriptive style names (2026-12-01), the rename, and two of Gemini's fixes (sampler
NaN, symphonia's floor). What they compile in was checked again at v34: the same three include_str
files, unchanged, no data file, no name. clippy -D warnings green against it in the re-run.

The legal register: every shared crate at shared-v34, the re-check recorded; the icon's row says
the reverse-image and trademark image search could not run from the session (Chrome's extension
not connected) and stays the owner's.

### Low end: DecayMeter works its three decibel ratios out once, not three powf per sample (Gemini's review, O-10, in part)

`8d756b8b`, 2026-12-04

Speed: DecayMeter::tick computed db_down(FROM_DB), db_down(TO_DB) and db_down(DECAY_SPAN_DB),
three powf of constants, on every sample of every tick.

Fix: the three ratios are fields worked out in new(). The results are bit-identical (the same
expressions, evaluated once), so no test could fail first; the studio crate's tests pass. The
warp half of O-10 (bend_slope per sample on an amount that may move) is left for a measured pass.

### MixSir: the Mix strip's download is what the phone was playing, the stems through their knobs (Gemini's review, B-12)

`398bc275`, 2026-12-04

a pan, a mute or a solo) gave the mix as it came, every change on the phone left out of it.

Cause: save() rendered parts[index] alone through its own knob. Once a stem is touched the stems
are what play (heard(): the mix and its stems are never heard together), so the Mix strip's sound
was the stems, and its download was not.

Fix: rendered(index) names what a strip's download renders: a stem, itself; the Mix, the mix as it
came or, once the stems play, the audible stems; save() sums them in one OfflineAudioContext, each
through its own gain and pan. Tests: a download is what the phone was playing (watched failing
first: rendered is not defined); the page's 9 vitest and 23 Rust tests pass.

### Retro's pill in a detached panel window shows the state and is no button (Gemini's review, B-17)

`eb2a6465`, 2026-12-04

that window polled retro_status five times a second until it closed.

Cause: PanelWindow draws the indicator (TASK-482: a panel window must never cover it) but not the
Retro panel. The pill's click set `open` in that window's own store, which drew nothing there,
and `open` is one of the two things that keep the poll at 200 ms.

Fix: RetroIndicator takes `opens` (true by default); PanelWindow passes false, and there the pill is
a status, not a button. Opening the panel from a detached window (the main window's, through Rust)
is left for later. Test: in a detached window it shows the state and offers no click that opens
nothing (watched failing first: one button); 66 tests pass, tsc and ESLint clean.

### Rooms: a room left while its code was being made stays left, its connection closed (Gemini's review, B-18)

`b25f78b4`, 2026-12-04

afterwards: the left room came back as ready with a code, and its RTCPeerConnection stayed open,
reachable by nothing.

Cause: makeRoomCode, joinWithCode and takeAnswer await the network and the sidecar (offerTo,
answerFor, codeFor, readCode) and then wrote the session and the phase, with nothing to tell them
the producer had left meanwhile.

Fix: leaveRoom counts each leave; each setup notes the count when it starts and, after every await,
gives up if it moved, closing the connection it made (leftSince). Test: a room left while its code
was being made stays left, its connection closed (watched failing first: 'ready'); the room's 176
tests pass; tsc and ESLint clean.

### WASAPI exclusive: the whole buffer at every wake-up and one silent buffer before Start; a lost render thread and a refused handle are no longer silent (Gemini's review, B-5, B-6)

`72c1a985`, 2026-12-04

Bug-fix (B-5): an exclusive, event-driven stream could fail at its first wake-up and fall back.

Cause: the render loop was the shared one for both modes: it asked GetCurrentPadding and then
GetBuffer(buffer - padding). An exclusive event-driven stream must be given the whole buffer every
time (anything else is AUDCLNT_E_BUFFER_SIZE_ERROR), and its buffer filled once before Start.

Fix: Owned knows whether it was opened exclusively; frames_to_fill() answers the whole buffer for an
exclusive stream and buffer - padding for a shared one, and an exclusive stream asks no padding; its
buffer is filled with silence and released before Start. Test: an_exclusive_stream_fills_its_whole_
buffer_and_a_shared_one_what_is_free (watched failing first: 240 against 480).

Bug-fix (B-6): a render thread that could not be started left the engine reporting a stream that
played silence for good, and an open the client refused leaked its event handle.

Cause: start() discarded the spawn error (.ok()) with `lost` moved into the unstarted closure; and
SetEventHandle or GetBufferSize failing after CreateEventW returned with `?`, the handle unowned.

(the rest: `git show 72c1a985`)

### Hosted plugins: the plan rebuild reads a plugin's latency without the lock the audio thread takes (Gemini's review, B-8)

`e695d75a`, 2026-12-04

Cause: HostedVoices::take, on the 50 Hz plan rebuild, asked VoiceCell::latency_samples, which held
the voice's own mutex to read atomics in its SandboxState: the mutex the audio thread try_locks for
every block, so a rebuild preempted while holding it silenced the block that came round.

Fix: the cell keeps the voice's Arc<SandboxState> in a second lock of its own, set on install and
cleared on remove, and the latency is read through that; the audio thread never takes it. Test:
a_plugin_latency_is_read_without_the_lock_the_audio_thread_takes (watched failing first: waited
5.01 s for the audio thread's lock); the host's 220 library tests pass, clippy clean.

### Sandbox: a child that stopped reading never holds a control call past the watchdog, pinned (Gemini's review, B-7: not reproduced)

`7ea8f112`, 2026-12-04

Gemini's B-7: with a plugin stuck in process, the writer waits on a full pipe, the two-slot queue
behind it fills, and a control call waits on the queue for ever. Judged on 2026-12-04 against the
merged line: every path stops after one more send (the voice keeps one request in flight; a timed-
out control call leaves one more and makes the sandbox hopeless; an offline block faults on its own
timeout), so the queue never fills past what the writer holds. No change to the sandbox; a test
pins it, with a writer that never returns and the voice's request queued first: six calls return
in 0.2 s.

### CLAP editors: one GUI at a time, none left behind, and no editor is an answer, not a crash (Gemini's review, B-25)

`5cdcee18`, 2026-12-04

set_parent left a created GUI with no window; a device dropped with its editor open never destroyed
it; and a plugin that draws no window was reported to the producer as crashed.

Cause: ClapDevice::open_editor never closed an open GUI first (the VST 3 side does), returned on a
set_parent failure without destroy, and ClapDevice had no Drop. hostproc sent DeviceError::NoEditor
as ControlResponse::Failed, which Sandbox::open_editor turns into DeviceError::Crashed.

Fix: open_editor closes first; a failed set_parent destroys the GUI it created; Drop for ClapDevice
closes the editor before the plugin goes; a ControlResponse::NoEditor answer that the sandbox turns
back into DeviceError::NoEditor. Test: a_plugin_with_no_editor_says_so_rather_than_failing (watched
failing first: Failed { "a stand-in has no window" }); hostproc's and the host's tests pass. The
GUI half has no plugin to open in a unit test: proved on the app leg with a CLAP's editor.

### Plugin state past 64 MiB is "too large", never a crash, and a cut-off VST 3 state is never kept as whole (Gemini's review, B-26)

`4b19243d`, 2026-12-04

or kept the state cut off at the bound as if it were whole (VST 3).

Cause: CLAP's bounded writer refused the write past the bound, the plugin's save then failed, and
save_state read that failure first (Crashed) before the writer could say StateTooLarge. VST 3's
stream refused the write with kResultFalse, but nothing remembered it: a plugin that ignored the
refusal and answered kResultOk had its cut-off bytes returned as its state.

Fix: both ask the bound first. clap.rs: kept() reads the writer's sticky `over` before the save's
result. vst3.rs: the stream's `over` is sticky (every later write refused too), and saved_state()
answers StateTooLarge when it is set, whatever getState said. Tests: a_state_past_the_bound_is_
too_large_never_a_crash and a_state_cut_off_at_the_limit_is_too_large_even_when_the_plugin_says_ok
(watched failing first: Crashed; Ok(67108864)); the host's 218 library tests pass.

### Two heavy render tests get 30 s of their own again (recovery; they timed out at 5 s beside a CI run)

`b8af88c6`, 2026-12-04

(look.test.tsx) and the rack's Save and Recall icons (racklayout.test.tsx), each past 5,000 ms.

Cause: both render a whole device face or rack, which on a machine busy with a CI run (here the
side lane's cargo fmt and Prettier, and a second build) takes longer than vitest's default.
321bb541 (2026-11-23) gave two heavy tests a time limit of their own; its change was lost in the
2026-11-26 recovery, only its title surviving.

Fix: 30 s each, with the reason beside it. Nothing they check changes. 83 of 83 pass.

### cargo fmt: the afternoon's fixes as rustfmt writes them (the fmt gate red in the re-run)

`c06723b0`, 2026-12-04

code (crates/wavelyne-{explorer,project,studio,wavetable}).

Cause: those fixes were written and tested by hand and never formatted; the commits after them
(B-11, B-13, B-14, O-5) had the same gap.

Fix: cargo fmt -p for each package touched; rustfmt's output only.

### MixSir: each Opus packet holds its own bytes, not its 7 KB encoding buffer (Gemini's review, O-5)

`4a2314a5`, 2026-12-04

Bug-fix (memory): a mix's stream held roughly twenty times the memory its packets need.

Cause: Stream::encode made a fresh MAX_PACKET_BYTES buffer for every 20 ms packet and truncated it,
which keeps the capacity: a 635-byte packet held 7,662 bytes, and a ten-minute mix has 30,000.

Fix: one scratch buffer the encoder writes into, and each packet a copy of just its bytes. Test:
a_packet_holds_its_own_bytes_and_no_more (watched failing first: capacity 7662 against 635); the
stream's 11 tests pass.

### Rooms: an addressed kind that may not be relayed is for its recipient alone (Gemini's review, B-11)

`258b82d0`, 2026-12-04

another, was acted on by the other as its own.

Cause: Envelope::route checked a non-relayable kind's sender (via == from) and then answered Mine
whatever its `to` said.

Fix: one addressed to anybody but this machine is Forged: a strike against the peer that handed it
over, which is its sender. Honest peers send an addressed kind over its recipient's own channel,
so none is ever refused. Test: an_addressed_kind_that_may_not_be_relayed_is_for_its_recipient_
alone (watched failing first: "Roster to C, at B: Mine"); wavelyne-link's tests pass.

### Journal: an interval or idle flush puts what is unsynced on the platter before it counts it synced (Gemini's review, B-13)

`dba61ccf`, 2026-12-04

operations sat in the system's cache: a power cut could still take work up to the next named
boundary (a stop, a save, a dialog closed), and the UI's unsynced count read zero.

Cause: Journal::flush synced only for the named boundaries (FlushReason::is_immediate) but zeroed
`unsynced` ("how many operations are not yet on the platter") for every reason.

Fix: a flush syncs whenever anything is unsynced, whatever its reason, and zeroes the count only
after the sync; a flush with nothing new touches nothing. Test: an_interval_flush_puts_what_is_
unsynced_on_the_platter_and_only_then_counts_it_synced (a test-only count of syncs; watched failing
first: 0 against 1); the journal's 22 tests pass.

### Rooms: a newer arrangement rename survives an older whole-arrangement write on every machine (Gemini's review, B-14)

`3a4581bb`, 2026-12-04

time, could end with different names for it, for good.

Cause: Target::ArrangementName's parent is Target::Arrangement, and a room rebases an older whole
write onto every newer child it covers through patch_value. patch_value had no arm for the name,
so on the machine where the older whole write landed second the old name came back.

Fix: the (Arrangement, ArrangementName) arm, which writes the newer name into the whole one.
Test: a_newer_name_is_kept_when_an_older_whole_arrangement_lands (watched failing first: "Verse"
against "Chorus"); all of wavelyne-project's tests pass.

### npm: cross-spawn 7.1.2 and ws 8.23.1, inside their ranges (the npm audit gate red on four new advisories)

`2c2c2141`, 2026-12-04

GHSA-w3gc-668g-rf8f (cross-spawn 7.0.6: command and argument injection on Windows) and
GHSA-37g9-w4hg-h9qr (ws 8.21.3: memory exhaustion through automatic pongs).

Cause: advisories published since the last full run against two development packages: cross-spawn
under ESLint, ws under jsdom (the test DOM). Neither ships in the app.

Fix: `npm update cross-spawn ws`: the lockfile only, inside the ranges their parents ask for.
check-npm-audit: nothing high or critical.

### Session Rewind takes every operation stamped at or before its point, in the order applied (Gemini's review, B-15)

`ab93d377`, 2026-12-04

before it, or take one after it.

Cause: OperationLog::up_to binary-searched the stamps (partition_point), but the log is in arrival
order, and a peer's operation made at the same time as one here can carry a lower stamp than the
last one here: the stamps are not sorted, and the search cut in the wrong place.

Fix: up_to filters the log by stamp and keeps its order (the one caller copied the slice anyway).
Test: scrubbing_takes_a_peer_operation_that_arrived_after_a_later_stamp (watched failing first:
[1, 2] against [1, 2, 3]); the log's 12 tests pass.

### MIDI export: a slow tempo, a fine division, a long gap and a long name are written as the format allows (Gemini's review, B-22)

`8a5e29da`, 2026-12-04

Cause, four ways: a tempo under about 3.58 BPM is more microseconds than FF 51 03's three bytes
hold, and its top byte was dropped (it read back faster); a division of 32,768 or more set the
header's top bit, which means SMPTE time; a gap past 0x0FFFFFFF ticks was written as a five-byte
number where the format allows four; a track name over 127 bytes was cut inside a character.

Fix: the tempo clamped to 1..=0xFFFFFF µs; a finer song written at its division divided by the
smallest whole factor that fits, every tick with it (within_division), so its timing holds; a
number held at four bytes; the name cut on a character boundary. Tests: a_slow_tempo_a_fine_
division_and_a_long_name_are_written_as_the_format_allows and a_gap_longer_than_four_varlen_bytes_
hold_is_never_written_as_five (watched failing first: 13,222,784 µs; [81, 80, 80, 80, 00]);
smf's 40 tests pass.

### Explorer: a waveform just looked at is the most recently used (Gemini's review, B-21)

`306af038`, 2026-12-04

nobody had touched since.

Cause: a hit added one to its own count, while an insert took the highest count plus one, so a
hit's count could stay below every later insert's: neither least-recently nor least-often used.

Fix: a hit takes the highest count plus one, as an insert does. Test: a_waveform_just_looked_at_
is_the_most_recently_used (watched failing first: "a 2, b 2, c 3"); the cache's 12 tests pass.

### Wavetable: a step past one cycle still wraps into the cycle (Gemini's review, B-19)

`21d04da1`, 2026-12-04

climbing (or falling), for every phase and amplitude warp after it to read.

Cause: wrap() added or took one cycle, which is the whole wrap only while a step is under a cycle.

Fix: the one-cycle fast path stays for an ordinary step; anything further goes to inside() (its
fraction; 0 for what is not a number), as the four-copy read already did. Test: a_step_past_one_
cycle_still_wraps_into_the_cycle (watched failing first: "2.5 wrapped to 1.5"); all 319 of the
crate's tests pass.

### Clock-pinned gates return when their command ends, not when something it started ends (recovery; clock-cores test red)

`eec86aa6`, 2026-12-04

bound: a pinned command that leaves a process running held its gate until that process ended.

Cause: clockLaunch ran the command under PowerShell's Start-Process -Wait, which waits for every
process in the tree (676's check of 2026-11-22: the MSVC linker's vctip.exe held the busiest-studio
bench's green gate ten minutes more). The fix was made on the integration line and lost in the
2026-11-30 recovery, which brought clock-cores.mjs back at GitHub's version and its test whole.

Fix: Start-Process -PassThru without -Wait, the handle read (or PowerShell drops the exit code),
then WaitForExit() on that one process and its exit code passed on. 6 of 6 pass.

### ci:local's side lane rebuilt, and --only=cargo-test / --only=bindings stage what they need (recovery; five ci-plan tests red)

`fef69ddb`, 2026-12-04

asideFor and quietFor were not functions, no gate was marked side: true, and --only=cargo-test
selected cargo-test alone.

Cause: the side lane (the owner, 2026-11-22: CI to the fullest) and the two --only fixes of
2026-11-22/23 (8a4db6ae, a7074b2f) lived in ci-plan.mjs and ci-local.mjs, which the 2026-11-30
recovery brought back at GitHub's older version (ci-plan.mjs lost whole; ci-local.mjs's partial
copy kept only its imports and the first gates' side markers). Their tests and spawn.mjs's
launchAsync came back confirmed.

(the rest: `git show fef69ddb`)

### The wordmark stands still, facing front: TASK-679O's stylesheet half rebuilt after the recovery (four tests red)

`d1977b01`, 2026-12-04

merged line: an infinite animation in shell.css, @keyframes wavelyne-wordmark-turn,
--duration-wordmark and Quick's data-speed rule in tokens.css.

Cause: TASK-679O (2026-11-22, the fleet's rule: nothing moves while idle) stood the titlebar's
wordmark still. Its tests came back in the 2026-11-30 recovery; shell.css and tokens.css did not
(only partly recovered, left at GitHub's version, which still turned the mark for ever).

Fix, from the tests and the roadmap's Done block: .wavelyne-wordmark__spin holds rotateY(0) with
no animation, its keyframes and the stepped-turn rule go, --duration-wordmark leaves the tokens
(and their two reduced-motion floors), and the Quick block, whose one motion it was, gives way to
a note: Quick changes no stylesheet move. wordmarkTurn.ts is now imported by nothing; its
stylesheet test says so and pins that no turn is left, and the module is kept until the owner says
it may be removed. 410 of 410 style and titlebar tests pass.

### Preset tags: "colourful" and "tonal" leave the 18 catalogues; no library writes them since the stutter library's revision (recovery, tags test red)

`cd98a4d8`, 2026-12-04

Cause: the catalogues (TASK-679C note 5, 2026-11-18) were built from the libraries as GitHub held
them; the stutter library was revised on the integration line between 11-19 and 11-26 and came
back in the 2026-11-30 recovery without the two tags, while the catalogues' regeneration after it
was lost.

Fix: the two words removed from each catalogue, line by line (nothing else moves). 21 of 21 pass.

### Tauri tests: the two from the integration line name freally-window-picture too (clippy red after the merge)

`907b6f2e`, 2026-12-04

`every_web_view_is_quiet`.

Cause: the workspace denies unused_crate_dependencies, so every test binary of the app crate
names each dependency (`use … as _;`). freally-window-picture joined the crate on 2026-12-03 on
this line, and the integration line's two newer test files (every_web_view_is_quiet,
the_workers_sleep_until_rung) were written before it.

Fix: both name it, beside freally_drag. The other 16 test files already did.

### Biquad: a rate of nothing never panics, and a cutoff that is no number designs no filter (Gemini's review, B-20)

`c972a6de`, 2026-12-04

silent for good.

Cause: the cutoff was clamped to (1.0, rate * 0.49), and with no rate yet (a device not prepared,
1.0 after the floor) the ceiling 0.49 fell under the floor: Rust's clamp panics on min > max. A
NaN cutoff passed the clamp as NaN and made NaN coefficients, which latch the filter state at NaN.

Fix: the ceiling never under the floor ((rate * 0.49).max(1.0)); a cutoff that is not finite
designs IDENTITY. Test: a_rate_of_nothing_or_a_cutoff_that_is_no_number_designs_a_filter_that_
still_plays (watched failing first: "min > max, or either was NaN. min = 1.0, max = 0.49").

### Docs site test: the price is free, forever, never "free today" or "may be sold" (the owner's rule of 2026-11-30; the test still pinned the old line)

`e8615029`, 2026-12-04

Cause: they pinned the kit's old price line ("free today, but it might not be free forever:
future versions may be sold") and a licence footer that said so too, which the owner's rule
Free, always (2026-11-30) replaced and the kit no longer writes.

Fix: the test holds the rule instead: the price is free, forever; no page says free today, may
be sold or might not be free; the footer names the GNU AGPL. 15 of 15 pass.

### Drumsynth: each() over no work answers nothing, never a clamp(1, 0) panic (Gemini's review, B-27)

`78ce4709`, 2026-12-04

Cause: the worker count was `jobs.clamp(1, work.len())`, and with no work that is clamp(1, 0):
a minimum over its maximum, which Rust's clamp refuses with a panic.

Fix: no work returns an empty Vec before any thread is counted. Test: each_over_no_work_answers_
nothing (watched failing first: "min > max. min = 1, max = 0").

### Prettier: 42 files written as Prettier writes them (the Prettier gate red after the merge)

`537f3d12`, 2026-12-04

Cause: the integration line's rename (Oscillate to Wavelyne, one letter shorter per name) left
lines Prettier now joins, and it was not formatted afterwards; the merge brought them here.

Fix: `prettier --write .` with the repository's own config and version; Prettier's output only.
`prettier --check .` clean after.

### ESLint: .claude/ ignored (two git worktrees there took the lint gate past its 5 GB heap)

`0ca37af4`, 2026-12-04

Cause: ESLint's flat config reads no .gitignore, and nothing excluded .claude/. Two git worktrees
live there since 2026-12-01 and 2026-12-04 (.claude/worktrees/integration, site-free-forever),
each a whole copy of the repository, so the gate linted the code three times over.

Fix: '.claude/**' in the config's ignores, as .prettierignore already has; nothing tracked under
it is code (CLAUDE.md, commands and skills' Markdown). vitest collects only src/ and scripts/.
The gate re-run by itself proves it.

### cargo fmt: the rename's imports and lines put where rustfmt puts them (the fmt gate red after the merge)

`45662210`, 2026-12-04

Cause: the integration line renamed every crate from oscillate_* to wavelyne_* and was never
formatted afterwards: an import that sorted before `tauri` as oscillate_* sorts after it as
wavelyne_*, and a line one character shorter per name fits where it was wrapped. The merge
brought those files into this line.

Fix: `cargo fmt -p <package>` for every workspace member (the gate's own one-package-at-a-time
way, past Windows' command-line limit); rustfmt's output only. `node scripts/cargo-fmt-check.mjs`
exits 0 after.

### Docs site: free, forever, never "free today" (the owner's rule of 2026-11-30); the description says nothing generative and no ads, in 18 languages

`45434e04`, 2026-12-04

version, still said "free today", which the owner's rule *Free, always* (2026-11-30) replaced
with free, forever; the description also still said "no AI".

Cause: written before the rule, and missed when the kit's own "future versions may be sold"
line was corrected (3489fc45), since these three are the site's own words, not the kit's.

Fix: "free, forever" in all three, each language written anew (17 translations of 2 strings);
the description reads "Free, forever: no subscription, no account, no server, no ads and nothing
generative". The features sentence re-keyed (features.9893f0cf4a3e), the site rebuilt;
check-docs-site clean, product names clean, no private document. Found by the Havoc session's
check of the live site.

### Product names: the gate skips docs/bug-fixes.md, which quotes the history word for word

`0fef7492`, 2026-12-04

Cause: the harvested file quotes 2af40a3f's message, which names the lower-case share path it
fixed. The file is written from the history (fixes/harvest.py, the owner's rule of 2026-12-03),
so the only way to change those lines would be to rewrite the history.

Fix: the gate leaves the harvested file out (the global rule: a gate that refuses a tracked doc
is changed, never the doc). Watched red first (2 problems), green after (--only=names, 1.3 min).

### Docs site: nothing generative and no model but its own, never "No model, no inference"; the connections listed as they are; in 18 languages (legal register: The docs site, changed)

`c8f9e697`, 2026-12-04

Cause: the features page said "No model, no inference" and the home page "No model, no
inference, no 'smart' anything" and "No AI.", written before TASK-723A planned Wavelyne's own
stem-separation model for 1.0 (which the same page's comparison already shows). The home page's
"The one connection the application makes" named only the update check, while the features page
names four (a room, its address lookup, MixSir, the update check).

Fix: "Nothing generative, and no model but its own": the build gate fails on any model file or
runtime it was not told to admit (today none); the one model planned for 1.0 is trained here only
on Wavelyne's own material. The headline's third word is "No ads." The connections card lists all
four, each only when asked for. Every language written anew (17 translations of 9 strings), the two
hashed keys re-keyed, the site rebuilt; check-docs-site clean.

The legal register: The docs site moves from flagged to changed (republished on the owner's word,
2026-12-04: "do these for me if you can"); the shared crates are at shared-v31 since the merge, and
what they compile in was checked again there (the same three files, unchanged; no name added).

### Intro: the icon stays for the old intro's length (the kit's HOLD_MS.wavelyne, 8,409 ms), then fades; the cursor and intro kits synced (ae6e8fc4d6f8, ef1fd710ddb1)

`9e423235`, 2026-12-04

still waited 8,829 ms and the owner had asked for the old intro's length.

Cause: when the scene and its beat were taken out (2026-11-30, made from purchased packs), the
page held the icon for STILL_MS (900 ms, reduced motion's still) and left PLAY_MS (8,409) unused
behind a `void`. The owner's word the next day (*"stay there … as long as the intro was before …
and then go to the app"*) went into the intro-kit as HOLD_MS, which no app had taken yet.

Fix: Splash.tsx holds the kit's HOLD_MS.wavelyne (PLAY_MS is that value, never a number of its
own), and the kit's STILL_MS only under Reduce. splash.window.test.ts reads the kit's hold, so the
stylesheet's --play-duration and Rust's SPLASH_MS stay pinned to it. Tests: the hand-over comes at
the hold plus the fade under fake time, the still under Reduce, and the hold is the kit's (watched
failing first: 1,320 ms against 8,829).

Also: the comment beside SPLASH_MS named a real artist (the rule: no real person's name, not even
"in the style of"); it now says what the hold is. The cursor kit (Gemini's kit findings) and the
intro kit (HOLD_MS) re-synced from Freally Bugs, byte for byte.

### Rooms: "Contact no servers" makes no ICE entry, so same-network rooms start (Gemini's review, B-4)

`1e2a2f2f`, 2026-12-04

What broke: with Settings > Collaboration's "Contact no servers" on, the
STUN list is empty, and iceServers still made [{ urls: [] }]. A browser
refuses an ICE server with no URLs (a SyntaxError from the
RTCPeerConnection constructor), so no room could start, including the
same-network rooms the switch exists for.

How: no address servers is no entry; a TURN server, when there is one,
is still added.

Test: answer.test.ts "leaves the list empty when there is nobody to
ask" (red first). Room tests green; eslint; prettier.

### Sandbox: a plugin's open window is pumped while no frame arrives; the pipe is read on its own thread (Gemini's review, B-2, critical, in part)

`1ae8db6f`, 2026-12-04

quiet.

What broke: the sandbox's loop pumped the plugin window's messages once
and then blocked reading the next frame from the pipe. With nothing
arriving (transport stopped, the track muted or bypassed, idle between
requests) the window got no WM_PAINT, no input and no WM_CLOSE, and
showed as "Not Responding".

How: frames are read on a thread of their own (read_frames) into buffers
the loop hands back, so nothing allocates per frame; the loop waits for
them with a 16 ms timeout while a plugin window is open, pumping each
turn, and blocks outright when there is none, so an idle sandbox with no
window still sleeps. Each frame is answered by answer(), which every path
leaves with its buffer returned. The process reads standard input on a
detached reader (run_stdio), so it ends when the loop does; the test
seams read on a scoped one that ends with the loop's channels.

⏳ Held, the finding's other half: a modal loop inside the plugin's own
window (dragging it, a menu, a file dialog) still runs inside
DispatchMessageW on the thread that processes audio, so blocks wait for
it. The cure is processing on a thread of its own, a larger change.

(the rest: `git show 1ae8db6f`)

### Playback ring: a seek is taken whole or not at all (a sequence lock), and a read cursor past the write cursor plays nothing (Gemini's review, B-3, critical)

`11563ae9`, 2026-12-04

What broke: seek_from wrote the stamp and the cursor (Relaxed) and then
bumped the generation (Release); pop read the generation, then the
cursor and the stamp, with nothing proving they belonged to the
generation it had seen. A seek written while it read could pair one
seek's cursor with another's stamp, and on a weakly ordered CPU (an
ARM64 Mac) the cursor could run ahead of the write index it loaded
next; write - read then wrapped, and .min(slots.len()) played 65,536
samples of stale ring audio into the live output.

How: a sequence lock. seek_from makes the sequence odd (a release fence
after it), writes the stamp and the cursor, and makes it even again
(Release); pop takes a seek only when the sequence it read is even and
unchanged after reading both (an acquire fence between), else plays on
and takes it at the next block. And a read cursor past the write
cursor gives zero samples, not the whole ring. generation() still counts
seeks, one each (the sequence moves twice).

(the rest: `git show 11563ae9`)

### Rooms: an answer goes back before its channel opens; both halves make the same negotiated channel (Gemini's review, B-1, critical)

`56bef10d`, 2026-12-04

What broke: answerFor awaited the datachannel event before returning the
answer SDP. A browser raises that event only when the SCTP association
is up, which needs the offerer to have received the answer first, so the
joiner never handed its answer back, the offerer never connected, and
the relayed-offer queue behind it stalled. The room tests' fake fired
the event on its own, which is how it hid.

How: the room's one data channel is negotiated on stream 0
(ROOM_CHANNEL); offerTo and answerFor each create it, so the answerer
has its channel at once and the answer goes back as soon as it is
gathered. The channel opens when the link does; everything that sends
already waits for open (room.ts).

Test: src/lib/room/answer.test.ts, with a fake that, like a browser,
never raises datachannel before the answer has travelled (red first:
the answer waited, and the old fake hid it); both halves make the same
negotiated channel. Room tests 170 green; tsc; eslint; prettier.
⚠ Not yet driven between two real webviews: the app leg's room spec is
where that is proved.

### Project files: every list counted and the manifest's size bounded before anything is parsed (Gemini's review, S-22)

`4fd159aa`, 2026-12-04

counted, and its manifest was parsed whatever its size.

What broke: Project::validate checked every marker, track, clip and
source, but counted none of them, so a crafted .wavelyne could carry
millions of each into memory and every view that lists them. And the
manifest chunk was handed to serde_json whatever its size, up to the
whole file's 2 GiB, where a Value is many times its text in memory.

How (the limits are this session's product choice, set so nothing this
app can make is refused):
- tracks at most MAX_TRACK_ORDER (65,536), the bound the order's own
  write keeps; clips at most an arrangement's MAX_ARRANGEMENT_CLIPS
  (400,000); MIDI sources and sets of samples one per clip; markers at
  most an arrangement's MAX_ARRANGEMENT_MARKERS (16,384). Counted first
  in validate, each refused by name.
- a manifest past 512 MiB, twice a project at every bound, is refused as
  Invalid before a byte of it is parsed (parse_within).
Chain presets already held their devices, samples and paths
(chain_preset.rs), and non-finite values are clamped by repaired.

(the rest: `git show 4fd159aa`)

### MixSir: a reply must keep the least rate past a grace, or it is given up, so no slow reader holds the one connection (Gemini's review, S-17)

`21cbbf0d`, 2026-12-04

What broke: MixSir serves one connection at a time, and WRITE_TIMEOUT
(30 s) is per write call. A client on the network that took a long reply
(a stem, the page) a byte at a time kept the only connection for as long
as it liked, and no phone could pair or download meanwhile. b1bed997 gave
the request an overall deadline; the reply had none.

How: every reply goes through Paced, which hands the socket at most
16 KiB a write and, before each, requires that the reply has moved 32
KiB a second since a 10-second grace after it began, or ends it with
TimedOut. A phone on slow Wi-Fi moves megabytes a second; one that roams
between access points has the grace and the write's own timeout.

Test: serve::tests::a_reply_taken_a_byte_at_a_time_is_given_up (red
first with a pass-through stub: a byte a second was waited on for ever),
with a fake clock: a byte a second is given up within 64 bytes, and a
slow real phone (about 1.3 MB/s) takes all 4 MiB. wavelyne-link 173 + 18
green (the real-socket timeout tests included); clippy -D warnings; fmt.

### Relay: a roster only from its sender, an addressed greeting in a held member's name is forged, nothing handed back; the page says the same (Gemini's review, S-16)

`032a3fa5`, 2026-12-04

answers).

What broke:
- Kind::Roster was relayable, so any member could hand over a roster in
  another member's name and steer whom this machine reached out to.
- An ADDRESSED hello in a held member's name, handed over by somebody
  else, was routed as Mine (only offers and answers were judged).
- An envelope addressed to the very peer that handed it over was
  forwarded straight back to it: this machine used as a mirror.
- relay.ts trusted the sidecar's verdict for all three.

How: Kind::Roster is direct-only (it goes out only over its sender's own
channel, sayTo the peer just held); an addressed hello joins offer and
answer in SEC-R2's held-member rule (a broadcast hello relayed one hop
stays an honest second copy in a full mesh, and the page still refuses
it a rename); a forward to via is Forged. The page refuses a roster
whose via is not its sender and any onward list holding via, striking
via, as it does for author.

(the rest: `git show 032a3fa5`)

### Sandbox: a plugin's DLLs are never looked for in the working directory, %TEMP% (Gemini's review, S-13)

`3f2d8007`, 2026-12-04

What broke: the sandbox and the scanner start wavelyne-hostproc with
%TEMP% as its working directory, and Windows' default DLL search order
looks in the working directory for a loaded plugin's dependent DLLs.
Anything able to write a DLL into the user's %TEMP% could have it loaded
into a plugin's process under a name the plugin asks for.

How: wavelyne_host::vst3::no_dll_from_the_working_directory, the first
thing wavelyne-hostproc's main does (before --describe opens a plugin,
before run serves one), calls SetDllDirectoryW(""): the working
directory leaves the search and nothing else changes, so a plugin that
leans on PATH or the system folders still finds what it found (the
review's worry about breaking plugins on the old search). A process
that cannot narrow it exits rather than load anything.

(the rest: `git show 3f2d8007`)

### Fix: the product-names gate red on two test shares spelled "freally" (from S-8 and S-21, 2026-12-03)

`2af40a3f`, 2026-12-04

What broke: the two network-share paths the S-8 and S-21 tests refuse
(\127.0.0.1\no-such-share-freally) wrote the family word in lower case,
which the gate refuses anywhere ("Freally" or "FREALLY" only).

How: the shares are named no-such-share-here; what the tests prove is
unchanged (a share is refused before anything opens it).

Test: the gate red with 2 problems, now clean.

### Credit the CC BY corpora behind the 271 lesson starts: E-GMD, WaivOps and PDMX (TASK-LEGAL1, 2026-12-04)

`e2d2fbb4`, 2026-12-04

What broke: the 271 starting songs and loops (data/lesson-starts) were
generated once by MIDI Master's engine at shared-v28 from its genre style
models. Those models' drum and chord distributions were measured from the
Expanded Groove MIDI Dataset (Magenta), WaivOps (Patchbanks) and PDMX
(Long et al.), each CC BY 4.0. MIDI Master credits them; Wavelyne, which
ships the outputs, did not.

Checked today: MIDI Master's session (2026-12-04) confirms the style
models used no pack-derived profile and that the pack loops were never
read by the loader; the bake tool (tools/bake-starts) loads models only;
the 271 files' text events (36 distinct) and index.json hold no name of
the former roster (MIDI Master's private mapping).

How: one credit row with the three corpora, their makers, the licence and
what was changed.

Test: check-licences.test.mjs "names the corpora behind the lesson starts
while the starts ship", red, then green after regenerating.

### Fix: the notices are current again, and credit the Groove MIDI Dataset whose statistics MIDI Master's linked engine carries (TASK-LEGAL1, 2026-12-04)

`a953c2e9`, 2026-12-04

What broke:
- THIRD-PARTY-NOTICES.md and credits.generated.json were out of date
  since 1089a953 (2026-12-03), which linked freally-window-picture
  without regenerating them; check-licences --check failed.
- Wavelyne links MIDI Master's engine crate (shared-v28), which compiles
  in engine/data/humanize/groove.json: medians and percentiles measured
  from Google Magenta's Groove MIDI Dataset, licensed CC BY 4.0. CC BY
  asks for the credit, the licence and what was changed wherever the
  work goes; MIDI Master credits it, Wavelyne's notices did not.

How: the notices regenerated (1,044 components, freally-window-picture's
row in); a data row for the dataset with its makers, its licence and
what was changed, as MIDI Master's README states it.

Test: check-licences.test.mjs "a dataset the linked engine carries is
credited", red on the previous notices, green now; the licences gate
clean and up to date.

### Docs site: free forever on this branch too, and the gate holds the owner's current rule; site kit 26c6a5b444bc (owner, 2026-12-04)

`74bffcc8`, 2026-12-04

What broke: this branch's site still said "free today, but it might not be
free forever: future versions may be sold" (the price notice, the footer's
licence line, "Free today" in the comparison), against the owner's rule
Free, always (2026-11-30). The published site already said free forever:
1f2a9a0c made that change on recovered/integrate-m12-14 on 2026-12-01 and
never reached this branch. And check-docs-site's rule 8 still required the
old notice and refused "free forever", so a correct page failed the gate.

How: the three strings and the notice from 1f2a9a0c, in all 18 languages
(features.56f9c1ca9d9a, features.def92566354d, footer.licence; kit.price
from the kit); rule 8 now requires the kit's "free, forever" notice on
every page, refuses any page, catalogue string or licence line saying a
version may be sold, and checks the footer says free to use, forever.
The site kit synced to 26c6a5b444bc (Freally Bugs 5cf7a7f: kit.noDownloads
no longer says the source is private) at the Havoc session's request.

Test: the gate red on the new wording (4 problems), green after; its
regex matches both old sentences and none of the new.

### VST 3 host: the state stream, the block's parameter changes and its event lists are shared safely across a plugin's threads (Gemini's review, S-11)

`e968deea`, 2026-12-04

host's block objects.

What broke: MemoryStream (a plugin's state, both ways), ParameterQueue /
ParameterChanges (the block's automation, in and out) and EventList (its
notes) held their data in RefCells and Cells inside extern "system" COM
methods. A plugin may write its output changes and events from its own
worker threads inside one process call, and read or write its state from
any thread: two at once were a data race, or a borrow panic unwinding
across the FFI boundary. Two threads adding parameters at once could also
claim the same pooled queue.

How: one Mutex over a stream's bytes and cursor (a read never sees a
cursor half-moved); each queue's points behind a Mutex and its id an
AtomicU32; the pool's claimed count behind a Mutex held for the whole
claim, always taken before a queue's points, never after; the event list
behind a Mutex (Events is Send by hand: plain values whose pointers the
list never reads). Every lock recovers from poison, so nothing panics
across COM. Uncontended, each is one atomic exchange and never allocates;
only a plugin's own threads ever wait on one. The ComponentHandler half
was 14609dfd.

(the rest: `git show e968deea`)

### Export folder: set only in the system's own picker; a page may only clear it to ask each time (Gemini's review, S-8)

`27d99658`, 2026-12-04

What broke: export.folder was a text field in Settings > Export, written
through preferences_write like any page setting. Any script in a page
could point every export (the companion folder, the stems, the masters)
at a folder nobody chose, or at \host\share, whose asking hands over the
producer's NetNTLMv2 hash on Windows. ac4b3051 made the three readers use
only a local directory; who could write it was left.

(the rest: `git show 27d99658`)

### Fix: the unsafe registry's walk skips another checkout inside this one, so a worktree's copy is not read as this workspace's site

`9c8c5e6c`, 2026-12-04

What broke: the test named
.claude/worktrees/integration/crates/wavelyne-audio/src/priority.rs as an
unregistered unsafe site.

Why: the walk covers every folder under the workspace root, and the
integration worktree (recovered/integrate-m12-14) sits inside it under
.claude/worktrees/, with its own copy of every source file on another
branch. Its sites belong to its own manifest's registry.

How: a folder holding its own .git (a worktree or a nested repository) is
skipped, as target/, node_modules/ and web/ already were.

Test: watched red (the worktree's priority.rs), now green; cargo fmt clean.

### Fix: the docs site builds again: 79 blocks re-keyed after the rename, the changelog's four untranslated blocks filled, a recovery partial kept out of the site

`ea7e0dfb`, 2026-12-04

What broke, and why:
- 79 page blocks (docs.*, features.*) carried keys that were no longer the
  hash of their English: the 2026-12-01 rename changed the English of each
  (the old name to Wavelyne) without re-keying, so the check asked for new
  translations of sentences already translated.
- 4 changelog blocks had no translation in any of the 17 languages:
  "[Unreleased]" and the three M12 renaming bullets, which came to this
  branch in 472359bd without the catalogue lines made for them on the
  integration branch.
- docs/kit/art/particles.svg.recovered-partial, a copy only partly
  recovered after 2026-11-26, would have been served by the site.

How: each stale key renamed to its English's hash in docs/src/*.html and
in all 18 page catalogues, values untouched (scratchpad rekey script,
before site:build, so the build pruned nothing); the three bullets'
translations taken from recovered/integrate-m12-14, where the same English
has them, and "[Unreleased]" kept as it is, as every version heading is
and as it was before (248d9d21); /docs/**/*.recovered-partial ignored, the
partial kept beside its file. Then site:build.

(the rest: `git show ea7e0dfb`)

### Fix: the updater's signature fixture signed again, since the rename's history rewrite changed the payload it covered

`456c28db`, 2026-12-04

the_shipped_key_is_a_real_key_and_not_a_placeholder were red.

What broke: the fixture's good signature no longer verified, so the two
tests that start from "a known-good artifact verifies" failed (the
refusal tests still passed, which is why it looked like a lost key).

Why: payload.bin is text that named the product. The rename of
2026-12-01 rewrote every blob of the history, this one too, so its bytes
changed under a signature made on 2026-09-12 (the .sig's trusted
timestamp). No key was lost; the payload moved.

How: a fresh key pair from `tauri signer generate`, held only in a shell
variable for one `tauri signer sign` (no file ever held its private half,
as the test's header requires); test-signing.pub and payload.bin.sig
replaced, payload.bin unchanged. The header says when and why.

Test: the two were watched red (13 of 15), now 15 of 15.

### Freally MIDI Master: Fix: a register row written over several lines hid the AAC flag from the release gate (found 2026-12-04, late)

`0fe7072c` in Freally MIDI Master's history, 2026-12-04

What broke: after the commits recording flag 1's new references, check-legal-flags
counted 2 open flags instead of 3. The flag-1 row had been written as a table cell
followed by bullet lines and a blank line; Markdown ended the table there, and the gate,
which stopped reading at the first line that was not a row, never read the rows below
it, AAC's flag among them. For two pushed commits the release gate would have passed
with AAC's flag open. Nothing was released (no release exists).

Why: my edit broke the row over lines, and the gate treated "the table ended" and "the
table broke" as the same thing.

How: the flag-1 row is one line again (its list joined with bullets in the cell), and
the gate refuses a register whose table carries a row after it ended, naming the line,
rather than reading half of it. The new test (a flagged row below a break) was watched
red; the gate reads 3 open flags again.

### Freally MIDI Master: Fix: a take recorded in the web app was silently lost (Gemini's review, B-29, its recording half)

`f74d3e7c` in Freally MIDI Master's history, 2026-12-04

What broke: in the web app, pressing Record, playing the on-screen keyboard or the typing
row, and pressing Stop wrote nothing into the clip. The tab's audio layer answered
`record` and `record_take` with null, so state/recorder.ts drained an empty take every
time, and nothing on screen said so.

Why: in the plugin the take is recorded on the audio thread, where a key's length is
known; recorder.ts only holds the button and drains what is finished. The tab had no
counterpart: its comment said the page needed nothing from this layer, which was wrong.

(the rest: `git show f74d3e7c` in Freally MIDI Master's history)

### Freally MIDI Master: Fix: auditioning a .mid in the web app's explorer played nothing (Gemini's review, B-33, its second half)

`5208f9f0` in Freally MIDI Master's history, 2026-12-04

What broke: in the web app, pressing Play on a .mid selected in the file explorer was
silent. The tab routed explorer_midi_audition to its file layer, which shared
explorer_midi_split's branch: it answered with the file's split and rendered nothing,
so there was nothing in the preview to play, and the page read `seconds`, `endTick` and
`instrument` off an array.

Why: an audition renders, and the file layer has no audio; the command was filed with
the reads.

How: explorer_midi_audition moves to the tab's audio layer (IN_THE_AUDIO). It reads the
opened file, splits it with the wasm module's midi_split, renders the parts once with
render_pattern into the preview buffer, and answers { seconds, clipped, instrument,
endTick } like the plugin. Loaded, not played: Play makes the noise, the plugin's rule
for an audition. Each part sounds through its own part's sound, so `instrument` is
null. The test auditions a file and finds the split's clip rendered, 8 seconds
reported and nothing playing yet; watched red (the audio layer had no handler).

### Freally MIDI Master: Fix: the web app's transport skipped a clip armed mid-render, never ended a one-pass play, and undid a Stop (Gemini's review, B-32)

`c1e37872` in Freally MIDI Master's history, 2026-12-04

What broke: three timing faults in the web app's transport (src/lib/webapp/audio.ts).
- A clip armed while another was rendering was marked as rendered and never was: the
  render stamped `renderedFrom` with whatever was armed when it finished, so the next Play
  played the older clip's buffer.
- With Loop off, the clip played its one pass and then the transport claimed to be
  playing for ever, its playhead parked on the end: the source had no `onended`.
- A Stop pressed while an armed clip was rendering was undone: the render's continuation
  started the clip again once it finished.

Why: each await (the context waking, the wasm render) could be overtaken by another
transport command, and nothing after it checked.

(the rest: `git show c1e37872` in Freally MIDI Master's history)

### Freally MIDI Master: Fix: in the web app the file explorer stored an object where a sample's role goes (Gemini's review, B-33, its first half)

`6b9d60b5` in Freally MIDI Master's history, 2026-12-04

What broke: selecting an audio file in the web app's explorer asks classify_file for the
sample's role (kick, snare, and so on), and state/explorer.ts stores the answer as a
SampleRole or null. The tab answered { kind: 'audio' } (or 'midi' or 'other'), so the
explorer held an object that is none of the roles.

Why: the tab's file layer answered a different question (what kind of file) than the
plugin's (what role the sample plays), under the same command.

How: the tab answers null, the plugin's own answer for "not sure": a tab has no
classifier, since the plugin's measures the audio and a tab cannot reach it. The test
asks for a .wav, a .mid and a .txt and gets null each time; watched red. B-33's other
half (explorer_midi_audition answers the split and renders nothing) is still open.

### Freally MIDI Master: Fix: dragging a clip's fade pushed an undo step and saved the session on every pixel (Gemini's review, B-36)

`fd4a3e33` in Freally MIDI Master's history, 2026-12-04

What broke: in Song mode, each pointermove of a clip's fade handle (its length or its
curve) called useSong.setFade, which goes through apply(): an undo entry, an arm_song
re-arm and a session save. A one-second drag was some sixty undo steps (Ctrl+Z walked
back through the drag a pixel at a time) and sixty saves.

Why: the handle set the fade on move; nothing distinguished showing a fade from setting
it.

How: the clip holds the fade being dragged in its own state. The wedge and the handles
draw from it while the pointer moves, and the fade is set once, with what was shown,
where the pointer lets go; a cancelled pointer lets it go unset. A key's nudge still
sets at once, since each press is one deliberate step. The test hovers a clip, drags
its fade-in handle ten moves (with a stand-in for pointer capture, which jsdom lacks):
nothing is set during the drag and one setFade lands at release, at 8 beats; before the
fix it was set ten times.

### Freally MIDI Master: Fix: the type check failed on the phone page's new test, which imports jsdom (follows 9750b839)

`0d53b08a` in Freally MIDI Master's history, 2026-12-04

What broke: `tsc --noEmit` (the type-check gate) failed on src/lib/mixsirPage.test.ts:
"Could not find a declaration file for module 'jsdom'", and its beforeParse callback's
window was an implicit any.

Why: 9750b839 added the first test here that builds its own JSDOM, and jsdom ships no
types; @types/jsdom is not a dependency (vitest's jsdom environment needs none).

How: src/lib/jsdom.d.ts declares exactly the part of jsdom's API that test calls (the
JSDOM constructor, its four options, and `window`), rather than adding a dependency for
one test. tsc is clean again.

### Freally MIDI Master: Fix: the phone said the desk was working until it was reloaded (Gemini's review, B-23)

`01208b29` in Freally MIDI Master's history, 2026-12-04

What broke: on MixSir's phone page, Generate, Arrange and the rerolls set `working`, which
disables the remote and shows "The desk is working… the mix below still plays." Only the
page's first load() ever cleared it, so after any of those taps the phone stayed in that
state, with its remote disabled and the new take never fetched, until the producer
reloaded the page.

Why: act() sent the ask and never looked at the desk again.

How: when an ask started work, the page asks /state.json once a second, and only while
it waits, until the take changes (then it loads the new take, which clears the flag and
fetches the stems) or two minutes pass (then it stops saying the desk is working). An ask
that never reached the desk clears the flag at once. The page test taps Generate on a desk
that has the new take a moment later: the phone says it is working, then stops; before
the fix it still said so 2.5 s later.

### Freally MIDI Master: Fix: "Erase and leave" on the phone kept the stems and said there was nothing to erase (Gemini's review, B-24)

`9750b839` in Freally MIDI Master's history, 2026-12-04

What broke: on MixSir's phone page, "Erase and leave" is meant to take everything this
session kept off the phone. Every read and write opened a new IndexedDB connection and
none was ever closed, so deleteDatabase found the database still in use: the delete was
blocked, the unreleased stems stayed on the phone, and the page said "This phone had
nothing stored to erase."

Why: db() opened a fresh connection per transaction and nothing held on to it to close.

How: the page holds one connection, closes it when another request wants the database
gone (onversionchange), and erase() lets it go itself before deleting. A refused open is
not kept, so private browsing still tries again next time.

The test is the page's first: src/lib/mixsirPage.test.ts runs link/src/mixsir.html in
jsdom with a stand-in for the network and for IndexedDB that behaves as browsers do (a
delete is blocked while a connection stays open, unless it closes when told). With the
desk out of reach, Erase and leave now says nothing from this session is left; before
the fix it said there had been nothing to erase.

### Freally MIDI Master: Fix: the intro's timers outlived it and could post the app a second quit (Gemini's review, B-15)

`b9937fc6` in Freally MIDI Master's history, 2026-12-04

What broke: the standalone's intro window quits its own message loop on WM_CLOSE (a skip,
or the page saying it finished) or WM_TIMER (the ready wait, or the intro's length plus
grace), but it never stopped READY_TIMER or DONE_TIMER. A timer still running fired
again whenever the thread's queue was pumped afterwards (letting the webview go does
that), and each firing posted another WM_QUIT; the app's own loop is the next to read
this thread's queue and could end on it. A second close (a skip, then the page's own
finish) did the same.

Why: the handler posted the quit and left the timers, and nothing after the loop took a
stray quit back.

How: WM_CLOSE | WM_TIMER kills both timers before it hides the window and posts the quit,
and run() takes back any WM_QUIT still queued after DestroyWindow. The test runs a window
on the intro's own procedure with a 1 ms DONE_TIMER, posts WM_CLOSE, runs the loop to its
quit, then pumps the queue for 100 ms as letting the webview go does, counting quits: six
before the fix, none after. Its own window class, since a class is registered once per
process and the existing window test makes the intro's.

### Freally MIDI Master: Fix: a guest that missed a peer leaving showed two people in one seat (Gemini's review, B-27)

`e09e9721` in Freally MIDI Master's history, 2026-12-04

What broke: in a collaboration room, a guest that missed the admitter's PeerLeft for a
peer still had that peer in their seat. When the admitter gave the seat to someone new,
Room::seat called `self.seats.place(..)`, which refused (SeatTaken), and the refusal was
thrown away with `let _`. The newcomer went onto the roster anyway, so on that guest's
machine the seat chart named the old peer and the roster listed both in one seat.

Why: only the admitter seats people, so a seat it hands out is empty by definition, but
the guest trusted its own stale chart over the admitter's word.

How: before seating a newcomer from the admitter's PeerJoined, a different peer still in
that seat is let go exactly as the lost PeerLeft would have done (release, reason
Dropped: the connection having gone is the most this machine can say). Never this
machine itself, which would end its room on a guess. The test seats Kai on a guest's
list, then has the admitter give Kai's seat to a newcomer without the PeerLeft: the seat
names the newcomer, Kai is off the list, one person per seat. Watched red.

### Freally MIDI Master: Fix: with no shelf name saved, every bridge call read the preferences file again (Gemini's review, B-6)

`e785c23e` in Freally MIDI Master's history, 2026-12-04

What broke: handle::current() is asked on every bridge call (the shelf name gates
generation). While no name was saved it found nothing in memory, read
collab-prefs.json, found nothing there either, and remembered nothing about having
looked, so the next call read the file again: a disk read per bridge call for every
producer who had not named their shelf yet. (B-6's other half, the name lost at launch,
was fixed in fc2d8841.)

Why: "nothing in memory" and "never looked" were the same state.

How: a `looked` flag; the disk is read once a session. A name typed (set) or adopted
from the settings pane is held in memory, so nothing is missed. current() now hands its
stores to current_from, so a test can count the reads: three asks, one read, and a name
held later is still what is answered. Watched red (three reads).

### Freally MIDI Master: Fix: a repeated key press from the page could leave a note ringing, and silencing a part left its take's notes open (Gemini's review, B-9)

`faa91f1c` in Freally MIDI Master's history, 2026-12-04

What broke: two things in how the plugin plays the page's notes (the on-screen keyboard
and the typing row).
- A note-on for a key the page still held overwrote that key's record without ending
  what the first press started. With chord mode on and the scale moved in between, the
  release ended the second chord, and the first chord's third rang on until the plugin
  was reloaded.
- AllOff for one part silenced its voices and forgot its presses, but left the take's
  open notes on that part open, so each was written into the clip running to the end of
  the recording.

Why: the page path never had play_in's "a second press without a release ends the
first", and only the panic button closed the take's notes; AllOff did not.

How: a page press calls release_in(note) first, as a controller's does; AllOff closes
that part's open notes (new Recorder::close_part) before forgetting its presses. The
page's notes moved out of render_instrument into play_the_page, so a test can drive them
without a host's buffer. Tests: press C in C major, move to C minor, press and release C
again: no voice held; record a note on two parts, silence one: one note still open.
Both watched red.

### Freally MIDI Master: Fix: the standalone set its log variable after the intro had started threads (Gemini's review, B-16)

`944abbd1` in Freally MIDI Master's history, 2026-12-04

What broke: the standalone's main played the intro (which starts threads and a WebView2
webview) and only then called log_to_a_file_since_there_is_no_console, which sets NIH_LOG
with std::env::set_var. set_var is only sound while the process has one thread: another
thread reading the environment at the same moment is undefined behaviour on some
platforms, and Rust 2024 marks it unsafe for that reason.

Why: the intro was put first in main (2026-11-18) and the log call stayed below it.

How: the log call moves above the intro, after the two calls that must come first
(DPI awareness and the hardware-fault reporter, neither of which starts a thread). A
test in lib.rs reads main from the source and pins the order; watched red.

### Freally MIDI Master: Fix: a phone that fell behind ended its live stream for good (Gemini's review, B-22)

`6dcb0aed` in Freally MIDI Master's history, 2026-12-04

What broke: MixSir's live stream to a phone stopped for the rest of the session the first
time the phone could not keep up. The plugin's socket to the sidecar is non-blocking once
the handshake is done, so a full socket answers a send with "would block"; send_audio
turned that into an error, collab::send_audio into false, and the tap's pump stops on the
first false, taking it for the sidecar gone.

Why: every send error was read as a lost connection, including the one that only means
"not now".

How: send_audio flushes first and, while the socket is still backed up, drops this block
(live audio a moment late is worth less than the next block); a send that would block
leaves its frame queued for the next turn to finish. Neither is a failure, and at most
one block ever waits, so nothing piles up in memory. The test answers the upgrade, then
reads nothing while 32 MB are sent: before the fix the third block failed with os error
10035, now every block is taken or dropped.

### Freally MIDI Master: Fix: a guest whose clock ran a second ahead had its reply refused as stale (Gemini's review, B-21)

`7b08c3a6` in Freally MIDI Master's history, 2026-12-04

What broke: joining a room, the guest's reply code is stamped on the guest's machine and
checked on the host's. AnswerCode::is_expired refused any stamp past the host's `now`, so
a guest whose clock ran even a second ahead was told the reply was expired the moment it
was pasted. The invite had the opposite fault: no bound at all on a stamp from the
future, so a code from a clock far ahead stayed good for ten minutes plus however far
ahead it claimed.

Why: two machines' clocks never agree to the millisecond, and neither check allowed for
it the same way.

How: CLOCK_SKEW_MS (60 s) on both codes. A stamp up to a minute ahead is believed; one
further ahead is broken rather than fresh. The answer's old test had pinned the strict
rule; it now pins a second ahead as fine and a minute and a millisecond as broken, and
the invite's test pins its new bound. Both watched red.

### Freally MIDI Master: Fix: a MIDI-learn signal could be lost between the audio thread's two stores, and a page could overflow the drain (Gemini's review, B-12)

`dfcad866` in Freally MIDI Master's history, 2026-12-04

What broke: Triggers::push, on the audio thread, published the new count before it stored
the signal in its slot. A poll from the editor landing between the two read the slot's
old word, skipped it as lapped, and moved its `at` past it, so the signal (a knob turn or
a pad press being learned) was lost and not counted as dropped. And drain trusted the
`since` the page hands back: one at the end of the u64 range overflowed `from + 1`, a
panic on the editor thread, and the plugin is built with panic = "abort".

Why: a fetch_add before the store, where one writer needs the opposite order; and no
early return for "nothing new".

How: push reads the count, stores the slot, and only then publishes the count (one
writer, so no fetch_add). drain returns at once when `since >= written`. Tests: a
two-thread test sends 2,000,000 signals without ever lapping the reader and counts what
arrives: 714 were lost before the fix, none after; drain(u64::MAX) returns nothing.

### Freally MIDI Master: Fix: the host's change flag never said anything, and a meter of 256 became a bar of no beats (Gemini's review, B-8)

`a6c1ff6c` in Freally MIDI Master's history, 2026-12-04

What broke: HostSession::observe computed `changed` on the old session and then replaced
the whole session with the new one, whose own `changed` was always false; the flag that
was meant to say "the host's tempo or meter just moved" never said it. And a host meter
was narrowed with `as u8`, so a numerator or denominator of 256 wrapped to 0: a bar of no
beats handed to everything that divides by it.

Why: the assignment `*self = next` came after the flag was set, and the cast did not ask
whether the number fit.

How: the flag is carried into the new value (`Self { changed, ..next }`), and a meter that
does not fit a u8 is not believed: the last one stands, as it does for a tempo the host
stops reporting. observe now hands the transport's values to observe_reported, which a
test can call (a Transport cannot be built outside a host). Tests: a tempo or meter
change is said for one observation only; a meter of 256/512 keeps the last one. Both
watched red. Nothing reads changed() today; it now tells the truth for whatever does.

### Freally MIDI Master: Fix: a piano-roll note released while audio was off rang again when audio came back (Gemini's review, B-10)

`fff3c6a9` in Freally MIDI Master's history, 2026-12-04

What broke: pressing a key in the piano roll's gutter, switching the plugin's audio off,
then letting go lost the release. The voice stayed held, and when audio was switched
back on the note sounded again with nobody touching anything.

Why: audition() returned on `!audio_enabled()` before it looked at what it was asked,
so the PitchOff that ends a gutter press was thrown away with the sounds.

How: the PitchOff arm comes first, before the audio switch: a release is not a sound.
To test it, the plugin's construction is split from its crash hooks
(FreallyMidiMaster::built, called by Default after installing them), since the hooks are
process-wide and a test binary must not take them on. The test builds the plugin,
presses a pitch, turns audio off, releases, turns audio back on and finds no voice held;
watched red before the fix.

### Freally MIDI Master: Fix: a key held across a channel-filter change rang until the plugin was reloaded (Gemini's review, B-11)

`2db219ce` in Freally MIDI Master's history, 2026-12-04

What broke: with MIDI input filtered to one channel, a producer who held a key and moved
the filter to another channel left that note ringing. Its note-off (or a velocity-0
note-on, which most controllers send instead) arrived on a channel the filter now
refused and was dropped before it could release anything; the voice sounded until the
plugin was reloaded.

Why: play_in checked `settings.accepts(channel)` before every note event, releases
included, so the filter's current value decided whether a press made under the old one
could ever end.

How: a held press keeps the channel it came in on (HeldNotes::press_from; the screen's
presses have none). A release asks HeldNotes::ended_by: an accepted channel ends the key
as before, and a refused channel ends only the key that same channel pressed, never one
held on the accepted channel or on screen. The velocity-0 note-on is now read as a
release before the filter, through the same check. Tests in midi_in.rs: the note held
across the change is ended (watched red against the old rule), and a refused channel
ends nothing it did not press. B-11's other half, sample-accurate input timing, stays
open.

### Freally MIDI Master: Fix: a press on the style list's scrollbar closed it and chose the top match (Gemini's review, B-35)

`95ab4dd6` in Freally MIDI Master's history, 2026-12-04

What broke: in the roster combobox, pressing the open list's scrollbar to scroll it blurred
the box. The blur committed the top match of what was typed and closed the list under the
pointer, so a long list could not be scrolled with its scrollbar while typing.

Why: the list is portalled into document.body. Its rows already call preventDefault on
mousedown, which keeps the focus in the box, but a scrollbar is no row, so the browser's
default moved the focus away.

How: the list itself prevents the default of any press on it, so the box keeps the focus
wherever the list is pressed. The finding's other half (the mousedown effect has no
dependency list) is disputed in its verdict: it is on purpose, since commit closes over the
typed text, and it binds only while the list is open. Combo.test.tsx presses the list
off its rows, blurs the box when the browser would, and checks the list is still open and
nothing chosen; watched red before the fix.

### Freally MIDI Master: Fix: the host poll ran for ever in the web app and the standalone (Gemini's review, O-8)

`330e2f57` in Freally MIDI Master's history, 2026-12-04

What broke: App.tsx polled refreshHost every 500 ms in every shell, for the life of the
page. In a browser tab, which has no host at all, it woke the wasm module twice a second
to read a fixed answer; in the standalone, which has no DAW, it read a tempo nothing
changes (and refreshHost already leaves `playing` alone there). It broke the owner's
"nothing moves while idle" rule (2026-11-22).

Why: the poll exists for a plugin inside a DAW, whose tempo and transport change without
telling anyone, but nothing limited it to that shell.

How: the poll moves to state/hostPoll.ts (watchHost). A tab never asks. The plugin asks
once at once, as before, and keeps the timer only until playback_status says it is the
standalone (it follows the session store, so the timer stops the moment that answer
lands). A DAW keeps it running. hostPoll.test.ts counts host_session asks and live timers
in each shell; the tab and standalone cases were watched red against the old poll.

### Freally MIDI Master: Fix: the shelf's name was lost at every launch for a producer who never opened Collaboration (Gemini's review, B-6)

`fc2d8841` in Freally MIDI Master's history, 2026-12-04

What broke: handle::from_disk read the handle through collab::prefs_get.
That reader answers null for a preferences file holding nothing but a
handle, deliberately: the collaboration card's first-run questions are still
unasked then. But that is exactly the file handle::save writes for a producer
who never opened Collaboration. So their handle read as absent at every
launch, the name card came back, and while it was missing every bridge call
read the file again.

The fix: the handle is read from the file as stored (collab::prefs_stored).
The card keeps its rule, now its own function (collab::as_answered), so both
readers say what they mean.

Test: handle's a_file_holding_only_the_handle_still_names_it, watched red
(None) first. Green with it: the handle tests (11), the collab tests (20),
clippy -D warnings. ⚠ Still open from the same finding: while no handle
exists at all, current() reads the disk on each bridge call (before the
name card is answered).

### Freally MIDI Master: Fix: the web app's chips ignored a pinned mood or base genre (Gemini's review, B-31)

`c9478167` in Freally MIDI Master's history, 2026-12-04

What broke: loadDefaults asked session_defaults with the style alone. The
plugin resolves the pinned mood and base from its own saved session
(refreshChips saves before it reads), but the web app has no saved session
to read: its session_defaults resolves both from the arguments. So in a tab,
pinning a mood or a base genre left the tempo, range and mood chips on the
authored model, naming a tempo the generator was not going to use.

The fix: the read sends the pinned mood and base with the style. The plugin
ignores the two extra fields.

Tests: session.test.ts's two re-read tests now assert that the pin they
changed travels with the read. Both were watched red on the old code (it
sent the style alone), and the whole file passes (172).

### Freally MIDI Master: Fix: the MIDI-learn watcher ran a 30 Hz timer for ever with nothing bound (Gemini's review, O-9; nothing moves while idle)

`124778a8` in Freally MIDI Master's history, 2026-12-04

What broke: watchMidiSignals is mounted for the life of the page, and when
nothing was bound and no control was being learned its tick rescheduled
itself every 33 ms anyway, only to find there was nothing to do. Its own
comment promised zero Hz. That is a timer waking the CPU 30 times a second
in every idle plugin window, against the owner's rule that nothing moves
while idle.

The fix: the loop runs only while it is wanted. A tick that finds nothing
wanted stops instead of rescheduling, and a store subscription starts it
again when a binding or a learn appears. A running flag keeps it to one
loop at a time (a poll in flight changes the store too).

Test: midiLearn.watch.test.ts, watched red first (one timer running while
idle): no timer and no poll while idle; it polls once a learn starts and
stops when the learn ends.

### Freally MIDI Master: Format the eighteen files the 12-01 rename left past prettier's width

`10ddb89b` in Freally MIDI Master's history, 2026-12-04

rename of 2026-12-01 lengthened (f830789d formatted ten of them). Formatting
only.

### Freally MIDI Master: Gates: the product-names gate reads the picture crate, and the private-docs gate's list is publish.py's again

`52f932c5` in Freally MIDI Master's history, 2026-12-04

- check-product-names did not read picture/, the window-picture crate the
  workspace took with shared-v34, so its own test (every crate read) failed;
- check-no-private-docs's EXCLUDED lacked demos/*, which publish.py leaves out
  since the demo videos that showed a real name came off the site.

### Freally MIDI Master: Kits: the cursor kit (ae6e8fc4d6f8) and the intro kit's core (ef1fd710ddb1) synced from Freally Bugs

`b36e35b6` in Freally MIDI Master's history, 2026-12-04

changed here: Freally Bugs had moved both kits on (the cursor kit from
035d0c667378). Synced with each kit's own sync-kit.mjs, never edited.

### Freally MIDI Master: npm audit: cross-spawn 7.1.2 (GHSA-ghv9-86vm-4v8m critical, GHSA-m6qr-m48x-3xhh high), and the picomatch allowance out now nothing reports it

`15c9ed65` in Freally MIDI Master's history, 2026-12-04

cross-spawn 7.0.6 (command and argument injection on Windows when spawning
batch files), which reaches the tree only through eslint, a dev tool. 7.1.2 is
inside eslint's ^7.0.6 range and fixes both: a lockfile update.

The gate also named its one allowance, picomatch's GHSA-fc5q-39xc-vjpf (the
owner's, 2026-11-17), as no longer reported; it is taken out, so ALLOWED is
empty. The gate's test holds the filter with a test-local allowance and pins
that nothing is allowed today.

### Freally MIDI Master: Sampler: a reversed pad ends on the sample it reached, without a click (Gemini's review, B-13)

`a64c0292` in Freally MIDI Master's history, 2026-12-04

What broke: at the end of a pad's trim window the sampler holds one sample
while the de-click ramp runs (the window's last), and for a reversed pad the
last sample it reached is the window's first. It held the far end instead, so
a reversed trimmed or shaped pad jumped back up its whole ramp in its final
frames: an audible click.

The fix: the ending hold is voice.start for a reversed pad.

Test: a_reversed_pad_ends_on_the_sample_it_reached, watched red (it jumped
back to 0.599) first. Audio tests 94 green.

### Freally MIDI Master: Render: a trimmed clip bounces trimmed, as its .mid exports (Gemini's review, B-14)

`928bf021` in Freally MIDI Master's history, 2026-12-04

What broke: the MIDI export drops every note outside a clip's region
(Pattern::within_clip, TASK-041E), and the audio renders (to_stereo for drum
stems and drag-out, part_to_stereo for the melodic parts) played them all, so a
bounced stem and the same clip's .mid disagreed about what was in it.

The fix: both note loops skip a note outside the clip, as midi.rs does.

Test: a_trimmed_clip_renders_without_the_notes_outside_it, watched red (the
note outside was rendered) first.

### Freally MIDI Master: Voice: no zero-channel device, and no sample that is not a number in the mix (Gemini's review, B-25, B-26)

`c28abe0b` in Freally MIDI Master's history, 2026-12-04

What broke:
- B-25: config_at_48k took the F32 configuration with the fewest channels, so a
  driver offering zero won, and the microphone and speaker callbacks'
  chunks(0) panicked inside the OS's audio thread, ending the helper.
- B-26: a peer's decoded voice was summed and then clamped, and NaN.clamp(-1, 1)
  is NaN: one bad decode poisoned the echo canceller and the speakers for the
  rest of the room.

The fix: fewest_channels takes only configurations with at least one channel;
mix_in adds only finite samples and finish turns anything not finite into
silence before the clamp.

Tests: a_configuration_with_no_channels_is_never_chosen and
a_decoded_sample_that_is_not_a_number_is_silence, written with the helpers
they test (red: absent). Link 535 green.

### Freally MIDI Master: Audition gain and seek: a value that is not a number is no change (Gemini's review, B-17)

`e10085d1` in Freally MIDI Master's history, 2026-12-04

What broke: Preview::set_gain_db and Shared::request_seek clamped what the
page sent, and NaN.clamp(..) is NaN: the audio thread multiplied the audition
by a NaN gain, or moved the playhead to a NaN position.

The fix: a non-finite value is ignored before the clamp in both.

Tests: a_gain_that_is_not_a_number_is_ignored and
a_seek_that_is_not_a_number_is_ignored, both watched red first.

### Freally MIDI Master: MixSir's pump ends with the plugin and is waited for (Gemini's review, B-3, critical, the endless part)

`63db8d7a` in Freally MIDI Master's history, 2026-12-04

What broke: tap::start_pump's thread ships the desk's audio to a paired phone.
When the last plugin instance went with a phone's stream still wanted, no audio
arrived any more, the pump drained nothing and went round every 20 ms for good:
plugin code still running after the host unloaded the library, which is a
0xc0000005 in the host. Nothing ever told it to stop or waited for it.

The fix: the pump's handle is kept and a stop flag checked each turn;
collab::let_go_of_the_sidecar (the last instance going) calls stop_pump, which
sets it and joins the thread (20 ms at most), after the link's lock is let go.

Left of B-3, recorded for the next pass: the finite workers (a file decode, a
dialog, a scan, an export) are still detached; each ends on its own, but one
running at the moment of unload is the same crash. Its fix is one registry of
their handles joined on the last instance going. (The presence thread, the
other unbounded one, went with the buddy list.)

Test: the_pump_ends_when_the_plugin_lets_go, red first (no way to stop it).

### Freally MIDI Master: MixSir: served by a bounded server of its own, not tiny_http (Gemini's review, S-13)

`3ea1702a` in Freally MIDI Master's history, 2026-12-04

What was open: MixSir is the one listener on the LAN, reachable by anybody on
the same Wi-Fi without a token. tiny_http read the request line and headers
with no limit, started a thread per connection with no cap, took a `chunked`
body past the length check, and read whatever body a request declared when the
request was let go, so a request MixSir did not want could only be
mem::forget-ed, its socket and thread left with whoever sent it.

(the rest: `git show 3ea1702a` in Freally MIDI Master's history)

### Freally MIDI Master: Engine and library: songs, imports and renders bounded where they were not (Gemini's review, S-23 and S-24, the rest)

`cc8f7729` in Freally MIDI Master's history, 2026-12-04

What was open:
- check_song bounded sections, bars, ticks and the notes the sections play,
  but not a section's markers (each a meta event in the file: millions, or one
  the size of a book) nor the clips no section plays (kept, armed and saved
  with the song, never counted);
- smf_to_song scanned every note for every block and split each block with
  notes into its own section, with no bound on how many: a small file of notes
  spread far apart kept the importing thread busy as long as it liked, to make
  a song check_song then refused (past 64 sections);
- the library's renderers sized buffers from a time with no upper bound: the
  sampler took a finite but absurd time (a note at a billion seconds) to
  terabytes, and the audition's `as usize` saturated an infinite one to
  usize::MAX. Either allocation aborts the host.

(the rest: `git show cc8f7729` in Freally MIDI Master's history)

### Freally MIDI Master: Room: a session snapshot is taken only from the owner's seat (Gemini's review, S-15, the rest)

`2e97b5d5` in Freally MIDI Master's history, 2026-12-04

What was open: any seated guest could send a SessionSnapshot and overwrite
the room's whole session on every machine that took it, the owner's included
(5cecf9bf had only refused a clock past any real room's). A snapshot is the
reply to a resync, and the admitter keeps the session every joiner is given.

The fix: a snapshot is applied only when it comes from the occupant of the
owner's seat (frame()'s from_admitter). Nothing in the product sends a resync
yet; a machine that one day asks a guest to resync records whom it asked and
takes that one's too (said where the rule is).

Tests: a_snapshot_is_taken_only_from_the_owners_seat, watched red (the owner
took a guest's) first; the strip test now hears its leaky snapshot from the
owner, the path that stays.

### Freally MIDI Master: Room: a guest-to-guest re-dial that fails is said, not dialled again (Gemini's review, B-4, critical)

`6f1c0531` in Freally MIDI Master's history, 2026-12-04

What broke: when a lower-seat guest's link to another guest dropped, the room
asked for a re-dial (RoomAction::Negotiate). If the transport refused that at
once, Live::perform reported it as a lost link, and a lost guest link asked
for another re-dial, which went back on the same queue: the sidecar's only
thread spun on it for good, at full CPU, with every room on it frozen.

The fix: link_lost tells a link that drops from one that was already lost (the
re-dial failing); the second gets a diagnosis (FMM-C20's sentence: no direct
path) and no new negotiation. The seat stays, as a mesh link is not a
departure. A dropped guest link is re-dialled once, as before.

Test: a_failed_re_dial_is_said_and_not_dialled_again, watched red (it dialled
again) first.

### Freally MIDI Master: Preferences: a long export-name template is cut between characters, never inside one (Gemini's review, B-1, critical)

`c32b0dcf` in Freally MIDI Master's history, 2026-12-04

What broke: Export::clamped called String::truncate(256) on a byte count. A
template longer than 256 bytes whose 256th byte falls inside a multi-byte
character (86 CJK characters do it) panicked on load or save, and a release
build turns a panic into an abort of the producer's DAW.

The fix: cut at the last character boundary at or before 256 bytes.

Test: a_long_template_is_cut_between_characters, watched panicking at
prefs.rs:280 first.

### Freally MIDI Master: WebView: the page says what it may load, and the webview stays on it (Gemini's review, S-11)

`66dc430f` in Freally MIDI Master's history, 2026-12-04

What was open: the plugin's page was served with no Content-Security-Policy,
and the webview would navigate anywhere (a link, a file dropped on the window,
a script setting location), or open a new window. The bridge already refused
any other origin (from_the_page), so this is hardening: a script that got onto
the page could still pull more in or send what it read away, and another
document could still be put where the bridge answers.

The fix:
- every file the editor and the intro serve carries PAGE_POLICY: its own
  origin ('self' and freally:, for WebKit's custom scheme) for scripts,
  fetches, fonts and media; data:/blob: images (the CSS grain, a room's video
  frames); inline styles (React's style attributes) but no inline script and
  no eval (the build emits neither); no object, base, form or frame.
- nih_plug_webview's configure: with a custom scheme, a navigation is allowed
  only to that scheme's page (`<scheme>://localhost` or
  `http(s)://<scheme>.localhost`, the host ending where the authority does) or
  about:blank, and no new window is ever opened. FREALLY_TRACE_EDITOR still
  traces, now saying which navigations were refused.

(the rest: `git show 66dc430f` in Freally MIDI Master's history)

### Freally MIDI Master: Tests: the type-check red the roster page's removal left, and the names test's timeout under load

`b8430ed9` in Freally MIDI Master's history, 2026-12-04

imported and no longer used since f9eb61b1 took the roster page out), which
is ci:local's typecheck gate red.

models and took 5.9 s on a loaded machine, past vitest's 5 s default, so it
failed with nothing wrong; it now has the 120 s its sibling already had.
Both files reformatted by prettier.

### Freally MIDI Master: Bass: a cell shape with no readable degree is no shape (Gemini's review, B-2, critical)

`1d0110d2` in Freally MIDI Master's history, 2026-12-04

What broke: a style (or a style override from the page) with
`"cellShapes": [[]]`, or a shape whose every degree is unreadable, kept an
empty shape; the generator picked it and indexed `cell[0]`, a panic, which a
release build turns into an abort of the producer's DAW.

The fix: empty shapes are dropped when the cells are read.

Test: an_empty_or_unreadable_cell_shape_is_no_shape, watched panicking at
bass.rs:388 first.

### Freally MIDI Master: Library doctor: containment asks the network question first and never reads a `..` as inside; a kit takes only a fix inside a chosen folder (Gemini's review, S-8, the rest)

`d98d243f` in Freally MIDI Master's history, 2026-12-04

What broke:
- explorer::same_or_inside (behind the doctor's chosen_holds and the
  explorer's containment) canonicalised both paths before asking whether
  either was a network path, and on Windows canonicalising a UNC path is an
  SMB session that hands over the producer's credentials;
- when a path could not be canonicalised because it did not exist, it fell
  back to comparing words, so `<chosen>/../not-there` read as inside;
- doctor::apply rewrote kits and presets to whatever `found` path each fix
  from the page named, inside a chosen folder or not.

The fix: refuse_remote on both sides before any canonicalisation; the word
comparison refuses any `..`; apply holds each kit/preset fix to a chosen
folder (files_moved) and says which it refused, as roots_after already did
for library folders.

Tests: a_folder_the_dialog_did_not_choose_is_refused (two new cases: `..` to
nowhere, and a share) and a_fix_outside_a_chosen_folder_is_not_applied, both
watched red against the old code first.

### Freally MIDI Master: One-shots: an undo puts back only a file a pad has held, or one inside the library (Gemini's review, S-6)

`2acf1550` in Freally MIDI Master's history, 2026-12-04

What broke: one_shot_set_all (how one undo step puts a whole kit back) took
every path the page sent and decoded it. A script in the page could read any
audio file on the disk onto a pad, and from there into a waveform or a user
model's folder, when single-pad assignment asks the library first.

Why it was not simply the library: an undo restores whatever was on the pads,
and a pad's file is often one the Open dialog picked outside the library.

The fix: every file that lands on a pad is remembered where every load lands
(oneshot::apply, and restore for the project's own paths), and set_all takes
a path only if a pad has held it or the library holds it; any other is
refused by name and never read. The import that restores a file's sounds
resolves its paths by name inside the producer's own folders, so it passes
them through, with the reason written there.

Test: an_undo_takes_only_a_path_a_pad_has_held_or_the_library_holds, watched
red (no guard) first.

### Freally Takelight: Pitch graph: still while silent and while off screen (Gemini's review, O-3, the graph's part)

`571e9fa` in Freally Takelight's history, 2026-12-04

The graph drew its whole canvas on every 30 Hz meter read, in silence too, and kept its subscription while scrolled off screen (unlike the cards, which use useOnScreen). It now subscribes only while on screen, and a graph with no voice in it is drawn once and then left still until the voice, the size or the theme changes: the fleet's rule, nothing moves while idle. PitchGraph.test.tsx: 30 silent reads drew 30 times (watched failing), now once; a voice arriving draws again. Not done here: the live card canvases (Graph.tsx) still repaint every read in silence; skipping them needs each card's notion of an unchanged read.

### Freally Takelight: Saturation: the tube curve takes its resting point once a block, not tanh of a constant per oversampled sample (Gemini's review, O-2)

`05835e7` in Freally Takelight's history, 2026-12-04

tube(x) computed TUBE_BIAS.tanh() and 1 - rest^2 on every 4x-oversampled sample: about 384,000 redundant tanh calls a second at 48 kHz stereo. tube_rest() is taken once per block (and once per picture point) and passed in; the arithmetic is the same, so the output is bit for bit what it was (the crate's tests and golden renders unchanged). The per-sample divisions by drive the review also named stay: hoisting them as a reciprocal would change the output in its last bits, for little gain next to tanh. the_tube_curve_takes_its_resting_point_once_a_block pins it (watched failing).

### Freally Takelight: Oversampler: down() reads its channel's block in place instead of copying 1 KB per call (Gemini's review, O-1)

`fc47ead` in Freally Takelight's history, 2026-12-04

Every oversampled module (Saturation, Exciter, the EQs, the compressors) called down() per channel per 32-frame sub-block, and it copied the channel's [f64; 512] buffer onto the stack first: about 3 MB/s per module at 48 kHz, 12 MB/s at 192 kHz. A split borrow reads it in place. down_reads_its_block_in_place pins it (watched failing); the crate's 214 tests and its golden renders are unchanged.

### Freally Takelight: Release on a Mac: the AU validated is the one just built (Gemini's review, B-6)

`1552048` in Freally Takelight's history, 2026-12-04

What broke: macOS finds an Audio Unit only where it is installed, so
validate-plugin.mjs validated ~/Library/Audio/Plug-Ins/Components'
copy. The release built new bundles (plugin:bundle writes only
target/bundled) and validated whatever was installed before: it failed
on a Mac with no AU installed, or validated an older build and shipped
the new one unvalidated.

The fix:
- validate-plugin refuses an installed AU that is not this build:
  sameAu() holds its Info.plist and every file under Contents/MacOS to
  the bundle's, byte for byte (SHA-256).
- release-local, on a Mac, runs plugin:install (it bundles the built
  library and installs it, no second build) before plugin:validate:au.

Tests, watched failing first: sameAu tells a matching install from an
older binary, another Info.plist and a missing one; the release's
validators install before the AU check on a Mac (and not elsewhere).
Scripts tests: 17 of 17. Nothing here ran on a Mac (none is owned).

### Freally Takelight: The agreement's tests follow its version: the renderer test reads it from EULA.md, and the recorded bridge contract is recorded again (Agreement version 3, the AGPL's)

`c2c4be4` in Freally Takelight's history, 2026-12-04

### Freally Takelight: Rack: a slot's reply keeps its other controls where they are being set (Gemini's review, B-7)

`ae16ad7` in Freally Takelight's history, 2026-12-04

What broke: dragging an EQ node sets the band's frequency and gain on
the same move (and a double-click resets frequency, gain and Q
together). The first reply is the whole slot, still holding the other
controls' values from before the drag, and putSlot replaced the slot
keeping only the replying control's waiting value: the gain snapped
back mid-drag. Character and bypass replies did the same to any knob of
the slot still on its way.

The fix: putSlot lays every control of that slot still on its way over
the reply, as showRack already did for a whole rack.

Test, watched failing first (rack.test.ts): with the plugin's replies
held by hand, frequency and gain are set together, the frequency's
reply lands with the old gain, and the gain shown stays where it is
being set (it showed 0 instead of 6). The editor's lib and rack tests:
93 of 93.

### Freally Takelight: Module card: a module swapped in place shows its first band, not the old module's (Gemini's review, B-8)

`7e44fbf` in Freally Takelight's history, 2026-12-04

What broke: a card is keyed by its slot, so when a chain load, a preset
load, a compare or an undo swapped a module in place, React kept the
card's band state from the old module. A Saturation (band 0) turned into
a Parametric EQ showed none of its band controls until a band tab was
clicked; a Parametric EQ on band 3-8 turned into a Dynamic EQ (bands 1
and 2) did the same.

The fix: the band shown is the chosen one only if this module has it,
else its first band.

Test, watched failing first: ModuleCard.test.tsx renders a card with
Saturation in slot 3, swaps in a Parametric EQ in place, and finds every
band-1 control. The rack's tests: 52 of 52.

### Freally Takelight: Settings: Oversampling and "Tracking in new instances" now do what they say (Gemini's review, B-1)

`f7ba34f` in Freally Takelight's history, 2026-12-04

What broke: both preferences were saved to prefs.json and never used.
The PrefsSet handler ignored them, the graph spec had no oversampling,
no slot ever called Module::set_oversampling, and every new instance's
Tracking parameter started at Auto whatever Settings said.

The fix:
- takelight-chain: GraphSpec carries `oversampling` (None: automatic);
  Slot::prepare sets it on the module after the rate (an automatic
  factor follows the rate).
- plugin: HostFacts carries the preference; the plugin reads Settings
  once when it starts (the store it then hands the bridge), seeds the
  host's factor and starts the Tracking parameter where "Tracking in new
  instances" says (TakelightParams::starting; a project the host
  restores keeps its own). Every graph is prepared at the host's factor,
  and a PrefsSet that changes it updates the host and rebuilds the rack
  (RackLink::refresh).

(the rest: `git show f7ba34f` in Freally Takelight's history)

### Freally Takelight: Limiter: a wrapping sample position changes nothing, and the queue's head never passes its tail (Gemini's review, B-5)

`4de71a7` in Freally Takelight's history, 2026-12-04

What broke: the limiter's position counter wraps (about 6.2 hours at
192 kHz where usize is 32 bits). Its rings were indexed with
`(t + RING - w) % RING` and `(t + RING - d) % RING`, which overflowed
there: a panic in a debug build, and in a release build a wrapped `t`
let the monotonic queue's head chase past its tail, a loop that never
ends on the audio thread.

The fix: the rings are indexed with `t.wrapping_sub(k) & (RING - 1)`
(RING is a power of two, held by a compile-time assertion, so the index
follows `t` across its wrap), and the head advances only while it is not
the tail and the window has passed it (`t.wrapping_sub(oldest) >= w`).

Test, watched failing first ("attempt to add with overflow"):
a_wrapping_position_changes_nothing starts one limiter 2,500 frames
before the end of usize and one at 0, renders 6,000 frames of a loud
signal through both, and asserts the same output frame by frame.

### Freally Takelight: Reverbs: a damped top decays the same at 44.1, 96 and 192 kHz as at 48 kHz (Gemini's review, B-4)

`04e034e` in Freally Takelight's history, 2026-12-04

What broke: both reverbs' damping filters had their pole designed
against the running rate's Nyquist (the FDN's Jot pole) or kept as one
number at every rate (the plate). The same chain at 96 or 192 kHz kept
far more of its top and rang brighter and longer; at 44.1 kHz, a little
duller.

The fix: a pole is laid at 48 kHz, where the reverbs were voiced, and
moved to the running rate by pole_for_rate, which solves the one-pole's
gain at 8 kHz to match 48 kHz's (a quadratic whose roots are each
other's inverse; the stable one is kept, in f64). At 48 kHz it returns
the same pole, so nothing changes there. The FDN's line gain depends on
the line's length in seconds only and was already rate-free.

Tests, watched failing first (pole_for_rate did not exist):
- a_damped_top_decays_the_same_at_any_rate: the FDN's T60 at 2, 4 and
  8 kHz within 2 % of 48 kHz's at 44.1, 96 and 192 kHz (room and hall);
- a_pole_moved_to_another_rate_keeps_its_8_khz: the same pole at 48 kHz,
  a stable one elsewhere, the same 8 kHz gain within 1e-4;
- the_plate_damps_its_top_the_same_at_any_rate: the plate's filter
  answers 8 kHz as at 48 kHz.
Workspace tests: no failure; clippy clean.

### Freally Takelight: Exciter: both channels follow the frequency's glide together (Gemini's review, B-2)

`5bd9553` in Freally Takelight's history, 2026-12-04

What broke: while the Exciter's frequency glided, process() ran the
whole oversampled block of the left channel first, stepping the two
filters' coefficient ramps once per sample, so the right channel started
from where the glide had ended: a jump in its filters at every glide,
and the two sides of a stereo vocal no longer matched.

The fix: both channels are upsampled first; then, frame by frame over
the oversampler's blocks(), the ramps step once and each channel is
ticked at that step; then each is downsampled. Mono takes the left only,
as before. No allocation on the audio thread.

Test, watched failing first: both_channels_glide_together (the same
tone in both channels through a glide from 5 to 9 kHz comes out the same
in both). The DSP crate's 209 unit tests and its golden tests pass;
clippy clean.

### Freally Takelight: Doubler: a new doubler is its first character, tight, not wide (Gemini's review, B-3)

`51d6470` in Freally Takelight's history, 2026-12-04

What broke: the Doubler declares its characters as tight then wide, and
set_character(0) means tight, but Doubler::default() set tight: false,
so a doubler made without an explicit set_character(0) ran wide.

The fix: default() starts tight, as character 0 does.

Test, watched failing first: a_new_doubler_is_its_first_character (a
default doubler and one told character 0 render the same noise to the
sample). The DSP crate's 208 unit tests and its golden tests pass; the
chains set their character, so no golden moved.

### Freally Handscore: Hosting: the watchdog times the block waiting, never the quiet before it (Gemini's review, B-7)

`2b9fdab` in Freally Handscore's history, 2026-12-04

What broke: the hosted plugin's watchdog called the host process hung
when blocks were unanswered and nothing at all had come from it for the
watchdog's time (10 s). After ten seconds of a stopped or suspended
DAW, the first block written read as hung at once, and a healthy plugin
was killed as crashed. And with the plugin's window open, the state
polls' answers (every 2 s) kept the link "heard", so an audio thread
that had deadlocked was never caught.

The fix: the link stamps when the oldest unanswered block was written
(the first of a run) and when an audio answer last came; hung is blocks
unanswered and neither stamp within the watchdog's time. Control and
state answers no longer count as the audio half's life. The old
"heard" stamp and quiet() went with it (nothing else read them).

Test, watched failing first under the old rule:
the_watchdog_times_the_block_waiting_not_the_quiet_before_it (a block
after a rest longer than the watchdog is not hung; a block unanswered
past it is). The fake-host-process tests (a host that answers no block
is hung, one whose window poll is unanswered is not) still pass. Plugin
346 of 346, hosting 6 of 6; clippy clean.

### Freally Handscore: Plugin scan: each plugin and each blocked file is listed once, never doubled scan after scan (Gemini's review, B-8, in part)

`bb71b88` in Freally Handscore's history, 2026-12-04

A scan starts from the blocked list it had, and merge_index then added the kept list on top of it: a blocked plugin outside the folders walked doubled on every scan (32 entries after five), until plugins.json passed its 8 MiB cap and was thrown away whole, the producer's plugin folders with it. The merge keeps the scan's own entry for a file and adds a kept one only for a path the scan did not list. Not done: plugins of a folder the producer removed stay listed (the merge keeps what another instance found outside the folders walked, by design); pruning them needs the whole folder set, not the one walked. a_merge_lists_each_plugin_and_blocked_file_once, watched failing first; scan and hosting tests pass; clippy clean.

### Freally Handscore: Import jobs: a job is shown only its own progress, and a worker that ended is started again (Gemini's review, B-16, in part)

`d22a9a0` in Freally Handscore's history, 2026-12-04

Three gaps in the import's worker (jobs.rs):
- poll() showed the progress last written, whoever's it was: just after a start, the new job read as the previous one's 100 %. It shows a job only its own (the progress word carries its job).
- A worker that ended (a job that panicked, in a build that unwinds; release builds abort) was never started again: every job after it waited for good. spawn_once joins an ended worker and starts a new one.
- A worker thread that could not start left the job reading as running for good: the job is cancelled (idle) instead.
Not done: holding the mailbox, slot and wanted under one lock (the review's start/cancel interleavings).
Tests, watched failing first: a_job_is_shown_only_its_own_progress, a_worker_that_ended_is_started_again (the job never ended); plugin 344 of 344; clippy clean.

### Freally Handscore: History: Back and Forward keep the generations another instance recorded (Gemini's review, B-15)

`b4f207e` in Freally Handscore's history, 2026-12-04

History::record re-reads history.json before adding to it, but History::step wrote the whole file from what this instance had read: pressing Back or Forward in one track (or the standalone beside a DAW) erased every generation the other instances recorded since. step re-reads the file first too, the cursor held within it. a_step_keeps_another_instances_generations, watched failing first (2 left of 3); history tests pass; clippy clean.

### Freally Handscore: Lyrics: words still waiting to be saved are never written onto the next song (Gemini's review, B-19)

`61c8156` in Freally Handscore's history, 2026-12-04

The lyrics box saves typing after a 400 ms wait. When the song changed within that wait (Generate, Back or Forward, another song opened), its store subscriber saved the waiting words, but the plugin held the new song by then: the old song's words landed on the new one, and the box kept them. Another song now lets the waiting words go (they belonged to a song no longer loaded) and shows the new song's own; within one song the waiting words are saved as before. The cost: up to 400 ms of typing just before a song switch is not kept. src/components/Lyrics/LyricsBox.test.tsx (new), watched failing first (setLyrics was called with the old words); 125 of 125 with src/state; typecheck and lint clean.

### Freally Handscore: Recording polls: one question at a time, and a failed one ends the picking or recording it was for (Gemini's review, B-20)

`8f3d9a1` in Freally Handscore's history, 2026-12-04

recordPoll asked on a fixed 100 ms beat with no answer awaited, so a slow host's answers piled up and came back out of order; and a question that failed stopped the poll and told nobody, leaving the drum machine 'picking' or a take 'recording' for good. The next question is asked 100 ms after the last is answered (one in flight); a failure ends the poll and calls its owner's onLost: the sample picker stops picking, the drum take and the part recording stop, each saying why. src/state/recordPoll.test.ts (new), its first two tests watched failing first (10 questions in flight; nobody told); src/state 124 of 124; typecheck and lint clean.

### Freally Handscore: Import: a file over 128 bars is cut to 32 bars like any long file, not refused (Gemini's review, B-12)

`06f4224` in Freally Handscore's history, 2026-12-04

from_clips set the section to 32 bars and recorded how long the file was, but handed fill::place the clips whole; one longer than the longest a clip may be (128 bars: a four-minute song at 140 BPM is about 140) was refused, 'a clip is 140 bars'. Each clip is cut to the section's length in its own metre first (its bars, and the notes starting past the cut); the section played only that far anyway. a_file_over_128_bars_is_cut_to_32_too, watched failing first; core 321 + every integration test; clippy clean.

### Freally Handscore: Metronome: a count-in's click rings out with the switch off (Gemini's review, B-11)

`c2fa6c2` in Freally Handscore's history, 2026-12-04

With the metronome switched off a count-in still clicks, but each block that held no beat silenced the click: the block after a click started cut its 30 ms to a pop of 1 to 10 ms. metronome::silences(now, before) cuts a sounding click only when a calibration runs (its own clicks alone, as before) or on the block the switch is turned off (Click::silence's own word); the plugin keeps the block before's clicking. a_count_in_click_rings_out, watched failing first; plugin 341 of 341; clippy clean.

### Freally Handscore: Drums: a hit rings as long as its longest mic, so the room's tail is no longer cut at the close mic's end (Gemini's review, B-9)

`8dc12b9` in Freally Handscore's history, 2026-12-04

Voice::start took a hit's length from its Close mic alone. The Studio acoustic kit trims each mic on its own (the dry Close ends in 50 to 300 ms, the Overheads and the Room ring past a second), so the voice stopped as the close mic ended, cutting most of the room's tail with a click. The length is the longest mic's; a shorter one reads silence past its end (read() answers 0 there). A sample's trim now spans that whole length. a_hit_rings_as_long_as_its_longest_mic, watched failing first (the voice had stopped); plugin 340 of 340; clippy clean.

### Freally Handscore: Edits: an Add that is refused adds none of its notes (Gemini's review, B-14)

`ba96117` in Freally Handscore's history, 2026-12-04

Edit::Add pushed each note as it checked it, so good notes before a bad one were added and the edit then refused: the part half changed, unsorted (the sort comes after), and no step to undo (Edits keeps the step only on success). Every note is checked, and its id found with checked_add, before any is added. The refused-note test gains the case (good notes first, a bad one last: nothing changes), watched failing first; edit tests 11 of 11, core 320; clippy clean.

### Freally Handscore: MIDI export: End-of-Track is each track's last event, and no number takes five bytes (Gemini's review, B-13)

`df8f531` in Freally Handscore's history, 2026-12-04

Track::bytes put End-of-Track (FF 2F 00) at the loop's end before sorting, so a section marker past the loop or a note's end clamped one tick past it sorted after End-of-Track: a file DAWs cut short or refuse. It goes at the loop's end or the last event's tick, whichever is later. vlq() wrote values over 0x0FFF_FFFF in five bytes, past SMF 1.0's four: it clamps there (no delta of ours comes near it). end_of_track_is_the_tracks_last_event, watched failing first; core 320 + every integration test (the SMF goldens unchanged); clippy clean.

### Freally Handscore: Hands: a 65th key held keeps the split whole, never a shift past the 64-bit mask (Gemini's review, B-6)

`00f4c15` in Freally Handscore's history, 2026-12-04

The hand split keeps the held keys' hands as bits of a u64. The carried keys were cut to 64, but the held keys were not: with 65 or more held at once (a glissando under the pedal, or a project file; an 88-key piano allows it), 1 << i shifted past the mask, a panic in a debug build and a key given the wrong hand in a release build. bit(i) gives no bit past the 64th (that key keeps no hand of its own, as carried() keeps 64); below 64 it is 1 << i exactly, so every golden is unchanged. seventy_held_keys_split_without_overflow, watched failing first (attempt to shift left with overflow); core 319 + every integration test; clippy clean.

### Freally Handscore: Listener: a kit is heard at 8, 10 and 11.025 kHz without a panic (Gemini's review, B-5: checked, not a bug)

`3e906ff` in Freally Handscore's history, 2026-12-04

The review said the kit's top band comes out inside out at rates of 10 kHz and below and panics on the first isolated stroke. Its low bin is at most one past its high (bin() never decreases), which Rust slices as empty: no panic. a_kit_is_heard_at_the_lowest_rates feeds noise hits at the three rates and requires at least four strokes heard, so the band sums run; it passes on the code as it is, and holds it so.

### Freally Handscore: Threads: every thread the plugin does not join holds its library until it ends, so an unloading host never runs into unmapped code (Gemini's review, B-1)

`923a464` in Freally Handscore's history, 2026-12-04

What broke: FreallyHandscore::drop joins the engines' builds and the
hosting worker, but ten other threads were started and forgotten: the
drum kit's build (about five seconds for the Studio kit) and the file
preview (audio.rs), the folder and sample pickers, the file preview,
the audio-to-parts extraction, the mix import and the Open dialog
(bridge, bridge::files, bridge::import, bridge::drum_machine), and the
export worker waiting in its folder picker (export.rs). A host that
removed the last instance and unloaded the plugin while one ran let it
return into unmapped code: the DAW crashed (an access violation). The
shared drag crate's thread, which prints an audio drag, had the same
gap.

(the rest: `git show 923a464` in Freally Handscore's history)

### Freally Handscore: Clock: a host position or a rate that is no number never hangs the audio thread (Gemini's review, B-2)

`697b352` in Freally Handscore's history, 2026-12-04

What broke: the host's position (pos_beats) went into the sequencer
unchecked. A host or validator reporting playing with a position of NaN
or infinity on a looping song put the clock's position at NaN, and
advance()'s walk to the loop's end (`end < loop_ticks` never true for
NaN) never ended: the audio thread hung, and the DAW with it. A rate of
NaN or infinity given to ClockShared::set_rate (held Rewind and
Fast-forward) hung advance() and rewind() the same way.

The fix: follow_host treats a non-finite position as no position;
set_rate refuses a non-finite rate; and advance() and rewind() walk
only when walkable(): a non-finite step returns at once, and a position
that is no number goes back to the region's start.

Tests, watched failing first (each block run on its own thread with a
five-second limit; both timed out):
a_host_position_that_is_no_number_never_hangs_the_block (NaN, +inf,
-inf) and a_rate_that_is_no_number_never_hangs_the_block. Schedule
tests 32 of 32; clippy clean.

### Freally Handscore: Granular: an empty block is left as it is, never a panic on the audio thread (Gemini's review, B-3)

`fb1c278` in Freally Handscore's history, 2026-12-04

With a strip's Granular envelope on, a 0-sample process() call (hosts and validators send them) reached process_moved, which read the first move (m[0] of an empty slice) before looking at the block's length: an out-of-bounds panic on the audio thread, the host taken down with it. process_moved returns at once on an empty block. an_empty_block_with_moves_is_left_alone, watched failing first (index out of bounds: the len is 0); granular tests 8 of 8.

### Freally Unloop: Session bus: the view checks each plan where it lies, copying nothing out of the file (Gemini's review, O-3)

`8edfb011` in Freally Unloop's history, 2026-12-04

What it cost: on every 50 ms bus tick (20 Hz, each instance), the
shared-file transport's view copied the snapshot, proposal and
assignment regions (up to 512 KiB each) into new heap buffers, hashed
them, and threw the bytes away: the view reports only their headers.

The fix: read_plan_header hashes the payload in place (words_bytes,
streamed into the FNV-1a check) and copies nothing; the preview clock,
whose payload is the clock, is still read whole. The checksum stays, so
the view and the snapshot read still agree that a scribbled plan is no
plan (a_scribbled_slot_or_plan_is_skipped_not_believed, unchanged).
Not done: the small fixed-size member records still go through short
Vecs (a few hundred bytes a member a tick).

Test, watched failing first: the_view_copies_no_plan_out_of_the_file
publishes a 64 KiB plan and proposal and views five times: under 1 KiB
copied (it was 655,360 bytes), and the snapshot read still answers the
plan. session-bus 34 + 8; plugin 360; clippy clean.

### Freally Unloop: Nothing moves while idle: the map, the tape counter and the poll stop when nothing changes, the wordmark turns once (Gemini's review, O-1; the fleet's rule)

`e5d7b35b` in Freally Unloop's history, 2026-12-04

What it cost: with the transport stopped and nobody touching anything,
the editor kept a core and the GPU busy. The poll asked for an animation
frame 60 to 144 times a second for good; the arrangement map and the
tape counter each ran a frame loop for good; the map repainted its
whole HiDPI canvas on every 30 Hz meter tick although it draws no meter;
the web Worker's 50 ms tick ran on after its engine trapped; and the
wordmark turned forever.

(the rest: `git show e5d7b35b` in Freally Unloop's history)

### Freally Unloop: Web audio: the Worker feeds the Worklet once its engine is ready, a dry Worklet reports every 10 ms, and every press resumes suspended audio (Gemini's review, B-12)

`3ef3cae7` in Freally Unloop's history, 2026-12-04

What broke:
- The Worker rendered only when the Worklet reported, and the Worklet's
  first report could come while the engine was still loading: nothing
  was rendered until it reported again.
- With its queue dry, the Worklet reported on every 128-frame quantum,
  375 messages a second for as long as nothing fed it (an engine still
  loading or stopped).
- The press that resumes the tab's audio was heard once per kind: a
  first press that could not resume it, or audio the system suspended
  later, stayed silent until a reload.

The fix: the Worker renders as soon as its engine has started; the
Worklet reports as its queue runs dry, then every REPORT_EVERY frames;
the page's pointerdown and keydown listeners stay, and resume the
context whenever it is not running (and only their own context).

(the rest: `git show 3ef3cae7` in Freally Unloop's history)

### Freally Unloop: Web app: a Worker that fails after start fails its calls, and a failed start can be tried again (Gemini's review, B-10)

`cc1dd89b` in Freally Unloop's history, 2026-12-04

What broke: the engine Worker's `error` listener only rejected the
start-up promise (long settled by then), and `messageerror` was never
heard: a Worker that trapped or crashed after start left every call in
flight, and every later call, waiting for ever. A failed start stayed
the cached answer for the life of the tab, its Worker and AudioContext
kept.

The fix: `error` and `messageerror` are heard for the Worker's whole
life; either one fails every waiting call and every call after it with
the reason. A failed start terminates its Worker, closes its audio
context and clears the cached start, so the next call starts again.

Tests, watched failing first (new: src/web/io.test.ts, a fake Worker
and audio context): a Worker failing after start fails the waiting call
and the next (they timed out); a messageerror fails the waiting call
(timed out); a failed start lets its Worker and audio go and the next
call starts afresh (the Worker was kept). src/web 14 of 14; both
typechecks, lint and format clean.

### Freally Unloop: Stems: a file that shrinks while read stops, and drops side by side never pass eight (Gemini's review, B-9)

`c528f764` in Freally Unloop's history, 2026-12-04

What broke:
- addStems read a file slice by slice while at < total; a file that
  shrank while it was read answered empty slices, at never moved, and
  the page sent stems.stage for ever.
- A drop was checked against the stems on the panel only, never those
  a drop before it was still sending, so two drops in a row could send
  sixteen.
- The plugin counted a file at its first chunk only; files sent side by
  side all passed, and the one past the eighth was dropped without a
  word when its reading landed.

The fix:
- An empty slice before the end stops that file with a new message,
  stems.changed ("{{name}} changed while it was read. Drop it again."),
  in all 18 languages.
- The page keeps a count of the stems a drop has taken and not finished
  sending, and checks a new drop against panel + sending (projects and
  arrangements are never counted, as before).
- The plugin counts the file again as its last bytes land and refuses
  the one past the eighth with TOO_MANY then; a half-sent file still
  holds no place (an_abandoned_upload_holds_no_place is unchanged).

(the rest: `git show c528f764` in Freally Unloop's history)

### Freally Unloop: Arrangement map: a held fade handle goes with its clip, so the map's keys never lock up (Gemini's review, B-11)

`b79f2c7e` in Freally Unloop's history, 2026-12-04

What broke: with a clip's fade handle held by the keyboard, deleting or
undoing that clip (or a re-tile that dropped it) left fadeFocus naming a
clip that was no more; the map's key handler found no clip and returned
before every key, Escape included, until the page reloaded.

The fix: the session keeps the hold only while the new arrangement
still has its clip (focusKept, in took, tookCurrent and arrived; another
plan drops it), and the map's handler, finding the clip gone, lets the
hold go and handles the key as the timeline's.

Test, watched failing first (src/state/session.test.ts): "lets a held
fade handle go with its clip": a hold on a clip survives a refresh, a
hold on a clip no longer there is dropped. src/state and the map's
tests 49 of 49; typecheck, lint and format clean.

### Freally Unloop: MIDI export: an automation lane reaches its last value at its last point (Gemini's review, B-14)

`d5e487dc` in Freally Unloop's history, 2026-12-04

What broke: the controller lanes and the CC7 volume ramp were sampled
every 120 ticks (a 32nd) from the first point and never at the last, so
a lane whose length is not a multiple of 120 (a triplet, an edited
fade) stopped short of its last value, and the part kept the one before
for the rest of the record. A step between grid ticks also landed late.

The fix: sampled(from, to, step, points), shared by both: the 120-tick
grid (checked_add, never past the largest tick: S-5) plus every point's
own tick, sorted and deduplicated.

Test, watched failing first (midi-template/tests/template.rs):
an_automation_lane_reaches_its_last_value_at_its_last_point draws a
reverb-send lane and a volume lane from 0 to tick 100: the send's last
CC 91 is 114 at tick 100 (it stayed 25 at tick 0) and CC7 ends on the
lane's gain at tick 100. midi-template 15 + 18 (goldens unchanged);
plugin 359; clippy clean.

### Freally Unloop: Rebase: a step in automation stays a step (Gemini's review, B-13)

`f4320500` in Freally Unloop's history, 2026-12-04

What broke: rebase kept a lane's remapped points in a map keyed by tick,
one point per tick, so a step (two points on one tick, the value
jumping, which a lane may hold) lost its first point and became a ramp
over the span before it, on every re-base.

The fix: automation::two_a_tick, the rule Txn::relayout already kept
inline (tick order, stable, at most two on a tick, the later two), now
shared: relayout calls it, and rebase keeps both points of a step and
lists a third point landing on a tick as lost (Why::Refused), never
dropping it silently.

Test, watched failing first (tiling/tests/rebase.rs):
a_step_in_automation_stays_a_step_when_re_based draws a step and
re-bases onto the same loop: all four points back (it lost the step's
first). tiling 54 + 2 + 1 + 6 + 1 + 11; clippy clean.

### Freally Unloop: Sections: a clip trimmed to a shrunk section trims its fade too (Gemini's review, B-15)

`306b38b4` in Freally Unloop's history, 2026-12-04

Remap::clip trimmed an edited clip's length to its shortened section but kept its fade, and Txn::relayout then refused the whole resize as "a fade longer than its clip". The fade is clamped to the trimmed clip's quarters (Fade::clamped, non-crossing). a_clip_trimmed_to_a_shrunk_section_trims_its_fade, watched failing first (a 12-quarter fade kept on a 4-quarter clip); tiling 54 + 8; clippy clean.

### Freally Unloop: Planner: section-long fades are sized in quarter notes, the unit a clip's fade is read in (Gemini's review, B-16)

`10deda0e` in Freally Unloop's history, 2026-12-04

What broke: roles::decide, roles::clips and energy::per_bar sized a
section-long fadeIn/fadeOut in the meter's beats (beats_per_bar), but a
clip's fade is read in quarter notes (tiling, the engine). In 2/2 (and
any x/2) every authored fade was half its section; in 6/8, 7/8 and 12/8
it was longer than its clip, and only tiling's clamp put it back.

The fix: roles::section_quarters (the section's bars times the meter's
quarters per bar) sizes the fade in decide and clamps it in clips, and
the energy curve reads fades in the same unit. 4/4 and 3/4 are
unchanged (a beat is a quarter), so every golden stays as it was.
Tiling's test comment that called the old unit the planner's design is
corrected.

Test, watched failing first (perform/tests/roles.rs):
a_section_long_fade_is_its_clip_in_quarters_in_every_meter plans trap,
every mode, six seeds, in 2/2, 6/8 and 4/4: each fade is its clip's
length in quarters (it failed: an outro fade of 8 on a 16-quarter clip
in 2/2). perform's tests all pass; tiling 53 + 8; clippy clean.

### Freally Unloop: Session bus: a stamp far in the future ages like one far in the past, so a stepped-back clock no longer wedges a region or the Conductor (Gemini's review, B-2)

`6a63bbb2` in Freally Unloop's history, 2026-12-04

What broke: a seqlocked region's lock, a read's stuck-writer check and
the election's alive/pruned all aged a stamp with now - stamp, which a
stamp in the future (the clock stepped back while a writer held a lock
or after a heartbeat, or a broken bus file) made 0 forever: the lock
was never stolen (Busy for good, 32 retries per read), and a dead member
kept the Conductor baton and its slot.

The fix: aged(stamp, now, limit) counts either way. A lock stamped
STUCK_MS ahead is stuck; a heartbeat a whole PRUNE_MS ahead is neither
alive nor kept. A heartbeat a few seconds ahead (another process's
clock, the existing design and its tests) still counts as alive.

Tests, watched failing first: a_heartbeat_far_in_the_future_is_stale
(election) and a_lock_stamped_far_in_the_future_is_taken (mmap); the
existing "from the future is alive" and hand-over tests still pass.
session-bus: 33 + 8 tests; clippy clean.

### Freally Unloop: Preview: an instance that joins a preview after its process started late starts where the others are (Gemini's review, B-8)

`69632da4` in Freally Unloop's history, 2026-12-04

What broke: an instance heard late anchors the preview's start at "now
minus the whole blocks it is late", on this process's monotonic clock.
For a process started after the preview began (a plugin loaded while a
preview played elsewhere), that point is before the clock's zero; it was
clamped to 0, and the instance counted only the blocks since its own
start: behind the rest of the session for as long as the preview
played.

The fix: blocks_heard does the arithmetic on the monotonic clock a day
on (MONO_SHIFT_US, the same for every instance of the process), so the
start always has a place, and the count is the blocks the others have
played. The anchor word (51 bits of microseconds) holds it easily.

Test, watched failing first (the function did not exist; the old
arithmetic gives 94 blocks where 469 are due):
a_late_joining_process_starts_where_the_others_are. Plugin tests 359 of
359; clippy clean.

### Freally Unloop: Prints: one watcher thread at a time lets the kept print go (Gemini's review, B-7)

`9a970c36` in Freally Unloop's history, 2026-12-04

What broke: every Prints::keep started another detached
"unloop-print-kept" thread that slept until the print's time was up
(up to a minute), so repeated drags and exports piled up sleeping
threads (each detached thread also holding the plugin's library on
Windows, crate::threads).

The fix: a `watching` flag, set when a watcher starts and cleared when
it ends, both under the kept print's lock, so a print kept just as the
watcher stops starts the next one, and never two. The running watcher
already reads each new print's time.

Test, watched failing first: one_watcher_lets_the_kept_print_go keeps
ten prints in a row: one watcher started. Plugin tests 358 of 358;
clippy clean.

### Freally Unloop: Loop Cutter: a new pick is kept and the oldest goes, past 64 picks (Gemini's review, B-6)

`c6e10d16` in Freally Unloop's history, 2026-12-04

cutter_pick pushed the picked file, then truncated the list to 64: from the 65th pick on, the new file was cut off at once and opening or auditioning it failed as a file not in the library. remember_pick drops the oldest pick instead (PICKED_MOST = 64). a_new_pick_is_kept_and_the_oldest_goes, watched failing first; plugin tests 357 of 357; clippy clean.

### Freally Unloop: Rack: voices queued before the host's rate is known are prepared, and every voice hears offline rendering (Gemini's review, B-5)

`7403c0fc` in Freally Unloop's history, 2026-12-04

What broke: Rack::prepare (the host's initialize) prepared only the
voices already playing. Voices the editor sent before it (rate 0: not
prepared) or at the old rate waited in the queue, were swapped in
unprepared, and played silence. And set_offline reached only the voices
playing: a set swapped in later never heard the host renders offline.

The fix: the rack keeps the offline flag; prepare first takes the
queued sets (off the audio thread), then prepares every voice and tells
it offline; a set swapped in on the audio thread is told offline (a
flag on each core: allocation-free).

Test, watched failing first (rack.rs, its first tests):
queued_voices_are_prepared_and_hear_offline sends a part at rate 0,
then prepares the rack at 48 kHz offline: the voice is prepared at
48 kHz and offline. Plugin tests 356 of 356; rt_alloc (the audio
thread's allocation test) passes; clippy clean.

### Freally Unloop: Loop fix: a derivation finished for an earlier loop no longer plays over the loop held now (Gemini's review, B-4)

`3157ba42` in Freally Unloop's history, 2026-12-04

What broke: the loops' worker derives what plays from the loop's
originals under its fix, and a finished job was judged out of date only
by its fix (deriving != want). Load loop A with fix X, load loop B (set
originals resets the job) and the next poll asks X again: when A's job
finished after that, it passed the check and A's derived audio replaced
B's in what plays.

The fix: Originals carries a generation, one more for every loop held
(set_originals); each job carries the generation it was made for, and a
finished job of an earlier generation is dropped, whatever its fix.

Test, watched failing first: a_derivation_of_an_earlier_loop_is_dropped
pins the generation in set_originals and the finished job's check (the
race needs a worker to finish at one exact moment, which a behavioural
test could only hit by chance). Plugin tests: 355 of 355; clippy clean.

### Freally Unloop: Autosave: the project's lock is let go before the disk write, and a poisoned lock no longer ends autosaving (Gemini's review, B-3)

`bbc7f88d` in Freally Unloop's history, 2026-12-04

What broke: autosave::run held the project's read lock across the
encoding, the file write, its fsync and the rename, so any change the
editor made meanwhile waited on the disk. And when the lock was
poisoned (a panic elsewhere while the project was being changed), run
took the poisoned read as "nothing to write", returned Ok, and every
later change went unsaved: autosave silently stopped.

The fix: encode() makes the file's path and bytes (held to MAX_BYTES)
under the lock; the lock is let go, then the file is written. A
poisoned lock is recovered (PoisonError::into_inner): the state in it
is whole, and it is written.

Tests, watched failing first: a_poisoned_project_lock_is_still_autosaved
(a thread panics holding the write lock; the writer still writes
revision 7), and the_project_lock_is_let_go_before_the_disk_write (the
disk write comes after the read's scope in run). Autosave tests 7 of 7;
clippy clean.

### Freally Unloop: Filters and decoding: no sample rate can panic a filter, and a rate below 8 kHz is refused (Gemini's review, B-1)

`2ca8b1a4` in Freally Unloop's history, 2026-12-04

What broke: Coefs::new clamps a cutoff into [10 Hz, 0.45 x the rate],
and Filter::with_samples did the same; below 22.2 Hz the minimum was
above the maximum and f32::clamp panicked. The decoder accepted any
rate from 1 Hz, so a crafted (or broken) 16 Hz WAV panicked the audio
or print thread, or the web app's worker (the Crossover and the
Performer reach it too).

The fix: the decoder refuses a rate below 8 kHz (MIN_RATE; no music is
recorded below it) as it refuses one above 384 kHz, and the filters lay
themselves out for at least 1 kHz (MIN_SAMPLE_RATE), so no path can
panic.

Tests, watched failing first: no_sample_rate_makes_a_filter_panic
(Coefs, Filter and Crossover at 1, 16, 22 and 100 Hz), and
a_rate_below_8_khz_is_refused (a 16 Hz WAV). Workspace tests: no
failure; clippy clean.

### Freally Unloop: Release archive: carries TRADEMARKS.md, which the agreement names (2026-12-04)

`6af1a3a3` in Freally Unloop's history, 2026-12-04

### Freally Unloop: Licence: AGPL-3.0-only from 2026-12-04, with a closed-source commercial licence on request; nothing says proprietary or All Rights Reserved (the owner, 2026-12-04)

`a6967c61` in Freally Unloop's history, 2026-12-04

The owner chose AGPL-3.0-only with dual licensing for every repository,
public and private ("i want all my repos, public and private to adopt
this dual-licensing"), and nothing of his to say All Rights Reserved or
proprietary ("i am going to make mine free!!"). Unloop stays free for
everyone; its repository stays private until its turn to go public.
Nothing was ever released under the old licence.

(the rest: `git show a6967c61` in Freally Unloop's history)

### Freally Flipcopy: The agreement renderer's test reads the version EULA.md states (2026-12-04)

`d9eae21` in Freally Flipcopy's history, 2026-12-04

### Freally Flipcopy: Installers carry TRADEMARKS.md, and the recorded bridge contract holds Agreement version 3 (2026-12-04)

`ead53b8` in Freally Flipcopy's history, 2026-12-04

### Freally Flipcopy: Tests green again after 2026-12-04's changes: the cursor kit synced, TRADEMARKS.md in the release archive, the no-downloads line the kit says now

`075ec31` in Freally Flipcopy's history, 2026-12-04

### VST3 host: the component handler is shared safely across a plugin's threads; the render path never waits for it (Gemini's review, S-11, in part)

`14609dfd`, 2026-12-03

A plugin calls performEdit and restartComponent from whatever thread it likes, and ComponentHandler held its edits and restart flags in RefCells: two threads at once were a data race, or a borrow panic unwinding across COM. Edits are a Mutex now (the plugin's threads wait their turn, a poisoned lock is recovered, never a panic), restart flags an AtomicI32. The render path (drain_into, drain_while) only TRIES the lock and never waits: an edit made mid-block is taken at the next one, so the audio thread cannot be held by a plugin's UI. Left for Wavelyne's session: MemoryStream, ParameterQueue/ParameterChanges and EventList, which live inside one process call, where a lock is an audio-thread question.

Test first: the_component_handler_takes_edits_from_any_thread did not compile (RefCell is not Sync); it passes, eight threads editing at once losing nothing. wavelyne-host --features hosting 214 passed; clippy -D warnings clean; wavelyne-audio's audio_thread tests 51 passed (the unsafe registry's, red before today for an untracked worktree, skipped).

### macOS splash: the window is not released on close, so closing it is not a double release (Gemini's review, S-9)

`26774d0a`, 2026-12-03

An NSWindow made in code releases itself when closed (isReleasedWhenClosed is YES), and Splash::close drops the Retained<NSWindow> after close(): a second release of a freed window, EXC_BAD_ACCESS on a macOS start that plays the splash. setReleasedWhenClosed(false) right after it is made. Test first: the_splash_window_does_not_release_itself_on_close (read from the source; nothing here runs AppKit) failed, passes now. The binding matches objc2-app-kit 0.3.2's (pub unsafe fn setReleasedWhenClosed(&self, bool)). NOT compiled for macOS here: the aarch64-apple-darwin check stops at objc2-exception-helper's build script, which needs Apple's C compiler; the hosted macOS run is its proof.

### MixSir: a whole request has ten seconds to arrive, so no slow client holds the one connection (Gemini's review, S-17, in part)

`b1bed997`, 2026-12-03

Watched failing first: a request sent a byte at a time was read to its
end. READ_TIMEOUT is per read, so a client sending a byte every four
seconds kept the single-threaded server's one connection for hours (8
KB at a time). serve_one now reads through read_request_within with
REQUEST_DEADLINE (10 s): a reader that refuses to read once the moment
has passed (one read in flight is still bounded by READ_TIMEOUT).
Left: a slow reader of a long reply (WRITE_TIMEOUT is per write, and a
phone on slow Wi-Fi taking a stem is legitimately slow; that wants a
least-throughput rule). 189 wavelyne-link tests and clippy green.

### Relay: an offer or answer in a held member's name, handed over by somebody else, is forged wherever it is going (Gemini's review, S-16, in part)

`c68f5473`, 2026-12-03

Watched failing first: A holding B, C and D forwarded to D an offer
"from C" that B handed it. SEC-R2 judged only an offer addressed to the
relay itself and left forwarded ones to their recipient, who may not
hold C yet and so cannot tell; the relay can: C has a channel of its
own. An offer or answer from a peer to itself is refused too.
the_kinds_that_introduce_peers_are_still_relayed used exactly the
forged shape to show offers stay relayable; a real relayed one comes
from a peer the relay does not hold (a relay forwards an addressed
envelope only to its recipient, so C's offer for D never reaches A
through B honestly), and the test now says so.
Not done here: Roster made non-relayable, an addressed Hello's sender
check, and refusing to hand an envelope back to `via`; and the page's
mirror of SEC-R2 (relay.ts) still judges only what is addressed to it.
188 wavelyne-link tests and clippy green.

### Export folder: the stored one is used only when it is a local directory, asked before anything touches it (Gemini's review, S-8, in part)

`ac4b3051`, 2026-12-03

Watched failing first: \.\C:\Windows, a device path, was taken as the
export folder. storm_render_layers, export_companion and
finalcheck_masters each used Settings > Export's folder as soon as it
was a directory, wherever it was; on Windows the asking is an SMB
session that hands a network share's host the producer's NetNTLMv2
hash. ExportSettings::stored_folder is now the one rule: set, local
(wavelyne_explorer::peaks::is_local_file, asked first), a directory;
otherwise the folder picker asks, as it did for an empty setting.
Not done here: making export.folder settable only through the picker
(RUST_OWNED), which changes the Settings page's own flow; for
Wavelyne's session. 1,301 wavelyne-app and 88 app tests, clippy green.

### Preview: only a stock id is ever a preview, so no page can name a file outside the one-shot folder (Gemini's review, S-7)

`1bf276e9`, 2026-12-03

Watched failing first: "../../../Users/someone/secret" passed as an id.
preview_device built assets/oneshots/{type_id}.wav from whatever the
page sent, so `..` walked out of the folder and an absolute path
replaced it: any .wav on the machine was read whole and kept in the
preview cache under the caller's key.
is_stock_id: dot-separated parts of lowercase letters, digits, `-` and
`_`, at most 64 bytes; every one of the 1,648 baked clips' ids was
checked against it (factory.accordion and the like). preview_device
refuses anything else before the cache or the disk is asked, so the
cache holds only clips that exist.
88 app tests and clippy green. (To build the app's tests here, the
sidecars were built with `npm run hostproc -- --debug` and the clips
baked with bake-oneshots; both folders are ignored by git.)

### History: only one's own step is undone or redone; a peer's `undoes` naming somebody else's is an ordinary step (Gemini's review, S-18)

`bcf05fc6`, 2026-12-03

Watched failing first: a peer's forged "redo" of my undo put my step
on the peer's own stack, so their Ctrl+Z would have reversed my work.
History::observe took an operation's `undoes` at its word whoever's
step it named. Now an operation naming a known step by another author
is recorded as an ordinary step of its own author (its edits are held
to the same checks as any edit's); one naming a step this history has
not seen is handled as before. 891 wavelyne-project tests, 1,359 of
wavelyne-app's (lib and six undo-touching integration suites) and
clippy green.

### Final check: only a regular file on this machine is measured, asked before anything opens it (Gemini's review, S-21)

`9793b9c2`, 2026-12-03

Watched failing first: measure_file on \127.0.0.1\...\mix.mp3 went to
the network ("The network name cannot be found"). The WAV reader asked
is_local_file; every other format was read with no question of where
the file is, and on Windows that open hands the producer's NetNTLMv2
hash to the host named; on Unix a FIFO waits for ever. measure_file now
asks wavelyne_explorer::peaks::is_local_file (the one guard, asked
before any open) and measures only a regular file. The test's path is
this machine's own address, so the run before the fix sent nothing
away. 1,300 wavelyne-app tests and clippy green.

### MIDI reader: a crafted file is read in time that grows with its size, not its square (Gemini's review, S-20)

`3bdac20f`, 2026-12-03

Watched failing first: 50,000 notes stacked on one key over 50,000
tempo changes took 4.45 s (debug); they take 0.01 s now.
- pair: each key's open notes are a VecDeque, so a note-off takes the
  oldest with pop_front instead of moving every other with remove(0).
- pair_notes: each tempo change's seconds are counted once
  (tempo_seconds) and a note's time is a binary search
  (seconds_at_counted), summed in seconds_at's own order: a test checks
  the two answers are the same to the bit.
191 explorer tests and clippy green.

### Scanner: a describe process is read no further than 4 MiB (Gemini's review, S-14)

`9b613b3f`, 2026-12-03

Watched failing first: read_description returned everything a reader
gave past the cap. The scanner read its describe process's standard
output to the end, so a plugin printing without end grew the host's
memory without end. It now reads at most MAX_DESCRIPTION_BYTES; past
that the description does not parse and the plugin is reported as not
loadable, as a hung one is. Left from S-14: a plugin's own prints
mixing with the description (the hostproc's framing). 222 host tests
and clippy green.

### VST 3: an event's offset is held inside the block before it reaches the plugin (Gemini's review, S-15)

`d8981ce7`, 2026-12-03

Watched failing first: a note at offset 1,000 in a 64-frame block
reached the plugin at 1,000, an index past its buffers. The CLAP host
already held offsets to frames - 1; process now does the same for every
event (notes, chokes, expressions) and the parameter points made from
them. 221 host tests and clippy green.

### VST 3: only the main bus at index 0 is switched on, so no plugin is told of a bus process never hands it (Gemini's review, S-10)

`8d43cf7f`, 2026-12-03

Watched failing first: a stand-in whose every bus is called main had
three input and two output buses switched on. process describes one
AudioBusBuffers per direction (and the side chain only when a key is
routed), so a second main bus, or a main one after an auxiliary, was
indexed past the buffer on the stack. read_layout now switches on a main
bus only at index 0; the others are still described, as off. A plugin
whose only main bus is not first renders nothing rather than writing
past the stack. 220 host tests and clippy green.

### VST 3: a plugin whose component is its controller is terminated once and never connected to itself; connections are undone before teardown (Gemini's review, S-6, critical)

`78068e6b`, 2026-12-03

Watched failing first, each half on its own: the test's stand-in, now
one object for component and controller with a connection point (as
nih-plug and iPlug2 build them), was connected to itself twice, and
terminated twice when its device dropped.
- one_object asks COM's identity rule (both interfaces answer the same
  FUnknown) whether controller and component are one object.
- connect_component_and_controller connects nothing for one object.
- Drop disconnects what was connected (both directions) before either
  is terminated, and terminates the controller only when it is a
  separate object; the component is still terminated last.
219 host tests green; clippy -D warnings clean for Windows and,
cross-checked, for Linux and macOS. All six of Gemini's critical
findings for Wavelyne are now fixed.

### VST 3: each platform's entry point called as the SDK's own host calls it, and every later failure leaves through the exit point (Gemini's review, S-5, critical)

`47c96db2`, 2026-12-03

Watched failing first: a Windows DLL with no InitDll was refused at the
entry point, before its factory was asked for. One signature,
fn(*mut c_void) -> bool called with null, served all three platforms
and fit none of them:
- Windows: InitDll takes nothing and is optional; it is called as
  `bool InitDll ()` only when present.
- Linux: ModuleEntry is handed the library's own dlopen handle.
- macOS: bundleEntry is handed a CFBundleRef made from the bundle
  (CoreFoundation, linked as a framework), kept until the exit point has
  run and released in Drop just after it.
- A module whose entry ran and whose GetPluginFactory was then missing,
  or returned no factory, now runs its exit point before it is unloaded.
The factory error names GetPluginFactory. 209 host tests green on
Windows; clippy -D warnings clean for Windows and, cross-checked from
this PC, for x86_64 Linux, aarch64 and x86_64 macOS. Nothing was run on
Linux or macOS here: the hosted runs and the RC's WebKit leg will.

### WASAPI: a device is activated on a thread of the multithreaded apartment, so `Owned`'s Send is true whatever thread asks (Gemini's review, S-4, critical)

`94392d33`, 2026-12-03

Watched failing first: called from a single-threaded apartment,
activation ran there (APTTYPE_MAINSTA, not APTTYPE_MTA). acquire and
acquire_exclusive activated the endpoint on the caller's thread after a
CoInitializeEx(COINIT_MULTITHREADED) whose RPC_E_CHANGED_MODE was
ignored, so from a UI or WebView2 thread the IAudioClient3 and
IAudioRenderClient belonged to that thread's apartment, and Owned sent
them unmarshalled to the render thread.
in_the_mta runs the activation on a scoped thread of its own, the
first COM call on which joins the multithreaded apartment (it cannot be
refused there), and the render thread joins the same one. The Send
note now says why it holds. 730 wavelyne-audio tests and clippy green,
the_prediction_is_not_the_same_thing_as_the_stream included: it opens
this machine's real outputs through the new path. (The one red,
the_unsafe_registry_is_complete, is the untracked .claude/worktrees
checkout inside the folder.)

### Audio: publishers take turns for the whole publish, so no plan is freed unhanded or without an Acquire edge (Gemini's review, S-3, critical)

`75ff7f1f`, 2026-12-03

Watched failing first: two threads publishing at once, the first plan
was never handed to the second's before_publish. Scheduler is Sync and
the lock covered only before_publish, so each publisher took `incoming`
before the other had stored, and the second freed the first's plan as
`previous`: its devices were reset rather than inherited, and it was
freed through a Release-only swap with no edge to the thread that wrote
it. The memory lock is now held from the first swap to the store, and
the store swaps AcqRel. Nothing on the audio thread is changed. 729
wavelyne-audio tests and clippy green (the one red,
the_unsafe_registry_is_complete, is an untracked .claude/worktrees
checkout inside the folder, not code on this branch).

### Kumite: where a clip this machine knows actually is counts, whatever an edit's `before` says (Gemini's review, S-1, critical)

`b7aea620`, 2026-12-03

Watched failing first: a real delete, minted by the product, turned
into `before: Absent` with the victim's clip, moved into the sender's
own bar, as `after`, was admitted, and the host moved ada's clip out
of her turn into kai's. spans_of asked this machine for a clip's window
only when `before` named a clip, so the edit named only the sender's
window; Project::apply writes `after` whatever `before` says.
Now the window of every clip this machine knows is asked, always; a
clip it has never seen is an add, and one `before` names that it does
not know stays unplaceable (fails closed, as before).
(A plain delete with `before: Absent` is already refused as an empty
edit, Sync(Empty); the test checks the steal, Gemini's own message.)
All 11 window tests in kumite_windows, 890 wavelyne-project tests and
clippy on both crates green.

### Project file: two chunks may not share a byte, so no file can make the reader copy more than itself (Gemini's review, S-2, critical)

`35bdf5d8`, 2026-12-03

Watched failing first: a directory whose second entry named the
first's bytes parsed. Each chunk was proven inside the file on its own,
so 100,000 entries could all name the same 20 MB and kept_chunks copied
every one: about 2 TB asked for by a 25 MB file. Directory::parse now
sorts the entries by offset and refuses any that starts inside
another (ChunkError::ChunksOverlap, with its own sentence); empty
chunks share no bytes and are left alone. Nothing Wavelyne writes
overlaps. 890 wavelyne-project tests and clippy green.

### Freally MIDI Master: Sampled renderer: its rate held to one audio can have (Gemini's review, S-24, more)

`950f9609` in Freally MIDI Master's history, 2026-12-03

SampleRenderer::new and set_sample_rate took any rate, and a render's length is its seconds times the rate: NaN, zero or a trillion asked for nothing, a division by zero, or a buffer of terabytes. Now freally_encode::AUDIO_RATES (4 kHz to 768 kHz), and a rate that is no number, zero or negative is 48 kHz. Left for MIDI Master's session: a total render cap (with S-23's render length) and audition::notes.

Test first: a_renderer_rate_is_one_audio_can_have failed (NaN was kept), passes now; freally-library 212 passed; plugin lib 942 passed; clippy -D warnings clean; rustfmt clean.

### Freally MIDI Master: Reference: its length judged before it is resampled (Gemini's review, S-22, the rest)

`939d0101` in Freally MIDI Master's history, 2026-12-03

reference::read resampled a decoded song to RATE and only then measured it, so an hour of audio at a rate of 1 Hz (3,600 samples) was stretched to 79 million samples, a third of a gigabyte, before it was refused. The length is now judged from the samples and their rate first; the measured check after resampling stays. (The plugin's own load already decodes within MAX_REFERENCE_SECONDS; this holds every other caller to it.)

Test first: a_reference_too_long_is_refused_before_it_is_resampled failed (refused after 244 ms of work), passes now; freally-extract 131 passed; clippy -D warnings clean. Reaches the other apps with their next shared tag.

### Freally MIDI Master: Engine: a pattern held to what a MIDI file can write: its meter, its notes counted, every note inside the last tick (Gemini's review, S-23, in part)

`2434462d` in Freally MIDI Master's history, 2026-12-03

check_patterns took any power-of-two denominator (a /64 or /128 meter no MIDI file holds), any number of notes, and a note past MAX_TICK (a u28: past it the writer drops the top bits and the note lands somewhere else). Now the denominators check_song allows (1, 2, 4, 8, 16, 32), MAX_PATTERN_NOTES (200,000, far past anything the generator writes), and every note's end within MAX_TICK. Left for MIDI Master's session: a cap on a pattern's total render length (quarters per bar times bars at a slow tempo), check_song's markers and unreferenced patterns, and smf_to_song's bar bucketing.

Test first: a_pattern_is_held_to_what_a_midi_file_can_write failed (the /64 meter passed), passes now; engine compose:: 4 and pattern:: 36 passed; plugin lib 942 passed; clippy -D warnings clean; rustfmt clean.

### Freally MIDI Master: Denylist gate: fails closed on an npm alias, a crate written with _, an inherited key, a missing Cargo.lock, and reads the WebAssembly build (Gemini's review, S-20)

`9db91f42` in Freally MIDI Master's history, 2026-12-03

npmNamesFrom adds the name an alias stands for ("helper": "npm:openai@^4" was judged as "helper"); names and needles are compared with _ as - (cargo tree writes async_openai for async-openai); the allow list is a set of names ("in" on the object took "constructor"); cratesFromLockAt refuses a tree with no Cargo.lock (it was read as no crates, a green gate over nothing); deny.toml's [graph] targets, which the gate's cargo tree reads too, include wasm32-unknown-unknown. The checks now run from main(), only when the file is run, so a test can import them.

Tests first: check-denylist.test.mjs failed 5 of 5 (nothing exported, the missing lock passed); 5 passed now. The gate itself: ok, 656 resolved crates, 432 linked, 12 production npm packages. cargo deny: bans, licenses and sources ok; advisories red before this change too (curve25519-dalek 5.0.0, a yanked pin-project-lite), updated next.

### Freally MIDI Master: Library doctor: a file's hash never from the network, never all at once, never past 2 GiB; a re-point never leaves the new folder (Gemini's review, S-8, in part)

`08578607` in Freally MIDI Master's history, 2026-12-03

hash_of ran on the DAW's UI thread for any path a project named, and kits::save calls it too: a network path was an SMB session handing over the producer's NetNTLMv2 hash, and a file of many gigabytes was read into memory whole. Now refuse_remote first, the file read in 64 KiB pieces (the same FNV-1a hash), none past HASH_LIMIT (2 GiB, or past it as it grows). repoint joined whatever followed the moved folder onto the new one, so a reference that climbed out (..) or named a root or drive was re-pointed outside it; such a reference is now no match. Left for MIDI Master's session: chosen_holds/same_or_inside canonicalising before refuse_remote and their lexical fallback (shared with the explorer), and apply's own check of each fix.

Tests first: a_hash_reads_in_pieces_refuses_the_network_and_stops_at_its_limit and repointing_never_leaves_the_new_folder failed, pass now; plugin lib 942 passed; clippy -D warnings clean; rustfmt clean.

### Freally MIDI Master: Developer tools: off for users, on only when the developer asks (the owner, 2026-12-03; Gemini's review, S-10)

`3112bd79` in Freally MIDI Master's history, 2026-12-03

The owner, 2026-12-03: "i do not want my end users to be able to do bug fixing
or anything within my app when they just run the .exe"; "that should only apply
to me using it myself for testing purposes" (now a global rule for every repo).

The shipped plugin and standalone opened their page's developer tools (F12,
right-click > Inspect) for anyone, unless FREALLY_NO_DEVTOOLS was set. Now
`developer_mode` turns them on only when FREALLY_DEVTOOLS is set, which no user
does; a developer chasing a host-only bug inside a DAW still can. The release
app leg is untouched: its debugging port is FMM_WEBVIEW_CDP_PORT's, set by its
harness.

Test first: developer_tools_are_off_unless_asked_for failed against the old
rule (on for a user who set nothing), passes now. Plugin lib 940 passed;
clippy -D warnings clean; rustfmt --check clean.

### Freally MIDI Master: Room: a snapshot can no longer lock the session clock, and a seated link cannot seat somebody else (Gemini's review, S-15)

`5cecf9bf` in Freally MIDI Master's history, 2026-12-03

Watched failing first, each half on its own: a guest's snapshot stamped
u64::MAX took the room's clock to the top (any stamp at or past it was
taken, and nothing could ever stamp past it again, so every later
snapshot and edit lost); and a seated guest's Hello naming "ghost"
seated a ghost (peers up to the four seats, each counted in the
agreement's bound).
- A snapshot stamped at or past LAMPORT_LIMIT (half the range, past any
  real room) is ignored.
- admit refuses a Hello from a seated link that names anyone but
  itself; a returning peer's own Hello is unchanged.
Not done here: accepting a snapshot only from the admitter or after
this machine asked for one. Nothing in the link crate asks for a resync
yet, and the strip test is built on a guest's snapshot reaching the
host, so that rule belongs with the resync design (MIDI Master's own
session). 612 link tests and clippy green.

### Freally MIDI Master: Agreement: the standing proposal's id cannot be reused, and a snapshot's lock needs everyone bound behind it (Gemini's review, S-16)

`3774e0b0` in Freally MIDI Master's history, 2026-12-03

Watched failing first: a second, different proposal under the standing
proposal's id was taken (only a lower id was stale), so it replaced the
first, reset its acceptances, and the acceptances in flight for the
first counted for it.
- Agreement::propose refuses an id at or below the standing one. A room
  mints a new id for every proposal it makes, so nothing honest reuses
  one; a duplicate delivery is now ignored rather than resetting votes.
- Agreement::adopt believes a snapshot's Locked only when every bound
  peer is among its acceptances.
610 link tests and clippy green.

### Freally MIDI Master: One-shots: a network path is refused in either slash, and asked about before every reach for a file (Gemini's review, S-9, S-7)

`c2dabda7` in Freally MIDI Master's history, 2026-12-03

Watched failing first: /??/UNC/host/share/kick.wav, \??/UNC/..., /??\UNC\...
and \/host\share\kick.wav each passed refuse_remote. Win32 turns `/`
into `\` before the kernel sees a path, so each is the same outbound SMB
session (and, on Windows, the producer's NetNTLMv2 credentials) as the
backslash forms the string test looked for.
- S-9: refuse_remote reads the path with every `/` as `\`;
  Fallback::resolve asks it before decoding a file.
- S-7: OneShots::restore refuses a network path before recording it as
  missing (recorded, it went back into the project), and
  restore_sound_choices asks refuse_remote before candidate.is_file().
On Linux and macOS a path written /??/... is now refused too; no path a
producer picks is written that way. 1,000 plugin tests, clippy and fmt
green.

### Freally MIDI Master: Sampler: a voice whose step is not a number is not played, and a time that is not a number is no frame count (Gemini's review, S-24)

`e7f2f132` in Freally MIDI Master's history, 2026-12-03

Watched failing first: with the root's cents NaN, the rendered samples
were NaN; held for ever, such a note never ended, its buffer growing a
frame at a time. A NaN in the root's cents or the bend, or a pitch far
enough down, made the step NaN or zero.
- voice_step: the step a voice reads its sample at, or None when it is
  not finite and positive (that voice is skipped); at least MIN_STEP,
  past thirteen octaves down. Used by the kit and the sampler alike.
- seconds_to_frames: an infinite or NaN time is 0 frames, not
  usize::MAX (the buffer was grown to it).
233 library and 1,000 plugin tests, clippy and fmt green. Left for MIDI
Master's own session from S-24: a cap on a render's total length (a
long pattern at a slow tempo is legitimately long, so the cap belongs
with S-23's pattern bounds), SampleRenderer::new's rate check, and
audition::notes.

### Freally MIDI Master: Encode: a sample rate no audio has is refused at the WAV reader and never resampled (Gemini's review, S-22)

`890cc39a` in Freally MIDI Master's history, 2026-12-03

Watched failing first, each door on its own: a WAV claiming 1 Hz was
read, and to_rate turned 1,000 samples at 1 Hz into 48,000,000 at
48 kHz (past the filter's range it fell back to a linear resample of
any length; a few seconds of such a file was gigabytes in the DAW).
- AUDIO_RATES, 4 kHz to 768 kHz, generous at both ends.
- decode_wav refuses a rate outside it, as it refused zero.
- to_rate leaves samples alone at such a rate, as it did at zero, so a
  FLAC or MP3 claiming one cannot reach the linear path either.
73 encode tests (all features), 1,130 extract and plugin tests, clippy
and fmt green. Not done here from S-22: reference::read's order
(resampling before the length check). This reaches Wavelyne, Unloop
and Handscore at their next shared tag.

### Freally MIDI Master: Share: only a regular file is opened, and a read never goes past the bytes the caps were charged for (Gemini's review, S-18)

`84b22063` in Freally MIDI Master's history, 2026-12-03

Watched failing first: a shared file that grew after it was opened was
read to its new end (64 bytes where 4 were charged).
- ShareTable::open asks the path, before the open, whether it is a
  regular file (opening a FIFO on Unix waits for a writer, and the
  sidecar with it), and asks the opened handle again after.
- SharedRead carries what was charged and reads no further than that.
609 link tests and clippy green.

### Freally MIDI Master: Link: a room's tempo, a pinned tempo or swing, and a cursor's place are checked at the wire (Gemini's review, S-17)

`8212e0b6` in Freally MIDI Master's history, 2026-12-03

Watched failing first: a room tempo with a time signature over zero was
let in. The host's own tempo was checked at the wire (HostTempoWire),
and these were not: JSON's 1e39 is an f32 infinity, and a denominator
of zero is divided by.
- RoomTempo deserialises through RoomTempoWire and HostTempo::checked,
  the host tempo's own checks.
- Pin::Bpm is held to the same tempo bounds; Pin::Swing to a finite
  fraction.
- CursorAt's x and y are refused unless finite (None still means "not in
  the window").
The test sends each in its wire form, 1e39 included. 608 link and 1,000
plugin tests, clippy and fmt green.

### Freally MIDI Master: symphonia's floor raised to 0.6.1 in extract and plugin (Gemini's review, S-21)

`b210e57e` in Freally MIDI Master's history, 2026-12-03

Gemini reports 0.6.0 as vulnerable; that advisory is not verified here.
This workspace's Cargo.lock already resolves 0.6.1, so its own builds
never used 0.6.0 and the lockfile is unchanged. The manifests' "0.6.0"
still let an app consuming these crates (Unloop, Wavelyne, Handscore
take them by tag) resolve 0.6.0; now they cannot. cargo check green.

### Freally MIDI Master: MixSir: a long request target is cut on a character's edge, never inside one (Gemini's review, S-12)

`240fae5a` in Freally MIDI Master's history, 2026-12-03

Watched failing first: a target with a two-byte character across byte
8,192 panicked ("end byte index 8192 is not a char boundary"), so one
request from anyone on the network took MixSir down. split_target now
backs the cut up to the nearest character boundary. 607 link tests and
clippy green.

### Freally MIDI Master: Link: the buddy-keep handshake names both producers in its proofs, and never keeps one's own key (Gemini's review, S-3, critical)

`a3d5a5cb` in Freally MIDI Master's history, 2026-12-03

Watched failing first, each half on its own: a third producer relayed
Amy's ask to Ben and Ben's answer back to Amy, and Amy kept Ben's key
under the relay's name (an unknown key-share); and Amy's own ask,
handed back to her, was offered to her as someone else's. 1,606 link
and plugin tests, clippy and fmt green.
- Each proof covers the asker's and the answerer's peer ids
  (length-prefixed, so none can be re-split into another) as well as
  both nonces. A relayed handshake's proofs no longer hold on either
  side.
- An ask or an answer carrying this producer's own key is ignored.
A wire change for the handshake only: both sides must be this build,
which the room already requires (a different build is refused at
Hello). MIDI Master has never been released.
All five of Gemini's critical findings for MIDI Master are now fixed
(S-1, S-2, S-4 in 0268954a; S-5 in f2eabbf6).

### Freally MIDI Master: Plugin: a restored project and an imported file's sound choices clamped before they reach the audio (Gemini's review, S-5, critical)

`f2eabbf6` in Freally MIDI Master's history, 2026-12-03

Watched failing first, each half on its own: a restored infinite gain
reached the part mix as inf, and an imported reverb of 5.0 and drive of
-3.0 were stored as they came. All 1,000 plugin tests and clippy green.
- adopt_session puts the store through PluginSession::migrate before it
  publishes anything: a project the host restores fills the store
  directly (#[persist]), past every clamp, and the gain went from there
  to the host's output bus.
- restore_sound_choices clamps every part's sound before storing it.
  Its note said state::update went through migrate; it does not, and
  the note now says so.

### Freally MIDI Master: Link: three of Gemini's critical findings fixed: a relayed signal in the owner's name, a stranger's frames on the page, a proposal that locked the room (S-1, S-2, S-4)

`0268954a` in Freally MIDI Master's history, 2026-12-03

Each with a test watched failing first; all 572 link tests and clippy
green. Only these three files: this checkout's other changes are
another session's and stay as they were.
- S-1 (room.rs, route): the owner's forwarding branch never asked whom
  a signal was about. A guest could hand the owner a signal "about the
  owner" for another guest, the owner re-wrapped it under its own name,
  and the victim's relayed_by_admitter guard passed: the guest's offer
  was filed under the owner's id. The owner forwards a signal only about
  its sender, and never one about itself. The relays FMM-C02 needs
  (peers three and four) still pass their tests.
- S-2 (live.rs, absorb): every frame was handed to the page before the
  room judged it, so a stranger who never said Hello could put a chat
  line, a roster change or a forced system line on the page. The page
  now hears only frames of this protocol from someone in the room
  (before the frame, as a Leave is, or after it, as a Hello is).
  Frames from seated guests are still the page's to re-check, as before.
- S-4 (room.rs, agreement.rs): one AgreementProposed with id u64::MAX
  moved the proposal clock to the top, the next id wrapped, and …

(the rest: `git show 0268954a` in Freally MIDI Master's history)

### Freally Takelight: Installers: every high finding of Gemini's review fixed, each across the elevation boundary (S-1, S-2, S-3, S-4)

`25c0038` in Freally Takelight's history, 2026-12-03

install-release.ps1 (Windows, one UAC prompt):
- S-1: Quote() escaped trailing backslashes only, so a quote inside a
  value closed the elevated command line's quoting and added arguments
  of its own (another -SumsHash, another -ReleaseDir) after the checks
  before the prompt. It now quotes by CommandLineToArgvW's rules, and a
  folder or file given with a quote or a control character is refused
  before anything (exit 2).
- S-2: as Administrator the run deleted and wrote install.log inside
  the user-writable release folder, through whatever link was there.
  The release folder and every folder above it must be no link; the
  old log's entry is deleted (never what a link points at), and the new
  log is opened CreateNew only, so a link planted since is never written
  through.
- S-3: the elevated run read the user's plugin-install.json and
  deleted, as Administrator, in folders the user can change while it
  waits. It now touches only Program Files: the other copies are found
  before the prompt, by the window that asks for permission, which
  removes them itself once the elevated install is done (each checked
  again for a link the moment before).
install-release.sh (macOS …

(the rest: `git show 25c0038` in Freally Takelight's history)

### Freally Handscore: Song import: a .mid brought in as a whole song is checked against the classics and carries that check, as a clip import does (Gemini's review, S-8)

`db8dc4e` in Freally Handscore's history, 2026-12-03

Watched failing first: a classic's own MIDI brought in through
song_from_midi came back as ImportedMidi { check: None }. Only
import::from_clips ran matching::check (TASK-317; owner instructions
52, 53, 56), so a recognised tune brought in as a whole song carried no
check, and an edit that broke every window of it freed it for export.
song_from_midi now stages the song (Raw), runs matching::check and
carries the check when anything is locked; a song the stage cannot
play is refused, as from_clips refuses one. 598 handscore-core tests
and clippy green. All eight of Gemini's high findings for Handscore are
now fixed.

### Freally Handscore: Plugin host: the host and the handler outlive the plugin on every path, and a plugin refused as no instrument is taken down like any other (Gemini's review, S-2)

`446dade` in Freally Handscore's history, 2026-12-03

Watched failing first (the pinning test: the host was made after the
component). In Vst3Instrument::open the host application and the
component handler were made after the component and the controller, so
an early return dropped them first while the plugin still held their
pointers; a controller's refusal to initialise was not read; and a
plugin refused as no instrument was let go with no setComponentHandler
(null), no disconnect and no terminate.
- The host, its context and the handler are made before the plugin.
- A controller that refuses initialize is not used.
- The NotInstrument check runs on a built Vst3Instrument, which is then
  dropped, so Drop's teardown (handler cleared, disconnected, each
  object terminated once) runs for it too.
No test plugin calls its host while it is released, so the order is
pinned by a test on open's source (the codebase's own way for process
in Wavelyne). The view's field order Gemini raised is already safe:
Drop takes and releases the view before any field drops. All 18
host-process tests green, real_plugins included; clippy clean.

### Freally Handscore: Plugin host: each platform's VST 3 entry point called as the SDK's own host calls it, and every later failure leaves through the exit point (Gemini's review, S-1)

`fc74233` in Freally Handscore's history, 2026-12-03

Watched failing first: a Windows DLL with no InitDll was refused at the
entry point, before its factory was asked for. The same fix as
Freally Wavelyne's (c7cd50de), whose loader this one shares:
- Windows: InitDll takes nothing and is optional.
- Linux: ModuleEntry is handed the library's own dlopen handle.
- macOS: bundleEntry is handed a CFBundleRef made from the bundle, kept
  until the exit point has run and released just after it.
- A module whose entry ran and whose factory was then missing runs its
  exit point before it is unloaded.
All 17 host-process tests green, real_plugins included: the test
instrument is loaded, played and restored as a real VST 3 (and CLAP)
through the new path. clippy -D warnings clean on Windows and,
cross-checked from this PC, on Linux and macOS (not run there).

### Freally Handscore: Installer: the elevated step's script travels in its own command line, never in a predictable file in %TEMP% (Gemini's review, S-3)

`402ddc6` in Freally Handscore's history, 2026-12-03

Watched failing first (the helper did not exist and the installer still
wrote a .ps1). windowsInstall wrote its PowerShell to
%TEMP%\freally-handscore-install-<pid>.ps1 and ran it with -File as
Administrator, so anything running as this user could swap the file in
the moment before the UAC prompt was answered, and it then ran elevated.
scripts/lib/elevate.mjs builds the command: the script as
-EncodedCommand (UTF-16LE, base64, nothing to quote), the declined-
prompt guard of 2026-10-13 kept. The installer writes no script at all.
Tests: the command decodes to exactly the script, uses no -File, and
still exits with the elevated process's code; install-plugin.mjs holds
no .ps1. Checked by hand that PowerShell runs such an encoded script
(not elevated). prettier and eslint clean.

### Freally Handscore: Song: counted before it is expanded, so a small file cannot make millions of notes to be refused (Gemini's review, S-5)

`74d3700` in Freally Handscore's history, 2026-12-03

stage_as checked MAX_NOTES and MAX_DRUM_HITS only after
song.resolved(EXPORT_PASS).flatten() had tiled every section, so a
small project tiling one bar of thousands of notes across a long form
made every note first and was refused afterwards.
expands_to_at_most counts what flatten makes at most, from each
section's clips and how often the engine's own SectionTiling lays each
down, without making any; above MAX_EXPANDED (twice what stage_as can
accept) the song is refused before it is expanded.
The test pins both halves: the count is never less than what flatten
really makes of a generated song (which still stages), and a 512-bar
section tiling a clip of 4,096 notes is over the limit and refused.
The defect is cost, not the answer (the old code refused the same song
after building it), so no run before the fix could show it without
spending the memory it describes. 597 handscore-core tests and clippy
green.

### Freally Handscore: Project files: a note's length and id, the loop, each part's words, the credits and the drum takes bounded on the way in (Gemini's review, S-4, S-6)

`a457396` in Freally Handscore's history, 2026-12-03

Watched failing first: a note u32::MAX long passed is_sound. Every bound
below is broken one at a time on a sound fixture in the new test.
- S-4: a note may be no longer than the song (it hung the fingerpicked
  guitar: k * eighth wrapped in u32 and the loop never ended); that loop
  now counts in u64 as well.
- S-6: a note never has the last id (the next id overflowed); the loop
  is at most MAX_LOOP_TICKS, 1024 bars of 32 whole notes; each part's
  words appear once, as each part does; Session::is_sound checks the
  credits' bounds; a drum take's layers are counted and each hit has a
  length and starts inside the longest loop (quantised overflowed).
596 handscore-core tests and clippy green. Left for Handscore's own
session from S-6: ppq == PPQ, start-tick ordering, and the caps on
Classic's mix and lyrics and generation.chords.

### Freally Handscore: Drums: a hit past every tick of a .mid is left out, never panicked on (Gemini's review, S-7)

`448793e` in Freally Handscore's history, 2026-12-03

Watched failing first: at one tick a beat, a hit far enough in was held
to u32::MAX and `start + 1` overflowed ("attempt to add with overflow"),
a panic from a 35-byte file. The end is now start.saturating_add(1), and
the hit falls outside the loop like any other. Test only otherwise.

### Freally Unloop: Security: what comes from outside, a project's history and another instance's plan, held to a file's rules (Gemini's review, S-5, S-6)

`55147be1` in Freally Unloop's history, 2026-12-03

Each with a test watched failing first; 813 tests of the four crates
green, clippy clean across the workspace.
- S-6: a project's undo history was loaded unchecked, and Undo or Redo
  applied what it held past every check the live state gets (an
  arrangement named past any file's limit came into the shelf). Every
  entry's inputs and shelf operations are checked on load now
  (History::entries, ShelfOp::check, one check_entry shared with the
  shelf's own check), and Shelf::apply checks each operation too.
- S-5: an automation point was held to no length (one at u64::MAX
  passed, and the MIDI export stepping to it never ended): every point
  must lie inside the record, on adding and on loading, and the export's
  step can no longer wrap. The edits' tombstones, section names and
  locks are counted (only what was held was), and a move names each part
  once. A plan from another instance has its edits checked like a
  file's.
All nine of Gemini's high findings for Unloop are now fixed.

### Freally Unloop: Web app: the service worker keeps to its own folder and its own caches (Gemini's review, S-8)

`2c4a54b9` in Freally Unloop's history, 2026-12-03

- It answered every same-origin GET; freallyproducts.com is shared with
  the other Freally sites, so a sibling app's requests went through it.
  It lets anything outside its scope pass now.
- It cached any ok response, a 206 part among them; it keeps only a
  whole (200) ordinary response.
- It served .wasm, and the shell's fallbacks, from any cache on the
  origin; only from this build's own engine and shell caches now.
Three tests run the real worker against stand-in globals (it is a
classic script, no exports), each watched failing first; the whole unit
suite green (696, 1 skipped), types, lint and format clean.

### Freally Unloop: Security: six of Gemini's high findings fixed (S-1, S-2, S-3, S-4, S-7, S-9)

`612f07b0` in Freally Unloop's history, 2026-12-03

Each with a test watched failing first.
- S-1 (render/decode.rs): a WAV whose data chunk comes before its fmt
  chunk is malformed (the scan once ended there with the format
  unchecked), and a fmt, COMM or SSND chunk too short for its fields is
  refused, never read on into the next chunk's bytes.
- S-7 (render/decode.rs): a tag's text is read from its first 4 KiB
  only (a 512 MiB chunk of bad UTF-8 became 1.5 GiB of U+FFFD before);
  an ID3 frame is passed over by its id before anything is copied or
  resynced (cover art never is); a Vorbis comment list stops at the file
  structure cap, keys read as bytes.
- S-2 (plugin/stems.rs): files still arriving count toward the 8-file
  cap, and a file's bytes grow as they come, never reserved from what its
  first chunk declares (128 MiB for a 16-byte message, per upload id).
- S-3 (plugin/export.rs): the loop extender is held to Print's own
  length (20 min) and a real source rate, with checked arithmetic (512
  bars of 32/1 at 20 BPM and 192 kHz asked for ~302 GB).
- S-4 (tiling/edits.rs, perform/types.rs): the sections' bars, the
  resize and insert sums and the split edge are checked; a section's end
  saturates. Lengths that …

(the rest: `git show 612f07b0` in Freally Unloop's history)

### Freally Flipcopy: Studio: a saved sampler or kit is heard again, not the render before it (Gemini's review, B-2)

`39a3dd9` in Freally Flipcopy's history, 2026-12-02

Editing a sampler's knobs, root note or sample, or a custom kit's pads, saves it in
the instrument library and asks the Studio to hear the edit again. The render's
cache key held the edit, its revision, the audible parts and the copy's settings,
which name a sampler or kit by id only. So the key did not change, and the Studio
replayed the render from before the edit, even after Stop and Play. The library's
samplers and kits are now in the key. Favourites and samples stay out, so starring
does not re-render.

Test: a saved sampler or kit is heard again (watched failing first; the same test
checks that hearing again with nothing changed keeps the render). Studio vitest 15
of 15; prettier and eslint clean. Reviewed by Claude (simplify, code review,
security review) before this push.

### Freally Flipcopy: Piano roll: a dragged or left-resized note stays selected (Gemini's review, B-6)

`0075bd4` in Freally Flipcopy's history, 2026-12-02

A note's id is its start tick and pitch, so moving a note (or resizing it from its
left edge) gives it a new id. The pointer's commit left the selection holding the
old ids, so the next drag, Delete or transform found nothing selected. The
keyboard's move already called reselect; the pointer now does too, after a move
(a copy still selects only the copies) and after a left-edge resize.

Test: keeps a note selected after dragging it (watched failing first: the
selection kept "0:84" for the note now at 960). Piano roll vitest 230 of 230;
PianoRoll.tsx prettier and eslint clean (the test file was not prettier-clean
before this change, and is left as it was). Reviewed by Claude (simplify, code
review, security review) before this push.

### Freally Flipcopy: Combo: a row picked from a filtered list is the one chosen (Gemini's review, B-3)

`d50fb43` in Freally Flipcopy's history, 2026-12-02

The combobox's list is portalled outside its root, and the click-away listener
asked only whether a press landed inside the root. A press on a row was taken for
a click away: the row was chosen, then the listener committed the best match for
what was typed over it ("Tra", press "Trap Soul", get "Trap"). A press on the
list's scrollbar closed it the same way. Presses inside the list are no longer
clicks away.

Test: a row picked from a filtered list is the one chosen, called once (vitest,
watched failing first). Flipcopy vitest 1091 of 1091 (1 skipped); prettier and
eslint clean. Reviewed by Claude (simplify, code review, security review) before
this push.

### Freally Flipcopy: Update question at start-up no longer silences shortcuts (Gemini's review, B-7)

`ff176f5` in Freally Flipcopy's history, 2026-12-02

The start-up banner "check for updates when Flipcopy starts?" is non-modal, but
it said role="dialog". modalIsOpen() treats any visible dialog as a blocking modal,
so while the banner showed, every shortcut that steps aside for one (Ctrl/Cmd+1/2
tab switching, the Studio's undo and redo) went dead. The banner is now a labelled
region.

Test: the update question leaves the shortcuts working while it asks (vitest,
watched failing first). Prettier clean. tsc --noEmit reports errors only in the
untracked src/components/library/ (work left from 2026-10-27, not touched here).
Reviewed by Claude (simplify, code review, security review) before this push.

### Freally Flipcopy: Licence check reads SPDX brackets: a required licence can't hide behind an OR (Gemini's review, B-8)

`e73d8ad` in Freally Flipcopy's history, 2026-12-02

check-licences' permitted() stripped every bracket before splitting on OR and then
AND, so `Unlicensed AND (GPL-3.0 OR MIT)` read as `Unlicensed AND GPL-3.0 OR MIT`
and passed on MIT alone, though Unlicensed is required either way. It is now a
small SPDX expression parser (scripts/lib/spdx.mjs): AND binds tighter than OR,
brackets group, `A WITH exception` is one licence, the old `A/B` means OR, and an
expression that does not parse is not permitted.

Test: an SPDX expression against the allowlist (OR, AND, brackets, WITH,
malformed; the bracket and malformed cases watched failing against the old rule).
scripts/lib vitest green; check:licences --check passes (with the notices refresh
in the next commit). Reviewed by Claude (simplify, code review, security review)
before this push.

### Freally Flipcopy: Saves at once each land whole: one staging file per save (Gemini's review, B-4)

`d3587e2` in Freally Flipcopy's history, 2026-12-02

write_atomic staged every save of a file to the same <file>.json.tmp. prefs.json,
eula.json, library.json and strips-v2.json are shared by every plugin instance in
a DAW, the standalone app and their background threads, so two saves at once
renamed each other's half-written file or found it already gone. Each save now
stages to its own file (process id and a count), made new (create_new), flushed
with sync_all before the rename, and taken away again if the save fails.

Test: saves at once each land whole (8 threads x 40 saves of 64 KiB; watched
failing first: saves failed). freally-flipcopy-plugin 516 of 516; clippy -D
warnings clean; rustfmt clean. Reviewed by Claude (simplify, code review, security
review) before this push.

### Freally Flipcopy: Monitor scales the preview voice too (Gemini's review, B-1)

`ae5172e` in Freally Flipcopy's history, 2026-12-02

The Monitor parameter is documented to scale everything Flipcopy adds to the
output, the preview voice and the machine sounds, from -60 dB to +6 dB, and never
the track's own audio. AudioCore passed it to the machine sounds only, so turning
Monitor down in a DAW left the preview at full level. PreviewVoice::process now
takes the per-sample monitor gain and applies it after the fade, as the machine
sounds do. An empty slice is unity, which the integration tests' calls use.

Test: the monitor scales the preview (watched failing first: half the monitor
left the preview at full level). freally-flipcopy-plugin 515 of 515, the real-time
no-allocation test included; clippy -D warnings clean; rustfmt clean. Reviewed by
Claude (simplify, code review, security review) before this push.

### TASK-1212: FL Studio 20's fixes read; FL 20–26 whole in the register (known_bugs_fl.py); Logic and Pro Tools left

`dbad59b2`, 2026-12-01

### TASK-1212: FL Studio 21–26's fixes read (known_bugs_fl.py); FL now counted among the DAWs read (9); FL 20 next

`1460c0e9`, 2026-12-01

### TASK-1212: Live 12 and the 12–13 betas' fixes read; Live is read whole (8.2–13.0b28) in the register

`1530f195`, 2026-12-01

### TASK-1212: Live 11's fixes read (Live 10–11 now in known_bugs_live1013.py); Live 12 and the betas next

`c3e05ce2`, 2026-12-01

### TASK-1212: Live 10's fixes read: 27 register entries gain Live 10 versions (known_bugs_live1013.py); Live 11–13 next

`ac266f51`, 2026-12-01

### TASK-1212: REAPER 7.0–7.85's fixes read; the REAPER module covers 0.20–7.86 whole (120 register entries carry its versions)

`f07bdef4`, 2026-12-01

### TASK-1209: REAPER 5.0–6.83 read (7.86 before): 98 register entries gain REAPER's versions, KB-330–KB-343 new; the register re-rendered (215 bugs under 53 tasks, counts over 8 DAWs); 4.x and older left

`e44c89d6`, 2026-12-01

### Wavelyne: the shared kits re-synced from Freally Bugs' renamed, re-sealed sources; the docs site's translations re-keyed to the renamed English (every key reproduced from the old text, nothing re-translated)

`c0500281`, 2026-12-01

### Wavelyne: the shared kits re-synced from Freally Bugs' renamed, re-sealed sources; the docs site's translations re-keyed to the renamed English (every key reproduced from the old text, nothing re-translated)

`efe6d610`, 2026-12-01

### Freally MIDI Master: Oscillate is now Freally Wavelyne: every mention renamed, the shared kits re-synced from Freally Bugs, the docs site rebuilt with its translations re-keyed (owner, 2026-12-01)

`4639aaf0` in Freally MIDI Master's history, 2026-12-01

### Freally Takelight: Oscillate is now Freally Wavelyne: every mention renamed, the shared kits re-synced from Freally Bugs, the docs rebuilt with their translations re-keyed (owner, 2026-12-01)

`92e3ee1` in Freally Takelight's history, 2026-12-01

### Freally Takelight: Oscillate is now Freally Wavelyne: every mention renamed, the shared kits re-synced from Freally Bugs, the docs site rebuilt with its translations re-keyed (owner, 2026-12-01)

`1b1b952` in Freally Takelight's history, 2026-12-01

### Freally Handscore: Oscillate is now Freally Wavelyne: every mention renamed, the shared kits re-synced from Freally Bugs, the docs rebuilt with their translations re-keyed (owner, 2026-12-01)

`4bd0a90` in Freally Handscore's history, 2026-12-01

### Freally Unloop: Oscillate is now Freally Wavelyne: every mention renamed, the shared kits re-synced from Freally Bugs, the docs rebuilt with their translations re-keyed (owner, 2026-12-01)

`9be20118` in Freally Unloop's history, 2026-12-01

### Freally Flipcopy: Security fixes from Gemini's review, each checked first; the build mended after the rename (2026-12-01 night)

`19a4602` in Freally Flipcopy's history, 2026-12-01

- S-1 (critical, latent): pages.yml uploaded the site repository whole, and since
  2026-11-30 that public repository tracks the planning docs too. It now drops exactly
  what Freally Bugs' publish.py never publishes (Markdown, *.bak, vision.json,
  *.records-<date>*, private/, research/, .claude/, .agents/) before the upload; the gate's
  test pins the step. Nothing leaked: Pages is off for this repository and the workflow
  last ran on 2026-09-30, by hand. Its header no longer says the site repository is
  private.
- S-2 (high): glass_place, in a shipped build, places only a file the page was shown (a
  browser root's, Recent's, a copy), as every other path-taking command; a test build
  still may (the app leg's fixture clip). It could probe any path and slip one into
  Recent, which known() then trusted.
- S-3 (high, partly): the Linux CI image checks clap-validator's and pluginval's archives
  against the SHA-256 their install actions pin before unpacking them (both hashes
  checked against the real archives tonight). Not changed: NodeSource's setup script
  (TLS, then a GPG-signed apt repository, the same trust as setup-node) and the
  rust:bookworm tag (a digest pin would …

(the rest: `git show 19a4602` in Freally Flipcopy's history)

### Freally Flipcopy: Oscillate is now Freally Wavelyne: every mention renamed, the shared kits re-synced from Freally Bugs, the docs rebuilt with their translations re-keyed (owner, 2026-12-01)

`b1c021c` in Freally Flipcopy's history, 2026-12-01

## 2026-11

### M14.7: Ableton Live 8.2-9.7.7 read - TASK-1310; 24 new known bugs and Live's counts on 35 more, rendered under their features

`99f59a8c`, 2026-11-30

### M14.7: Digital Performer 12 read from MOTU's own page - TASK-1300 (its fixes ship only inside the installer)

`54c7c0c8`, 2026-11-30

### M14.7: known bugs from the field - 177 fixes from six DAWs filed under 50 Wavelyne feature tasks, counted, with the fix in Wavelyne's own stack (owner's rule of 2026-11-30)

`81d7c6b6`, 2026-11-30

### M14.7: eight items already planned in M14.5 marked so and pointed at their tasks (808h, 821, 818, 824, 826, 877, 879, 882, 886); a wrong pointer (801) fixed

`2affc12c`, 2026-11-30

### Freally MIDI Master: ci:linux: the crash log's names are checked by the frame that took the stack

`f651de8a` in Freally MIDI Master's history, 2026-11-18

The re-run of ci:linux's cargo test (20:09) passed the module assertion
(4b95b059) and failed the next: the stack holds no frame named for the
test itself. On Linux that frame is folded into the test harness's call
(frame 2 is the harness's call_once), so the check that a build carrying
names keeps them now looks for the frame that took the stack,
crash::stack, which every platform's trace holds.

### Freally MIDI Master: ci:linux: a crash log's frames say module and offset where the platform gives a frame's module

`4b95b059` in Freally MIDI Master's history, 2026-11-18

ci:linux (19:33, the first since 01ef7ab2 of 2026-11-16) failed one test
of 928: every_frame_of_the_apps_own_code_gives_its_module_and_offset.
On Linux `backtrace` gives a frame no module base (module_base_address is
Windows'), so a frame keeps its address and its name, and no frame can
say `plugin+0x...`. The module form is what Windows needs, where a
release build carries no names; the test now asserts it on Windows only,
and its other checks (each frame numbered, each with a place, the names
where the build carries them) on every platform.

### Freally MIDI Master: ci:local's two red gates: the lint read Claude Code's own folder, and two tests had gone stale

`2569cab0` in Freally MIDI Master's history, 2026-11-18

ci:local on 41838f16 (16:32): 32 of 34 gates green.

lint: `eslint .` read .claude/skills/, where a skill copied in at 15:52
today (gitignored, not the app's) brought CommonJS scripts. '.claude' is
ignored with the other folders that are not the app's source.

(the rest: `git show 2569cab0` in Freally MIDI Master's history)

### Freally MIDI Master: ONE EULA FORM: the agreement is the fleet's form from Freally Bugs/eula-kit

`45a7e0e5` in Freally MIDI Master's history, 2026-11-17

TASK-257. The owner, 2026-11-17, relayed by the Havoc Software session:
"i want all the EULA forms to be uniform across my apps like in Freally
File Manager, not all different from one app to the other"; "tell MIDI
Master to change its EULA form now, instead of testing with the old
one".

(the rest: `git show 45a7e0e5` in Freally MIDI Master's history)

### Freally MIDI Master: The app leg's build keeps a panic for the next launch, as a keyed build does

`cf738a80` in Freally MIDI Master's history, 2026-11-17

Found by the app leg's panic door (@report.panic, 2026-11-17): the leg's
build reports with a key of its own (report::global hands it
e2e::reports), but the panic hook's keeping (keep_crashes, and the
standalone's keep_hardware_fault) asked only for the product's key, so in
that build a panic left its crash log and never the kept crash
(crash-pending.json) the next launch offers to report. The leg could not
prove the path a keyed build takes.

Both now ask keeps_crashes(): a product's key, or the leg's build. A
product build is unchanged.

Watched red: the spec's `crash-pending.json` check, on the release
window's real panic. clippy -p plugin (--all-targets, and --features e2e)
-D warnings clean; report::tests 17 of 17.

### Freally MIDI Master: A native panic's crash log names its thread and gives every frame its module and offset

`01ef7ab2` in Freally MIDI Master's history, 2026-11-16

Found by the app leg's panic door (@report.panic, 2026-11-16): the release
window's crash log said where and why, but not which thread, and every
frame of its stack read `<unknown>`. A release build on Windows carries no
names (they are in its symbols file, which never ships), and std's
backtrace then gives nothing a developer can read again.

crash.rs: the log opens "thread '<name>' panicked at …", as Rust's own
hook does, and its stack is a frame a line with its place: the app's own
frames as `standalone+0x…` or `plugin+0x…` (the binary whose symbols turn
them back into names), another module's as its load address and offset,
then the frame's name wherever the build carries names. Through the
`backtrace` crate, pinned to the 0.3.76 Cargo.lock already resolved.

The spec: the thread's line, more than one own frame by module and
offset, and no `<unknown>`; each fails on the first run's real crash log.
⚠ And a window it took down comes back in its `finally` whatever failed:
the first run's failure left eight later tests with no window at all.

(the rest: `git show 01ef7ab2` in Freally MIDI Master's history)

### Freally MIDI Master: A native panic's crash log gets its test: the e2e build's panic door, and @report.panic in the release window

`81d05570` in Freally MIDI Master's history, 2026-11-16

The last open Live-To-Do row (§25, 2026-11-14): a native panic's file must
name a kind and a stack, not just 0xc0000005. @report.panel-crash proved a
page crash's; nothing could make the native kind on purpose.

POST __e2e/panic (the e2e build only; the shipped one carries no door) panics
for real on a thread of its own, a moment after its answer goes out. The
panic hook writes the crash log (the panic and Backtrace::force_capture) and
the kept crash; a release build aborts, so the window ends.

e2e/app/report.spec.ts @report.panic: the log appears, naming the app and
its version, "kind: panic", when, the panic's words and its thread, and a
stack of frames, never a bare address; the window is started again on the
same profile (restartApp), Settings tells of it, the kept crash is there to
report, and it is put away. A new coverage row, report.panic, not in WebKit
with why (226 features; check-app-coverage green, and --webkit). Run at the
next app leg.

### The gates of M12-M14, run 2's reds fixed: 0.20.0, shared-v31, the changelog in 18 languages

`ae0d6873`, 2026-11-15

Run 2 of ci:local --slow (26 of 37 green) left eight reds. Each one is fixed here:

(the rest: `git show ae0d6873`)

### The oversampler's half-band stages read fixed windows: the same bits, a round trip in under half the time

`908f4954`, 2026-11-15

interpolate and decimate summed each group of four outputs by indexing the
line per tap; they now take the group's two 19-sample windows and the 16 taps
once, as arrays of known length (split_first_chunk), so nothing in the inner
loop is bounds-checked. Each output's sum is the same products added tap by
tap in the same order: the same bits for every device that oversamples
(the_interleaved_stages_are_the_ring_stages_to_the_bit).

Measured on the P-cores under bench.lock, base and this back to back:
- the Saturator's 48 round trips a tick alone, per 128-frame block:
  8x 808-811 -> 360-385 us, 16x 1737-1774 -> 764-768, 4x 364-374 -> 163,
  2x 121-124 -> 64;
- Wavelyne Saturator at its heaviest (the M13 bench's held setting):
  2899.7 -> 2465.8 us and 2914.6 -> 2531.7 us (x0.85-0.87); six more
  alternations 2863-2912 -> 2450-2477. Still over its line (92-95 %):
  the owner's options are in the budget-saturator report.

(the rest: `git show 908f4954`)

### TASK-655: the M13 devices' budget bench, the heavy paths made cheaper, and three safety fixes

`b02e0446`, 2026-11-15

The bench (tests/the_m13_devices_within_their_budgets.rs, run alone by
cargo-test-parallel): every other M13 device at its heaviest, a mean per
128-frame block against a quarter of it, its best quality printed; and an
ignored explore_the_heaviest search that times the held setting beside each
trial (before and after) so a busy machine does not read as a heavier
control. Guitar Amp's held model is Modern High Gain (15) and the Reverb's
input echoes Rising (6), the heavier of each by that search.

(the rest: `git show b02e0446`)

### TASK-653: the Shaper, Lo-Fi and Stutter presets composed as the fixed devices deserve

`2ebf541d`, 2026-11-15

The library pass had composed around four device faults; with them fixed, the
values the workarounds took away are back, then re-levelled and re-cut by the
gate's own measure.

(the rest: `git show 2ebf541d`)

### Freally MIDI Master: The changelog: the Chords tab's reroll, Feel's timing, country basses, Default sound, the envelope on a modelled instrument, four synth fixes, 125 %, plain words and the doctor's dialog, in eighteen languages

`c59fc31e` in Freally MIDI Master's history, 2026-11-15

Ten lines for the night's changes (d8b67748, b6c553fe, da402465, b2546249,
596eb27a, 4e9e54a1, 2d977c4e, 2a350756, 8e194693), each in its language's
own words; the docs site built and its five gates green.

### coverage.json: M12–M14's features, and the night's found fixes, look and speed

`7b8d91b4`, 2026-11-14

The three phases' 84 new entries and 34 joined (TASK-679's scan), plus
TASK-679A's shell.no-outbound, TASK-648's devices.doubler.voices, and
tonight's: shell.device-choices, project.widened-lanes,
devices.effects-hear-notes, shell.no-overlap, shell.box-spacing,
devices.grid-named (TASK-679E); devices.faces.look and
devices.cards.look (TASK-679C); perf.idle, perf.ram, perf.ram-growth,
perf.ui-frames and perf.startup (TASK-679D). 650 features,
check-app-coverage green; the leg itself is built in Phase MR.

### C7: the amp line's red tests fixed, and one antiderivative mean in the amp crate

`df4f58de`, 2026-11-14

- Wavelyne Cabinet: the twenty-six told apart (every pair over 1.5 dB apart
  somewhere from 60 Hz to 8 kHz); a bass driver resonates at 0.6 of a guitar
  driver's size (heavier cone, looser suspension), so the bass cabinets reach
  lower; the unused Ported constant gone, the original comparison kept.
- Wavelyne Amp Head: the models' makeup measured against the Classic
  (-2.8 dB, from 12); Wavelyne Guitar Amp: the heads' makeup measured against
  the Crunch (-11.5 dB, from 6). Each level test now names every model's level.
- Tests made to test what they say: Input Channel compared bit for bit (the amp
  compresses, so twice the input is not twice the output); the Rectifier tried
  both ways (a model's own rectifier is As Designed); Sag tried with the power
  section working; the cabinet in the path by its shape, not its level; more
  gain is more distortion at a level each head plays clean at a tenth.
- wavelyne-amp: every bend but the Shaper (the pedals' clips, the dead zone,
  the power valves, the pentode knee, the triode stages) averaged by one
  `dsp::Mean`, never five copies; the octave pedal's divider a per-sample step,
  so a host can take the octave below alone (the same …

(the rest: `git show df4f58de`)

### Freally MIDI Master: The changelog: the transport, the drum grid and Re-Dream, and three more pad fixes of 2026-11-14, in eighteen languages

`6bebb07c` in Freally MIDI Master's history, 2026-11-14

The late fixes of the day: Stop's marker, the standalone's metronome, a
take at another clip's tempo, a long pitch drag, a .mid's key in the rack,
a left-out lane's switch, a pad edit's undo, the slide line. Translated in
each language's own voice; the docs site built and its five gates green.

### Freally MIDI Master: The app leg's findings fixed in the app today are plain tests: a long pitch drag, a left-out lane's switch, a pad edit's undo, the slide line, a .mid's key, the metronome's tempo, Stop

`266f3e98` in Freally MIDI Master's history, 2026-11-14

### Freally MIDI Master: The synth's infinite-gain test sets its infinity, and ci:local's excerpt of a red gate starts at the failure

`cfdee375` in Freally MIDI Master's history, 2026-11-12

cargo test --workspace failed one target, synth's hostile_patch:
jsonschema turns on serde_json's float_roundtrip, and with it `1e39` is
refused as out of range for an f32 instead of read as infinity, so the
test's file door panicked before the engine ran. A refused file is safe;
the test now hands the engine the infinity directly, so the guard is
tested whatever serde_json is built with. Watched red with the guard in
engine.rs removed. Oscillate: "synth ok"; it reaches Oscillate with
shared-v28.

Finding that took a 49-minute --no-fail-fast run, because ci:local's
excerpt matched "0 failed" in the first passing crate's summary and
printed passing tests. The excerpt moves to scripts/ci-excerpt.mjs, counts
only a non-zero failure, and its test (built from today's output) was
watched red on the old pattern.

### Freally MIDI Master: The changelog: rooms of two, MixSir's whole stage, the web app, safety, the 808s, kept sounds, exports, the kit panel, the meter and the RC mark's fixes, in eighteen languages

`6911a0ce` in Freally MIDI Master's history, 2026-11-12

Seventeen entries for a producer under [Unreleased] (2026-11-11 and
2026-11-12), above the 2026-11-02 ones, translated into the seventeen
other languages in each one's own voice; the docs site built and its five
gates green (private docs, shortcuts, site, no downloads, roster).
README: the collaboration helper is built and installed now, and a room
contacts a STUN server once when opened or joined.

### Freally MIDI Master: The RC mark, partition 6 (the collaboration helper): a Leave keeps a paired phone, and the phone's listener cannot be frozen or crashed from the Wi-Fi

`f84c059f` in Freally MIDI Master's history, 2026-11-12

Each fix watched failing first.
- Leaving a room ended the helper and took a paired MixSir phone down:
  a companion flag holds it as presence does, and the plugin keeps the
  link while a phone is live. collab::close held the link lock up to 3 s
  (a listening phone lost seconds at every Leave): it takes it per read.
- MixSir's listener, from anyone on the Wi-Fi without the token: an
  answer to a phone that stopped reading froze the room, the voice and
  the control channel (every answer goes out on its own thread); a
  declared body that never came froze the loop; a huge declared length
  crashed the helper (capacity overflow; never dropped, never read).
- Two phones on /live.pcm split one stream (a queue each).
- A joiner never dialled a guest seated above it; a refused joiner waited
  ten minutes for a vague sentence (the refusal is sent and said at once,
  and a closed link is said too).
- The control door answered handshakes one at a time (a silent local
  caller made the plugin start a second helper): a thread each, at most
  16. A port taken by another program after an update read as "different
  builds" for ever.
- An offer that stopped part-way left staged pieces for …

(the rest: `git show f84c059f` in Freally MIDI Master's history)

### Freally MIDI Master: The RC mark, partition 12 (the browser leg, the configs and the docs site): twenty specs that could pass on a broken feature now cannot

`1f1095be` in Freally MIDI Master's history, 2026-11-12

Each strengthened assertion watched failing on a sabotage. Among them: a
cut-and-paste check that compared a count with itself; an export chip
and the R re-roll proven only by nothing happening (now a planted refusal
must be said); a font check that answers true with no face; a lock that
passed doing nothing (the mock answers one take for every seed); a
roster badge selector nothing renders since the roster became a combo; a
font loop over a resource buffer that held no font; "renders with no
backend" run against the full mock; an a11y baseline matched by
substring; a rail-keys artist the mock does not have.
- FMM_E2E_PREVIEW built the mock page into dist/, the folder the plugin
  embeds: it builds to and serves from target/e2e-preview
  (scripts/playwright-preview.test.mjs, watched failing).
- The keyboard and part-fx no-instrument specs reach a part with no
  instrument honestly (pickWithoutStyleSounds): since a style's sounds
  are the parts' own, a style picked gives every part one.
- The velocity lane's helper scrolls the lane into view (at 1600x900 with
  the knob row and docked keyboard up, its low caps are below the
  editor's fold) and asserts nothing lies over it.
- The …

(the rest: `git show 1f1095be` in Freally MIDI Master's history)

### Freally MIDI Master: The RC mark, partition 4 (the synth): nine fixes for hostile patches and host rates, and no sound moved

`93b18597` in Freally MIDI Master's history, 2026-11-12

Each fix watched failing first (synth/tests/hostile_patch.rs and a unit
test in engine.rs); 202 renders across every engine and kind, wavetable
variants, the FX and the controllers are bit-identical before and after.
- A nonsense host sample rate (NaN, 0, negative, 1, infinite) panicked in
  a clamp, which aborts the host: sane_rate.
- An infinite gain or route amount from a file sent NaN to the host: the
  final output takes any non-finite sample to 0.
- Delay feedback (no ceiling) and reverb size/damp past their stable range
  ran away to infinity: clamped to what the library authors.
- The mod matrix had no bound per sample: 64 routes are read.
- A delay time of 0 echoed four seconds late; an EQ set flat and moved
  again clicked out stale state; a new unison count missed a held note's
  cache; a NaN EQ band rebuilt its filters every block.
Simplified, bit-identical: envelope coefficients worked out on change, one
filter coefficient set for both channels, a zero cutoff shift skips its
powf, Pitch Mod's reverb recomputed once, shared helpers for a bend and a
grain read, dead fields and methods no sibling app calls.
Held back from the working tree while Freally Oscillate's …

(the rest: `git show 93b18597` in Freally MIDI Master's history)

### Freally MIDI Master: The RC mark, partition 5 (extract, encode, drag, match, report, services, tools): nine fixes

`357db093` in Freally MIDI Master's history, 2026-11-12

Each watched failing first, unless said.
- A WAVE_FORMAT_EXTENSIBLE 32-bit float WAV decoded as integers (full-
  scale noise): the sub-format GUID decides; an extensible file that is
  neither PCM nor float is refused rather than read as PCM.
- The pattern-stems spill wrote over files in place, so a failure part-way
  left them replaced: overwritten files are set aside and put back on
  failure, the folder taken back if spill made it (signature and success
  output unchanged). A failed spool gives its folder back. A render that
  panics is reported failed, never "preparing" for ever (Flipcopy and
  Oscillate unwind).
- WAV/AIFF size fields wrapped above 4 GiB: they saturate.
- The crash report's home-folder strip matched a bare prefix (/home/al
  turned /home/alice into ~ice) and could split a character inside the
  panic hook: whole folders, on the path's own bytes.
- The presence service's sweep alarm was pushed back by every publish, so
  a busy shard never swept and its table grew without bound.
- kitgen wrote no pad byte after an odd-length data chunk.
- Windows drag: an HGLOBAL leaked when SetData or GlobalLock refused it
  (no test can make those fail; compiled and …

(the rest: `git show 357db093` in Freally MIDI Master's history)

### Freally MIDI Master: The RC mark, partition 2 (the library): ten fixes, and not one factory sound moved

`364ecf34` in Freally MIDI Master's history, 2026-11-12

Each fix watched failing first; every patch (1,648 instruments x 69
genres x seven variations, both voices) fingerprinted before and after:
identical.
- An instrument library that could not be read loaded as writable, so
  the next save replaced the producer's whole library with one edit:
  only NotFound is empty; any other error is not writable.
- /\server\share\kick.wav passed as a local path (Windows reads it as
  UNC and sends credentials): refused.
- Two saves at once lost an edit and shared a temp file: an exclusive
  lock around read, edit and rename.
- PatchHandoff could free a patch on the audio thread (send collects
  first, a full park slot leaks rather than drops).
- An EQ of 1e39 became null and the session refused to reopen; an
  EQ-only part was dropped from the project.
- Removing a sample left its sounds' stars behind; sampled kits ignored
  Normalize; an authored melody could not be octave-echoed; a clip
  rendered at a rate the audition cache had left was kept.
Simplified: 14 archetype arms that never run, dead generate /
randomize_for_pack / slot plan / Tone::description, index_of_* as a cast
instead of a 1,648-long scan (a full fingerprint run 37 s to 15 s), …

(the rest: `git show 364ecf34` in Freally MIDI Master's history)

### Freally MIDI Master: An export's undo never loses a file it overwrote; Save As is atomic; a failed cloned kit leaves no folder

`756b73a5` in Freally MIDI Master's history, 2026-11-12

Found by the RC mark's plugin review, each fix watched failing first.
- A cancelled or failed song-stems re-export deleted the producer's
  earlier stems (the undo removed every path the run wrote, overwritten
  ones included, and a folder that was already there). Placed sets an
  overwritten file aside, puts it back on undo, deletes only what the run
  created and removes only a folder it made; a finished run drops the
  set-aside copies.
- Save As rewrote the .mid in place (a crash left a torn file): temp
  beside it, then rename.
- reference::write_kit left a half-written cloned-kit folder on error.
Not fixed, outside the batch: the pattern-stems export (freally_drag::spill)
also overwrites in place with no undo.

### Freally MIDI Master: The RC mark, partition 1 (the plugin): four security holes and twelve bugs, fixed

`bf5bc41f` in Freally MIDI Master's history, 2026-11-12

Each with a test watched failing, unless said.
Security:
- A \??\UNC\ path passed refuse_remote (one leading backslash, no Path
  prefix) and the kernel would have authenticated to a stranger: refused.
- A project's library root of /home/mike/../.. counted as two folders
  deep and canonicalised to the drive: any `..` is refused.
- Any document the webview navigated to (a file dropped on the window,
  a link) could drive the whole bridge (ACAO *): __rpc and __e2e answer
  only calls from the page's own origin.
- doctor_search and doctor_repoint walked or statted network folders.
Bugs:
- redream_song varied a page-sent song unchecked (check_song, as the web
  build).
- A project's resolved samples never reached the pads (rebuild rewrote
  the store from what was loaded) while "missing" reported success.
- A preview Pause with the transport stopped was hard-cut and the next
  row began with the old tail (the fade counts as active).
- The audio callback could free a parked kit or patch (send collects).
- The crash notice was refused before the shelf had a name.
- Re-pointing a folder also re-pointed its namesakes (Drums2).
- A missing naming fact trimmed separators badly ("- …

(the rest: `git show bf5bc41f` in Freally MIDI Master's history)

### Freally MIDI Master: The RC mark, partition 9 (the Browser, the Kit panel, the rails, Settings and the web app's frame): thirteen fixes, each with a test watched failing

`39b56000` in Freally MIDI Master's history, 2026-11-12

- Kit panel: a row's own busy flag shadowed the panel's, so during
  another lane's dialog or a batch import every other row stayed live.
- Pads: with another lane soloed, a pad read "Unmute" and pressing it
  muted it (the label followed audibility, the press the lane's mute).
- Combo: typing reset the highlight to the first row, so clearing the
  roster box put "Original Workflow" under Enter; a row click could be
  overruled by the click-away commit.
- The web app's take-away strip never redrew on Generate (no Download on
  the first take); a drag during staging carried the previous file, a
  failed prepare still downloaded, and an edit that kept the note count
  reused the stale file.
- The bar.beat readout and the metronome dots assumed 4/4.
- A pad edit's audition played after Escape closed the editor.
- Search everywhere's poll never stopped, and a late reply put closed
  results back.
- A cancelled touch left a toggle key drawn pressed; the shortcut search
  kept showing a remapped key's old chord; the All parts drag image was
  scaled to the first part.
Simplified: the unused SearchBar and its CSS deleted, dead rail-tab
rules, a copy of totalBars, a double lookup and a …

(the rest: `git show 39b56000` in Freally MIDI Master's history)

### Freally MIDI Master: The RC mark, partition 3 (the engine and its web build): five fixes, each with a test watched failing

`57613c2b` in Freally MIDI Master's history, 2026-11-12

- In the web app a drum pad's click played the drums part's melodic
  synth at the GM note and held it for ever; after eight clicks every
  click was refused. The lane is struck on the drum machine's own voice.
- A through-composed MIDI file over 128 bars imported as one section
  whose clips no song can hold, so it could not be armed, played or
  exported: the section block is capped at MAX_BARS.
- An authored timing jitter past f32's range, or authored weights that
  sum to infinity (modes, the chord family and extensions, the song's
  form), panicked the RNG, which aborts the host: both fall back.
- The tab's redream_song varied a song unchecked: check_song first.
Simplified: sixteen engine test files share common::shipped_models
instead of private loader copies; vary.rs uses ticks_per_bar (and an
overflow on page-sent patterns is gone); two dead wasm arms
(dataset_holds, kit_machines) removed with the page's route; misplaced
doc comments put back on their items. Engine suite 45 of 46 targets green
(the startup-budget test missed by 41 ms under a shared CPU and passes
alone three times).

### Freally MIDI Master: The RC mark, partition 10 (the editors and the stage): twelve fixes, each with a test watched failing

`c09f51b7` in Freally MIDI Master's history, 2026-11-12

- The song ruler and length counted a bar's beats at a quarter-note
  tempo: 6/8, 12/8 and 7/8 showed twice the real time (num*4/den now).
- The roll's left stretch handle was measured from the start, so pulling
  it in crushed the selection onto its first beat (anchored at the end).
- A bare digit on a drum step wrote a tuplet (Ctrl/Cmd only now).
- Left/Right inside the open take history stepped and recalled takes;
  stepping by key ignored a running Generate.
- Chord codes on the roll never painted until something else repainted,
  and a second asker resolved before the names arrived.
- A velocity double-click left two undo steps and missed the reset.
- An envelope drag cancelled by the system was never committed.
- A note shorter than the snap floor grew when its edge was shortened.
- Flam, connect, arpeggiate and chop stacked two notes on one tick.
- A style file's "constructor" read back as a valid placement.
- The chord cell menu ignored Escape and a click outside.
Simplified: Macro knobs drawn from MACRO_KNOBS, a no-op commit, an
always-false disabled, stale effect deps, a test-only alias, two dead
CSS rules, and the chord grouping memoised.

### Freally MIDI Master: The app leg's findings, batch 2: fourteen fixed, each with a test watched failing

`22ead347` in Freally MIDI Master's history, 2026-11-12

- Kit rows keep their whole names: the controls drop to a second line when
  the words and the switch do not fit one.
- A locked pad's dice says the lane's own name, in the app's language.
- The Browser's lists keep a usable height with Recent, favourites and the
  MIDI panel open; a short shelf scrolls on its own.
- The dice and a style's sounds make the instrument the part's own sound,
  as "Use in" does (a style load leaves a part already holding it alone).
- Two tags added fast both land.
- A scan stopped and started again never counts past its total.
- A dragged song says the files it hands over: one MIDI clip per part.
- A loop dragged out is named for the loop, with no key it does not carry.
- The MIDI panel's hint says a drop splits the file across the generators.
- An import switches off only generators that hold a clip.
- A late drag cancel lets go only of the press it was sent for.
- Re-Dream's per-part strip says what its dream and Keep do.
- A pad's own sample is drawn in its editor wherever it lives on disk; any
  other path keeps the library's containment.
- The app leg's openPanel retries, openBrowserFolder looks only in the
  folder list, and two spec loops …

(the rest: `git show 22ead347` in Freally MIDI Master's history)

### Freally MIDI Master: What the WebKit leg found, fixed, each with a test watched failing first

`66f6bc4e` in Freally MIDI Master's history, 2026-11-12

- A pressed control lost the keyboard in WebKit: the engine's own
  mousedown handling runs after the listeners and moves focus to a
  mouse-focusable ancestor or to nothing. Focus is given again a task
  later and on mouseup, only where the engine took it (pressFocus.ts).
- A closing dialog came back for a moment as its move ended: the move was
  cancelled and the element un-inerted before the render that unmounts
  it, so it took presses at full opacity. It stays held, hidden and inert
  until it leaves the page (usePresence.ts).
- With a producer chosen the roster list held Original Workflow alone: a
  producer was handled as a genre (cross-filter.ts).
- Up at the end of a long folder drew no rows; the row Down reached was
  left below the list (FileTree.tsx).
- Up and Down did not walk the Factory Pack loops (PackBrowser.tsx).
- The roll's Transform menu was clipped inside the roll: twelve actions
  out of reach. It hangs from its button in the window now, clamped to
  it, right to left too (TransformMenu.tsx).

(the rest: `git show 66f6bc4e` in Freally MIDI Master's history)

### Freally MIDI Master: The WebKit leg's specs for the error line, the crash notice and card, the doctor's all-clear, the keyboard and the metronome

`6d18c9b8` in Freally MIDI Master's history, 2026-11-12

report.spec.ts (4 tests, three runs green) and keyboard.spec.ts (5, two
runs green). Named in notInWebkit with why: the doctor's repair (the
mock holds no broken reference) and a recorded take (the transport does
not run behind a browser page).

### Freally MIDI Master: What the app leg's and the WebKit leg's spec writers found, each fixed with a test watched failing first

`edb33d0f` in Freally MIDI Master's history, 2026-11-12

The plugin's session
- A page save no longer erases what the page never authors: each part's
  instrument and knobs, the pads' shaping, the MIDI settings and the audio
  format were wiped by every save (Generate, a style change), so a reopened
  project lost its instruments and exports fell back to the kit's pads.
  Named lists of the page's fields and the plugin's own, held by a Rust test
  and a vitest test that reads both sides; the guard found the record's seed
  and the Simple/Complex reading being dropped too.
- A held part of a lane (lockedParams) and the Roman numerals switch are kept.

Export and the recorder
- Stems → Audio bounces each part through its own instrument, knobs and
  level, as the song's stems already did, never through the kit's pad.
- The recorder's discard, which nothing sent, is gone end to end.
- The Report door in the e2e build only: a test key, the address recorded and
  never opened, a pending crash written for the leg.

The doctor
- A re-pointed folder has no trailing separator; a kit and a preset that miss
  the same file each get their own row and verdict.

(the rest: `git show edb33d0f` in Freally MIDI Master's history)

### Freally MIDI Master: The app leg's specs for the keyboard, recording, the part's sound and the reports; the WebKit leg's for generating, takes, the transport and the first run; the leg's shared fixes

`30409652` in Freally MIDI Master's history, 2026-11-11

- App leg: 16 features in keyboard, fx and report specs (22 tests, green three
  runs in a row in their slot; six findings held as expected failures until
  their fixes are in the build).
- WebKit leg: 21 features in four files (23 tests). The agreement's three
  features are the app leg's alone, with why, in the coverage list.
- The leg closes the app as a producer does before it forces it: killed
  outright, the webview had not yet written the page's storage out.
- The sweep finds a control by the guard's own name for it (a tab titled
  otherwise than its text was never found again), and no longer takes the
  reverb's Room knob for a collaboration room.
- Settings closed means its pane is gone: the dialog gives up its role while
  it is still moving out.
- The WebKit page lets the opening moves finish before a file's first press.

## 2026-10

### A bent busy kit no longer drops out, and tracks across cores verified

`00727877`, 2026-10-31

TASK-384C, the owner's choice (a): while the pitch wheel bends, the sampler
pool keeps at most 32 voices at full level and fades the quietest past it
over the steal fade; at rest nothing changes. A unit test, and the drum
machine's optimised budget test bent 2 st at 48 and 44.1 kHz (red with the
ceiling off: 2,119 us mean against 2,667, 136 of 1,125 blocks over).
TASK-384A verified alone: the busiest project at 45.9 % of the block (p95)
with the pool of 7, 3.25x one thread. probe-m3 reports a disabled Save key
instead of aborting. The changelog in 18 languages.

### Freally MIDI Master: The changelog: twelve new artists, [a name taken out] and [a name taken out] apart, the tab's gray mute light, whole kit rows and the collab fix, in eighteen languages

`e6995cdc` in Freally MIDI Master's history, 2026-10-28

### Freally MIDI Master: The review's fixes: the collab sidecar offers Opus and nothing else, a kit row's "…" stays at the end, and the tests catch what they claimed to

`98f1f834` in Freally MIDI Master's history, 2026-10-28

- link/src/rtc.rs: enable_opus alone re-added Opus to str0m's defaults, so
  every offer also carried VP8, H264, H265, VP9 and AV1. opus_only() clears
  the codecs first; a_link_offers_opus_and_no_video_codec watched red
  ("[Vp8, H264, ..., Av1, Opus]") and green; link 551/551, the two-process
  sidecar tests and the real-socket voice test pass.
- KitPanel: the source's words sit in a <bdi>, so the rtl line that keeps a
  long file name's extension in view no longer paints "…Choosing". The new
  glyph-order spec watched red, and red again on unicode-bidi: plaintext,
  which moved the clipping to the wrong end.
- toggles.test.ts also refuses the signal token and the old red; the switch
  spec checks the dot stays green under the pointer; tokenColors throws on
  a token that is not one.

Security review: no findings.

### Freally MIDI Master: RUSTSEC-2026-0387 fixed: the collab sidecar's WebRTC on upstream str0m's own dimpl 0.9 move, pinned to a revision until it is released

`b9949a73` in Freally MIDI Master's history, 2026-10-28

str0m is MIT OR Apache-2.0. Every release through 0.24.1 signs the DTLS
handshake through dimpl 0.7 and crypto-bigint 0.5, which is not constant-time.
Upstream moved to dimpl 0.9 in 3a27371 (2026-10-25); the pin is main at
dc31717. crypto-bigint is 0.7.10 alone now. cargo audit and cargo deny are
green, the link crate's 552 tests and its two two-process sidecar tests pass,
clippy is clean, and enable_opus takes its new RED flag, off.

### Freally MIDI Master: The review's fixes: a Rust gate re-run alone in ci:linux builds the page first, and no runner calls an empty or half-run run green

`73e6ae34` in Freally MIDI Master's history, 2026-10-28

From /code-review (high) over this session's changes; /security-review
found nothing at confidence 8 or more.
- ci:linux: frontend build runs with every --only (the container copy has
  no dist/, which the plugin compiles in), and an unknown --only name is
  refused before Docker is touched.
- Both runners: --only with --fast that leaves no gate exits 2, never
  "All gates pass"; ci:local's "N of M green" counts only gates that ran
  and names the ones not installed.
- check-no-private-docs.mjs skips a tracked file deleted from the working
  tree rather than dying on it.
- The toggle key's on and hover backgrounds sit in one rule each.
- The motion spec's unused transform read is gone.

### Freally Flipcopy: Phase 9 checkpoint: the release app tested feature by feature, its bugs fixed, and shared-v24

`6203ee1` in Freally Flipcopy's history, 2026-10-25

The per-feature coverage test (owner, 2026-10-24: every feature from
Phase 0, every closeout): e2e/app/coverage.json lists 115 features, each
with its app-leg spec (check-app-coverage.mjs, now a ci:local gate); the
guard fails a test on any console error, failed bridge call, crash banner
or fault the app itself recorded (an e2e-only __e2e/faults door); the sweep
works every combobox, listbox, radio, toggle, tab and slider and proves it
reached the plugin; the inventory fails a run on any control no spec
worked. The leg runs on a scratch profile (APPDATA/TEMP), never the
owner's.

(the rest: `git show 6203ee1` in Freally Flipcopy's history)

### Freally Handscore: Review 4C: the code reviews' and the security review's findings fixed

`1f58546` in Freally Handscore's history, 2026-10-16

Four reviews of v0.7.0..HEAD (the core's song code, the plugin's bridge and audio, the page,
security); every finding fixed with a test where one can fail, two left and said why.

(the rest: `git show 1f58546` in Freally Handscore's history)

### Freally Handscore: Review 4B: the code review's and the security review's findings fixed

`f295b11` in Freally Handscore's history, 2026-10-16

Four reviews of v0.6.0..HEAD (the audio path, hosting, the bridge and page,
security); every finding fixed with a test, the rest of the audio bit for
bit what it was.

(the rest: `git show f295b11` in Freally Handscore's history)

### Freally Handscore: Hosting III: the instrument slot — each part's strip and tab names what the part plays (Handscore's own, or your own plugin with its format) and opens the picker: Handscore's own first, every instrument a scan found (searchable), Scan again, Add a folder, your folders, the files set aside with Try again, and the latency your plugins add; beside it the plugin's window a click away, and what is going on in words — loading, not on this computer (the part plays Handscore's own), would not load, stopped with Reload; one status poller however many slots; 21 words in 18 languages; the mock's own host for Playwright, and e2e/hosting.spec.ts (a plugin on the Melody played, its window, kept through a reload, a missing one said, a crashed one reloaded)

`948a247` in Freally Handscore's history, 2026-10-16

### Freally Handscore: Hosting II: your own instruments inside Handscore — a part's notes go to its plugin's host process and its audio comes back through the part's strip (its Granular, compressor and fader), one largest block behind at a latency that never moves, every other strip and the metronome delayed to match and the total told the DAW (nothing at all with no plugin, bit for bit); the audio half on wait-free rings, never a lock or an allocation (rt_alloc with a plugin sounding); one worker owns every host process — loads, reloads at a new rate, marks a crash, keeps each plugin's state with the project while its window is open, scans (a throwaway process per file, the index and the producer's folders kept per machine, Handscore itself never offered); the session keeps each part's instrument and state with the strip, not the song; bridge commands for the status, the catalog, a scan, the folders, a part's instrument, its window and a reload; a part on your own instrument drags as MIDI and the mix leaves it out by name; the host process installed and packaged beside the bundles

`1520907` in Freally Handscore's history, 2026-10-16

### Freally Handscore: Hosting I: the plugin host process — your own VST3 and CLAP instruments run out of process, one host process each (freally-handscore-hostproc, ported from Freally Oscillate's sandbox): CLAP over clack-host, VST3 over coupler-rs's vst3 bindings (MIT, VST3 SDK 3.8; no C++), notes and the sustain pedal in, stereo out, the plugin's state, its latency and its own window (Windows); the wire as Oscillate's — the child's standard input and output, control as JSON, audio packed, every length bounded before it is allocated for, a crash a closed pipe; the shared half (freally-handscore-host) loads nothing, so the plugin a DAW loads links no plugin loader; a scan's walk, cache and blocklist, and the standard plugin folders; a test instrument built in the repo (CLAP and VST3 from one library) and a file that crashes its scanner, both hosted for real by the tests

`adee732` in Freally Handscore's history, 2026-10-16

### Freally Handscore: Review Phase 3: a melody pasted into the Chords stays in, crafted projects open empty, Back and Forward exact with kept parts and the bar switch, and every fix with its test

`df6ec18` in Freally Handscore's history, 2026-10-15

- The melody check reads every part's highest and lowest voices too, so a
  locked melody pasted onto the Chords part (alone, over the chords or
  under them) locks the Chords; a classic's own chords still leave.
- A project outside the app's bounds (notes off the keyboard or past the
  song, a metre of no beats, no bars, a tempo out of range) opens empty
  and says why, and a note ringing past the song's end is edited without
  a panic.
- The history keeps where a locked part was kept from and the bars a
  record was shown at, so Back and Forward bring each back note for note;
  two instances share it without writing over each other.
- A classic reopens with its mutes, solo and knobs; a restored song is
  staged under an id the page has not seen.
- The page's clock runs at the host's tempo while the host drives; a tap
  released on its own tick is a short note; a knob turn cuts no note.
- Undo after a Re-Dream stands the rack down; a part's take seed brings
  that take back on its song.
- Sheets engrave again for a new theme or language, a lit head's halo is
  laid once, refused words go back, the PDF cover runs onto more pages,
  and a quick restart of a recording leaves one …

(the rest: `git show df6ec18` in Freally Handscore's history)

### The crash runbook: no build-spec line on the public page

`2ba2bdeb`, 2026-10-13

Its first line named a task id and the private build guide. The page is
the one a user is sent to, so it carries neither (owner, 2026-10-12:
never publish private docs to the docs sites).

### Freally Handscore: Phase 1 closeout, /code-review: twelve bugs fixed, each with a test watched failing

`5dcdb45` in Freally Handscore's history, 2026-10-13

Audio (plugin):
- A pitch past MIDI's 0-127 (CLAP's "every key" note-off is 255) panicked
  the audio thread on the pedal's bitset; it is ignored.
- A preview started at once on the piano previewed before, then jumped to
  the new one mid-phrase; it starts when its own engine is handed over.
- A host restoring a project with another piano initializes again at the
  same rate: the session's piano is now built when it or the rate is new,
  never twice (SharedAudio::ensure); the page follows it (transport_get
  carries the session's instrument).
- Mouse keys were echoed as the host's held keys, so each click was struck
  twice on stage; LiveKeys holds the host's keys only, and the stage never
  strikes a key the other source already holds.
- A switch dropped the sustain pedal while the foot was still down.
- An older build could pass the generation check and land after a newer
  one; the check is made under the lock.
- process() keeps the plugin awake: clicks and previews sound with no host
  input, and a host sleeping a quiet plugin would never hear them.

(the rest: `git show 5dcdb45` in Freally Handscore's history)

### Freally MIDI Master: shared-v18: the pianos ring each note out, the Ivory Hall keys lose their buzz as they die, and the review's fixes

`a80be4b3` in Freally MIDI Master's history, 2026-10-12

shared-v17 plus the synth/ and library/ parts of three v1 commits, and
nothing else of v1:
- 5c6c282c The Ivory Hall keys lose their buzz as they die: struck keys
  (attack <= 50 ms, sustain <= 0.3) close their filter on the amp
  envelope from the firmest strike to 600 Hz.
- 058edf0a The pianos ring each note out: the grand's C4 T60 4.0 s and
  t60_gamma 0.75; `PianoParams::repedal` (serde-skipped while off) keeps
  a released key ringing until the next note-on; a ring-out preview.
- 88965f0a The review's fixes: darkening after the tone, short
  articulations damped, a steal takes released voices before held ones,
  pedal-up and a render's end change the pedal.

The classic voice is untouched (its fingerprint tests are unchanged).

### Freally MIDI Master: Every bar plays, a song fills the empty tabs, and the seed and Song tab fixes in the changelog, in eighteen languages

`c08fab04` in Freally MIDI Master's history, 2026-10-12

CHANGELOG [Unreleased] gains three 2026-10-12 entries, docs/changelog.html
is regenerated, and their six strings are in all seventeen catalogues,
each naming the Song tab, Generate, the seed and the hook as that
language's app does. No task ids or private file names (the owner's
private-docs rule of 2026-10-12). docs:changelog:check, the docs i18n
test (43/43) and Prettier pass.

### Freally MIDI Master: The roll's room, the seed and the history, and the ring-out fixes in the changelog, in eighteen languages

`abc818de` in Freally MIDI Master's history, 2026-10-12

CHANGELOG [Unreleased] gains three 2026-10-12 entries, docs/changelog.html
is regenerated, and their seven strings are in all seventeen catalogues,
each naming the roll's controls as that language's app does.
docs:changelog:check, src/docs-i18n.test.ts (43/43) and Prettier pass.

### 1.0.0, gated: the motion pair, the review fixes, and the owner's first look

`b899c1a6`, 2026-10-10

- Version 1.0.0 everywhere, CHANGELOG [1.0.0] in eighteen languages, and the
  bug reporter emails freallyproducts@gmail.com instead of a page that never
  existed.
- Speed and Reduced motion, the Freally family's pair from Freally Flipcopy
  (TASK-F01/F02): Quick turns the title in 3.5 s, Reduce lays it flat, and the
  splash honours the producer's Reduce as well as the system's.
- The fixes from the /simplify, /code-review and /security-review pass of
  2026-10-09 and its two fix-review rounds: the strip's Echo and Room ring out
  and a strip turned up during play glides in, a device can no longer take a
  strip's key, MixSir's sockets have deadlines, external links go through one
  vetted door, and a release-candidate install is offered the stable release.
  factory/ re-imported from Freally MIDI Master 4af8c49b.
- From the owner's first look at the build: Settings > General carries Skip
  the splash screen, Interface sounds and the crash reports instead of being
  empty; the mixer's knob grids fold away behind a Knobs key; the piano roll's
  Room, Echo, Heat and Pitch Mod are the strip's own (one value, two views);
  and the knob is the same brushed silver in both themes, from …

(the rest: `git show b899c1a6`)

### Freally MIDI Master: The current UI in What it looks like, screenshots that open large, and the Song Mode header fix

`b89e8cd2` in Freally MIDI Master's history, 2026-10-05

- screen-overview.png and screen-song-mode.png retaken from today's v1
  build (dark theme, 3200x1800): the full-width keyboard with every key
  named, the four takes, and a 56-bar arrangement. The September pictures
  showed the light theme with the SYNTH tab and the old keyboard.
- Site kit 2829aaf94578: a screenshot opens large, with an X to close it.
- [Unreleased]: a Song Mode section header never draws one thing over
  another, in all 18 languages.

### Freally MIDI Master: The day's fixes in the changelog, and plugin:install's README line

`1024e1a9` in Freally MIDI Master's history, 2026-10-05

[Unreleased] gains the 2026-10-05 entries in the branch's dated style:
the keyboard spanning the middle with every key named (3/5/7 octaves,
reversing 2026-09-21's controls-beside-the-keys), readable dropdown
lists, Save style's size, and plugin:install copying to the system
folders and failing on stale copies. The README's install line says it
copies, not links.

### Freally Unloop: WIP: Report this: signed bug reports, stopped unfinished (usage credits)

`13b6b87d` in Freally Unloop's history, 2026-10-02

Not for main: kept so the work isn't lost. Unverified.

Claude-Session: https://claude.ai/code/session_01DtQEGVv6PWF35BcsQf3VYv

### Freally Flipcopy: WIP: Report this: signed bug reports, stopped unfinished (usage credits)

`73b0ed2` in Freally Flipcopy's history, 2026-10-02

Not for main: kept so the work isn't lost. Unverified.

Claude-Session: https://claude.ai/code/session_01DtQEGVv6PWF35BcsQf3VYv

### No footer bug link: reports come only from the app

`90ca585b`, 2026-10-01

The owner, 2026-10-01: a bug report is filed only when Freally
Wavelyne shows an error message box or crashes, through the docs
site's report page with the app's signed code. A visitor cannot file
one by hand, so the footer's Report a bug link is gone from every page
and all eighteen catalogues, and the manual's line about the Google
Form is gone with its seventeen translations (the build pruned them).

### Freally MIDI Master: Report this: an error the plugin made, or a crash, offers the signed bug report

`381df8de` in Freally MIDI Master's history, 2026-10-01

The owner, 2026-10-01: a bug report is filed only from an error message
box or a crash. MIDI Master now offers one, through `freally-report`
(the shared-v7 crate, cherry-picked here from `shared/v7`), the way
Freally Flipcopy does, adapted to a bridge whose errors are sentences.

(the rest: `git show 381df8de` in Freally MIDI Master's history)

### Freally MIDI Master: shared-v7: the bug report, signed, for every Freally app

`37bf35a7` in Freally MIDI Master's history, 2026-10-01

The owner, 2026-10-01: a bug report is filed only when a Freally app
shows an error message box or crashes, and it carries where the code
failed, what kind of error it was, the version and the build — facts the
person can add to but never edit.

freally-report (a pure addition; nothing moved):
- Facts: product, version, build, OS, host, kind (crash, panic, error),
  error type, message, location (file:line:col with no local path),
  frames, a random id and the time.
- encode / sign / url: base64url JSON signed with HMAC-SHA-256 (over
  sha2, which every app already links — no hmac crate in a DAW), opened
  as https://freallyproducts.com/freally-<product>/report/#p=…&s=…&l=…
- open: asks the OS to open a report page and refuses any other address.
- Key::from_build: the key arrives at build time (FREALLY_REPORT_KEY);
  a build without one offers no report.
- crash: a panic hook that chains the framework's and keeps the facts in
  crash-pending.json for the next launch — a crashing plugin is no place
  to open a browser.

(the rest: `git show 37bf35a7` in Freally MIDI Master's history)

### Freally MIDI Master: shared-v7: the bug report, signed, for every Freally app

`04768394` in Freally MIDI Master's history, 2026-10-01

The owner, 2026-10-01: a bug report is filed only when a Freally app
shows an error message box or crashes, and it carries where the code
failed, what kind of error it was, the version and the build — facts the
person can add to but never edit.

freally-report (a pure addition; nothing moved):
- Facts: product, version, build, OS, host, kind (crash, panic, error),
  error type, message, location (file:line:col with no local path),
  frames, a random id and the time.
- encode / sign / url: base64url JSON signed with HMAC-SHA-256 (over
  sha2, which every app already links — no hmac crate in a DAW), opened
  as https://freallyproducts.com/freally-<product>/report/#p=…&s=…&l=…
- open: asks the OS to open a report page and refuses any other address.
- Key::from_build: the key arrives at build time (FREALLY_REPORT_KEY);
  a build without one offers no report.
- crash: a panic hook that chains the framework's and keeps the facts in
  crash-pending.json for the next launch — a crashing plugin is no place
  to open a browser.

(the rest: `git show 04768394` in Freally MIDI Master's history)

### Freally MIDI Master: No footer bug link: reports come only from the app

`c6175453` in Freally MIDI Master's history, 2026-10-01

The owner, 2026-10-01: a bug report is filed only when Freally MIDI
Master shows an error message box or crashes, through the docs site's
report page with the app's signed code. A visitor cannot file one by
hand, so the footer's Report a bug link is gone from every page and all
eighteen locales.

### Freally Unloop: No footer bug link: reports come only from the app

`9f569030` in Freally Unloop's history, 2026-10-01

The owner, 2026-10-01: a bug report is filed only when Freally Unloop
shows an error message box or crashes, through the docs site's report
page with the app's signed code. A visitor cannot file one by hand, so
the footer's Report a bug link is gone from the page and its seventeen
translations.

## 2026-09

### Each crash-point test keeps its own directories

`b99422c8`, 2026-09-30

killing_the_process_at_ten_points_recovers_every_time and
nothing_is_offered_when_nothing_was_done both use the journal-opened-
nothing-done and just-after-saving directories, and the test harness runs
them at the same time: one's remove_dir_all took the other's directory away
while its child was saving into it (GitHub's macOS runner, rc/1.0.0, run
36794543174: "a session saves to a temporary directory ... No such file
or directory"). a_directory now takes the test's own name, so no two
tests share a directory however they are scheduled. 11 passed, five runs.

### macOS: code that only other platforms use, and a crash test that says why

`2f3ec982`, 2026-09-30

rc/1.0.0's first macOS run (GitHub's runner, 2026-09-30; macOS had been
deferred) found:

- clippy -D warnings: SPLASH_GRACE_MS, Consent::Allowed/Denied and
  MediaConsent::wanted are only used where a splash page opens and where the
  WebView2 and WebKitGTK permission handlers exist. The constant now exists
  only off macOS (as open_splash does); Consent (the page's type too) and
  wanted() carry a macOS-only allowance with the reason.
- killing_the_process_at_ten_points: the next launch found no saved project.
  The parent accepted any non-zero exit as the crash, so a child that
  panicked in its setup (its first save) passed that check and left only
  "no such file" to go on. Every case now requires death by abort at the
  point, and a child that died otherwise fails with its own stderr
  (checked: a panicking child fails with its message). The next macOS run
  names the cause.

### Freally Unloop: CI: a red gate prints each failing test's own output

`bf31730f` in Freally Unloop's history, 2026-09-30

A red cargo test printed its last 60 lines, the test binaries run after the
failure, and never the failing test's measurements or panic, which cargo
reports far above them (GitHub's runners, 2026-09-30: the audio budget's
numbers never reached the log). failureExcerpt keeps every
'---- <test> stdout ----' block, then the tail (Freally Flipcopy's, the same
function and test).

### Freally Flipcopy: CI: a red gate prints each failing test's own output

`ae575f3` in Freally Flipcopy's history, 2026-09-30

A red cargo test printed its last 60 lines, the test binaries run after the
failure, and never the failing test's measurements or panic, which cargo
reports far above them (GitHub's runners, 2026-09-30). failureExcerpt keeps
every '---- <test> stdout ----' block, then the tail (test first).

### The release-candidate review: the whole tree reviewed, fixed, gated, built and driven

`6e0fdd25`, 2026-09-25

⛔ Owner instruction: a full /simplify, /code-review and /security-review of
the entire tree with every issue fixed, then Playwright, ci:local and ci:linux
green, the docs brought up to date, and an end-to-end release build to test
from the Live-To-Do before v1.0.0.

⛔⛔ THE WORST OF IT, FOUND AND FIXED

(the rest: `git show 6e0fdd25`)

### Freally MIDI Master: Whole-tree closeout: simplify, code review and security review, all fixed

`d6a44651` in Freally MIDI Master's history, 2026-09-22

Mike: *"do the complete dod on the full tree — not just the last commits."*
/simplify, /code-review and /security-review were run over every tracked
source directory, not the branch diff, and everything they confirmed is fixed
here. Each fix was re-derived against the code first; most carry a
regression test that fails without it.

## What a producer would have noticed

(the rest: `git show d6a44651` in Freally MIDI Master's history)

### Freally MIDI Master: Every code-review finding, fixed

`42f9a292` in Freally MIDI Master's history, 2026-09-21

Mike: *"fix all bugs."* Thirteen findings were reported and left in the previous
commit because they are pre-existing and outside the SYNTH removal; this is all
of them, plus three of the four smaller ones kept out of that list. Each was
re-derived against the code before it was touched.

## What a producer would have noticed

⛔⛔ **A KEEP THREW AWAY THE FILE IT WAS AUDITIONING.** `keepRendition` rebuilt
the rendition from `chosen` and skipped `slot < 1` — correct only while slot 0
means "the session's take". On the previewed-file road slot 0 is **the file**,
held in `origin`. Preview a multi-part `.mid`, dream the melody, press Keep, and
it committed the producer's *previously generated* bass, chords and counter;
`fill` then cleared `origin` and the file's other parts were unrecoverable. What
was auditioned and what was committed were different arrangements, silently. It
now commits `effectivePatterns` — the same resolver `armablePatterns` plays
through — so what you hear and what you keep are one expression.

(the rest: `git show 42f9a292` in Freally MIDI Master's history)

### Freally MIDI Master: Thirteen fixes for 1.0.0RC, from the macro knobs to the clip fade

`736e85ae` in Freally MIDI Master's history, 2026-09-20

TASK-209 through TASK-221, every one ticked in the roadmap. The five that
changed behaviour a listener can hear are called out below; the rest are
wiring that was declared and never connected.

(the rest: `git show 736e85ae` in Freally MIDI Master's history)

### Freally MIDI Master: The fix that landed on the other door, four times over

`b6c4f1da` in Freally MIDI Master's history, 2026-09-17

Nine features, and then six review passes that found the features had shipped
with their doors half-wired. The reviews are the interesting half.

⛔⛔ **THE DRAG-OUT RENDERED THE WRONG INSTRUMENT.** TASK-203 gave
`write_song_stems` the synth road; `stem_files_with` — the writer the *drag*
uses — never got it. So Export handed over the producer's instrument with its
reverb, delay, drive, EQ and level, and dragging the same song out of the window
handed over a kit pad playing the notes. Mike's words that opened TASK-203 were
about the drag: *"i want all edits to stay with the audio files that you drag
out"*. The fix had landed on the other door. There is one `render_part` now and
all three writers call it.

(the rest: `git show b6c4f1da` in Freally MIDI Master's history)

### Phase 12: the soak, the profile, ten crashes, and the device cards

`120b5c04`, 2026-09-15

⛔⛔ TASK-146 — the long-session soak found THREE defects in itself, which was
the point. A counting allocator counts the WHOLE PROCESS and `cargo test` runs
on parallel threads, so the room soak reported "early 27 572 B, late 65 604 B"
and named a per-room leak that was the test next door — run alone it reports 0 B
at 200, 400, 800 and 1 600 cycles. The long-session half committed NOTHING for
200 cycles: it placed clips 833 minutes into a project that runs to 120, every
call answered `OutOfRange`, `let _ =` swallowed all 200, and the gate compared
1 048 B/cycle against 0 and passed. ⚠ And the first bound let a sabotage
through at every size; deciles instead of halves, and `CLIMB` chosen from
measurement rather than caution.

✅ TASK-147 — profiled BEFORE touching anything, and there was no top five to
fix: the audio callback is at 0.66 % of budget, the launch path 1.3 %, the
200-track view 0.3 %, a 400 000-clip screenful 17 %. So the pass went after what
had no gate at all. ⛔ One finding: saving is linear (≈0.33 µs/operation) and
UNBOUNDED — 200 001 operations is a 58 MB file taking 67 ms. The log is in the
file on purpose, so it is raised rather than changed.

(the rest: `git show 120b5c04`)

### Fifteen review findings, and two rules the product wrote down and broke

`70431f9d`, 2026-09-15

⛔⛔ TASK-140 — ten findings, five of them in code written the same day. The two
that mattered: `watchLink`'s unsubscribe was thrown away and its guard was a
dedupe wearing a lifetime check's comment, so a pulled cable put the peer back
in the roster; and `timelapse::span_of` read only the first and last stamps,
while the log is ordered by lamport and peers' clocks differ — one late stamp in
the middle silently truncated the export mid-session.

⚠ The gate for the second one needed two attempts. The first asserted on a value
that is `.clamp(0.0, 1.0)`, and a clamp absorbs exactly the error the test was
written to find.

⛔⛔ TASK-141 — five parser findings. `Device::state`'s doc promised a bound that
did not exist anywhere, and nothing required the state-chunk indices to be
distinct: 64 devices naming one chunk made 64 copies of it, out of a file whose
own cap is 2 GiB. `.oscillaterack` read the whole file before consulting the cap
— word for word the defect `io::read_bounded`'s own header records having fixed
for projects. And `parse`'s doc named a fuzz target that did not exist; it does
now, and its negative control caught its own first fixture.

(the rest: `git show 70431f9d`)

### Freally MIDI Master: Two more measurements that asserted nothing, and a book a crash could empty

`f5f5cf34` in Freally MIDI Master's history, 2026-09-15

⛔ **The buddy book could be destroyed by a force-quit, silently.**
`buddies::save()` was a bare `fs::write`, which truncates before it writes, and
`buddies::load()` ends in `.ok().unwrap_or_default()`. A crash in that window
turned every buddy a producer had saved into an empty book, with nothing on
screen to say so. ⚠ A buddy key is the only durable identity in this product —
*"a buddy is a public key, not a name"* — and there is no server to re-fetch it
from. It now writes through `patterns::write_atomic`, which already existed for
exactly this reason and which `takes.rs` already used; this was the one
persistent writer of USER DATA that did not.

⚠ **And my first test for it passed the sabotage.** It exercised
`write_atomic` directly — proving the helper works and saying nothing about
whether `save` calls it. The test now reads its own source, which is the idiom
`bridge_names.rs` already uses for rules of this shape.

(the rest: `git show f5f5cf34` in Freally MIDI Master's history)

### The cleanup pass, and it found four real bugs — Phase 9.5

`f3c306da`, 2026-09-10

Four review agents over the phase's diff. Most of what they found was the shape
of the code rather than a slip, and four were defects that would have shipped.

A PEER WHO JOINED AFTER THE CAMERA WAS ON NEVER GOT THE TRACK. Every capture
function took a halves array captured at button-press time, and hold() — the
only writer of halves, whose own header calls itself "the single place that can
promise every link is heard" — wired the receive direction and not the send
one. With no renegotiation path in this product, that sender stays empty for the
life of the connection. hold() now calls placeLocal(half) beside listen(peer,
half): what arrives, and what leaves, promised in the same place.

(the rest: `git show f3c306da`)

### The WASAPI test was red on Linux and no Windows run could see it

`5d3cdfd3`, 2026-09-09

⛔⛔ **`ci:linux` FOUND IT ON ITS FIRST RUN OF THE NIGHT**, against a tree whose
Windows gates had just gone 20/20 twice. Two clippy errors in
`crates/ronin-audio/tests/the_low_latency_stream_opens.rs`, both from the same
cause: **the test is about Windows, and half of it only exists on Windows.**

    error: unused import: `AtomicI32`
    error: call to `std::mem::drop` with a value that does not implement `Drop`
    could not compile `ronin-audio` (test "the_low_latency_stream_opens")

## ⚠ Why Windows is structurally blind to this

1. `AtomicI32` carries the thread priority that
   `the_render_thread_is_scheduled_as_pro_audio` reads back — and that test is
   `#[cfg(target_os = "windows")]`. On Windows the import is used; everywhere
   else it is an unused one, and `-D warnings` makes that an error.
2. `wasapi::LowLatencyStream` implements `Drop` **only on Windows**, where it
   holds the device. Off Windows it is the uninhabited stub whose `open` never
   answers `Ok` — so `acquire` has already taken the `continue` and
   `drop(stream)` is unreachable. ⚠ **Clippy type-checks it anyway.**

(the rest: `git show 5d3cdfd3`)

### Freally MIDI Master: Fix what the reviews found, including a take the tempo could destroy

`7a0c2144` in Freally MIDI Master's history, 2026-09-09

/simplify, /code-review and /security-review over the Re-Dream and FMM-C15
work. The security review found nothing at confidence >= 7 and verified the
share-root model rather than taking its comments on trust; everything below is
correctness.

THREE THAT WOULD HAVE REACHED A PRODUCER

`rearmAtTempo` wrote a Re-Dream candidate into the session's own takes. It
resolved the selection and fed the result straight back through
`set({ patterns })`, so with a rendition chosen ANY tempo change — a chip drag,
or the host moving — permanently replaced the producer's takes with clips
nobody had kept. On the explorer path it wrote a previewed file into the
session. The store is stamped from its own takes now; the transport gets a
separately resolved map.

Both bridges retuned the previewed originals into the session's key and then
returned only the candidates, so clicking "Take" sounded a bought loop in its
own key against the session's drums while slots 1-3 were in the right one —
exactly the failure the retune exists to prevent. The reply carries
`{ origin, rack }`.

(the rest: `git show 7a0c2144` in Freally MIDI Master's history)

### Freally MIDI Master: Tell a crash from an exit, and close FMM-C29 as blocked on its backend

`8b61ab28` in Freally MIDI Master's history, 2026-09-07

## FMM-C21 — the not-cleanly-exited flag

The half left open last commit. `mark_in_room` writes a marker **when a room
really opens** — not at the pre-join gate, which a producer can back out of, and
not before `Command::Join`, which can be refused.

⛔ **`clear_in_room` runs FIRST in `close`, before anything that can return
early.** A poisoned lock takes the rest of that function out, and would have left
the flag down after a deliberate Leave — offering a room back to somebody who
chose to go. The flag is a fact about intent, and the intent is known the moment
`close` is called.

⛔ **Its own file, not a key in `collab-prefs.json`, and that is not tidiness.**
`prefs_get` treats a prefs file holding "nothing but a handle" as **never asked**,
which is what makes FMM-C07's first-run card appear exactly once — a review
already caught `handle::save` breaking that by creating the file for one
unrelated field, and `{handle, inRoom}` would break it the other way round.

(the rest: `git show 8b61ab28` in Freally MIDI Master's history)

### Freally MIDI Master: Green the product-names gate, and say what the DC fix cost

`c8731339` in Freally MIDI Master's history, 2026-09-06

`ci:local` came back 18 of 20. Two reds, and only one of them is a mistake.

**The mistake.** `packs.test.ts` used the fixture handle "DJ Havoc", which renders as
"DJ Havoc's Expansion". `check-product-names.mjs` forbids that name in anything a
producer can see — "Comments are fine; strings, paths, filenames and titles are not"
— and it cannot tell a test fixture from a product string. Renamed to "DJ Kestrel",
matching the register of "Mixdown Mike" in the case beside it.

**The other red is a real trade, and it is written down rather than papered over.**
Five presets out of 2,729,088 now measure under the level the preview lift can reach:
Iron Veil, Silver Dust, Drowned Bows, Snowfield Pad, Undertow Chord.

(the rest: `git show c8731339` in Freally MIDI Master's history)

### Nothing ever indexed a folder — TASK-092, unticked and fixed the same day

`2243a43b`, 2026-09-05

⛔⛔ **`indexFolder` was exported from `src/state/preview.ts` and imported by
NOTHING — not a component, not a test.** So `preview_index` was a registered
Tauri command no page code ever called, `absorbIndexing` had no caller, and
`ExplorerPanel`'s determinate bar could never appear. **Nothing in the product
indexed a folder**, so every waveform was read the first time a producer happened
to click that file — the moment they are least willing to wait, and the exact
thing the peak cache exists to prevent.

▶ **The task was ticked on 2026-09-04 and this was found on 2026-09-05**, one day
later, while building TASK-099A. Instance seventeen.

## ⛔ And the progress could not have arrived even if a pass had started

The command published each file with `app.emit("preview://indexing")`, which
needs `core:event:allow-listen` — a capability this product grants nowhere.
▶ Exactly the trap `src/lib/backend.ts` closes with, exactly the one TASK-099A
caught in its own first draft the same morning, and the second time in one day
that a mechanism was found publishing into a channel with no receiver.

## ✅ The fix

(the rest: `git show 2243a43b`)

### Close the Definition of Done: /code-review found eight, and two were in the fix

`c35c5048`, 2026-09-04

⛔⛔ **THE PREVIOUS COMMIT SKIPPED STEP 2.** `/simplify` and `/security-review`
ran; `/code-review` did not. It found eight defects, **two of them in the code
written to fix that exact class**, and one that corrects the record.

## The two in the transport fix itself

⛔⛔ **`position_seconds` WAS SET PER BLOCK WHILE `playhead_ticks` IS PER SPAN.**
`set_seconds` was called before `advance`, from the position at block start;
`set_span` runs inside the span loop. On a block that **wraps a loop**, span 1
therefore carried the loop start in ticks beside the block start in seconds — so
a plugin got `projectTimeMusic` at bar 5 next to `projectTimeSamples` at bar 9,
**once per loop repetition**. That is the "sample clock disagrees with the music
clock by the distance jumped" defect the whole thread exists to remove,
reintroduced by setting the value at the wrong granularity. Both are per span now.

(the rest: `git show c35c5048`)

### /code-review found a panic in the audio callback, and six more

`92712e30`, 2026-09-03

Thirteen findings. Eight were real and are fixed; two were false
positives and are recorded as such rather than "fixed" into noise.

The worst is a panic inside the cpal callback, and it PREDATES this
phase. `timed_scratch` was sized by graph.rs's own MAX_BLOCK_NOTES (64,
how many events a block drains from the ring) while `NoteStream` bounds
emission by note_pair's half — ronin_dsp's MAX_BLOCK_NOTES (256, how
many a device can produce). A note chain that emits more than it was
given is what an arpeggiator IS, so a stock arpeggiator doubling a full
block ran `timed_scratch[..256]` against a 64-element Vec: "range end
index 256 out of range", on the audio thread, with no plugin involved at
all. Two constants share a name and the wrong one was picked; note_pair
three fields up already used the right one, which is what made it
invisible. Sized correctly now, clamped at the copy anyway, and a const
assert states the relationship.

Then, in this phase's own code:

(the rest: `git show 92712e30`)

### The research volumes were unignored again, on a branch that never had the fix

`3c8bd4fc`, 2026-09-02

⛔⛔ **TRAP 4, TWICE IN ONE DAY.** Ten `docs/style-research-extended*.md` volumes
— 5.2 MB, private — were sitting **untracked and unignored** in this working
tree, one `git add -A` from the repository.

▶ **How it came back.** The pattern was committed this morning on the branch
that carried the `engine/` import, because `admission.rs` reads those volumes and
they had to be on disk. That work was then rebased onto a branch based on
`phase-7`, whose `.gitignore` predates the fix — and **the pattern travelled with
the branch while the files stayed on the disk.** `git status` showed all ten as
untracked the moment the cherry-pick landed.

⚠ **That is the general shape and it is worth keeping**: a `.gitignore` rule is
branch state, and the files it protects are working-tree state. Rebasing,
switching branches or making a worktree moves one and not the other. The rule
protects a file only from the moment the pattern exists **on the branch you are
committing from**.

⛔ Committed alone and first, before anything else on this branch is staged.

Claude-Session: https://claude.ai/code/session_01DMd3B84D19RytBVt6ZCaGn

## 2026-08

### The sidecar declaration broke every cargo build, and ci:local was green

`bd30d0b2`, 2026-08-30

An externalBin declaration is a BUILD input, not only a bundle input.
Tauri's build script refuses to build src-tauri at all unless the sidecar
exists for the host triple — a plain cargo clippy or cargo test, not only
tauri build. So the fix for "no installer carried the sandbox" broke all
three quality jobs at once:

    resource path `binaries/ronin-hostproc-aarch64-apple-darwin` doesn't exist

And `npm run ci:local -- --slow` was 18/18 while that was true. The machine
that added the declaration had a sidecar staged by an earlier manual run of
the build script, so every local run since had been depending on a file some
other command left behind. A runner that does that is not running CI's
environment, which is the only thing it is for.

The workflow now stages the sidecar BEFORE the Rust gates rather than after
them; ci-local.mjs stages one itself as its first gate; and
ci_stages_the_sandbox_before_anything_that_builds_this_crate asserts the
ordering, because a staging step that ran after the gates is exactly what was
already there and exactly what failed. Watched red on that shape first.

(the rest: `git show bd30d0b2`)

### Round two: what a review of the fixes found, including one the fixes caused

`63c671e4`, 2026-08-25

The /code-review of commit 72383ec read the fixes rather than the bugs, which
is the pass that had been missing. Six real findings.

Two are severe, and one of them I introduced.

  - transport.rs: making span_end and first saturating was not enough. The
    loop's own step, `at += beat`, was still a plain add, and `first` can
    legitimately land one beat short of u64::MAX. Debug: a panic inside the
    audio callback, which is what the fix claimed to remove. Release: `at`
    wraps to something small, the condition is true again, and the callback
    spins through ~10^11 iterations. An infinite loop on the audio thread is
    worse than the panic it replaced. Now checked_add with a break.

(the rest: `git show 63c671e4`)

### Fix the audio-thread gate: the counters were shared, so it was intermittent

`1c10cbb0`, 2026-08-25

`a_hundred_blocks_allocate_nothing` reported "allocated 0 and freed 1"
on a run where nothing had changed in the code under test. The gate was
wrong, not the engine.

The arm flag was thread-local and the two counters were global. This
file's own module comment claimed that pairing was "what makes this work
under cargo test's thread pool". It is not, and the comment was simply
wrong: the flag decides WHETHER to count, the counter is WHERE the count
goes. With a shared destination, two tests in armed windows at the same
moment write into the same numbers -- and `armed()` zeroes them on entry,
so one test's reset lands in the middle of another's window.

All three are thread-local now, so there is no shared state to
synchronise rather than a synchronised one to get right.

Two details that matter inside a global allocator hook:
- All three are const-initialised. A lazily-initialised thread-local
  would recurse into the allocator on first use, on the thread that is
  measuring the allocator.
- `try_with`, not `with`. A thread-local is unavailable during thread
  teardown and `with` PANICS there -- inside the allocator, during
  unwinding, which aborts the process.

(the rest: `git show 1c10cbb0`)

### Freally MIDI Master: Fix the offline job, and the check in it that passed by luck

`80673b61` in Freally MIDI Master's history, 2026-08-23

Its first real run failed with `unshare: write failed /proc/self/uid_map:
Operation not permitted` — Ubuntu 24.04 gates unprivileged user namespaces
behind an AppArmor sysctl. Turned off in a step rather than reaching for `sudo
unshare`, because running the build as root leaves a root-owned `target/` for
the cache action to choke on afterwards.

⛔⛔ **The worse half: the soundness check could not tell "isolated" from "never
ran".** It was a single `if unshare … getent hosts github.com`, so a failure to
*create* the namespace took the same branch as a namespace that could not
resolve — it printed "the namespace is sound" while `unshare` was exiting
non-zero, and every step below then failed for the exact reason it had just
declared impossible. It proves the namespace can be made first, and only then
that nothing resolves inside it.

⚠ And `ip link set lo up` is gone from the three steps that talk to nothing.
Only the Playwright step needs loopback — `vite dev` serves over localhost, and
"offline" has never meant "cannot talk to itself". Bringing an interface up for
cargo and vitest was one more thing that could fail for a reason unrelated to the
claim.

### Freally MIDI Master: Fix eight review findings, and give the mute dot a target you can hit

`1484f8bc` in Freally MIDI Master's history, 2026-08-23

⛔ **A cancelled song-stems export left a half-written folder**, which is the one
thing three comments in that file promise cannot happen. Streaming the writes
bought back most of a gigabyte of memory and cost that promise: the files were on
disk before the cancel was read. The paths are kept and removed now, the folder
goes with them if it was empty, and it is created lazily so a run that renders
nothing leaves nothing behind.

⛔ **A `.mid` longer than two minutes drew a clip that measured a different
timeline from its own playhead.** The strip scaled to the file's last note; the
audio is cut at `MAX_SECONDS`. On a four-minute file the marker reached the
right-hand edge with half the drawn notes unsounded, and a click at 75% across
seeked to notes drawn at 37%. The plugin reports the tick its audio stops at, and
the clip is drawn to that.

(the rest: `git show 1484f8bc` in Freally MIDI Master's history)

### Freally MIDI Master: Fix what four cleanup agents found, including a double play and 800 MB

`1cdce204` in Freally MIDI Master's history, 2026-08-22

Two of the findings were defects rather than untidiness.

⛔ **The arrow keys fired `preview_play` twice on every press.** Landing on a row
plays it — that is `select`'s own job, and Mike asked for it by name — so calling
`playSelected` after `select` retriggered the voice a second time. `select` now
takes `sound: false` for the one caller that plays it itself, because the arrow
is the only door that knows which *direction* was asked for.

⛔ **The song export held every rendered stem in RAM until the last one was
encoded.** Free when the payload was five type-0 SMFs; not free once it could
render audio, where a stem is up to 158 MB and five parts peaked near 800 MB
inside somebody's DAW. `write_song_stems` takes a sink and drops each file as it
is written — which is also what makes it testable, since the loop had been living
inside a modal folder picker's closure.

The rest, in the order they matter:

(the rest: `git show 1cdce204` in Freally MIDI Master's history)

### Freally MIDI Master: Close two gates that were passing by luck, and test the three review fixes

`07b5025b` in Freally MIDI Master's history, 2026-08-22

**The tempo gate was never sound for five models.**
`the_host_tempo_changes_when_notes_land_and_never_how_many` allows two named
snare keys to move the snare and nothing else. But `fullTimeAtHighTempoProb`
moves the snare from half time onto the backbeat, and a hi-hat roll positioned
`pre_snare` is *defined* by where the snare is — one snare a bar becomes two, so
the roll is offered a second window and the closed hat count moves with it.

⛔ `rage` authors the key at **0.15**, and five of its children roll `pre_snare`
hats. `[a name taken out]` and `[a name taken out]` have been passing this gate for months
because their draw came up false; `[a name taken out]` is the first whose came up
true. The gate is now exempt on the *combination*, so a model with one and not
the other is still held to the exact claim on every lane.

(the rest: `git show 07b5025b` in Freally MIDI Master's history)

### Freally MIDI Master: Make the pattern library's Save an actual button, and gate the class that broke it

`c81ef5a7` in Freally MIDI Master's history, 2026-08-19

Mike, 2026-08-19: *"the save button over here needs to be an actual button, not
just a label."* It always **was** a `<button type="button">`. What it had was
`btn-secondary` — a class that appears exactly once in `src/` and is defined in
no stylesheet — so it rendered with no border, no background and no height, as
bare text beside the name box. Now `btn-ghost`, the defined class already used
for inline actions at that size.

⛔ **This is the third time an undefined class has shipped looking like an
unfinished design.** `layout.css` records the last one in its own comment:
`.btn-generate--secondary` was "applied since TASK-120 and defined nowhere until
2026-08-15", so *Generate all* drew as a second full-weight primary next to
Generate. Nothing catches it — an unmatched class is not an error in CSS, in
TypeScript, or in the build.

(the rest: `git show c81ef5a7` in Freally MIDI Master's history)

### Freally MIDI Master: A window that can fall over and come back, and one crash folder for both halves

`bad6f97d` in Freally MIDI Master's history, 2026-08-19

There was no error boundary anywhere in `src/`. In a browser a render throw is
a blank tab; in a hosted DAW it is a dead rectangle inside the producer's
project, with no address bar and no console, that only removing and
re-inserting the plugin will clear — and that costs the session. The pane now
catches it, redraws from the zustand stores that live outside the crashed tree,
and writes the stack to the same folder the Rust panic hook writes to.

(the rest: `git show bad6f97d` in Freally MIDI Master's history)

### Freally MIDI Master: Six reviewers, and the test they prompted found a bug older than the branch

`b68ef49d` in Freally MIDI Master's history, 2026-08-16

The Simple/Complex switch reached one of the four request sites that
needed it. bridge.rs reads `complexity` on generate_pattern, on
generate_song and on reroll_section, all three written correctly in the
same session; the page sent it on one. So Song Mode arranged at the
model's authored reading while the loops beside it answered Busy, a
re-rolled section came back plainer than its neighbours, and TASK-129's
own upstream fill generated the melody a counter answers at a different
setting from the counter — the readout-that-lies failure that task
exists to close, wearing the fix's clothes.

The CHANGELOG entry I wrote for TASK-125 claimed the opposite. Both new
tests assert on the payload rather than the store, and both were watched
failing against the unfixed tree.

(the rest: `git show b68ef49d` in Freally MIDI Master's history)

### Freally MIDI Master: Say in the changelog what the reviews fixed

`37b95a57` in Freally MIDI Master's history, 2026-08-14

Four of the nine findings are things a producer would have hit — a lost
project, an export that did not match the preview, a song ignoring a pinned
genre, and a click on every trimmed hit. A changelog that lists only the
features and not the defects found before they shipped is a changelog that
makes the review look unnecessary.

### Freally MIDI Master: Fix what the security and code reviews found

`5f04e043` in Freally MIDI Master's history, 2026-08-14

Nine findings, all verified by reading the code rather than by a failing test.
Two of them lose a producer's work.

## The one that loses the whole project file

⛔⛔ **A FLOOR IS NOT A BOUND.** `fadeInS`, `fadeOutS`, `attackMs`, `decayMs`
and `releaseMs` were `.max(0.0)` while every other field in
`PadTweaks::clamped` used `.clamp(lo, hi)`. A JSON number as ordinary as `1e39`
is finite on the wire and casts to `f32::INFINITY`, and `INFINITY.max(0.0)` is
`INFINITY` — so it reached `PluginSession`, `serde_json` wrote it as `null`,
the host's **save succeeded**, and the **reopen failed** with `invalid type:
null, expected f32`. nih-plug only *logs* a field that fails to deserialize, so
the entire session reverted to default — the seed, the edited clips, the
arrangement, the sample folders and the one-shots. `state.rs` calls those
edited clips "the one thing in a project file that cannot be regenerated".

(the rest: `git show 5f04e043` in Freally MIDI Master's history)

### Freally MIDI Master: Write down where the review's fixes landed, and what no tool can check

`2f79d9e4` in Freally MIDI Master's history, 2026-08-09

The eleven tasks carry the DoD review's findings in place now rather than only
in CHANGELOG.md: TASK-039 gets why Song Mode was the one path the novelty guard
never reached and why the obvious test for it could not fail; TASK-043A gets the
SubLow channel collision, the pitched lanes the picker was offering as drum
slots, and the lane mirror that had drifted to 21 of 37; TASK-044 gets the three
ways a lock leaked; TASK-045A gets the two that broke the pattern library's one
promise; TASK-045 gets the four ways recall returned something other than the
take it named; TASK-046 gets the `L` guard.

Live-To-Do.md gains a section stating the gap against the three tools by name.
The interesting part is not that these are untested — it is that two of them
come back green. clap-validator's state round-trip faithfully reproduces an
omission, so it passes on the very bug that was dropping a locked lane from the
saved project; and neither validator ever populates the pattern directory, so
the divide-by-zero that aborted the host was unreachable from both.

(the rest: `git show 2f79d9e4` in Freally MIDI Master's history)

### Freally MIDI Master: Close eleven tasks from the top of the list, then fix what the review found

`b5466672` in Freally MIDI Master's history, 2026-08-09

Eleven roadmap tasks, worked from the low numbers upward on the owner's
instruction: the novelty guard (039), a melody, countermelody and chords for
every authored genre (040), the running playhead in every editor (041T), full
drum grid editing (043), authored hi-hat fills (043H), sixteen new drum lanes
with a voice and a pad each (043A), per-lane locks and reroll (044), a pattern
library that outlives the project (045A), variation history with whole-setup
recall (045), the full keyboard map (046), and genre browse UX (047). 125 names
were added to the roster backlog as TASK-085A–E.

Then the Definition of Done, which found fifteen confirmed defects in that work
and two gates that were reporting success over less than they claimed. All
fifteen are fixed, each with a test watched failing first. `CHANGELOG.md` lists
them; the ones that would have reached a producer were a divide-by-zero that
aborted the host DAW from a saved pattern file, a pattern save that silently
deleted a differently-named pattern, a locked lane that disappeared from the
saved project, a drum solo that silenced all four melodic parts, and Song Mode
never running the novelty guard at all.

(the rest: `git show b5466672` in Freally MIDI Master's history)

### Freally MIDI Master: Fix the fifteen the real /code-review found, each mutation-tested

`1072de86` in Freally MIDI Master's history, 2026-08-03

⛔ **Run `/code-review`. It is not interchangeable with agents you drive
yourself.** `/simplify`, `/security-review`, two hand-driven correctness
agents and all 15 gates were green before this — and then the
workflow-backed review at xhigh found 54 verified defects on the same diff,
reported the 15 most severe, and every one was real.

⛔ **Six of the fifteen are one theme: state keyed by section index or by
pattern id, outliving what it names.** `locks`, `loopSection` and `audition`
are indices and `clone` renumbers every section after the insert — so a
padlock drew on the wrong section and a re-roll regenerated the clips it
claimed were pinned. `pattern_id` carries no seed, so the clipboard and the
drill-in resolved against a *different* song. And `prune_patterns` deletes
clips nothing references, which is exactly what a cut clip is — so Ctrl+V
after a re-roll pasted nothing and said nothing.

⛔ **An arrangement undo never reached the project file.** Neither persist
subscriber fires for it: one returns early when no session field changed,
the other when the clip is unchanged. You undid a resize, watched it snap
back, closed the project, and reopened to find the resize still there.

(the rest: `git show 1072de86` in Freally MIDI Master's history)

### Freally MIDI Master: Fix the nine defects the correctness review found, each mutation-tested

`f6652682` in Freally MIDI Master's history, 2026-08-03

⛔ **This is why that step is not optional.** Every gate was green before
this commit — 36 cargo suites, 434 vitest, 144 Playwright, all 15 local
gates — and none of them saw any of these.

⛔ **Ctrl+Z brought the previous artist's whole record back under the new
artist's name.** `song.ts` imports `session.ts`, so the history recorder is
registered first and runs first for the same `set` — before the subscriber
that clears the arrangement on an artist change. It filed the outgoing
song under the incoming id, and the next save wrote it there. Fixed by
comparing `song.artistId` to `selectedId` in `snapshotOf`, so subscriber
registration order cannot break it again. A preset load did the same thing.

⛔ **Clone-then-re-roll rewrote a section nobody selected.** The clip id was
`{model}-{kind}@{index}-{part}`, unique only if no other section held a ref
to it — but clone shares the source's refs and paste writes an existing id
elsewhere. The re-roll seed is in the id now.

(the rest: `git show f6652682` in Freally MIDI Master's history)

### Freally MIDI Master: Fix what /simplify found, from a stem that misnames itself to a shared mailbox

`1bcfe0cc` in Freally MIDI Master's history, 2026-08-03

Four review agents over the session's diff. The ones that were bugs:

⛔ **Every melodic stem carried the wrong track name.** `flatten_parts`
fabricated `part: Part::Drums` because a whole-song flatten has no honest
value for it — but `pattern_to_smf` writes its track name from that field,
so `FMM Melody.mid` landed on disk with `trap — Drums` inside it. The part
is carried through when the filter names exactly one.

⛔ **The export mailbox was a process global in a per-instance plugin.** A
DAW loads this on twenty tracks in one process and `take_status` is
destructive, so instance B's poll stole instance A's result: A's chip read
"exporting…" until the timeout while B announced a file it never wrote. It
lives on `Shared` now, beside the session.

⛔ **One resize armed the transport three times.** The timeline's effect had
`song` in its dependencies, so every edit fired `arm_song`, then the
effect's *cleanup* arming the four-bar clip, then `arm_song` again — three
unordered round trips, and whichever resolved last won.

(the rest: `git show 1bcfe0cc` in Freally MIDI Master's history)

### Freally MIDI Master: Fix what the code review found, from a silent hook to a dead-flat outro

`e264abfe` in Freally MIDI Master's history, 2026-08-02

Ten defects, all in the Song Mode commit before this one. Every fix has a test
that was watched failing first.

⛔ **The exported song truncated the top of every section that followed a short
one.** The tiling guard dropped note-*ons* past the end of a section and wrote
their note-offs anyway; an unmatched off lands inside the next section on the
same channel and key, where a DAW pairs it with that section's own note and cuts
it dead. `Event` now carries the onset of the note it belongs to, so the filter
operates on notes rather than on halves of them. This was live, not
hypothetical — the new gate fails on boom-bap's own shipped song.

⛔ **Every decaying outro exported dead flat.** The ramp was measured in whole
clip *repeats*, and `_defaults` authors a 4-bar outro while the bars chip
defaults to 4 — so the section is exactly one clip long and `offset / clip_len`
was zero throughout. The timeline drew the badge and the file had no fade. It is
measured across the section now. The tiling test had hidden this by building a
section four clips long, a shape the shipped data never produces.

(the rest: `git show e264abfe` in Freally MIDI Master's history)

### Freally MIDI Master: Fix what the two reviews found, from a DAW-wide DoS to a vanishing note

`bd78a3ed` in Freally MIDI Master's history, 2026-08-02

/security-review and /code-review on the piano roll turned up fifteen real
defects. Every fix has a test that was watched failing first.

Security, all reachable from a crafted `arm_pattern` or a project file:

- A one-tick loop region turned a 512-frame block into 512 segments and
  ~100,000 `send_event` calls, per block, on the audio thread. The loop is
  now floored at 1,024 samples — shorter than any brace the UI can draw — and
  `Pattern.bpm` is clamped to the range the engine already clamps a pin to,
  which was the other half of the flood.
- `time_sig_num` was unclamped and multiplied the note count exactly as
  `bars` does, walking straight past `MAX_BARS`: 255/1 at 128 bars measured
  526,000 notes and ~875 ms of synchronous stall inside the host. The meter
  is now validated as a *pair*, bounded by ticks per bar, and denominators
  are restricted to the powers of two a MIDI file can express — a `3` used to
  divide the tick arithmetic while the file's meta event said `/4`.
- `start_tick + len_ticks` could overflow in `arm`. With `panic = "abort"`
  that is the host process going down, so it saturates.

Correctness:

(the rest: `git show bd78a3ed` in Freally MIDI Master's history)

## 2026-07

### Freally MIDI Master: Fix the message-pump race, the undo coalescing hole, and the autoSync persist gap

`2ebb2700` in Freally MIDI Master's history, 2026-07-30

Three bugs the review passes found, all in this branch's own code.

**The pump could dispatch a message it meant to leave.** The PM_NOREMOVE
peek and the PM_REMOVE peek were not atomic: between them another thread
can post to the editor window, and a posted message outranks the WM_PAINT
the first peek returned — so the wide re-peek handed back an editor-owned
message and dispatched it, re-entering baseview's window procedure while
it holds its RefCell borrow. That aborts the process, which is exactly
what the ownership check exists to prevent. It now removes the same
message it inspected, by window and by id.

Two more in the same function: a null editor handle made every message
look foreign, so the pump would drain baseview's own; and WM_QUIT is a
thread message, so it failed the ownership test and was removed and
dropped, leaving the standalone hanging instead of closing.

**Undo could swallow the step it had just landed on.** A restored entry
kept its original timestamp, so an edit to the same control shortly after
an undo coalesced against a moment minutes old and replaced the entry
rather than pushing. Landing on a step is now a coalescing boundary.

(the rest: `git show 2ebb2700` in Freally MIDI Master's history)

### Freally MIDI Master: Generate the bassline, and fix what a one-OS check could not see

`71bc05b8` in Freally MIDI Master's history, 2026-07-29

**TASK-037.** Five rhythm modes (mirror kick, independent riff, boom-chick,
offbeat eighths, reese sustain), the root-follow blend, cell shapes, passing
tones, glides, anticipation and a register clamp.

⛔ **When the 808 is the bassline, this generates nothing, and that is the
feature.** Most trap artists author `drums.bass808.role = "bassline"` — the 808
*is* the bass part, played on the kit. A second bass under it puts two
instruments on the same notes in the same octave, which is a muddier low end
rather than a fuller one. FR-007 calls that "unify with the 808 lane"; the
unification is one of them staying silent and saying why.

`mirror_kick` reads the *generated* kick rather than reconstructing it from the
same parameters, because two answers to "where is the kick" is how the two parts
drift apart.

**A bass pinned to the bottom of its register is less musical and less varied.**
Octave pops are what bass players do, and choosing the octave took `ny-drill`
from 628 distinct basslines in 1,000 seeds to 955, and `country-train` from 898 to
994 — the same fix, and the same reasoning, as the countermelody's pad.

(the rest: `git show 71bc05b8` in Freally MIDI Master's history)

### Freally MIDI Master: Fix the rail collapsing at every scale — the bug the scaling was written to fix

`e484d66f` in Freally MIDI Master's history, 2026-07-29

The correctness review found that the scaling did not accomplish what it was
for, and it was right.

**BUG-1, and it is mine.** The window is sized so the page lays out at 1440 CSS
px, and that part works. But the rail breakpoint never read the layout — it read
`window.innerWidth` and a `matchMedia('(min-width: 1440px)')`, and **CSS `zoom`
on the root changes neither.** So the breakpoint saw the window's width, not the
layout's: 1224 at the default `medium`, 1008 at `small`. Below 1440 either way,
so the plugin opened with the kit and session panels collapsed on every machine
— exactly the complaint the whole change set started from, reintroduced by the
fix for it, and directly contradicting the comment on `LAYOUT` claiming the
number "does not change when the window gets smaller".

Measured rather than reasoned about, in a 1224px viewport with `zoom: 0.85`:

    innerWidth                      1224   (unchanged by zoom)
    matchMedia('(min-width:1440px)') false  (unchanged by zoom)
    documentElement.clientWidth     1440   ✔ the layout

(the rest: `git show e484d66f` in Freally MIDI Master's history)

### Freally MIDI Master: Fix what the code review found: six engine bugs and eleven blind tests

`22d316ed` in Freally MIDI Master's history, 2026-07-24

The Phase 1 engine went in with a quality pass and a security pass but no
correctness pass. Running one found real bugs in the merged code — and,
worse, that a third of the new tests could not fail.

Engine:

(the rest: `git show 22d316ed` in Freally MIDI Master's history)

### Freally MIDI Master: Give verify-downloads the scope to see a draft, and fix its pagination

`1f68c129` in Freally MIDI Master's history, 2026-07-22

Two faults in the previous attempt, both of which produced the same misleading
"no release tagged v0.1.0":

The workflow ran with `contents: read`, and GitHub shows draft releases only to
tokens with push access — so the listing came back without the draft in it and
the job concluded the release did not exist. Raised to `contents: write` with a
note that the job only reads; the scope buys visibility, not mutation.

And `gh api --paginate --jq` applies the filter to EACH page, so
`map(select(...)) | first` emits one result per page — nulls for every page
without a match, which is most of them. Selecting and taking the first line is
correct for any number of pages.

### Freally MIDI Master: Fix 15 code-review findings, including fonts that never loaded at all

`5b31d45d` in Freally MIDI Master's history, 2026-07-22

The headline: **not one of the 546 vendored @font-face rules ever loaded.**

The vendoring script replaced only the `url(...)` token and appended
` format('woff2')`, while Google's CSS already ended the src with one — so every
rule shipped `src: url(...) format('woff2') format('woff2')`. A duplicated
format() is invalid <font-src> grammar, and CSS discards the entire declaration
on an invalid component value rather than just the bad part. Measured in
Chromium: `document.fonts.size === 0`. The whole Noto effort was inert and every
language fell through to whatever the OS happened to have — the exact failure it
was written to prevent.

Both gates I wrote were structurally incapable of seeing it:

- `fonts.test.ts` parsed family, file and unicode-range with independent
  regexes and never looked at `src`, so a rejected rule counted as full coverage.
- The Playwright assertion read `getComputedStyle().fontFamily` and looked for
  "Noto Sans" — that is the *authored stack*, a string present whether or not a
  byte of font ever loaded. It could not fail.

(the rest: `git show 5b31d45d` in Freally MIDI Master's history)

### Freally MIDI Master: Fix what /simplify and /security-review found, and a gate that never ran

`50dd9b02` in Freally MIDI Master's history, 2026-07-22

**Security review: clean.** No exploitable finding. It traced the unvalidated
`language` string end to end (write-only in Rust, never reaches path
construction, serde-escaped on disk, guarded on every TS read), confirmed
`reconcileWithSettings` cannot grow the settings object (serde drops unknown
keys, no `flatten`), verified every i18next interpolation site lands in a JSX
text node or a DOM attribute with zero `dangerouslySetInnerHTML` in the tree,
and checked the vendoring script's remote-derived filenames are sanitized before
they become paths. The CI matrix change uses `pull_request`, not
`pull_request_target`, so no secrets reach fork PRs.

**The About pane was never translated.** Three reviewers found it independently:
`AboutPane` and the save-error line rendered hardcoded English while ten keys —
tagline, version, platform, licence, artist names, credits — sat translated into
all 18 catalogs with no reader. So the About pane stayed English in every
language, and it is the one screen the e2e sweep does not assert on. Now wired.

The gate could not have caught it, because it only checks used → defined. It now
checks the reverse too.

(the rest: `git show 50dd9b02` in Freally MIDI Master's history)

### Freally MIDI Master: Fix 15 defects found by the code review

`73200307` in Freally MIDI Master's history, 2026-07-22

An xhigh workflow review (65 agents, 71 verified findings) over the whole Phase
0 tree. The findings collapsed to 15 distinct defects; all are fixed here.

**The window could be lost entirely.** Close-to-tray and minimise-to-tray read
`show_tray_icon` live, but the tray icon was only ever built at startup. Turn
the tray on mid-session and the setting check passed with no icon anywhere — the
next close hid the window for good: no window, no taskbar entry, nothing to
click, recoverable only from Task Manager. Both handlers now gate on a tray that
*actually exists* (`tray::exists`), and `settings_set` syncs the tray so the icon
appears and disappears the moment it is toggled. The "requires a restart" note
in Settings is gone because it is no longer true.

**A reported crash never cleared.** `bug_report_submit` built the URL and
stopped. Every later launch re-opened the crash dialog with the same
already-reported crash and kept suppressing the update prompt, which waits on the
crash slot. Cleared on submit, but only when the crash was actually included — a
report that deliberately left it out has not reported it.

(the rest: `git show 73200307` in Freally MIDI Master's history)

### Freally MIDI Master: Make write_atomic concurrency-safe; fix the blank Linux screenshot

`33b53414` in Freally MIDI Master's history, 2026-07-21

Two CI failures, both real.

**write_atomic used a fixed `.part` filename.** Two writers targeting the same
path collide: the first one's rename consumes the temp file the second is still
using, and the second fails with ENOENT. It surfaced on macOS the moment two
tests exported the same spike file concurrently, but it is a property of the
helper, not the tests — the app will export from more than one place eventually.
The temp name is now unique per writer (pid + counter), a lost race cleans up
its own temp file rather than leaving it behind, and there is a test that runs
eight threads at one path.

The accompanying assertion was also wrong: it scanned the whole session dir for
leftover `.part` files while sibling tests legitimately had writes in flight. It
now scopes the check to its own filename.

(the rest: `git show 33b53414` in Freally MIDI Master's history)

### Freally MIDI Master: Security review: fix an unscrubbed subject, unconstrained export paths, missing CSP

`482dc0a4` in Freally MIDI Master's history, 2026-07-21

/security-review over the whole Phase 0 surface. Three findings, all real, all
fixed with tests.

**1. The bug-report subject was never scrubbed** — and it becomes a public
GitHub issue title. compose_body() ends with scrub(), so the body was redacted
from the start. subject() runs on a separate path, and with no crash pending it
falls back to the first line of whatever the user typed. A user writing "export
to C:\Users\mikenolan\Documents keeps failing" published their username in an
issue title while the body beside it showed <home>, and the preview showed no
subject at all — so nothing on screen suggested it was unredacted. subject() now
scrubs, and the preview includes it, because a preview that omits a transmitted
field is how this went unnoticed.

(the rest: `git show 482dc0a4` in Freally MIDI Master's history)

### Freally MIDI Master: The bug-report preview now comes from the code that sends it

`d3f32457` in Freally MIDI Master's history, 2026-07-21

The dialog labels its preview 'Exactly what will be sent' — and the text was
built by TypeScript while the payload was built by Rust. The TS copy never
applied scrub(), so the preview could show a home path or username that the
real report redacts: the two disagreeing on precisely the axis this feature
exists to guarantee, and the label being false whenever they did.

compose_body is now exposed as bug_report_preview and the UI renders its
return value. One body builder, and the promise is structural rather than two
implementations agreeing to agree.

Also switches the dialog's buttons to the shared .btn-ghost/.btn-generate
classes. Rewriting BugReport.css onto tokens removed its local button styles,
which would have left them browser-default — and re-adding them locally would
have recreated the hardcoded-palette bug that rewrite was fixing.

### Freally MIDI Master: Fix three review-found bugs; borderless window, Settings, tray

`302d239a` in Freally MIDI Master's history, 2026-07-21

/simplify ran four reviewers over all 61 files. They found three real defects
that green CI could never have caught, plus the plugin regression fixed in the
previous commit.

1. **BugReport.css hardcoded its own palette** and keyed off
   `prefers-color-scheme` only. The theme toggle writes `data-theme`, so a user
   on a dark OS who chose "Light theme" got a light app with a near-black crash
   panel and unreadable text. Now tokens-only, which follow the toggle. The
   existing e2e guard for exactly this missed it because it samples only
   `.rail--left` and `.transport`.

2. **The light palette was written twice** in tokens.css — once under
   `prefers-color-scheme`, once under `[data-theme='light']` — and the contrast
   test parsed only the second. A one-sided edit would have shipped an
   out-of-contrast light theme to everyone who never touched the toggle, with a
   green suite. The values are now named once as `--light-*`; both selectors map
   onto them; the test resolves the indirection and asserts the two blocks are
   identical. 29 assertions became 44, and breaking one value now fails four.

(the rest: `git show 302d239a` in Freally MIDI Master's history)

### Freally MIDI Master: Fix the denylist under CI's environment, and add npm run ci:local

`b45d8fe5` in Freally MIDI Master's history, 2026-07-21

CI went red on a check that was green locally, and the reason was entirely
environmental: the workflow sets CARGO_TERM_COLOR=always, so cargo tree emitted
its "(*)" repeat marker wrapped in SGR escapes. `hyper_util` arrived as
`hyper_util \e[33m\e[2m(*)\e[39m\e[22m`, stopped matching its allowlist entry,
and failed the build with output that explained none of that.

Fixed twice over: `--color never` is passed explicitly, and escapes are
stripped anyway. The stripping is now tested against the real pattern read out
of the shipped script rather than a copy — my first attempt at that test used a
different regex from the one in the file and reported CORRECT while the file
was broken, which is worse than no test.

(the rest: `git show b45d8fe5` in Freally MIDI Master's history)

### Freally MIDI Master: Phase 0: foundation, legal docs, and the Havoc-standard bug reporter

`051285c3` in Freally MIDI Master's history, 2026-07-21

TASK-001 — Tauri v2 + React + TypeScript scaffold on a Cargo workspace with a
pure `engine` crate (no Tauri types, `unsafe_code = "forbid"`), identifier
com.havocsoftware.freallymidimaster, min window 1280x760. Moving to a workspace
relocates the Cargo target dir to the repo root, so Vite's watcher is told to
ignore it — watching the locked build artifacts throws EBUSY on Windows.

TASK-002 — LICENSE, EULA, README, CONTRIBUTING, artist-name disclaimer and
credits. The house LICENSE forbids modification outright, which contradicts
"source visible for reading and contribution"; permission (d) adds a narrow
carve-out for local modification made solely to prepare a pull request, plus an
inbound contribution grant. Attributions live in docs/credits.md because the
style research is not published.

(the rest: `git show 051285c3` in Freally MIDI Master's history)
