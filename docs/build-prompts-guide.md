# Freally Wavelyne — Build Prompts Guide

**Started again 2026-11-30.** The guide written from 2026-08-24 on was **lost on 2026-11-26**, with the `Havoc Software` folder. Neither Windows' snapshot nor Claude's records hold a copy. This file is rebuilt **only from what survives**: `docs/product-roadmap.md` (its tasks, Done blocks and owner's answers), the PRD, the code and `git log`. **Never by guessing.** A section not yet rebuilt says so, and names where its content can be recovered from.

⛔ **It lives in git now:** committed and pushed with every change (the owner's global rule of 2026-11-30, *"i don't want to lose roadmaps like this or anything else for my apps/projects ever again"*).

---

## Part 1: The rules every prompt is held to

Read these in the roadmap first, in this order. They outrank every section below.

1. **⛔⛔⛔ THE OWNER'S DIRECTION OF 2026-11-30** (roadmap, top):
   - free forever, never an ad, never sold;
   - the licence unchanged until after `v1.0.0`, then GPL-3.0;
   - `v1.0.0`'s bar is the best commercial DAWs (the date moves, never the bar);
   - no AI but the MCP server and the in-house models;
   - never a clone.
2. **⛔⛔⛔ THE MERGE** (2026-10-27): every Freally music app becomes Wavelyne; MIDI Master's generator is the only generator.
3. **⛔⛔ THE FLAGSHIP STANDARD** (2026-10-31): every device as good as the most famous one of its kind, under a name of its own; the in-house models (§ F-47 below).
4. **The charter's six rules:** free; no AI but as narrowed; nothing phones home; permissive dependencies (one GPL exception at the switch, the ASIO SDK); no downloads before `v1.0.0`; both themes, 18 locales, WCAG 2.1 AA.

### The clean-room rule, for every feature (owner, 2026-11-30)

*"never clones of even code/likeness and always, ALWAYS, ALLLWAYS, being fully 100% mine, not even trying to EVER commit copyright issues with any of my apps, i am not trying to even steal ideas"*

- **May match another DAW or plugin:** a **behaviour** (what it lets a producer do, its parameter ranges, how it responds), learned from its public changelog, manual or specification.
- **Never matches:**
  - its code (not even an open-source one's: Ardour, LMMS and the rest are read for behaviour only);
  - its names for views, modes, devices or tools;
  - its art, icons and layout;
  - its text: manual, changelog or help.
- **Each prompt states the behaviour in our own words**, names the reference only as *the reference*, and is built from Wavelyne's own design.
- **Patents and trademarks:** the roadmap's FLAGSHIP STANDARD table (patent checks, *trademarks, not patents*) holds.

### ⛔⛔ Before any task list is worked on: the whole plan checked first (owner, 2026-12-05 night)

*"ensure you check all patents/copyrights/trademarks before you even start the first task on the task list"*;
*"that goes for fleet wide global and repo wide every project"*;
*"no, before you start the entire task list whatsoever, you do a check on the entire task list/build-prompts guide/roadmap etc., then start doing the task list"*;
*"and if it's a feature update, even if it's in memory from the session before, then that needs checked"*;
*"start checking the patents/etc. before you start any coding/tasks on the task list altogether"*;
asked whether a patent licensed royalty-free to every implementer counts: *"Allowed if free to all"*;
*"it can use a background agent to check the docs/code/repo, and then another background agent to check the patents that are in place, then once i okay everything and make my choices, then that goes in the roadmap as my choice and the build-prompts guides if they need to change whatsoever and in the changelog, to ensure nothing is ever infringed upon"*;
*"that includes all repos"*;
*"and that should be a global rule"*

- **Before the first task of any task list is coded,** the whole task list, this guide and the roadmap (every item not yet done) are checked for patents, copyright and trademarks. A feature update counts whatever its source: chat, the session before (memory, handoff, uncommitted work), or the plan. What the register already shows clean passes, said so.
- **How:** one background agent lists what is built and what the plan will build; a second checks the patents in force against it, each near hit's own page read. The findings go to the owner with recommendations, and **nothing is built until he okays them and chooses.**
- **Each choice** goes into the roadmap (his choice, dated, his words), into this guide where it changes a prompt, into `CHANGELOG.md`, and its verdict into `docs/legal-review.md`.
- **Allowed if free to all:** a patent licensed royalty-free, irrevocably, to every implementer (AV1, VP8/VP9, Opus, WebP, AVIF, W3C royalty-free standards, Microsoft's Open Specification Promise, Adobe's PDF licence) may be used, its licence in the register; a paid or negotiated one (H.264, HEVC, AAC, HEIC, RAR …) never.
- **Every prompt here now ends its *Verify* with that check** (patents searched and read, nothing of anyone else's copied, another's mark only as a factual mention), and a prompt a finding changes is rewritten before it is built.
- **The two checks run at the same time, never one after the other**: the docs/code/repo agent and the patent agent start together, and every patent question goes to the owner together once both are back.
- **A new project is checked before it exists** (the owner: *"this should be the standing rule for the entire codebase check for the first check for before a project even starts, and even before the repo is made, to ensure that you have the very first decisions before you even create the project because that could be the whole reason why you cannot even start a project"*): its idea and plan get the same two checks, and his decisions are recorded, before its repository is created.
- **Every finding comes with several workarounds** (the owner: *"you need to also ensure that there are workarounds and offer your recommendation, plus multiple work arounds if they want to choose one of them, in case they only have one good one that is free/cheap (including mysself, but right now i don't have the money, but i might later in life)"*): the recommended one first, then the others, each with what it changes and what it costs (free; a one-time or yearly fee; a licence to negotiate). Free ones first; a paid one is still listed, marked *for later, if money allows*. Where only one is good, say so and why.
- **The workaround record, once he has decided** (the owner: *"ensure that the last new fix patent item is in my documents as task as the recorded decision and why we are holding it in case i ever get a subpoena or something"*; *"i need recorded reasons for my workarounds, what my code will do, does do and how it is different …"*): `docs/legal/decisions-YYYY-MM-DD.md`, linked from `docs/legal-review.md`. **Theirs** first (type, name, number, owner, dates and expiry, status when read, the claim that came near), then **ours** on its own lines (the app and brand, what the code does and will do, what it uses, the code behind it, how it differs, his decision in his words with its date). Every held item is also a roadmap task saying why it is held.
- **Names a user sees are plain words, never another's model number** (the owner's choice that night: *"808"* became *Sub* / *Sub bass*).
- **Checked 2026-12-06/07, before Phases M14.2 and M14.7's first code** (`docs/legal/decisions-2026-12-07.md`): **round robins are one counter for the device**, stepped once per onset instant, never a cycle per note or zone (Fable Sounds US 8,404,958 B2, to 2028-01-17; the built devices changed that night); **no separate list of sections** that moves the arrangement's view (Apple US 8,769,421 B2, to 2030-12-05); design rules **D24–D33** hold in every prompt that reaches them (the stage's motion from the notes only; no consistency score or stroke type from audio; no per-plug-in queues across cores; the radial menu chooses tools only; no pressure rise-and-fall to choose; the cursor ring never sized by travel; no keyswitch reassigning keyswitches; no clip dropped into a section by its marker; no vertical order from tags; no per-note results drawn on notation); another DAW's names for its modes, and a maker's names for its instruments, are said in our own plain words.

### The licence and the drivers (owner, 2026-11-30; checked the same night)

- **GPL-3.0, open source, no later than `v1.0.0`** (corrected 2026-12-01: *"ASIO needs to be by v1.0.0 because i am using GPL 3.0"*). He chose GPL so Wavelyne can ship ASIO in the open. The repository stays private until its audit is clean (the open-source rule).
- **The facts:**
  - **VST3:** the VST 3 SDK has been **MIT** since VST 3.8 (October 2025), so hosting VST3 never needs GPL.
  - **ASIO:** the ASIO SDK has been **dual-licensed** since 2025-10-15: Steinberg's own (no fee, closed source allowed, signed) or **GPLv3**.
  - So: **ASIO by `v1.0.0`, under GPLv3 only (TASK-1201; TASK-547A holds the tag).** ⛔ Never Steinberg's signed licence: nothing is signed with a vendor (the global rule).
  - **Nothing of Steinberg's is uploaded:** the SDK is fetched by the build and never committed, and the denylist refuses it in the tree.
  - **The name only:** *ASIO* written as words; no Steinberg or ASIO logo.
- **No licence can forbid ads or selling;** GPL-3.0 keeps forks open source. Only registered trademarks keep a fork from the name.

---

## Part 2: The sections

### § F-47: The in-house models — the only machine learning in Wavelyne

*Rebuilt 2026-11-30 from the roadmap:*
- THE FLAGSHIP STANDARD's table and its *in-house models* list (owner, 2026-10-31);
- TASK-800 (f) and (q) (2026-11-14);
- Phase M17 (TASK-720–734);
- the owner's answer of 2026-11-30 (*"Keep the in-house models"*).

**The rule** (owner, 2026-10-31: *"allow ML if you can create it only, not using another ML"*): machine learning is allowed **only** for the features listed here, and only when the model is made in this project.
- **Made here, from scratch.** The architecture is written in this repo; the weights start from random. ⛔ No pretrained weights, checkpoint, third-party model or embedding, fine-tune of another's model, or hosted API.
- **Trained on what this project makes:** multitracks Wavelyne renders from MIDI Master's library and from code, with their stems known exactly. ⛔ No outside dataset, recording or scrape, free or not.
- **Trained on the owner's machine**, unless he says otherwise. No rented cloud.
- **Run offline, on the device**, off the audio thread, by one permissively licensed Rust runtime (chosen in M16/M17). Nothing phones home.
- **Proven:** every model file under `models/` with a provenance record (the training code's commit, the data generator's version and seed, the weights' hash). `scripts/check-denylist.mjs` allows that runtime and those files and fails the build on any other ML crate or model file (TASK-721).
- **Honest:** every model-driven feature also has a DSP or rules path, and the docs say which features use a model trained here.

**The features it covers, as the roadmap names them** (the original list was lost; nothing is added here without the owner's word):

| Feature | Where | Note |
|---|---|---|
| Separating a mix into stems (drums, bass, vocals, other; then guitar, piano and keys, the drum kit's pieces) | TASK-720, TASK-723, TASK-851, TASK-887 (M17) | answered 2026-11-14, TASK-800 (f) and (q) |
| What the reference mastering and mixing suites do with models: an assistant that suggests a master or a mix, rebalancing parts inside a mix, vocal clarity | Phase M17 (Wavelyne Master, the repair suite) | THE FLAGSHIP STANDARD's table, 2026-10-31 |
| Notes inside chords (polyphonic note editing): the note finder | **Freally Retake** (moved 2026-10-31; was TASK-706C) | Celemony's patent row, § F-46 |
| A vocal chain suggested from a raw vocal, for the bundled Takelight | TASK-723B (M17) | the owner's word, 2026-12-01; trained on his own voice only |
| A singer for lyrics on notes, only if its DSP falls short | **Freally Retake** (was TASK-766B) | § F-49 |

**Never:** a model that generates music (MIDI Master's rules are the only generator), any outside AI service, or a model in the audio thread.

**Amended 2026-12-01: the stem separator (owner, *"if i can literally code my own by using Demucs, i DEFINITELY want to go that route"*):**
- The separation model may be built on **Hybrid Transformer Demucs's MIT-licensed code**, with its MIT notice kept. That counts as made here: the code is the design, and the weights still start from random.
- ⛔ **Demucs's released weights never enter.** Their licence is unconfirmed, and their training data (MUSDB18-HQ's research terms, plus 800 unpublished songs) is not ours to use.
- **Training data:** the renders above. Also CC0 or CC-BY multitracks, his own recordings and released recordings by others, **only if he says yes at TASK-720**, each licence recorded in `docs/legal-review.md`.
- ⛔ **Never purchased or streamed music**, his own purchases included. A purchase licenses listening, not training a model that is given away, and a finished mix has no stems to learn from.
- **It ships before `v1.0.0`** (TASK-723A; TASK-547A holds the tag).

**Before either model: three tasks** (owner, 2026-12-01): TASK-1201 (ASIO), TASK-810 (loop recording) and TASK-722 (the training-data generator).

**The build prompt for TASK-723B, the vocal-chain model** (after TASK-723A's pipeline exists):
> "Read TASK-723B and this § F-47.
> 1. Write the pair generator: his raw takes through random chains of Wavelyne's and Takelight's own devices, every setting recorded, byte-identical from a seed.
> 2. Write the model that reads a chain's settings back from the sound (parameter estimation), then the one that suggests a chain toward a style named by its sound, trained on his own raw-and-mixed pairs.
> 3. Measure it on held-out takes against his own mixes (spectral and loudness distance, and a blind A/B with him), and against the old album-derived chain before that is retired.
> 4. Ship *Suggest a chain*, every setting editable, offline, with its provenance.
>
> Never a purchased record, never an artist's name."

**The build prompt for TASK-723A** (one session, Phase M17, after TASK-720's answers):
> "Read `docs/product-roadmap.md` TASK-720–723A, TASK-726, TASK-733, TASK-851, TASK-887 and this § F-47.
> 1. Write the training-data generator (TASK-722) and prove it byte-identical from a seed.
> 2. Write the DSP *Quick* mode with its tests, watched failing first.
> 3. Vendor Demucs's MIT code for the architecture, never its weights, and write the training loop: mixed precision, segments and gradient accumulation sized for the RTX 4070 Laptop's 8 GB.
> 4. Train on his machine while he is away, the RAM floor holding, every run logged with its seed and commit.
> 5. Measure SDR per stem on held-out renders, and write the table into the register and the docs.
> 6. Export, and run it in Rust on the fleet's runtime, off the audio thread, inside TASK-733's budget.
> 7. Ship the weights as a release asset with their provenance, and the training code, generator and seed in the repo as their source.
> 8. Wire *Separate to tracks* (TASK-851) and the stem features.
> 9. Record the patent check and the register's verdict.
>
> Report the SDR table and what the data limited, honestly."

### § F-51: Every DAW's changelog — how a study becomes tasks (new, 2026-11-30)

For Phase M14.7 (and how M14.5 was done), owner 2026-11-30: *"just ensure that the roadmap has all the features that i don't have or any bug fixes that i will need"*.

1. **The source:** the vendor's official changelog page or file (`DAW Changelogs - Official Sources.txt`, on the owner's Desktop and in the `Havoc Software` root). It is read, **never copied**: no vendor text in this repository, a commit, code or the site. The owner's own saved copies stay on his Desktop only.
2. **Each entry, two questions:**
   - **A feature:** what can a producer do with it? Write that in our words, as a behaviour.
   - **A fix:** what went wrong, in general terms? (Example: *a plugin that changes its latency while playing leaves the tracks out of time.*) That is a **lesson**.
3. **Check each one against Wavelyne:** `e2e/app/coverage.json`, the PRD, the roadmap (every phase and Part II), and **the code**.
   - **built** → dropped (named in the evidence file);
   - **built but wrong** → a defect task, its test written red first;
   - **planned** → a line added to that task if the reference adds something;
   - **missing** → a new task;
   - **out of charter** (outside AI, a cloud, an account, a subscription, a generator other than MIDI Master's, a scripting language) → the rejection list.
4. **A lesson is checked in the code:** find the place in Wavelyne where the same failure could happen.
   - Already prevented → name the line that prevents it.
   - Not prevented → a hardening task with a test watched failing first.
5. **The evidence:** `private/session-2026-11-30/changelogs/<daw>.md`, in our own words, listing the versions read, the kept ideas with their tasks, the lessons with their verdicts, and the rejections with their reasons. Commit and push each DAW's file when it is done.
6. **A task written from a study** names the behaviour, the reference only as *the reference*, its *Verify* (unit or property tests, its app-leg id in `coverage.json`), and its size (S, M, L).
7. **New only when completely different** (owner, 2026-11-30): a feature that updates one Wavelyne has, built or planned, joins that feature's task; only what is wholly new is a new task.
8. **Every fix is filed under its feature** (owner, 2026-11-30): an entry in the known-bugs register (`private/session-2026-11-30/changelogs/known_bugs.py`) under the task of the feature it touches. It gives:
   - the DAWs and versions that had it, counted over every DAW read;
   - how they fixed it, each way named where they differ;
   - where Wavelyne stands;
   - **the fix in Wavelyne's own stack**, in `known_bugs_how.py`: the crate or component, and the test written first.

   `render_known_bugs.py` writes the *Known bugs from the field* block at the end of each task and `known-bugs.md`. Re-run it after every study, so the counts stay true.

---

## Part 3: The sections still to rebuild

The roadmap cites each section below. **Rebuild one from the task that cites it**: that task's description, its Done block (if it is done), the code it produced and `git log -- <its files>`. Until then, that task's own entry is the spec.

| § | Cited by (roadmap) | Subject, as the citing task names it |
|---|---|---|
| F-01 | TASK-108, TASK-114 | (see TASK-114) |
| F-02 | TASK-112 | (see TASK-112) |
| F-03 | TASK-115 | (see TASK-115) |
| F-04 | TASK-165 | (see TASK-165) |
| F-06 | TASK-108, TASK-113 | (see TASK-113) |
| F-07 | TASK-100, 101, 102, 103C | plugin windows, device faces, device racks |
| F-08 | TASK-168 | (see TASK-168) |
| F-09 | TASK-061 | (see TASK-061) |
| F-10 | TASK-063 | (see TASK-063) |
| F-11 | TASK-099A; Freally Retake's own § F-11 (the seam) | (see TASK-099A) |
| F-12 | TASK-062 | (see TASK-062) |
| F-13 | TASK-060 | (see TASK-060) |
| F-14 | TASK-118, TASK-119 | (see TASK-118) |
| F-16 | TASK-123 | (see TASK-123) |
| F-17 | TASK-124 | (see TASK-124) |
| F-18 | TASK-084 | (see TASK-084) |
| F-19 | TASK-077 | (see TASK-077) |
| F-20 | TASK-083, TASK-126 | (see TASK-083) |
| F-21 | TASK-022 | (see TASK-022) |
| F-22 | TASK-021 | (see TASK-021) |
| F-23 | TASK-181 | (see TASK-181) |
| F-24 | TASK-004 | (see TASK-004) |
| F-25 | TASK-120 | (see TASK-120) |
| F-26 | TASK-172 | the tuner (built as TASK-843) |
| F-27 | TASK-024A | (see TASK-024A) |
| F-28 | TASK-024B, TASK-214 | (see TASK-024B) |
| F-29 | TASK-125 | (see TASK-125) |
| F-30 | TASK-012, TASK-122 | (see TASK-012) |
| F-31 | TASK-121 | (see TASK-121) |
| F-32 | TASK-128, TASK-214 | (see TASK-128) |
| F-33 | TASK-132A | (see TASK-132A) |
| F-34 | TASK-017A, TASK-126 | (see TASK-017A) |
| F-35 | TASK-018A | (see TASK-018A) |
| F-36 | TASK-194 | (see TASK-194) |
| F-37 | TASK-126, TASK-203, TASK-204 | (see TASK-203) |
| F-38 | the MERGE's rules (sounds) | a library sound that needs fixing is fixed in MIDI Master, never here |
| F-39 | THE FLAGSHIP STANDARD; TASK-488, TASK-614 | the rules every flagship task is held to |
| F-40 | TASK-488, TASK-602, TASK-614, M17 | the register of references, counted |
| F-42 | TASK-614 | (see TASK-614) |
| F-46 | THE FLAGSHIP STANDARD; TASK-692, TASK-700 | notes inside chords (now Freally Retake's) |
| F-48 | TASK-614, TASK-749 | the preset gate's provenance rule |
| F-49 | THE FLAGSHIP STANDARD | lyrics on notes and a singer (now Freally Retake's) |
| F-50 | TASK-749 | (see TASK-749) |


---

## Prompt — TASK-DOCS1 and TASK-OLDMAP: the lost docs rebuilt in full, the old roadmaps reconciled (2026-12-03)

```text
You are working on Freally Wavelyne. Read docs/product-roadmap.md › "THEN — 2026-12-03" in full, and Freally File Manager's roadmap › TASK-DOCS1 for the form.
TASK-DOCS1. Rebuild every lost part IN FULL, never a summary, from what survived: the code; GitHub's own history (gh, read only: releases, every branch, PRs, issues, Actions logs); git log and the tags; the changelog and the site's pages; the surviving docs and every private/ session handoff; Claude's records files (*.records-*.md). Each doc's first line says it was rebuilt, from what, and that the original was lost on 2026-11-26. Invent nothing. No real name and no pack name, ever.
  1. Fill every ⟦RECOVERY …⟧ mark: docs/prd.md, product-vision.md, unique-features-approval.md, build-explorer-prompts.md, and the marked private/ notes.
  2. Write docs/build-prompts-guide.md in full: a prompt per part and phase (M0 onward, every rung) with its version and state (done ones as a record: asked, built, commit), the closeout prompt, the future-ladder prompt, session hygiene, troubleshooting; the form of MIDI Master's and Flipcopy's guides.
TASK-OLDMAP. Clone Havoc Software\_rewrite-backups\2026-12-01\freally-oscillate-all-refs-before-wavelyne.bundle into a scratch folder (never over this repo). Read every older docs/product-roadmap.md and docs/build-prompts-guide.md back to the first commit (the Ronin and Oscillate eras), with freally-private-docs/Freally Oscillate/ and the folded-in plans (Backroll, Klaxon, Playmaker; Lowend, Downpour where kept).
  3. Write docs/old-roadmaps-reconciled.md: every old task and prompt as done (its commit), carried (where today's roadmap holds it) or not yet.
  4. Each "not yet" becomes a task in today's roadmap (its rung) or a future task in THE FUTURE LADDER, the old wording quoted. Songbench's and Glowform's are listed as dropped, never revived. The old guide's missing prompts go into the rebuilt guide.
Commit and push [skip ci] after each step (git add -f where .gitignore names a doc); tick the roadmap's boxes naming the commits.
Report: each doc rebuilt (size, sources, what stayed unknown), how many old tasks were done / carried / not yet, and every task added.
```
