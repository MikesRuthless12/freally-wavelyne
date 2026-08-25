# Attribution

Freally Ronin is proprietary and All Rights Reserved. This file records what came
from somewhere else, under what terms, and what still has to be verified.

⛔ **A dependency that is not free of charge, or not permissively licensed, does
not enter this project.** `cargo deny` and `scripts/check-licences.mjs` enforce
that at build time; this file is the human-readable record beside it.
`THIRD-PARTY-NOTICES.md` is generated from the build and is the authoritative
list — do not maintain it by hand.

## Owner-supplied assets

| Asset | Source | Rights |
|---|---|---|
| `images/FreallyRoninSplashScreenLogo.png` | Supplied by Mike Weaver, 2026-08-24 | Owner-supplied. ⚠ **Record its provenance here before `v1.0.0b`** — who made it, under what agreement, and whether it may be used commercially and in marketing |
| The Ronin wordmark and icon set | In-house | Owner |
| The panel glyph set (§ F-34) | In-house, drawn for Ronin | Owner |

## Sibling Freally projects

| Component | From | Terms |
|---|---|---|
| `engine/` + `data/` — the five generators, the dataset, humanize, the MIDI writer | Freally MIDI Master | Owner's own code |
| `synth/` — the wavetable DSP core | Freally Secretarium (HAVOC) | Owner's own code |
| The lyric line/syllable model | Freally Teleprompt | Owner's own code |
| The design tokens and the locale catalogues | Freally MIDI Master | Owner's own code |

## Third-party components — the intended set

Every one of these is free of charge and permissively licensed. The generated
notices file is authoritative; this table is the intent.

| Component | Licence |
|---|---|
| Tauri 2, wry, tao | MIT / Apache-2.0 |
| React, React DOM | MIT |
| Vite, Vitest, TypeScript, ESLint, Prettier | MIT / Apache-2.0 |
| Tailwind CSS | MIT |
| Zustand, i18next, react-i18next | MIT |
| lucide-react | ISC |
| Playwright, @axe-core/playwright | Apache-2.0 / MPL-2.0 |
| serde, serde_json, rmp-serde | MIT / Apache-2.0 |
| cpal, midir | Apache-2.0 / MIT |
| symphonia | MPL-2.0 |
| rubato, rustfft, realfft, hound | MIT / Apache-2.0 |
| midly, rand, rand_chacha, ts-rs | MIT / Apache-2.0 |
| rfd (xdg-portal backend on Linux) | MIT |
| clack / clack-host (CLAP hosting) | MIT |
| Opus | BSD-3 |
| VP8 / libvpx | BSD-3 |
| PeerJS | MIT |
| nokhwa | MIT / Apache-2.0 |

## ⚠ Open licence questions — each blocks the task named

| # | Component | Question | Blocks |
|---|---|---|---|
| Q1 | **Steinberg VST3 SDK** | Read the licence file **inside the SDK** and record verbatim: name, version, date, whether it permits use in a proprietary closed-source product at no charge, and what it requires. ⛔ `vst3-sys` is GPLv3 and is forbidden | TASK-065 → all VST3 hosting |
| Q2 | **Apple AudioUnit SDK** | Terms for hosting AU in a proprietary product | TASK-160 |
| Q3 | **Steinberg ASIO SDK** | Free of charge, but do its redistribution terms allow shipping in a proprietary binary? | TASK-158 |
| Q4 | **MP3 / AAC encoders** | Is there a permissively licensed encoder that qualifies? | TASK-097 |
| Q5 | **Video container writer** | ⛔ FFmpeg is GPL/LGPL and is out. An in-house WebM writer over the VP8 encoder already linked is the intended answer | TASK-120 |

## What is deliberately absent

- ⛔ **No fonts are shipped.** Ronin uses the operating system's own typefaces
  (§ F-24), so there is no font licence anywhere in this project.
- ⛔ **No AI or ML component**, no model file, no inference runtime.
- ⛔ **No GPL or LGPL dependency**, direct or transitive.
- ⛔ **No third-party samples, impulse responses, or preset banks.**
- ⛔ **No analytics, telemetry or crash-reporting SDK.**
