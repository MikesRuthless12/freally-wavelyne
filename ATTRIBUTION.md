# Attribution

Freally Wavelyne is proprietary and All Rights Reserved. This file records what came
from somewhere else, under what terms, and what still has to be verified.

⛔ **A dependency that is not free of charge, or not permissively licensed, does
not enter this project.** `cargo deny` and `scripts/check-licences.mjs` enforce
that at build time; this file is the human-readable record beside it.
`THIRD-PARTY-NOTICES.md` is generated from the build and is the authoritative
list — do not maintain it by hand.

## Owner-supplied assets

| Asset | Source | Rights |
|---|---|---|
| `images/FreallyWavelyneSplashScreenLogo.png` | Supplied by Mike Weaver, 2026-08-24 | Owner-supplied. ⚠ **Record its provenance here before `v1.0.0b`** — who made it, under what agreement, and whether it may be used commercially and in marketing |
| `images/icon-source.png` — the application mark | **Generated** by `scripts/generate-icon.mjs` from `src/styles/tokens.css` | Owner. ⛔ Nothing traced, no icon-pack glyph, no font. It is arithmetic over the design tokens, which is why it is a script rather than a binary somebody has to take on trust. ⚠ **Not a crop of the splash** — that artwork is a full-body figure and is unreadable at 16 px |
| The Wavelyne wordmark and the panel icon set | In-house | Owner |

## Sibling Freally projects

| Component | From | Terms |
|---|---|---|
| `engine/` + `data/` — the five generators, the dataset, humanize, the MIDI writer | Freally MIDI Master | Owner's own code |
| `synth/` — the wavetable DSP core **and every factory instrument in it** | Freally Secretarium (HAVOC). ⛔ **One crate, two names**: `Freally MIDI Master/synth/` **is** `Freally Secretarium/crates/havoc_dsp/` — same 31 modules, verified 2026-08-24 as differing only in rustfmt line-wrapping. Wavelyne lifts it **once**, from Freally MIDI Master's copy, which is already clippy-clean under `-D warnings`. Secretarium stays the upstream for changes | Owner's own code |
| The lyric line/syllable model | Freally Teleprompt | Owner's own code |
| The design tokens and the locale catalogues | Freally MIDI Master | Owner's own code |

## Third-party components — the intended set

Every one of these is free of charge and permissively licensed. The generated
notices file is authoritative; this table is the intent.

⚠ **`THIRD-PARTY-NOTICES.md` now exists and is generated** — 804 components as
of 2026-08-24, every one on the allowlist. The table below is the *intent*, kept
because it says what each component is **for**, which a generated list cannot.

| Component | Licence |
|---|---|
| Tauri 2, wry, tao | MIT / Apache-2.0 |
| `tauri-plugin-single-instance` — TASK-036A, one running Wavelyne | MIT / Apache-2.0. ⚠ **The first `tauri-plugin-*` in the tree.** It brings the `zbus` D-Bus stack in on Linux (MIT) — that is the Linux half of the lock, and `check-denylist.mjs` still passes because D-Bus is not an HTTP client |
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
| `sha2` — TASK-049, the content hash of an imported recording | MIT / Apache-2.0 (RustCrypto). ⚠ **Not used for security.** `AudioSource::sha256` is a *content address*: it lets a room tell "the same take" from "a different take with the same name" without sending the audio, and it is what makes an embedded source de-duplicable (`prd.md` § 2.4). Nothing in Wavelyne authenticates with it. ⛔ It is a real SHA-256 rather than a cheaper hash because the value goes in the `.wavelyne` file and on the wire in Phase 9, and changing what it means later is a version break across peers |
| rfd (xdg-portal backend on Linux) | MIT |
| `clack-host` + `clack-extensions` — CLAP hosting, TASK-068 | MIT / Apache-2.0. Pure Rust over the CLAP header; CLAP itself is MIT and has no trademark to take |
| `vst3` + `com-scrape-types` (coupler-rs) — VST3 hosting, TASK-069 | MIT / Apache-2.0. ⛔ **Pinned exactly at `=0.3.0`** — an unpinned binding is an unpinned COM ABI. Its `src/bindings.rs` is pre-generated from the **MIT** Steinberg headers at **VST 3.8.0**, so ⛔ **no VST3 SDK is vendored and no C++ toolchain enters the build**. Read and recorded in [`docs/legal/vst3-sdk.md`](docs/legal/vst3-sdk.md) |
| `libloading` — how a `.clap` and a `.vst3` are opened at all | ISC. ⚠ Arrives with `clack-host`; a plugin format is a shared library and nothing loads one without it |
| ~~Opus~~, ~~VP8 / libvpx~~, ~~PeerJS~~, ~~nokhwa~~ | ⛔⛔ **NONE OF THESE IS A DEPENDENCY AND NONE EVER WAS** — struck 2026-09-10. ▶ Owner's decision of 2026-09-09: *"use the webview WebRTC, don't add Rust codecs."* Opus, VP8, `RTCPeerConnection` and the camera all come from the **operating system's webview**, which is already linked. ⚠ `peerjs` is in neither `package.json` nor `package-lock.json`; `src/lib/room/peer.ts` uses raw `RTCPeerConnection` deliberately, because the broker-free path is the feature. ✅ **Zero new licence exposure**, and `scripts/check-licences.mjs` is what proves it: 927 components, unchanged across the whole media half |
| `webview2-com` (Windows) and `webkit2gtk` (Linux) — the camera and microphone permission handler, TASK-109A | MIT / Apache-2.0 and MIT respectively. ⚠ **Neither is a new node in the graph**: `wry` already pulls both, and naming them in `src-tauri/Cargo.toml` changed the component count by **nothing**. ⛔ They are not optional — an embedded webview leaves `getUserMedia` hanging with no dialog and no error unless the host answers the request, measured against the shipped binary on 2026-09-10 |

