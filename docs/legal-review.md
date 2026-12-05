# Freally Wavelyne — the legal review

The global rule *Always legal, always disclosed, always free* (owner, 2026-11-30) and its *Clean by construction, so no lawyer is ever needed* (2026-12-01). This file holds:
- every feature's verdict (**cleared**, **changed** or **flagged**), with its reason and date;
- the project's history: everything from outside it ever used;
- anything found wrong, with what was done and when.

TASK-1320 fills the feature register before Wavelyne goes public. This file was started on 2026-12-01 with what is already known, and completed on 2026-12-04 (TASK-LEGAL1, the owner's word that day: every repo's register now). Nothing in it is ever softened or deleted.

⛔ **The register below is a gate.** `scripts/check-legal-flags.mjs` reads its table, and `release:local`, `release-linux.mjs`, `release:upload` and the release workflow refuse while any row is **flagged** (`check-legal-flags.test.mjs` pins all four). Claude is not a lawyer: a verdict here is a reasoned finding with its check named, never a promise that nothing could be claimed.

## Where it stands (checked 2026-12-04)

| What | Found | The check |
|---|---|---|
| Visibility | **Private.** | `gh repo view MikesRuthless12/freally-wavelyne --json visibility` |
| Licence at the tip | **AGPL-3.0-only, with a closed-source commercial licence on request**, since 2026-12-04 (*The licence*, below). Until then it was proprietary, source-available, and its text wrongly said the source "is published publicly". | `LICENSE` (the gnu.org text, sha256 `0d96a4ff…`), the manifests |
| GitHub releases | **None at all** (no draft, no published release). | `gh release list -R MikesRuthless12/freally-wavelyne` |
| Actions artifacts | **None** (0 in total, 0 live). | `gh api repos/MikesRuthless12/freally-wavelyne/actions/artifacts` |
| Downloads anywhere | **None.** The docs site says "There are no downloads yet" (site kit `26c6a5b444bc`). | the live site and the kit |
| Free forever, no ads | **Yes**, in the app (`EULA.md`, `README.md`: no tier, no licence key, no purchase), on this branch's docs site since `00207e7e`, and on the live site in all 18 languages (`kit.price`, `footer.licence`). | `git grep` over what a user reads; `curl` of the live pages |
| Paid-plan wording | **None at the tip.** No trial, licence key, subscription, checkout, Polar or price of Wavelyne's own. The only prices are the other products' in the docs site's dated comparison (nominative, sourced). | `git grep` over the locales, the site and the EULA |
| The Report target | `MikesRuthless12/freally-bugs` (public) while this repository is private. Nothing is sent by the app itself. | `src/components/report/ReportDialog.tsx` |
| The clean-room denylist | **Out of the tree** (`72463bb0`); read from `freally-private-docs` at check time; ⏳ still in the history. | `scripts/lib/private-docs.test.mjs` |
| No AI at the tip | **None**: no inference runtime, no model file (the charter gate: 657 crates, 377 npm packages). | `node scripts/check-denylist.mjs` |
| The old name at the tip | **Clean in every word a user reads** except one file extension (the register's row *The old name inside file formats*). The rest are internal format tags and comments. | `git grep -i oscillate` over the tip |

## The name: Freally Wavelyne

| Date | Check | Result |
|---|---|---|
| 2026-11-30 | USPTO register, through the public mirrors | **OSCIL8** registered 2026-01-20 (Universal International Music B.V., reg. 8105947, class 42, music software services; *OSCILLATE* listed as its pseudo-mark): a likely conflict with the old name *Freally Oscillate*. |
| 2026-12-01 ~00:50 CST | WAVELYNE, by web and mirrors (US, EU, WIPO) | No WAVELYNE mark. Nearest: WAVELYNX (access-control software; pending), WAVELY (HR software), WAVELINE (bodyboards). Unregistered uses: a finance YouTube channel, a web-development studio in Greece. **The owner chose *Freally Wavelyne*.** |
| 2026-12-01 | Mirrors again (Trademarkia, Justia) | No WAVELYNE. WAVELYNX: serial 98096401, filed 2023-07-21, class 42, computer and software services (WAVELYNX Technologies; access control); serial 77449715, abandoned 2009. WAVELY: regs. 5591922 and 6479334, HR services. WAVELINE: reg. 4569405, class 9, wireless radio devices, **cancelled** 2021-02-19. None is in audio or music software. |
| **2026-12-01 13:12 CST** | **USPTO Trademark Search (tmsearch.uspto.gov), the official search, run by the owner** | **Wordmark "Wavelyne": no results.** Live 0 (registered 0, pending 0), dead 0 (cancelled 0, abandoned 0). |

**Verdict: cleared** (2026-12-01). The name is used unregistered; registering it would cost a filing fee, which he does not pay (the rule *Free to make*).

## The icon, the Freally "F" and the name *Freally*

Searched from the session on 2026-12-04 at the owner's word, in his Chrome (Claude in Chrome): the application icon (`images/icon-main.png`, and `src-tauri/icons/icon.png` for WIPO); the Freally "F" on its own (Freally Home's `freally-icon.png`, the same F in every Freally icon); and the name *Freally*. ⚠ A search shows what these indexes hold, not every mark or use in the world. No lawyer has looked (the owner, 2026-12-01: no lawyer).

