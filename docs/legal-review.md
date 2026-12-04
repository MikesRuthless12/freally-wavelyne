# Freally Wavelyne — the legal review

The global rule *Always legal, always disclosed, always free* (owner, 2026-11-30) and its *Clean by construction, so no lawyer is ever needed* (2026-12-01). This file holds:
- every feature's verdict (**cleared**, **changed** or **flagged**), with its reason and date;
- the project's history: everything from outside it ever used;
- anything found wrong, with what was done and when.

TASK-1320 fills the feature register before Wavelyne goes public. This file was started on 2026-12-01 with what is already known. Nothing in it is ever softened or deleted.

## The name: Freally Wavelyne

| Date | Check | Result |
|---|---|---|
| 2026-11-30 | USPTO register, through the public mirrors | **OSCIL8** registered 2026-01-20 (Universal International Music B.V., reg. 8105947, class 42, music software services; *OSCILLATE* listed as its pseudo-mark): a likely conflict with the old name *Freally Oscillate*. |
| 2026-12-01 ~00:50 CST | WAVELYNE, by web and mirrors (US, EU, WIPO) | No WAVELYNE mark. Nearest: WAVELYNX (access-control software; pending), WAVELY (HR software), WAVELINE (bodyboards). Unregistered uses: a finance YouTube channel, a web-development studio in Greece. **The owner chose *Freally Wavelyne*.** |
| 2026-12-01 | Mirrors again (Trademarkia, Justia) | No WAVELYNE. WAVELYNX: serial 98096401, filed 2023-07-21, class 42, computer and software services (WAVELYNX Technologies; access control); serial 77449715, abandoned 2009. WAVELY: regs. 5591922 and 6479334, HR services. WAVELINE: reg. 4569405, class 9, wireless radio devices, **cancelled** 2021-02-19. None is in audio or music software. |
| **2026-12-01 13:12 CST** | **USPTO Trademark Search (tmsearch.uspto.gov), the official search, run by the owner** | **Wordmark "Wavelyne": no results.** Live 0 (registered 0, pending 0), dead 0 (cancelled 0, abandoned 0). |

**Verdict: cleared** (2026-12-01). The name is used unregistered; registering it would cost a filing fee, which he does not pay (the rule *Free to make*).

## The history: what was found wrong, and what was done

- **The old name, *Freally Oscillate*** (OSCIL8 conflict, above): renamed everywhere on 2026-12-01.
  - Covered: the code, the app, the docs, the repository (`freally-wavelyne`), the folder, the sites, and **every commit's history**, force-pushed 2026-12-01 with the owner's yes.
  - Also rewritten: `freally-home` and `mikesruthless12.github.io`, on the same day.
  - The old histories are kept as bundles in `Havoc Software\_rewrite-backups\2026-12-01\`.
- **The intro's beat** was made from purchased sample packs, whose terms allow their sounds in his songs, not in software.
  - Removed from the app (the intro is the icon alone, silent) and from **every commit** (`intro.wav`, `music.json`, `levels.json`; 2026-12-01).
  - The hands' melody had been taken from a purchased loop; it was removed with the scene.
  - A new intro will be made from this project's own sounds only.
- **The bundled plugins** (`bundled-plugins.lock`) pin Freally MIDI Master `v1.0.0RC`, whose build carried pack-derived statistics and about 2,350 real artists' names.
  - Wavelyne's release builds ship **without** the bundled plugins until the pins point at cleared builds (TASK-1320; #52).
  - MIDI Master's names became descriptive style names on 2026-12-01 (its `3fc3d07e`).
- **The clean-room denylist** (`data/clean-room-denylist.json`, since 2026-11-12): 631 other companies' product and brand names (a few of them a person's name used as a brand), kept so the gate can refuse them in the UI. It is a guard, not content, but in a public repository it would be a list of other people's names.
  - The owner, 2026-12-04: *"Keep that document in freally-private-docs and ensure that it never goes public, never ever."*
  - Moved the same day: the private copy is in `freally-private-docs\Freally Wavelyne\` (`650a1f2`). The gates read it from there at check time, and say SKIPPED where it is absent. A test fails if any tracked file holds it.
  - ⏳ **Still in this repository's history** (since `2026-11-12`, on 10 branches). Before Wavelyne goes public it leaves the history too: a fresh public history, or a rewrite with a backup bundle first, on the owner's yes.
- **The site said "future versions may be sold"**, against the rule *Free, always*. It now says free forever, with the licence line kept true (published 2026-12-01).
- **The comparison table's "No AI" row** said Wavelyne 1.0 had no machine learning. Corrected 2026-12-01: its own models only (stem separation, TASK-723A), made here from its own material.

## Rules already decided

- **ASIO:** by `v1.0.0`, under the ASIO SDK's GPLv3 option only.
  - Never Steinberg's signed licence.
  - The SDK is fetched by the build and never committed or uploaded.
  - *ASIO* is written as a name, never with a logo (TASK-1201).
- **VST3:** the VST 3 SDK is MIT (since VST 3.8, October 2025).
- **The models (TASK-723A stem separator, TASK-723B vocal chain):**
  - built on Hybrid Transformer Demucs's MIT-licensed **code** only, never its released weights (no confirmed licence; trained on MUSDB18-HQ's research terms and unpublished songs);
  - trained only on this project's renders, the owner's own recordings, and others' only with a signed release;
  - ⛔ never purchased or streamed music, sample packs, sounds bundled with other DAWs, or sample-based bought plugins;
  - Google's Lyria only after its terms are read for that use;
  - every model with a provenance record;
  - the techniques' patent check is still to do (TASK-720).
- **No real person's name** in the product, the site or the repository, not even *"in the style of"* (2026-12-01).

## The feature register

*(TASK-1320 fills this: every feature, cleared / changed / flagged, with its reason and date.)*