## ⚠ Open licence questions — each blocks the task named

| # | Component | Question | Blocks |
|---|---|---|---|
| Q1 | **Steinberg VST3 SDK** | ✅ **CLOSED, 2026-08-28 — TASK-065.** Read from the `LICENSE.txt` inside the pinned revision rather than from reporting, and recorded verbatim in [`docs/legal/vst3-sdk.md`](docs/legal/vst3-sdk.md): the **MIT License**, `Copyright (c) 2025, Steinberg Media Technologies GmbH`, at SDK **v3.8.0_build_66** — the revision `vst3` 0.3.0's shipped bindings were generated from. Free of charge, proprietary closed-source use permitted, **registration not required**, and the only condition is the notice. ⛔ **The trademark is recorded separately and is DECLINED**: the VST logo is optional under MIT, Wavelyne does not ship it, and “VST” never appears in a product name. ⛔ `vst3-sys` remains banned — GPLv3 as a derivative of the *old* SDK, which is a fact about that crate and not about VST3 | ✅ **Closed** — TASK-065 done; VST3 hosting unblocked |
| Q2 | **Apple AudioUnit SDK** | Terms for hosting AU in a proprietary product | TASK-160 |
| Q3 | **Steinberg ASIO SDK** | ✅ **Answered, 2026-08-25 — the question is moot: ASIO is not in the product.** The SDK was dual-licensed in October 2025 (GPLv3-or-later **or** the free proprietary agreement), so a proprietary binary *was* possible — by signing. ⛔ **Neither option is taken.** GPLv3 would put Wavelyne's own source under copyleft, and the GPL expressly **permits others to sell** what they receive; the proprietary agreement is free and one signature, but was declined rather than sign a contract for something WASAPI already delivers. ⚠ **There is no MIT/Apache route to ASIO** — every wrapper (`cpal`, PortAudio, RtAudio, miniaudio) is permissive but compiles against Steinberg's headers, and a wrapper's licence cannot grant rights to Steinberg's. Windows low-latency is **WASAPI exclusive + `IAudioClient3`** instead: no licence, no agreement, no third-party code. | ⛔ **Closed** — TASK-158 retired |
| Q4 | **MP3 / AAC encoders** | Is there a permissively licensed encoder that qualifies? | TASK-097 |
| Q5 | **Video container writer** | ⛔ FFmpeg is GPL/LGPL and is out. An in-house WebM writer over the VP8 encoder already linked is the intended answer | TASK-120 |

## What is deliberately absent

- ⛔ **No fonts are shipped.** Wavelyne uses the operating system's own typefaces
  (§ F-24), so there is no font licence anywhere in this project.
- ⛔ **No AI or ML component**, no model file, no inference runtime.
- ⛔ **No GPL or LGPL dependency**, direct or transitive.
- ⛔ **No third-party samples, impulse responses, or preset banks.**
- ⛔ **No analytics, telemetry or crash-reporting SDK.**