| Date | Check | Result |
|---|---|---|
| 2026-12-04 | **TinEye**, the icon uploaded | **0 matches** among 87.1 billion images. |
| 2026-12-04 | **Google Lens**, the icon uploaded | **No exact matches** ("this could mean the image is unique"). Visual matches: other green "F" logos and piano apps (Flowify, Frontease, FontCraft, Piano Master and others), none a copy, none with the hands on the keys, the puzzle piece or the level bars. |
| 2026-12-04 | **WIPO Global Brand Database**, logo search, the icon uploaded | By concept (all classes): unrelated marks. By composite (colour and shape) and by shape alone, class 9: green-on-black and rounded-square marks, **none like the icon** and none an "F". |
| 2026-12-04 | **TinEye**, the Freally "F" by its public address (`freallyproducts.com/freally-icon.png`) | **0 matches.** |
| 2026-12-04 | **Google Lens**, the Freally "F" | ⚠ **A lookalike, not a copy:** the *exact matches* are one app, **FRAMEFORGE Gaming Optimizer** (Microsoft Store, product 9NTLZ1CN1LH8, by Evelio Valdes; Google's first sighting 2026-09-10): a green italic F in a black rounded square with a green rim. Compared side by side, it is a different drawing: theirs is flat, teal and evenly thick, in one piece; the Freally F is a glossy lime gradient with blade-cut, swept ends, and **its middle arm is cut free of the stem by a slanted notch** (the owner, 2026-12-04, who pointed it out). Visual matches: many green italic F's on black (Footly, Footmex, Forma Veli, FRIQX, FitSlot, a body-scan workout app and others): the style is common, so the F alone is a weak mark for anyone, his included. **His F is older in his own history:** MIDI Master's first icon, the same F above the keys, was committed 2026-07-30 (`03eebcd4`), six weeks before Google's first sighting of FRAMEFORGE's. |
| 2026-12-04 | **WIPO**, logo search, the Freally "F" uploaded | By concept, class 9: unrelated rounded-square marks. By composite, class 9: the top matches are unrelated (*Norte Trafo*, *PRAEMISS*, *KI TURBO*, …); ⚠ the page's pictures could not be captured past the first rows, so this pass was read by name. |
| 2026-12-04 | **WIPO**, brand name **FREALLY** (contains) | **One record:** *FREALLY*, Freally Baked Goods (USA), class 30 (baked goods), application 87021739, **ended 2017-02-21**. Dead, and not software. |
| 2026-12-04 | **WIPO**, names that sound like FREALLY, class 9 | 2,188 phonetic matches, led by *FRAILE* (Spanish marks). The nearest in sound, **FREELY**, exact, class 9: ⚠ **live UK registrations by Everyone TV Limited** (the UK's free-to-air TV streaming service; UK00003905300, 2024-08-16, and UK00004140776, 2025-03-21; classes 9 and 35); a 1998 Italian *FREELY* across every class (PROMOTRADING SRL); the others ended. *Freally* and *Freely* are spelled and said differently, and TV streaming is not music software, but this is the one name worth knowing about. |

**Verdict on the icon: cleared** (2026-12-04): no copy of it was found anywhere searched, and no mark like it. The Freally F is his own and older in his history than its nearest lookalike, which is a different drawing; what keeps a lookalike from mattering is the whole icon and the name *Freally* beside it, never the F alone. The name *Freally*: no live mark; the nearest is the UK's *Freely* (TV streaming), recorded here.

## The history audit (2026-12-04)

Over **every blob reachable from the pushed refs**: origin's 29 branches and the 11 tags, 40 refs, never a local backup ref. That is 938 commits from 2026-08-24 to 2026-12-04 and 27,246 blobs. The 26,033 text blobs were read whole; media and fonts are listed by path. The scripts ran in the session's scratchpad (`history_audit_fast.py`, `audit_detail.py`). They read their word lists at run time (the pack names from the global rules, the former roster from `freally-private-docs`), never write them anywhere, and print only which check matched and where.

| Check | In the history | At the tip | What it means |
|---|---|---|---|
| Private key blocks, minisign/Tauri secret keys, AWS, GitHub, Slack, Google, Stripe and Polar tokens | 0 | 0 | No secret was ever committed. |
| Key files (`.pfx`, `.p12`, `.pem`, `.key`, `id_rsa`, `.env`, `secrets.json`, …) | 0 paths | 0 | None ever. |
| The values in `~/.freally-bugs/*.json` (15 key-like values, never printed) | 1 value, 53 files | the same | The one found is `secrets.json`'s `notify_to`, which is the public product address `freallyproducts@gmail.com` (`LICENSE`, `EULA.md`, the manifests). No key, token or password from those stores is in any commit. |
| Free-mail addresses in files | 7 files | the same 7 | Only the product address, and npm authors' public package metadata in the generated credits. **Neither of the owner's private addresses appears in any file.** |
| Commit identities | his private Gmail (822 commits), an AOL address (97), his GitHub noreply address (16, merges), Claude (1) | n/a | Personal data in commit metadata: *Before Wavelyne goes public*, below. |
| Phone numbers | 0 | 0 | |
| His home folder in a path (`C:\Users\<his user name>`) | 68 files | 66: 60 under `private/`, 3 in `crates/` (a drop test and a room test's fixtures, `drop.rs`), `HANDOFF.md`, `Live-To-Do.md`, one doc | His Windows user name, a form of his name: *Before Wavelyne goes public*. |
| The scrubbed pack names | 0 | 0 | The scrub holds over every pushed ref. |
| Real people's names (MIDI Master's former roster, 6,578 spellings) | **1,813 blobs** | **0** | At the tip, the 30 files the screen matched hold ordinary words only ("high-contrast", "ding-dong", "Zone 2", "too-short", "B G") and two record labels' names. In the history: MIDI Master's style models named after real artists and producers (`data/artists`, `data/producers`: 1,690 blobs), its genres and engine tests, which came in with `454bd32c` (2026-09-02) and left with `8bb01489` the same day. They are reachable now only from the pushed branch `phase-8/generators-and-explorer`. Also 36 earlier versions of the roadmap. *Before Wavelyne goes public*. |
| Media ever committed | 659 paths | 655 | The 271 lesson starts; the 11 synthesized kits (CC0); the 7 interface sounds; 4 of MIDI Master's engine-test snapshots (history only). **No intro audio and no recording from outside is in any pushed ref.** |
| Fonts ever committed | 12 | 12 | Inter and JetBrains Mono on the docs site (OFL-1.1, their licences beside them). |
| Paid wording (trial, licence key, subscription, checkout, Polar, a price of Wavelyne's own) | | 0 | At the tip, only *"no paid tier, no licence key"* statements and the dated prices of other products in the site's comparison. |

## The history: what was found wrong, and what was done

- **Freally MIDI Master's eight crates came into this tree** (2026-12-04, late, the owner's decision that MIDI Master is Wavelyne's stock plugin, built inside it; TASK-1340.9): `engine`, `freally-library`, `synth`, `freally-extract`, `freally-encode`, `freally-match`, `freally-drag`, `freally-window-picture`, as a snapshot of `shared-v35` (the code Wavelyne already built), never MIDI Master's history.
  - **Licence:** at `shared-v35` their manifests said *All Rights Reserved*; here they inherit this workspace's AGPL-3.0-only (the owner's own code, his dual-licence decision of 2026-12-04).
  - **Names taken out before the first commit:** the 12-01 rename had changed the style data and the interface but left real artists' and producers' names in these crates' comments and test fixtures (the roster scan found 90 names in 351 places, the alias scan more), and comments quoted outside sources (two musicians' interviews, a radio profile, a magazine, Wikipedia). Each name became the model's descriptive style name from the private former-names map, each quote was put in plain words, and one test that read the private research volumes (`engine/tests/admission.rs`) was left out. Both scans end clean except ordinary words (*the click*, *too short*, hex digits).
  - **The plugin shell stayed behind:** `freally-drag`'s `webview` feature (the plugin's vendored webview adapter, off in Wavelyne since `shared-v27`) is removed.
  - **The style dataset is NOT in this tree yet.** About 70 of its 435 mode names are real artists, crews, labels, albums or songs, and its models' `sources` and `notes` cite the research. It comes in after the genre fold renames and folds them (TASK-1340.9; MIDI Master's open question 1, below). Until then the 42 test files and 21 unit tests that read it are held out or `#[ignore]`d with that reason.

