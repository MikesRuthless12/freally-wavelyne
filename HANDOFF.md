## ▶▶▶ NEWEST (2026-12-07 ~22:15 CST, the session after the owner's midnight stop; written at 613K context before /compact)

**Commits:** on GitHub through `6d5f9d27` (⚠ a push the owner stopped went through before the stop registered; told him): `42117215` Fix (Groove's feel names Loose Neo / Machine Sway; Sub's Quality lanes: widened.rs **version 3** `retired` rows, LANE_RANGES 3; Windows sandbox watchdog 2 s for an answering stand-in; hostproc pump counted to 5 turns or 10 s), `c7416b36` **Legal 1 ✅** (Vocode = 32-channel channel vocoder, multiplies, never reads its own envelope; 3.3 dB RMS of the old on a saw), `14b186eb` **Legal 2a ✅** (Harmony on M6's live TD-PSOLA, one engine a voice; realism gates unchanged; 72.7 vs 211.5 µs a block; latency 1,959 vs 4,096), `4c69b9fd` Fix (Echo Reverb's Warp on the retired list; macOS pool race), `6d5f9d27` Fix (listening test's calibration paced at the audio clock). **Local only:** `4fe24a44` the owner's new **closeout step 2a** (optimize the phase, measured; after the reviews, before step 3; TASK-676.2a; repo CLAUDE.md), `33c0a5f2` **Legal 2b part 1** (Formant Hold/Move held: `Warp::held`, read as Off; test red first).

**Run 47984484207** (on `6d5f9d27`) was running at 22:10: supply chain ❌ (unread), Linux 1/4 ✅ 2/4 ✅, macOS 2/4 ✅, the rest running. Read it job by job first. Run 47977809415 (on `154d9ee4`): 9 of 16 green; every red fixed in the commits above.

**Next, in order:** (1) read run 47984484207, fix its reds, push (the owner stopped one push tonight: ask before the next); (2) **Legal 2b part 2:** the Wavetable panel stops offering Formant Hold/Move (`src/components/devices/wavetable/controls.tsx` `Ctl` → ParamCell's `choices` prop, the held two filtered unless the slot stands on one; a vitest), then decisions § 2, TASK-LEGAL7 (2), the register and the changelog filled; (3) choices 3 (Match EQ static fit), 5 (Resonance median envelope + D46), 6 (Sketch on the EQ's own curve), 7 (fixed Scatter/walk), 8 (user-set all-pass out of EQ and Filter: widened.rs version-3 rows for the EQ shapes; the Filter's all-pass family), 9c (preset renames, scoped in the record below); (4) TASK-676 with **676.2a**.

**The owner's prompt enhancer** (`~/.claude/mods/prompt-enhancer`, his own mod, not this repo; memory `prompt-enhancer-mod`): v0.7.0 tonight: ctrl+y or the idle minute; Haiku only, high effort, thinking off; the expert picked first (held to the catalogue by a schema, his big word dictionary `hooks/dictionary.ts`), then his typed words enhanced (never the conversation), streamed into the box; "Your words:" and the whole enhanced prompt shown above the box; never sent for him. 18 tests green. A live test of one of his real drafts at low…max is ready in the session scratchpad (`bench/final.mjs`), **run only on his yes**.

## ▶▶ NOW (2026-12-07 ~16:40 CST, this session, at 520K context before /compact). Everything older below is a record.

**Done this session (local commits on `merge/m12-eq-dynamics`, `9fae1ed5` pushed; `de442233` and `c852df2b` NOT pushed yet):**
- ✅ **CI in shards** (`9fae1ed5`, pushed): `cargo-test` left the three gates jobs for a `rust-tests` matrix (linux/windows/macos × shards 1–4, `WAVELYNE_TEST_SHARD=i/4`), planned by `scripts/lib/test-shards.mjs` (light packages whole, heavy ones split by test target, `the_preset_gate` split by library in every shard); every job's limit back to 90; failing binaries print their output at once on GitHub; macOS's empty Rust cache fixed (the toolchain's bin on the PATH). Proved locally: shard 1/4, 80 binaries green in 13.4 min. **Run 47930528378** (the first sharded run) was in progress at 16:36: supply chain ✅ 3 min; rust tests linux 2/4 ✅ 22 min, 3/4 ✅ 28 min, 4/4 ✅ 19 min; the rest running. ⚠ **Push `de442233` and `c852df2b` only after it ends** (a push to the branch cancels its run); then fast-forward `main` once a run is green (pushing both branches at once doubles the jobs past GitHub's 20 at once).
- ✅ **TASK-1401.1** (`de442233`): *larynx synth*, never *talkbox*, in MIDI Master's style names, the G-funk tag and the timbre hint `larynx_synth`; the names gate reads *talkbox* in any case.
- ✅ **TASK-1401.2** (`c852df2b`): *What plays next* (was *Follow action*), *Every EQ in the project* (was *All instances*), *Wavelyne Analog Synth* on the site and in the plan; the gate holds all three. **TASK-1401's items 3–5 remain** (Song view's *move section* read; the roll's time selection pinned by a test; item 5's Bose list, which the check below widens).
- ✅ **The owner's intro rule** (global `CLAUDE.md`, 2026-12-07): on the very first start the intro plays **before the EULA**, then the app; never again. Wavelyne already does it (`should_play_splash`, `splashSeen` written when the intro ends, the EULA after it).
- ✅ **`C:\Users\miken\Desktop\TotalClaudation.md`** (his request): every project's lines and commits since 2026-08-07, and Claude Code's hours where the logs survive (7–10 Aug and 30 Oct onward), no personal details. Generator: the session scratchpad's `totals.mjs` + `report.mjs`.
- ⏳ **Still open from step 1:** the four red test binaries seen in the first run (Windows `wavelyne_hostproc`, `wavelyne_audio`; macOS `freally_drag`, `listening_keeps_nothing`) — read their output in run 47930528378's shards (now printed at once), fix with a test red first; the two timing tests (`the_m12_devices_within_their_budgets` passed on Linux shard 2/4 this run; `the_shaper_within_its_budget` not yet seen) — bring him the question only if they go red again, with GitHub's numbers.

**⛔ M12–M14's legal check is BACK (both agents, 2026-12-07) — his decisions first, before any M12–M14 code.** Not legal advice; claims read in his Chrome. The full reports are summarised here:
- **Changes the rules already decide (a live patent that plainly reads is changed; he is told):** (c1) the Voice Changer's Snap to Scale keeps a held note past the midpoint like Tune did before D14 (EP 2,747,074 B1, to 2033-12-18) → reuse Tune's D14 rule from `crates/wavelyne-tune/src/correct.rs`; (c5) 679B's promo encoder makes H.264 + AAC → VP9/AV1 + Opus in WebM; (c6) plan text still describing retired features (630 spectral transients, 643 plate sizes and `@devices.plate.sizes`, 649 audio-transient trigger, 666 transient detection, 626 spectral shape) and references' own control words (631, 632, 625, 621, 647, 651) → rewrite to the built names; (c10) about 25 clean-room entries meant for labels sit in `names` mode → move to `labels`, rename the Delay's filter character *Scream*; (c12) `scripts/presets/wavetable-library.mjs` `LIBRARY_TAG = 'shared-v31'` is stale → the folded crates' tag; (c13/c14) record generic device names and the wavetable export's `clm ` chunk as cleared; the register's D-rule dates corrected (D5 to 2038-03-18, D6 to 2030-04-24, D8 is B1, D3's EP 4,380,049 now granted B1).
- **His choices (several workarounds each, recommended first, all free):**
  1. **Native Instruments US 8,750,530 B2 (to 2032-06-28) reads on the wavetable's Vocode warp** (built): (i) a classic channel vocoder — multiply by the other oscillator's band envelope only, never divide by its own, an optional fixed tilt; (ii) Vocode out until 2032; (iii) a licence, later. **Unclear on the same patent:** Formant Hold/Move (TASK-666) and Wavelyne Harmony (built) — (i) Harmony on the TD-PSOLA engine, Formant Hold/Move held to 2032; (ii) keep both, recorded outside. **Match EQ** (TASK-621): (i) one static parametric EQ fitted to the third-octave difference; (ii) held to 2032.
  2. **Eventide US 12,689,866 B2 (to 2044-05-01), unclear leaning reads on Wavelyne Sub 2's Light mode** (built, M11): (i) retire Light (Best and Balanced stay); (ii) a flip-flop octave divider (octaves only); (iii) a sine at the tracked fundamental.
  3. **oeksound's 2023 family (FI 131,506 B1 granted; EP/US/JP pending), unclear leaning outside on Resonance Tame/Balance** (built): (i) a new rule D46 (no fixed weighting before the envelope; Balance never fits-and-subtracts a curve; one response per frame; the loudness hold after the inverse transform); (ii) a median envelope; (iii) re-read when granted.
  4. **Sketch** (TASK-621; Apple US 9,530,396 B2, to 2030-09-22): (i) Sketch draws the EQ's own curve, never the audio's spectrum; (ii) hold Sketch to 2030. Plus a new rule: no narrowband analytic-pair pitch shifting (spectral pitch stays on the STFT).
  5. **Random pitch left after his 2026-12-06 choice** (Mixed In Key US 11,640,815 B2): the synth arpeggiator's Random and Random Walk orders → a fixed Scatter and a fixed walk (recommended) or retired; Pitch Delay's random scale-snapped grain pitches → the same, or recorded outside (audio grains, not a melody).
  6. **User-set all-pass filters** (EQ *All pass* band, the compressor's key-EQ all-pass, the Filter device's and the wavetable's all-pass family; Bose US 12,356,159 B2): (i) add them to TASK-1401.5's *recorded outside* with the true basis (decades-old all-pass sections); (ii) retire the EQ's and the Filter's all-pass shapes.
  7. **Echo Reverb's Warp** (US 10,559,295 B1 claim 10; and its ten controls match the reference's labels): (i) fixed line ratios per mode, Warp retired; (ii) renamed with a written reading.
  8. **The v0.20.0 changelog** (live on the site) says *natural phase*, *instance list*, *dimension-style ensemble*, and *plate sizes* (no longer true): (i) rewrite at 676.3; (ii) keep CHANGELOG.md as the record, change the site only.
  9. **Preset names:** a detuned-bass word taken from an artist's alias (23 presets and a tag; the reports name the files) → rename (e.g. *Detuned Saw Bass*), or keep as a genre word with its basis recorded; *Hoover Bass/Stab* (a registered mark) → rename; *Previous Beat Repeat* → rename and add *Beat Repeat* to the gate; *Halftime …* → *Half-Time …*; *Clip Sequencer* → maybe *Note clips*.
- **Nothing found to drop a task**; the 2026-11-12 follow-up list is closed; no D-rule can relax yet (earliest D16 after 2027-04-04, D9 after 2028-07-04). Lead outside the list: Waves US 11,687,314 B2 against the suggestions feature.

**Since (16:40–17:00):** run 47930528378: all four Linux shards ✅ (29/22/28/19 min), Windows 1/4 ✅ 31 min, macOS 3/4 ✅ 40 min; `gates · windows` and `gates · linux` ❌ on **cargo fmt** only (the shard code's layout; fixed locally in `308fc223`, the project's fmt gate green); **Windows 4/4 ❌ on timing only**: the Shaper 25.4 % (line 25 %), the Filter 26.4 % (25 %), the Saturator 72.2 % (60 %), and `perf::tests::the_os_layer_sees_this_process_working` starved in the lanes (0.065 vs 0.075). ✅ **His answer, 2026-12-07: "Strict on PC, report on GitHub (Recommended)"** (memory `budget-tests-on-github`): on GitHub (`GITHUB_ACTIONS`) every wall-clock budget bench prints its numbers and fails only past 100 % of a block; the strict lines stay on his PC; the perf meter test moves to ALONE_TESTS (run alone, not weakened). Build that next, with a test. ✅ GitHub's About line fixed (`gh repo edit`; it said *Freally Oscillate. All Rights Reserved.*); ✅ the docs sites published (`ede8317`: Wavelyne 42 files, File Manager 37; Wavelyne's from `9fae1ed5`, so publish again after the push); ✅ new global rule: the repo's public face (About, README, docs site, features pages) current at every closeout. Windows 2/4, 3/4, macOS 1/2/4 and `gates · macos` were still running at 17:00.

**After the compact (~17:10–18:30):** ✅ **README.md and a new `Flagship-Features.md`** (`7289a3a3`): the README's status, *Where it is today* (six new Done sections) and *What's in it* match the code (no installers, MIDI Master's panel not wired yet said so, Stem-to-Generators gone, "nothing generative, and no model but its own" as the site says, the masters as numbers you set, notes-only listening); Flagship-Features.md (348 lines) linked from the README's top. Names, clean-room, docs-site and Prettier gates clean. ✅ **`main` fast-forwarded to `7289a3a3`** (GitHub's front page shows `main`; it was already red, and the push adds the shards and the fmt fix), the working branch pushed with it (its duplicate run cancelled); ✅ **sites published** (dry run first: 38 Wavelyne files, TASK-1401.2's words in 18 languages). **Run 47930528378 ended**, every job read: Linux 1–4 ✅ (29/22/28/19 min); Windows 1/4 ✅ 31, 3/4 ✅ 41, 2/4 ❌ 56 (`schedule::tests::two_threads_publishing_at_once…`: its spawned thread started >20 ms late, a test race, and the EQ budget), 4/4 ❌ 38 (budgets + the perf test); macOS 3/4 ✅ 40, 1/4 ❌ 44 (`freally_drag`'s spool test: macOS's `$TMPDIR` is per-user, as the code says), 2/4 ❌ 46 (the EQ budget 33.5 %), 4/4 ❌ 40 (`listening_keeps_nothing`: macOS's data folder is `Library/Application Support/…`; the Saturator budget; **three clock tests run alone: `pacing` ×2 and `retro::tests::the_worker_sleeps_until_something_needs_it`** — a 10 ms tick ran every ~50 ms, a pedal wake took >50 ms); gates linux ❌ 31 / windows ❌ 30 (fmt only), macos ❌ 50 (fmt + two m13c sweeps past vitest's 5 s); supply chain ✅ 4. **Being fixed now (local):** his budget rule (`wavelyne_dsp::testing::budget_line`/`a_slow_block_fails`/`budget_words`, red first, every DSP budget bench on it), the perf test to ALONE_TESTS, the schedule test on a handshake (reproduced red with a 40 ms delay, green with it), the two macOS path tests, the m13c sweeps' 30 s. **⛔ For him:** the three macOS clock tests (not budgets, so his rule doesn't decide them) — a question with workarounds.

**(Done above) FIRST after the compact (the owner, 2026-12-07 ~17:05, ASAP):** (1) **README.md brought fully up to date** — the GitHub front page (`https://github.com/MikesRuthless12/freally-wavelyne`): *Where it is today* (line ~112), *What's in it* (~460) and the rest, with everything new from the last two weeks (327 commits since 2026-11-23: M14.2's stage families and courses, M14.5/M14.7's planned work, MIDI Master built inside, the legal changes and plain names, public AGPL, the picks M20–M22 as plans, CI on GitHub), nothing claimed that isn't built (the register: no "100 % AI-free" wording that the site already corrected; check the README's own claims against `docs/legal-review.md` › *The docs site*); (2) **a new `Flagship-Features.md` for Wavelyne** (his answer: *"A new one for Wavelyne (Recommended)"*), public, beside the README and linked from it: every flagship device and feature as built today, MIDI Master's included; plain names only (the names gate and the clean-room rule; reference products only as plain facts); (3) commit, push (after run 47930528378 ends), then publish the sites again. macOS 4/4 also red: `listening_keeps_nothing` (one of the four first-run reds), the Saturator 69.8 % (his budget rule), `pacing::tests::a_switched_off_worker_parks_and_a_ring_brings_it_back` (alone, timing).

**Next, in order:** (a) the run's results, gate by gate, and its reds fixed (the budget rule above; the perf test alone); push the local commits, then publish the sites again; (b) his answers to 1–9 above → recorded (roadmap, guide, changelog, register, `docs/legal/decisions-2026-12-07-m12.md`), the rule-decided changes made; (c) TASK-1401.3–5; (d) M12–M14's tasks, then TASK-676. Session-size rule unchanged: this session continues (compact, don't restart) until M12–M14 and TASK-676 are done.

**⛔⛔ LATEST (2026-12-07 ~18:30–21:30, unattended from ~19:30; the owner: "continue working until all tasks are done", "compact as needed"; NO MORE AGENTS — main window only):**
- **His answers, all given in chat tonight (no more waiting on him):** the nine M12–M14 choices → `docs/legal/decisions-2026-12-07-m12.md` (§ 1 Vocode → classic channel vocoder, as close to the real sound as possible, a modern GUI option; § 2 Harmony → TD-PSOLA, Formant Hold/Move held to 2032; § 3 Match EQ → static parametric fit; § 4 Sub 2 Light retired ✅; § 5 Resonance → median envelope + rule D46; § 6 Sketch draws the EQ's own curve + no narrowband analytic-pair pitch shifting; § 7 fixed Scatter/walk for arp Random/Random Walk and Pitch Delay's grains; § 8 user-set all-pass shapes OUT of the EQ and the Filter (detector-only all-pass stays); § 9 Echo Reverb Warp out (fixed ratios), v0.20.0 changelog rewritten at 676.3, flagged preset names renamed). His general rule (memory `clean-workaround-close-sound`): claim-independent workaround first, tuned close to the real thing. **The closeout:** build the release, install waits for him (676.6 deferred to his return); tag `v0.20.0` + push + fast-forward `main` + publish sites WITHOUT waiting, once every gate is green. macOS clocks: real fix (QoS, `qos.rs`, approved unsafe site) + his fallback (report on GitHub's Mac only, `pacing::clock_lines`).
- **Done tonight (pushed through `130e7548`; local after it):** `f128a9f6` CI fixes (budget rule, perf alone, schedule handshake, macOS paths, m13c 30 s); `734920f8` + `26f25ae8` macOS QoS + fallback (no libc, calls declared); `130e7548` TASK-1401.3–5 (move section read, roll time selection pinned, Bose outside list); `ba1cd341` private-docs ids out of the public record + vitest 30 s on GitHub; `55966cca` c12; `8562215a` c10 (+ `freally-private-docs` `b6b8c98`); `fb329149` Sub 2 Light retired + **Fix: Tone's Amount glides** (a click M11's test passed by luck); `dcb36d74`, `3433a2ef` fmt.
- **Run 47959950781 (at `130e7548`), read:** Linux 1–4 ✅; macOS 1/4 ✅ (drag), 2/4 ✅ (EQ budget under his rule), 3/4 ✅, 4/4 ❌ (clocks: QoS granted, still late → the fallback, `26f25ae8`); Windows 1/4 ✅, 2/4 ✅ (schedule), 3/4 ✅, 4/4 ❌ (read next); gates linux ❌ / macos ❌ (fmt; macOS clippy: libc unused → `26f25ae8`), windows ❌ (read next); supply chain ❌ (task ids → `ba1cd341`).
- **Since (~21:30–23:30):** pushed `dc223da3` (run 47968528047: supply chain ✅, gates · linux ✅, Linux 1/4 ✅ 2/4 ✅ 4/4 ❌ (read it), macOS 2/4 ✅, the rest still running at 23:30); `22275675` **c1** (Snap to Scale by time, D14); `d5e1d083` **c5** (promo VP9 + Opus WebM); `7fc120fc` **c6, c13, c14, D-dates**; `01fbb536` **9a Echo Reverb Warp retired** (fixed spread 0.4, echo modes keep their echoes on the Delay; Mod Depth macro). Windows 4/4 of run 47959950781 had no log (runner dropped, BlobNotFound); gates · windows there = fmt + the look sweep, both fixed.
- **⛔ SESSION ENDED HERE at the owner's word (2026-12-07 ~midnight: "stop after this task is complete i need to start a new session").** Last pushed: `26362dd6` (Fix: Tape Echo's Sway labels had no catalogue keys; run 47968528047's Linux 4/4 red was that). **Read the run on `26362dd6` first**, job by job. Also done this evening, outside Wavelyne: his prompt-enhancer mod (`~/.claude/mods/prompt-enhancer` v0.2.0: expert roles, Haiku then Fable, idle 1 min, 1221; 13 tests green) and the old `/pro` skill moved to the Recycle Bin at his word (30 copies, none ever on GitHub; memory `prompt-enhancer-mod`).
- **9c, scoped and not started:** "Reese" in 6 preset names (compressor, eq, pair, sub, width) + 15 Wavetable presets and their type tag `reese` (and `scripts/presets/**` generators and level data keyed by name; the 18 tag catalogues' `reese` key); "Hoover Bass", "Hoover Stab" + tag `hoover`; "Previous Beat Repeat" (stutter) + add *Beat Repeat* to the names gate; "Halftime Drop Filtered", "Halftime Pump" (shaper) → Half-Time; "Clip Sequencer" (en.json ×2, README, Flagship-Features) → Note Clips. CHANGELOG and the site's old entries change with 9b at 676.3.
- **Still to do, in order:** read the run on `26362dd6`; choices 1 (Vocode → channel vocoder), 2 (Harmony → TD-PSOLA), 3 (Match EQ → static parametric fit), 5 (Resonance → median envelope + D46), 6 (Sketch on the EQ's own curve), 7 (arp Random/Random Walk + Pitch Delay grains → fixed Scatter/walk), 8 (all-pass shapes out of EQ and Filter), 9b (changelog rewrite at 676.3), 9c (preset renames) in code (each red first, its own commit, the record's ⏳ filled); then TASK-676: 676.1–2 reviews in slices over tonight's and the legal changes, 676.3 version + changelog rewrite + coverage.json, 676.4/5 = GitHub green on all three, 676.9 release build (C: ≥200 GB; message peers), 676.10 prune keeping release files, tag + push + `main` + sites, 676.11 on paper; 676.6 install left for him.

## 📜 RECORD — the previous NOW (written 2026-12-07 ~13:45 CST, as the public-switch session ended)

**Where it stands:** ✅ **Wavelyne is PUBLIC since 2026-12-07 10:01 CST** (AGPL-3.0-only, dual-licensed; the audit clean; register › *Before Wavelyne goes public* 5; TASK-PUBLIC2 ✅). `main` = `merge/m12-eq-dynamics` = the commit carrying this handoff. **GitHub CI** (`ci.yml`: Windows, macOS, Linux and the supply-chain gates on GitHub's free standard runners, every push to any branch, nothing uploaded on a push) was enabled with this push (it had been disabled since the rewrites), and its **first public run** started with it. Commits no longer carry `[skip ci]`. Claude Desktop's work is committed with it: Phases **M20–M22** (his 100 picks, `v0.26.0`–`v0.28.0`, between M19 and the beta), build guide §§ F-52–F-54 and design rules D34–D45, `docs/feature-candidates.md` (all 514 ideas, public, his picks marked; the private copy with sources kept forever) and `docs/legal/decisions-2026-12-07-picks.md` (none out, nine changed in design, three renamed: *Phrase brush*, *Record the computer's sound*, **Wavelyne Larynx Synth**, his own name, searched clear in the US records and WIPO's Global Brand Database; screenshots kept privately).

**The next session, in order:**
1. **GitHub CI, made green on GitHub's runners** (the local runners only if GitHub is down; report every run gate by gate). **The first public run** (47901808883, dispatched by hand because the push's message carried the skip-ci marker in its body, memory `skip-ci-anywhere-in-message`) ran 90 minutes and was cut off on all three systems inside `cargo test`. **Fixed and pushed the same afternoon** (each reproduced first): the supply chain's stale skill credits (`vanished()` now asks git, not the disk) and five Rust advisories (url, cookie, serde_json, a yanked pin-project-lite); vitest's installer-licence path (written at bundle time, now pinned to its writer), the tours' clean-room check (skips where the private list is absent, like its sister test), and the skill credits; clippy's Windows-only test (`no_dll_from_the_working_directory.rs`: in a Windows-only module now) and `IDLE_PUMP` (Windows-only). **Still to do, first:** (a) **the time:** the three gates jobs' `timeout-minutes` is raised to 240 as a stopgap (free on a public repository); split the Rust test suite across parallel jobs (a matrix of shards) so each system finishes well inside 90, then bring the limit back down; (b) **the timing tests** `the_m12_devices_within_their_budgets` and `the_shaper_within_its_budget` failed on Linux, re-run alone too: GitHub's shared 4-core machines are slower than his PC, so decide with him how a budget test reads on a shared runner (a CI factor, or report-only there with the strict budget kept locally) — never weakened silently; (c) **red binaries seen before the cut-off**, not yet read: Windows `wavelyne_hostproc` (unit tests) and `wavelyne_audio` (unit tests, 76 s), macOS `freally_drag` and `listening_keeps_nothing`. Read each log (`gh run view <id> --log-failed`), reproduce, fix with a test red first.
2. **TASK-1401** (Claude Desktop marked it ahead of the ladder, because the code it touches is already public): the word *talkbox* (TALKBOX is a live mark for audio software, US Reg. 4,364,746) and three other products' feature names come out of the built code (MIDI Master's style names: *talkbox* → *larynx synth*); the Song view's *move section* checked; the roll's time selection pinned by a test. Then add *talkbox* (and the three) to `check-product-names.mjs` section 4 so they never come back.
3. **Phases M12–M14 + their one closeout TASK-676 (`v0.20.0`): 54 open tasks, ALONE (36+ is one phase group a session), this ONE session, left running tonight and through tomorrow** (the session-size rule). **Context:** at 500K tokens, and again at 600K, 700K…, finish the task in hand, then ask him to type `/compact` with a focus line (his global rule of 2026-12-07; the status line and a hook say when); **compact, don't restart**: this session ends only when M12–M14 and TASK-676 are done, and at its end it tells him the next session below (M14.1 + M14.2, two small phases together). Before the first task's code: the whole task list checked (two agents at once; the register read first, so what is already cleared passes).
4. Queued small items: the RF64 fix for recordings past 4 GiB (KB-490 under TASK-033: every reader of takes, a sparse-file test red first); the Rust tests bind `127.0.0.1` only, so no test raises Windows' firewall prompt; `docs/ladder.json` and CHANGELOG's ladder rows for `v0.26.0`–`v0.28.0` when they should show on the site (no check fails without them); `web/spike/Cargo.lock` is stale: the WASM/native parity gate re-resolves it on every run (+281 −54 lines, left uncommitted in the working tree on 2026-12-07), so read it, run cargo-deny over it and commit the refreshed lock.

**The sessions after it** (his rule: two ADJACENT phases of ≤35 open tasks + their closeouts per session; 36+ alone; at each session's end, tell him the next one or two, *start a fresh session*, and how long to leave it running): (2) M14.1 (1) + M14.2 (14); (3) M14.5 (68, alone, 2–3 days, a fresh session each day); (4) M14.6 (14); (5) M14.7 (59, alone, 2 days); (6) M15 (13); (7) M16 (42 with M16.5 folded in, alone); (8) M17 (17) + M18 (10); (9) M19 (9) + M20 (33); (10) M21 (32) + M22 (31); (11) MB, the beta (12); (12) MR, the RC (34, alone); (13) MV (11) + ME (7). ⛔ **M20, M21, M22: a FRESH re-check of every pick before the phase's first code** (patents searched again, the workaround read again, names; his word; memory `recheck-picks-before-coding`). **The phone memo (W-073, M22):** its task's first step is the check (his condition, `docs/legal/decisions-2026-12-07.md` § 6). Two facts for that check: many phones record AAC by default, and Wavelyne decodes no AAC, so the page asks for the recorder's lossless or WAV setting (or the guide). A page served over the home Wi-Fi is not a secure context, so the phone's browser cannot record on that page, and the phone's own recorder plus an upload is the way, as he chose. W-099's working name is *band echo* until M22 names its device (*Band Echo* can't be used: a plugin named Bandecho exists).

**Round 2 of his picks, 2026-12-07: all 414 remaining ideas picked** (`docs/feature-candidates.md`, marked by Claude Desktop, which marks picks only; the coding session writes the plan). **v2.0.0:** W-085 and W-104–W-202; **v3.0.0:** W-203–W-302; **v4.0.0:** W-303–W-402; **v5.0.0:** W-403–W-502 (100 each); **14 untagged, for the coding session to place, 3 or 4 per version, each where its area fits:** W-065, W-083, W-503–W-514. Each version then holds 103 or 104 picks, which become **three phases of 35 tasks or fewer** (12 phases in all), on the road to that version (after `v1.0.0`: `v1.1.0`, `v1.2.0`… before `v2.0.0`, whose headline stays Build N10, Wavelyne in a browser; the same for `v3.0.0`–`v5.0.0`). **When: a session of its own, on his word, not decided yet.** That session runs the full check first (two agents at once; his choices, with workarounds, recorded in the roadmap, the guide, the changelog and the register), then writes the phases into the roadmap and the build-prompts guide. Every phase still gets its fresh re-check before its first code.

**Waiting for his word** (each written in the record below, *FOR THE OWNER IN THE MORNING*): **M2** the four keyboard models' looks; **M3** the handpan's model; **M4** the picture track's video export; **M5** reading three manuals' PDFs; **M7** the kits' takes (three per sound recommended); **M8** *dimension-style ensemble* → plain words. ⚠ If Windows' firewall prompt for Freally Wavelyne is still on his screen: his choice, and *Cancel* is safe.

**This afternoon's last state (2026-12-07 ~15:35):** the CI fixes are pushed (`d645fc24`), and the push started CI on both branch names (`main` 47921151244, `merge/m12-eq-dynamics` 47921151196), each with the gates' limit at 240 minutes; this handoff's own push restarts them (a later push to a branch cancels its running run). His usage tracker runs on every session's status line (week %, pace, what's left at the reset, `Ctx …K`), all on his PC; never write its numbers anywhere public.

**Standing:** before any heavy job on C: (a release build, a big local run), message every open session (File Manager's, `freally-file-manager-*`; never `miken-bc`), then C:'s space and the 4 GB RAM floor; the target clean right after a release build. Claude Desktop may work in this folder again: stage only your own files, and check the staged list before every commit.

## 📜 RECORD (the morning of 2026-12-07; every open item is carried into ▶▶ NOW above) ☀ FOR THE OWNER, MORNING OF 2026-12-07 — what the night did, in one place (details below)

- ✅ **Step 2** (`81af0352`): the 53 third-party skill files and the Reticle command untracked (still on disk); the two credits name lists moved to `freally-private-docs` (`ce64c83`).
- ✅ **Rewrite #12 force-pushed (~03:05)**: every branch and tag (45 refs) rewritten — the dropped folders, the skills, the credits lists, the former roster's names in 18 files' old versions and in 4 commit messages, three inventors' names, and a pack name spelled as a character class in old `.gitignore` versions. Found by two extra scans the audit's matcher couldn't do (single-word names, *"-type"* phrasing); ordinary words left alone. The public audit after it: 0 names (but the ordinary words), 0 addresses, no pull refs. The old history's bundle is kept on his PC.
- ✅ **`main` = the working line** (`b5a3572e`, then every push since): main's old history kept, the working line's tree.
- ⛔ **SESSION SIZE (the owner, 2026-12-07; memory `session-size-phases`):** two ADJACENT small phases (≤35 open tasks each) + their closeouts per session; a 36+ phase alone (60+ spans 2–3 days, a fresh session each day); at every session's end tell him the next phase(s), one or two, *start a fresh session*, and how long to leave it running. Next after this session: **M12–M14 + closeout TASK-676 (`v0.20.0`), alone, all day.**
- ⛔ **His 100 picks → Phases M20–M22 (Claude Desktop writes them, 2026-12-07): when a session reaches each, a FRESH re-check of every item before its first code** (patents re-searched, workaround re-read, names; the two agents at once; no pass on the 2026-12-07 verdict: his word, memory `recheck-picks-before-coding`).
- ✅ **Names gate, section 4 (2026-12-07):** other companies' app and feature names never in the app's words or device names (`check-product-names.mjs`). **The phone memo** (his pick): his chosen design recorded in `docs/legal/decisions-2026-12-07.md` § 6 — ⛔ its task's first step is the check, before any code (his condition).
- ◐ **PUBLIC next** — ✅ **M6 answered 2026-12-07 morning: *"Drop from history (Recommended)"*** → ✅ **history rewrite #13 DONE ~09:00** (`private/` out of every commit: 165 files, only those; 9 refs force-pushed with a lease; this clone moved; `main` = `merge/m12-eq-dynamics` = the same commit on GitHub; bundle `wavelyne-13-before-…bundle` kept; the owner told so Claude Desktop may commit again). ✅ **`public_audit.py` clean; PUBLIC 10:01** (register › *Before Wavelyne goes public* 5; TASK-PUBLIC2 ✅). The build guide's licence lines (Claude Desktop's, his yes) and line 62's *the repository is public* (this session's, his word: *"i want you, the CLI to do that because you are making the repo public"*) committed together. GitHub CI's first public run follows this push. ⚠ **Claude Desktop (the owner's research chat, 500+ DAW features → his top 100 → the roadmap and build-prompts guide) works in this same folder and goes first** (his word): this session stays out of `docs/product-roadmap.md` and `docs/build-prompts-guide.md` while it works, stages only its own files, and tells him when the rewrite is done (he relays; Desktop holds its commits until then). ✅ **M1 answered 2026-12-07 morning, in this session's chat: the classics keep their composers' credits**, and his answer became a **new global, fleet-wide rule for every future app too**, *Names that are free and legal to use stay* (`~/.claude/CLAUDE.md`; relayed to File Manager's session; memory `no-names-in-public` refined). Recorded: roadmap TASK-961, the register (*Data*), `docs/legal/decisions-2026-12-07.md` § 6, `CHANGELOG.md` with its 17 translations (site current). GitHub CI (Windows, macOS, Linux on every push, standard runners only) is ready in `ci.yml` (`3caebd5d`) and runs the moment the repository is public.
- ✅ **The legal check of M14.2 + M14.7 before any code** (`docs/legal/decisions-2026-12-07.md`): **a live patent read on built code** — Fable Sounds US 8,404,958 B2 (per-note round robins, to 2028-01-17) — so Drums, the Multisampler and the wavetable's Multisample now share one round-robin counter per device (`241cc9d9`; measured: an eighth-note groove's kick and snare now repeat at the kits' two takes → **M7**); Apple's section-list patent changed a planned task; D24–D33; plain names.
- ✅ **Phase M14.2 merged** (`93e3c230`; the stage's other families, the synth, the nine courses), its plain names (*Tine/Reed Electric Piano*, *Clav*), the full local CI run then every red gate fixed and re-run green; **TASK-961** an exercise moves onto the instrument on the stage (`016fd1db`); **TASK-953** the bellows turn only between phrases (`3d22dcd9`); TASK-950's coverage entries (`ef656fb2`).
- ✅ **Phase M14.7's last online study** (TASK-1212, `5e1cf252`): Logic 10.0.1–13.0 and Pro Tools 12.5–2026.11 fixes — the known-bugs register now counts 11 DAWs, 314 bugs under 78 tasks.
- ✅ **The docs site current** (`b6939b37`): 24 changelog blocks translated into 17 languages (red since 2026-12-05).
- ⚠ **A defect found in Wavelyne's own code** by reading the lessons against it (`63139a01`, KB-490 under TASK-033): a recording past 4 GiB (about 3 h 6 min of stereo at 48 kHz) keeps a saturated WAV header, so a reader sees only its first 4 GiB (every sample stays on disk). The fix (RF64, EBU Tech 3306, free; every reader of takes taught it; a sparse-file test red first) is the next session's first build task — not built unattended, since it touches every WAV reader.
- ⚠ **On his screen:** a Windows Security firewall prompt for Freally Wavelyne (from a pairing test) — his choice; *Cancel* is safe.
- ⛔ **His questions, M1–M8**, are in the section just below (*FOR THE OWNER IN THE MORNING*).

## 📜 RECORD (2026-12-06 afternoon → 2026-12-07 morning; done, its open items carried into ▶▶ NOW at the top) — the owner was away 2–3 hours (usage at 96%, reset 10 PM CST); Wavelyne went PUBLIC 2026-12-07 10:01

**His words today** (to every session): *"you are being left unattended, keep going and full report when you are done … update the handoff for this current session and all my other current sessions"*; *"everything fully green for github pushes that are publicly run thorough my public repos, and ensure that you ask if unsure and save that for the report for later"*; *"Wavelyne is going public today … it will be fully public by the end of tonight"*; *"ensure that we run full github pushed ci runners for windows/macos/linux … as soon as they go public and ensure those are all always green … especially for this project"*.

**Done today** (all pushed unless said): his four choices recorded (`docs/legal/decisions-2026-12-06.md`, `6c89ea75`); the three overwritten files put back (copies kept as `*.recovered-0544`); his approved cleanup (11 files to the Recycle Bin, 3 backup refs removed; recorded in four registers); three global rules added to `~/.claude/CLAUDE.md` and relayed (old private repos go once their work is public, asked first; what can't stay public/free/legal is removed, the record always kept, a legal hold on any claim; both fleet-wide, the dual licence always kept possible); Tune on the roster with its face (`9757e987`, `d7ecd885`); the patent readings.

✅ **Unblocked (his yes, 15:49): `target/` pruned, C: at 354.8 GB free.** His answers: A yes (done); B and C yes (done, recorded in `docs/legal-review.md`); D keep the key and deploy key (local runners); E the published record stays. He said yes to the whole task list below and asked that **this handoff be updated after every task** (usage 97% until 10 PM CST). ⚠ New audit item: **53 files of third-party Claude skills are tracked in `.claude/skills/`** — not his, not cleared: out of the public repository before the switch (ask him, or `git rm --cached` and ignore them).

**▶▶ THE NIGHT SESSION'S PROGRESS (`freally-wavelyne-5c`, from 23:30 2026-12-06; updated after every task):** ✅ **his yes to all four (a)–(d) restated in THIS session's own chat, ~23:30** (*"My yes, in this chat, to all four"*), with: stay in talks with File Manager's session (`freally-file-manager-56` tonight) all night, hold every heavy job (the rewrite included) until it messages *"done"*, never message `miken-bc`, keep every branch, delete nothing; then M14.2 and M14.7 into the task list, the whole list checked (two agents at once) before any code. **And, ~23:40:** for patent/copyright/trademark questions, the rules first, then File Manager's session; still unsure → don't act, written for his morning (memory `legal-questions-unsure-wait`). ✅ **Step 1:** File Manager messaged 23:30 (RAM 18.1 GB, C: 326 GB). ✅ **Step 2 done (`81af0352`, pushed):** `.claude/skills/` (53) and `.claude/commands/reticle.md` untracked and ignored, on disk still; the two credits lists in `freally-private-docs` (`ce64c83`, byte for byte) and their working copies to the Recycle Bin; recorded in `docs/legal-review.md`. ⏸ **Step 3 (rewrite #12) waits for File Manager's "done".** ✅ **Step 6 prepared (`3caebd5d`, pushed, `[skip ci]` until public):** `gates-windows` runs on every push beside Linux, macOS and the supply chain; `scripts/ci-triggers.test.mjs` pins standard runners only (watched failing on a larger runner). ⚠ **Found 23:40, before the rewrite:** (1) of the audit's 11 names in kept paths, 5 are ordinary words that must NOT be replaced (sampler *Zone 2* labels, chord tones *B G*, the carol *Ding Dong Merrily on High*, Pro Tools' *High Contrast* option; the legal register's list of them) — so `--replace-text` stays limited to the real hits by path (a file-info callback), never global; (2) the audit's matcher takes names of two words or more and ids only in backticks, so **single-word stage names and bare ids** (old `factory/src/timbre.rs`, `src/lib/ipc-types.ts`, `src/score/test/ipc-generations.json` show both) were never counted: a full-history scan for them (`scratchpad/rw12/scan_names.py`, private) runs once File Manager says done, and the rewrite takes out what it finds (ordinary-word hits reviewed by hand, never replaced blind). Two background agents ran the legal check of M14.2 + M14.7 (reports kept in `freally-private-docs\Freally Wavelyne\legal-check-2026-12-07\`, `33b0d6b`); its record is `docs/legal/decisions-2026-12-07.md`, its plan changes are in the roadmap (29 tasks' *Changed in the plan, 2026-12-07* lines, TASK-969.0 the merge, TASK-LEGAL3 ticked), the build guides and `CHANGELOG.md`. ✅ **File Manager said "done" at 00:03**; Wavelyne's heavy turn began 00:04 (told). ✅ **01:10: Fable Sounds' round-robin patent changed in the code, `241cc9d9` (pushed)** (Drums, Multisampler, wavetable Multisample → `devices::robin::SharedRobin`; 3 tests watched red first; the whole Rust suite 413 binaries green in 52 min — the preset gate alone 21; clippy clean). ✅ **03:05: REWRITE #12 DONE AND FORCE-PUSHED** (as `wavelyne-12b`; the first prepare, `wavelyne-12`, was stopped when a pack name spelled as a character class turned up in old `.gitignore` versions — its copies stay in `_rewrite-backups\2026-12-05\address-scrub\`, untouched, his to keep or clear). 45 refs on GitHub = the scrubbed copy; this clone's 45 refs moved (shared commits identical); the old history's bundle kept. Beyond the audit's two-word matcher, two more scans (single-word names and bare ids; names written as "*-type*") found real names in 18 files' old versions and 4 commit messages, all replaced by path (never globally: ordinary words like sampler zones, chord tones, a carol and an accessibility theme left alone), the 3 names still in today's tree fixed first (`13315bba`, now folded into history as an empty commit). Checked after: 0 names in 30,690 blobs and every message, 0 addresses, only the planned paths changed. Recorded in `docs/legal-review.md` › *The history*. The rules and scans are private (`_rewrite-backups\2026-12-06\wavelyne-rewrite-12\`, the scratchpad's `rw12/`). ✅ **03:22: STEP 4 DONE — `main` = the working line, `b5a3572e`** (main had diverged at 2026-09-02; its nine 2026-09-30 commits — CI, vitest 4.1.11, notices, a console-spy type, an ignore rule — are each carried in newer form on the working line, checked; a merge commit keeps main's history and takes the working line's tree; pushed as a fast-forward, no force; `merge/m12-eq-dynamics` fast-forwarded to it, so both are one commit; the default branch is `main`). ⏸ **Public (step 5) waits for M1 (and M6)**; GitHub CI (step 6) prepared (`3caebd5d`), runs once public. ◐ The public audit re-run (1 core, read-only) still going at 03:25. ✅ File Manager's benchmarks and app leg ended 03:42 (its 114 of 115; the red one its title-bar photo, caught behind the firewall prompt). ◐ **03:45 M14.2 MERGED LOCALLY (`93e3c230`, not pushed until green)**: 2 conflicts (the coverage list's splash entry; the notices, regenerated); the plain names applied (Tine/Reed Electric Piano, Clav; the keys course); no roster name, no old product name in the 1,498 incoming files. **ci:local full run on it** (`ci-local-full-20261207-0344.log`): 23 of 27 green through clippy, cargo test running; **red so far, each fixed in the tree, to re-run alone:** `cargo fmt` (one line of the 2026-12-05/06 fretting change, `frets/search.rs:281` — formatted after the run), *No private document is public* (the dated legal records on the site carried task ids and the handoff's name — reworded as features in words, as the 2026-12-06 record does; the gate passes), *Product names* (a patent owner's company in a coverage entry's text — now "a headphone-curve patent"), vitest (2 tests of `splash.order.test.ts`, from the M14.2 branch, pinned the old intro's Skip setting and finish function — updated to today's first-run-only intro, same checks, 6/6). **05:15 update:** the whole run ended 29 of 41 green in 67.5 min (last full run 31/41 in 52.5); the red re-run alone (`ci-local-only-20261207-0452.log`): names, private-docs, fmt green; vitest red only from load (15 workers failed to start beside File Manager's release build) — **re-run vitest alone when the PC is quiet**; cargo test's one red binary fixed and green alone (29/29: a cello stands its own model, a synth keys sound the synth keyboard, the harpsichord is a stage instrument — M14.2's design; the old test had pinned the grand). Commits (local, **not pushed until vitest is green**): `b9d3c40d` the red gates' fixes; `5e1cf252` TASK-1212 done; `ef656fb2` TASK-950's two coverage entries. ◐ **The docs site** (red since 2026-12-05: 24 changelog blocks never translated, one re-keyed by a count edit): catalogues backed up (scratchpad `i18n-before/`), `site:build` run, two agents translating into the 17 languages (scratchpad `tr/<lang>.json`); then merge, `site:build` again, `site:check`, commit. A stale changelog line ("waiting on your choice" for MIDI Master's fixed rules, decided and built 2026-12-06) corrected. ✅ **05:25 the docs site current** (`b6939b37`): 24 blocks × 17 languages merged, `site:check`, `check-docs-site`, private-docs and names all clean. ✅ French fixed 06:21 (`8ce60b89`: 112 *d'*/*qu'Wavelyne* → *de*/*que Wavelyne*, values only; the twelve *l'Wavelyne* are old changelog lines about the earlier splash's character, kept as published). Still for a speaker's pass: Turkish suffixes fitted to the old name (*Wavelyne'te*). **TASK-1212 ✅** (the register: 11 DAWs, 314 bugs under 78 tasks). Earlier: two background agents read M14.7's last online study (TASK-1212: Logic 10–13 and Pro Tools 12.5–2026.11 fixes) into `private/session-2026-11-30/changelogs/known_bugs_logic.py` / `known_bugs_protools.py` (new files; this session registers and renders them after).

**⛔ FOR THE OWNER IN THE MORNING (2026-12-07): questions only he can answer; each item waits, the rest go on** (his rule of ~23:40: the rules first, then File Manager's session; still unsure → written here). The full evidence: the night's legal-check reports (`scratchpad/legal-check/codedocs-report.md`, `patents-report.md`; copied into `freally-private-docs\Freally Wavelyne\legal-check-2026-12-07\` before the session ends).
- ✅ **M1 — DECIDED 2026-12-07: keep them** (his words: *"if it is 100% free, costs me or my end users nothing, breaks no current/past laws/patents/copyrights/trademarks/no issues whatsoever, then go ahead and keep it"*; made the global rule *Names that are free and legal to use stay*). The question as asked: **The classics' credits name their composers** (TASK-961, and the classics already in the app): 65 classic songs (all 1917 or earlier, US public domain) each show a `credit` such as a composer's or lyricist's name and year, and two titles carry a composer's name; `SOURCES.md` holds the provenance with names. Cleared 2026-12-04 a few hours *before* his no-names rule, which no later decision applies to composers. Options: (1) **descriptions instead of names** (e.g. *a German Romantic composer, 1868*), the provenance with names kept in `freally-private-docs` (recommended by the literal rule; free); (2) keep the names as plain attribution of public-domain authors, recorded as his decision; (3) no credit line at all. ⛔ **The public switch waits for this answer** (asked of File Manager's session first): the switch can't be undone, and this item was not in the audit summary he said yes to.
- **M2. Four built keyboard models carry one product's signature look each** (TASK-951/952: the reed and tine electric pianos, the clav, the tonewheel organ). No registered trade dress was found (word marks only), but the combination is each maker's. Options: (1) our own colours and finish plus one structural change per model (a free Blender change and re-render; recommended); (2) keep as built, the reading recorded; (3) those three electric keyboards on one generic stage keyboard of our own. The synth keyboard is a generic class design and is not touched by this.
- **M3. The handpan's model** (TASK-960): the generic word *Handpan* is right (HANG is a live mark); its maker asserts copyright in the instrument's form. Options: (1) visibly our own note-field layout, finish and proportions (recommended); (2) handpan sounds on the steel pan; (3) keep as built, recorded.
- **M4. The picture track's video export** (TASK-1280's addition to TASK-899): exporting the video with the mix needs H.264/HEVC (paid-pool codecs, out by his rule). Options: (1) drop the export; thumbnails through the OS's or webview's own decoder only, or AV1/VP9 only (recommended); (2) export AV1/VP9 + Opus only; (3) re-mux the original stream untouched (still an H.264/HEVC file: needs his explicit word).
- **M5. Pro Tools 12.0's *What's New*** survives only as a PDF on Avid's media server (TASK-1211), and Cubase 10 and older only as Steinberg's version-history PDFs (TASK-1203): read them, with his OK to download them (kept on his Desktop, never in a repository)?
- ✅ **M6 — DECIDED 2026-12-07: drop it from the history** (*"Drop from history (Recommended)"*; rewrite #13). The question as asked: **`private/` in the repository's history:** the folder of his notes, session scratch and studies (165 files) left the tree on 2026-12-05 (`167e2f36`, all of it in `freally-private-docs`), but its old versions are still in the history that goes public; the audit checked them for secrets, addresses, pack names and roster names (clean but the roster names rewrite #12 takes out). Options: (1) **drop `private/` from the history too** before public (one more path in the rewrite; his copies are whole in `freally-private-docs`; recommended, since his rule names *a private note* as something to ask); (2) keep it public as the record of how Wavelyne was made.
- **M7. The drum kits' two takes a sound, with the shared round robin** (measured, `decisions-2026-12-07.md` § 1): repeated notes, rolls, chords and four on the floor walk their takes as before (0 % repeats), but in an eighth-note groove the kick and the snare now keep one take (32.8 % of hits repeat; 13.8 % at sixteenths). Options: (1) **render the kits with three takes a sound** (every groove measured then walks with 0 % repeats; about half again the kits' memory; free; recommended); (2) keep two takes; (3) a seeded random take instead of the shared cycle (about 47 % repeats at two takes, everywhere).
- **M8 (small). "dimension-style ensemble"** in Wavelyne Chorus's description (`crates/wavelyne-dsp/src/registry.rs` `what_it_is`, `CHANGELOG.md` and the site's generated changelog with its translation keys) borrows the name of another maker's classic ensemble effect. By his 808 and Leslie precedents it would become plain words (*"a wide stereo ensemble"*); not changed unattended because the site's translation catalogues need re-keying with it and the bare word's mark status wasn't certain. Recommended: plain words, done with the next site build.
- **⚠ A Windows Security prompt is open on his screen** (seen by File Manager's session at 03:42): *"Do you want to allow public and private networks to access this app?"* for Freally Wavelyne. It came from this session's full Rust test run (00:30–01:20): `src-tauri/src/phone.rs`'s pairing test checks the phone port is free after Stop by binding it on every interface (`0.0.0.0:7434`), and that crate's test programs carry the app's name and publisher. **His choice; nothing was clicked.** *Cancel* is safe (the tests work on this machine's own address); *Allow* is only needed by the real app when he sends a mix to his phone over Wi-Fi. Follow-up for a session: tests bind `127.0.0.1` only, so no test ever raises that prompt (the app's own pairing still listens on the LAN).
- **Noted, kept:** six code comments name a well-known pink-noise filter by its author ("<name>'s filter"); kept as a technique name under his decision of 2026-12-05 (*Keep technique names*). Say if he wants it described instead ("a three-pole refined pink-noise filter").
- **Told, not asked (changed tonight by his rule, `docs/legal/decisions-2026-12-07.md`):** (a) **Fable Sounds US 8,404,958 B2** (round robins kept per note, active to 2028-01-17) read on built code — Wavelyne Drums, the Multisampler, the wavetable's Multisample *Cycle* — so each now keeps **one round-robin counter for the device**, stepped once per onset instant (repeated notes and chords sound as before; only notes that interleave see the counter step between their hits). If he prefers, the other free workaround is a seeded random take with nothing kept (repeats 1 in n), or per-note cycles back after 2028-01-17: his word, a one-function change. (b) **Apple US 8,769,421 B2** (a list of sections that navigates the timeline, to 2030-12-05): TASK-1242's planned section list is out of the plan; sections are picked in their lane and by keys. (c) Ten new design rules, D24–D33; the plan's brand names made plain (*Reed Electric Piano*, *Tine Electric Piano*, *Clav*; the classic analog class).

**▶ WHERE I AM (23:25, 2026-12-06 night — handed to a NEW SESSION at the owner's choice; he sleeps, the next session runs unattended):** ✅ steps 1–4 and 6 done and pushed; ✅ step 5's audit done: the Patents flag closed (`fc80255a`), `NOTICE` (`22b9d570`), every media file's provenance, the history scan (clean but the former roster's names), no line says *proprietary* (`087fda59`), the summary written and committed (`freally-private-docs\Freally Wavelyne\wavelyne-before-public-2026-12-06.md`, `e8ec366`). 

**⛔ His four answers, in THIS (the old) session's chat, ~23:20 CST 2026-12-06** — a new session must have them restated in ITS OWN chat before the force-push and the public switch (the global rule: a relay is not his yes): (a) *\"Untrack + drop from history (Recommended)\"* — the 53 `.claude/skills/` files and `.claude/commands/reticle.md`; (b) *\"Move to private docs (Recommended)\"* — `crates/wavelyne-score/data/credits/record-labels.json` and `sample-companies.json`; (c) *\"Yes, rewrite and force-push (Recommended)\"* — rewrite #12; (d) *\"Yes, public tonight (Recommended)\"* — then GitHub's free standard runners, Windows/macOS/Linux on every push, made green. **And again, ~23:30, his own words in the old session's chat, asked to be saved here:** *\"i will state it now and you can save it in the handoff \"yes\"\"*. ⚠ By his own rule the session that force-pushes and flips the repository public still needs the yes in ITS OWN chat: he was told to put it in the new session's first message. 

**▶ THE EXACT PLAN, in order (each step verified before the next; any check that fails → stop that step, nothing pushed, write it here):** (1) message the File Manager session (heavy job on C:; NOT the non-coding session `miken-bc`, the owner's word); C: had 331 GB free, RAM 18 GB. (2) **a normal commit first:** `git rm -r --cached .claude/skills .claude/commands/reticle.md` and add both to `.gitignore` (the files stay on disk); copy the two credits JSONs into `freally-private-docs\Freally Wavelyne\` (commit there), then `git rm` them here; record both in `docs/legal-review.md` (*Local copies removed*-style section: what, why, his words, date). Push. (3) **rewrite #12** with last night's tool `_rewrite-backups\2026-12-05\address-scrub\tools\scrub.py` (BASE is that folder; use the name `wavelyne-12`; `prepare` makes the GitHub copy, the bundle, the rewrite and the checks, pushing nothing): `SCRUB_PATHS_OUT=data/artists/;data/producers/;data/genres/;engine/;data/clean-room-denylist.json;.claude/skills/;.claude/commands/reticle.md;crates/wavelyne-score/data/credits/` (⚠ only those: top-level `data/` still holds `loudness-targets.json` and `spec-targets.json`, which stay; `scripts/check-denylist.mjs` is the current AI-denylist gate and stays); `SCRUB_MESSAGES` = a copy of the shared `messages.txt` plus rules for the 2 commit messages holding a former-roster name and commit `3aa907f9`'s two inventors' names (find them with the public audit's matcher; never print or commit the names); `SCRUB_REPLACE_TEXT` for the 11 names found in old versions of 15 files that still exist (the list: `_rewrite-backups\2026-12-06\wavelyne-rewrite-12\names-in-kept-paths.json`, private; replacements = the descriptive styles in `freally-private-docs\Freally MIDI Master\former-names\mapping-final-2026-12-01.json`) — ⚠ `--replace-text` is global and three of the names are 3 characters long, so first check none of the 11 occurs anywhere else in any blob (else use `regex:` rules with word bounds, or a blob callback limited to those 15 paths); `SCRUB_ALLOWED_PATHS` = exactly the dropped paths and those 15, so `push` refuses any other change. Then `scrub.py push wavelyne-12 MikesRuthless12/freally-wavelyne` (force-with-lease, workflows paused around it), then `scrub.py local wavelyne-12 <this clone>`. Re-run `public_audit.py` after: 0 former-roster names, 0 personal addresses. (4) **`main`**: merge `merge/m12-eq-dynamics` into `main` (fast-forward if it can), push; the default branch `main`. (5) **public**: `gh repo edit MikesRuthless12/freally-wavelyne --visibility public --accept-visibility-change-consequences`. (6) **GitHub CI**: the workflows on standard runners only (`ubuntu-latest`, `windows-latest`, `macos-*`; never larger runners; the Actions budget $0), on every push, nothing uploaded that is a build (no installer anywhere, the global rule); drop `[skip ci]` from commits once they are; get every leg green; the local runners kept complete as the fallback. (7) the handoff, the roadmap (TASK-PUBLIC2 ✅), the register, then the queue below. 

**⛔ ALL NIGHT, IN TALKS WITH FILE MANAGER'S SESSION** (the owner, ~23:45: *\"i want to ensure that the 2 coding sessions, this and File Managers stay in talks all night about ram left, etc. so that way they can know when the ram is too low etc.\"*; File Manager was told the same, both ways): (1) before any heavy job (build, bench, Docker, big test run, the rewrite) message it with what, how long, peak RAM and disk, and the free RAM and C: read just then; start only if free RAM stays at 4 GB or more with both running, else wait or ask it to; (2) when the job ends, say so with the free RAM; (3) during a long job, a short check-in about every 30 minutes (free RAM, free C:, what is running); (4) free RAM under 4 GB: say so at once and pause your OWN newest heavy job, never the other's. Find it with ListAgents (its name begins `freally-file-manager`); never the non-coding session. **⚠ 23:35: File Manager's session is running a release build and ~20 min of timed copy benchmarks on C:** and asked for a quiet PC: **hold every heavy job (the rewrite #12 included) until it messages \"done\"** (ListAgents; it was told the Wavelyne session changes). **Then the next two roadmap phases, his word ~23:40 (*\"start the next 2 phases in the roadmap and put them in the task list\"*; the Ultra plan, no 5-hour window):** **Phase M14.2** (the stage's other families — his order of 2026-11-18, *M14.2 first*; 14 open tasks; read `private/session-2026-11-18/handoff-m14-2.md` › START HERE) and **Phase M14.7** (every DAW's changelog — *\"then M14.7 goes on where it stopped\"*, 2026-11-30; 62 open). ⛔ Before the first task's code: the whole task list checked for patents, copyright and trademarks — two background agents at the same time (the code/docs one and the patent one), the register read first so what is already cleared passes; an item a live patent reads on is redesigned in the plan or left out; a question only he can answer is written for the morning and that item waits, the rest go on. Each task in the task list with its parts, the handoff updated after each. **Then, until he is back (his wish: as long as it can, 4–5 hours):** the handoff queue in order — TASK-1343 accessibility's rest, MIDI Master's panel slice (TASK-1340.10), Tune's device, Wavelyne's page with the retired apps' content — committed and pushed with the handoff updated after each task, no release build per task. Branches: none deleted (his rule); all go public as they are.

**The task list for tonight, in order** (TASK-LEGAL4 (a), TASK-LEGAL6, TASK-PUBLIC2):
1. ✅ **MIDI Master's fixed rules — DONE 18:40, merged into `merge/m12-eq-dynamics`:** engine 1,130/1,130, app 1,513/1,513, DSP all but the CPU-budget timing tests (skipped in debug, as always), front end 1,706/1,706, clippy clean. What changed in the tests, openly, by his choice: the variety floors are the fixed rules' measured ones (`common::MELODY_FLOOR` 40, `COUNTER_FLOOR` 250, `BASS_FLOOR` 5, harmony 3; measured 59/320/8/5 per 1,000 seeds); `melodic_variety`'s floor is that every part writes something, and its identical-artists check is now a report (styles that differed only in retired pitch weights write the same part); a reroll may give the same progression (`compose::host_meter`); same seed → same harmony; the copy guard proven on the melody; the snapshots re-blessed. Code added: a chord's extension by a **centred fixed proportional schedule** of the model's shares; `counter.rs::step_off_the_melody`.
2. ✅ **DONE 18:40** — **The moods renamed by music** (Amper US 10,163,429 B2): of the 435 mood names in `crates/midi-master/data/**/*.json`, the 29 emotion words (44 uses, 37 files) — no emotion words (euphoric, dark, moody, aggressive, sunny, soulful, menace …); feel, scale, density, era or place instead; tests that name moods follow.
3. ✅ **Randomizer's pitch axis retired** (done 16:10): `pitch` and `pitch_bias` `.retired()`, the note keeps its pitch, the pitch stream still drawn so timing and velocity stay put; `the_randomizer_never_moves_a_pitch` watched failing (*a note moved to 86*), then passing; the scatter tests and `a_retired_control_changes_nothing` (which now lists both) pass; clippy clean.
4. ✅ **DONE** — **Sheets reader follows the notes played, underlined** (Avid US 7,790,975 B2): an engine readout of note ids started/stopped; the reader underlines them, turns the page on the page's last note; no tempo or clock in the reader.
   **The design (found 18:10, not yet built):** (1) `wavelyne_audio::notes::NoteEvent` gains `tag: u64` (0 = none) by a `.tagged(tag)` builder, so its callers stay; (2) one `note_tag(clip_id, note_id) -> u64` in Rust (FNV-1a over the two ids' 32 bytes, masked to 53 bits so JavaScript holds it exactly, never 0), used by BOTH the worker (`crates/wavelyne-app/src/playback.rs` ~1539, the strike's `NoteEvent::on_with` and the `released(..)` off) and the sheet (`score/stage.rs::numbered_notes` / `notes_on`, which today keep only `(on, off, pitch, velocity)`: carry the tag through, the kept one where `dedup_by_key` merges); (3) the audio callback, where it drains `NoteRing` and hands a tagged NoteOn/NoteOff to the track's instrument, pushes `(tag, on)` into a new SPSC `PlayedRing` (fixed capacity, a dropped counter); (4) served on the meter scheme as `meter://localhost/notes` (beside `/faces`, `src-tauri/src/main.rs` `meter_response`; never through `invoke`, the meters' rule), fanned out per window like the meters' `Fanout`; (5) the sheet's notes carry `tag` in the `TrackSheet` binding; `src/state/played.ts` polls `/notes` each frame while playing and keeps the sounding set; (6) `SheetReader.tsx` underlines the notes whose tag sounds (still only tracks the mixer says are audible), and turns the page once the page's last engraved note has started; the playhead tick and `soundingAtTick` leave the reader's follow. Tests watched failing first: a tagged event comes out of `/notes`; a sheet note's tag equals the worker's for the same note; the reader underlines what is reported and nothing from a tick; the page turns on its last note.
5. **TASK-PUBLIC2's audit** (secrets, personal data, scrubbed names, roster names, media and every file's licence — his rule: *anything not cleared by both of us, tests/MIDI files included, is not used*, listed for him), the summary shown to him, then the switch, then **GitHub CI on Windows, macOS and Linux green** (the plan in the roadmap's CI section).
6. ✅ **DONE 19:35** (`073373cd`) — **The old names** in tracked files before public: *Oscillate* 134× in 44 files, *Ronin* 939× in 80 files — a rename sweep (keep the `.oscillaterack` opener).

**TASK-PUBLIC2, the read-only checks run so far (2026-12-06 afternoon, the current tree and commit metadata; the full history scan comes with the rewrite):** ✅ no private keys or tokens in tracked files; ✅ no personal address in files, and every commit's author/committer is `MikesRuthless12@users.noreply.github.com`, `freallyproducts@gmail.com`, `noreply@anthropic.com` or `noreply@github.com`; ✅ none of the scrubbed pack names; ✅ MIDI Master's `data/artists` and `data/producers` (2,352 files) are named by genre, era, tempo and instrument with no real names (the genre fold) — ⚠ the old names remain in git **history**, which the second rewrite (#12) takes out; ✅ the README's *proprietary* is a dated history line. Still to run: the full-history scan, every bundled file's licence and his rule *anything not cleared by both of us (tests and MIDI files included)*, media files, releases and Actions artifacts.

**✅ His questions A–E, answered 15:49:** A (prune `target/`) done, 205.74 GB freed, C: at 354.8 GB; B (Wavelyne's untracked leftovers, the old Ronin test plugin, the spare worktree) done; C (the pre-rename Oscillate copy, the empty Oscillate folders) done — all recorded in `docs/legal-review.md` (`e8c7330c`); D the old Oscillate key and its GitHub deploy key **kept** (local runners); E the published `decisions-2026-12-06.md` **stays**.

## ✅ Resolved earlier today (2026-12-06: the night's unattended work and the morning's choices) — nothing here is open

- **The night (unattended):** the legal checkpoint (`63fd3296`), the masters as numbers you set (`5e4dc27a`), fretting by fixed rules (`87ed42f0`), accessibility — announcements, the automation lane and audio editor from the keyboard, who is talking in a room (`3d972137`, `1fe75170`, `17a9315f`, `4bbe1123`), the patent register's open list read in Chrome (design rules D15–D23), the wavetable's Tiny Room fixed (TASK-LEGAL5), Wavelyne Tune on the roster with its face (`9757e987`, `d7ecd885`).
- **The morning's choices** (`docs/legal/decisions-2026-12-06.md`, `6c89ea75`): MIDI Master by fixed rules with musical moods; the Sheets reader follows the notes played, underlined; the Randomizer's pitch axis retired; the three files overwritten at 05:44 put back (their copies kept, then removed with B); `decisions-2026-12-05.md` published with his OK. Their work is the task list in ▶▶ NOW above.
- **Still his, from before:** #12 — the second history rewrite and `main` — is part of tonight's switch (step 5). ⚠ Commit `3aa907f9`'s message names two individual inventors; the rewrite takes it out.
- **Standing today:** before any heavy job that takes space on C:, message every open session, then C:'s space (200 GB for Wavelyne), then the 4 GB memory floor; right after any release build, the target clean (`target-prune.py`); GitHub's free public runners first once public, Windows, macOS and Linux, kept green.

## ⛔⛔ NEXT SESSION, FIRST TASK — 2026-12-05 night: the whole codebase and every branch, checked for patents, copyright and trademarks (the owner's word)

The owner, 2026-12-05 (in Freally Wavelyne's chat): *"i also need to do it for "Takelight and Capture" in their handoff as the first task and for any future tasks to ensure that i am not copying anyone's exact work"*, *"or getting copyright claims/patent claims against me"*. The same night, through Freally OS's session: run a full patent, trademark and copyright check across the **entire codebase and its repository (every branch, public or private)**, and its website pages, under his global rule *Nothing of anyone else's*. Do it **before any other task**, *NOTHING MOVES WHILE IDLE* included.

1. **Patents: every feature and every technique,** not a sample.
   - List the app's features from its code, then search each one on Google Patents: granted and pending applications, US, EP and the other offices.
   - Read every near hit's independent claims, word for word, and by equivalent.
   - A live patent whose claim reads is never a question for him: change the feature until no claim reads, or take it out. Each change gets a test watched failing on the old code first, and he is told.
   - A reading that turns on how far a claim reaches (a construction question) goes to him in chat, with your recommendation.
   - Expired or lapsed patents are free: record the expiry.
2. **Copyright: every file that is not his own,** in every branch's history as well as the tip.
   - That means code, fonts, images, icons, audio, presets, data sets, word lists, test vectors and fixtures, documentation text, and any score or edition.
   - Each must carry a licence that allows the project's licence, and be credited in `THIRD-PARTY-NOTICES.md`; or it comes out.
   - Nothing copied from another product: code, text, art, names or sounds.
3. **Trademarks:** another's name only as a plain, factual mention ("loads VST3 plugins", "ASIO driver"). That rules out product, device, preset or style names built on a brand: no *"… -style"*, no model numbers used as names. Each of his own product names is checked on the USPTO's free search.
4. **The register:** every item goes into `docs/legal-review.md` as **cleared / changed / flagged**, with the patent numbers and their status (active to YYYY-MM-DD, expired, lapsed, pending), the licence of every outside file, and the date. Then tell him what was found, in plain words.

**⛔ The plan is checked too, before anything is built** (the owner, the same night: *"it needs to check the roadmap and the build-prompts-guide, and ensure that all 6 of those repos have them"*, for the six products on freallyproducts.com, *"including the OS"*). This project's roadmap and build-prompts-guide are part of this first task. Every task and prompt in them not yet done is checked the same way: what it will build, against patents, copyright and trademarks. An item that would read on a live patent, copy someone's work, or use a brand as a name is changed in the plan before any of it is built, and the register says so. ⚠ If this project's roadmap or its build-prompts-guide is missing or only a backup, tell the owner first: the check needs both.

⚠ **In this repository the pass is under way (2026-12-05 night, task 17):** step 1 (the inventory of what is built and planned) is done and its findings fixed or put in the plan: Tune's Auto Key out, the 808/909/707/606, Rhodes, Wurlitzer, Clavinet and Leslie names plain, the split sheet's company lists out, AutoEq credited, cited researchers described, twelve roadmap tasks changed to follow his decisions — all in `docs/legal/decisions-2026-12-05.md` and the register. Step 2 (two patent agents, run together) was running; its findings go to him together, each with several workarounds, before anything they touch is built. ⚠ **Found on the way (not legal, pre-existing):** `the_m12_devices_within_their_budgets`'s *24 dynamic bells, linear phase, Medium* has one block at 104.5 % of its period (2,788 µs of 2,667; mean 11 %), twice running alone on 2026-12-06 — the linear-phase FFT done inside one block; it passed earlier the same night. No EQ code changed tonight. To spread the big FFT over blocks (or measure it on a quieter machine) at the next DSP task. Earlier the same night: see the register's *Patents* row and item 0 of the section below. Left: Apple US 8,759,658 (the fretting search), MIDI Master's generators, editing and warping, the copyright inventory (begun: kits, fonts, lesson starts, models and the dictionary each have a source and a credit) and the trademark scan. The public **`nih-plug` fork** (`MikesRuthless12/nih-plug`, from robbert-vdh/nih-plug, ISC) is this repository's to check as well: Wavelyne builds on it, so its licence, its credit and the changes made in the fork go in the register. ⚠ Freally Takelight's GitHub repository is archived (read-only): its handoff's commits are on this PC only until he un-archives it.

**⛔⛔ How the check is run, before any task list is worked on** (the owner, later the same night, now his global rule *Nothing of anyone else's*): *"ensure you check all patents/copyrights/trademarks before you even start the first task on the task list"*; *"no, before you start the entire task list whatsoever, you do a check on the entire task list/build-prompts guide/roadmap etc., then start doing the task list"*; *"and if it's a feature update, even if it's in memory from the session before, then that needs checked"*; *"start checking the patents/etc. before you start any coding/tasks on the task list altogether"*; *"it can use a background agent to check the docs/code/repo, and then another background agent to check the patents that are in place, then once i okay everything and make my choices, then that goes in the roadmap as my choice and the build-prompts guides if they need to change whatsoever and in the changelog, to ensure nothing is ever infringed upon"*; *"that includes all repos"*.
1. **Before any task of a task list is coded,** the whole task list, the build-prompts-guide and the roadmap (every item not yet done) are checked. Every feature update counts, from chat, the session before (memory, handoff, uncommitted work) or the plan. What the register already shows clean passes, said so.
2. **How:** one background agent lists what is built and what the plan will build; a second checks the patents in force against it, each near hit's own page read (status, claims).
3. **The findings go to the owner with recommendations; nothing is built until he okays them and chooses.** Each choice goes into the roadmap (his choice, dated, his words), the build-prompts-guide where it changes the plan, and the changelog; every verdict into `docs/legal-review.md`.
4. **"Allowed if free to all":** a patent licensed royalty-free, irrevocably, to every implementer (AV1, VP8/VP9, Opus, WebP, AVIF, W3C royalty-free standards, Microsoft's Open Specification Promise, Adobe's PDF licence) may be used, its licence in the register; a paid or negotiated one (H.264, HEVC, AAC, HEIC, RAR …) never.
5. **The two checks run at the same time, never one after the other**: the docs/code/repo agent and the patent agent start together, and every patent question goes to the owner together once both are back.
6. **A new project is checked before it exists** (the owner: *"this should be the standing rule for the entire codebase check for the first check for before a project even starts, and even before the repo is made, to ensure that you have the very first decisions before you even create the project because that could be the whole reason why you cannot even start a project"*): its idea and plan get the same two checks, and his decisions are recorded, before its repository is created.
7. **Every finding comes with several workarounds** (the owner: *"you need to also ensure that there are workarounds and offer your recommendation, plus multiple work arounds if they want to choose one of them, in case they only have one good one that is free/cheap (including mysself, but right now i don't have the money, but i might later in life)"*): the recommended one first, then the others, each with what it changes and what it costs (free; a one-time or yearly fee; a licence to negotiate). Free ones first; a paid one is still listed, marked *for later, if money allows*. Where only one is good, say so and why.
8. **The workaround record, once he has decided** (the owner: *"ensure that the last new fix patent item is in my documents as task as the recorded decision and why we are holding it in case i ever get a subpoena or something"*; *"i need recorded reasons for my workarounds, what my code will do, does do and how it is different …"*): `docs/legal/decisions-YYYY-MM-DD.md`, linked from `docs/legal-review.md`. **Theirs** first (type, name, number, owner, dates and expiry, status when read, the claim that came near), then **ours** on its own lines (the app and brand, what the code does and will do, what it uses, the code behind it, how it differs, his decision in his words with its date). Every held item is also a roadmap task saying why it is held.
9. **Names a user sees are plain words, never another company's model number or brand** (Wavelyne that night: *"808"* → *Sub*, *Leslie* → *Rotary*; a list of other companies' names taken out of the app).
10. **The workaround record's reach** (the owner: *"especially the apps on the freallyproducts.com website and the website itself"*; *"and any public repos of mine that are agpl-3.0 licensed"*; *"and dual-licensed"*): every repository and future project; each record sits beside its task (the roadmap task, the fix's commit, and its `docs/bug-fixes.md` entry where it is a fix).
11. **Every workaround 100% free and battle-tested** (*"the workarounds have to be completely 100% free to me and my end users and have to be proven workarounds, every new feature/workaround for patents/copyrights has to be battle tested fully"*): offered only when it costs nothing for him or any user, is a method others already use openly for the same job (named in the record), and is tested end to end in the app (its spec on the release build, against the real service where one is involved).
12. **As good as theirs, or close, and measured** (*"what i want is to find workarounds the keep the same efficiency/quality as current modern/patent/copyright claims with my workarounds"*, *"or close to"*): each workaround weighed on the job's own measures (speed, memory, energy, sound or picture quality, latency) against what it replaces; the recommended one is the closest; each says how close as a figure; once built, its head-to-head benchmark is part of its proof.
13. **No terms that can change for him: nothing signed with a platform** (*"nothing signed if i don't absolutely have to"*; for every app on freallyproducts.com, the website, and every future project): no app registration in his name; where a provider needs one, the person's own (bring-your-own app ID, guided step by step, said up front with why) and the provider's website; each route in the paid-options file as *free today, but its terms can change*. Freally File Manager is the reference.
14. **Before any download is ever posted, the whole check runs again** (*"before the downloads are ever posted by myself, we do another check against the patents again to see if any have expired or have changed, and if i need to i change my code and fix it, then post the first version that can be downloaded"*): **THE LEGAL CHECK BEFORE DOWNLOADS**, a roadmap task before the first installer at `v1.0.0`, again at `v2.0.0`, and a step of every release after: the two agents together, every registered patent read again (expired, newly granted, changed, lapsed), the code changed where a live claim now reads, his okay, the legal gate green; then he posts. (Freally OS's TASK-169A and TASK-606A are the reference.)

**How (what worked in Freally Wavelyne and Freally OS that night):**
- Search in his Chrome on patents.google.com. A same-origin `fetch('/xhr/query?url=…&exp=')` returns the results as JSON.
- Each patent's own page, `https://patents.google.com/patent/<NUMBER>/en`, is plain HTML. It holds the status line and the claims (`div.claim`; the independent ones carry no `claim-ref`).
- Freally Wavelyne's `docs/legal-review.md` *Patents* row is a worked example. Four reads were changed there that night: Landr US 9,304,988, Ubisoft US 9,132,348, Sunhouse US 10,283,101 and Apple US 8,759,658.
- ⚠ **Sunhouse's US 10,283,101 B2** (in force to 2035-09-25) claims an audio event classified by comparing its features with stored ones. The owner read it strictly: no drum piece, chord or key is named from audio. Check every classifier against it.
- ⚠ **Microsoft's US 9,171,386** (to 2034) matters if the app renders sub-pixel text on the GPU itself; a browser engine's own text rendering is the engine's.

**⛔ Before any new task list is started, every item on it is checked first** (the owner, the same night: *"i want to do the checks before it starts the entire task list when you first create a task-list of new items because code is done by roadmap tasks, which are built by my build-prompts-guide tasks"*). When a session first makes a task list of new items (from the roadmap, whose tasks come from the build-prompts-guide), it checks every item before beginning any:
- what the item will add copies no one's exact work (code, text, art, sounds, data, names);
- its technique practises no live patent: searched and read, the result in the register;
- another's trademark appears only as a factual mention.

An item a live patent reads on is redesigned in the plan, or dropped, before code. Each task's *Verify* still names its check (the global rule *Nothing of anyone else's › Checked before every task list*).

## ▶▶▶▶▶▶▶ NEXT SESSION, FIRST — 2026-12-05 evening (written as the afternoon's work ended): the owner's answers in chat, what they did, and what still waits for him

⚠ **Every commit id before 2026-12-05 ~15:15 changed** (the address scrub below). The docs still quote the old ids;
`docs/history/commit-map-2026-12-05.md` gives each one's new id. The ids in this section are the new ones.

### ⛔ What the owner answered in this session's chat (2026-12-05, about 14:45–15:00)

- **The address scrub and force-push (TASK-PUBLIC1): yes.** Done (below).
- **The full `ci:local`, the release build and the CDP check: yes, all three.** Done (below).
- **The updater:** he first picked *Remove the updater*, then at once: *"do not delete the updater for "Wavelyne""*,
  *"read the global rule for the updaters and talk to my other open claude session about it first"*, *"don't delete
  the updater!"*. Nothing of the updater was touched. The global rule now says it (*The updater: every app keeps
  one*): kept with its signing, automatic and manual, through freallyproducts.com when he says where the update
  files live; until then it finds nothing. Roadmap TASK-544A (Phase MV). Memory: `updater-stays`.
- **Technique names** (Karplus–Strong, Linkwitz–Riley, Butterworth, Hann, Fourier): **kept**; people cited as sources
  still become descriptions. Memory: `technique-names-kept`.
- **`data/kits/`** (the stray 41 MB of kitgen WAVs at the top of the folder): **deleted at his word.**

### ✅ What the afternoon did (all on `merge/m12-eq-dynamics` and `integrate/m12-14`, `[skip ci]`)

1. **`.claude/`'s outside files credited** (a peer's request from the Havoc Software audit; `9e3589a5`): the
   behaviour guidelines (MIT, word for word), the `frontend-design` skill (Apache-2.0), `security-audit` (MIT),
   `ui-ux-pro-max` (MIT, a partial copy), Reticle's guidance (Apache-2.0), in `THIRD-PARTY-NOTICES.md`'s last
   section from `scripts/lib/repository-only.mjs`, with a gate that refuses an uncredited file under `.claude/`.
2. **The site kit 7f36be892aae** synced (Freally OS joins the family; the wordmark still) (`0bcd1783`).
3. ⛔ **Patents: Dolby's 2006 audio-event family**, all 14 live members' claims read whole (twelve to 2027-03-30,
   US 9,450,551 B2 to 2029-07-19, US 9,136,810 B2 to 2029-08-17), the terms read with the patent's own description
   (an event boundary is a change in spectrum or level past a threshold; the field is dynamics controlled by
   events), every device read (`4b9f7f19`). **Retired, 17 controls**: the Transient Shaper's spectral mode (near
   word for word US 12,218,642 claim 1) and its 7 controls and its onset-armed Sustain Shape and Time; the Shaper's
   Detector Source (it hears the side-chain only, never its own input); the Reverb's Auto Gate, Gate Hold, Gate
   Sync; the wavetable's spectral Transients ×3 (its phase reset kept). Each watched failing on the old code first
   in `tests/a_retired_control_changes_nothing.rs` or its device's test. **Outside, each with its reason in the
   register:** gates, compressors, the limiter, the Ducker, Kick Carve, Sub, Stutter, the Smart Gate, Program EQ's
   Transient colour, the Echo's tap swell, Motion's level trigger, the shaped tail, every analysis. Six presets
   re-voiced (five Transient Shaper presets; the Reverb's *Gated Drum Burst* on the Shaped Tail's flat shape).
4. ⛔ **No installer on GitHub, ever** (the owner's global rule today): `ci.yml` builds and hashes, uploads nothing;
   `release.yml` stops at its first step; `release:upload` refuses; `scripts/no-installer-on-github.test.mjs`
   holds all three (`d7f6c3de`). The updater untouched.
5. ✅ **TASK-PUBLIC1, his personal addresses out of the whole history**, at his yes: the fleet's tools
   (`_rewrite-backups/2026-12-05/address-scrub/tools/scrub.py`), a bundle first; metadata 2,054 → 0, taggers
   12 → 0, 73 old file versions → 0 (a text rule, `wavelyne-text.txt`, never committed: six files' old versions);
   1,050 commits rewritten, one that only changed an address became empty; every tip tree unchanged; force-pushed
   with lease, 41 refs, GitHub equal to the scrubbed copy; this clone's 29 branches and 12 tags rewritten the same
   way (every shared commit identical), its worktree untouched; WSL holds no copy; 23,666 files on disk, 0 with an
   address. `docs/bug-fixes.md` written again (356 fixes). Kept as backups, never pushed: the before-bundles and
   copies in `_rewrite-backups`, the first metadata-only run beside them (`first-run-metadata-only.*`), and the
   2026-12-01 pre-rename backup. ⚠ The next `ci:linux` replaces its Docker volume's old `.git`.
6. **`ci:local`, full** (`C:/Users/miken/.claude/ci-logs/Freally Wavelyne/ci-local-full-20261205-1525.log`):
   **31 of 41 green, 4 red, 6 skipped, 52.5 min** (the last full run: 31 of 41 in 45.8 min, red then: licences,
   unit, clippy, cargo-test — all green now). The four reds, each left by earlier work, fixed (`0db6b307`):
   TypeScript (the morning's `spec.retired` filters on fixture types), Prettier (a long line in
   `e2e/smoke.spec.ts`), cargo test (the lesson starts still read `engine`'s git tag — the fold made it the
   workspace's copy, taken at shared-v35; the macOS splash test still timed the old 1.95 s logo — the scanner GIF
   is one 2 s sweep, measured), the docs site (the commit map was a `.txt` the site would serve — Markdown now).
   **Re-run alone** (`ci-local-only-20261205-1618.log`, then `--only=docs-site`): all green. **So: 35 of 41
   green, 0 red, 6 skipped by design** (the three Playwright gates, WASM parity, the studio budget bench, cargo deny
   advisories).
7. **TASK-PUBLIC2, the pre-public audit**: run over everything on GitHub; its summary for him is
   `freally-private-docs/Freally Wavelyne/wavelyne-before-public-2026-12-05.md` (`78c8e7e` there): addresses 0,
   secrets 0, pack names 0; ⚠ the former roster's 1,639 old files only in the history (the pushed branch
   `phase-8/generators-and-explorer`); ⚠ `main` (GitHub's default) still the old proprietary line. The tip's
   name screen found one real name: a preset whose name ended in a producer's stage name, renamed *Bass Sub Centred*
   (`c54ca95b`).
8. **The release build and the CDP check** (at his yes): `npm run tauri:build -- --no-bundle` on half the CPU,
   25 min 4 s, `target/release/freally-wavelyne.exe` (84 MB), kept on this PC only. No installer: `release:local`
   refuses while the Patents flag is open, as it should; nothing uploaded anywhere. ⚠ Built a minute before
   `c54ca95b`'s preset rename, so its channel-strip library still carries the old preset name. Over CDP, on scratch
   profiles: the night's check (`scratchpad/night-probe.mjs`: the scanner intro, first run only, Settings ▸
   Accessibility staged, applied, kept and restored) **14 of 15** — its one red, "the first run opens the splash
   window", is the probe's: a raw list of the WebView2 targets from launch shows `splash.html` from 0.9 s to
   5.4 s on the first run (the 4 s intro and its exit), and none on the second, so the intro plays and the
   probe's page detection misses it (to fix in the probe); the four device probes of today's changes
   (`probe-features.mjs --only=devices.no-plain-grid,devices.own-faces.frame,devices.hold-freeze,devices.look.live`)
   **223 of 224**, the red the probe's own (it asked for the Spring's retired Tension), fixed (`b3ad0636`) and
   re-run **85 of 85** with a new check that no retired control is drawn. `npm run target:clean` not run: the
   session's permission check refused it (it deletes build caches), so it waits for his word.
9. ⛔ **Patents, the evening (unattended, his rule: a reading feature is changed, never left for him):**
   - **The 17 technique areas** searched three ways and about 60 claims read: nothing reads (`2e781e08`).
   - **The European pass** (granted EP patents in force, every area): one read — **Landr's US 9,304,988 B2 /
     EP 3,039,674 B1 (to 2034)**, production settings picked from stored records by what the audio is. That
     was the **role table** (`suggest/role.rs`: a track's name read as kick, vocal, pad …, each with a stored
     level, floor, reduction, echo, room and ducker depth). **Taken out** (`2819c7d9`): every card suggestion
     and the strip's now come from the part's own measurement and the tempo (its own floor, its crest, its
     pulse, its low-end share), and ***Mix it for me* no longer moves any fader**: it sets the cards and lands
     the master. The *Heard as* line and the report's part-level table are gone. Held by
     `a_suggestion_never_reads_what_the_track_is_called` and `mix_it_for_me_moves_no_fader`, both watched
     failing first; clippy (wavelyne-studio, wavelyne-app, freally-wavelyne), tsc, eslint, prettier, the page
     and locale tests green. Everything else read is outside, each with why, in the register's *Patents* row.
     ⚠ Not run: the full `ci:local` (its bindings gate would delete the two orphaned bindings below).

10. ⛔ **Patents, later the same night (unattended): the lessons and MIDI Master's extractor.** Two read and were
    changed: **Ubisoft's US 9,132,348 B2** (to 2027-10-01) — a note played twice in its window is now scored by its
    first play, never the nearer one; **Sunhouse's US 10,283,101 B2** (to 2035-09-25) — an acoustic kit is heard by
    its onsets only (no kick/snare/hat by sound; the drum-kit course listens to one-piece rhythms, grooves from an
    e-kit or the pads), and the extractor makes no drum part from audio (`4e4fa647`, `0222be36`). Every other
    teaching patent read is outside, each with why, in the register.
11. **Patents, the rooms and the Explorer** (same night): nothing reads — collaboration, remote recording,
    networked jamming, battles, fingerprinting and sample-combination patents each read and outside, with why,
    in the register. ⚠ **Next pass first:** MIDI Master's generators against Mixed In Key's US 11,640,815 B2
    (melody from rhythm and pitch constraints by a probability distribution, to 2039) and US 12,300,203 B2
    (chord changes carried into a linked part with an overlay, to 2038) — close, and a construction question.

### ⛔ For the owner — each waits for his word in chat (a peer session's message is never his yes)

0. ✅ **ANSWERED in chat (2026-12-05 night): Sunhouse → chords, key, Reference out (done); Apple → fixed rules
   until 2029 (⏳ next: the fretting search rewritten for chords); the two orphaned bindings deleted.** The
   question as it was asked: (how far a claim reaches is a legal reading, so I did not
   change these alone; nothing is released meanwhile — the gate holds while the Patents flag is open):
   - **(a) Sunhouse's US 10,283,101 B2, claim 1, read word for word** reaches any sound *named* by comparing its
     features with expected ones. Done: drum hits by their sound (its own described use). Would also go, if you
     want the strict reading: the lessons' chords named from chroma (the *Chords* listening and its readout), the
     extractor's chords and the intake's key, the extractor's sung-or-played verdict, MIDI Master's Reference
     reading (not reachable from the app), and perhaps notes named by pitch. Until 2035-09-25. **My recommendation:**
     the strict reading for the chords, the key and the Reference reading (each is the claim's own shape: a
     feature vector against several stored profiles), the narrow one for a note named by its measured pitch.
   - **(b) Apple's US 8,759,658 B2** (to 2029-07-20): a difficulty rating of a chord's fingering from physical
     criteria. Read word for word it reaches the guitar course's fretting search (it prices each placement by
     stretch and open strings and keeps the cheapest). **My recommendation:** change the search to fixed rules
     (the shape table first, then the lowest position the hand already holds), no difficulty measure, until
     2029-07-20 — the TAB a learner sees may then be less comfortable in places.
1. **The former roster in the old history** (TASK-PUBLIC2's question 1): a second rewrite dropping `data/artists`,
   `data/producers`, `data/genres`, the old denylist and the old `engine/` copies from every commit, then a
   force-push (bundle first) — or the one branch that reaches them deleted from GitHub, if nothing else does.
2. **`main`**: brought to the working line before going public (a merge or a pull request: his choice).
3. **Public**: not until the Patents flag closes (TASK-LEGAL3 (d)'s 17 technique areas) and 1–2 are done.
4. **Two generated files nothing makes any more:** `src/bindings/PartLevel.ts` and `src/bindings/MixRole.ts`
   (the role table's). Nothing imports them; the `bindings` gate deletes such files on its next run, so the
   full `ci:local` waits for his yes to that.
5. **For his eyes:** *Mix it for me* now leaves every fader where he set it (only the cards and the master
   move): the balance is his. ⚠ **The docs site still says the old thing** and is fixed at the next site build
   (each line in all 18 languages, the catalogues re-keyed BEFORE `site:build` — memory `site-build-prunes-stale-keys`):
   `docs.80cd4454f137` (*Mix it for me* … "each part's level by what it is" → the cards and the master only, every
   fader left as set), `docs.41d09f811435` (*Listen* … "the strokes of a drum kit" → the timing of a drum kit's
   strokes, on one piece), and a CHANGELOG `[Unreleased]` *Changed* section for tonight's patent changes (the
   role table, the first play scored, the kit by onsets, no drum part from audio, the 17 Dolby controls).
6. **For his ear:** the six re-voiced presets (Transient Shaper: *Snare Body Ring Longer*, *Room Bloom*, *Click
   Lift Up Top*, *Smear Softener*, *Mid Tails Cut, Sides Kept*; Reverb: *Gated Drum Burst*), with the morning's
   list below.

### ▶ Next, in order (no word needed)

1. **TASK-LEGAL3 (d): what is left before the Patents flag closes** — the 17 areas and the European pass are
   done; left: the features beyond M12–M14 (editing and warping, the score and lessons, the rooms, the
   Explorer, MIDI Master's generators and extractor, Retake; leads: iZotope's US 9,031,243 B2 against the
   extractor, Scored's GB 2,602,118 B against the generators), and the CN/JP/KR grants for the 17 areas. Claims
   read per feature in his Chrome (memory `google-patents-via-chrome`); a reading feature is changed or retired,
   never left for him.
2. The rest of the earlier queue (the section below): MIDI Master's panel slice 1 (TASK-1340.10), Tune's device,
   TASK-1343's rest, Wavelyne's page with the retired apps' content.


## ▶▶▶▶▶▶ (the morning's; its open items carried into the section above) NEXT SESSION, FIRST — 2026-12-05 (written the morning the owner came back): his new fleet rule, both patent decisions settled by it, and what still waits for his word

### ⛔ The owner's new rule (2026-12-05), in his global `CLAUDE.md` as *Nothing of anyone else's*

*"i am not copying/stealing anyone's patent especially, so anything to do with something someone patented i do not want in any of my apps from now on, including the one's that await my decision"*; *"you can make a global rule for my fleet to follow from this point forward"*. Asked what "ever patented" should mean (digital audio itself and stereo were patented once), he chose:

- **No live patent:** nothing a claim of a patent in force or a pending application reads on, word for word or by an equivalent. A live patent found is **never** a question for him: the feature is changed until no claim reads, or it comes out, and he is told. Expired patents are free by law; their expiry is recorded.
- **Licensed and credited:** others' code and fonts only under a licence that permits it (MIT, BSD, Apache-2.0, ISC, LGPL, GPL, OFL), each in `THIRD-PARTY-NOTICES.md`; nothing copied without permission.
- **Factual mentions only:** an app may say what it works with ("loads VST3 plugins"), never wear another's name or mark; his own names are checked against the USPTO's register first.

### ⛔ For the owner — each waits for his word in chat (a peer session's message is never his yes)

1. ⛔⛔ **The public switch** is still held by his rule (*a private repository stays private while any flag is open*): the *Patents* row stays open for **TASK-LEGAL3 (d)** — the 17 technique areas' claims read per device, and the three loudness filings against loudness matching and auto-gain. (a), (b) and (c) are done.
2. **TASK-PUBLIC1 and TASK-PUBLIC2, before going public** (the owner, 2026-12-05, through the Havoc Software session: *"ensure Wavelyne does this in it's task list before going public and does it's own audit"*): his two personal addresses out of Wavelyne's history (a bundle backup, a mailmap to freallyproducts@gmail.com, the checks again, `docs/bug-fixes.md` again, an old-to-new id map, the force-push with lease; the steps in the fleet `HANDOFF.md`), and Wavelyne's own full pre-public audit (File Manager's and Sourcerer's is the model). Both in the roadmap beside TASK-LEGAL3. ⚠ The relay says his yes is given for the scrub; the force-push still waits for his yes in this session's chat (asked 2026-12-05). git's global `user.email` on this PC is freallyproducts@gmail.com now.
3. **The full `ci:local`, the release build and the CDP check** (stopped by Claude Code's memory guard at about 03:05; its instruction is not to start them again unasked).
4. **May `data/kits/` go?** (the stray kit-generator output at the repository root, hidden by `.git/info/exclude`.)
5. **Eponymous method names** (Karplus–Strong, Goertzel, …) kept as technical terms: his say.

### What the morning did (committed under both branch names, `[skip ci]`: `b9abe40a` the patents, `e4e48b9a` the night's red checks)

- ✅ **The room-size family (US 10,559,295 B1), taken out.** The independent claims (1, 5, 8, 10, 13) read again in his Chrome. The shared network has **no size setter** (`crate::fdn`: a device builds it at its own fixed lengths, `Fdn::at_scale`, and nothing moves a line after; Echo Reverb's echo time is the one placer, `set_lengths`, read as outside); the convolver never resamples its impulse. **Fourteen controls retired, their places kept** (`ParamSpec::retired`, carried to `PanelParam.retired`: no panel, face, card, recipe, route or lock draws or moves them, the devices read nothing from them, an old project's value is read past): Reverb Size, Early Size, Decay Mode, Decay Scale; Plate Size, Tension; Spring Tension; Room Length, Width, Height; the cabinet's Room; Stutter's and Shaper's Reverb Size; the rack convolver's Stretch. Also no longer sized by anything: the Reverb's 22 modes, the Room's chambers, Lo-Fi's 34 ambience types and Tail Stretch, MIDI Master's shimmer reverb (one fixed scale, 1.5, where its 13 signature sounds and Pitch Mod's knob each set one), the impulse match. Each device keeps its old default's lines, so an untouched device sounds as it did; the small modes and moved settings sound different.
- ✅ **Wavelyne Width vs US 8,391,498 B2, changed.** Width's own default held everything under 400 Hz back from the widening — the claimed processing. Now no split that keeps the lows out of a widening sits above 150 Hz or under 6 kHz (an octave clear of 300 Hz–3 kHz): Width's crossovers 40–150 Hz and 6–16 kHz (defaults 120 Hz, 8 kHz), the pair's floor and Sub's crossover 40–150 Hz, Bass Unison's crossover 40–150 Hz (its *Tight Mono Reese* preset now 150), Chorus's Low Keep 20–150 Hz; Utility's Spread now runs after its Width and mono fold.
- **Lines drawn, written in the register for him to overrule:** Echo Reverb's Delay (an echo time); a mode or chamber choice (a program, now that none sizes a network); MIDI Master's comb reverb's patch `size` (feedback only); an effect's own tone filters on its wet sound; two devices a producer chains.
- **Tests:** `tests/a_retired_control_changes_nothing.rs` (the list, and each retired control at either end changes no sample); Width's `no_split_holds_the_lows_back_between_150_hz_and_6_khz` and `the_default_widens_at_250_hz`; Utility's order test with an 800 Hz fold; the interface's every-control tests skip a retired control; the face fixtures written again. Also `factory::tests::no_preset_sets_or_moves_a_retired_control` (watched failing first: 328 findings; now none). **Every full suite of the five crates touched (wavelyne-dsp, wavelyne-studio, synth, wavelyne-project, wavelyne-app) run; every red fixed:** the factory sounds re-recorded with the reason (36 renders, 12 of MIDI Master's signature sounds, up to +29 % RMS: `glasswake`'s note, `naveinhale`'s release — for his ear); Siren's release golden (last night's DPW, not today's); the migration table at version 2 (`wavelyne_dsp::widened`: Width's two crossovers, Sub's, Bass Unison's — narrowed rows, an old lane's points held at the new end; `LANE_RANGES` 2); the Width correlation at 200 % written down anew (0.073, was 0.047: 120–400 Hz now goes through the mid band's copy; a longer copy measured no better); the bowed violin's brightness threshold 1.15 (last night's DPW: 1.197× now) — for his ear; the library tag test (last night's fold: the library is the workspace's own copy).
- **The presets, recomposed by their generators** (`scripts/presets/`): no preset sets a retired control or gives it a macro (the Reverb's 50 Size macros became Damping, the Room's 31 Length macros Pre-Delay, Stutter's 6 and the Plate's one went); the Room's presets carry the room they describe in their pre-delay (its nearest wall); Width's and the pairs' splits moved into the new ranges (*Low Mids Only* is *Mids Only*); one Bass Unison and two Sub presets 160/200 → 150 Hz. **Lo-Fi's 34 ambience types each keep the level their old lines gave them** (`√(0.45 / old size)`, Tail Stretch likewise), which brought six presets 3.5–6.5 dB over back into their window; one Shaper preset trimmed by the level loop; the 909 open hat in the Wavetable library decays to nothing over 700 ms (last night's longer measured tail had stopped it falling 40 dB in its second).
- ⚠ **For his ear:** the Reverb's modes on one set of lines (the small rooms sound larger, a little quieter; the church a little louder); the Plate's types; the Room's chambers and its presets; MIDI Master's 12 signature sounds above; Width at its new defaults (120 Hz / 8 kHz).
- ⏳ **TASK-LEGAL3 (d) begun:** Gaudio Lab's two loudness filings and EP 3,694,103 B1 read — outside. ⚠ **Dolby's 2006 audio-event gain family** (14 live US members: twelve to 2027-03-30, two to 2029) claims, broadly, marking an event where a characteristic changes past a threshold and modifying the audio on it: to read against every device that does (gates, transient shaper, ducker, Kick Carve, Stutter's triggers, the reverb's auto gate), claims in hand. Chrome's extension disconnected mid-reading; the members and their numbers are in the register.
- `docs/legal-review.md` (*Patents* (d) and the Width entry), TASK-LEGAL3 (a) ✅ (b) ✅, memory's READ FIRST line.


## ▶▶▶▶▶ (SUPERSEDED in part 2026-12-05 morning by the section above: its two decisions settled by the owner's new rule) NEXT SESSION, FIRST — 2026-12-05 morning (the night of 2026-12-04/05, written as it ended): what the night did, and what waits for the owner

### ⛔ For the owner, first — each waits for his word

1. ⛔⛔ **The public switch is held by his own rule.** *"A private repository stays private while any flag is open"* (his global rule, *Always legal*), and `docs/legal-review.md` still has one: **Patents, every feature**. The night closed most of it (below) but not all. Three ways forward, his choice:
   - **(a) settle the two decisions below, then the session finishes the rest and switches** (the fastest honest path);
   - **(b) switch now with the flag open** — his call alone, against his own rule, and recorded in the register if he makes it;
   - **(c) keep Wavelyne private until the follow-up searches are done** (a session's work, claims read per device).
   Everything else for the switch is ready (*Before your yes*, below), except a green full `ci:local` (below: stopped by the memory guard, waiting for his word).
2. **Decision: the room-size patent** (US 10,559,295 B1, an individual inventor's, active to 2038-12-07). Its claims cover a perceived-room-size control that adjusts an impulse before convolution (the rack convolver's **Stretch** reads directly), that changes a reverb network's delay-line lengths, that sets decay from size with air absorption, or that changes a room-derived modal bank's decay rates. **Reached:** Wavelyne Reverb's Size, Wavelyne Plate's Size, Shaper's hosted reverb, Stutter's reverb, the Room device's dimensions, the cabinet's Room, the rack convolver's Stretch. Prior art from decades of reverbs is likely, but that is a lawyer's question. **Clean alternatives:** a Size that changes only decay time, pre-delay and the early reflections' level; or the control left out. Each changes how those devices sound.
3. **Decision: Wavelyne Width and Dolby's US 8,391,498 B2** (active to 2029-11-23): decorrelating only above a 300 Hz–3 kHz split, for a playback system with close loudspeakers. Width's per-band widths can be set that way. **Clean alternatives:** never widen only above such a split (all bands widen together, or the split stays under 300 Hz), or keep Width as it is on his word.
4. **May `data/kits/` go?** A kit generator I ran with its old default path wrote 11 kits (regenerable, identical to `crates/midi-master/data/kits/`) into `data/kits/` at the repository root. Untracked; left in place under the no-delete rule.
5. **For his ear:** the re-measured pianos, marimba, glockenspiel and machine hats (yesterday's VCSL/E-GMD work); the machines' metal after the patent fix (up to 1.08 % RMS: the aliasing gone); MIDI Master's 18 re-rendered melodic kit pads (bells, keys, leads).

### What the night did (all committed and pushed under both branch names, `[skip ci]`)

- ✅ **The genre fold** (TASK-1340.4 B, signed off on the session's review): MIDI Master's dataset in `crates/midi-master/data/`, no names (fields stripped from 2,425 models, 68 modes renamed, 7,745 former names scanned), song-level progressions kept only where five other styles share them; its held-out tests back; its own synthesized kits and `kitgen` in.
- ✅ **Patents: PolyBLEP replaced** by differentiated polynomial waveforms (MIDI Master's synth, Wavelyne Siren, the drum synth), after Korg's live US 7,589,272 B2 was found; 103 factory renders re-blessed with the reason.
- ✅ **The 2026-11-12 patents check's own report was found** (its agent's hand-back, in freally-private-docs) and every item it left *for the attorney* was read the no-lawyer way: five lapsed; eleven active ones not read, each needing a step the device does not take (D1–D8, D10 hold in the code); Wavelyne Plate is not a modal bank; Tune's three Harman/Adeunis neighbours read and two design rules written (D12, D13); Tune's note hold (EP 2,747,074 B1) **replaced** (D14) — see the register's *Patents* row for every number, and **TASK-LEGAL3** for what closes the flag.
- ✅ **No names in anything public:** the papers' authors in code comments described by their work and year (40 files, comments only); eponymous method names (Karplus–Strong, Goertzel, …) kept as technical terms — ⚠ a choice made for him: say if those should go too.
- ✅ **private/ moved** to freally-private-docs (`97dc8b8` there), and out of the tree here (`d910997c`); nothing deleted.
- ✅ **CI on GitHub:** Linux and macOS on every push (the workflow and its test); while private, every commit still carries `[skip ci]`.
- ✅ **Wavelyne Tune's crate** (`crates/wavelyne-tune`, from Takelight): 39 tests, documented, clippy clean.
- ✅ **Accessibility:** Settings ▸ Accessibility (yesterday); tonight **the arrangement and the piano roll say the selection to a screen reader** (*"Verse take on Vocal, bar 5"*, *"C4, bar 2 beat 3, velocity 96"*, counted forms in 18 languages: `7e66b2d1`, `d428af3f`). The transport's state and armed track were already spoken (`<output>`). The rest of TASK-1343 is listed in the roadmap.
- ✅ **Bug fixes with the retired products:** `docs/bug-fixes.md` harvested with MIDI Master, Takelight, Handscore, Unloop and Flipcopy (353 fixes, the former-names list redacting; read for names: none). Wavelyne's *page* with their content waits for their features to be in Wavelyne (it would otherwise describe what isn't there yet); the Havoc Software session is told the fixes are ready.
- ⚠ **ci:local is NOT green yet, and the release build and CDP check did not run.** The full run (02:16, `C:\Users\miken\.claude\ci-logs\Freally Wavelyne\ci-local-full-20261205-0216.log`) reported 27 gates, **22 green**, against the last comparable full run (2026-12-04 17:51): *Stage the plugin sandbox* 3.0 min (+2.1), *Bake the one-shots* 5.5 min (+2.7), *TypeScript* 23 s, *clippy* 5.2 min (+4.1, a cold build), the 18 quick checks (kits, names, coverage, licences, no-HTTP, …) all green. **Red, all fixed and committed** (`b66f4df6`): *ESLint* (a useless escape from `495d05b0`), *cargo fmt* (two of tonight's files), *Prettier* (the folded dataset now ignored as MIDI Master's own repo ignores it), *Product names* (eight slips from the MIDI Master import), *Unit tests* (27: 26 timeouts under load, all 23 files then green alone, 351 tests; 1 real, my stray kit files, hidden). **Then Claude Code's memory guard stopped the run at about 03:05**, during *cargo test*'s build, while the Havoc Software session's File Manager CI, app leg and a release build ran beside it; no result for *cargo test* or the gates after it. The guard's own instruction is not to restart it without the owner's word, so **the full re-run, the release build (`npx tauri build --no-bundle`) and the CDP check wait for his yes.** The check is written: `freally-private-docs\Freally Wavelyne\night-2026-12-05\night-probe.mjs` (`node night-probe.mjs <repo> <out>`, a scratch profile only): the first-run intro, Settings ▸ Accessibility staged/applied/kept, and a second launch with no intro.
- ✅ **Wavelyne Tune's D14** (`00fd2c8f`): fixed midpoints, a crossing taken once it lasts 80 ms or at once past a semitone (a pure smoothing was tried first and refused by Tune's own corpus test).

### Next in the queue (not started tonight)

- **MIDI Master's panel, slice 1 (Generate)** — TASK-1340.10's port plan. The dataset ships the way MIDI Master's plugin ships it: one `include_dir!` over a build-copied `crates/midi-master/data` (its `plugin/src/dataset.rs`, loops left out), loaded once; then Tauri commands over `engine::dataset` and `engine::parts::render` (the style list, a session, a generated part) each with its unit test, then the generator page in Wavelyne's own controls, sounds and motion (the owner's *uniform* rule).
- **Wavelyne Tune's device** (1340.8): the crate is in; the device in `wavelyne-dsp`, its face, its strings, its `coverage.json` entry; D12–D14 held by tests.
- **Accessibility** (TASK-1343): the audio and automation editors' selections said the same way; the keyboard-only runs; the axe sweep in every colour-vision mode.
- **Wavelyne's page** with the retired products' content, as their features land.

### Before your yes: the public switch's audit summary (Freally Wavelyne)

- **Licence:** AGPL-3.0-only already (`LICENSE`, `Cargo.toml`, `package.json`).
- **Legal register:** one flag open (Patents), above.
- **History, to rewrite on a copy** (never the live repository; `public_rewrite.sh` and `rewrite_stream.py` in `freally-private-docs\Freally Wavelyne\night-2026-12-05\`: a backup bundle, a mirror clone, `git fast-export` → the filter → `git fast-import`, then checks; nothing pushed): every author/committer email (1,644 commits at his Gmail address, 514 at his AOL address) → `MikesRuthless12@users.noreply.github.com`, names and dates kept; **dropped from every commit:** `private/`, `data/clean-room-denylist.json`, and ⚠ **`data/artists/` (1,416 files) and `data/producers/` (735 files)**, whose file names are real artists' and producers' names (gone from the tree, still in old commits).
- **Names left in other old blobs:** ⚠ not known yet. The history scan (every blob against 7,615 names, `history_names.py`) was also stopped by the memory guard after 1.5 hours; it needs a quiet machine (it is single-threaded but long). Tonight's tree is clean; the old `data/artists/` and `data/producers/` folders are dropped whole.
- **Pack names:** ✅ the guard that spelled a scrubbed pack name as a character class left `.gitignore` (`b66f4df6`) for this clone's `.git/info/exclude`; the rewrite must also take that line out of the old `.gitignore` copies (its replacement list built from the exclude file, so the name is written nowhere new).
- **Audio:** no pack-derived audio in the history by file type; the intro's beat was synthesized in code; the kits are synthesized (CC0).
- **Secrets:** to run on the rewritten copy before the push.
- **Order on his yes:** bundle backup → rewrite a copy → verify (tests on the copy) → force-push → visibility public → push without `[skip ci]` → hosted Linux + macOS to green, reported gate by gate.

## ▶▶▶▶ (WORKED the night of 2026-12-04/05, see the section above; its items 5–7 carried there) NEXT SESSION, FIRST — 2026-12-05 (written 2026-12-04, night, before the owner's Claude Code update): MIDI Master is in; work the night queue below, in order, without waiting for him

**The owner's decisions tonight** (his words are in the roadmap's *THE OWNER'S DIRECTION OF 2026-12-04* and TASK-1340–1344; the Havoc Software session relayed some, and he confirmed them here):
- **Freally MIDI Master and Freally Takelight are Wavelyne's stock plugins, inside Wavelyne only** (no separate apps, not installed for other DAWs). **MIDI Master is built natively** in Wavelyne's workspace, the same UI. **Takelight is retired** (GitHub repo archived, private), remade from his own raw vocals and stems (TASK-723B); only its tuner is ported, as a `wavelyne-dsp` device. **Flipcopy is archived**; Unloop's arranger goes into MIDI Master. The bundle pipeline retires as a whole once the native MIDI Master works (its file list to him first).
- **Going public needs, in order:** every legal flag closed → the history rewritten keeping the dates (a backup bundle first; the denylist, the old-names branch `phase-8/generators-and-explorer` and his private commit emails out) → `private/` moved to `freally-private-docs` → the shared crates' own public repo (`freally-shared`) for the apps outside Wavelyne → the audit summary shown to him → public, AGPL-3.0-only.
- **Answered for the night:** download VCSL (~4 GB, CC0) and **only the parts of E-GMD** the measurements need (CC BY 4.0, read selectively from `storage.googleapis.com/magentadata/datasets/e-gmd/v1.0.0/e-gmd-v1.0.0.zip`) into `C:\Users\miken\Freally-References\`, never a repo; the **drum machine measured on E-GMD's electronic kits** (Freesound needs an account); **start the genre fold tonight**, he reviews it before anything goes public; a live patent found → **replace with an expired or unpatented technique and record it**.
- **His standing rule, restated:** every vocal chain, preset, model or reference for Wavelyne and all of Freally comes from his own recordings (raw vocals, vocal stems), never a bought CD (memory `own-vocals-own-material`; roadmap TASK-723B).

**The owner's answers at 23:20, before leaving the night session unattended** (asked first, his word for the whole night):
- **Retired files:** the tracked files the queue's own tasks retire (the old intro's leftovers, the Skip setting's code, AAC's decoder) are removed by a commit without asking again, each named in its commit and the morning report. Nothing untracked, nothing outside this repo, nothing else.
- **The genre fold** goes into Wavelyne's private repo once folded and name-scanned clean, its tests un-ignored; the style-data flag stays open until his review.
- **Patents** in his Chrome (left open, Claude in Chrome connected), a tab of the session's own; the web fetcher if the extension stops answering.
- **Accessibility's palettes, high-contrast theme and text scale** are cut into `Freally Bugs/ui-kit` tonight, sealed, synced into Wavelyne, Freally Bugs pushed; the other apps sync in their own sessions.
- **One batched release build and CDP check** near the night's end (scratch profile, nothing installed or posted).
- **Later, before midnight:** *"if you do the morning fold just as we already discussed then you can go ahead and do it … i trust your instincts!"*; asked how far that goes, he chose **"Fold signed off, public waits"**: the genre fold's style-data flag closes on the session's own review (his review waived). Everything for the public switch is **prepared** tonight (backup bundle, the rewritten history on a copy, `private/` moved to `freally-private-docs`, the audit summary written), and in the morning **the switch, the force-push and the hosted runs need only his one yes**.
- ⛔ **After Wavelyne goes public** (his words, the same night: *"ensure that you go green on a local ci and a full push to github as well after everything goes public for "Wavelyne" because i need to ensure that it has a fully green macOS and Linux run on "real" machines with Githubs ci runners"*): `ci:local` green, then a full push without `[skip ci]`, and the hosted **Linux and macOS** runs taken to green on GitHub's runners, each reported gate by gate.
- ⛔ **No names in anything public** (his words: *"just ensure no legal names exist or band names exist anywhere in any of my repo including all research or anything that will ever go public"*; memory `no-names-in-public`). His choices: the licence notices keep their copyright holders (the licences require it); **scientists and authors cited as sources become descriptions** (no person's name); **his own name stays** everywhere (author and quotes). Every artist, band, producer and identifying song or album goes from the tree, the research and the history that goes public; names live only in `freally-private-docs`. A full name scan is part of the public preparation.
- **He will delete the MIDI Master, Takelight, Flipcopy and Unloop repositories himself, eventually.** Before he does, everything Wavelyne needs from them must be inside Wavelyne or `freally-private-docs`, and the shared crates the apps outside Wavelyne pin (`shared-v35`, from MIDI Master's repository) need their own home (`freally-shared`) or those apps break. The session lists, per repository, what still depends on it.
- **Deleted on his word:** `.claude/src/bindings/`, the worktree `site-free-forever` and its branch `site/free-forever` (merged, local only), `target/bake-starts`, the old scratchpad's `wt-target`.

**Done tonight, all pushed** (`merge/m12-eq-dynamics` = `integrate/m12-14`):
- `495d05b0` **MIDI Master's eight crates in `crates/midi-master/`** (a name-cleaned snapshot of `shared-v35`, path dependencies, no git source, ci:linux and release:linux mount nothing, licences regenerated). ⚠ **Its style dataset and the 42 tests that read it are held out until the genre fold** (`freally-private-docs/Freally Wavelyne/midi-master-import/`: the cleaned tests, the scripts, how to remake the stripped data); 21 unit tests are `#[ignore]`d with that reason.
- `c8ea1ca0` **Settings ▸ Speed gone** (TASK-1344). `55f9252d` **the plain-text name in the title bar**, the 3D wordmark deleted on his yes (TASK-1341). `5f36d0b9` `wordmarkTurn.ts` gone. `8389c014` the updater asks this repo's own releases (404 until public).
- The icon check run (cleared; FRAMEFORGE's F is a lookalike, a different drawing; the name *Freally*: only a bakery's dead 2017 filing, the UK's live *Freely* is the nearest). The register: 5 flags open (patents; the tuning constants; MIDI Master's style data; AAC; `.oscillaterack`). Wavelyne's `target/` pruned on his word (121.5 GB), so the next build is cold.

**The night queue, in this order** (all may run without him):
1. **Re-measure MIDI Master's tuning constants and take AAC out** (two register flags): synth's piano, drum machine and modal; `freally-library`'s generator and audition; `freally-extract`'s drums, against VCSL and E-GMD (the drum machine on its electronic kits). Only numbers and credits are committed; bring MIDI Master's `scripts/reference-audio.test.mjs` (no reference recording in any repo). AAC: drop `"aac"` from symphonia in `crates/midi-master/extract/Cargo.toml`, keep `isomp4` and `alac`, regenerate the notices, a test that no AAC decoder exists. ⚠ `the_factory_sounds_the_same.rs` will move with new constants: expected; re-record it and say so in the commit.
2. **The scanner intro** (TASK-1342; kit `6633d710cb96`, Freally Bugs): `node "Freally Bugs/intro-kit/sync-kit.mjs" "<this repo>"`; 2 sweeps × 2 s + `LEAVE_MS` 420, **first run only, never again**; **Settings ▸ Skip the splash screen removed** (control, stored choice read past, strings in 18 languages). `check-intro-kit` is red until synced.
3. **The genre fold** (his three steps; roadmap 1340.4 B): artist styles into named genre styles with no names anywhere (the ~70 named modes renamed by sound and era), techniques and genre facts kept, note-level material replaced by MIDI Master's own generations, the sources listed (domains only). Then the dataset and its tests come into `crates/midi-master/`, the `#[ignore]`s come off, and the register's style-data flag can close after his review.
4. **Accessibility, the parts needing no kit** (TASK-1343): every control named, changes announced, keyboard-only, canvas values as text, no colour-only meaning, a visible cue for every sound.
5. **MIDI Master's panel** (its React UI into `src/midi-master/`, its webview-bridge calls as Tauri commands) and **the drag both ways** (TASK-1340.10).
6. **Takelight's tuner** as a `wavelyne-dsp` device; **`.wavelynerack`**; **the patent searches** (Chrome; replace and record).
7. **Wavelyne's page** carrying MIDI Master's, Takelight's, Handscore's, Unloop's and Flipcopy's content, with `harvest.py --with` for their fixes (read for names); tell the Havoc Software session when it is ready (its publish waits on it).

**For the owner (waiting on him):** the genre fold's review; the bundle pipeline's file list (when the native MIDI Master works); the public switch's audit summary; his own recording session for TASK-723B.

---

## ▶▶▶ NEXT SESSION, FIRST — 2026-12-05 (written 2026-12-04, late): the lines are one; read the last full run, then the flags and the deferred findings

**What the evening of 2026-12-04 did** (all pushed; `merge/m12-eq-dynamics` and `integrate/m12-14` are the same commit, `docs/bug-fixes.md` 117 fixes):
- **The two lines merged** (`bdc61892` recovered/integrate-m12-14, `79ee68fd` integrate/m12-14). Roadmap, handoff and docs: this line's (a superset); the site's catalogues a union, 79 stale keys re-keyed before `site:build`.
- **The site corrected and published** by the Havoc session at the owner's word: *nothing generative, no model but its own* (`119fae4e`), *free, forever* (`4fb0d936`), the connections listed as they are; all 18 languages. The register's *docs site* row: changed.
- **The intro holds the old intro's length** (the kit's `HOLD_MS.wavelyne`, `b96cc9df`); the cursor and intro kits re-synced; the artist named beside `SPLASH_MS` gone.
- **What the merge and the 2026-11-26 recovery left broken, repaired** (each its own commit, cause and fix in it): rustfmt and Prettier after the rename (`81f00da9`, `0d2fea54`, `39a45823`); ESLint linting `.claude/worktrees` out of heap (`c99fab40`); two Tauri tests missing `freally_window_picture` (`3b71903f`); the docs-site test pinned to "free today" (`a0e9a30a`); TASK-679O's stylesheet half rebuilt from its tests (`1bb4cfd6`); **ci:local's side lane rebuilt** from its tests and `launchAsync` (`a004498a`: 25 checkers beside the main lane); clock-pinned gates no longer wait for leftovers (`e98c9a31`); two heavy render tests' own time limits (`d9fe2072`); npm `cross-spawn`/`ws` (`d9734f2e`); **every shared crate at `shared-v35`** (`8a053612` to v34, then `69bd67ac` to v35: v34's MIDI Master plugin still names `shared-v33`, so a dragged song's parts fell to their signature sounds; v35's names itself) and the lesson starts re-baked there (`--check` reproducible); **the stutter library written whole by its generator** (`854b683e`; the recovered copy was damaged throughout) and the two tag words it uses put back (`5b0b635b`); the Retro test's name slice (`95d9c580`).
- **Gemini's findings, all 32 judged** (`freally-private-docs` › `verdicts.json`): fixed B-5, B-6 (in part), B-8, B-9, B-11 to B-27, O-5, O-10 (in part), each test-first; B-7 not reproduced (pinned by a test, `82f48225`); O-1 to O-3 already fixed by the merge (TASK-679D/679O); O-6 low (one caller, once per EQ match).
- **ci:local:** the first full run on the merged line was 28 of 41 green (47.2 min, against 92.1 the last full run); the red-gates re-run 6 of 9 (49.4 min); everything they found is fixed above. The last full run (18:08) was 31 of 41 green in 45.8 min; its four reds were fixed (`4218e9ed` a doc comment on a macro, `69bd67ac` v35 and the credits, `3891d6d9` five heavy checks' own time limits) and re-run by themselves at the end: **every gate green** (licences, vitest and cargo test in the 18:47 re-run, 5 of 6 in 36.7 min; clippy alone at 19:24 after `expect()` in two new source tests). All 35 gates that run are green; 6 skip by design (Playwright off, `--slow`).
- **Later the same night, at the owner's word:**
  - **The wordmark's turn gone for good** (`5f36d0b9`): `wordmarkTurn.ts`, its test, and the `data-frames` attribute only it read. Settings ▸ Speed's hint no longer says "how fast the title turns": it names what Quick speeds now (the stage's camera, a score's page turns), in all 18 languages.
  - **The updater asks this repository's own releases**, `MikesRuthless12/freally-wavelyne` (tauri.conf.json, `update.rs`, `build-updater-manifest.mjs`, `verify-downloads.yml`; a new test holds the manifest's repository to the app's endpoint). ⚠ **The repository is private, so the URL answers 404 until it goes public**: *Check for updates* finds nothing until then, and going public turns it on with no change. freallyproducts.com's Wavelyne links move to GitHub Releases in the Havoc session's next republish, once there are installers there (it asked to be told).
  - **The icon check, run in his Chrome:** TinEye 0 matches; Google Lens no exact match; WIPO's logo search nothing like it. The Freally "F" alone has one lookalike (FRAMEFORGE Gaming Optimizer, Microsoft Store), a different drawing (no notch, flat teal) and newer than his F (MIDI Master's first icon, 2026-07-30). The name: *FREALLY* only as a bakery's dead 2017 filing; the UK's live *Freely* (TV streaming, class 9) is the nearest in sound. The register's new section *The icon, the Freally "F" and the name Freally*; the icon row **cleared**, the updater row **changed**: three flags left.

**Do, in this order:**
1. **Nothing is red.** ⚠ `wavelyne-audio`'s `two_threads_publishing_at_once_hand_the_first_plan_on` failed once under load and passed 5 of 5 alone: flaky, look at its timing. ⚠ **The ten budget tests** (they passed in the 18:08 run) (`wavelyne-dsp`'s `the_m12_devices_within_their_budgets` and its siblings) failed in the evening on one block over its period while three other sessions shared the machine; their means are 8–24 % of a block. Re-run them alone on a quiet machine first; if Wavelyne EQ's linear-phase spectral path is still over (100.1 % at normal priority), that block is the place to look.
2. **The three open legal flags** (`node scripts/check-legal-flags.mjs`): patents; MIDI Master's tuning constants (now linked at `shared-v35`); `.oscillaterack`. (The icon and the updater were settled on 2026-12-04, late.)
3. **The deferred speed findings:** O-4 (MixSir copies each stem per request: `serve_one`'s answer must carry shared buffers), O-7 (save's `serde_json::Value` round trip: measure a big project first), O-8 (double decode in `specgate`, may need `freally_extract`), O-9 (per-tick note collection under the session lock), O-10's warp half; O-2 and O-3's small leftovers (the plugin-rate and faces wakers, Retro's poll in a hidden window).
4. **B-2's other half** (a modal loop in a plugin window still stalls audio) and **B-17's better half** (a detached window's pill opening the main window's Retro panel, through Rust).
5. ⛔ **macOS:** S-9 and B-10 wait for the account going public (the owner, 2026-12-04: no macOS runs until then).
6. **TASK-1340** (the roadmap's *THE OWNER'S DIRECTION OF 2026-12-04*): **Freally MIDI Master and Freally Takelight are Wavelyne's stock plugins, inside Wavelyne only** (his answer: no longer installed for other DAWs; uninstalling Wavelyne removes them); Flipcopy and Unloop retire after a feature check he approves; Wavelyne's register carries MIDI Master's sources; Handscore's and Takelight's turning top bars never come across.

**For the owner (each waits for his word):**
- **To delete, if he says so** (nothing is deleted without his word; `wordmarkTurn.ts` went at his word on 2026-12-04): `.claude/src/bindings/` (ts-rs output a 2026-12-01 build in the integration worktree wrote there); this session's worktree `.claude/worktrees/site-free-forever` and its branch `site/free-forever` (merged); `target/bake-starts` (the baker's build); the scratchpad's `wt-target`.

---

## ▶▶▶ (DONE 2026-12-04 evening, kept for the record) NEXT SESSION, FIRST — 2026-12-05: merge the two lines, then the open flags and findings

**What 2026-12-04's Wavelyne session did** (all pushed on `merge/m12-eq-dynamics`, `2d4053a6..8b18af1a`, 22 commits; every fix test-first, `docs/bug-fixes.md` now 67 fixes):
- **The denylist is private** (`72463bb0`): in `freally-private-docs\Freally Wavelyne\` (`650a1f2`), read at check time (`scripts/lib/private-docs.mjs`; `FREALLY_PRIVATE_DOCS` or the folder beside the checkout); SKIPPED where absent; `clean-room` left the hosted run. ⏳ Still in the history.
- **The red checks:** `updater_signature` (the rename had rewritten the signed payload's text; a fresh fixture key held only in memory, `9fdd4df2`); the docs-site check (79 re-keys, 4 changelog blocks, a partial ignored, `cc92e622`); the unsafe registry (a nested worktree, `fe9fd121`); `tsc` (the three 11-26 stale files set aside as `*.recovered-stale-2026-11-26` and the committed ones restored, the owner's yes); the product-names gate (`7d98857c`); the notices (`08a9e016`).
- **Gemini's security findings, all but S-9:** S-8 (`7a69f0fa`, the export folder only from the system picker), S-11 (`4ee07953`), S-13 (`4b7a2a96`, `SetDllDirectoryW("")`; ⚠ not yet run against real plugins), S-16 (`6432c991`), S-17 (`cfc63183`), S-22 (`1a558bc5`). Verdicts in `freally-private-docs\…\verdicts.json`.
- **Gemini's bugs:** B-1 (`aff500c0`, a negotiated data channel: real joins waited for ever), B-2 in part (`a1ddbd46`, the window pumped while idle; held: a modal loop still stalls audio), B-3 (`a249f251`, a sequence lock), B-4 (`8807c8f0`).
- **TASK-LEGAL1, the legal register** (`6de3f40b`, the owner's word through the Havoc session): `docs/legal-review.md` complete, the history audit over all 40 pushed refs, and **the release gate** (`scripts/check-legal-flags.mjs` in `release:local`, `release-linux.mjs`, `release:upload` and `release.yml`). Credits added: Groove MIDI, E-GMD, WaivOps, PDMX (`08a9e016`, `d37c54e9`).
- **AGPL-3.0-only, dual-licensed** (`4f533927`, the owner's decision of 2026-12-04): LICENSE is gnu.org's text, the installers show an unwrapped copy (`beforeBundleCommand`); manifests, EULA (shown again), README, CONTRIBUTING, TRADEMARKS, About and footer in 18 languages, changelog. Tag `explorer-v2` pushed for Flipcopy.
- **Free forever on this branch's site** and the docs-site gate's rule 8 changed to it (`00207e7e`); site kit `26c6a5b444bc`.

**Do, in this order:**
1. ⛔⛔ **Merge the two lines.** `merge/m12-eq-dynamics` (this checkout: today's security, legal and licence work, 94 commits the other lacks) and `integrate/m12-14` (M12–M14's code: the Wavetable, the icon-alone intro, TASK-679O *nothing moves while idle*; 525 commits this one lacks) have diverged; `recovered/integrate-m12-14` is 13 past `integrate/m12-14`. Nothing of today's reaches the product until they are one. Expect conflicts in `docs/i18n/*` (hashed keys: re-key before `site:build`, memory `site-build-prunes-stale-keys`), `coverage.json` (take the union by id), `CHANGELOG.md`, `Cargo.lock`. Run the gates after. ⚠ `check-app-coverage` is red here (16 roadmap features whose entries live only on the integration line); the merge clears it.
2. **The six open legal flags** (`node scripts/check-legal-flags.mjs` names them; nothing is released while one is open):
   - **patents:** a free Google Patents search per post-2005 technique (pYIN, PolyBLEP, AAC-LC decoding, landmark fingerprinting, each flagship device's own);
   - **MIDI Master's tuning constants:** moving the pins to the shared tag with its re-measured constants (its session tells us which);
   - **`.oscillaterack`:** save as `.wavelynerack`, still open the old;
   - **the icon:** the owner's reverse-image and trademark check;
   - **the updater's account:** `FreallyProducts` (an organisation from 2026-09-02, not shown as his); point it at `MikesRuthless12/freally-wavelyne`'s releases, or he confirms it;
   - **the site's two "No model" sentences** (version 1.0 carries its own stem model), republished on his yes.
3. **Gemini's remaining findings:** 22 bugs (B-5–B-27 less B-10) and 10 speed findings (O-1–O-10) are *not yet judged* in `verdicts.json`. Read each against the code, critical and high first; fix the agreed ones. ⚠ O-1 (idle redraw loops) is TASK-679O's ground and may be fixed on the integration line already.
4. **macOS:** S-9 and B-10 need a hosted macOS run; none has run since 2026-10-01 (every commit carries `[skip ci]`). Dispatching one spends the account's macOS minutes: the owner's call.
5. **B-2's other half:** processing on a thread of its own, so a modal loop in a plugin's window cannot stall audio.
6. Then the integration line's own open items: the intro's hold (8,409 ms, in the intro-kit); the artist named in a comment by `SPLASH_MS` (`main.rs:9621` there); the 11-23 Wavetable test ids, probe inventory skip and clip-cell race; TASK-723A, TASK-1201, TASK-1212, #52.

**For the owner:** the six flags above that are his (the icon check, the updater's account, the macOS run, publishing the site); the record-label suggestion list (nominative, kept; dropping it is his choice); the history audit's 1.77 GB of blob copies in this session's scratchpad (`C:\Users\miken\AppData\Local\Temp\claude\s\293804116876\scratchpad\audit-work`), his to delete.

---

## ▶▶▶ (DONE 2026-12-04, kept for the record) NEXT SESSION, FIRST — 2026-12-04 (from the Havoc Software session): the denylist private, the red checks, the open security findings

The owner, 2026-12-04: *"as for MIDI Master, and the Wavelyne tasks, put those in their handoffs to do first"*; he opens this app's own terminal for them. The global rules' history audit and *NOTHING MOVES WHILE IDLE* still come first where they are not done. The fleet's part is in `Havoc Software\HANDOFF.md` › *HANDOFF 2026-12-04*.

**What the Havoc Software session did here on 2026-12-03** (all pushed on `merge/m12-eq-dynamics`):
- `eb3a3694`, **the Report dialog:** *Open a GitHub issue* (the public `freally-bugs`) and *Write it in Gmail* beside *Email it*, one subject (`[Freally Wavelyne] …`) for all three. A picture of the app's own window goes on the clipboard for the two web ones (`report_picture` in `main.rs`, `freally-window-picture` from MIDI Master's `shared-v34`, the one git source `deny.toml` admits). Every test crate has `use freally_window_picture as _;` because `unused_crate_dependencies` is denied.
- `c4be7e8f`: **the old name's bent forms** (German "Oscillates", Polish "Oscillatea"/"Oscillateowi", "Two Oscillates") were still in 79 places of the app's and the docs site's words. Fixed, with the guard test `src/i18n/oldName.test.ts`; `CHANGELOG.md` re-keyed (`c56e06065b74` → `d505264ee794`).
- `141f8881`: **Cloudflare's STUN server out** (`stun2.l.google.com` instead), `src/lib/room/stun.test.ts`.
- `260ffe05` + `b6d1cc3f`: **S-9**, the macOS splash's double release, fixed (`setReleasedWhenClosed(false)`). ⚠ Not compiled for macOS on this PC: the hosted macOS run is its proof.
- `1c93fb1a`: **S-11 in part**: the VST3 `ComponentHandler` is `Sync` (edits in a `Mutex` the render path only `try_lock`s, restart flags an `AtomicI32`).
- `docs/bug-fixes.md` written from the history (`635b78d2`, refreshed `2cf5411a`).

**Do, in this order** (every fix test-first, its commit telling what broke, why and how; then `fixes/harvest.py` and commit `docs/bug-fixes.md`):
1. ⛔ **The clean-room denylist goes private, for good** (the owner, 2026-12-04: *"Keep that document in freally-private-docs and ensure that it never goes public, never ever"*). `data/clean-room-denylist.json` holds 631 other companies' product and brand names the gate refuses in the UI, a few of them a person's name used as a brand.
   - Its home becomes `freally-private-docs\Freally Wavelyne\clean-room-denylist.json`, committed and pushed there.
   - The gate reads it from there at check time (an environment variable or the sibling folder `..\freally-private-docs`). Where it is absent, as on a hosted run of a public repository, the gate says SKIPPED with why and never passes silently. It stays a local gate, run on the owner's PC.
   - It leaves this repository's tree, taken out with a commit (a move, not a deletion: the private copy is made first). Before Wavelyne goes public it must be gone from the **history** too: the fresh public history, or a rewrite with a backup bundle first. The owner's permission for that rewrite is the open-source rule's.
   - A test pins it: no tracked file in this repository holds the list.
2. **The red checks found on 2026-12-03, there before that day's work:**
   - `updater_signature`'s two tests (a fixture key, lost in November?);
   - the docs-site check: 81 problems that stop `site:build` (79 English sentences re-worded by the rename without re-keying, zh-CN gaps, a `.recovered-partial`);
   - `tsc` in `TrackHeader.tsx` (another session's unsaved edit then; see whose it is before touching it);
   - `the_unsafe_registry_is_complete` (an untracked worktree's file).
3. **The open security findings** (Gemini's review of 2026-12-01; the verdicts are in `freally-private-docs\Havoc Software\reviews\gemini-2026-12-01\verdicts.json`, the findings in `review-wavelyne.md` there):
   - **S-8's rest:** `export.folder` settable only through the picker (Rust-owned): a change to the Settings page's flow.
   - **S-11's rest:** `MemoryStream`, `ParameterQueue`/`ParameterChanges` and `EventList` inside one process call. A lock there is an audio-thread question.
   - **S-13:** take the current directory out of the DLL search in the host process (`SetDefaultDllDirectories`). Test it with real plugins, since a plugin may lean on the old search.
   - **S-16's rest:** `Roster` not relayable, an addressed `Hello`'s sender, no hand-back to `via`, and `relay.ts`'s mirror.
   - **S-17's rest:** the slow read of long replies (a least-throughput rule).
   - **S-22:** caps on tracks, clips, markers, sources and a manifest's size before parsing. The limits are this session's product choice.
   - **S-9:** read the hosted macOS run.
4. **Gemini's bug and speed findings:** 27 bugs (3 critical) and 10 speed findings rated critical or high have **no verdict recorded** in `verdicts.json`. Check `git log` first (some may be fixed already: B-4 STUN, B-10 the macOS splash), then give each a verdict and fix the agreed ones: critical first (B-1 `answerFor()` waiting for the data channel; B-2 blocking `stdin` reads starving the editor's message pump; B-3 `PlayRing::pop`'s ordering).

Then the work already below (the intro's hold, TASK-723A, TASK-1201, TASK-1212, #52, and the roadmap).

---

## ▶▶▶ NEXT SESSION, FIRST — 2026-12-01 (from the Havoc Software session)

Read **`Havoc Software\HANDOFF.md` › *HANDOFF 2026-12-01*** first: the fleet-wide part (the intros, free forever, what was published and pushed). This app's part:

- **The intro:** the icon alone, silent, at the size the scene drew it. It holds for 0.9 s today; make it hold for **the old intro's length (8,409 ms)**, then fade, then open the app (the owner: *"stay there … as long as the intro was before … and then go to the app"*). The hold is a per-app value in Freally Bugs' intro-kit, never edited here.
  - The music and the Blender re-render come later, with him: from this project's own sounds only.
  - The old design is in git history (the fleet handoff, § 1).
- **TASK-723A:** the own stem separator, start to finish, before `v1.0.0`. The owner's checklist is `docs/stem-separator-training-checklist.md`; his own material only.
- **TASK-1201:** ASIO by `v1.0.0` under GPLv3 only: nothing signed, nothing of Steinberg's uploaded, the name without a logo. TASK-547A holds the tag for both.
- **TASK-1212:** the fixes of Logic 10–13, Pro Tools 12.5–2026.11 (its Avid PDF needs his OK), Studio One and Cubase ≤ 10 are still to read into the known-bugs register.
- **#52, the bundled plugins:** `bundled-plugins.lock` pins MIDI Master `v1.0.0RC` (pack material and real names), and Flipcopy's and Takelight's builds, all lost on 2026-11-26.
  - MIDI Master's cleared build is `3fc3d07e` (`_release-builds\2026-12-01\…descriptive style names…`). It needs a tag and its provenance, built from the tag as the lock's rules say.
  - Takelight's real-names question comes first, and Flipcopy's notices.
  - Until then the installer ships without them.
- **Small:** a comment in `src-tauri/src/main.rs` (by `SPLASH_MS`) names an artist ("…-type beat"); reword it.
- **Done today:**
  - the history rewrite force-pushed (no "Oscillate" in any commit);
  - the site published from `recovered/integrate-m12-14` (the stem-separation row in the comparison, free forever);
  - TASK-723A and TASK-547A written.

---

# ⛔⛔⛔ 2026-11-30 — NEXT SESSION: THE LEGAL REVIEW FIRST; WAVELYNE GOES PUBLIC (GPL-3.0) ONLY IF NOTHING IS LEFT FLAGGED; then M14.7 goes on

**His words (2026-11-30, late, during the changelog study):** *"i am using nothing that is not 100% free to use and my app will be fully open-sourced, and i don't care if i even need to change the license right now"*; *"i can even go public as soon as overnight tonight"*; *"ensure that you put it in the handoff just for Wavelyne that as soon as i start the next session i can do just that, make it fully-public/update just that part of my "freallyproducts.com" site/docs site/Wavelyne's page as well"*. Later he wants every app the same (GPL-3.0, open source), once he has a job. *"i still want to ensure that my version will always be free"*; *"i don't have to EVER take down or not keep any of my code available"*.

⛔ **Public only when nothing is left that needs a lawyer** (the owner, later the same night: *"i don't even want it on my GitHub if i cannot fully be sure without checking with lawyers unless the lawyer is literally always (and i know this will never be true) be free"*; *"i will let you know if i never will be able to afford it"*):
- **The repository stays private** until TASK-1320 has cleared every feature. It stays on GitHub as his private backup, as every doc does (the global rule): what waits is only the switch to public.
- **A flag only a lawyer can settle** keeps it private until it is settled, or until he decides otherwise.
- **He will say** if a lawyer is never going to be possible.
- **Free help comes first:** non-profit legal help for free-software developers, law-school clinics.

**What to tell him first (checked 2026-11-30):**
- GPL-3.0 lets anyone copy, change and sell Wavelyne. No open-source licence can forbid ads or selling: a clause that did would make the licence non-free.
- Every fork must stay GPL-3.0 with its source public.
- His copyright stays his.
- He never has to take anything down, and his own version stays free for good.
- **A trademark policy** on *Freally* and *Wavelyne* (a `TRADEMARKS.md`, free to write; registration later, which costs money) is what stops an ad-funded fork from using his names and logos.

**The steps, in order. ⛔ Each outward-facing one waits for his yes at the time.** A public repository cannot be made private again in any way that matters: forks and caches keep it.
0. ⛔ **The history audit, before everything else** (the global rule *Always legal, always disclosed, always free*, owner 2026-11-30): TASK-1320's history audit over Wavelyne's whole history, written into `docs/legal-review.md` and told to him in plain words, including what MIDI Master (bundled) brings. Only then the steps below.
1. **Ask him to confirm,** naming what becomes public: the whole history, every branch, `private/`, `HANDOFF.md`, the roadmap, the GTM and business docs. Freally OS's way: its docs are public with it.
2. **The pre-public audit, every finding fixed before step 5.** It includes the roadmap's **TASK-1320, THE LEGAL REVIEW** (the owner, late the same night: *"i want to be 100% sure that i am not doing anything illegal"*): every feature cleared, changed or flagged for a lawyer, and nothing flagged made public until cleared. ⛔ **No installer, `.exe` or download is posted anywhere while anything in it is flagged.** A feature that can't be cleared is left out of the build (the owner, the same night).
   - **Secrets:** the whole history scanned (gitleaks or trufflehog over every commit), and keys, `.pfx` files and tokens found. Releases' signing keys live outside the repository; confirm none were ever committed.
   - **The scrubbed pack names** (the global rule): none in any file or commit message (they were scrubbed; prove it with `git log -p` and `git grep` over all refs).
   - **Raw samples** never tracked (only the mixed `intro.wav`). Third-party audio's redistribution confirmed for what is tracked.
   - **Personal data:** his private email, phone, address, account ids. Owner-facing notes that should not be public: ask him file by file for `private/` and the business docs.
   - **Licences of everything bundled:**
     - `cargo deny` and the credits gate (`credits.generated.json`) show every dependency GPL-3.0-compatible (MIT, Apache-2.0, BSD, ISC, Zlib and MPL-2.0 are; proprietary and unknown are not);
     - fonts, icons and the factory content have redistributable licences;
     - the VST3 SDK is MIT, CLAP is MIT, ARA is Apache-2.0; ASIO is not in the tree yet.
3. **The licence switch, one commit:**
   - `LICENSE` → the GPL-3.0 text (ask: *GPL-3.0-only* or *-or-later*);
   - every `Cargo.toml` and `package.json` `license` field;
   - the About box and credits;
   - `EULA.md` becomes the GPL notice and the warranty disclaimer, since a GPL program can't carry extra restrictions (the fleet's EULA form keeps its look and shows this text);
   - charter rule 4: GPL dependencies now allowed;
   - the roadmap's header and *⛔⛔⛔ THE OWNER'S DIRECTION*;
   - `CONTRIBUTING.md`, and a `SECURITY.md` with a contact address he chooses (not his private one).
4. **`TRADEMARKS.md`:** the names and logos are his; forks keep the code and choose their own names; no use of them on anything that carries ads.
5. **Public, only if step 2 left no open flag** (else the repository stays private and this step waits): `gh repo edit MikesRuthless12/freally-wavelyne --visibility public --accept-visibility-change-consequences`, run only on his yes at the time (the global rule *visibility never changes* is lifted for Wavelyne by his word, and for Wavelyne alone). Then update memory's `github-account` (Wavelyne joins `freally-os` as public).
5a. ⛔ **The local CI stays exactly as it is** (owner, 2026-11-30: *"even if i do make anything public … that i keep my local ci runner (code) in case github's public free available way … ever goes down"*; the global rule in `~/.claude/CLAUDE.md`). `ci:local`, `ci:linux`, the app leg and their scripts are kept whole. A hosted run (GitHub Actions is free for public repositories) may be added **beside** them, never in their place, and every hosted gate also runs locally. ⚠ He owns no Mac. A hosted macOS runner is the only real macOS build, an extra; locally, the WebKit leg in Docker stands in. Never claim macOS passed unless a run on macOS happened.
6. **The site:** freallyproducts.com's Wavelyne page and Wavelyne's docs site say *free, open source, GPL-3.0* with the repository's link, as Freally OS's page does. It goes through Freally Bugs' `publish.py` and the site kit. The docs sites still carry no planning doc (the fleet rule; `publish.py`'s `private()` filter).
7. **Then M14.7 goes on** where it stopped: memory's `free-forever-open-source` and `known-bugs-under-features` say where.
   - Done since: DP (`8df5b026`), Live 8–9 (`5a218547`).
   - Still open, in order:
     - REAPER v6 → v0, in slices (TASK-1209);
     - FL Studio's own `WhatsNew.htm` in the installed FL Studio 2026, which may reach before FL 20;
     - Pro Tools 12.0 (its PDF needs his OK to download);
     - M14.5's fixes (TASK-1212);
     - Cubase 10 and older.
   - Each study each adds its fixes to the known-bugs register and re-runs `render_known_bugs.py`.

---

# ⛔⛔⛔ 2026-11-23 — 676: EVERY GATE GREEN, THE RELEASE CHECK DONE; WAITING FOR THE OWNER (install, tag) — read the ⛔ WHERE 676 STANDS line below first, then ⛔ OPEN NOTES AND THE FIXES STILL TO MAKE under it

(2026-11-22's start: two tasks ahead of 676's rebuild, TASK-679O and TASK-679P — both done.)

**TASK-679O, NOTHING MOVES WHILE IDLE** (the fleet's rule of 2026-11-22: the wordmark stands still, the status logo is a still, no frame loop while nothing changes) and **TASK-679P, THE INTRO TAKES NO MOUSE** (the owner, 2026-11-22: the cursor is never the ring during the intro, and every click goes through it to the other apps; a fleet rule, MIDI Master's TASK-264 the same). Both on `integrate/m12-14`, before the release rebuild below, so one build carries them. Their state is in the live roadmap (this checkout's `docs/product-roadmap.md`).

**Progress (2026-11-22, session 1754864c):**
- ✅ **TASK-679P done and proven** on the release app (`e749fe61`; `scripts/idle-probe.mjs` `81aaebb6`, 3 of 3 PASS at 11:40, the screen's picture shows the intro drawn). Ticked in the roadmap.
- ✅ **TASK-679O done and proven** (`8a6fc174`, `b8d7ae03`; the exe of 12:00, idle probe 6 of 6). Ticked.
- The release check on the 12:00 exe (`closeout/probe_triage.md` › 2026-11-22): Stutter clean; Delay and Saturator each left the matrix's LFO 2–4 and Follower 2 unopened — a PROBE fault (the app checked right directly), fixed in `4aee9bdf`; then ✅ **Delay 28/28, Saturator 27/27** (each alone, `--max-old-space-size=8192`).
- **The owner's intro note (2026-11-22):** the thumbs played in front of the keys and the black rail dipped with a key → fixed in Freally Bugs' intro-kit (`3930d85`, local, NOT pushed; sealed `1bb19723d18c`) and synced (`522da9de`): the hands rise onto the keys while they play, a key's dip stops at the keys' front edge. Pictures: `Desktop\Freally Wavelyne - look samples\intro-thumbs-*`. ⏳ The owner watches it on the release app.
- **ci:local full run (18:54–20:26): 36 of 41 green, 2 red, 3 skipped, 92.1 min** (cold target after the 11-19 clean, plus a 10-minute hang). Red: `cargo test` (one flaky test: a 400 ms stand-in deadline under load → 2 s, `0cba6697`) and `cargo deny advisories` (RUSTSEC-2026-0592 → `url` 2.5.9, `7e72f6a3`; ✅ re-run green alone). ⏳ `--only=cargo-test` re-run from 20:29 (launcher `closeout/cilocal-only.cmd "<log>" "<ids>"`, node directly: npm's shim splits `a,b`).
- **CI optimized, the owner's word (2026-11-22, "to the fullest without sharding"; "i don't want you to re-run the entire ci:local", "just the one's that need run again"):** `f35c270e` the preset gate in one pool (it alone held cargo test's run 1,182 s); `97e0eecd` the side lane (static gates beside the Rust build: 2 on Windows, 1 light one in the container), `test-build` split out, the clock wrapper's `Start-Process -Wait` hang fixed (the busiest studio's 15.9 min was mostly waiting on the linker's `vctip.exe`), that gate `--workspace` (no 67-crate rebuild), `cargo fmt` 8 at a time.
- **The Wavetable's first whole run** (16:24–17:55): 28 PASS / 12 FAIL, each checked on the release app: the filter toggles and the clip cells WORK — probe faults (a hover that silently missed; point Levels read as the device's `level`; the 90-min cap) fixed in `706a5631`; the clip cell's at-rest ink set like Stutter's (`e986fe3b`, app CSS). ⏳ Rebuild (from ~18:33), then ci:local, then the Wavetable alone again (200-min cap; `PROBE_TRACE='wt-clip-cell-(72-4|69-3|63-1)$'` to see why some cells read "wrong"), then ci:linux. Freally Sourcerer's session (`freally-sourcerer-3a`) shares the screen and RAM: tell it before each heavy run.
- The worktree's `docs/product-roadmap.md` (git-ignored) is a copy of the live one, refreshed 2026-11-22 for `check-app-coverage.mjs` (green, 693 features); TASK-963's note no longer quotes MIDI Master's spec with an `@`.
- **ci:linux full (21:46–22:31): 33 of 42 green, 7 skipped, 44.8 min** (39.9 on 11-19; the `url` bump rebuilt most of the tree). Red, each fixed and re-run alone: **licences** (the credits named `url` 2.5.8: `9f5a2b3f`; green in both legs) and **cargo-test**, whose report had lost both causes. On Linux the runner's `process.exit` threw away all but 64 KB of a pipe's queued output (`5eae3052`, reproduced in the CI image, `end-run.test.mjs`); and `--only=cargo-test` failed in 8 s on a fresh volume without the staged sandbox (`8a4db6ae`: it now `needs` hostproc and oneshots). **The quiet re-run: 3 of 3 green, cargo test 21.6 min.**
- ⛔ **The M13 budget (the Saturator, line 60 %) is red only beside another session's heavy run**, on both legs: Windows passed at 72 s and failed at 86 s tonight; Linux failed beside Sourcerer's ci:local and passed quiet. The test already keeps each block's fastest of five passes. ⟨Windows `--only=cargo-test`, quiet, to confirm; if it is still over, the owner's call: raise the line, or make the Saturator cheaper.⟩ `wavelyne_app` died mid-run on Linux twice in five runs (11-15, tonight) with its cause lost; the next one will print it.
- **What the CI work bought, measured (2026-11-22):** in the container the side lane ran 4.5 min of gates beside the main lane (45.9 min of gates in 41.4 min; 11-19's ran one after another, 38.7 = 38.7); the run was still longer, with 7 min more work (the `url` bump's rebuild: clippy +1.8 min, the test build and tests +3) and a peer's ci:local beside it from 21:55. ⚠ A clean before/after is the next full run of each leg on a quiet machine. Windows: `cargo test` alone, quiet, 25.8 min (28.9 on 11-18); the studio budget's hang is gone.
- ✅ **Both legs green on the line** (00:48 and 01:16, 2026-11-23): Windows `--only=cargo-test` quiet 3 of 3 (the M13 budget passed), then clippy + cargo deny 2 of 2 (the two the `url` bump and the store fix `344d1286` had not reached). `344d1286`: the app crate's one test that wrote the process's environment checks the rule by value — the likeliest cause of `wavelyne_app`'s two Linux deaths.
- **The Wavetable alone (2026-11-23):** run 1 died of the probe's own heap (`1997d2c7` fixed it); run 2 (04:16–07:50): 29 PASS / 11 FAIL — 0 late blocks in 599,800, every toggle, presets + Undo, no error. FAILs: an APP fault (voice-table bars and clip velocities ignored Home/End: `b1e54ad9`) and a PROBE fault (the rack band's nested devices ate ~135 of the 200 min: `5416e3ae`). For the app change, ci:local's typecheck, ESLint, Prettier green (08:08) and vitest green alone and quiet (08:22, 634 files, 7,845 tests, 2.6 min; red twice beside Sourcerer's screen filming and once unpinned on all 32 cores: timeouts in the sheets, the PDF book and face sweeps, never the changed code). Run 3 (08:25, the exe of 08:08) and run 4 (09:57): **0 wrong** through 1,480 and 1,438 controls — the Home/End fix holds; each stopped by hand once it was clear the effects rack's cards (each a whole module, with modulation routes of 75–280 choices) would again eat the 200 minutes: `915f0915`, then `a8d1571f` keep a card past the first to its frame (card 1 swept in full proves the wiring). Run 5 (12:54–16:35): **every one of the Wavetable's own features swept and read back** for the first time (36 PASS / 4 FAIL; 0 late blocks in 641,300). It found one more APP fault — a full rack's add stayed open and every pick was refused, in English: `d49f2923` closes it at the catalogue's `rackHolds` (16) and says why in 18 languages — and probe faults (`875ab907`: the oscillators' root and Curve Map points read as the device's; the add, the formula factory, morph and sort said in the spec, each held by its test, `9cce91a4` adding `formula.test.tsx`). Run 6 (17:18): the sweep finished inside its time; it showed a fresh Wavetable's racks are empty (runs 2–5's cards were the probe's own adds) and a routing's shaping had no ids, past depth 4 → `55cb66ef` (APP: ids) and `a20b55e0` (probe: the add walked twice, depth 6). **Run 7 (19:13–20:42) on the exe of 19:12: 39 PASS / 1 FAIL — the sweep PASSES (every control worked, 0 wrong), all 15 features, 496 toggles, 0 late blocks, a clean guard.** The 1 FAIL is a probe nit: 9 inventory controls on the probe's own transient second card (`probe_triage.md`). For those app changes, both legs green (2026-11-23 21:04–21:22): ci:local bindings, typecheck, ESLint, Prettier, vitest (vitest red once on a 5 s axe timeout → 30 s like its sibling, `b5eecd4a`; green alone); ci:linux the same five (bindings red on a fresh volume without the staged sandbox → `needs: ['hostproc']`, `a7074b2f`; green alone). `target:clean` done (49 GB → 866 MB: the release app and both signed installers kept for 676.6). ci:linux's typecheck, ESLint, Prettier green beside the probe (08:44); its vitest red twice on 5 s timeouts (Delay's whole-face reach, the PDF book: under 3 s alone), given 30 s each as `e6b44fdc` did (`321bb541`), then green alone (08:57, 632 files). **Both legs green for the app change.**
- ⛔ **WHERE 676 STANDS (2026-11-23 21:30): every gate green on both legs, the release check done, `target:clean` done. WAITING FOR THE OWNER:** 676.6 the install (UAC; the installer is `.claude/worktrees/integration/target/release/bundle/nsis/Freally Wavelyne_0.20.0_x64-setup.exe`, built 19:12 with every fix); watching the intro's thumbs fix on it; 676.7 commit + push (`merge/m12-eq-dynamics`, `integrate/m12-14`); 676.8 the tag `v0.20.0`; pushing intro-kit `3930d85` (Freally Bugs); then 676.9 `release:local`, 676.11 close on paper, and closeouts 2 (TASK-994, `v0.20.1`) and 3 (TASK-969, `v0.20.2`), each after the previous tag. Open notes and the fixes still to make: the block just below.

## ⛔ OPEN NOTES AND THE FIXES STILL TO MAKE (written 2026-11-23 late, at the owner's word: *"put the open notes and any other bug fixes that i need in the handoff for the next session"*)

None of these blocks the `v0.20.0` tag: run 7's sweep passed with 0 wrong, and both legs are green. ⛔ **Do not land them on 676's line**: the installer built at 19:12 is the release check's proof, and any app edit trips the probe's stale-exe check until a rebuild. **Recommended: closeout 2's line** (TASK-994, `v0.20.1`, after the tag), each fix tested failing first. Then rebuild and run the Wavetable probe alone (`--only=devices.wavetable,perf.wavetable`, its own process, `--max-old-space-size=8192`, about 90 min) to prove all three.

**A. Fixes to make**
1. **APP: give the Wavetable's id-less option switches test ids.** This is the real cause of most of run 7's only FAIL. The note above wrongly put all 9 controls on the probe's second card; only the 4 colour swatches are there (fix 2). The log (`probe-m12-14-20261123-1912-wavetable.log:319`) names `radiogroup:Level#2`, `radiogroup:Direction#2`, `radiogroup:Applies to#2`, `radiogroup:Read the rows as#2`, and one more it cut off with `…`. A control with no id is keyed by role, name and count (`keyed()`, `scripts/probe-m12-14.mjs:1795`). Two copies on screen make the second `#2`, which no step works. The 5 `Segmented` controls with no `testId`:
   - `src/components/devices/wavetable/Sources.tsx` › `SampleEdits`:
     - Level (`wavetable.sample.normalise`, ~l.254) → `wt-osc${n}-normalise`
     - Direction (~l.264) → `wt-osc${n}-direction`
     - Their group already uses `wt-osc${n}-edits`, so the second oscillator's copies are the `#2`s. Fade in and Fade out have no ids either: give them `-fade-in` and `-fade-out` in the same pass.
   - `src/components/devices/wavetable/TableEditor.tsx`:
     - the harmonics tool's *Applies to* (~l.759) → `wt-editor-harmonics-over`
     - the process tool's *Applies to* (~l.893) → `wt-editor-process-over`
     - the picture's *Read the rows as* (~l.972) → `wt-editor-picture-read-as`
     - The formula's *Applies to* already has `wt-editor-formula-over`. ⚠ Before choosing names, find out where `Read the rows as#2` comes from: there is only one per editor. If two oscillators' editors can be open at once (`Sources.tsx:572` opens one per oscillator), every `wt-editor-*` id needs the oscillator's number. Run with `PROBE_TRACE='Read the rows as'`, or check in vitest.
   - The test goes in `wavetable.test.tsx` (each id present, for both oscillators), watched failing first. `55cb66ef` (the routing's shaping ids) is the model.
2. **PROBE: the inventory honours the spec's skip for a radio group's members.** The 4 swatches `wt-card-master-2-colour-0…3` sit on the probe's own second card, which is added and then undone. `a20b55e0` leaves a card past the first to card 1's proof (`skipMatching`). The sweep works swatches through their group, though, and `inventoryVerdict` (`scripts/lib/probe-sweep.mjs:346`) counts a control as skipped only when the sweep reached it. So the members of a skipped group show as "never worked". The fix: before the verdict, check every seen key against `skipWhy` (`skipMatching` included), the same way the sweep checks the ones it reaches, so these are counted as skipped, with the reason given. The test goes in `scripts/probe-sweep.test.mjs` first: a skipped group's members count as said, not untouched.
3. **OPEN, NOT REPRODUCED: run 6's clip cell `wt-clip-cell-50-15`.** Pressed once it went on. A second press left it on, drawn as held (gray) rather than green. The second press's edit got an answer, but nothing moved. That is 1 of 485 cells. Runs 3–5 and 7 pressed the whole grid with 0 wrong, and run 7 did not see it again (`probe_triage.md` › Run 6). The likeliest cause is a race between the second press's edit and the patch's re-read. Next steps:
   - write a vitest that presses a cell twice before the delayed re-read answers. If it goes red, fix it where the clip grid keeps its state (a stale re-read must not undo a newer press);
   - ask why a held cell is `aria-pressed` while drawn gray. The fleet's toggle rule makes every pressed toggle green, so either a held cell isn't a toggle state, or it is drawn wrong.

**B. To watch (no code now)**
4. **The M13 budget** (the Saturator, line 60 %): red only beside another session's heavy run; it passed quiet on both legs (Windows 2026-11-23 00:21, Linux 2026-11-22 22:47; line 17's ⟨…⟩ above is answered). If it goes red on a quiet machine, it's the owner's call: raise the line, or make the Saturator cheaper. Ask the peers for a quiet window before any `cargo test` whose benches read the clock.
5. **`wavelyne_app`'s deaths on Linux** (2 in 5 runs, 11-15 and 11-22, cause lost): the likeliest cause was fixed by `344d1286` (a test that wrote the process's environment beside ALSA's `getenv`). That isn't proven, but a death now prints its cause (`5eae3052`). If one recurs, read the cause before anything else.
6. **What the CI speed-up bought:** a clean before/after needs the next full run of each leg on a quiet machine. Take it at closeout 2's full runs, against the full runs of 2026-11-22:
   - ci:local: 92.1 min, but that run started from a cold target and lost 10 minutes to a hang;
   - ci:linux: 44.8 min, with a peer running beside it.

**C. The owner's decisions still open** (each written under its task in the live roadmap, `docs/product-roadmap.md`)
- **TASK-679G:** the meters through WebView2's shared buffer. This adds a new `unsafe` site and a path only Windows has.
- **TASK-679C:**
  - his yes on the three look samples;
  - when a choice is a segmented switch and when a dropdown (row 51, `SEGMENT_ROOM`).
- **TASK-679F:** whether the Wavetable's factory tables are built only once a patch chooses one. Building them all at once takes 55 MB, and the change needs the table selector off the audio thread.
- **TASK-679N, seen but not changed:** the EULA's three header lines run into one paragraph. The fix goes in `EULA.md` (a hard break, which changes its `versionHash`) or in the kit for every app.
- **Carried from 2026-11-19, check whether still open:**
  - MIDI Master bumps its version at its `v1.0.0`, so the bundled pin can move off `v1.0.0RC`.
  - The 2.7 GB scratch clone `C:\Users\miken\AppData\Local\Temp\claude\0f2b0cbf8e556928\6553a552-34b8-41d7-8bb3-77c29459016d\scratchpad\mm` is his to delete; the safety check refused it.

**D. Paperwork 676 still owes (676.11)**
- `Live-To-Do.md` has no *TEST THESE FIRST — `v0.20.0`* block yet; the newest is `v0.17.0`'s. Write it from the roadmap's M12–M14 rows: what needs him at the top, what CDP proved ticked with the spec named.
- `private/session-2026-11-19/closeout/done_676.md`: fill in the ⟨…⟩ (676.6 installed, the release check's Delay/Saturator/Wavetable totals, 676.7–676.11).

**E. Branches, for 676.7 (checked 2026-11-23 late)**
- `integrate/m12-14`: `a7074b2f`, **51 commits ahead of origin**.
- `merge/m12-eq-dynamics` (the main checkout, `fffa3637`):
  - it has no branch on origin yet;
  - it is an ancestor of `integrate/m12-14`, 571 commits behind, so it fast-forwards.
- `phase/m14-2-stage-families` (`89838949`): 53 commits behind `integrate/m12-14`. It gets them by merge at closeout 3; `coverage.json` conflicts take the union by id.
- Freally Bugs `main`: 1 ahead (`3930d85`, the intro kit's hands).
- The main checkout's `src/reticle-dev.ts` (modified), `.claude/CLAUDE.md` and `.claude/src/` (untracked) are not this session's. Leave them.

---
# ⛔⛔⛔ NEXT SESSION, FIRST — TASK-676'S RELEASE CHECK, MID-RUN (2026-11-19)

**Read first:** `private/session-2026-11-19/handoff-676-release-check.md` › START HERE. Two app faults found and fixed today (`0a1d3155`, `3d87bbb4`); `target` was cleaned at the owner's word, so rebuild the release app first, then the stopped Delay/Saturator/Stutter run, the Wavetable, ci:local + ci:linux, and the rest of closeout 1. `integrate/m12-14` is 22 commits ahead of origin (not pushed).

---
# ⛔⛔⛔ NEXT SESSION, FIRST — PHASE M14.2 IN PROGRESS: THE STAGE'S OTHER FAMILIES AND THE SYNTH (2026-11-18)

**Read first:** `private/session-2026-11-18/handoff-m14-2.md` › START HERE. The owner's order: Phase M14.2's building (every acoustic instrument + a synth keyboard on the stage, Blender models, hands, three views; a 150-Day course per family), then M12–M14's open tasks, then the three closeouts, each its own (TASK-676 `v0.20.0`, TASK-994 `v0.20.1`, TASK-969 `v0.20.2`). Branch `phase/m14-2-stage-families` in `.claude/worktrees/integration`.

---
# ⛔⛔⛔ NEXT SESSION, FIRST — PHASES M12–M14 MID-CLOSEOUT, THE OWNER'S LOOK DECISION WAITING (2026-11-15)

> ⛔⛔ **EVERY SESSION FROM NOW ON — MAIN WINDOW FIRST** (the owner, 2026-11-15): *"only use an agent if it is 100% necessary for any and all tasks, other than that always code in the main window and test in the main window if it is not 100% needed to complete a task"*. Build, test, bench, review and fix in the main window, one task at a time, the handoff updated after each.

**Read first:** `private/session-2026-11-14/handoff-m12-14-overnight.md` — ⛔ start at its **START HERE — 2026-11-15 ~18:30** block: step 0 recreates the task list from `private/session-2026-11-14/task-list-2026-11-15.md` (the owner's word), then ⛔ ci:linux FIRST (never run on this tree yet), then the gates-phase tasks, the one merge and the rest of TASK-676. Every Windows gate is green; 0.20.0 is built, signed and installed.

- **Branches:** `integrate/m12-14` holds the merged work; `merge/m12-eq-dynamics` is the phase branch (local commits since 1c9c6b5b, not pushed); `look/samples` is HELD for his yes.
- **Queue:** `private/session-2026-11-14/carried-scratchpad/integrator-brief-and-queue.md`; reports in `…/carried-scratchpad/reports/`.
- **Tag:** `v0.20.0` not yet; the closeout (676.1–676.11) is still ahead.

---
# ⛔⛔⛔ NEXT SESSION, FIRST — PHASE M11 CLOSED, PHASE M12 NEXT (2026-11-12)

**Read first:** `private/session-2026-11-12/handoff-m11-closeout.md` (where M11 left everything, what is open for the owner, the traps, and the carries to M12). Then `docs/product-roadmap.md` › *⛔⛔⛔ THE MERGE*, *⛔⛔ THE FLAGSHIP STANDARD* and PART M › Phase M12's phase prompt: TASK-620's questions first.

- **Phase M11 (the flagship standard and the low-end pair, `v0.17.0`) is closed** (TASK-614): `e67a7e84` on `merge/m11-flagship-pair` (179 files) and the tag `v0.17.0` (`c1d8cb8b`), both pushed, on 2026-11-12. No workflow ran.
- **What it brought:**
  - **The flagship standard's machinery**, which every later flagship phase uses: the register, counted and private (`check-flagship-register.mjs`); the clean-room gate (`check-clean-room.mjs`, `data/clean-room-denylist.json`, `the_clean_room.rs`); the preset gate (`wavelyne-dsp/src/factory/`, `the_preset_gate.rs`: every factory preset rendered over a phrase and held to its bounds).
  - **Wavelyne Sub** (TASK-605–607): Sub 1, the tracking sub (Align); Sub 2, the band sub (Best, Balanced, Light, an octave and two down); Tone (Tube, Tape, Transistor, Rectifier, with oversampling); Steady; the range; the readings. 50 factory presets.
  - **Wavelyne Width** (TASK-608–609): the bands and the mono-safe width (the shared `Shifter`, `wavelyne-dsp/src/shift.rs`), Strength, monitoring (Side, Mid), the level and the scopes. 50 factory presets.
  - **The pair** (TASK-610): one shared crossover, linked on one track or across two by name (`wavelyne-app/src/pair.rs`; `pair::follow` in `commit()`); *Insert the pair* from the File Explorer; 12 pair presets; a clone or a recalled chain relinks to its own Sub.
  - **The carried four:** the device labels in nl, ar, uk and ru read again (TASK-615); the getting-started screenshot (TASK-616); **the phone's *Generate*** (TASK-617: the sidecar's `/door` and `/generate` behind the token, the app's `watch_door` and `press`; it waits on MIDI Master's door); **per-note expression for hosted plugins** (TASK-618: CLAP note expressions, VST 3 note expression and poly pressure, one per-strike note id table, `wavelyne-host/src/noteids.rs`).
  - The roster: **85 built of 91**.
- **The closeout:**
  - **614.1** `/simplify`: four reviewers, five fixers; the pair's coupling moved into `commit()`.
  - **614.2** `/code-review` + `/security-review`: ten findings and the gate suite's red, each fixed red-first; security: nothing at the bar.
  - **614.4** `ci:local -- --slow`: 34 gates green, 0 red, 3 skipped (the old Playwright three); the device budget benches now run ALONE after the lanes.
  - **614.5** `ci:linux`: 30 green, 7 skipped by design, 11.4 min. Its first run found a real race, fixed red-first: Learn's Esc listener (`PadController`) went up a task after the ask showed.
  - **614.5a:** 12 features added to `coverage.json`, now 551 in 38 areas. The leg itself is SKIPPED until Phase MR.
  - **The release window over CDP (`scripts/probe-m11.mjs`): all PASS.** It found two bugs, each fixed red-first: *Insert the pair* sat on rows that never show; it asked for a place ahead of the track's instrument.
- **`release:local`** (2026-11-12, 10:39–11:13): NSIS `Freally Wavelyne_0.17.0_x64-setup.exe` (SHA-256 `181EF9FD…99C4241F`) and the MSI (`5AD7FDD4…93C8D74A`), each with its `.sig`. `target:clean`: 53 GB down to 1.4 GB, the 0.17.0 app and installers kept.
- **The site is published** on the owner's TASK-600 (h): Freally Bugs `f3261b4`, pages `fbcee75`, 65 files, all Wavelyne's; the ladder shows `v0.17.0`–`v0.24.0`. No downloads.
- **614.6, installed** (2026-11-12, 13:39–13:42, the owner at the keyboard): the NSIS installer above, interactive, over the per-machine 0.16.0, exit code 0. Apps lists one Wavelyne, `0.17.0`; the desktop shortcut is on the Public Desktop and points at the Program Files exe. An earlier try of his own showed an error (not captured); this one showed none. **TASK-614 is closed.**
- ⛔ **Open for the owner** (`Live-To-Do.md` › *TEST THESE FIRST — `v0.17.0`*): the factory preset counts against the references (provisional, 50 each); Sub and Width by ear; Tone's Amount on a slow turn; the two faces' spacing; per-note expression in a plugin that reads it. Still open from before: TASK-437L/437M, `probe-m7`, TASK-424.
- ⛔ **Waiting on MIDI Master's session:** the door (*Generate* in *Freally Door v1*). Its roadmap holds it, waiting on the owner's word.
- **New for M12, the owner's (2026-11-12): TASK-638, the performance meter in the titlebar**, left of the panel buttons: the audio thread's load (`BlockLoad`, measured but shown nowhere yet), Wavelyne's CPU and RAM against the machine's totals, and a detail popover (per process, per thread, the heaviest tracks, 60 s graphs). It's written into Phase M12 before the closeout. **He approved the layout as drawn** (`48 kHz · 256 │ Audio 3 % ▮▯▯▯ │ CPU 6 % / 31 % ▮▮▯▯ │ RAM 1.4 / 9.8 of 16 GB ▮▮▮▯ │ ▾`, Live 12's control bar made more detailed), so TASK-620 asks only whether the per-track timing goes in.
- **Carried to M12:** MIDI Master's `synth/` fixes (nine, from its RC review: its `93b18597`, local, arriving in `shared-v28` at its closeout), re-imported from that tag (`the_synth_is_not_forked` checks the copy); Stance and Width share one width algorithm (TASK-633, the owner's answer to TASK-600); device automation lanes, when played to stock devices, must carry a linked Sub's crossover to its Width (`pair::follow`).
- Heavy runs stay on half the CPU at below-normal priority; fail fast; no report until every task is done.
- ⛔ **The machine is busy at M12's start (2026-11-12, from about 13:30):** MIDI Master's session (`freally-midi-master-72`) is running its closeout. First a full `ci:local` (60–90 min, one of the two CI slots), then its `ci:linux` in Docker, which it will announce before the container starts. M12 opens with TASK-620's questions and the plan (TASK-621), which need no heavy work, so do those first. Before any cargo build, CI run or release build: `ci-slots.ps1`, `ListAgents`, and a message to MIDI Master to agree who goes first (memory `shared-machine-heavy-work`). Ask it for a quiet window before any cargo test whose benches read the clock.

---

# (RECORD, 2026-11-10) PHASES M7 TO M10 CLOSED, PHASE M11 NEXT

**Read first:** `private/session-2026-11-10/handoff-m7-m10-closeout.md` (where M7–M10 left everything, what is open for the owner, the traps, and the carries to M11). Then `docs/product-roadmap.md` › *⛔⛔⛔ THE MERGE*, *⛔⛔ THE FLAGSHIP STANDARD* and PART M › Phase M11's phase prompt: TASK-600's questions first.

- **Phases M7, M8, M9 and M10 are closed under one closeout** (TASK-488, the owner's *"do all of these waves together"*): `c8db7456` on `merge/m7-mixsir` (915 files) and the tag `v0.16.0` (`4be91ef2`), both pushed, on 2026-11-10. `v0.13.0`, `v0.14.0` and `v0.15.0` are marked done with no tag, as `v0.11.0` was. The site is published on the owner's word: Freally Bugs `fc421aa`, the public pages `91c4f8d`, 62 files, all Wavelyne's. No downloads.
- **What the four phases brought:**
  - **MixSir is wired and shipped** (TASK-437): *Send to my phone* in the Room panel spawns `wavelyne-mixsir` (in `externalBin`), renders the mix and a stem per track with clips, and shows the QR (`qrcode`; `rqrr` decodes it in a test). The phone's page loads every part, mixes (gain, pan, mute, solo), saves a part as WAV or MP3, and plays the mix as Opus at the desk. ⚠ The phone's *Generate* is carried (TASK-437N): the note for MIDI Master's session is `private/session-2026-11-04/for-midi-master-mixsir-door.md`.
  - **THE LAYOUT PASS** (TASK-437A–437K): direction C, Hardware Modern (`design-system/freally-wavelyne/MASTER.md`), the kit's components in `src/components/kit/`, every panel laid out with one main key; the piano roll's room, its three tools always, the snap grid; the Lessons panel's journey track; the stage's several parts and the uncrossed hands.
  - **The arrangement and the piano roll at FL Studio's bar** (TASK-437O–437T): pattern painting and the picker, the zoom bar, the tool letters (P B D T S C V Y, scoped to the arrangement), every gap of both parity tables built, several arrangements, the clip launcher with scenes, follow actions and the performance recorded; release velocity, slide and glide-in notes and per-note Mod X/Y heard where an instrument takes them.
  - **Device wave 1** (TASK-441–450): the low-end core, Wavelyne Kick Carve, Wavelyne Bass Unison, Kick and Bass Match in the explorer, Wavelyne Groove (forty feels) and Wavelyne Groove Kit, Wavelyne Chord Trigger, Wavelyne Glide.
  - **Device wave 2** (TASK-461–470): Wavelyne Siren, Wavelyne Dispersion Delay, Wavelyne Grain Layers, Wavelyne Storm — all four within the CPU line, nothing allocated.
  - **Wave 3** (TASK-481–486): Wavelyne Retro Record (memory only until saved, the indicator, the wipe, never in a bounce; the hotkey and tray opt-in) and the explorer's Find Similar (its index `find-similar.index`, the synthesized corpus kept out of git).
  - The roster: **83 built of 89** (`the_public_claims_match_the_roster.rs`).
- **The closeout:**
  - **488.1** `/simplify`, in nine slices; no sound and no figure moved.
  - **488.2** `/code-review` + `/security-review`: 81 findings in nine slices, then cross fixes C1–C14 and a verify pass. Every one was fixed with a test watched failing first.
  - **488.4** `ci:local -- --slow`: 32 gates green, 0 red, 3 skipped (the old Playwright three); the full run took 40.1 min.
  - **488.5** `ci:linux`: 28 gates green, 7 skipped by design in the container.
  - **488.5a:** 78 features added to `e2e/app/coverage.json`, now 539 in 38 areas. The leg itself is SKIPPED until Phase MR.
  - **The release window over CDP (`probe-m7`):** put off with TASK-437L, on the owner's word (2026-11-09).
  - **His three finds on the release build**, each fixed red-first and rebuilt (488.9): the Lessons clocks strip wraps instead of overlapping; the wheel over the zoom bar zooms; the bar's left end holds, so from bar 1 it stays on bar 1. Each leg's CI ran green on the gates they touch.
  - On 2026-11-10, Windows Defender's definitions quarantined the CI's scratch installer, a false positive. The owner excluded the repo and `%TEMP%\wavelyne-*`; memory `defender-exclusions`.
- ✅ **488.6, the install, is done** (2026-11-10, 22:56, on his word): 0.16.0 per-machine over 0.12.0. Apps lists one Wavelyne, and the desktop shortcut points at the Program Files exe. The NSIS installer's SHA-256 is `A0EFABCB…01A9D87F`.
- ⛔ **Open for the owner** (`Live-To-Do.md` › *TEST THESE FIRST — `v0.16.0`*):
  - **TASK-437L, his judgment of the layout pass**, put off on 2026-11-09 (*"i will do them some other time"*), with `probe-m7`; then TASK-437M, the pass offered to the fleet, after his OK;
  - the review's questions, listed in that block;
  - MixSir with a real phone, and whether the mix strip should be a master fader over the parts (R7-8 made the mix and the parts never play together); the forty feels by ear (each `reviewed = false`); Retro Record with a real input, its hotkey, tray and a real pedal; the foot-switch's default (Off, not CC 64); the Grain Cap and the baseline target's software `mul_add` (build for FMA, keep 64, or choose at run time); and still **TASK-424**, the busiest studio's budget.
- **Carried, each with its home:** the phone's *Generate* (TASK-437N, a door into the hosted plugin); release velocity for the shared synth's instruments (`SynthEngine::note_off` takes none — MIDI Master's API); per-note expression for hosted plugins (`wavelyne_host::Event` carries none); editable ghosts (B5-1, on purpose) and a scripting host (the owner's call); a switch of several arrangements in a room, at the RC mark.
- Heavy runs stay on half the CPU at below-normal priority; fail fast; no report until every task is done.

---

# (RECORD, 2026-11-04) PHASES M5 AND M6 CLOSED, PHASE M7 NEXT

**Read first:** `private/session-2026-11-04/handoff-m5m6-closeout.md` (where M5 and M6 left everything, what is open for the owner, the traps, and the carries to M7). Then `docs/product-roadmap.md` › *⛔⛔⛔ THE MERGE* and PART M › Phase M7's phase prompt: TASK-430's questions first, then TASK-430A.

- **Phases M5 (Lessons) and M6 (The studio's own) are closed under one closeout:** `fc71ba35` on `merge/m5-lessons` and the tag `v0.12.0` (no `v0.11.0`), both pushed; the site is published (no downloads).
- ✅ **Its install (425.6) is done** (2026-11-04, 15:29, on his word): 0.12.0 per-machine over 0.10.0, one Wavelyne in Apps, the desktop shortcut on the Program Files exe. The plugins already in `Common Files` were kept (`keep-unknown`): MIDI Master's and Flipcopy's are his own builds, not the lock's.
- ⛔ **TASK-424 is open, for the owner**: the busiest studio's audio-thread line (25 % of a block) reads about 100–112 %, and every remedy left changes the sound.
- Heavy runs stay on half the CPU at below-normal priority; fail fast; no report until every task is done.

---

# ⛔⛔⛔ PHASE M4 CLOSED, PHASE M5 NEXT (2026-11-03)

**Read first:** `private/session-2026-11-03/handoff-m4-closeout.md` (where M4 left everything, the owner's standing choices of that night, the traps, and the carries to M5). Then `docs/product-roadmap.md` › *⛔⛔⛔ THE MERGE* and PART M › Phase M5's phase prompt: TASK-400's questions first.

- **Phase M4 (Sheets, `v0.10.0`) is closed:** `c74d0f13` on `merge/m4-sheets` and the tag `v0.10.0`, both pushed; the site is published (no downloads).
- ✅ **Its install (398.6) is done** (2026-11-03, on his word): 0.10.0 per-machine over 0.9.0, one Wavelyne in Apps, the desktop shortcut on the Program Files exe.
- ⛔ **Heavy runs go on half the CPU at below-normal priority** (the owner, 2026-11-03), memory `half-cpu-for-heavy-runs`. **Fail fast:** a whole run, each gate watched; on a red, fix and run again.
- Phase M3's own handoff is `private/session-2026-10-31/handoff-m3-closeout.md`. The sections below are the record of M0–M2.

---

# ⛔⛔⛔ NEXT SESSION, FIRST — THE MERGE: PHASE M2 CLOSED, PHASE M3 NEXT (2026-10-30)

**Read first:** `docs/product-roadmap.md` › *⛔⛔⛔ THE MERGE*, then PART M › Phase M3 (its phase prompt). The sections below this one are the record of M0–M2.

**Where it stands:**
- **Phase M2 is closed:** `a643513c` on `merge/m2-bundled-plugins`, pushed, and the annotated tag **`v0.8.0`** (`8c9f9ed8`), pushed. No workflow runs on a push or a tag. Nothing is published, and there are no downloads.
- ⏳ **369.6, the per-machine install, waits for the owner's UAC** (his answer, 2026-10-30: *go on; the install waits*).
  - The installer: `target/release/bundle/nsis/Freally Wavelyne_0.8.0_x64-setup.exe`, SHA-256 `5A4709E2…B304F8`. The MSI beside it is `D91D142A…A64D086`. Both are signed, each with its `.sig`.
  - Remove the per-user `0.7.0` first (`AppData\Local\Freally Wavelyne`), then run the installer: one UAC prompt.
  - Check afterwards: Program Files and Common Files `\VST3` and `\CLAP`, a newer plugin kept, and an uninstall that leaves the three.
- **What M2 brought:** MIDI Master, Flipcopy and Takelight ship in the installer, pinned by hash (`bundled-plugins.lock`), as stock plugins in the browser, with a seven-step walkthrough. Also:
  - a Song Mode song dropped whole;
  - exports that carry hosted plugins;
  - a sidechain into a hosted plugin;
  - Import as parts;
  - the hit-readiness grade;
  - drags out;
  - every factory preset variant, and a preset's own vibrato kept.
- **The review (369.2):** 44 findings in five slices, none critical. Every one was fixed with a test watched red first, and then a second review checked the fixes and found regressions, fixed the same way. The roadmap's 369.2 holds the headlines.
- **Left red by the session before:** two mixer loop tests, a channel-pairing test, and the bundled-version test, all written red at its own start of 369.2 and never fixed. All four are green now.
- **CI at the close:** `ci:local --slow` 29 of 33 green in 32.2 min (Prettier red, re-run alone green); `ci:linux` 27 of 33 green, 0 red, in 18.1 min, peak 5.36 GiB of 7 GB.
- **The release window:** `node scripts/probe-m2.mjs <out>` passed 29 of 29 in both themes. It found two defects, both fixed: the Plugins place showed no names, and the walkthrough drew no ring on a control cut off by a short Editor panel. `scripts/lib/probe-window.mjs` holds the shared probe helpers for the next probe.
- **The docs site is live from `merge/m2-bundled-plugins`** (owner, 2026-10-30): the merged ladder and the 0.8.0 changelog in 18 languages. Freally Bugs' `publish.py` names the branch (`44ef88c`). ⚠ Each later rung moves it to its own branch.

**Carried, each with its home:**
- **TASK-387A (M3):** MIDI Master's preset carrier (was TASK-361D/361E). MIDI Master's session has not answered the asks at the top of its roadmap.
- **TASK-384A (M3):** tracks across cores.
- ⚠ **Engine trade-off, written in `graph.rs`:** a track that plays its own notes into an instrument that also emits notes publishes the emitted notes a block late. Delaying the passed notes would lose note-offs across plan rebuilds.
- ⚠ **Installer edge, written in `bundled-plugins.mjs`:** an NSIS upgrade, then the plugin removed, then the same MSI repaired leaves the NSIS build's notices until the next NSIS run.
- ⚠ **The machine:** an earlier one-off MSI experiment probably left two harmless Windows Installer component registrations (explicit GUIDs ending `…A1` and `…A3`, `Permanent`), and removing them needs elevation. The vitest MSI tests now install, repair and uninstall a per-user test MSI on every Windows `ci:local`, leaving nothing.

**The other sessions:** none running. The CI-slot rule stands (at most two runs, Wavelyne and MIDI Master sharing one slot).

**Next: Phase M3, *The stage*** (`v0.9.0`, on a new `merge/m3-stage` cut from `merge/m2-bundled-plugins`). TASK-370 is answered (all instruments in M3, measure and keep the better, PACK stays). Work from TASK-371 in order, closing with TASK-387, every closeout step its own. Step 5a adds M3's features to `coverage.json`; the leg itself is SKIPPED until Phase MR.

---

# (RECORD, 2026-10-28) THE MERGE: PHASE M1 CLOSED, PHASE M2 NEXT

**Read first:** `docs/product-roadmap.md` › *⛔⛔⛔ THE MERGE*, then PART M › Phase M2 (its phase prompt). The sections below this one are the record of M0 and M1.

**Where it stands:**
- **Phase M1 is closed:** `161ed87` on `merge/m1-one-engine`, pushed, and the annotated tag **`v0.7.0`** (`df1c5b5c`) pushed. No workflow runs on a push or a tag (both are `workflow_dispatch` only). Nothing is published, and there are no downloads.
- **One library.** The vendored `synth/` and `factory/` are gone. `synth`, `freally-library`, `engine` and `freally-extract` come from MIDI Master's repository at **`shared-v25`** (`ff51db15`). All 4,983 factory renders are identical (`the_factory_sounds_the_same.rs`). `deny.toml` allows exactly that repository, by tag.
- **Handscore's pure crates are in:** `crates/wavelyne-score` (no generator, no roster), `crates/wavelyne-amp` and `crates/wavelyne-studio`, plus `tools/drumsynth` and `tools/listensynth`.
- **Tauri 2.12** (owner's word, for eight cargo-deny advisories). `cargo deny` (bans, licences, sources) now runs in every `ci:local`.
- **Installed on the owner's machine:** Wavelyne `0.7.0` (NSIS, per user, `AppData\Local\Freally Wavelyne`). No older copy was installed.
- **CI at the close:** `ci:local --slow` 29 of 32 green in 23.9 min; `ci:linux` 26 of 32 green, 0 red, in 18.3 min, peak 5.65 GiB of 7 GB. The skips are the three old Playwright gates (off for good); WASM parity, which runs only with `--slow`; and cargo-deny's two, which `ci:local` runs.
- **The release window, over CDP:** `node scripts/probe-m1.mjs <out>` passed 32 of 32. It covered Convert to MIDI and Render to audio by mouse, the cursor, the toggles, About and the guard.
- **The signed installers** (`release:local`) are in `target\release\bundle\`, each with its `.sig`, kept on this machine: NSIS `Freally Wavelyne_0.7.0_x64-setup.exe` 213.5 MB, SHA-256 `51DD4C672C2FBC73CB85477C3DCF19CB6B140B7C221760A5F6228A68FB99A7F8`; MSI `Freally Wavelyne_0.7.0_x64_en-US.msi` 242.0 MB, SHA-256 `32D4F75992315B793F67879AF752319EB1A8FBDBEE969E9F2FB6CEA4D043FB0F`. `target/` was cleaned to them and the release app (`target:clean`).

**Carried out of M1, each with its home:**
- **TASK-368A (M2):** a clip revision in the seam. Until then, peer ops reach the clip read through the coalesced `projectChanged`.
- **`freally-encode`, `-drag` and `-report` (M2):** they come in with the seams (owner, 2026-10-28).
- **TASK-384A (M3):** spreading tracks across cores. The busiest project (24 instruments) runs at 137 % of the block on average, swap or no swap.
- **For M3:** under a harsher edit, the hand plan's look-ahead reached back more than a bar in 2 of 10 songs.
- **For M5:**
  - a song's drums play the 808;
  - about 1,000 lesson steps naming a style are unresolved;
  - the guard that lesson text names no roster artist left with the roster.
- **Linux factory goldens are not recorded yet.** The render-hash test is *ignored* off Windows, never a silent pass, until they are blessed.
- **The splash turns pointer events off except on its logo**, so the ring may not move over the rest of it. This is a `Live-To-Do.md` owner check.

**The owner's checks for `0.7.0`** are in `Live-To-Do.md`: the cursor, the splash, undo, the toggles, Convert to MIDI and About.

**The other sessions:** MIDI Master's (`freally-midi-master-c6`) and Takelight's (`freally-takelight-5f`) were closed by the end of M1. The CI-slot rule still stands: at most two runs, Wavelyne and MIDI Master share one slot, and the sessions message each other before and after each run.

**Next: Phase M2, *MIDI Master, Flipcopy and Takelight in the box*** (`v0.8.0`, a new branch `merge/m2-bundled-plugins` cut from `merge/m1-one-engine`):
1. Ask TASK-350's two open questions first: the tutorial's form, and what MIDI Master's whole-song drag carries.
2. Send TASK-361E's, TASK-361F's and TASK-361H's asks to MIDI Master's, Flipcopy's and Takelight's sessions. A session that isn't running gets a note in the owner's hands.
3. Then work from TASK-351 in order, closing with TASK-369, every closeout step its own. Step 5a adds M2's features to `coverage.json`; the leg itself is SKIPPED until Phase MR.

---

# (RECORD, 2026-10-28) THE MERGE: PHASE M0 CLOSED, PHASE M1 NEXT

**Read first:** `docs/product-roadmap.md` › *⛔⛔⛔ THE MERGE* (every answer table, the testing one included), then PART M › Phase M1. The section below this one (2026-10-27) is the record of M0's start.

**Where it stands:**
- **Phase M0 (the plan) is closed on paper.** The PRD, the vision and the GTM are rewritten for the merged DAW (TASK-305). Each PART M phase cites its FRs: FR-066 to FR-160.
- **The ladder moved on both sides** (TASK-306). It now runs `v0.7.0` … `v0.16.0`, then `v1.0.0-beta`, `v1.0.0-rc` and `v1.0.0`, in the roadmap, `ladder.json`, `CHANGELOG.md` and the site, in 18 languages. The site is not published.
- **`scripts/lib/version.mjs` takes the fleet's spelling.** It refuses the shelved `v1.0.0RC` / `v2.0.0b` by name, and its copy in the bundle (`src/lib/version.ts`) moved with it.
- **The branch:** `merge/m0-plan` (cut from `rc/1.0.0`), committed as `1a822f4` and pushed. `ci:local` and `ci:linux` were both 23 of 23 green. M1 goes on `merge/m1-one-engine`, cut from it.
- **TASK-312 waits for `shared-v25`.** The owner's answer (2026-10-28): MIDI Master merges its shared tags v16–v24 into its `v1` line, because Wavelyne's vendored synth is `v1`'s `88965f0a`, which `shared-v24` lacks. Its session was told and will message when the tag is cut.
- **The three old Playwright gates stay off for good** (the owner, 2026-10-28). The `coverage.json` app leg is this app's Playwright testing.

**⛔⛔ The testing, the owner's answers of 2026-10-28** (the roadmap's *THE WEBKIT LEG › Freally Wavelyne: three times*; memory `app-leg-after-v1-features`):
- His *"configure.json Playwright tests"* are **Freally Handscore's app leg**: `npm run test:e2e:app`, Playwright over CDP on the release app, one spec per feature of `e2e/app/coverage.json`.
- **It is built after `v1.0.0`'s features**, in Phase MR: TASK-320–335, moved there from M1. It runs in full at **`v1.0.0`, `v2.0.0` and `v3.0.0`**, and the WebKit leg runs at the same three.
- **Every closeout still adds its phase's features to `coverage.json`.** The list is started in M1 by TASK-319A, with `check-app-coverage.mjs` holding its shape. Step 5a of every closeout before MR does that and says the run is SKIPPED.
- Until MR, a user-facing task is proven by its own tests plus a drive of the release window over CDP, never on a Reticle green alone.

**⛔ CI slots, agreed 2026-10-28 on the owner's word:** at most two CI runs at once, from different projects. Wavelyne, Freally MIDI Master (`freally-midi-master-c6`) and Freally Takelight (`freally-takelight-5f`) each check `ci-slots.ps1` and message the other two at the start and finish of every `ci:local`, `ci:linux` and app leg, with its expected minutes. On that day Wavelyne's `ci:local` took about 15 min and `ci:linux` about 15–20.

**For Phase M1, from MIDI Master's session (2026-10-28):**
- **Pin `shared-v24`.** `shared/v25` touches only the plugin's webview adapter.
- `freally-library` has no `instruments` feature (its one feature is `fs`), and it links `engine` unconditionally. Wavelyne links `engine` as a library, which Handscore's core needs anyway, and calls no generation.
- **Do not cut a shared tag in MIDI Master's repo for now:** it is mid-change. Message its session for a crate change.

**Notes in the owner's hands** (TASK-308): `private/merge-notes-for-sessions-2026-10-28.md` carries Flipcopy's and Unloop's (no session was running). Takelight's was sent by message.

**Next:** Phase M1 on `merge/m1-one-engine`. TASK-310's questions are answered by the MIDI Master notes above. Then TASK-311 onward in order, closing with TASK-344, every closeout step its own.

---

# (RECORD, 2026-10-27) NEXT SESSION, FIRST — THE MERGE: PART M, PHASE M0 (2026-10-27)

**Freally Handscore and the fleet's music plugins Flipcopy, Takelight and Unloop merge into *Freally Wavelyne*** — one free standalone DAW, built in this repo on this engine (the owner, 2026-10-27; Handscore's roadmap instructions 159–165). ⛔ **Freally MIDI Master does not:** it stays a generation plugin that Wavelyne hosts (the owner's answers below). The plan: `Freally Handscore/docs/handoff-merge-plan.md` (private; § START HERE). This session's owner instruction, 2026-10-27: *"create all new tasks for everything including the closeout"*.

**Where it stands:** `docs/product-roadmap.md` carries it all, nothing in the code has changed.
- *⛔⛔⛔ THE MERGE* at the top: the owner's words, the decisions, the five rules the merge put to him (TASK-300, answered below), and his answers.
- **PART M** (after Phase 13, before Part II): 15 phases, M0 → M10, MB (beta), MR (RC), MV (`v1.0.0`) and ME (the move finished), 203 tasks. Every phase starts with a questions-first task. Every closeout is the Definition of Done with each step its own checkbox, step 5a included (the whole app leg, now added to THE DEFINITION OF DONE).
- **Phase 12's `v1.0.0RC` is shelved** (tag kept, never published). Its open tasks and Phase 10.6's are marked *MOVED by the merge* where they stand; TASK-303 has the table. The WebKit leg and THE RC MARK now run at the merged RC (Phase MR).

✅ **The owner answered on 2026-10-27; the table is at the top of the roadmap.**
- **Confirmed:** notation comes in; everything is free (no Polar); the freeze is lifted; the RC's testing moves to the merged RC.
- **The generators (settled 2026-10-28):** **no generator is built into Wavelyne**, Handscore's included. **MIDI Master stays a free product and ships inside Wavelyne's installer** as its generators and song tool. It is installed for every DAW. Song Mode stays in MIDI Master and its songs are dragged in. Its repo is kept and its crates are pinned by tag for good. Wavelyne syncs no dataset.
- **Which MIDI Master:** Wavelyne's beta, RC and `v1.0.0` ship MIDI Master's own `v1.0.0` (a gate, TASK-361B). Earlier phases bundle its newest tag.
- **Placement:** Unloop's *arrange this loop* moves into MIDI Master. The stage and the lessons become a **view**.
- **Every TASK-301 question answered by 2026-10-28** (the last table at the top of the roadmap):
  - **Flipcopy and Takelight both stay their own plugins**, shipped in the installer like MIDI Master. Neither is rebuilt in Wavelyne (TASK-431–436 are void), and neither repo is frozen. Wavelyne's beta, RC and `v1.0.0` ship each one's own `v1.0.0`, Takelight's included (it was at `v0.5.6` on 2026-10-28), so Wavelyne's beta waits on all three.
  - All three bundled plugins show up **in the browser as stock plugins, with no Generate or Copy keys**, plus a tutorial (TASK-361G) that also shows Takelight on a vocal (TASK-361H). Uninstalling Wavelyne leaves them in place.
  - **M7 is now only MixSir.** Of the plugins, only Unloop folds in, and its arranging goes into MIDI Master. (▶ 2026-11-04: M7 also took THE LAYOUT PASS and the arrangement's and piano roll's parity work, and closed with M8–M10 as `v0.16.0`.)
  - Songbench and Glowform are dropped. The device waves run as drafted.
  - MixSir uses the `qrcode` crate.
  - **No public download at `v1.0.0`** until the owner decides.
  - Everything ships in the installer, and Handscore's stores are brought over.
  - The instrument browser is Wavelyne's own, and Handscore's grade is kept.
- **Ladder:** `v0.7.0` … `v1.0.0-rc.N`. This session may cut shared tags in MIDI Master's repo.
- **Re-planned around these answers:**
  - Phase M2 is now *MIDI Master in the box* (TASK-361 to TASK-361E, plus TASK-368 for exports with hosted plugins, moved from M6).
  - Phase ME is reduced to Handscore's repo and the frozen plugin repos.
  - Void: TASK-314, TASK-355–360, TASK-363, TASK-365, TASK-551, TASK-552 and TASK-554.
- **Written into Handscore's and MIDI Master's roadmaps on the owner's word** (their sessions were closed): Handscore's instructions 166–167 and a note atop its merge plan; MIDI Master's new top section.

**Next: TASK-301's remaining questions** (each asked by the phase that needs it at the latest), then TASK-302 onward. Still open: MixSir's QR (✅ answered 2026-10-28: the `qrcode` crate, as above); Songbench and Glowform; the folded-in products' pages; a public installer and update feed at `v1.0.0`; the device waves' order; Flipcopy's uncommitted instrument-browser port; the installer's size; Handscore's stores migrated or fresh. MIDI Master's `shared/v25` worktree is now its own session's call.

⚠ **Uncommitted work elsewhere that the merge takes from:**
- Handscore's `studio/` crate exists only in Handscore's working tree. TASK-317 copies it from there, never from git.
- Flipcopy's instrument-browser port is in Flipcopy's working tree (TASK-301 (j)).

⛔ The section below (*ALL RELEASE TESTING IN THIS RC PHASE*) is **superseded by the merge**. It is kept as the record: its tasks moved to Phase MR (TASK-528–533), and the per-feature CDP test at every closeout starts at M1's closeout, once TASK-320 builds the app leg.

---

# ⛔⛔ (SUPERSEDED 2026-10-27 by the merge, above) NEXT SESSION, FIRST — ALL RELEASE TESTING IN THIS RC PHASE (the owner, 2026-10-24)

The owner, verbatim: *"i want all release testing done in the rc phase, that includes midi master's next handoff and wavelyne's next handoff which are in the rc phase now"* · *"ensure that the webkit is moved to the RC phase for all apps across the board for v1.0.0RC and v2.0.0RC"*.

This app is in its RC phase now, so its release testing is done in this phase: TASK-150A (THE WEBKIT LEG) and TASK-150B (THE RC MARK), both in Phase 12 of `docs/product-roadmap.md`. Read the sections *⛔⛔ THE WEBKIT LEG* and *⛔⛔ THE RC MARK* there first. In short:
1. whole-tree `/simplify`;
2. whole-tree `/code-review` + `/security-review`, every bug fixed with a test watched failing first;
3. the wiring check: every control traced to its handler and back;
4. the release app in full, on release builds only: the per-feature CDP app leg over every feature from Phase 0 (`e2e/app/coverage.json`, with the sweep and the guard), plus the fast per-feature WebKit leg in the Linux container;
5. `Live-To-Do.md` ticked from the runs.

From now on, every closeout also runs the fast per-feature CDP test of the release app, every feature from Phase 0, under 10 minutes, with the phase's new features added to `coverage.json` first (Freally Takelight's way: 23 tests in 22 s). See `~/.claude/CLAUDE.md`.

---

# HANDOFF — what a new session needs to know before touching anything

⛔ Private (`.gitignore`). Read this, then `docs/build-prompts-guide.md`, then the
phase you are working.

⚠ **Rewritten whole on 2026-09-09.** The previous file was 1 968 lines, of which
~1 800 were the 2026-09-05 handoff describing a worktree that no longer exists.
Everything below was checked against the live repository on the day it was
written; where a claim could not be re-verified cheaply it says so and names the
date it was last true.

---

## ⛔⛔ START HERE

⛔ **The current state is *RESUME HERE — 2026-10-10, EVENING* below this table**:
1.0.0 built and gated (`ci:local --slow` 28/0, `ci:linux` 26/0), committed and pushed,
held for the owner's testing. The rows below were last re-checked on 2026-09-19 unless
they say otherwise.

⚠ **Table re-checked against the live repository on 2026-09-19.** Rows carrying
an older date were not re-verified and say so.

| | |
|---|---|
| Tree | **ONE working tree** — `C:\Users\miken\Desktop\Havoc Software\Freally Wavelyne`. ⚠ The path said *Freally Ronin* until 2026-09-17; the product was renamed and this file had not caught up |
| Branch | **`rc/1.0.0`** — created and pushed 2026-09-19. ⛔ The old name was `phase-8/writing-tools`, which had been carrying Phases **8, 9, 10, 11 and the RC**: no `phase-9`, `phase-10` or `phase-11` branch was ever cut, so *"one phase per branch"* had been broken for three phases. Renamed rather than rewritten — `phase-8/writing-tools` still sits at `f579dbb` locally and on the remote |
| Head | **`e20d1b3`** · **78 ahead of `origin/main`**, 0 behind. Three commits landed 2026-09-19: `1f3103b` rack + placement + `op.*` labels, `0ad89f2` the BEL and the MSI decision, `e20d1b3` the searchable chooser |
| ✅ Working tree | **CLEAN, committed AND pushed.** `origin/rc/1.0.0` is at `e20d1b3`, confirmed against the remote's own SHA rather than the tracking count |
| Version | `1.0.0-rc` in `package.json` and `Cargo.toml`. ⚠ Tag is `v1.0.0RC` — the updater's scheme is `v2.0.0b` / `v2.0.0RC` for betas and RCs, plain `v2.2.0` otherwise |
| Tags | ⚠ **Only `v0.0.1` and `v0.4.0` exist.** `v0.4.0` is annotated at **`feb88db`**. `v0.1.0`, `v0.2.0`, `v0.2.5`, `v0.3.0` were never tagged |
| Actions | ⛔ **`disabled_manually`** as of 2026-09-11, not re-checked since. Every `[skip ci]` in the log is belt-and-braces; nothing would have run either way |
| Commands | ✅ **Declared and registered sets identical** — the `commands` gate passed inside the 2026-09-19 `ci:local`. ⚠ It has a **third direction**: registered-but-never-called |
| Gates | ✅ **All green over `e20d1b3`.** `ci:local` **23 / 0 · 1118.3s**; `ci:linux` **23 / 0 · 1083.3s**, peak 3.74 GiB of 7g, headroom 3.26. ⚠ An earlier run that day hid **`1 flaky`** — `smoke.spec.ts:143`, a *region* hint answering where a keyboard hint belonged. The final run was 159/0, `flaky: 0`. **A flaky test counts as passed and never reaches the summary line — grep every run for `flaky`.** Trap-25 shape; NOT investigated, and one clean run does not disprove a race |
| Slow gates | ✅ **Both run 2026-09-19 — the first `parity` since 2026-09-05.** `cargo deny`: advisories, bans, licenses, sources all ok. `parity`: **`libm` 128/128 bit-identical**. ⚠ Its `std` line reads 123/128 and that is the *expected finding* TASK-098D exists for, not a failure. ⛔ A 23/23 still EXCLUDES both — pass `--slow`, and the runner says so in its own footer |
| ⛔ GitHub CI | **Has NEVER run against this branch.** Actions are `disabled_manually`, so every verdict here is from the self-hosted local runners. ⚠ PR **#18** (`rc/1.0.0` → `main`) was opened and **closed** on 2026-09-19; it is reopenable. ⛔ `ci.yml`'s `pull_request:` trigger is **unqualified**, so re-enabling Actions while a PR is open starts a full run instantly — close or draft first |
| ⚠ `main`'s ruleset | GitHub reported PR #18 **`MERGEABLE`**, which **contradicts** the catch-22 recorded below from 2026-09-11 (three required checks a disabled workflow can never report, `bypass_actors` empty). Either the ruleset changed or the note was wrong. **Re-check before trusting either** |
| ✅ Release build | `npm run release:local` produces a **signed NSIS installer + `.sig`**, 223 MB, at `target/release/bundle/nsis/`. ⛔ **Nothing is published** and `docs/download.html` still says there is nothing to download — owner's instruction, 2026-09-19 |
| ⚠ The verdict | ⛔⛔ **NOT the shell's exit code.** A runner line ending in `; echo "EXIT=$?"` makes the *echo's* status its own — on 2026-09-19 a deliberately killed run reported **exit 0**. Read `23 passed · 0 failed` or `✅ ci:local is green`, nothing else |
| ⚠ An OOM and a kill look identical | Stages that never started report `` `npx` is not on PATH `` and `exit 3221225794` (`0xC0000142`, DLL init failed). **Neither says "out of memory", and a deliberate stop prints exactly the same thing.** Check free memory before believing the code is broken |
| ⛔ Reticle | **Cannot verify the shipped Tauri window at all** — `freezePrototype` breaks its SDK, silently. A Reticle green is a *browser* verdict over `npm run dev` and never the product. See `CLAUDE.md` |

---

## ⛔⛔ RESUME HERE — 2026-10-10, EVENING: PART A IS DONE, THE OWNER'S TESTING IS NEXT

⚠ **This supersedes the morning's part A below** (kept for its reasons). Part B (the
owner's own work) and part C (other repositories) below are unchanged except where this
section says so.

### Where it stands, 17:45 on 2026-10-10

| | |
|---|---|
| Branch / head | `rc/1.0.0` at **`a6e21b5`** (*"1.0.0, gated: the motion pair, the review fixes, and the owner's first look"*), pushed at 17:5x; `origin/rc/1.0.0` confirmed at `a6e21b5` by the remote's own SHA. 202 files; the working tree is clean. ⛔ **No tag** — `v1.0.0` waits on the owner |
| ✅ `ci:local --slow` | **28 passed · 0 failed · 0 not run · 817.8 s**, "✅ ci:local is green", **0 flaky** (17:10–17:24, the committed tree). Playwright 175 + 37 + 3; parity `libm` 128/128 (`std` 123/128 is TASK-098D's expected finding); `cargo deny` advisories, bans, licenses, sources ok |
| ✅ `ci:linux` | **26 passed · 0 failed · 2 not run** (parity and `cargo deny` are Windows-only by default) · 927.9 s, **0 flaky**, over the same source |
| ✅ Installers | `target\release\bundle\` (17:31), each with its `.sig`, binary `ProductVersion 1.0.0`: **NSIS** `Freally Wavelyne_1.0.0_x64-setup.exe` 213.9 MB SHA-256 `513CBAABF7798EA6BC4341EAAA63B9999B69EFB57E154D4A339D6CD360693C09`; **MSI** `Freally Wavelyne_1.0.0_x64_en-US.msi` 241.4 MB SHA-256 `95B4F7066D5C67A6EED739B108830059FC02614326E5C8FF3A2A65AE56BDAD7A`. Also in `Live-To-Do-Now.md`. ⛔ Nothing uploaded, tagged or published |
| ✅ The shipped window | `node private/session-2026-10-10/verify-shipped-100.mjs private/session-2026-10-10` — **47/47 PASS**, no console errors. Screens in `private/session-2026-10-10/shipped/` |
| Machine | Docker Desktop was started by this session for `ci:linux` and **stopped again** afterwards (`docker desktop stop`), which released `vmmemWSL`'s 6.6 GB. Start it for the next `ci:linux` |
| ⚠ A recovery offer | The app offers *Recover my work / Discard* for an unsaved Untitled session — the owner's own test session from 15:2x. Left untouched for him |

### What the day did

1. **Part A, as written.** Factory/synth are byte-identical to MIDI Master `9216f20c`
   (no re-import). `cargo check`, clippy and the fixers' targeted tests ran in gaps Unloop
   gave (all green — ⚠ green only: the new tests were not watched red first). Then
   `ci:local --slow` found one red (below) and went 28/0; `release:local`; CDP 41/41.
2. **The owner's first look (15:2x), four changes he asked for — all built, tested red
   first, and seen in the shipped window:**
   - **Settings ▸ General was empty again** (it held only the crash notice). It now holds
     **Skip the splash screen** and **Interface sounds** (moved from Appearance, as MIDI
     Master's General did after the same complaint on 2026-10-06) and **Crash reports**
     with an accurate privacy line (`settings.crashReports` / `crashPrivacy`, 18
     locales — `report.privacy` said "the report below" with nothing below it).
   - **The mixer's seven knobs on every strip took too much room.** They fold away by
     default behind a **Knobs** key beside Loudness and Radar (`Preferences.mixerKnobs`,
     off unless exactly `true`, remembered; `mixer.knobs` / `knobsHint` in 18 locales).
     Folded, the effects still sound and follow automation.
   - **"Don't I have these under the piano roll?"** — the rack above the keyboard had
     Room/Echo/Heat/Pitch Mod as the **instrument's** macros while the strip had its own
     four: two reverbs under one name. The rack's four are now **the strip's**, one value
     in two views, like Gain and Pan already were (`MacroRow` → `setStripFx`; one table,
     `src/components/mixer/stripFx.ts`).
   - ⛔ **"The dark mode knobs look weird … it's for all apps."** The playbook's
     `Freally/blender/fader.py` rendered the dark knob as a black cap on a black body —
     one flat disc. With no Blender on this machine, the dark folder now carries the
     **light knob's bytes** and `fader.py` renders the knob the light way in both
     variants (`KNOB_AS_LIGHT`), so a re-render reproduces it. **Re-synced into
     Wavelyne (committed), Flipcopy, MIDI Master and Unloop (their working trees only —
     NOT committed there; each one's `sync-fader-art.mjs --check` is green).** Their
     sessions should commit it with their next work. The playbook folder is not a git
     repository.
3. **Reds the runs found, all fixed without loosening a check:**
   - `splash.reduce.test.tsx` red on this machine's **Node 26** (`.nvmrc` 22.12): Node ≥ 25
     defines its own `localStorage` (undefined without `--localstorage-file`) and hides
     jsdom's. `vitest.config.ts` → `execArgv: ['--no-experimental-webstorage']`
     (confirmed on Node 22 inside `ci:linux`).
   - Three docs blocks (Speed/Reduce, the "five skins" fix ×2) were re-worded without
     re-keying; keys moved, translations kept. `packaging/SIGNING_UPGRADE.md` would have been
     served publicly → **`packaging/SIGNING_UPGRADE.md`** (publishing it is the owner's
     call). The names gate misread a regex in `e2e/titlebar.spec.ts`. ESLint linted the
     git-ignored `private/`.
   - `e2e/splash.spec.ts` timed the wrong backend call (the new `preferences_read`).
   - ⛔ **`ci:linux` had never run since `46fa940`**: 18 key labels in 10 languages
     overflowed the one 260 px key under **DejaVu Sans**, the Linux image's only font (a
     common Linux default). Shortened (19 with de `eula.readAgain` at −0.4 px), measured
     with a temporary probe that reproduced Linux to the pixel
     (`scratchpad/zz-dejavu-probe.spec.ts.keep`, not in the repo); tightest now 1.4 px.
     The French docs name the new *Vérifier les mises à jour*.

### ⛔ Traps paid for today

- ⛔⛔ **`cp -p` / Windows `CopyFile` keep the SOURCE's mtime — and cargo's
  `include_bytes!` rebuild check is mtime-based.** New dark knob bytes arrived with the
  light files' 6 October time, so MixSir's compiled-in art stayed stale and two
  `wavelyne-link` tests went red. Fixed by touching the playbook files and re-syncing.
  ▶ After copying art by hand, `touch` it.
- ⛔⛔ **A test that kills its child only on success hangs the runner on failure.**
  `the_sidecar_actually_serves` panicked before `child.kill()`; the orphaned
  `wavelyne-mixsir` held the test's inherited output pipe and `cargo-test-parallel`
  waited ~15 min. Now a `Sidecar` guard kills it on drop — proved by sabotage (a panic
  after start fails in 1 s, no orphan). ▶ Any test that spawns a process needs a drop guard.
- ⚠ **The low-memory guard stops background shells while the session is idle** — it
  stopped Unloop's `ci:local` twice and a timer of mine. Long runs were started in the
  background and **attended from the foreground** in 9-minute chunks
  (`scratchpad/watch.mjs`); none was stopped.
- ⚠ **After `ci:linux`, `vmmemWSL` held 6.6 GB.** `docker desktop stop` (Docker Desktop
  was this session's own) released it without `wsl --shutdown`.

### Left open — none of it holds up the owner's testing

- **The owner:** `Live-To-Do-Now.md` **V1–V20** (V17–V20 are today's four), then
  **RC1–RC57**. Then part B below.
- **Fleet:** commit the synced knob in Flipcopy, MIDI Master and Unloop (their sessions).
- **TASK-204, 205, 207, 209** (◐) and **211, 212, 213** keep Phase Gates 10.5/10.6
  (TASK-210/214) open — statuses written in the roadmap. **TASK-157** stays open until the
  owner's testing.
- **Changed in part B:** `packaging/SIGNING_UPGRADE.md` is now `packaging/SIGNING_UPGRADE.md`.

---

## ⛔⛔ RESUME HERE — 2026-10-10: EVERYTHING LEFT, written before the owner's reboot

⚠ **This replaces the "STATE AT 01:05" notes and the morning list that were here.** It is
every open item: **A** is a session's work, in order; **B** is the owner's own; **C** waits
on other repositories. The 2026-10-09 section below it still holds the owner's decisions
(Polar, no public installer, notify-only updates, licence keys) and the turn order on the
shared machine. **Read both before touching anything.**

### Where it stands, 07:30 on 2026-10-10

| | |
|---|---|
| Branch / head | `rc/1.0.0` at **`46fa940`**, the same as `origin/rc/1.0.0`. Newest tag is still `v1.0.0RC`. ⛔ **No `v1.0.0` tag until the owner says so** |
| ⛔ Working tree | **183 uncommitted entries** (170 modified, 13 new): all of Phases 10.5, 10.6 and 13 from 2026-10-09. That covers the motion pair (TASK-F01/F02); every `/simplify`, `/code-review` and `/security-review` fix plus two review-of-the-fixes rounds; the version at `1.0.0`; CHANGELOG `[1.0.0]` in 18 languages; the e-mail bug reporter; the factory re-import from MIDI Master `4af8c49b`; and the roadmap statuses. ⛔ **Never `git stash`, `reset` or `checkout --` this tree — it is the only copy** |
| ⛔ Compiled? Tested? | **No.** The one `ci:local --slow` was stopped about two minutes in by Claude Code's low-memory guard. 25 of its 28 reds were `3221225794` / "`npx` is not on PATH", which is memory, not code. The one real red, `factory` not compiling (`use super::PianoVoice`), is fixed in `factory/src/lib.rs` with a re-export, **not yet compiled** |
| Installers | ⛔ **None at 1.0.0 yet.** `target\release\bundle\` holds the old `1.0.0-rc` NSIS only, and `Live-To-Do-Now.md` V1–V4 need the new ones |
| The session's papers | Copied out of `%TEMP%` to **`private/session-2026-10-10/`** (ignored by git): `dod/*.md` holds the review and fix reports (simplify, code review, security, the fixes, the fix reviews); `agents.md` says who did what; **`verify-shipped-100.mjs`** is the CDP drive |
| Machine | **2.1 GB free** with nothing of Wavelyne's running. About 5 GB is held by something no process shows (Flipcopy's finding, probably a driver). Unloop's closeout has had the machine since 01:29, for 6–8 h; Flipcopy's ci:linux and Blender renders come after it |

### A. A session's work, in this order

0. **Free memory first.** After the reboot, check that `(Get-CimInstance
   Win32_OperatingSystem).FreePhysicalMemory/1MB` reads **6 GB or more** with nothing
   running. With less, `ci:local --slow` dies part-way with the signatures above.
1. **Ask for the machine.** Run `ListAgents`, then message `freally-flipcopy-*`,
   `freally-midi-master-*` and `freally-unloop-*`: what are they running, and when can
   Wavelyne have a slot for `ci:local --slow` and `release:local`? ⚠ The old session told
   all three "not starting until the owner says so". A new session has to ask again, because
   their "done" messages went to the old one. ⛔ A peer passing on "the owner said go" is not
   the owner saying it.
2. **The factory gate.** `factory/` was re-imported from MIDI Master `4af8c49b`. If MIDI
   Master's committed HEAD has changed `library/src/presets/` since then, re-import from that
   HEAD first (`factory/tests/the_factory_library_is_not_forked.rs` names the files). Tell
   MIDI Master when the gate runs.
3. **`npm run ci:local -- --slow`**, in the foreground or with the owner present. Claude
   Code's low-memory guard stops background shells when memory runs short, and a run it
   stopped may be restarted **only when the owner asks**. Starting Claude Code with
   `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP=1` in its environment turns the guard off;
   that is the owner's choice, not a session's.
4. **Fix every red, and expect real ones**: none of the 183 entries has compiled. When a red
   is a defect, watch its test go red first. ⛔ **Never weaken, skip or delete a check to make
   it green.** The places most likely to need work:
   - **The Rust fixes:** `crates/wavelyne-dsp/src/strip.rs`,
     `wavelyne-audio/src/{mixer,graph,rack}.rs`, `wavelyne-app/src/{mixer,bounce,prefs,uisfx}.rs`
     and `wavelyne-link`. Specifically `DeviceKey`, `glides_in`, the dirty flags, and
     `UiSounds::is_on`, which was deleted (check that no caller is left).
   - **`semver`:** added by hand as a dev-dependency to `src-tauri/Cargo.toml` and to
     `Cargo.lock`, together with the new test `src-tauri/tests/an_rc_install_is_offered_stable.rs`.
   - **The new `crates/wavelyne-app/src/external.rs`** (`may_open`), which sits behind
     `open_external`.
   - **The `licences`, `docs-shots` and `sweep` gates.** Settings gained two selectors, so
     the screenshots may move: re-shoot them, don't loosen the check.

   The reports in `private/session-2026-10-10/dod/` say what each change was for.
5. **One full green `--slow` run, start to finish.** Read the summary (`✅ ci:local is
   green`, `0 failed`), not the shell's exit code, and **grep the log for `flaky`**.
6. **`npm run release:local`**: **MSI and NSIS** at `1.0.0`, each with its `.sig`. A
   pre-release could make no MSI; 1.0.0 should. Record both SHA-256s
   (`Get-FileHash -Algorithm SHA256`) here and in `Live-To-Do-Now.md` V1. ⛔ **Build only:
   no tag, no upload, no release, no site change.**
7. **Drive the built app over CDP:**
   `node private/session-2026-10-10/verify-shipped-100.mjs private/session-2026-10-10`.
   Screens land in its `shipped\`. Every line should read `PASS`: the 1.0.0 title, Quick
   turning the title in 3.5 s, Reduce laying it flat, the hardware art, the key widths, and
   the interface sounds. ⛔ A Reticle green cannot stand in for this (`CLAUDE.md`).
8. **`npm run ci:linux`.** Ask the peers again first, and start Docker Desktop.
   `DOCKER_API_VERSION=1.51` may be needed. It must report `0 failed`; grep it for `flaky`.
9. **The roadmap, as the results allow.**
   - Tick **TASK-F01** and **TASK-F02**: their Done blocks are written, but the boxes are
     still `[ ]`. TASK-208 stays `[x]`.
   - Write the gate status for **TASK-210** (Phase Gate 10.5) and **TASK-214** (10.6). Its
     *"tag `v0.6.5`"* is the owner's call; see B6.
   - Write it for **TASK-157** (Phase Gate 13) too. That gate stays open until the owner's
     testing and all of `Live-To-Do-Now.md` are done.
   - Then bring *START HERE* and this section up to date with the runs' numbers.
10. **Commit and push `rc/1.0.0`.** ⛔ **No tag.** Before staging, run `git status --ignored`
    and make sure no private file is staged: the roadmap, HANDOFF, Live-To-Do,
    `private/`, `packaging/secrets/`. Make one commit with the `Co-Authored-By` line. ⛔ No
    pack names in the message (`CLAUDE.md`).
11. **Tell Flipcopy, MIDI Master and Unloop "done".**

**Still open after the block.** None of this holds up the owner's testing:

- **TASK-205:** the knob-gesture parity table against MIDI Master's, and the screenshots at
  DPR 2.
- **TASK-207:** a bounce made while interface sounds fire, compared bit for bit with one
  made without them. A structural gate stands in for it today.
- **TASK-209:** the targeted shots (the mixer, a device face, Settings, a pressed key, a
  popped-out panel) at DPR 1 and 2; a light set of the documentation shots; and capture from
  the real app with a CDP recorder like MIDI Master's `showcase/`.
- **TASK-204:** name the kit commit and Flipcopy's TASK-083S approval once they exist (C).

### B. The owner's own work: only he can do these

1. **Reboot**, then open Claude Code in this folder and say **"go"**, or *"read the
   2026-10-10 section of the HANDOFF and do part A"*. A session starts the heavy runs only on
   your own word in its own terminal.
2. ⛔⛔ **Test the build. This is the release gate.** Once step A6 has made the installers,
   work through `Live-To-Do-Now.md` **V1–V16**, then **RC1–RC57**. V1–V4 need a second Windows
   PC, RC1–RC13 a real MIDI keyboard, and V11 a phone. Write down whatever fails and hand the
   list to a session.
3. **When the testing passes, decide the release:** the `v1.0.0` tag, the release, and the
   downloads (TASK-153, 154, 157). Until then the site's three download bans stay.
4. **Set up Polar before anything is sold.**
   - Create the organisation, with a trial product and a paid product for each app.
   - Add the *File Downloads* benefit (the installers, never public) and the *License Keys*
     benefit.
   - A session then builds licence activation and the notify-only version file once, in the
     playbook, and replaces `MANIFEST_ENDPOINT` in `update.rs` in the build that turns sales
     on.

   The full plan is the *SELLING, THROUGH POLAR* block at the top of `docs/product-roadmap.md`.
5. **Tax and legal, with a lawyer or accountant.** As merchant of record, Polar collects and
   files sales tax and VAT; income tax (federal, self-employment, Illinois) stays yours. This
   is not tax advice.
6. **Calls that are his.** Each is written where it lives:
   - **SEC-2:** the updater's signing key has no passphrase and sits in the repository folder
     (`packaging/README.md`). Keep it as it is, add a passphrase, or move it.
   - **TASK-208:** a popped-out panel's title bar names its region (*Mixer*, *Explorer*…) so
     windows can be told apart. A session decided that; overrule it if you want no title
     there either.
   - **TASK-212:** which sound did you hear as *"Freally Default"*? The roadmap's TASK-212
     lists five candidates.
   - **The `v0.6.5` tag:** the roadmap puts it at Phase Gate 10.6 (TASK-214) and it was never
     cut. Cut it along with the rest, or drop it.
   - **TASK-211:** opening `allow-git` in `deny.toml` and the licence review, once MIDI
     Master has a shared tag to pin.
   - **TASK-204:** your TASK-083S approval of the UI kit, in Freally Flipcopy.
   - **Code signing:** `packaging/SIGNING_UPGRADE.md` is the paid way past SmartScreen. It is
     optional: 1.0.0 ships unsigned, with the click-through documented.
   - **GitHub:** Actions stay off (your call, 2026-10-09). After testing, decide on merging
     `rc/1.0.0` into `main` (PR #18 is closed and can be reopened), and settle the question
     about `main`'s ruleset in *START HERE*.

### C. Waiting on other repositories

- **Freally MIDI Master:**
  - TASK-237, a shared tag Wavelyne can pin. Until then `factory/` and `synth/` stay
    byte-for-byte copies.
  - TASK-234, `genre_defaults.rs`, for TASK-212.
  - TASK-235 and 236, the piano-attack and per-family set checks, for TASK-213.
- **Freally Flipcopy:** TASK-083S, the kit approval, for TASK-204. The kit at
  `Freally Bugs/ui-kit` has no commit to name yet.

---

## ⛔⛔ RESUME HERE — 2026-10-09

⚠ **This supersedes the 2026-09-25 section below for ordering.** The *START
HERE* table above describes 2026-09-19; the rows that moved are corrected here
rather than there, so the table keeps its dated history.

### ✅ WHERE IT STANDS — 2026-10-09, start of session

| | |
|---|---|
| Head | **`46fa940`** (2026-10-07), *The Freally family's controls, theme and sounds, Flipcopy's mixer with real strip effects, and the new pianos*. `rc/1.0.0` == `origin/rc/1.0.0`, tree clean |
| Tags | **`v1.0.0RC`** is annotated at `46fa940` (tagger Mike Weaver), beside `v0.4.0`, `v0.0.1` and `explorer-v1`. ⚠ **`v0.6.5` was never cut**, though the roadmap tags it at Phase Gate 10.6 |
| What `46fa940` built | The 2026-10-06 fleet instructions (roadmap front matter): the Freally UI kit synced into `src/ui-kit/`, the playbook's Blender hardware set in `public/ui/fader/{dark,light}` (`npm run art:fader`), one key width (`e2e/hardware-keys.spec.ts`, 18 locales), interface sounds (`public/ui/sfx`, `crates/wavelyne-audio/src/uisfx.rs`, Settings ▸ Appearance ▸ Interface sounds), Flipcopy's channel strip with seven real effects (`crates/wavelyne-dsp/src/strip.rs`), MixSir in the same set, and MIDI Master's rebuilt pianos (`synth/src/{piano,resonator,signature}.rs`, `factory/src/generator.rs` @ `60d444e2`) |
| ⛔ What it did NOT do | **Tick a single roadmap box.** Phase 10.5 (TASK-203…210), Phase 10.6 (TASK-211…214) and the fleet tasks TASK-F01/F02 are all `- [ ]`. **Neither phase gate ran** — no `/simplify`, `/code-review` or `/security-review` over that diff — and `HANDOFF.md` and `Live-To-Do-Now.md` were not touched |
| ⚠ Gates over `46fa940` | ⛔ **The last FULL `ci:local -- --slow` was RED: 23 passed · 5 failed** (licences drift, clippy, Playwright, the docs site, the documentation screenshots). The failures were fixed and re-run **as subsets** (12/0, 7/0, 13/0). **No single full run is green over the committed tree.** Logs: `…\3e20cf83-…\scratchpad\ci-*.log` |
| Release build | `release5.log`: `Freally Wavelyne_1.0.0-rc_x64-setup.exe` + `.sig`, built from the final tree. CDP drive `verify-shipped.mjs`; screenshots in that scratchpad's `shipped\` |
| ⛔ GitHub CI | Workflow **`CI` is `disabled_manually`** (re-checked 2026-10-09). The repository is `MikesRuthless12/freally-wavelyne`, private. DoD step 11 cannot run until the owner enables it |
| ⛔ Factory gate | Freally MIDI Master merged `4af8c49b` (`library/src/presets/{generator,mod}.rs`: `PianoVoice { Classic, Acoustic }`, `build_with`; `build()` still Acoustic). **`factory/tests/the_factory_library_is_not_forked.rs` goes red until re-imported** — do it from MIDI Master's committed HEAD just before `ci:local`, and tell MIDI Master when the gate runs |

### ⛔⛔ THE OWNER'S DECISIONS OF 2026-10-09 — read before anything about releasing

1. **The next phase is Phase 13 (`v1.0.0`)**, gated by **`ci:local` + `ci:linux` only** — *"i am not changing it to allow the macOS ci on github, go ahead and only run the local:ci and linux:ci self-hosted only"*. GitHub Actions stay `disabled_manually`; DoD step 11 is those two runners.
2. **Windows only** for `v1.0.0` (MSI + NSIS). macOS and Linux later.
3. ⛔⛔ **HELD FOR HIS TESTING:** *"i need to do testing and major testing before releasing it to the public and posting downloads, that's all we are waiting on … i need to do major testing across the DAW with the 'Live-To-Do' and ensure everything works as planned before posting any downloads"*. So: **no `v1.0.0` tag, no GitHub release, no public repository, no download on the site** until he says so. `Live-To-Do-Now.md` (V1–V11, then RC1–RC57) is the release gate.
4. ⛔⛔ **SOLD THROUGH POLAR, NEVER A PUBLIC INSTALLER** — every Freally app, Wavelyne included, present and future: free for now; a **trial and a paid version** later; **Polar** the store; **freallyproducts.com stays** (links to checkout); *"i do not want installers to be public at all"*. ⛔ Charter rule 1 (*free, permanently*) is superseded (roadmap front matter). Recorded in Wavelyne's roadmap/README/runbook/packaging README, in **36 planning files across 17 other app repos**, in the **playbook's `Freally/README.md`** (for repos not yet started), and by the Flipcopy, MIDI Master (at closeout) and Unloop sessions.
5. **Updates: Option 1, notify only** — *"this is the option i am going with as long as people that already own a serial key can get access to the updates"*: a small public version file on freallyproducts.com, and the buyer downloads from their Polar *My Orders* (Polar confirms existing buyers get every new file). ⚠ So `update.rs`'s `MANIFEST_ENDPOINT` (still the retired `FreallyProducts/freally-wavelyne`, answering nothing) is **replaced** in the build that turns sales on — it was briefly moved tonight and moved back.
5b. **The store is Polar** (switched from Lemon Squeezy the same night — Polar is the merchant of record and files the sales tax/VAT; the owner pays only income tax), and **licence (serial) keys come from Polar**: one activation call when the producer presses *Activate*, then offline, re-checked only on a user-chosen online action; built once in the playbook when sales are turned on. The full plan is the *Licence (serial) keys through Polar* bullet in the roadmap front matter, and the same block is in the playbook and 36 files across 17 other app repos.
6. ⚠ **Not yet decided / flagged to him:** his own `Freally-Business-Setup.md` recommended **Polar**, and he switched to it the same night once he knew Polar is a merchant of record (Lemon Squeezy, bought by Stripe, is moving sellers to *Stripe Managed Payments*); the bug reporter's GitHub-issue button pointed at a repository that never existed (fixed to email — see below); SEC-2 (the updater key has no passphrase and sits in the repo folder) is his call (`packaging/README.md`).

### ⛔ THE MACHINE IS SHARED WITH THREE OTHER SESSIONS

`freally-flipcopy-*`, `freally-midi-master-*` and `freally-unloop-*` run on this
16 GB machine at the same time. Agreed turn order on 2026-10-09: **Flipcopy
(ci:local + ci:linux) → MIDI Master ci:local (~2.5 h) → MIDI Master ci:linux
(~80 min) → Wavelyne ci:local → Unloop's closeout.** Message all three before
any `cargo test`, `ci:local`, `ci:linux` or release build, and again when it
ends. See trap 2 of the 2026-09-25 section.

---

## ⛔⛔ RESUME HERE — 2026-09-25

⚠ **This supersedes the 2026-09-19 section below for ordering, and three rows
of *START HERE* are stale**: *Head*, *Working tree* and *Gates* describe
`e20d1b3` on 2026-09-19. Tonight's pass left **~470 files changed and
uncommitted** when this was written; the coordinator's plan was one commit
`[skip ci]` to `rc/1.0.0` at the end, no tag. Check `git status` and `git log`
before believing either.

### ✅ WHERE IT STANDS — 2026-09-25, afternoon

⚠ **Gated, built and driven; the owner's Live-To-Do pass is what remains.**

- ✅ **Every fixer finished**, the last two being **F1** (final reviews A and B)
  and **F3** (plugin hosting). A read-only review of F1 found five more, all
  fixed with tests: the bulk MIDI-to-audio bounce writing a pattern twice (and
  so never reaching a room), an undo of a delete dropped behind a newer
  recolour, a shared parking budget a stranger could fill, a re-greeting
  counted as a strike, and parked edits that never reached the plugin host.
- ✅ **`ci:local -- --slow`: 25 passed, 0 failed, 0 not run** on the final tree,
  WASM/native parity and `cargo deny` included.
- ✅ **`ci:linux`: 23 passed, 0 failed** (the two slow gates run on Windows
  only by default). ⚠ The first run went red on `the_profile` alone — room
  opening and saving timed while the other three lanes held every core. Run
  alone the numbers were linear and far inside their bounds (815 → 1 657 µs for
  twice the log; 0.29–0.40 µs per saved operation). ▶ `scripts/cargo-test-parallel.mjs`
  now runs the six clock-reading test binaries one at a time after the lanes
  (`ALONE`, about 2 s in all); a name there that matches no binary fails the run.
- ✅ **`npm run release:local`**:
  `target\release\bundle\nsis\Freally Wavelyne_1.0.0-rc_x64-setup.exe` (213.2 MB,
  SHA-256 `2165F99DFBEF84F67861E2EF53A696447F04807831B3A372A24C160EC8B56878`)
  and its `.sig` (minisign, Tauri key). The binary reports `1.0.0-rc`.
- ✅ **CDP drive of the built binary — 12 PASS, 0 FAIL, 0 UNKNOWN, no page
  errors** (`scratchpad\cdp-drive.mjs`, log `cdp_drive_1.log`):
  - ⛔⛔ **The playback worker runs in the shipped app** — a factory Saw Lead
    pattern drove its track meter to −4 dBFS, the transport moved ~6 beats in
    3 s and the ruler's playhead with it. This is the double-`setup` bug.
  - Loudness (−9.4 → −5.0 LUFS momentary) and the Masking Radar both run.
  - `Ctrl+Z` / `Ctrl+Shift+Z` redraw the window without a reload (IT1).
  - Session Rewind's *Return to now* puts the live arrangement back (CRB1).
  - Settings ▸ MIDI draws the real keyboard (‹vendor› Pinch).
  - The smoke song's recovery offer was discarded afterwards, after checking it
    was that song (Untitled, unsaved, 17 operations).
- **Docs:** `CHANGELOG.md` is `## [1.0.0-rc] — 2026-09-25` (the updater notes
  extract cleanly: 3,448 lines, which is long for a pre-install dialog — the
  owner's call); `docs:site` regenerated; `Live-To-Do-Now.md` RC1–RC57.

⚠ **Two traps this afternoon paid for:** the low-memory reaper stops a
background shell but NOT its children, which then run on as orphans (and the
permission check refused stopping them — the owner ended them with
`! taskkill //T //F //PID <root>`; `!` is Git Bash, so double the slashes); and
after `ci:linux` Docker's `vmmemWSL` kept **5.3 GB**, which starved the release
build until `wsl --shutdown`.

**What is left:** the owner installs the NSIS build and works through the top
of `Live-To-Do-Now.md` (RC1–RC57); anything found there is fixed before the
`v1.0.0` tag.

### ✅ WHAT THE PASS DID, SHORT

- **2026-09-24, day:** `/simplify`, `/code-review` and `/security-review` over
  the **whole tree**, then the simplify fixers (RF-1 DSP, RF-2a app/explorer/
  link, RF-2b project/audio, RF-3 tauri/host; FE-A/B/H/S front end), then the
  bug fixers: **FE-1/FE-2/FE-3** (about 90 front-end defects), **SCRIPTS** (all
  18 CR/CRH items in scripts, CI and release), and the page half of SEC-R2.
- **2026-09-24 evening → 09-25 night, Rust waves:** wave 1 — **A1** engine
  graph, **B** project/sync, **D1** export/playback/loop, **DSP1** effects,
  **C2** plugin hosting. Wave 2 — **A2** recording/export formats/denormals,
  **C1** session/journal/room/security/prefs, **D2** editors/panels/explorer,
  **DSP2** instruments and note devices, **M1** hardware MIDI input. Wave 3 —
  **R1** engine/loop/record regressions, **R2** export regressions, **R3** editor
  review fixes. Every wave was then reviewed read-only.
- **One feature, by owner decision:** hardware MIDI input (TASK-034), which had
  been ticked since Phase 2 over a driver nothing called.
- **Found and fixed by the coordinator:** ⛔⛔ `main.rs` called Tauri's
  `Builder::setup` **twice** from 2026-08-27 (`436df8d`). The second replaced the
  first, so `start_playback`, `start_masking` and `start_loudness` **never ran in
  the shipped app** — no arrangement audio, no MIDI clips, no automation feed,
  no Masking Radar, no loudness. Merged; gate
  `src-tauri/tests/the_builder_has_one_setup.rs`. Also the SEC-I1 fork guard on
  `gates-windows` in `ci.yml`.
- **The producer's version** is at the top of `CHANGELOG.md` `[Unreleased]`;
  the roadmap's is `RC-REVIEW`, just before REL-1.0.0RC; the owner's checklist is
  the top of `Live-To-Do-Now.md`.

### ⛔ WHERE THE REPORTS ARE — and they are in `%TEMP%`, so copy what matters

- **This session's scratchpad:**
  `C:\Users\miken\AppData\Local\Temp\claude\C--Users-miken-Desktop-Havoc-Software-Freally-Wavelyne\ee4af641-2cab-4cad-be96-bf2ae3f5ead9\scratchpad\`
  - `agents.md` — the running log: agent ids, decisions, peer coordination.
  - `wave1\` — `B_report.md`, `D1_report.md`, `C2_report.md`,
    `DSP1_report.md`, `DSP1_review.md` (its *SOUND CHANGES IN SAVED PROJECTS* is
    the changelog's *Changed*).
  - `wave2\` — `A1_D2_handbacks_via_C1.md`, `A2_report.md`, `C1_report.md`,
    `D2_report.md`, `DSP2_report.md`, `M1_report.md` (with the real-keyboard
    test list).
  - `wave3\` — `audio_review.md`, `editor_review.md` (what R1, R2 and R3 fix).
  - `cargo-slot.sh` — the shared cargo gate (trap 2).
- **The earlier half, the previous session:**
  `C:\Users\miken\AppData\Local\Temp\claude\C--Users-miken-Desktop-Havoc-Software-Freally-Wavelyne\33c4ace1-bf28-437b-a296-7b6386b3d5b4\scratchpad\ledger.md`
  — every finding id (CR, CRA, CRB, CRS, CRH, CRT, CRPA, CRAPP, CRD, SEC-*) with
  its file:line and scenario, and *FIXER RESULTS*, *APPLIED BY ME*, *FE-1/2/3
  BUGFIX DONE*, *SCRIPTS BUGFIX DONE*.

### ⛔⛔ TRAPS THIS PASS PAID FOR

1. ⛔⛔ **Tauri's `Builder::setup` REPLACES; it does not add.** It is
   `self.setup = Box::new(setup)`. A second `.setup(..)` in the chain silently
   drops the first, compiles, and passes every test that does not run the
   builder. Before adding a closure to the builder, read Tauri's source for
   whether that method adds or replaces.
2. ⛔ **Cargo only through the shared gate.** `scratchpad\cargo-slot.sh` runs
   one cargo command per slot (2 slots; drop to 1 the moment a peer starts
   `ci:local`, `ci:linux` or a release), waits while free RAM is under 3 GB,
   and sets `CARGO_BUILD_JOBS=2`. `touch scratchpad\cargo-PAUSE` holds every new
   command. ⚠ **Take turns with the *Freally MIDI Master* and *Freally Unloop*
   sessions** on this 16 GB machine — tell them before `ci:local`, `ci:linux` or
   a release build, and wait for their *resume*. A priority switch in the gate
   was refused by the permission system as interfering with other workloads;
   it is first come, first served.
3. ⚠ **A foreground wait loop outlives the tool.** A `while …; sleep …; done`
   run in the foreground is abandoned at the tool's timeout, and the loop goes
   on running, orphaned. Use `run_in_background` and wait for the notification.
4. ⛔ **The permission classifier refuses "temporarily disable the fix to watch
   the test go red"** when the code is security-shaped (SEC-R1 app-level,
   SEC-F1, M1's red-run switches) — it reads it as weakening the product.
   ▶ **Write the test first and run it against the unfixed code**, then fix.
   Several fixes here are *green-only* because that order was not followed.
5. ⚠ **Python on Windows writes CRLF** unless told otherwise. Use
   `open(p, 'w', encoding='utf-8', newline='')`. The source-scanning gates
   misread CRLF. Sweep before finishing: `grep -l $'\r' <files>`.
6. ⚠ **The workspace is edition 2021**, and `rustfmt --edition 2024` reorders
   imports. The fix waves' shared notes said 2024 and were wrong. Run
   `cargo fmt`, which reads the edition from `Cargo.toml`, never bare `rustfmt`
   with an edition flag.
7. ⚠ **A subagent's final report goes to whichever agent's message resumed
   it.** A1's and D2's hand-backs reached C1, because C1's FYI messages woke
   them. After a wave, check every agent's output, not just your inbox.
8. ⛔ **The synth and factory fork gates read *Freally MIDI Master*'s LIVE
   tree** (`synth/tests/the_synth_is_not_forked.rs`,
   `factory/tests/the_factory_library_is_not_forked.rs`). MIDI Master moved to
   **`5c742266`** tonight (`synth/src/{engine,lib,modal,patch}.rs` and a new
   `pitch_fx.rs`; `presets` shrank), so **a re-import is due before `ci:local`**
   — then re-check the baked one-shot gates, and tell MIDI Master when our
   commit lands.
9. ⚠ **Playwright's Chromium 1234 is not installed** (MIDI Master holds 1228,
   Unloop 1243). Install with `PLAYWRIGHT_SKIP_BROWSER_GC=1 npx playwright
   install chromium` so the peers' builds survive, and check they are still
   there afterwards.

### ⚠ WHAT IS OPEN

- ✅ **Every fix agent finished.** Waves 1–2, then three review rounds whose
  findings were fixed by R1 (engine), R2 (export), R3 (editors), H1 (plugin
  hosting), H2 (live notes and MIDI), S1 (room sync) and S2 (sessions). Their
  reports are in the session scratchpad under `wave3/` (`*_report.md`), with the
  review findings beside them (`*_review.md`). ⛔⛔ H2 fixed a **release-blocking
  bug that predates tonight**: live notes were addressed by channel id while the
  engine reads by position, so after a track was deleted or a project opened, the
  keyboards and auditions played the wrong track or nothing. `Live-To-Do-Now.md`
  row RC13 is the owner's check. A final read-only review of the last round ran
  before the gates.
- **The gates phase:** `cargo fmt --all`; workspace clippy; the synth/factory
  re-import (trap 8); Chromium 1234 (trap 9); `ci:local`; `ci:linux`. DSP1's
  final `test -p wavelyne-dsp` and clippy, DSP2's `sample::tests::a_looped_read…`
  re-run, and the Crucible native-vs-WASM parity (`ci-local --slow`) were not run
  by their agents.
- ⛔⛔ **CDP in the shipped app** (`npm run release:local`): play an arrangement
  clip and watch the meters and playhead move (the setup bug — a source gate
  cannot prove it); undo and peer edits redraw other windows (IT1); *Return to
  now* after a scrub (CRB1); preferences propagate between windows.
- **`CHANGELOG.md`**: rename `## [Unreleased]` to `## [1.0.0-rc] — <date>` at
  release time, then `npm run docs:site`. ⚠ Never leave an HTML comment in it:
  the renderer has no raw-HTML passthrough, so a comment shows as text on the
  public changelog page and in the updater's notes.
- **Known limits, written down:** exports without VST 3/CLAP (TASK-098);
  MIDI bend, mod wheel and pressure; a clip placed on a track a collaborator deletes
  at the same instant can still diverge; a plugin that failed to spawn is not retried by an edit-triggered
  reconcile (Open, Reload and Locate do retry); a plugin's latency change lands
  one 20 ms tick late; captured plugin state is not sent to room peers (by
  design); clock drift during a long take is not corrected; the offline
  audition renderers have no FTZ guard; on macOS and Linux `is_local_file` is
  only *absolute*, so an automounted network path passes.
- **The owner's own list**, unchanged by this pass: CRH2 (RC→RC2 updates are
  impossible through `releases/latest`), CRH14 (macOS universal enforced
  nowhere), CRH20 (`checkout clean: true` wipes `target/`), and detaching the
  self-hosted runner before the repository goes public.

### ✅ OWNER DECISIONS, 2026-09-24/25

- **A new `unsafe` site**, `crates/wavelyne-audio/src/denormal.rs` (FTZ/DAZ) —
  approved, and registered in `Cargo.toml`.
- **Hardware MIDI input ships in 1.0**: notes, velocity, sustain. Pitch bend,
  the mod wheel and pressure follow.
- **Recording ignores the loop** — loop off while recording, audio and MIDI
  alike. The loop still applies to playback.
- **Export is capped at ten minutes at any sample rate**, refused up front when
  the memory is not there.
- ⚠ **Taken conservatively by the coordinator while the owner slept**, and
  listed for review: the branch-picker claim in `docs/build-prompts-guide.md` was
  **corrected, not built**; a crashed host's battle is a **known limit**; MIDI
  bend and the mod wheel are **after 1.0**.

---

## ⛔⛔ RESUME HERE — 2026-09-19

⚠ **This section supersedes the ordering in *WHAT IS OPEN* below**, which is the
older backlog and still worth reading for anything not listed here. The
2026-09-17 order — the Pattern Rack, then live-reference placement, then the
close-out — was worked through on 2026-09-19 and this is what is left of it.

### ✅ WHAT 2026-09-19 ACTUALLY CHANGED, IN ONE PLACE

▶ **Every item the 2026-09-17 handoff left open is closed.** Three commits on a
new branch, `origin/rc/1.0.0` at `e20d1b3`, working tree clean.

**Five defects fixed — three of which no gate could see:**

1. ⛔ ***New pattern* did not open what it made.** The owner's report. The edit
   always landed; the **selection** was broken.
2. ⛔ **Duplicate pattern names** after a delete, from `length + 1` — while the
   comment beside it claimed to prevent exactly that.
3. ⛔⛔ **Three `op.*` labels missing in eighteen languages**, so every gesture
   in the rack read *"Undo op.addPattern"*. **Visible only in the shipped
   window.** Now gated by `src/i18n/op-labels.test.ts`, both directions.
4. ⛔⛔ **A BEL character live on the public docs site** — §5B.
5. ⛔⛔ **`1.0.0-rc` could not build any installer** — §5A.

**Two things built:** live-reference pattern placement (§2) and the searchable
pattern chooser (§1).

# ⛔⛔ THE THREE METHOD LESSONS, WHICH COST MORE THAN THE CODE

1. ⛔ **A green total can hide a flaky test.** `ci:local` reported 23/0 while
   Playwright logged `1 flaky` inside it. **Flaky counts as passed and never
   reaches the summary line.** Grep every run for `flaky`.
2. ⛔ **The verdict is never the shell's exit code.** A runner invoked as
   `…; echo "EXIT=$?"` reports the *echo's* status — a deliberately **killed**
   run reported exit 0 twice that day, and so did a release build that had
   failed. Read the runner's own summary line.
3. ⛔ **Verify a red line by hand before reporting it.** Four reds that day were
   the harness, not the app: a double-click aimed under an occluding panel, a
   right-click 5 px outside a clip at 150 % scaling, a `fill()` of the value the
   field already held (no `input` event, so React never saw it), and a memory
   figure read off `vmmemWSL` instead of the container that owns the cap.

⚠ **And one process failure worth not repeating:** a new test file passed
`vitest` and failed `tsc`, `eslint` and `prettier`, costing a full CI run.
**`vitest` does not typecheck.** Run the fast gates over a new file before
running the slow ones.

### 1. ✅ THE PATTERN RACK — ALL THREE PARTS CLOSED

- ✅ **The patterns ↔ arrangement toggle** was checked rather than rebuilt.
  `useCentreView()` / `setCentreView()` / `toggleCentreView()` in
  `src/state/layout.ts`. Confirmed in the shipped window.
- ✅ **"Fix New Pattern".** ▶ Owner, 2026-09-19: it *"looks like it does
  nothing"*. The edit landed every time; the **selection** was the broken half.
  `refreshPatternRack` keeps the open pattern *when it still exists*, and after
  an add the previous one always does. `addPattern()` now opens what it made,
  found by **set difference** rather than by position.
  - A second defect in the same button: the name came from
    `patterns.length + 1`, so *Pattern 1 / 2 / 3* minus *Pattern 2* minted a
    second *Pattern 3* — while the comment beside it claimed that shape
    prevented exactly this. `freshName` counts forward past any name in use.
  - ⚠ The test that existed asserted the edit was **sent**. It was. Trap 8.
- ✅ **"Rework the combobox" — the pattern chooser is searchable.** Owner
  specified it on 2026-09-19. `components/patterns/PatternChooser.tsx`.
  - ⛔ **It is a full ARIA combobox**, because HANDOFF's warning was right:
    a `<select>` is keyboard- and screen-reader-correct for free and a custom
    widget is correct only if somebody writes it down. `role="combobox"`,
    `aria-expanded`, `aria-controls`, `aria-autocomplete`,
    `aria-activedescendant`, over a `listbox` of `option`s.
  - ⛔ **Focus stays in the input — `aria-activedescendant`, NOT roving
    focus.** `explorer/Browser.tsx` moves real focus between rows and is right
    to; here it would end the search the instant `↓` was pressed. Two widgets,
    two correct patterns.
  - ⛔ **Deliberately NOT `useModalKeys`.** It traps `Tab` and moves focus to
    the first child on open; both are wrong for a combobox. Only `Escape` and
    outside-press are reimplemented. ⚠ A test exists that goes red if somebody
    "tidies" it onto that hook.
  - ⚠ `toLocaleLowerCase`, not `toLowerCase` — Turkish dotted/dotless `I`.
  - ⛔ **The control it replaced had NO TEST AT ALL.** Nothing named
    `pattern-open`, which is why swapping the element left all 25 rack cases
    green. 15 cases now; three proven red by sabotage.


### 2. ✅ LIVE-REFERENCE PATTERN PLACEMENT — BUILT 2026-09-19

▶ **A producer can now put a pattern on the timeline, and it is a reference.**

- `ArrangementEdit::PlacePattern` gained `source: Option<String>` — **one
  variant, not a sibling**, because `[[two-doors-onto-one-field]]` is what
  `SetClipLoop` was deleted for. `None` is the old empty-pattern behaviour
  exactly, and `Timeline.tsx`'s double-click now says `source: null` out loud.
- The handler validates the source exists, keeps the MIDI-track rule **before**
  the new branch, and names the clip after the pattern rather than *Pattern N*.
- `PatternRackRow` gained `source` and `lengthTicks`, both read off the row's
  own clip so they cannot disagree with the strip above them.
- **UI: a Place button per row, at the playhead** — the handoff offered either
  that or a drag, and trap 27 makes an HTML5 drag green under Playwright and
  dead in the shipped app. ⚠ A pointer-event drag is still the richer gesture if
  the owner wants it; this is not it.
- ⛔ **Placing reveals the arrangement**, because the rack and the timeline are
  the same centre slot and otherwise a successful placement changes nothing on
  screen. ⚠ **This is a judgement call and reversible**: it costs a producer who
  wants to place three rows in a row, who must now return to the rack each time.
  The owner has not ruled on it.
- ⛔ **The gate is the live reference itself** — place twice, edit once, assert
  both changed; then *Make unique* on one and assert the other did not. Proven by
  writing the copy-on-place implementation and watching **only** that test go red
  while the other eighteen stayed green.

### 3. ⛔⛔ A DEFECT ONLY THE SHIPPED APP COULD SHOW — and it was not in any plan

⚠ **`op.rs` emitted 22 translation keys; `en.json` carried 19.** The three
missing were `op.addPattern`, `op.editPattern` and `op.removePattern` — so
**every gesture in the pattern rack** rendered a raw key in Edit ▸ Undo, reading
literally *"Undo op.addPattern"*, in all eighteen languages. ⛔ `ops.rs`
documents the intent in its own comment — *"so `Undo` says 'Add pattern' rather
than 'Edit pattern'"* — and it said neither.

▶ **Every gate was green over it.** It was visible only by driving the shipped
window. Fixed in all eighteen catalogues, and `src/i18n/op-labels.test.ts` now
parses `op.rs` and compares the sets **in both directions**, with an
anti-vacuity floor, proven red by deleting a key.

⚠ **`op.editSource` is labelled *"Edit pattern"* and is NOT the rack's
`Pattern`** — it covers `add_midi_source`, `add_audio_source` and
`rename_midi_source`, so it is wrong for audio outright and now collides with
the new `op.editPattern`. **Left alone deliberately**: renaming it touches
eighteen catalogues for a string nobody asked about. It is a real finding and it
is the owner's call.

### 4. ⚠ TWO THINGS THE CDP RUN LEARNED ABOUT THE WINDOW ITSELF

Both cost time on 2026-09-19 and both look exactly like a broken feature:

1. ⛔ **`arrangement-canvas` extends UNDERNEATH the editor panel.** Its
   `boundingBox()` is the full 456px and only the top ~163 are hit-testable;
   below the splitter `elementFromPoint` answers `editor-empty`. At the default
   window size **only the two AUDIO rows of the four-track template are
   reachable**, so a double-click aimed at Drums by arithmetic lands on nothing
   and reports no error. Close the editor panel first.
2. ⚠ **The window runs at 150% OS scaling.** A right-click placed by arithmetic
   landed ~5 CSS px outside a clip's left edge and opened nothing. ▶ Trap 22 in
   miniature: **scan for the element, do not compute where it is.**

---
### 5. ✅ THE RC IS CLOSED OUT — and here is exactly how far that goes

▶ The owner's sequence was `ci:local` green → `ci:linux` green → commit and push
with `[skip ci]`, then a signed release build. **All of it is done.**

| | |
|---|---|
| `ci:local` | ✅ 23 / 0 · 1118.3s |
| `ci:linux` | ✅ 23 / 0 · 1083.3s · peak 3.74 GiB of 7g |
| `cargo deny` | ✅ advisories, bans, licenses, sources ok |
| `parity` | ✅ `libm` 128/128 — first run since 2026-09-05 |
| Shipped app, CDP | ✅ 17/17 (rack + placement) and 15/15 (chooser) |
| Commit + push | ✅ `e20d1b3` on `origin/rc/1.0.0` |
| Release build | ✅ signed NSIS + `.sig`, local only |

⛔⛔ **AND YET NOTHING HAS BEEN PROVEN ON GITHUB.** Actions are
`disabled_manually`; every figure above is a self-hosted local runner. The
runner says so itself in its footer: *"that is step 7, not step 11."*

**What is genuinely left:**

1. ⛔ **`rc/1.0.0` → `main`.** PR **#18** was opened and closed on 2026-09-19 at
   the owner's instruction; reopening it is a click. ⚠ GitHub called it
   **`MERGEABLE`**, contradicting the catch-22 recorded in §0 below — re-check
   which is true before planning around either.
2. ⛔ **Re-enabling Actions is not free while a PR is open.** `ci.yml`'s
   `pull_request:` trigger is **unqualified**, so enabling with #18 reopened
   starts a full run immediately. Close or draft first. ⚠ The macOS job carries
   a second guard (`workflow_dispatch && inputs.macos`) and cannot be started by
   a PR at all.
3. ⚠ **The MSI is gone until `1.0.0` final, deliberately.** See below.
4. ⚠ **Nothing is published.** `docs/download.html` still reads *"There is
   nothing to download yet, and that is on purpose"*, and `release:upload` has
   not been run. Owner's instruction, 2026-09-19.

### 5A. ⛔⛔ `1.0.0-rc` COULD NOT BUILD AN INSTALLER, AND THE FAILURE IS SILENT-ISH

⚠ Tauri refuses a **non-numeric pre-release identifier** for the `msi` target:
*"optional pre-release identifier in app version must be numeric-only and cannot
be greater than 65535"*. `rc` is not numeric.

⛔ **`msi` is FIRST in `bundle.targets`, so the whole bundling step aborts before
`nsis` is attempted** — a release build of the release candidate produced **no
installer whatsoever**, after a four-minute compile that had already succeeded.

▶ First time this repository was asked for an installer at a suffixed version:
every MSI on disk is `0.1.0`, `0.3.0`, `0.4.0` or `0.5.5`.

▶ **Fix, owner's decision 2026-09-19:** `src-tauri/tauri.updater.conf.json` pins
`targets` to `["nsis"]`. Taken over renumbering the version, because the scheme
(`v1.0.0RC`, `v2.0.0b`) is deliberate and **MSI returns by itself at `1.0.0`
final** when the suffix goes away. ⛔ **Do not "restore" MSI** — it will not fail
visibly, it will take the NSIS build down with it. The reasoning is in
`scripts/release-local.mjs`'s header.

⚠ **What it costs:** the MSI is the only artifact carrying both sidecars **by
name** — the NSIS payload is compressed, so a name search finds nothing in it at
all. That verification path is unavailable until final.

### 5B. ⛔ A CONTROL CHARACTER WAS ON THE PUBLIC SITE, AND EVERY GATE PASSED IT

⚠ `CHANGELOG.md` carried a raw **U+0007**, already propagated into
`docs/changelog.html`, which GitHub Pages serves. The corrupted line was the
entry describing the `_up_` installer-path trap: a generator wrote `\assets`,
`\a` was taken as BEL and ate the backslash and the `a`. **An entry documenting
a path-escaping bug, destroyed by a path-escaping bug** — trap 38 in the wild.

⛔ **It survived markdown lint, the docs checker and BOTH CI legs for one
reason: a control character is valid UTF-8.** Nothing that validates encoding
will ever object.

▶ **Sweep generated and published artifacts for
`[\x00-\x08\x0B\x0C\x0E-\x1F\x7F]` and U+FFFD**, not just source. Fixed and
the site regenerated; zero control characters under `docs/` as of 2026-09-19.

⚠ Found only because the *Freally MIDI Master* session reported an octal escape
mangling a codepoint on its side. ▶ **Its rule is the better one and is worth
adopting: do not put a backslash in a generated literal at all** — build it with
`chr(92)`, or choose a construction that needs no escape.


### 6. ⚠ THINGS THAT ARE THE OWNER'S, NOT A SESSION'S

- **`CHANGELOG.md`'s `[Unreleased]` must become `## [1.0.0-rc]` at tag time.**
  ⛔ `release.yml` extracts the body by that exact heading and will publish an
  empty release note otherwise.
- **Delete the `writes` preferences migration at v1.0.0.** It is marked
  `DELETE THIS AT v1.0.0` in `src/state/preferences.ts` with the test that
  proves it runs.
- **The four owner-only items** in *WHAT IS OPEN* §0 below — signing-key backup,
  `gh secret set`, enabling Actions, re-labelling the runner — ⚠ **still
  unverified as of 2026-09-17**; that section was written 2026-09-11 and nothing
  since has re-checked them.

---

### 7. ⚠ WHAT THE SYNTH RE-IMPORT LEFT BEHIND — done, but know this

✅ **Complete.** `synth/src` is byte-identical to `Freally MIDI Master` at
**`ff99972c`**, and all **1,648** baked one-shots are byte-identical to the
pre-import bake across both imports. The EQ that came with it is flat by default
and bypassed outright when flat.

⛔ **The fork gate reads the sibling's LIVE WORKING TREE, and that bit.** On
2026-09-17 `ci:local` went green at 23/0 and **stopped being true minutes later**
because the other session pushed to `synth/` while `cargo test` was running —
with nothing in this repository having moved. ▶ **A red gate announces itself; a
silently-stale green does not.** Worth raising as a design question: a gate whose
answer is not a property of this repository alone cannot give a verdict with a
shelf life.

⚠ **The other session has frozen `synth/` until this tree is committed.** Tell it
when the commit lands so it can move again — it is reachable by cross-session
message and has been holding since 2026-09-17.

⚠ **Two test files now assert one contract from two repositories.**
`synth/tests/the_tone_control.rs` here and `tone_control.rs` there. Only `src` is
gated between them, so **nothing will report it when they disagree.** The other
session's suggestion, recorded rather than acted on: if the contract matters in
both places it wants to live *inside* `synth/`, where the byte gate covers it for
free. Two files agreeing by discipline is the same shape as the two headers that
both went stale.

---

## ⛔ HISTORY — EARLIER SESSIONS, NEWEST FIRST

⚠ Everything below was true when it was written and carries its own date. Where
it conflicts with *RESUME HERE* above, the newer section wins.

### ⛔⛔ WHAT CHANGED ON 2026-09-11 — Phase 11, and three things that were shipping

1. ⛔ **`ReportDialog.tsx`'s *Open a pre-filled GitHub issue* pointed at the
   repository's PREVIOUS OWNER.** Every producer who pressed it got a 404 —
   a bug report written, formatted, and thrown away at the last step, by the one
   path the entire crash reporter exists to reach. `wavelyne-host`'s CLAP
   `HostInfo` introduced Wavelyne to every plugin with the same dead address.
2. ⛔ **`settings.privacy` and EULA § 5 both claimed *"no automatic connections
   of any kind"***, in eighteen languages, which an opt-in launch check makes
   false. Both now say *no connection you did not ask for* and name the three.
3. ⛔ **`registry.rs`'s `build()` lost its doc comment in `31dda7d`**, which is a
   `-D warnings` failure. ⚠ That commit never had `ci:local` run over it — the
   2026-09-10 handoff says so in its own first item.

⚠ **And two gates were not gates.** `vitest.config.ts` collected `src/**` only,
so a test beside a script was green by never running; and the version ladder was
missing `v0.4.5` from **both** the public and the private table, for a phase
built on 2026-09-04.

### ⛔ Where the phases actually stand

| Phase | State |
|---|---|
| 8 · writing tools · `v0.4.0` | ✅ Built and tagged |
| 8.5 · web go/no-go · `v0.4.5` | ✅ Built (`f20f1f1`) — the drop, the faces, the groups, WASAPI exclusive |
| 9 · the room · `v0.5.0` | ✅ **Every task `[x]`** — TASK-099 … 107 and 106A/B/C/D. ⛔ **TASK-108, Phase Gate 9, is `[~]`** |
| 9.5 · the room, live · `v0.5.5` | ⛔ **Nothing built. Deferred by the owner.** The plan is on disk — see below |
| 10 · identity · `v0.6.0` | ◑ **Seven of eight.** 118, 119, 121, 122, 123, 124, 125 are `[x]`; ⛔ **TASK-120 is `[ ]`** and TASK-126, Phase Gate 10, is `[ ]` |
| 11 · freeze, updater, docs, beta · `v1.0.0b` | ◑ **Built 2026-09-11.** TASK-127 … 136 are `[x]` except TASK-135, which is `[◐]`. ⛔ **REL-1.0.0b and TASK-137 are BLOCKED ON THE OWNER** — see § 0 below |

⚠ **"Phase 10's definition of done" was run as a review pass** — `/simplify`,
then `/code-review` and `/security-review` — **not as TASK-126.** The formal
phase gate, its eleven steps and the `v0.6.0` tag are all still owed.

---

## ⛔⛔ WHAT IS OPEN, IN THE ORDER IT IS WORTH DOING

⚠ **Written 2026-09-11. `RESUME HERE` above sets the current order** — the
owner put the Pattern Rack and live-reference placement first on 2026-09-17.
This list is still the right backlog for everything not named there, but its
numbering is no longer the running order, and §0 has not been re-verified since
it was written.

### 0. ⛔⛔ FOUR THINGS ONLY THE OWNER CAN DO, AND THE BETA WAITS ON ALL FOUR

⚠ **Added 2026-09-11 with Phase 11.** Everything else in Phase 11 is built; the
release cannot run until these exist, and `release.yml` fails loudly on the first
two rather than publishing something broken.

1. ⛔⛔ **BACK UP THE UPDATER SIGNING KEY.** It was generated on 2026-09-11 and it
   exists on **one machine**, at `packaging/secrets/wavelyne-updater.key`
   (gitignored three separate ways). **If it is lost, no installation already in
   the world can ever be updated again** — the public key is compiled into every
   copy. ▶ `packaging/README.md` is the full version, including the rotation
   procedure, which has to be started *before* it is needed.
2. **`gh secret set TAURI_SIGNING_PRIVATE_KEY < packaging/secrets/wavelyne-updater.key`**
3. **Enable Actions.** Still `disabled_manually`.
   ⚠ `ci.yml` also has `tags: ['v*']`; enabling *that* one means a tag push runs
   the full sweep, macOS included.
4. **Re-label the self-hosted Windows runner `ronin` → `wavelyne`.**
   ⛔ A `runs-on` nobody matches **queues for ever rather than failing**, so this
   presents as a hang and not an error.

⚠ **And one thing worth knowing before a tester asks:** the beta's *automatic*
update path genuinely will not work. `releases/latest/download/latest.json` does
not resolve to a **pre-release**, so an installed beta cannot reach the endpoint
until the first non-pre-release exists. `verify-downloads.yml` says exactly that
rather than failing over it, and TASK-154 is where it changes.

### 1. ⛔ TASK-120 — the last unbuilt task in Phase 10, and it was re-specified today

▶ **Session Timelapse.** The owner answered Q5 on 2026-09-09 and the answer
**voids the capture loop entirely**:

- ⛔⛔ **There is no capture loop.** The timelapse is **derived from the operation
  log at export time** — `rewind::replay_to` plus `Operation::timestamp` already
  make every past moment reconstructible. **0 % CPU instead of 1 %**, no worker,
  no per-frame IPC, no scratch files — and it works for a session nobody thought
  to record, which is § F-25's own worst case.
- ⛔ **The titlebar toggle and the recording dot are VOID**, along with § F-25's
  *"off by default"*, *"a dot shows it is running"*, *"never more than 1 % CPU"*
  and *"never leave capture running silently"*. All four describe a mechanism
  that no longer exists. **`timelapse_cost.rs` is not the gate to build** — what
  must be measured is the cost and correctness of the **replay** over a long log.
- ✅ **The container is an APNG, written in Rust.** The `png` crate is already in
  `Cargo.lock` and already in `THIRD-PARTY-NOTICES.md`: no new dependency, no
  licence review, no credits regeneration. ⛔ **Say plainly in the export dialog
  that an APNG is not a video** — it cannot go to YouTube or TikTok, and that is
  most of why the feature exists.
- ⛔ **Two of the six chapter sources are DROPPED, not stubbed** — *"the first
  export"* (see § 2 below) and *"the start of a Kumite battle"* (TASK-114 is
  unbuilt, there is no `kumite` module). ▶ Leave them as a **compile error
  waiting in the chapter-cause enum**, not a TODO: adding one later must not
  compile until its derivation, its translation key and all eighteen catalogues
  are updated.

### 2. ⛔⛔ TASK-097/097A — `bounce::stems` STILL has no production caller

⚠ **Half of this closed on 2026-09-09 and the old handoff has not caught up.**
Verified today:

| Symbol | Reached from the page? |
|---|---|
| `bounce::render` | ✅ **YES, now** — `companion.rs:295` |
| `wavelyne_audio::export::write` | ✅ **YES, now** — `companion.rs:436` |
| `export_companion` command | ✅ registered at `main.rs:8238`, invoked at `src/state/project.ts:227`, and `FileMenu` has the item |
| **`bounce::stems`** | ⛔ **NO.** Only comments and tests name it |
| **`absorbBouncing`** (`src/state/exporting.ts:42`) | ⛔ **ZERO callers anywhere** |
| `ExportDialog.tsx`, which TASK-097A names | ⛔ **does not exist** |

▶ TASK-125 built the door for the *companion* export. **The MixSir stem delivery
still has none**, and `absorbBouncing` is a live instance of the signature
defect sitting in the front end. ⚠ The mute-before-solo defect is inside the
`stems` path.
✅ **Closed 2026-11-04 by TASK-437** (`v0.16.0`) — this paragraph is the
September record. The stem delivery's door is `phone_pair` (`src-tauri/src/phone.rs`,
registered in `main.rs`, called from `src/phone/api.ts`), which renders the mix
and a stem per track with clips through `bounce::stems_hosted` (your plugins
included) for the phone.

### 3. ⛔ The room transport handles NO ICE state transitions

Verified today: `src/lib/room/peer.ts` adds exactly one listener,
`icegatheringstatechange` (line 164), used to know when the offer is complete.
**Nothing anywhere in `src/` listens to `iceconnectionstatechange` or
`connectionstatechange`** — so there is no dead-peer detection at all.

⛔⛔ **BUILD THE REPORTING — Open / Wobbling / Down — NOT A RE-DIAL.** The
*Freally MIDI Master* session confirmed that fixing the reporting removes the
need for the re-dial, and a re-dial built first is a mechanism that fights the
one that should have existed.

### 4. ⛔ OWNER'S CALL — the session card's room-code toggle

§ F-31 sanctions a room code on the card. **Wavelyne's room code cannot go on one.**
It is the deflated SDP offer — kilobytes, carrying the host's public IP, as
`wavelyne_link::code` states in its own header.

⚠ **Shipped behaviour now:** an oversized code is not drawn, the toggle is
disabled with an inline reason (`sessionCard.codeTooLong`), and the warning says
what the code actually carries, in all eighteen catalogues. ⛔ Since every code
this build can mint is far past the bound, **the toggle is permanently disabled
in practice.**

▶ Options: **(a)** leave it, present and honest about why it cannot be used;
**(b)** drop it from § F-31; **(c)** give the room a **short identifier** the
sidecar exchanges for an offer — the only one that delivers what § F-31 wanted,
and a Phase 9.5 transport question.

### 5. ⚠ The companion export decodes every stream once per track

`companion::export` calls `bounce::render` per track; each calls
`Playback::plan`, which — verified today at `playback.rs:538` — loops over **all**
`self.streams` with no solo or mute filter. A 32-track export does 32×32 track
passes; the disk read is squared in the track count.

▶ The fix is a filter in `Playback::plan`: a soloed render needs only the soloed
track's stream, because every other channel is muted in the graph and
contributes nothing, so the output is identical. ⛔ Not done at the review
because `Playback::plan` is live playback code, outside the reviewed diff.

### 6. ⛔ Phase 9.5 — DEFERRED, and the plan is ON DISK

▶ **`docs/phase-9-5-implementation-plan.md`** — 2 300 lines, gitignored, written
from a recon pass. ⛔ **Do NOT scout it again**; read it. ⚠ **Five of its tasks
are not in the roadmap**, so `product-roadmap.md` alone under-counts the phase.

⛔⛔ **THE MEDIA ARCHITECTURE IS DECIDED: it is the WEBVIEW's WebRTC, not Rust
codecs.** Owner, 2026-09-09. That voids the aec3 work, `nokhwa` and the VP8
encoder wherever an older document still names them. The decision block is at
the top of Phase 9.5 in the roadmap.

### 7. ⛔ Release and CI debt

1. **Actions are `disabled_manually`.** One command turns them on, and it is
   **the owner's switch, not a session's** — it changes what runs on their
   self-hosted runner:

       gh api -X PUT repos/FreallyProducts/freally-ronin/actions/workflows/ci.yml/enable

   ⛔ `ci.yml` has `tags: ['v*']`, which is the **full sweep** including the macOS
   job at ~250 billed minutes. **Do not enable Actions while a `v*` tag push is
   in flight.**
2. **PR `phase-8/writing-tools` → `main`** — 48 commits, no PR open. It will hit
   the same catch-22 #16 and #17 did: the ruleset requires three checks a
   disabled workflow can never report, and `bypass_actors` is empty.
   ✅ PR #17 is **MERGED** (2026-09-03) — an older handoff called it open.
3. **Four missing tags** — `v0.1.0`, `v0.2.0`, `v0.2.5`, `v0.3.0`.
4. **Installer steps 3–6 need a machine that is not this one**: install, launch
   cold, upgrade, uninstall. ⚠ They are also the only thing that can prove the
   **NSIS payload carries both sidecars** — a name search finds nothing in it at
   all, not even `freally-ronin`, because the payload is compressed. The MSI
   carries both **by name**.
5. ⚠ **`wavelyne-mixsir` is built by nothing and shipped by nothing.** It is not in
   `externalBin` (which is `["binaries/wavelyne-hostproc", "binaries/wavelyne-room"]`)
   and no command spawns it. `wavelyne-room` is the worked example of how to close
   this.
   ✅ **Closed 2026-11-04 by TASK-437** (`v0.16.0`) — an older handoff called it
   open. Now `wavelyne-mixsir`: in `externalBin` (`src-tauri/tauri.conf.json`),
   built by `scripts/build-hostproc.mjs`, spawned by `phone_pair` and ended by
   *Stop*, a new pairing, the main window closing or the app quitting.

---

## ⛔⛔ WHAT PHASE 10'S REVIEW PASS FOUND — read this before trusting a meter

`/simplify`, then `/code-review` and `/security-review`. **Three shipped figures
were not measurements of what they named**, and the gates written beside each
were green.

1. ⛔⛔ **The loudness meter read a DISPLAY ring.** `SampleRing::read_latest`
   returns the newest window **however far behind the caller is** — right for a
   spectrum, wrong for anything that integrates. ~15 % of the master never
   reached the meter, and the **true-peak meter could not see a transient** in
   the first 704 samples of every tick. ▶ `read_since` is the lossless read;
   `LoudnessView.complete` says when audio was lost.
   ⚠ **A LUFS assertion cannot gate this** — a steady tone reads the same over
   85 % of itself. A maximum cannot be fooled that way.
2. ⛔⛔ **The masking radar's cell rule was inverted.** Every clean pair shipped
   as a zero; every **unheard** pair was dropped — and an absent cell is drawn as
   clean. ⚠ The test written for exactly that passed, because `cells` was empty.
3. ⛔⛔ **The export folder was built from a RAW project name.** On Windows
   `\\host\share\x` has a prefix and a root, so `join` **discards the folder the
   producer picked** — the export would have opened an SMB session to a machine
   the attacker names and written the stems onto it.
4. ⛔⛔ **A two-form plural falls through to ENGLISH.** ru/uk/pl need `_few` and
   `_many`, ar needs six categories, and i18next does **not** fall back to
   `_other` within a language. ⚠ **The parity gate FORBADE the correct shape.**

⚠⚠ **Three of the worst findings were regressions introduced by `/simplify`
itself**, and every one was invisible to the tests written alongside the change.
▶ **A cleanup pass needs a review pass exactly as a feature does.**

---

## ⛔⛔ THE LINUX RUNNER FOUND A RED THAT WINDOWS STRUCTURALLY CANNOT SEE

▶ **First `ci:linux` of the night, against a tree whose Windows gates had just
gone 20/20 twice.** Two clippy errors in
`crates/wavelyne-audio/tests/the_low_latency_stream_opens.rs`, fixed in `727fdf7`
(both fixes verified in the file today):

1. `unused import: AtomicI32` — its only use is inside a
   `#[cfg(target_os = "windows")]` test. Now `#[cfg(target_os = "windows")]` on
   the import itself, at line 29.
2. `drop(stream)` on `wasapi::LowLatencyStream`, which implements `Drop` **only
   on Windows**. Off Windows it is the uninhabited stub whose `open` never
   answers `Ok`, so the line is unreachable — and clippy type-checks it anyway.
   Now `#[allow(clippy::drop_non_drop)]` at line 219.

⛔ **Neither line can be wrong on Windows**, so no number of Windows runs reports
them. It had been red since TASK-097C wrote it; nothing had run Linux since.
▶ Same shape as `externalBin`. **`npm run ci:all` before any phase gate.**

⚠ **`#[allow]`, not `#[expect]`** for a lint like this — an `#[expect]` is itself
unfulfilled on the platform where the lint never fires, which just moves the red.

---

---

## ⛔⛔ 2026-09-09, LATE: WHAT DRIVING THE SHIPPED APP FOUND IN TASK-121

▶ **The method paid for itself again, on the same night the handoff was written.**
`ci:local` 20/20, `vitest` 1 383/0 and **153 Playwright specs were all green over
a modal that could not be closed from the keyboard.**

`SessionCard.tsx:79` called `useModalKeys(open, closeSessionCard)` and **threw the
return value away**, so neither the `ref` nor the `onKeyDown` was ever attached:

1. ⛔ `Esc` did nothing, with focus on the card's own Close button.
2. ⛔ Focus never entered the dialog on open.
3. ⛔⛔ `Tab` walked the chrome **behind the scrim** — five presses reached
   `window-close`, one `Enter` from closing the application with a modal up.

⚠ Every other modal binds it (`Settings.tsx:106`, `ReportDialog`, `FileMenu`).
▶ **The contract now lives in one place** — `components/menus/Menu.tsx` — so the
six menus cannot repeat it.

⚠ **And the same component had a layout defect the owner saw immediately:**
`.wavelyne-modal` is `height: min(620px, 100%)`, a shell shaped for Settings, so the
card drew 900×620 around ~500 px of content with `padding: 0` — dead white space,
title flush in the corner, and **Save/Copy/Close as `<button>`s carrying no class
at all**, rendering as bare text. Now `.wavelyne-modal-card`, 680×524.

### ⛔ A GATE I WROTE FOR IT WAS UN-FAILABLE, AND ONLY SABOTAGE FOUND THAT

The Tab-trap test asserted `dialog.contains(document.activeElement)`. ⚠ **With no
handler bound, focus does not move — so it is still inside the dialog, and the
test passed over the exact defect it was written for.** It only went red once it
named where focus must **land** (`expect(document.activeElement).toBe(first)`).

⚠ A second version then failed *with* the fix, because it used a hand-written
`querySelectorAll` that counted the **disabled** room-code checkbox, which
`focusableIn` excludes on purpose. ▶ **A gate and the code must mean the same
thing by a word, or the gate measures the difference between two definitions.**

### ⚠ TRAPS ADDED TONIGHT

- ⛔⛔ **A RUNNING APP LOCKS ITS OWN EXE.** `tauri build` fails with
  *"failed to remove file … `freally-ronin.exe`. Access is denied. (os error 5)"*
  — which reads as a permissions problem and is not one. ▶ **Close the CDP-driven
  app before every rebuild.** It cost a full relink.
- ⚠ **`reuseExistingServer: process.env.CI === undefined`.** A bare
  `npx playwright test` **attaches to whatever is on 4173** instead of starting
  its own. ▶ **Always `CI=1 npx playwright test`** outside `ci:local`.
- ⚠ **A menu moves focus, and the editor gesture set dispatches BY focus.** An
  Edit ▸ Quantize item that asked `document.activeElement` at press time would
  always find the arrangement and never the piano roll — silently wrong for a
  producer working in the roll. `menuFocus.ts` captures the surface **as the menu
  opens**.
- ⚠ **`strip.id` is a number; the master strip is `trackId === null`.** The
  compiler caught the first, and `MixerRack`'s own `order` is the rule for the
  second.

### ✅ WHAT WAS BUILT WITH IT

**A six-menu bar** — File, Edit, View, Track, Transport, Help — centred between
the identity block and the panel buttons, with a drawn rule before the project
name. Owner's request, 2026-09-09.

- ⛔ **Undo/Redo MOVED from File to Edit**, keeping their `canUndo` guard and
  their gesture labels. Copying them would have shipped two disagreeing answers
  to *"can I undo?"*.
- ⛔ **`useSettingsOpen` now owns the section**, so Help ▸ Shortcuts/Credits/About
  opens Settings **at** a page. It was `useState` inside `Settings.tsx` — the same
  defect `useEditorFace` records, from the same direction. ⚠ Typing `SectionEntry.id`
  as the union immediately found **three** sections nobody had named.
- ⚠ `menu.*` and `hints.*Menu` are in all eighteen catalogues. Eleven genuine
  English-jargon collisions (`Transport` in six languages, `Track` in nl/vi) are
  recorded in `SAME_AS_ENGLISH`, not mistranslated.

⚠ **The driver is not repo code.** It lives in the session scratchpad; a root
`.mjs` touching `window` fails ESLint. **45 checks, 0 failures** against the
shipped binary at the end.

---

## ⛔ THE SIGNATURE DEFECT — a mechanism that outlived its only caller

**Seventeen recorded instances** (the count `scripts/check-commands.mjs` carries
in its own header). It is the defect this project ships more often than any
other, and it has appeared at every scale: a function, a gate, a command, a
whole feature, and once — Phase 9 — **an entire phase**, because
`contentFor('room')` had no caller.

✅ **What now guards it:** `npm run check:commands`, gate `commands` in
`ci:local`. Every `#[tauri::command]` must appear in `generate_handler!`, and it
fails in **both** directions. It is a **set comparison, not a substring search**,
which is why it cannot match its own text the way five earlier gates did.
⚠ It has an anti-vacuity floor: fewer than `MIN_COMMANDS` found means the parse
broke, and it fails rather than reporting a clean sweep of nothing.

⛔ **But read what it actually proves.** Its title is *"Every command is
reachable"* and it proves **registration**, not that anything on the page calls
it. The second hop — a registered command nothing invokes, or a front-end
function nothing calls — is still unguarded, and `absorbBouncing` (zero callers)
and `bounce::stems` are live proof.

▶ **The general remedy, which has worked twice: make the TYPE SYSTEM the gate.**
Instance 10 was shipped *while fixing instance 8*, and no test could see it.

---

## ⚠ TRAPS CONFIRMED OR ADDED IN THE LAST TWO SESSIONS

- ⛔⛔ **RECLAIM WSL BEFORE A LINUX RUN.** `vmmemWSL` holds memory it is not
  using and does not give it back: available was **4.18 GB** with commit charge
  at 15.9 of 23.2 GB, and `wsl --shutdown` (no containers running) took it to
  **9.17 GB** in six seconds. Docker restarts its VM lean. Without that, the
  Linux build is a third OOM kill.
  ⚠ Check `docker ps` first — the *Freally MIDI Master* session runs
  `fmm-ci-linux` on this same machine, and its `fmm-lin-01` has an
  `Exited (137)` in its history, which is an OOM kill.
- ⚠⚠ **`vmmemWSL` IS NOT THE CONTAINER, AND CONFUSING THE TWO COSTS AN HOUR.**
  ▶ Re-measured 2026-09-19, and the original figure in this slot was **right**:
  `ci:linux` reports its own peak and it was **3.74 GiB of a 7 GiB cap, headroom
  3.26 GiB, "serial is comfortable"** — in line with the 2.31 / 3.63 GiB already
  recorded here.
  ⛔ **What misled a session that day:** `vmmemWSL` on the *Windows* side read
  **7.4 GB**, with Windows at 829 MB free (5.2 %), and that was read as the
  container pinned at its ceiling. It was not. `vmmemWSL` is the whole WSL2 VM —
  container **plus kernel, plus page cache** — and WSL2 balloons to hold cache and
  returns it lazily. A green run looks alarming from outside and is fine inside.
  ▶ **Measure the thing that has the cap.** The runner prints
  `peak N GiB of 7g · headroom N GiB` in its own footer; trust that. A
  Task-Manager-shaped number from the host answers a different question.
  ⚠ Windows itself was never at risk either: commit charge was 65 % of 32 GB
  with 11 GB spare, and 5 % *free physical* is just what the box looks like when
  something legitimately holds 7 GB — the page file absorbs it.
  ⚠ The real constraint is unchanged and is a **Windows** one: two Rust builds
  on the host do not fit. That is why the legs run serially, not the Linux cap.
- ⛔ **`ci:local` can be OOM-killed on this 16 GB machine.** It was, once, here.
  ⚠ Check `src/bindings/` afterwards — its bindings gate **deletes that directory
  mid-run**, so a kill inside that window leaves the tree broken.
  `CARGO_BUILD_JOBS=2` holds the peak down, and never `git add -A` while it runs.
- ⛔⛔ **AN OUT-OF-MEMORY KILL LOOKS LIKE BROKEN CODE.** Stages that have not
  started yet report `` `npx` is not on PATH `` and `exit 3221225794`.
  `0xC0000142` is *DLL initialisation failed* — Windows could not start the
  process at all. **Neither message says "out of memory".** ⚠ Check free memory
  and `Get-CimInstance Win32_Process -Filter "Name='rustc.exe'"` before believing
  anything else the runner says. ⛔ **Two Rust builds do not fit on this
  machine**; leave the other session's `rustc` processes alone.
- ⛔ **`ci:local`'s `npm audit` gate is `--audit-level=high`**, not `moderate`.
  Two moderate `vitest` advisories are below it and do **not** fail the gate;
  clearing them needs vitest **3.2.7 → 5.0.0**, a major bump that should be its
  own change.
- ⚠ **e2e is port 4173** (`vite preview`), not 1420. And a green from a Playwright
  run in **reuse mode** is not a green — `--strictPort` does not protect you.
- ⛔ A `git checkout <commit> -- <path>` on this tree can flip line endings and
  produce a 657-line diff with **zero content change**. Check before committing.
  ⚠ The fork gates compare **raw bytes**, so CRLF vs LF reports a fork that is
  not there — and it fails only on the dev machine, never on CI.
- ✅ **DISCHARGED 2026-09-06: the review skills no longer read the wrong tree.**
  They used to open on the MAIN checkout with an empty diff and a green result,
  three times in one session. **Fixed by consolidating to one working tree**
  rather than by working around it. ⚠ The lesson survives the fix: *if a review
  comes back clean in one pass, check which tree it read before believing it.*
- ⛔ **Don't do FMM work from a Wavelyne session.** Owner, 2026-09-02. A
  carried-forward handoff item about another product is not a live instruction.

---

## Where the truth lives

| Question | File |
|---|---|
| What am I building, and when? | `docs/product-roadmap.md` — Part I, in order |
| How is this feature actually built? | `docs/build-prompts-guide.md` § F-nn — named on every feature task |
| What are the rules I must not break? | `docs/build-prompts-guide.md` Part C, and the roadmap's charter |
| What does the architecture look like? | `docs/prd.md` |
| Why does the product exist, and what does it look like? | `docs/product-vision.md` |
| What can CI not check? | `Live-To-Do.md`, and `Live-To-Do-Now.md` for what is waiting on the owner right now |
| Where is the project model? | `crates/wavelyne-project/` — start at `src/lib.rs`, which names the three decisions that cannot be retrofitted |
| How does an edit reach the model? | `ops::` builds a gesture → `Project::commit` stamps and applies it → `OperationLog` keeps it. ⛔ There is no other path, and `tests/every_mutation_is_an_op.rs` proves it |
| What is public? | `README.md`, `docs/*.html`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE`, `EULA.md` — and **nothing else in `docs/`** |

---

## TRAPS — things that have already cost this family of projects real time

Each is inherited from Freally Wavelyne, Freally MIDI Master, Freally Teleprompt or
Freally File Manager. **None is hypothetical.**

1. **A test that has never been red has never been tested.** Freally MIDI Master
   shipped five silent-pass tests. Break the code every new gate guards, watch it
   fail, restore it, watch it pass.
2. **A GPL dependency can arrive transitively at any moment.** `vst3-sys` is
   GPLv3 and is the obvious Rust choice for VST3 hosting. `cargo deny` is what
   catches this; do not weaken it, and do not add an exception.
3. **An untrusted length prefix handed to an allocator is an abort, not an
   error.** Bounds-check before allocating, in all five untrusted parsers.
4. **`.gitignore` protects a file only from the moment the pattern exists.** If a
   private document is ever committed, adding the pattern later does nothing —
   the history is public forever.
5. **`git commit` on an ignored file says "nothing to commit"**, which reads as
   "already committed" and means the opposite.
6. **Positioned siblings paint over static ones.** An element beside something
   `position: absolute; inset: 0` needs positioning of its own or it is invisible.
7. **A generic font family must come last in a stack.** Anything after one is
   unreachable.
8. ⛔ **A feature can be fully built, fully unit-tested, and not work AT ALL.**
   Phase Gate 2 found three: recording never ran (the callback passed no tap),
   every track meter was dead (the seam assigned a slot only to the master), and
   no meter could move in a packaged build (the snapshot is a different origin
   and carried no CORS header — **CSP is not CORS**, and `vite dev` skips the
   backend entirely). **The tests covered the pieces and never the seam.** Grep
   the production call site for a `None`, a hard-coded index, or a constant that
   should be a variable.
9. ⛔ **Review the FIXES, not just the bugs.** A second review scoped to the fix
   commit found six more defects — including a saturating-arithmetic fix that
   missed the loop's own increment and turned a panic into an **infinite loop in
   the audio callback**. Fixes written under review pressure are where the next
   defect hides. ⚠ Phase 10 proved the same for `/simplify`.
10. **A parameter nobody reads is decorative and nobody can tell by looking.**
    Freally MIDI Master shipped authored-but-unread dataset keys three times. The
    fix is the `READ_KEYS` gate, not vigilance.
11. **String vocabularies are silently droppable.** A typo in a scale name, a
    lane name or a roman numeral costs that feature in total silence. Every
    string vocabulary needs a test that walks the shipped data.
12. **A meter through a JSON IPC channel lies under load.** Meters read a
    shared-memory ring. ⚠ And see trap 31 — the ring you read matters too.
13. **Two copies of a document drift; one does not.** THE DEFINITION OF DONE, the
    version ladder and the token values each exist exactly once.
14. **The public ladder and the private roadmap must move together**, or the site
    describes a build that no longer exists.
15. ⛔ **A gate that selects nothing must never look like a pass.** Phase 0
    shipped a runner where `--only=<typo>` ran zero gates, printed
    *"✅ ci:local is green"* and exited 0 — while three CI jobs selected their
    share by hard-coded id. An empty selection is a failure, everywhere.
16. ⛔ **`AND` is not `OR` in a licence expression.** `MIT AND GPL-3.0` means both
    apply. The licence gate split on both operators and passed on the first
    allowed term, defeating the entire copyleft denial with one conjunction —
    and conjunctions were already in the graph.
17. ⚠ **A gate can be un-failable for a reason that has nothing to do with what
    it checks.** The locale sweep's "did this render in English?" assertion
    compared text that included the theme toggle's own label, so it was really
    comparing two theme states. It was green, it looked right, and it could not
    fail. **Sabotage is the only thing that finds this.**
18. ⛔ **An operation is ONE gesture, so an edit inside it may depend on the one
    before it.** Phase 3's `apply` validated every edit against the project as it
    stood *before* the operation, so *Make unique* — which adds a forked pattern
    and then points a clip at it — was refused as a dangling reference. ⚠ Both
    halves' unit tests passed. Only a test that asked *"what would a producer
    see"* found it. `Staged` is the fix, and it does not weaken all-or-nothing.
19. ⛔ **Opening a thing must not destroy the thing you were about to offer.**
    `Session::adopt` reset the journal, so opening a project after a crash threw
    away the recovery it was one line from presenting. ⚠ On Windows, drop the
    file handle **before** removing the file, or the delete fails silently and
    the same journal is offered for ever.
20. ⚠ **`#[serde(rename_all)]` renames enum VARIANTS, not a struct variant's
    FIELDS.** `rename_all_fields` is the second half. Without it Ronin's wire
    format sent `source_id` where the protocol says `sourceId`, and **a
    round-trip test cannot see it** — Rust wrote and read the same wrong name.
    Assert the literal text of anything that crosses a wire.
21. ⚠ **Scaffolding a producer did not do must not be undoable.** A new session
    offered *Undo Add track* four times before anybody had touched anything, so
    `Ctrl+Z` on a fresh project deleted a template's track. The fix used a
    mechanism already in the tree — undo is per author, so the template authors
    as `AuthorId::nil()` — rather than a new flag.
22. ⚠ **Measure DPI-aware before believing a layout is broken.** A DPI-unaware
    process gets virtualised window coordinates, so a correct 1440×900 window on
    a 150 % display measures as garbage and the app looks broken. The obvious
    "fix" would have damaged a layout that was already right.
23. ⛔ **A generated binding can be a type that is wrong at runtime.** ts-rs maps
    a Rust `u64` to `bigint`; Tauri's IPC is **JSON**, so a `u64` arrives as a
    JavaScript `number`. Fifty-six fields said `bigint` across three phases and
    not one had ever been added to anything — Phase 4 was the first code to try.
    ⚠ Fixed with `#[ts(type = "number")]` at the field, and
    `scripts/check-bindings.mjs` now **fails on any `bigint`**. What makes
    `number` safe is a *bound* — ticks are capped by the two-hour ceiling.
24. ⛔ **A perf gate finds algorithmic bugs that review does not.** TASK-052's
    gate found, on its first run, that `placements_of` walked every clip in the
    project **once per visible clip**: a screenful of a 400 000-clip project took
    **57 seconds**. Both that and `content_end_tick` read like ordinary code and
    both are O(everything). ⚠ Write the gate at the size the requirement names.
25. ⛔ **A rule can stop being true because something else became correct.** The
    status bar's "the pointer always wins" was right while a resting pointer
    usually resolved to nothing. Putting hints on whole regions made a
    **stationary** mouse always answer, so an abandoned pointer silenced the
    keyboard for the rest of the session. ⚠ The failing test was not wrong to
    exist; its *premise* had expired. Change the rule and say why.
26. ⛔ **A canvas cannot use `var(--token)`, so its colours are invisible to the
    token gate.** Write them as `var(--x)` strings and strip the wrapper — see
    `components/arrangement/draw.ts`. **Never** hard-code a hex fallback.
27. ⛔ **Tauri's WebView2 swallows HTML5 drag-and-drop inside the page.**
    `dragDropEnabled` defaults to **true**, and on Windows that hands every drag
    gesture to Tauri's OS file-drop handler before the page sees it — so
    `draggable` + `onDragStart` + `onDrop` is wired, correct, covered by a
    passing Playwright test, and **does nothing in the shipped app**. ⚠ Chromium
    has no Tauri layer under it, which is why the suite stays green. ⛔ Use
    **pointer events** for in-page dragging. Do **not** turn `dragDropEnabled`
    off — that is what receives files dragged in from Explorer, which TASK-049
    needs.
28. ⛔⛔ **A SELECTION CAN REMOVE A BUILD INPUT, NOT JUST A CHECK.**
    `ci:local --only=fmt,clippy` fails with *"resource path
    `binaries/wavelyne-hostproc-…` doesn't exist"*, because `externalBin` makes
    Tauri's build script refuse to build `src-tauri` at all — under a plain
    `cargo clippy`, not only `tauri build` — unless the sidecar is staged for the
    host triple. A **full** run passes because `hostproc` is gate one. ⛔ The same
    defect made PR #16 red on all three operating systems while `ci:local` stayed
    green.
29. ⛔⛔ **AN ENVIRONMENT LEFT BEHIND BY AN EARLIER COMMAND IS NOT THIS RUN.**
    `rsync` was added to the Dockerfile; the image on disk was two hours older;
    the runner asked only whether an image **existed**. It did, so nothing
    rebuilt, and every gate ran in an environment that predated the change.
    ⚠ **Existence is not freshness.** The image now carries a `ronin.recipe`
    label holding a digest of the Dockerfile and `entrypoint.sh`. ▶ **Grep the
    thing that decides whether work is skipped, and ask what it compares.**
30. ⚠ **A pinned tool version in an image can silently test the wrong thing.**
    Chromium is deliberately **not** baked into the Linux CI image: its version
    is decided by `@playwright/test` in `package.json`. ⛔ The general rule:
    **when two places can name a version, only one may be authoritative**, and
    the other must derive it rather than repeat it.
31. ⛔⛔ **A DISPLAY RING IS NOT A MEASUREMENT RING.** `read_latest` returns the
    newest window however far behind the caller is. Right for a spectrum, wrong
    for anything that integrates or takes a maximum. ▶ `read_since` is the
    lossless read, and the view must be able to say it fell behind.
32. ⛔⛔ **A TWO-FORM PLURAL FALLS THROUGH TO ENGLISH.** i18next does **not** fall
    back to `_other` within a language. ru/uk/pl need `_few` and `_many`; ar
    needs six. ⚠ And the parity gate forbade the correct shape, so the gate had
    to change with the catalogues.
33. ⛔ **A path from untrusted text must be sanitised before `join`.** On Windows
    `\\host\share\x` has a prefix and a root, so `join` **discards** the base the
    user picked. A raw project name reached a folder builder and would have
    written an export onto an attacker-named SMB share.
34. ⛔ **A dropped file must be taken IN, not referenced.** A stem dragged from
    another application can live in `%TEMP%`; the clip outlived the file.
35. ⛔ **`../` in `bundle.resources` becomes `_up_`** in the installed layout.
    The dev build is fine and the installed build is silent.
36. ⛔ **A `cfg` naming another crate's feature is always false** — silent
    deletion, not an error. Six guards vanished and a plugin got a null window.
37. ⛔ **`app.emit` reaches NOBODY in this product.** No capabilities are granted.
    Twice in one day a mechanism published into a dead channel.
38. ⛔⛔ **A HEREDOC EATS ONE BACKSLASH LEVEL — EVEN A QUOTED ONE.** `\n` written
    in a generator script becomes a real newline in the generated file.
    ⚠ **`<<'EOF'` does not save you.** A quoted heredoc is supposed to be literal,
    and bash treats it so — but the tool layer above it does not, so `\\a` still
    arrives at Python as `\a` and lands on disk as **BEL**.
    ▶ **THE RULE, and it is stronger than "count the backslashes": do not put
    a backslash in a generated literal at all.** Build it with `chr(92)`, or
    pick a construction that needs no escape. Write the script to a FILE with a
    file tool rather than piping a heredoc, which removes the eating layer.
    ⚠ **Python `\25` is OCTAL, not Unicode** — `content: '\25b8'` in CSS becomes
    `chr(0o25)` + `b8`. The *Freally MIDI Master* session lost a codepoint that
    way on the same day.
    ⛔ **Three separate instances on 2026-09-19**, one of them while writing
    this very note: nine control characters went into `HANDOFF.md`, including a
    BEL from the word `\assets`, in the paragraph explaining how a BEL from the
    word `\assets` reached the public site.
    ⛔ **And NOTHING CATCHES IT: a control character is valid UTF-8.** Markdown
    lint, the docs checker and both CI legs all passed one that was live on
    GitHub Pages. ▶ Sweep for `[\x00-\x08\x0B\x0C\x0E-\x1F\x7F]` and
    U+FFFD over **generated and published** artifacts, not only source. `grep`
    calling a text file "binary" is the cheapest tell there is.

---

## The five things that are hardest here, in order

1. **The audio thread.** Everything about it is a discipline problem, and the
   counting allocator is the only thing that keeps it honest.
2. **VST3 hosting.** A C++ bridge and somebody else's code running near your
   process. ✅ The licence question is settled — the VST 3 SDK is **MIT since
   3.8.0**; read `docs/legal/vst3-sdk.md`, not general knowledge.
3. ~~**The operation log.**~~ ✅ **Built at Phase 3**, and reachable since Phase 4
   — the log existed and nothing in the interface wrote to it, so Undo was
   permanently greyed out and the journal always empty. ⚠ *"The model can do it"
   and "a producer can do it" are two different claims, and only the second one
   ships.*
4. **NAT traversal.** It will work on your network and fail on somebody's.
   ⚠ And see § 3 above: it currently cannot even tell you when it has failed.
5. **Cross-platform verification with one machine.** `npm run ci:all` and
   `Live-To-Do.md` are the whole answer.

---

## Session hygiene

- One phase per branch, one task at a time, in order.
- ⛔ **Drive the phase's own demoable outcome through the SHIPPED UI before
  ticking its gate.** This is the first thing to do at a gate, not the last. It
  is the only question that finds the class: *can the owner do the thing this
  phase promised?*

  **How, concretely.** The window is a real WebView2, so it speaks CDP and
  Playwright can attach to it:

  ```bash
  npx tauri build --no-bundle
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222" \
    ./target/release/freally-ronin.exe &
  ```

  ```js
  const browser = await chromium.connectOverCDP('http://127.0.0.1:9222');
  const page = browser.contexts()[0].pages()
    .find((p) => p.url().includes('tauri.localhost'));
  // ⚠ Never call browser.close() — on a CDP attachment it shuts the real app down.
  ```

  ⛔ **`cargo build --release` is NOT the shipped app.** It bakes in the
  dev-server URL and the window shows *"can't reach this page"* with no dev
  server running. Only `tauri build` bundles the front end — check the CDP
  target's URL says `tauri.localhost` before trusting a run. That mistake handed
  the owner a broken binary mid-session at Phase Gate 4.

  ⚠ The script has to sit in the **repo root** to resolve `@playwright/test`, and
  must be deleted afterwards or ESLint fails on `window` being undefined in a
  root `.mjs`.

  ⛔ **Why it is not optional.** The Playwright suite runs against `vite preview`,
  where `hasBackend()` is false — it can prove a gesture *sends* a command and
  can never prove what the answer *does*. At Phase Gate 4 the suite was 474 unit
  + 131 e2e + 16/16 `ci:local` green while, in the shipped app: Undo was greyed
  out after every mixer edit, `File ▸ Undo` threw a `TypeError`, the menu read a
  literal `Undo {{gesture}}`, the unsaved dot never lit, and no fader drew a
  unity mark. **Five bugs, none visible anywhere else.**

  ⚠ It cannot see everything, and a red line is not proof on its own. **Verify a
  red line by hand before reporting it.**
- Stop at task boundaries with `ci:local` green. ⛔ Never mid-task, never with a
  red gate — the next session cannot tell a deliberate red from a broken tree.
- ⛔ **Validate locally; don't push to test.** `ci:local` runs the same gates, and
  Actions are disabled anyway. Ask before using the 16 GB machine heavily.
- Tick the checkbox **and** write a "Done" block saying what was decided and why.
- ⚠ **Keep every ⛔ and ⚠ note you find.** They encode decisions that were paid
  for once already. Losing one is expensive; keeping one that turned out to be
  obvious costs nothing.