- **The old name, *Freally Oscillate*** (OSCIL8 conflict, above): renamed everywhere on 2026-12-01.
  - Covered: the code, the app, the docs, the repository (`freally-wavelyne`), the folder, the sites, and **every commit's history**, force-pushed 2026-12-01 with the owner's yes.
  - Also rewritten: `freally-home` and `mikesruthless12.github.io`, on the same day.
  - The old histories are kept as bundles in `Havoc Software\_rewrite-backups\2026-12-01\`.
  - ⚠ **Found 2026-12-04:** the rewrite replaced the name's word forms, not its lower-case technical spellings. Still at the tip: the chain-preset extension `.oscillaterack` (a word a user sees in a file name), the journal's `.oscillatejournal` and its magic `OSCILJ`, and the relay's wire tag `OSCILLATER1`. The register's row says what happens to each.
  - ⚠ **Found 2026-12-04:** the rewrite also changed the text of the updater's signed test payload, so its signature stopped verifying and two tests went red. Signed again with a fresh key that never touched a disk (`9fdd4df2`).
- **The intro's beat** was made from purchased sample packs, whose terms allow their sounds in his songs, not in software.
  - Removed from the app (the intro is the icon alone, silent) and from **every commit** (`intro.wav`, `music.json`, `levels.json`; 2026-12-01).
  - The hands' melody had been taken from a purchased loop; it was removed with the scene.
  - A new intro will be made from this project's own sounds only.
  - ✅ **Checked 2026-12-04:** no `intro.wav` or other intro audio is reachable from any pushed branch or tag (`git log --remotes=origin --tags -- '*intro*.wav'`: nothing; the history audit's media list below).
- **The bundled plugins** (`bundled-plugins.lock`) pin Freally MIDI Master `v1.0.0RC`, whose build carried pack-derived statistics and about 2,350 real artists' names.
  - Wavelyne's release builds ship **without** the bundled plugins until the pins point at cleared builds (TASK-1320; #52).
  - MIDI Master's names became descriptive style names on 2026-12-01 (its `3fc3d07e`).
- **The clean-room denylist** (`data/clean-room-denylist.json`, since 2026-11-12): 631 other companies' product and brand names (a few of them a person's name used as a brand), kept so the gate can refuse them in the UI. It is a guard, not content, but in a public repository it would be a list of other people's names.
  - The owner, 2026-12-04: *"Keep that document in freally-private-docs and ensure that it never goes public, never ever."*
  - Moved the same day: the private copy is in `freally-private-docs\Freally Wavelyne\` (`650a1f2`). The gates read it from there at check time, and say SKIPPED where it is absent. A test fails if any tracked file holds it.
  - ⏳ **Still in this repository's history** (since `2026-11-12`, on 10 branches). Before Wavelyne goes public it leaves the history too: a fresh public history, or a rewrite with a backup bundle first, on the owner's yes.
- **The site said "future versions may be sold"**, against the rule *Free, always*. It now says free forever, with the licence line kept true (published 2026-12-01).
  - ⚠ **Found 2026-12-04:** that change (`1f2a9a0c`) was made on `recovered/integrate-m12-14` only. This branch's site still said "may be sold", and its own docs-site gate still *required* it and refused "free forever". Both fixed on 2026-12-04 (`00207e7e`): the wording in 18 languages, and the gate now holds the current rule.
- **The comparison table's "No AI" row** said Wavelyne 1.0 had no machine learning. Corrected 2026-12-01: its own models only (stem separation, TASK-723A), made here from its own material.
  - ⚠ **Found 2026-12-04:** two other sentences on the live site still say *"No model, no inference, nothing generative"* (the features page) and *"No model, no inference, no 'smart' anything"* (the home page). The features page describes version 1.0, which is planned to carry its own stem-separation model. The register's row *The docs site* holds this. ✅ **Corrected the same day** (the register's row *The docs site*).
- **MIDI Master's Groove MIDI statistics** (CC BY 4.0) are compiled into its `engine` crate, which Wavelyne links, and Wavelyne's notices did not credit them. ⚠ Found and credited 2026-12-04 (`08a9e016`).
- **The 271 lesson starts** shipped without the credits for the CC BY corpora behind their style models (E-GMD, WaivOps, PDMX). ⚠ Found and credited 2026-12-04 (`d37c54e9`).
- **The third-party notices were out of date** from 2026-12-03 (`eb3a3694` linked `freally-window-picture` without regenerating them). Regenerated 2026-12-04 (`08a9e016`).
- **MIDI Master's tuning constants.** On 2026-12-04 MIDI Master's session reported a new finding in its own register. A few tuning numbers in `synth`, `freally-library` and `freally-extract` (hat decay times, a piano's spectral fall and "knock" targets, a ring-length reference, drum-band medians and thresholds) were measured in September 2026 on Ableton Live's bundled library previews and on one-shots from the owner's purchased sample packs. No audio and no sequence was copied, but the rule forbids DAW-bundled sounds and purchased samples in any statistic. Wavelyne links those crates at `shared-v35` (`shared-v28` before the two lines were merged on 2026-12-04, then `shared-v31`, `shared-v34` and `shared-v35` the same evening: one tag for every shared crate, and the first whose MIDI Master plugin names its own library). Flagged below.

## Third-party material (checked 2026-12-04)

- **Dependencies:** 1,045 components, 664 of them shipped (`node scripts/check-licences.mjs`, written to `THIRD-PARTY-NOTICES.md` and `src/assets/credits.generated.json`). `cargo deny` allows only MIT, Apache-2.0 (with or without the LLVM exception), BSD-2/3-Clause, ISC, MPL-2.0, Unicode-3.0, Zlib, CC0-1.0 and the Unlicense (`deny.toml`).
  - Shipped beyond those: CDLA-Permissive-2.0 (`webpki-root-certs`, data) and OFL-1.1 (two fonts inside VexFlow). Build-only: Python-2.0 (`argparse`), CC-BY-4.0 (`caniuse-lite`), BlueOak-1.0.0, MIT-0, 0BSD. Every one of these is compatible with GPL-3.0.
  - **No GPL or LGPL dependency** today. Going GPL-3.0 changes nothing here.
- **The owner's own crates from Freally MIDI Master** (`engine`, `synth`, `freally-library`, `freally-extract`, `freally-drag`, `freally-window-picture`, all at `shared-v35` since the evening of 2026-12-04; `shared-v28` before the merge): `LicenseRef-AllRightsReserved`, his own copyright.
  - ⏳ Before Wavelyne goes public under GPL-3.0, these must carry a GPL-compatible licence too: their source becomes part of a GPL program.
  - What they compile in (MIDI Master's session, checked against `shared-v28` with `git ls-tree` and `git grep`, 2026-12-04; checked again at `shared-v31`, `shared-v34` and `shared-v35` after the merge, the same day: the same three `include_str!` files, unchanged, and no data file and no person's name added; `shared-v34` also carries MIDI Master's own fix that turned real names into descriptive style names, 2026-12-01): only `engine/data/humanize/groove.json` (Groove MIDI Dataset, CC BY 4.0, now credited) and `engine/data/novelty/hooks.hash` (fingerprints of 47 public-domain melodies). The pack-derived style profiles and the pack loops were never compiled into them (removed in MIDI Master's `a43d7fb3`, in `shared-v34` and later). The tuning constants are the flagged row below.
- **Codecs:** `rusty_mp3` (Apache-2.0), `flacenc` (Apache-2.0), `opus-pure` (BSD-3-Clause), `rusty_vorbis` (Apache-2.0) to write; `symphonia` (MPL-2.0) to read, through MIDI Master's extractor: WAV, AIFF, FLAC, ALAC, MP3, Vorbis and ADPCM (AAC taken out on 2026-12-05: its row in the register).
- **Plug-in SDKs:** the VST 3 SDK, MIT (`docs/legal/vst3-sdk.md`, read from its own licence file); CLAP through `clack-host`, MIT OR Apache-2.0. No ASIO, no AudioUnit, no ARA code at the tip (`git grep`, 2026-12-04).
- **Fonts:** no text font ships in the app (it uses the system's). Inside VexFlow: Bravura and Petaluma Script (OFL-1.1, Steinberg's), Roboto Slab (Apache-2.0). On the docs site: Inter and JetBrains Mono (OFL-1.1, their `OFL-*.txt` beside them in `docs/kit/fonts/`).
- **Data:**
  - the CMU Pronouncing Dictionary (BSD-2-Clause, its licence beside it);
  - the AOSP keyboard word list (Apache-2.0) and `word-list` (MIT; its words CC0);
  - the 62 classics, each dated 1917 or earlier and credited (US public domain: published before 1931; every lyricist died before 1955);
  - the passages (scales, a ii–V–I, arpeggios: written in this project's code);
  - the 271 lesson starts (generated by MIDI Master's engine; their corpora credited);
  - the loudness targets (public figures, named nominatively);
  - a list of record labels offered as suggestions for a PDF's credits (company names, nominative and factual).
- **Sounds:** the 407 drum one-shots in 11 kits are synthesized by MIDI Master's `kitgen` from oscillators and noise, CC0, with no recorded material (`kit.json`'s notice). The 7 interface sounds are made by the fleet's own `blender/ui_sfx.py`. **No third-party sample, impulse response or preset bank** (`ATTRIBUTION.md`).
- **Art:** the stage's 16 models and 2 environment maps are made by Freally Handscore's own Blender scripts. The panel glyphs and the wordmark are drawn by arithmetic. **The application icon, the old splash animation and the status mark were generated with ChatGPT** and supplied by the owner (`ATTRIBUTION.md`: usable commercially under OpenAI's terms; copyright is unlikely, and trademark is the protection that applies). The reverse-image and trademark check for resemblance was run on 2026-12-04 (*The icon, the Freally "F" and the name Freally*, above): no copy found.
- **Models:** none at the tip. The planned ones (TASK-723A, 723B) follow *Rules already decided*.
- **Research sources:** the docs and roadmap name other DAWs and plugins, nominatively, as the references the flagship devices are compared against. Their names never reach the UI: the clean-room gate refuses all 631 marks in the 18 catalogues and the docs site (98,356 texts checked, none found).
- **Services and accounts:**
  - GitHub (this private repository; Pages for the docs site; the public `freally-bugs` for reports). Free, no renewal.
  - Google's public STUN servers, the rooms' default address servers. Free and unauthenticated, but with no terms of service. Said to the user since 2026-12-04 (the register's row).
  - The updater asks `github.com/MikesRuthless12/freally-wavelyne/releases/latest/download/latest.json`, this repository's own releases (since 2026-12-04, the owner's word; before that `FreallyProducts`, a GitHub organisation made 2026-09-02 that his account does not show as his, where nothing was ever published). ⚠ The repository is private until its turn to go public, so until then that URL answers 404 and the updater finds nothing.
  - No telemetry, analytics or crash-reporting SDK (the charter gate); no Cloudflare; no server of the owner's.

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

## The register

Every feature of `e2e/app/coverage.json` (657 at 2026-12-04) belongs to a row: its area's row, or a row of its own where it raises a question of its own. The checks are the global rule's: copyright and the clean room, patents, trademarks, its licence and its dependencies', interoperability, data and privacy, platform terms.

| Feature or part | Verdict | Why | Date |
|---|---|---|---|
| **Patents, every feature** | flagged | No free patent search (Google Patents) has been run per technique yet: TASK-720 covers the models only. Most techniques were published before 2005, so any patent on them has expired: the biquad and Linkwitz–Riley filters, Schroeder and feedback-delay-network reverbs, the phase vocoder, PSOLA and WSOLA, Karplus–Strong, YIN, MP3, LUFS (BS.1770). The rest need a search: pYIN, PolyBLEP, landmark fingerprinting (Find Similar), and each M12–M14 flagship device's own technique. Clean path: run the free searches and record each one; drop or replace any technique that is still patented. | 2026-12-04 |
| **MIDI Master's tuning constants in `synth`, `freally-library`, `freally-extract`** (linked at `shared-v35`, `shared-v28` before the merge; coming into this workspace as `crates/midi-master/`, TASK-1340.9) | flagged | Measured on another DAW's bundled library previews and on purchased pack one-shots (MIDI Master's register, 2026-12-04): synth's piano, drum machine and modal voices; freally-library's generator and audition; freally-extract's drums. A few numbers each, no audio copied, but the rule forbids such sources in any statistic. ▶ **The owner's choice, 2026-12-04 late:** re-measured against three references only: **VCSL** (CC0; its Keys and Classic Collection: pianos, bells, tubular bells, mallets, percussion; his words: *"use VCSL's pianos instead of Salamander then"*), **E-GMD** (CC BY 4.0, credited: real drums) and **Freesound, CC0 sounds only** (the drum machine). Dropped: Salamander Grand Piano (its CC-BY 3.0's fit with the GPL could not be confirmed), the Iowa samples (no formal licence) and every "royalty-free" pack. Wavelyne's own renders serve only as a check. ⛔ The reference recordings never enter any repository: only the measured numbers and the credits are committed, pinned by a test (MIDI Master's `scripts/reference-audio.test.mjs`, which comes over with the crates). Open until the re-measured constants are in this tree. | 2026-12-04 |
| **MIDI Master's style data: note-level material from specific records, packs or downloaded MIDI** (its open question 1; Wavelyne ships MIDI Master inside it) | flagged | The style models were researched from named artists' records, and some note-level material came from specific records, packs or downloaded MIDI. ▶ The owner's three steps (2026-12-04): fold the artist styles into named genre styles with no names anywhere; keep the techniques and genre-level facts and replace anything note-level with MIDI Master's own generations; list the sources in the register (domains only: `freally-private-docs`, `Havoc Software/Style-Sources-2026-12-04.md`). Not in this tree until the fold is done (TASK-1340.9). | 2026-12-04 |
| **AAC decoding in `freally-extract`** (symphonia's `aac` feature) | changed (removed) | AAC-LC decoding is a technique the patent row names, and the owner chose (2026-12-04 late) to take it out first rather than search it. **Done 2026-12-05 (the night session):** `"aac"` dropped from symphonia's features in `crates/midi-master/extract/Cargo.toml` (`isomp4` and `alac` kept, so an `.m4a` holding ALAC still opens; one holding AAC is refused as a codec this build has not got), `symphonia-codec-aac` gone from `Cargo.lock`, the notices and credits regenerated, and `decode::tests::no_aac_decoder_is_compiled_in` pins that `symphonia::default::get_codecs()` has no AAC decoder and still has ALAC's. | 2026-12-05 |
| **The old name inside file formats** (`.oscillaterack`, `.oscillatejournal`, `OSCILJ`, `OSCILLATER1`) | flagged | `.oscillaterack` is the extension a producer's chain presets are saved with: the old name, which OSCIL8's mark lists, in a file name a user reads. The journal's extension and magic and the relay's tag are internal: no user reads them, and they are kept so earlier files still open. Clean path: save presets as `.wavelynerack` and still open `.oscillaterack`. | 2026-12-04 |
| **The application icon and the status mark** (generated with ChatGPT) | cleared | Usable commercially (OpenAI's terms assign the output). Whether they resemble an existing mark was searched on 2026-12-04 from the session, in the owner's Chrome: TinEye (0 matches), Google Lens (no exact match; only generic green "F" and piano icons) and WIPO's Global Brand Database (logo search by concept, composite and shape, class 9: nothing like it). The status mark is drawn from the same icon. The Freally "F" inside it has one lookalike, FRAMEFORGE Gaming Optimizer's icon, a different drawing and newer than his F (*The icon, the Freally "F" and the name Freally*, above). The macOS splash (`images/freally-logo-gif.gif`) animates the same F. | 2026-12-04 |
| Rooms: the address servers (`room.stun`, Settings ▸ Collaboration) | changed | Asking Google's public STUN servers tells Google this computer's public address. The setting lets a producer replace them or turn them off, but nothing said whose they were. Now said beside the setting in 18 languages (`collab.stunWhose`, `collaboration.test.tsx`) and in the EULA's section 3, which every user reads at the first start. | 2026-12-04 |
| **The updater** (`shell.updater`) | changed | It asked a GitHub organisation, `FreallyProducts` (made 2026-09-02), that the owner's account does not show as his. ▶ The owner, 2026-12-04: the updaters, like freallyproducts.com's download links, point to GitHub, his AGPL-3.0 side's own releases. So it now asks `MikesRuthless12/freally-wavelyne`'s releases (`tauri.conf.json`, `update.rs`, `build-updater-manifest.mjs`, `verify-downloads.yml`; a test holds the manifest's repository to the app's endpoint). Every update is still checked against the shipped key (`updater_signature.rs`). ⚠ The repository is private until its turn to go public: until then the URL answers 404 and *Check for updates* finds nothing. Going public turns it on, with no change here. | 2026-12-04 |
| The docs site | changed | It says free forever with no paid tier, compares other products nominatively with a dated, sourced table, and says product names are their owners' trademarks. Two sentences promised *"No model, no inference"* for version 1.0, which is planned to carry its own stem-separation model (TASK-723A); the home page's headline said *"No AI."*, and its *"The one connection the application makes"* named only the update check while the features page names four. All corrected on 2026-12-04, in 18 languages: *nothing generative, and no model but its own* (the gate fails on any model or runtime it was not told to admit; today none), the headline's third word *No ads.*, and the connections listed as the features page lists them. Republished on the owner's word (2026-12-04: *"do these for me if you can"*). | 2026-12-04 |
| The bundled plugins (`generate.midi-master`, `copy.flipcopy`, `vocal.takelight`) | held | Not in the installer until their pins point at cleared builds (#52). MIDI Master `v1.0.0RC` carried pack-derived statistics and real names. ▶ **2026-12-04 late, the owner:** MIDI Master stops being a bundled plugin and is built natively inside Wavelyne (TASK-1340.9), its style data only after the genre fold; **Flipcopy retires** (its conversions are already in MIDI Master and `clipconvert.rs`); **Takelight retires** and its GitHub repository is archived (private, read-only, kept as the record). None of Takelight's chains ever comes into Wavelyne: its 69 artist chains were modelled on named artists' records, five of them on an album he bought, and the chain tool is remade from his own raw vocals and stems (TASK-723B). Only Takelight's pitch correction, his own code, is ported as a Wavelyne device. | 2026-12-04 |
| ASIO; the models (TASK-723A, 723B); AudioUnit hosting | held | Not in the tree. Each follows *Rules already decided* when it is built. AudioUnit's SDK terms (`ATTRIBUTION.md` Q2) are read first. | 2026-12-04 |
| The clean-room denylist | changed | Moved to `freally-private-docs` (`72463bb0`); the gates read it there. Out of the history before public. | 2026-12-04 |
| Arrangement, clips, patterns, launch, tracks (`arrange.*`, `clips.*`, `patterns.*`, `launch.*`, `tracks.*`) | cleared | This project's own code; ordinary DAW functions (no one's expression); no other product's name in the UI (the clean-room gate); the producer's own material. Patents: the row above. | 2026-12-04 |
| Editors and audio editing (`editors.*`, `audioedit.*`) | cleared | As above. The piano roll, lanes, fades and the clip editor are this project's own. | 2026-12-04 |
| Recording, Retro Record, listening (`record.*`, `listen.*`) | cleared | Own code. Privacy: audio is kept in this computer's memory and saved only where the producer says. Listening saves no audio (the `listen-private` gate). | 2026-12-04 |
| Mixer, devices, instruments (`mixer.*`, `devices.*`, `instruments.*`, `drums.*`, `kit.*`) | cleared | Own DSP and own names. The 96 flagship devices match references' features under their own names, faces and code, with nothing copied (*THE FLAGSHIP STANDARD*). Every factory preset is made here. The clean-room gate covers the names, labels, choices and presets (the Rust half too). The one-shots are synthesized (CC0). Patents: the row above. The tuning constants: their row. | 2026-12-04 |
| Plugin hosting (`host.*`) | cleared | Interoperability: hosts the producer's own VST 3 and CLAP plugins in a sandbox, through the MIT SDKs. No protection is bypassed. "VST" is written as a name only; no logo. | 2026-12-04 |
| File explorer, import, drag (`explorer.*`, `import.*`, `drag.*`) | cleared | The producer's own files, read in standard formats. The melody check compares against public-domain fingerprints only. Find Similar compares the producer's own files with each other. Patents: the row above (fingerprinting; AAC decoding was taken out, its own row). | 2026-12-04 |
| Export, final check, sheets (`export.*`, `master.*`, `sheets.*`) | cleared | Writes standard formats through permissive encoders. Engraving is VexFlow (MIT) with OFL fonts. *Hear it as* uses its own approximations, named generically. The loudness targets are public figures, named nominatively. | 2026-12-04 |
| Rooms (`room.*`, except the address servers) | cleared | Peer to peer: no server of the owner's, no account. Purchased sample packs stay with their owner; only a take the producer recorded travels (`room.sample-packs`). Kumite and the split sheet are this project's own. | 2026-12-04 |
| MixSir (`mixsir.*`) | cleared | On the local network only, behind a pairing secret. Nothing goes to the internet. | 2026-12-04 |
| Lessons, classics, passages, lyrics (`lessons.*`, `classics.*`, `passages.*`, `lyrics.*`, `score.*`, `live.*`) | cleared | Own courses. The classics are US public domain and credited (each dated 1917 or earlier), and only their chords may be dragged out. The passages are this project's own. The dictionaries are BSD, Apache and MIT/CC0 with their notices. The lesson starts are credited to their CC BY corpora and hold no real name (their 36 distinct text events checked). | 2026-12-04 |
| The stage (`stage.*`) | cleared | Every model and light is the owner's own Blender work (Handscore's scripts). No scan, photo or maker's logo. | 2026-12-04 |
| Shell, layout, settings, performance (`shell.*` except the updater, `layout.*`, `perf.*`) | cleared | Own code. The report is sent by the person, never by the app. Nothing phones home (`shell.no-outbound`). The EULA says free, with no paid tier. The fleet's kits (cursor, plot, EULA, intro) are the owner's own. WebView2 is installed by Microsoft's own bootstrapper (`downloadBootstrapper`), as Microsoft's distribution terms provide. | 2026-12-04 |
| The record-label suggestions (the PDF's credits) | cleared | Company names offered so a producer can name the label releasing their own song: nominative and factual, with no logo and no endorsement claimed. The cleaner alternative, no list at all (the producer types it), is the owner's to choose. | 2026-12-04 |

## The licence: AGPL-3.0-only, with a commercial licence on request (2026-12-04)

- **What changed.** From 2026-12-04 the project's own code is under the GNU Affero General Public License,
  version 3 only (`LICENSE`, the text as gnu.org serves it). Until then it was proprietary, All Rights Reserved; no version of it was ever published for download, so no earlier licence travels with any copy. The author also offers a closed-source
  commercial licence on request (freallyproducts@gmail.com), for anyone who wants to keep their changes
  closed; the app itself stays free for everyone. The owner's words: *"i want to ensure that anyone can
  modify it, but if they do they have to share their code"*; *"if they want my version then they have to
  contact me and buy a license from me"*; *"i am never planning on selling it"*; and for every repository,
  public and private: *"i want all my repos, public and private to adopt this dual-licensing"*.
- **Who can relicense.** Only the copyright holder. Every commit in this repository's history is the owner's
  (under his two author names) or written by Claude at his direction; no outside contribution has been merged.
  Checked 2026-12-04 over every pushed ref: the commits' authors are Mike Weaver (919, under his private Gmail and an AOL address), Mike DoubleYou (16: his own GitHub account, for pull-request merges, committed as GitHub) and Claude (1). Many commits carry a `Co-Authored-By: Claude` line.
- **Outside contributions.** None accepted without a contributor licence agreement, since the commercial
  licence needs the author to hold the copyright of all of the code (`CONTRIBUTING.md`, said in the README).
  There is no CLA yet, so pull requests are closed unmerged and the change is asked for as an issue.
- **AI-written code (an open question, disclosed).** Much of the code was written by Claude (an AI) at the
  owner's direction. The US Copyright Office's report of 29 January 2025 (*Copyright and Artificial
  Intelligence, Part 2: Copyrightability*) says copyright needs human authorship: purely AI-generated
  material is not protected, prompts alone generally don't make one its author, and a human's creative
  selection, arrangement and changes can be (upheld in *Thaler v. Perlmutter*, D.C. Cir., March 2025). How
  far the owner's own authorship reaches in this repository is unsettled. It bears on how far the AGPL (or
  a commercial licence) can be enforced, not on anyone's right to use the code. So a commercial licence is
  offered *as is*, says the code was written with AI assistance under his direction, and promises no more
  than he holds; his direction and decisions are recorded in the roadmaps, handoffs and commits.
- **Third-party parts** keep their own licences (`THIRD-PARTY-NOTICES.md`, generated from the build); a commercial licence covers the author's own code
  only, and never the Freally names or icons (`TRADEMARKS.md`, AGPL-3.0 § 7(e)). Every dependency's licence
  is one the AGPL-3.0 can include (GPL-3.0 code may be combined with it under § 13 of both). The owner's own shared crates from Freally MIDI Master (`engine`, `synth`, `freally-library`, `freally-extract`, `freally-drag` at `shared-v35`, `freally-window-picture` at `shared-v34`) still say `LicenseRef-AllRightsReserved`: MIDI Master's session switches them to AGPL-3.0-only in its next shared tag, and Wavelyne moves its pins to it. ASIO, when it comes (TASK-1201): the AGPL edition uses the ASIO SDK's GPL-3.0 option, and the owner signs nothing; a closed edition's buyer takes Steinberg's own licence and signs it themselves, or ships without ASIO.
- **Where it is said:** `LICENSE`, the manifests (`AGPL-3.0-only`), the README's top line and its *Licence*
  section, `CONTRIBUTING.md`, `TRADEMARKS.md`, the EULA (its 2026-12-04 text, shown once more), the About page and the docs site's footer in all 18 languages, `THIRD-PARTY-NOTICES.md`'s header, `deny.toml`, and `tauri.conf.json` (the installers show `LICENSE` through its unwrapped copy, `scripts/lib/installer-licence.mjs`), and the changelog.

## Before Wavelyne goes public (the open-source rule's order)

None of these blocks a release; each blocks the switch to public. The owner's permission is given in advance, and the audit summary goes to him first.
1. **The history:** these leave it, by a fresh public history or a rewrite with a backup bundle first:
   - the denylist (since 2026-11-12);
   - real people's names (MIDI Master's old style models, on `phase-8/generators-and-explorer`, and 36 old versions of the roadmap);
   - the personal data below.
2. **Personal data:** commit identities carry his private Gmail address (822 commits) and an AOL address (97). The rest are his GitHub noreply address and Claude's. Neither address is written here. His Windows user name is in 66 files' paths at the tip, 60 of them in `private/`: which of `private/` goes public at all is his choice, file by file.
3. **The licence switch:** ✅ done 2026-12-04, to AGPL-3.0-only with a commercial licence on request (the owner's decision that day; *The licence*, above). MIDI Master's shared crates follow in their next shared tag.
4. **Every flag above** closed.
