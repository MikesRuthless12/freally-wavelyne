# Freally Wavelyne — Product Requirements Document

**Date:** 2026-08-24 · **Rewritten for the merge:** 2026-10-28 (TASK-305) · **Owner:** Mike Weaver · **Target:** the merged `v1.0.0`
**Read `docs/product-vision.md` first.** This document does not repeat its
strategy, brand or research; it references them and specifies the build.

> ⛔⛔⛔ **THE MERGE (owner, 2026-10-27/28) — read *⛔⛔⛔ THE MERGE* at the top of
> `docs/product-roadmap.md` before this document.** Freally Handscore comes into
> Wavelyne: its 3D stage, its sheets, its lessons, its studio and its drum
> machine. **Freally MIDI Master, Freally Flipcopy and Freally Takelight stay
> their own free plugins and ship inside Wavelyne's installer** as stock plugins
> in its browser: MIDI Master as its generators and song-arrangement tool,
> Flipcopy as its audio ↔ MIDI copier, Takelight as its vocal chain. **Wavelyne
> builds no generator of its own** (*"keep the generators out of Wavelyne and
> ensure that we keep the song mode in MIDI Master to be able to drag into
> Wavelyne"*). Everything is free. **No public download at `v1.0.0`** until the
> owner decides. The build plan is the roadmap's PART M (Phases M0–MV); § 6's
> *PART M* blocks are its requirements.
>
> ⚠ **The name, a dated note.** This product was *Freally Ronin* until
> 2026-09-10 (`f44b549`), and its project file was `.ronin`. It has been Freally
> Wavelyne and `.wavelyne` since then, but this document kept the old name
> until 2026-10-28. Sections that are kept as the record now use the new name.

---

## 1. Overview

| | |
|---|---|
| **Product** | Freally Wavelyne |
| **One-liner** | A free, cross-platform DAW that writes, plays, teaches and finishes music. Its arrangement view is built to be chosen over FL Studio and Ableton. Up to four producers work in one session over serverless room codes. Freally MIDI Master ships inside it as its generator and song tool. Real hands play any MIDI track on a 3D stage, any track can be engraved as a sheet, and the lessons listen while you play. A studio of its own mixes and masters. No subscription, no account, no server, no AI. |
| **Objective** | One free standalone DAW, for producers **and** learners, on Wavelyne's engine with everything Handscore was going to have (owner, 2026-10-27: *"a DAW using this project with all of Oscillates features, as a standalone app … i think that we could take this to a DAW on a completely different level with everything that Wavelyne and Handscore were both ever going to have and reach heights never seen before within a DAW"*). It still has to be the DAW a producer would choose over FL Studio 2026 or Ableton 12.4.3 on the arrangement view alone. |
| **Platforms** | Windows 10+ (x64, arm64), macOS 12+ (x64, aarch64), Linux (x64; Ubuntu 22.04+ / Fedora 39+ baseline) |
| **Licence** | Proprietary, All Rights Reserved. Every dependency free of charge and permissively licensed. |
| **Price** | Free, permanently: no tier, no account, no payment code, ever (charter rule 1, reaffirmed by the merge: owner, 2026-10-27, Handscore's instruction 164 (3, 8)). |
| **Downloads** | None before `v1.0.0` (charter rule 5), and **none public at `v1.0.0` either** until the owner decides (2026-10-28, TASK-301 (g)). Builds stay private. |
| **Shipped with it** | **Freally MIDI Master** (the generators, its 2,413 styles, Song Mode), **Freally Flipcopy** (audio → MIDI and MIDI → audio) and **Freally Takelight** (the vocal chain). Each is its own free plugin for any DAW. From Wavelyne's beta on, each ships at its own `v1.0.0`. Wavelyne's installer puts them in the system's VST3 and CLAP folders, and uninstalling Wavelyne leaves them there (owner, 2026-10-28). |
| **Differentiation** | Native four-peer collaboration over serverless room codes. A 3D stage where real hands play any MIDI track. Sheets, TAB and a PDF from any track. Fifteen courses that hear you play through the DAW's own input. MIDI Master, Flipcopy and Takelight in the box. A written, gate-enforced zero-AI charter. And a set of interactions no shipping DAW has: the Cut, Session Rewind, Kumite, the Split Sheet, Session Timelapse. |
| **Magic moments** | **The room:** paste a room code into Discord, and thirty seconds later another producer is inside your arrangement, on camera, moving your hi-hats. **The stage:** drag a song from MIDI Master onto the arrangement and press play. Hands play its piano, guitar, bass and drums, and the sheets turn their own pages. |
| **Success criteria at 1.0** | Cold start < 3 s, with three.js, the models and the three bundled plugins in the build · < 10 ms round trip at 128 frames on WASAPI exclusive · < 60 s from *Create room* to a second peer inside · VST3 + CLAP load and render on all three OSes, the three bundled plugins among them · the stage ≥ 60 fps median while a song plays · every feature has an app-leg spec, green on the release build · both themes and all 18 locales green · CI green on all three OSes |

---

## 2. Technical Architecture

### 2.1 Overview

```mermaid
flowchart TB
  subgraph UI["UI process — Tauri 2 webview"]
    R["React 19 + Vite + Tailwind 4<br/>Zustand · i18next"]
    RJS["the webview's own WebRTC<br/>(data channels, Opus, VP8)"]
    STG["the stage (three.js, 17 GLB models)<br/>loaded when first opened — M3"]
    SHT["sheets (vexflow) · lessons · the score page<br/>Handscore's, through one seam — M2–M5"]
  end

  subgraph CORE["Wavelyne core — Rust, inside the Tauri process"]
    APP["wavelyne-app<br/>Tauri commands, windows, dialogs"]
    BRG["the score bridge — one Tauri command<br/>forwarding Handscore's envelope — M2"]
    PROJ["wavelyne-project<br/>.wavelyne model, undo, autosave"]
    AUD["wavelyne-audio<br/>graph, transport, mixer, recording"]
    HOST["wavelyne-host<br/>plugin scan + IPC to sandboxes"]
    DSP["wavelyne-dsp<br/>stock effects + instruments"]
    SCO["wavelyne-score (from handscore-core)<br/>hands, frets, sticking, engraving data,<br/>lessons, listening DSP, grade — no generation"]
    STU["wavelyne-studio · wavelyne-amp<br/>(from Handscore) — M1 in, M3/M6 wired"]
    SHR["MIDI Master's shared crates, by tag<br/>engine (SMF, part split) · synth · freally-library<br/>freally-extract · -encode · -drag · -report"]
    EXP["wavelyne-explorer<br/>index, waveforms, preview"]
    LED["wavelyne-ledger<br/>authorship + Split Sheet"]
  end

  subgraph SBX["Plugin sandboxes — one process per plugin"]
    V["wavelyne-hostproc (VST3)"]
    C["wavelyne-hostproc (CLAP)"]
    BUN["the bundled MIDI Master, Flipcopy, Takelight<br/>hosted like any plugin — M2"]
  end

  subgraph LINK["wavelyne-link — separate process"]
    SIG["room codes · signalling"]
  end

  DEV["Audio device<br/>WASAPI / CoreAudio / ALSA·PipeWire"]
  MIDI["MIDI in/out — midir"]
  FS[(".wavelyne project + user files")]

  R <-->|"Tauri IPC (JSON) + shared-memory ring for meters"| APP
  SHT <-->|"invoke → the forwarding command"| BRG
  BRG --> PROJ
  BRG --> SCO
  RJS <-->|"127.0.0.1 WebSocket"| SIG
  APP --> PROJ --> AUD
  AUD --> DSP
  AUD --> SHR
  AUD <-->|"pipe: audio + events"| SBX
  AUD <--> DEV
  AUD <--> MIDI
  APP --> EXP --> FS
  PROJ --> FS
  LINK <-->|"WebRTC over the internet"| PEERS["Up to 3 other Wavelyne instances"]
```

⛔ **As built at `v0.7.0` (2026-10-28).** The workspace is `src-tauri`, the
`crates/wavelyne-*` (Handscore's `wavelyne-score`, `-amp` and `-studio`
among them) and `tools/`. **M1 replaced the vendored `synth/` and `factory/`
with pins:** `engine`, `synth`, `freally-library` and `freally-extract` come in
by git tag (`shared-v25`) from MIDI Master's repo, never copied or forked.
`freally-encode`, `-drag` and `-report` wait for M2's seams (the owner,
2026-10-28: Wavelyne has its own of each, and one is kept).
This session may cut a `shared/vN` tag there after a green `ci:local`
(owner, 2026-10-27, TASK-301 (b)). M1 also imports Handscore's pure crates.
**M2** adds the score bridge and the bundled plugins. **M3** adds the stage. ⚠
`engine` comes in for SMF and the part split only: **no generation is called
from Wavelyne's own code**, because the bundled MIDI Master generates
(owner, 2026-10-28).

**Three processes, and each boundary is there for a reason that has already cost
somebody a session:**

1. **The Tauri process** holds the UI and the audio engine. The audio thread
   lives here because every extra hop is latency.
2. **One sandbox process per hosted plugin.** A third-party VST3 that segfaults
   must grey out a device, not lose the project. Audio crosses by shared-memory
   ring buffer; control by a small command channel.
3. **`freally-link`**, the collaboration sidecar. A crash in a media or network
   stack is a reconnect, not a lost session — the conclusion Freally MIDI
   Master's collaboration epic reached and the reason it is a process and not a
   module.

⛔⛔ **CORRECTED 2026-09-10 — `peerjs` IS NOT A DEPENDENCY AND NEVER WAS.**

▶ It is in neither `package.json` nor `package-lock.json`. `src/lib/room/peer.ts`
uses **raw `RTCPeerConnection`** deliberately, and documents the deviation in its
own header: *the broker-free path is the feature*, so depending on a library
built around a broker would have been the wrong shape. ⚠ Three documents said
otherwise for two phases, which is a mechanism with no caller wearing prose.

⛔ **And the split described below is void too**, by the owner's decision of
2026-09-09: *"use the webview WebRTC, don't add Rust codecs"*. `freally-link`
owns **no capture and no encode**. The webview owns `RTCPeerConnection`, the data
channels, the `<video>` elements, Opus, VP8, the echo canceller and the noise
suppressor; `wavelyne-link` is a **signalling sidecar** — it validates and routes
envelopes, and generates the room code. ✅ Nothing about the room code changes:
it is made by `wavelyne-link`, and there is no broker anywhere in this product.

### 2.2 Stack

| Layer | Choice | Licence | Why |
|---|---|---|---|
| Shell | **Tauri 2** | MIT / Apache-2.0 | Rust backend, borderless window with custom controls, native dialogs, multi-window, updater, system webview. Same shell as Freally Teleprompt and Freally File Manager. |
| UI | **React 19 + Vite + TypeScript** | MIT | Identical to Freally MIDI Master — components, tests and patterns carry across. |
| Styling | **Tailwind CSS 4** + `tokens.css` | MIT | Same token file, same four token tests. |
| State | **Zustand** | MIT | Same as Freally MIDI Master. |
| i18n | **i18next + react-i18next** | MIT | Same as Freally MIDI Master; same 18 catalogs and the same parity test. |
| Icons | **lucide-react** + in-house set | ISC | Same as Freally MIDI Master. |
| Core language | **Rust** (edition 2021, pinned toolchain) | — | Everything real-time. |
| Audio I/O | **cpal** (WASAPI/CoreAudio/ALSA) | Apache-2.0 | Cross-platform, no GPL. ⛔ **ASIO is out** (2026-08-25, standing decision 0a); Windows low-latency is WASAPI exclusive + `IAudioClient3` at `v0.4.0`, which needs `windows-rs` (MIT/Apache) beside `cpal`. |
| MIDI I/O | **midir** | MIT | Cross-platform MIDI. |
| Audio decode | **symphonia** | MPL-2.0 | Already vetted in Freally MIDI Master. Pure Rust — this parses untrusted files. |
| Audio encode | **hound** (WAV), **symphonia**/**lame-sys alternatives** (see Open Questions Q4) | MIT / MPL-2.0 | |
| Resampling | **rubato** | MIT | Off the audio thread only. |
| FFT | **rustfft** / **realfft** | MIT/Apache-2.0 | Spectrum, masking radar, tuner. |
| MIDI files | **midly** | MIT/Apache-2.0 | Same as Freally MIDI Master. |
| CLAP hosting | **clack** (`clack-host`) | MIT | Pure Rust, permissive. |
| VST3 hosting | ✅ **BUILT, Phase 6.** Pure Rust: `vst3` (coupler-rs), pinned exactly at `=0.3.0`, whose `src/bindings.rs` ships pre-generated from the **MIT** Steinberg headers at VST 3.8.0. ⛔ **No SDK is vendored and no C++ toolchain enters the build** — the `cxx` bridge this row planned for is not built, on any of the three runners | MIT (SDK, read at `v3.8.0_build_66`) · MIT/Apache-2.0 (bindings) | ⛔ `vst3-sys` remains banned in `deny.toml` — GPLv3 as a derivative of the *old* SDK, which is a fact about that crate. ⚠ The full record is `docs/legal/vst3-sdk.md`, including the trademark terms, which are **declined** |
| Serialisation | **serde / serde_json**, **rmp-serde** for the binary chunks | MIT/Apache-2.0 | |
| TS bindings | **ts-rs** | MIT | Same drift gate as Freally MIDI Master. |
| Dialogs | **rfd** (`xdg-portal` on Linux) | MIT | Same reasoning as Freally MIDI Master: never link GTK3 into a process that hosts plugins. |
| Peer transport | **the webview's own `RTCPeerConnection`** | — | ⛔ Corrected 2026-09-10: `peerjs` is NOT a dependency. Raw, deliberately — the broker-free path is the feature. |
| Media codecs | **the webview's own Opus and VP8** | — | ⛔ Corrected 2026-09-09: no Rust codec crates. H.264 is still out, but the enforcement is `setCodecPreferences`, because Wavelyne cannot decline to link what is inside the OS webview. |
| Capture | **`getUserMedia` / `getDisplayMedia`** | — | ⛔ Corrected 2026-09-09: `nokhwa` is out and `cpal` is not used for voice. ⚠ The cost is a permission handler per platform — see `src-tauri/src/webview.rs`. |
| Video export | **Session Timelapse — frames to a container** (see Q5) | — | Must be a permissive encoder; **not** GPL FFmpeg. |
| The stage (M3) | **three.js `0.186`** and Handscore's **17 GLB models** (hands, instruments; 29 MB) | MIT (three.js); the models' provenance is recorded in `ATTRIBUTION.md` by TASK-506 | Handscore's stage, unchanged. It is loaded **only when the stage first opens**, so cold start does not pay for it (TASK-371). ⚠ The models are **3D meshes, not machine-learning models**: charter rule 2 is untouched. |
| Engraving (M4) | **VexFlow `4.2.5`** | MIT | Handscore's sheets. ⚠ VexFlow embeds the **Bravura** font (Steinberg), under the **SIL Open Font License 1.1**, which charter rule 4's list does not name. ✅ Accepted for fonts only (owner, 2026-11-02, TASK-390; Q9) |
| Lyrics (M4) | **The CMU Pronouncing Dictionary**; Handscore's dictionary (the AOSP keyboard word list; `word-list`) | BSD-2-Clause; Apache-2.0; MIT (its words CC0 1.0) | Stresses, rhymes and the flow grid's syllables; completion and spelling (327,395 words). Handscore's `ATTRIBUTION.md` carries each notice |
| Shared crates | **MIDI Master's shared crates, by git tag** (`engine`, `synth`, `freally-library`, `freally-extract`, `freally-encode`, `freally-drag`, `freally-report`) | The owner's own (Freally MIDI Master's repository); their dependencies held by the same `cargo deny` gate | ⛔ Pinned, **never copied or forked** (M1, TASK-312–313). The vendored `synth/` and `factory/` leave the workspace |
| Phone pairing (M7) | **`qrcode`** | MIT / Apache-2.0 | MixSir's QR (owner, 2026-10-28, TASK-301 (d)) |
| Tests | **vitest**, **@testing-library/react**, **Playwright**, `cargo test` | MIT/Apache-2.0 | Same suite shape as Freally MIDI Master. The release app's leg is Freally Handscore's (`npm run test:e2e:app`, § 7 *Release testing*). |
| Supply chain | **cargo-deny**, **cargo-audit**, `npm audit`, `check-denylist.mjs` | — | The licence and no-AI/no-network gates. |

⛔ **Named packages, unpinned versions.** The coding agent installs the latest
compatible release at build time. The two exceptions are pinned exactly and say
why in the manifest: any build-time dependency that executes on CI, and the VST3
SDK revision.

### 2.3 Repository structure

```
freally-wavelyne/
├── Cargo.toml                  # workspace
├── rust-toolchain.toml         # pinned
├── deny.toml                   # licence allowlist — NO GPL/LGPL
├── clippy.toml
├── package.json                # React/Vite front end
├── vite.config.ts  vitest.config.ts  playwright.config.ts
├── eslint.config.js  tsconfig.json
├── tools/                      # Handscore's drumsynth and listensynth (M1)
├── src-tauri/                  # the Tauri shell; the score bridge's one
│                               #   forwarding command lands here at M2 (TASK-351)
├── crates/
│   ├── wavelyne-app/          # Tauri commands, windows, menus, settings
│   ├── wavelyne-project/      # .wavelyne model, undo/redo, autosave, Session Rewind
│   ├── wavelyne-audio/        # graph, transport, mixer, recording, comping
│   ├── wavelyne-dsp/          # stock effects + instruments
│   ├── wavelyne-host/         # plugin scan, sandbox supervision, param model
│   ├── wavelyne-hostproc/     # the sandbox binary — one process per plugin
│   ├── wavelyne-explorer/     # index, waveform cache, preview player
│   ├── wavelyne-link/         # the room's signalling sidecar
│   ├── wavelyne-ledger/       # authorship ledger + Split Sheet export
│   ├── wavelyne-score/        # ← M1: handscore-core (hands, frets, sticking,
│   │                           #   lessons, listening DSP, grade, lyrics, SMF;
│   │                           #   no generation) — TASK-315
│   ├── wavelyne-amp/          # ← M1: handscore-amp — TASK-316
│   └── wavelyne-studio/       # ← M1: handscore-studio, from Handscore's
│                               #   working tree, never from git — TASK-317
├── tools/drumsynth/  tools/listensynth/   # ← M1: Handscore's tools — TASK-318
├── src/                        # React
│   ├── components/{arrangement,editors,mixer,explorer,devices,room,titlebar,settings,…}
│   ├── splash/  state/  lib/  i18n/  styles/  ui-kit/  bindings/  assets/
│   ├── score/                  # ← M2: Handscore's page, behind one seam (TASK-352)
│   └── stage/                  # ← M3: the 3D stage (TASK-371)
├── e2e/                        # Playwright (the browser leg)
├── e2e/app/                    # ← the release app's leg: coverage.json from M1
│                               #   (TASK-319A), the specs at Phase MR (TASK-320–335)
├── data/                       # loudness-targets.json (no generator dataset: Wavelyne
│                               #   syncs none — owner, 2026-10-28)
├── images/                     # the owner's logo animations, icons
├── scripts/                    # ci-local.mjs, check-denylist.mjs, check-licences.mjs …
├── docs/                       # GitHub Pages site + these documents
├── bundled-plugins.lock        # ← M2: MIDI Master's, Flipcopy's and Takelight's
│                               #   tags and SHA-256s (TASK-361B)
├── README.md CHANGELOG.md SECURITY.md LICENSE EULA.md ATTRIBUTION.md
├── HANDOFF.md  Live-To-Do.md
```

⛔ **`.gitignore` carries `*[Rr]oadmap*`**, exactly as Freally MIDI Master does,
so `docs/product-roadmap.md` never reaches the public repo. ⚠ That also means a
`git commit` touching it reports *"nothing to commit"* — which reads as "already
committed" and means the opposite.

### 2.4 The audio architecture

**Threads**

| Thread | Owns | Rules |
|---|---|---|
| Audio callback | The graph, the mixer, hosted-plugin `process` calls | ⛔ No allocation, no lock, no syscall, no logging, no `Mutex`. Asserted by a counting allocator in tests and a per-block budget test. |
| Scheduler | Turning project state into the immutable render graph | Runs off the audio thread; publishes by atomic pointer swap |
| Disk streaming | Reading and writing audio clips | Ring-buffered, pre-rolled |
| UI | React | Reads meters from a shared-memory ring, never from IPC |
| Link | `freally-link` | Separate process entirely |

**Signal flow:** track inputs → clip playback → **note devices** → instrument →
**audio devices** → track fader/pan → sends → groups → master chain → master
fader → limiter (opt-in) → device. Delay compensation is computed graph-wide and
applied at the mixer, including inside sandboxed plugins.

<a id="24a"></a>
**§ 2.4a — one chain, three domains.** A `DeviceChain` is a single ordered list
and `Device.domain` says what each entry consumes and produces: `Note` in, note
out; `Instrument` notes in, audio out; `Audio` in, audio out. ⛔ **The chain is
valid only if it reads Note\* Instrument? Audio\*** — which makes "you cannot put
an arpeggiator after a reverb" a property of the type rather than a rule
somebody remembers to check. An audio track simply has no `Instrument` and no
`Note` devices, so it needs no separate model.

⚠ **Three separate lists was the obvious alternative and it is worse.** Ableton
draws three sections and stores one chain for exactly this reason: with three
lists, "where does this device go" is answered by whichever list the drop
happened to land in, reordering across a boundary is a special case, and the
render order becomes a concatenation that four different pieces of code have to
agree about.

<a id="24b"></a>
**§ 2.4b — a clip is a reference, never a container.** An `AudioSource` was
always shared: two clips of the same take point at one set of samples. MIDI was
not — `Clip.content` held `notes: [Note]` inline, so duplicating a MIDI clip
**copied** the notes and the two could never be linked again. That asymmetry is
now gone: `MidiSource` is to notes what `AudioSource` is to samples.

⛔ **This is what a "pattern" is**, in FL Studio's sense and in Bitwig's. Edit
the source once and every placement of it changes. *Make unique* is then an
explicit action that forks the source — the same shape as Ableton's and FL's,
and the same shape `Kata` already uses for automation shapes, where the roadmap
says out loud that *"stamps are references, not copies"*.

⛔ **It has to be decided in Phase 3 and it cannot be retrofitted.** The `.wavelyne`
container, the `Operation` log, undo, collaboration, Session Rewind and the Split
Sheet are all readings of the same structure. Changing a clip from owning its
notes to referencing them afterwards is a schema migration **and** a rewrite of
every operation that ever touched a note — in a format that other people's
projects are already saved in.

⚠ **The cost of getting it wrong in each direction is not symmetric.** Shipping
references and never using them costs one indirection. Shipping inline notes and
wanting patterns later costs the file format.

**Metering** is written by the audio thread into a lock-free shared-memory ring
and read by the UI at frame rate. ⛔ The number a meter draws is the number the
engine produced — never a smoothed guess, never interpolated ahead.

### 2.5 Collaboration architecture

**The room code is the connection offer.** `freally-link` gathers ICE candidates
(1–3 s — the UI shows *"preparing your code…"*, and trickle ICE does not survive
copy-paste so gathering must finish), compresses the SDP offer, and encodes it
as a code the user pastes into Discord.

- **Two peers:** one paste, no server, ever.
- **Peers three and four:** once two peers hold a data channel, that channel
  relays signalling for the rest. **One paste per joiner, not six exchanges.**
- ⛔⛔ **THERE IS NO BROKER AND NO SETTINGS TOGGLE FOR ONE** — corrected
  2026-09-10. ▶ This bullet promised a control for a thing that does not exist,
  which is the same class of defect as a mechanism with no caller, in prose.
  `peerjs` is not a dependency; the room has always been broker-free, and
  `e2e/room_no_broker.spec.ts` is the gate that says so.
- **STUN:** a rotating list of public servers, user-substitutable, and **which
  one was contacted is visible in Settings.** For a product that advertises
  offline, a silent network request is a broken promise.
- **TURN:** not shipped. Roughly one pair in ten will fail. FR-C09 requires a
  specific diagnosis, not a spinner, and a Settings field for the user's own
  TURN credentials.
- ⚠ **A room code contains the host's public IP.** The copy button says
  *"Treat this like a password"* in all 18 locales.

**Bitrate ceilings — enforced in code, not defaults:**

| Stream | Format | Bitrate | Upload at 4 peers |
|---|---|---|---|
| Voice | Opus mono 48 kHz | ~32 kbps | ~96 kbps |
| Camera tile | VP8 320×180 @ 15 fps | ~150 kbps | ~450 kbps |
| Screen share (one presenter) | VP8 1440×900 @ 6–8 fps | ~800 kbps | ~2.4 Mbps |
| Data (chat, cursors, ops, explorer) | — | < 50 kbps | ~150 kbps |
| **Worst case, everything on** | | | **~3.1 Mbps up** |

Screen share is high-resolution and low-framerate deliberately: sharing a DAW is
sharing text and grid lines. Legibility matters; motion does not.

**Concurrency model — operations, not state sync.** Every edit is an
`Operation` with an author, a monotonic Lamport stamp and a target. Operations
are broadcast on the data channel and applied in stamp order. Conflicts resolve
last-writer-wins **per target** (a note, a clip, a parameter), except:

- **Track ownership.** A peer holding Takeover on a track is the only writer for
  it until it is taken back — **including the producer who gave it**, whose own
  edits to that track are refused. ⚠ And the hold is **confining** as well as
  exclusive: the holder may write that track and nothing else. ⛔ It is keyed on
  the **connection**, not on an `AuthorId`: the page has never held an `AuthorId`
  for anybody, and an `AuthorId` outlives the session — somebody who left and
  rejoined would silently still hold what they were handed.
- **Kumite.** Only the peer whose turn it is may write, and only inside their bar
  range. ⛔⛔ **Each turn owns a DISJOINT stretch of the timeline, fixed when the
  battle starts**, so *whose turn it is* and *inside their range* are the same
  predicate. ⚠ **A wall clock decides nothing and cannot**: `Sync::admit` has to
  be a pure function of the operation bytes, or two machines reach opposite
  verdicts on the same input and the projects diverge **silently**. ▶ Bar windows
  cover **clip placement**; patterns, tracks, automation, CC and drum lanes are
  parameter-grained and stay under last-writer-wins.
- **Undo is per author.** `Ctrl/Cmd+Z` undoes *your* last operation, never
  somebody else's. This is why unlimited undo has to exist before collaboration,
  and it is why the ledger is free — the operation log already carries authorship.

### 2.6 Plugin hosting

- **One `wavelyne-hostproc` process per plugin instance.** ⚠ **Audio, events,
  parameters and state all cross by a length-prefixed PIPE**, not by a
  shared-memory ring. That is a deliberate change from what this line used to
  say and `crates/wavelyne-host/src/proto.rs` carries the whole argument: a hosted
  plugin is a transform and cannot be rendered ahead, so it runs **one block
  behind** on a worker thread with ten milliseconds of slack — the ring would
  remove a memcpy that is not the cost, and would cost the one property that
  makes the design safe, which is that **a pipe closes when the child dies**.
  ⛔ It would also need a third `unsafe` site, and the workspace manifest says a
  third site is a conversation rather than an edit.
- ⛔ **The application binary cannot load a plugin at all.** The loaders sit
  behind a Cargo feature only `wavelyne-hostproc` turns on, so `dlopen` for a
  `.vst3` or a `.clap` is not linked into the process a producer runs.
- **Scanning** runs in a throwaway process, with a per-plugin timeout and a
  blocklist for anything that crashed the scanner. A scan never blocks the UI.
- **Editors** are the plugin's own native window, parented to a Wavelyne window.
- **State** is stored in the `.wavelyne` file as the plugin's own opaque chunk plus
  an identity record (format, id, name, vendor, version, path hash) so a missing
  plugin becomes a named placeholder that keeps its state rather than losing it.
- ⛔ **A crash in a sandbox is a greyed-out device with a *Reload* button.** It
  never takes the transport, the project or the session down.
- ⚠ **Licence gate before any VST3 code is written** — see R4 and Q1.
- ⛔ **The bundled MIDI Master, Flipcopy and Takelight are hosted like any
  plugin** (M2, owner, 2026-10-28): each runs in its own sandbox, through the
  same pipe and the same crash rule. None of them is linked into the app.
  Wavelyne knows all three on a fresh profile without a scan and lists them in
  its browser as **stock plugins, with no Generate or Copy keys**. Their parts
  reach Wavelyne's tracks as clips, dragged or recorded through *The plugin
  boundary*. Exports run every hosted plugin offline in its own process, so a
  song the bundled MIDI Master plays live is never silent in a bounce (TASK-098
  → TASK-368).

### 2.7 Security

| Concern | Handling |
|---|---|
| Untrusted audio files | Decoded by pure-Rust `symphonia`, and audition/preview decoding runs off the audio thread |
| Untrusted project files | Versioned, length-prefixed, **bounds-checked before allocation**. ⛔ The bug Freally MIDI Master found in `nih-plug` — an untrusted `u64` handed to `Vec::with_capacity`, aborting the process — must not be reproduced here. |
| Untrusted plugins | ⛔ **A separate process per instance**, with a working directory of its own and no elevation requested — `wavelyne-hostproc`, from Phase 6. ⛔ The application binary does not link a plugin loader at all, so it *cannot* open one. ⚠ **Not a privilege boundary, said plainly**: the child inherits the user's token, as every plugin host on every desktop does. What is bought is robustness — one crashed device, transport still rolling — which is what FR-042 asks for |
| Everything a plugin sandbox says | ⚠ **In scope from Phase 6.** It is a process Wavelyne started running somebody else's code, so its output is as untrusted as a project file: every frame length, channel count, frame count and event count is bounded **before** a buffer is reserved, and a malformed block is refused on the control channel rather than taking either process down |
| Room codes | Contain the host's IP; labelled as secret at every copy point |
| Peer data | Every incoming operation validated against a schema and bounds-checked; a peer can never make Wavelyne write outside the project or read a path it was not offered |
| Shared File Explorer | Explicit per-folder grant, revocable at any moment, one file in flight at a time, size-capped, and the receiver names the destination |
| Network | ⛔ No HTTP client is linked outside `wavelyne-link`. `check-denylist.mjs` fails the build otherwise. No telemetry, no analytics, no crash reporting. |
| Updates | The user presses *Check for updates*. Nothing checks on its own. Signed, with the public key in the repo. ⚠ No public feed while nothing is public (owner, 2026-10-28, TASK-544) |
| The score bridge (M2) | Handscore's envelope (`{id, command, args}`) crosses **one** Tauri command. Every argument is validated and bounded before it touches the project, every mutation is an `Operation`, and **no generation command is registered** (TASK-351). The envelope is a fuzz target at MR (TASK-522) |
| The bundled plugins' install (M2) | Per-machine, into the system's VST3 and CLAP folders. Each file is checked against `bundled-plugins.lock`'s SHA-256, a newer copy already there is never downgraded, and uninstalling Wavelyne leaves them (TASK-361A–B). Reviewed on its own at M2's closeout (369.2) |
| Live listening (M5) | The input Wavelyne records from, open **only while a lesson listens**, with a light that says so. **No audio is ever written or sent**; only numbers and the device's name are kept (Handscore FR-165, TASK-405) |
| The stage's page (M3) | three.js evaluated under this app's **frozen `Object.prototype`** and its CSP, both proven by a test (TASK-371). The frozen prototype once broke a third-party SDK silently (`CLAUDE.md`) |
| MixSir (M7) | Its sidecar runs only while pairing or sending, on the local network only, paired by the QR's token (Handscore's security rule for it) |
| Backroll (M10) | An indicator that cannot be hidden while it captures, a panic wipe, silent during offline bounces, the input's permission asked, the RAM it holds shown (TASK-482) |
| Supply chain | `cargo deny` licence allowlist (no GPL/LGPL), `cargo audit`, `npm audit --audit-level=high`, and every downloaded CI executable pinned to a release **and** a SHA256 |

### 2.8 Cost

**$0/month, and that is an architectural property.** No servers, no accounts, no
TURN, no SFU, no CDN, no database, no analytics. GitHub hosts the repo, CI and
Pages on the free tier. Signing certificates are the only thing that could ever
cost money, and are deferred with a documented "unsigned binary" path until then.

---

## 3. Data Model — the `.wavelyne` project

A single file: a versioned container holding a JSON manifest plus binary chunks
(audio, plugin state, waveform peaks, the operation log).

```
Project
  schemaVersion: u32
  id: Uuid                       name: String
  createdAt / modifiedAt: i64    wavelyneVersion: String
  tempoMap: [{ tickPos: u64, bpm: f64, curve: Linear|Instant }]
  timeSigMap: [{ tickPos: u64, numerator: u8, denominator: u8 }]
  sampleRate: u32                ppq: u32 = 960
  loop: { start: u64, end: u64, enabled: bool }
  markers: [{ tickPos, name, color }]
  tracks: [Track]                masterChain: DeviceChain
  scenes: [Scene]                automationShapes: [Kata]
  arrangements: [Arrangement]    (TASK-437S; absent or [] = one arrangement)
  ledger: OperationLog           history: SessionHistory
  settings: ProjectSettings
```

| Entity | Key fields |
|---|---|
| **Track** | `id`, `kind: Audio|Midi|Group|Master`, `name`, `color`, `height`, `parentId?`, `chain: DeviceChain`, `clips: [Clip]`, `lanes: [AutomationLane]`, `takeLanes: [TakeLane]`, `input: InputRouting`, `output: OutputRouting`, `sends: [Send]`, `gain`, `pan`, `mute`, `solo`, `armed`, `monitor`, `frozen` |
| **Clip** | `id`, `trackId`, `startTick`, `lengthTicks`, `contentOffsetTicks`, `loopEnabled`, `fadeIn/fadeOut: {len, curve}`, `gain`, `color`, `name`, `muted`, `content: Audio{ sourceId, sourceStartFrame, stretch: StretchMode, transposeSemis, warpMarkers } | Midi{ sourceId, transposeSemis }` — ⛔ **both kinds reference a source; neither owns its content.** See § 2.4b |
| **Note** | `startTick`, `lengthTicks`, `pitch: u8`, `velocity: u8`, `releaseVelocity: u8`, `channel: u8`, `authorId` |
| **DeviceChain** | ordered `[Device]` — ⛔ **one list, well-typed by `Device.domain`**: every `Note` device precedes the `Instrument`, and every `Audio` device follows it. See § 2.4a |
| **Device** | `id`, `kind: Stock{ typeId } | Vst3{ identity } | Clap{ identity } | Instrument{...}`, `domain: Note|Instrument|Audio`, `enabled`, `state: Bytes`, `params: [ParamValue]`, `presetName?`, `latencySamples` |
| **AutomationLane** | `id`, `target: ParamRef`, `points: [{tick, value, curve}]`, `kataRef?`, `visible`, `height` |
| **Kata** | `id`, `name`, `points`, `lengthBeats`, `syncMode: Free|Beats|Bars` — the reusable automation shape (§ 2.4 of the approval list) |
| **TakeLane** | `id`, `takes: [Take{ id, sourceId, startTick, lengthTicks, recordedAt, chosen: bool }]`, `comp: [{ startTick, endTick, takeId, crossfadeMs }]` — chosen takes comp; unchosen takes are **Shadow Takes** and are never deleted |
| **AudioSource** | `id`, `path?`, `embedded: bool`, `channels`, `sampleRate`, `frames`, `peaksChunkId`, `sha256` |
| **MidiSource** | `id`, `name`, `lengthTicks`, `notes: [Note]`, `ccLanes: [CcLane]` — ⛔ the note content every MIDI clip points at. Editing it changes **every** clip that references it, which is what makes a pattern a pattern. See § 2.4b |
| **Scene** | `name`, `slots: [[trackId, clipId?]]`, `follow: none\|next\|previous\|first\|any\|stop`, `followBars: 1–64` — a row of the clip launcher. ⛔ **Built at TASK-437S** (it was reserved, written empty, from Phase 3, so no schema bump): written whole through `ProjectField::Scenes` (one undo step per edit), at most 256, one slot per track; a slot naming a track or clip that is gone is inert and launches nothing. ⛔ **Follow actions** (437S's second round): what the launcher does once the scene has played `followBars` bars, taken on the launch grid; `serde(default)`, so a scene saved before them follows nothing after one bar; an edit outside 1–64 bars is refused, an opened file's is held inside them and said. ⛔ **A launch is never an operation** — it is a performance, held beside the session, never in the log, the room or the save; **recording the performance** writes what was launched onto the current arrangement at Stop as ordinary clip edits, one operation |
| **Arrangement** | `id`, `name`, `current: bool`, `clips: [Clip]`, `markers: [Marker]` — ⛔ **TASK-437S**, FL Studio's playlist arrangements by function. The CURRENT one's clips and markers are the project's own `clips` and `markers` (so playback, bounce and export read it with no change); every other one holds its own, **parked**, in its entry. A switch is ordinary clip and marker edits plus two entry writes, and is nobody's undo step; each arrangement keeps its own undo steps. ⚠ `serde(default)`: a file from before has no list and opens as one arrangement, unchanged; the list is written (empty) by every save, and filled once a second arrangement is made. Validated on the way in like an operation: at most 128, at most one current, ≤ 400 000 clips and 16 384 markers each, every parked clip held to a clip's rules except that its track may be gone (it stays parked) |
| ~~**GeneratorBinding**~~ | ⛔ **Never built, and never will be** (owner, 2026-09-03; the merge kept the rule, 2026-10-28): Wavelyne builds no generator. The bundled MIDI Master keeps its own model, seed and lock in **its own plugin state**, which the project saves like any hosted plugin's chunk |
| **Operation** | `id`, `authorId`, `lamport: u64`, `kind`, `target`, `before`, `after`, `timestamp` — the undo stack, the collaboration wire format, the Session Rewind timeline and the Split Sheet source, all one structure |
| **SessionHistory** | `operations: [Operation]`, `branches: [{id, name, forkedFromLamport}]` |
| **Peer** | `id`, `handle`, `colorIndex: 0..3`, `role: Host|Guest|Listener`, `caps: {audio, video, screen}` — runtime only, never persisted |
| **LyricTrack** | `lines: [{startTick, endTick, text, syllables:[{tick, text}]}]`, `linkedTrackId` — the Lyric Lane |

**Relationships:** Project 1—N Track · Track 1—N Clip · Track 1—1 DeviceChain ·
Track 1—N AutomationLane · Clip N—1 AudioSource ·
AutomationLane 0—1 Kata · Project 1—1 OperationLog.

⛔ **Every mutation is an `Operation`.** Undo, redo, collaboration, Session
Rewind and the authorship ledger are four readings of one log. Anything that
mutates state without producing an Operation is a bug, and a test walks the
mutation surface to prove none exists.

⚠ **What the merge adds, and where it is kept** (PART M):

| Data | Kept in | Rule |
|---|---|---|
| The bundled plugins' state (MIDI Master's styles, seeds and songs; Flipcopy's pages; Takelight's chain) | The project, as each plugin's own opaque chunk plus its identity record (§ 2.6) | The same as any hosted plugin: a missing one becomes a named placeholder that keeps its state |
| The stage's view (the track it follows, the instrument model, the camera and shot) and the sheets' view | The project, beside the panel layout | View state, never an `Operation`. A schema bump only if a field is persisted (FR-010) |
| Lessons' history and portfolio, the words kept by the lyrics dictionary (`words.json`), listening's calibration (`listen.json`) | **Wavelyne's data folder, never a project** | ⛔ **Lessons never change the producer's project** (Handscore FR-132): a lesson works in a scratch project of its own. Handscore's stores are copied in on first run, and the originals are never changed (owner, 2026-10-28, TASK-301 (l)) |
| A Song Mode song dragged in from MIDI Master | Ordinary tracks, clips, tempo map and markers | One `Operation` (TASK-361C); nothing of Song Mode lives in Wavelyne |

---

## 4. API Specification

There is no HTTP API. Two interfaces exist.

### 4.1 Tauri commands (UI → Rust)

| Command | Request | Response |
|---|---|---|
| `project_new / open / save / save_as / close` | `{path?}` | `ProjectSummary` |
| `project_apply_op` | `Operation` | `{ applied: bool, lamport }` |
| `project_undo / redo` | `{}` | `{ opId?, description }` |
| `history_scrub` | `{ lamport }` | `ProjectSnapshotDelta` |
| `history_branch` | `{ lamport, name }` | `{ branchId }` |
| `transport_play / stop / record / locate` | `{ tick? }` | `TransportState` |
| `transport_set_loop` | `{ start, end, enabled }` | `TransportState` |
| `audio_list_devices` | `{}` | `[AudioDevice]` |
| `audio_open_device` | `{ id, sampleRate, bufferFrames, api }` | `{ latencyMs, ok }` |
| `midi_inputs / midi_input_select / midi_input_status` | `{}` / `{ name? }` / `{}` | `[MidiPort]` / `MidiStatus` / `MidiStatus` — ⚠ **as built 2026-09-25**: one omni input, chosen by port name (`None` closes it) and kept in Rust-owned `midi.json`; notes, velocity and sustain only |
| `track_add / remove / reorder / set` | `{ … }` | `Track` |
| `clip_add / move / trim / split / fade / set` | `{ … }` | `Clip` |
| `device_add / remove / bypass / set_param / open_editor` | `{ … }` | `Device` |
| `plugin_scan_start / scan_status / list` | `{}` | `ScanProgress` / `[PluginIdentity]` |
| ~~`generator_run` · `song_generate` · `stem_to_generators`~~ | — | ⛔ **Void, never registered** (owner, 2026-09-03, kept by the merge 2026-10-28): generation is the bundled MIDI Master's, and Stem-to-Generators became the clip conversion (FR-074). A test asserts no generation command is registered, the score bridge's included (TASK-351) |
| `explorer_list / preview_play / preview_stop / index_status` | `{ path }` | `[Entry]` |
| `export_render` | `{ target: Master|Stems|Midi, format, path, range }` | `{ jobId }` |
| `room_create` | `{ handle, caps }` | `{ code, roomId }` (1–3 s) |
| `room_join` | `{ code, handle, caps }` | `{ roomId, peers }` |
| `room_leave / kick / set_caps` | `{ … }` | `RoomState` |
| `takeover_grant / revoke / grants / release` | `{ track, holder: PeerId }` | `Vec<Grant>` |
| `kumite_start / stop` | `{ order: Vec<PeerId>, me, origin, barsPerTurn, rounds }` / `{}` | `SeamState` — ⚠ **changed 2026-09-25 (CRB5)**: the battle is project state, committed by the host as an operation, so every machine holds the same one. `origin` is a tick sent as a string. `kumite_schedule` is **removed**: the seats and turns are read from `ArrangementView.battle` (`BattleView`) |
| `sync_introduce` | `{ from: PeerId, author }` | `Admitted` — each peer names its author over its own link when the link opens, so a battle can seat somebody before their first edit (CRB5) |
| `split_sheet` · `split_sheet_channels` | — | `SplitSheet` · `Vec<(AuthorId, PeerId)>` |
| `timelapse_start / stop / export` | `{ … }` | `{ path }` |
| `settings_get / set` | `{ … }` | `Settings` |
| `window_minimize / toggle_maximize / close` | `{}` | `{}` |
| The score bridge's one forwarding command (M2; its name is settled in TASK-351) | Handscore's envelope `{ id, command, args }`, as bytes | Handscore's `Response`, so the page's command names do not change. Only the commands of features that come in answer; the commands gate and the inventory count the forwarded set as Wavelyne's own |

### 4.2 Events (Rust → UI)

`transport.tick` · `meters.frame` *(shared-memory ring, not JSON)* ·
`peer.joined` / `peer.left` / `peer.op` / `peer.cursor` / `peer.chat` ·
`plugin.crashed` · `scan.progress` · `export.progress` · `record.level` ·
`project.dirty` · `room.state` · `kumite.turn` · `link.status`

### 4.3 Peer wire protocol (data channel, MessagePack)

`Hello{peerId, handle, colorIndex, wavelyneVersion, schemaVersion}` ·
`Op{operation}` · `Cursor{peerId, view, tick, trackId, x, y}` ·
`Chat{peerId, text, ts}` · `Presence{caps, muted, camera}` ·
`Grant{track, holder, revokedAt}` · `Turn{index, holder, fromTick, toTick}` ·
`ExplorerOffer{folderId, entries}` / `ExplorerRequest{fileId}` /
`ExplorerChunk{fileId, seq, bytes}` · `SignalRelay{targetPeerId, sdp|candidate}` ·
`Bye{reason}`

⚠ **As built, 2026-09-25** — the spec above is the plan, and the wire is not
MessagePack but a line format with twelve named relay kinds (`hello`, `offer`, `answer`, `bye`,
`roster`, `chat`, `cursor`, `op`, `snapshot`, `packs`, `take`, `author`). There is
no `Turn` message: a Kumite battle crosses as an ordinary `op` on the project's
battle target, so it is the same on every machine. `author` is new in the RC
review: each peer introduces its author once over its own link, and the kind
is never relayed.

⛔ **Every inbound message is schema-validated and bounds-checked before it
touches project state.** A peer is not trusted.

---

## 5. User Stories

**Foundation**

- As a producer, I want the window to be borderless with its own −, □ and ✕ so
  the app looks like one piece. *AC: dragging the titlebar moves the window;
  double-click maximises; the buttons match OS ordering conventions; the window
  restores its position and size per machine.*
- As a producer, I want a Settings modal that matches Freally MIDI Master's.
  *AC: same layout, tokens, sections and keyboard behaviour; Esc closes; changes
  apply live; settings persist per machine.*

**Making music**

- As a producer, I want to add unlimited audio and MIDI tracks. *AC: `T` adds
  audio, `M` adds MIDI; 200 tracks does not drop the UI below 60 fps.*
- As a producer, I want to drag a MIDI file from the File Explorer onto a MIDI
  track and audio onto an audio track. *AC: dragging MIDI over an audio track
  shows a "no" cursor and does nothing; drop position snaps to the grid; the
  clip is created as one undo step.*
- As a producer, I want a piano roll as capable as Ableton's. *AC: the full
  gesture set in FR-021.*
- As a producer, I want to record audio on Windows, macOS and Linux. *AC: arm,
  monitor, count-in, punch, and the take lands on the timeline; the take's
  waveform draws while recording.*
- As a producer, I want to generate drums in my project's key and tempo. *AC:
  the bundled MIDI Master, loaded from the browser on a MIDI track, follows the
  project's tempo map and meter; its part lands on the timeline as a clip,
  dragged or recorded, attributable in the ledger, undoable as one step.*
  ⛔ **Rewritten 2026-10-28:** this said *"one press"*, a Generate key of
  Wavelyne's own. There is none (owner, 2026-09-03, and kept by the merge).
- As a producer, I want a whole song from MIDI Master's Song Mode on my
  arrangement. *AC: dragging it in makes a track per part, the tempo map and
  the section markers, as one undo step; each part plays with MIDI Master's
  sound for it (FR-080–081).*
- As a producer, I want to load my VST3s and CLAPs. *AC: scan completes without
  blocking the UI; a crashing plugin is greyed out with a Reload button and the
  transport keeps running.*

**Collaborating**

- As a producer, I want to open a room and have a friend join from a Discord
  paste. *AC: code ready in ≤3 s; joining does not stop the transport; under 60 s
  end to end.*
- As a producer, I want to see and hear whoever is in the room. *AC: camera
  tiles at 320×180, Opus voice, per-peer mute, and my own preview.*
- As a producer, I want to hand someone one of my tracks. *AC: Takeover is
  scoped, revocable with one key, and everything they do is attributed to them.*
  ⛔ **Corrected 2026-09-10:** this said *"one undo step on my side"*, which
  contradicts § F-02 — *"never merge the holder's work into the owner's undo as a
  single opaque block."* ▶ `History::undo` walks only `standing[author]` and a
  gate pins that, so `Ctrl+Z` **cannot** reach a peer's work. Taking the track
  back is the affordance, not a key.
- As a producer, I want to run a beat battle in the DAW. *AC: bars and rounds
  configurable, each turn owning its own bars, and the whole battle plays back at
  the end.* ⛔ **Corrected 2026-09-10:** *"a shared clock"* was struck. There is
  none in this codebase, and a wall clock **cannot** be the enforcement boundary
  without diverging two projects silently. ⚠ *"The pen passes automatically"* is
  what disjoint windows mean — there is no pen to pass. ⚠ **End-of-battle
  playback is not built.**
- As a producer, I want to know who wrote what. *AC: the Split Sheet lists every
  contributor with per-part counts and an editable percentage, exported as
  Markdown, CSV or PDF.* ⚠ **Built:** the derivation, on screen, with undone work
  netted out. **Not built:** the editable percentage column and the three export
  formats.

**Playing, reading and learning** (the merge, from Freally Handscore — owner, 2026-10-27)

- As a learner, I want to see real hands play any MIDI track. *AC: pick a
  track and the stage shows its instrument and plays its notes from the
  playhead, through the tempo map, the loop and a scrub, at ≥ 60 fps median
  (FR-091–097).*
- As a songwriter, I want my parts as sheets. *AC: any MIDI track engraves as a
  staff, TAB or a drum sheet; the reader turns its own pages with the sounding
  note lit; the PDF carries every part and the full score (FR-105–110).*
- As a learner, I want lessons that hear me. *AC: a lesson listens through the
  input Wavelyne records from, grades by the bar and beat and names the fix,
  saves no audio, and never changes my own project (FR-111–118).*
- As a vocalist, I want a vocal chain that suits my recording. *AC: the bundled
  Takelight, inserted on the vocal track from the browser, keeps PDC and its
  state, and the tutorial shows how (FR-083–084).*

**Finishing**

- As a producer, I want to export to any format. *AC: master, stems and MIDI;
  format, bit depth and sample rate selectable; a determinate progress bar.*
- As a producer, I want a video of the session. *AC: Session Timelapse produces
  a playable file with chapter markers derived from what actually happened.*

---

## 6. Functional Requirements

Priority: **P0** = no v1.0.0 without it · **P1** = v1.0.0 target, cuttable ·
**P2** = post-1.0.

### Shell & window

| ID | P | Requirement | Acceptance |
|---|---|---|---|
| FR-001 | P0 | Borderless window with custom −, □/❐, ✕ | Buttons follow OS convention and order; drag region works; snap/aero-snap works; double-click maximises |
| FR-002 | P0 | Titlebar carries logo, menus, transport and master meter | Meter updates at frame rate from the shared-memory ring |
| FR-003 | P0 | Image-button row shows/hides every panel and modal | Each button is a lit/dim state, `aria-pressed`, tooltip, shortcut; state persists |
| FR-004 | P0 | Settings modal matching Freally MIDI Master's, plus DAW sections (Audio, MIDI, Plugins, Recording, Appearance, Language, Collaboration, Shortcuts, About) | Esc closes; live apply; per-machine persistence |
| FR-005 | P0 | Dark + light themes from `tokens.css` | Contrast test green in both; no hard-coded colour anywhere |
| FR-006 | P0 | 18 locales, English first, other 17 alphabetical, always | Locale parity test: identical keys, identical placeholders, no mojibake, no untranslated English copies |
| FR-007 | P0 | Splash: **the owner's Freally logo animation, centred, and nothing else** (owner, 2026-09-17: *"just play this gif here for like 3.5-4 seconds"*, *"have it center screen"*, *"nothing else around it"*). ⚠ Until 2026-09-17 it was a figure's leap and strike, the old name's mascot | Plays twice (about 3.9 s); `prefers-reduced-motion` gets a still and a progress line |
| FR-008 | P1 | Multi-window — editors, mixer and room detachable to a second display | Layout persists per machine |

### Project & editing

| ID | P | Requirement | Acceptance |
|---|---|---|---|
| FR-010 | P0 | `.wavelyne` save/load with schema version and bounds-checked chunks | A truncated or hostile file errors, never aborts |
| FR-011 | P0 | Autosave + crash recovery | Recovers to within 30 s of the crash |
| FR-012 | P0 | Unlimited undo/redo, every mutation an Operation | 10,000 operations stay under 200 MB and undo in < 16 ms |
| FR-013 | P0 | Arrangement view: unlimited tracks, zoom, scroll, snap, loop brace, markers, tempo & time-sig maps | 200 tracks × 2,000 clips holds 60 fps |
| FR-014 | P0 | Clips drawn from their own content — waveform for audio, notes for MIDI | Redraw on zoom stays under one frame |
| FR-015 | P0 | Move / copy / trim / split / fade / gain / loop / rename / colour clips | Each is one undo step; `Ctrl/Cmd`-drag copies |
| FR-016 | P0 | Track folders / groups with collapse | Group bus is a real bus with its own chain |
| FR-017 | P0 | Automation lanes on every parameter, including hosted plugins | Draw, pencil, line, curve; read/write/latch/touch modes |
| FR-018 | P0 | Comping with take lanes and crossfades | Choose per-region; comp is one undo step |
| FR-019 | P1 | **Shadow Takes** — unchosen takes are never deleted | Present after save/reload, collapsed by default |
| FR-020 | P1 | **The Cut** — a blade stroke splits every clip it crosses; the stroke angle sets the crossfade slope | One undo step for the whole stroke; a readout shows the resulting fade length |
| FR-021 | P0 | Piano roll: marquee, `Shift`+click, `Ctrl/Cmd+A`, `Esc`, edge-drag length, middle-drag move, `Ctrl/Cmd`-drag copy, `Del`, `Shift+D` duplicate after, `Ctrl/Cmd+D` duplicate in place, `↑↓` semitone, `Shift+↑↓` octave, `←→` nudge by snap, scale highlight/fold, note fold, invert, reverse, stretch, legato, quantize, humanize, transpose-to-scale, loop brace and clip markers honoured by playback | Every item is one undo step. **One gesture set across piano roll, drum grid and automation lane.** |
| FR-022 | P0 | Drum grid with the same gestures | Same shortcuts, same undo granularity |
| FR-023 | P1 | **Kata** — named reusable automation shapes, stampable, tempo-syncable, with per-instance amount and variance | Editing a Kata updates every stamp |
| FR-024 | P1 | **Session Rewind** — scrub the operation log; **Branch** forks the project | Scrubbing 10,000 operations stays interactive; a branch is a real alternate project |
| FR-025 | P1 | **Lyric Lane** — lyrics as a timeline lane, syllable-locked to the transport, punch-in auto-advances, lyrics stored with the take | Import `.txt`/`.lrc`; a comp carries its own lyrics |
| FR-026 | P2 | **Iaido** — one key collapses to the focused object and back | Restores scroll positions exactly |

### Audio, MIDI, mixing

| ID | P | Requirement | Acceptance |
|---|---|---|---|
| FR-030 | P0 | Audio device selection; WASAPI shared + exclusive, CoreAudio, ALSA/PipeWire | Reported latency matches measured within 1 ms |
| FR-031 | P0 | Audio recording, armed inputs, monitoring, count-in, punch in/out | Works on all three OSes |
| FR-032 | P0 | MIDI keyboard input, per-track channel filter, transpose, octave, pitch-bend range | Latency under one buffer |
| FR-033 | P0 | Mixer rack: unlimited channels, fader, pan, mute, solo, record-arm, sends, groups, master | Faders are realistic, draggable, `Shift` for fine, double-click to unity |
| FR-034 | P0 | Green→yellow→red metering, peak hold, latching clip indicator | Ballistics: instant attack, 300 ms decay, 1.5 s hold |
| FR-035 | P1 | True-peak, LUFS-I and LUFS-S on the master, plus the platform-target table | Numbers match a reference meter within 0.1 LU |
| FR-036 | P0 | Full plugin-delay compensation, including sandboxed plugins | A null test across a latency-reporting plugin cancels |
| FR-037 | P1 | **Masking Radar** — FFT-derived collision map between tracks, no ML | Clicking a collision selects both tracks and offers the EQ move |
| FR-038 | P0 | Freeze / bounce-in-place per track | Frozen tracks release their plugin sandboxes |
| FR-039 | P0 | Export: master, stems, MIDI; WAV/AIFF/FLAC/MP3/OGG; bit depth and sample rate; range | Determinate progress; cancellable |

### Plugins & instruments

| ID | P | Requirement | Acceptance |
|---|---|---|---|
| FR-040 | P0 | VST3 and CLAP hosting, out of process | Load, render, automate, save/restore state, open the native editor |
| FR-041 | P0 | Plugin scan in a throwaway process with timeout and blocklist | UI never blocks; a crashing plugin is quarantined and reported by name |
| FR-042 | P0 | A crashed plugin greys out with *Reload* | Transport and project survive |
| FR-043 | P0 | Stock effects: EQ, compressor, limiter, gate, saturation, chorus, phaser, flanger, delay, reverb, filter, utility/gain, stereo tools | Realistic knobs; every parameter automatable; both themes |
| FR-043A | P0 | **The device rack**: a card per device in chain order — reorder by drag, bypass, remove, open editor, preset name, reported latency | A hosted plugin can be seen, moved, bypassed and removed without opening its editor |
| FR-043B | P1 | **Stock note devices**: arpeggiator, chord, scale, velocity, note length, randomiser | Every one is automatable and obeys the chain's Note\* Instrument? Audio\* rule |
| FR-044 | P0 | Stock instruments: **Freally Secretarium** wavetable synth, a sampler, a drum sampler | Playable in the piano roll, from a MIDI keyboard, and by the bundled MIDI Master's parts |
| FR-045 | P1 | Knobs draw the curve they affect while held | Panel dims, curve draws, fades on release; obeys reduced motion |
| FR-046 | P1 | **Recipe strings** — a device's state exports as a short pasteable line | Pasting reproduces the device exactly; a malformed string errors safely |

### Generators — ⛔ none in Wavelyne; the bundled MIDI Master generates

⛔⛔ **Void since 2026-09-03, and the merge kept it so** (owner, 2026-10-28: *"keep the generators out of Wavelyne and ensure that we keep the song mode in MIDI Master to be able to drag into Wavelyne"*). FR-050–052 are **Freally MIDI Master's**, in the plugin shipped inside Wavelyne's installer (FR-076–081). FR-054 became the clip conversion (FR-074). FR-053, the explorer, was never generation and is built. The rows are kept as the record.

| ID | P | Requirement | Acceptance |
|---|---|---|---|
| ~~FR-050~~ | — | ~~Drums, Melody, Chords, Bassline, Countermelody on the timeline, in project key and tempo~~ | ⛔ Void: MIDI Master's (FR-079) |
| ~~FR-051~~ | — | ~~Song Mode — a full arrangement across all five parts~~ | ⛔ Void: MIDI Master's Song Mode, its songs dragged in (FR-080) |
| ~~FR-052~~ | — | ~~Per-track generator binding: model, seed, mood, pins, lock~~ | ⛔ Void: the plugin's own state (§ 3) |
| FR-053 | P0 | The Freally MIDI Master File Explorer window, feature for feature | Preview strip: full-width waveform, play/pause/stop, tracking playhead, click-or-drag to play from a point |
| ~~FR-054~~ | — | ~~**Stem-to-Generators** — audio → MIDI → role-split onto five generator tracks~~ | ⛔ Void (TASK-094–096): there are no generator parts to split into. The DSP lives on as the clip conversion (FR-074) |

### Collaboration

| ID | P | Requirement | Acceptance |
|---|---|---|---|
| FR-C01 | P0 | Create a room; a code is ready in ≤3 s with a *"preparing your code…"* state | Copy button says *"Treat this like a password"* |
| FR-C02 | P0 | Join by paste; peers three and four bootstrap over the existing data channel | One paste per joiner; works with the public broker switched off |
| FR-C03 | P0 | Presence: up to 4 peers, handles, fixed peer colours, live cursors in every view | A peer's colour is identical everywhere |
| FR-C04 | P0 | Operation sync with per-author undo | Your `Ctrl/Cmd+Z` never undoes someone else's work |
| FR-C05 | P0 | Text chat with history for the session | Survives a reconnect within the session |
| FR-C06 | P0 | Voice — Opus mono, echo cancellation, noise gate, per-peer mute, push-to-talk | Never auto-disabled to save bandwidth |
| FR-C07 | P0 | Camera tiles — VP8 320×180 @ 15 fps, self-preview, per-peer hide | Caps enforced in code |
| FR-C08 | P1 | Screen share — one presenter, 1440×900 @ 6–8 fps | Presenter handoff is explicit |
| FR-C09 | P0 | Connection failures diagnose specifically; Settings takes the user's own TURN and shows which STUN was contacted | No spinner-forever state |
| FR-C10 | P1 | **Takeover** — hand a track/device to a peer, scoped and revocable | Revoke is instant and one key |
| FR-C11 | P1 | **Shared File Explorer** — offer a folder, browse, audition, drag a file across | Per-folder grant, revocable, one transfer at a time, size-capped |
| FR-C12 | P1 | **Kumite** — bars, rounds, shared clock, automatic pen-passing, end-of-battle playback | Only the peer on turn may write, and only in their range |
| FR-C13 | P1 | **Split Sheet** — per-author contribution by part and bar count, editable %, export Md/CSV/PDF | Derived from the operation log, not re-entered |
| FR-C14 | P2 | **Bar-Ahead Jam** — remote input quantised to the next bar with a visible readout | Local monitoring stays instant |
| FR-C15 | P2 | **Listen-in** — audio-only spectators, capped and stated | The cap is shown in the UI |
| FR-C16 | P2 | **Phone control surface** over the same room | No app install; XY pad, faders, transport, second camera |

### Community & identity

| ID | P | Requirement | Acceptance |
|---|---|---|---|
| FR-060 | P1 | **Session Timelapse** — periodic frame capture, export with chapters | Playable file; capture costs < 1 % CPU |
| FR-061 | P1 | **Discord Session Cards** — one-key shareable PNG of the session | Tempo, key, track count, arrangement shape, optional room code |
| FR-062 | P1 | **In-app credits page generated from the build**, with a CI gate that fails on a non-free licence | The page cannot drift from the dependency graph |
| FR-063 | P2 | **The Dojo** — ear/EQ/compression training built from the open project | Fully offline, scored, no canned library |
| FR-064 | P2 | **Blade meter** — the master meter drawn as the blade, toggleable | Reads as accurately as the bar it replaces |
| FR-065 | P1 | **`.wavelyne` resolves as stems + MIDI** for someone without Wavelyne | A companion export produces a folder any DAW can import |

### PART M — the merge (owner, 2026-10-27/28; the roadmap's Phases M1–MV)

⛔⛔ **These are the merge's requirements, phase by phase.** Each one names its
**source**: a Freally Handscore FR (written *Handscore FR-nnn*, the numbers in
Handscore's `docs/prd.md`, read there and never written), a Freally MIDI Master
plan, a planned plugin's plan in its own folder, this roadmap's task, or the
owner's answer and its date. **Every one is P0 for the merged `v1.0.0`**: each
is a phase task before the beta's freeze (TASK-501). Rows marked *if* are P1,
because they wait on a question the owner has not answered yet. Each task is made
exact from its phase's questions-first task before any code moves. These rows
are what that task works from, not a contract that outranks the owner's answers.

⛔ **Two rules hold over every row.** **No generator in Wavelyne's own code**
(owner, 2026-10-28): the bundled MIDI Master generates, and nothing here calls
generation. **Never two of the same:** where something that comes in does what an
Wavelyne device already does, the two are measured and one is kept.

#### M1 — One engine, one tag · `v0.7.0` (nothing user-facing but the cursor and the toggles)

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-066 | P0 | **MIDI Master's shared crates at one tag**: `engine`, `synth`, `freally-library`, `freally-extract`, `freally-encode`, `freally-drag` and `freally-report` pinned by git tag. The vendored `synth/` and `factory/` gone | A render hash of every factory preset (a held note, a chord, a release) is identical before and after; `cargo tree -d` shows no second copy of a shared crate; `cargo deny` and the denylist green | `handoff-merge-plan.md` § 4; MIDI Master's TASK-237; TASK-211 → TASK-312–313; owner, 2026-10-27 (TASK-301 (b): this session may cut `shared/vN` tags) |
| FR-067 | P0 | **Handscore's pure crates inside, green**: `wavelyne-score` (from `handscore-core`, `v0.15.0`, `7949472`), `wavelyne-amp`, `wavelyne-studio` (from Handscore's working tree), `tools/drumsynth`, `tools/listensynth`. `unsafe` forbidden; its ts-rs exports in Wavelyne's bindings. **No generation module wired** | Their tests green in `cargo test --workspace`, clippy `-D warnings`; `wavelyne-studio`'s `no_alloc` test at 44.1/48/96 kHz; the modules only generation uses left out or unwired, listed in the Done block | `handoff-merge-plan.md` § 3, § 7; TASK-315–318; owner, 2026-10-28 (no generator) |
| FR-068 | P0 | **The version on the merged ladder**: `0.7.0`, below the shelved `1.0.0`. Tags are `vX.Y.Z`, then `v1.0.0-beta.N` and `v1.0.0-rc.N` | The version tests (a rung below the highest tag accepted); About shows `0.7.0`; the owner's installed `1.0.0` removed before `0.7.0` installs | Owner, 2026-10-27 (TASK-301 (a)); TASK-306, TASK-311 |
| FR-069 | P0 | **The fleet cursor**: a ring with a dot at its heart, from the cursor kit (`035d0c667378` or later), mounted before the first render. The system's arrow and hand never show, not for a frame. Every cursor that means something stays the system's | The kit's gate; no inline `cursor:` names the arrow or the hand | Owner, 2026-10-23 (the fleet rule); TASK-212A → TASK-339 |
| FR-070 | P0 | **Toggles under the pointer**: gray off, white off under the pointer, Freally green on with or without it. The on rule has its own `:hover` selector | `toggles.test.ts` (Flipcopy's), watched failing on one toggle left gold | Owner, 2026-10-23 (the fleet rule); TASK-212B → TASK-340 |
| FR-071 | P0 | **`coverage.json` started**: `e2e/app/coverage.json`, in Handscore's shape (`id`, `name`, `specs`, `tasks`), lists every feature Wavelyne has, one `@<area>.<feature>` entry each, with the task that built it. **Every closeout from here on adds its phase's features**, before `v1.0.0` and after | `check-app-coverage.mjs` in `ci:local`: ids unique and well-formed, every entry with a name and a task, every `@id` a closed phase names present. The list is read against this PRD's FRs and Phases 0–12's Done blocks | Owner, 2026-10-28 (*"i want every closeout to add the features that were added to "coverage.json" so that way when we get to v2.0.0 and v3.0.0 it will have them all as features to be tested"*); TASK-319A |
| FR-072 | P0 | **No private document reaches a docs site** (`check-no-private-docs.mjs`) | Its test: a planted private file name and a task id in a site page each fail it | Owner, 2026-10-12 (the fleet rule); TASK-341 |
| FR-073 | P0 | **The busiest project within budget on the shared synth** | The audio thread's time before and after FR-066, compared; a regression over 10 % fixed before the closeout | TASK-343 |
| FR-074 | P0 | **Clip conversion**: a right-clicked audio clip becomes its notes, and a MIDI clip becomes audio through its instrument, on `freally-extract`. This replaces FR-054 | The converted clip lands as one `Operation`; a clip with no notes found says so and makes nothing | Owner, 2026-09-03 (*"audio to midi and midi to audio that contains an instrument within the arrangement view when the audio/midi clip is right clicked"*); TASK-099A, TASK-150C → TASK-337 |
| FR-075 | P0 | **The acoustic pianos ring a released note out** until a pedal change damps it | A render's tail read back; the damper on a real pedal stays a `Live-To-Do.md` row | MIDI Master's pianos; TASK-150D → TASK-338 |

#### M2 — MIDI Master, Flipcopy and Takelight in the box · `v0.8.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-076 | P0 | **The three bundled plugins, installed for every DAW.** Wavelyne's NSIS and MSI installers put the **signed release** VST3 and CLAP of MIDI Master, Flipcopy and Takelight in `Common Files\VST3` and `…\CLAP`. Each is built by its own repo's release build and never rebuilt or forked here. A newer copy already installed is never downgraded. **Uninstalling Wavelyne leaves all three** | An installer test (each file lands, each version matches its pin, a newer one is kept); THE END-TO-END RELEASE BUILD's install, upgrade and uninstall steps with them in | Owner, 2026-10-28 (*"Installed for every DAW"*; uninstalling leaves them); TASK-361A |
| FR-077 | P0 | **Which ones ship**: `bundled-plugins.lock` holds each one's tag and each file's SHA-256. Until the beta, each one's newest tag. **From Phase MB on, each one's own `v1.0.0`**, and a gate refuses a beta, RC or stable Wavelyne that bundles any of them earlier | The gate's test: an Wavelyne `1.0.0-beta.1` with a pre-1.0 pin fails, and a hash mismatch fails | Owner, 2026-10-28 (*"Its own v1.0.0 first"*; Takelight *the same rule*); TASK-361B |
| FR-078 | P0 | **Stock plugins in the browser, with no Generate or Copy keys.** All three are known on a fresh profile without a scan | A fresh profile lists all three without a scan | Owner, 2026-10-28 (*"i think MIDI Master and Flipcopy should just be in the browser windows as stock plugins, i don't think i need the generate and copy buttons"*); TASK-361A |
| FR-079 | P0 | **MIDI Master hosted, hand in hand with Wavelyne**, on a MIDI track like any device. It follows Wavelyne's tempo and meter. Its parts reach Wavelyne's tracks as clips, dragged or recorded through *The plugin boundary*. Its state is saved in the project, and its window is parented like any hosted editor | Loaded from the bundled release plugin: it follows a tempo change, a part is recorded to a clip, and the project reopens with its state | Owner, 2026-10-27/28; MIDI Master's roadmap, its top section; TASK-361 |
| FR-080 | P0 | **Song Mode's whole song dropped onto the arrangement.** The type-1 `.mid` MIDI Master drags (a track per part, the tempo map, the section markers, the controllers) becomes tracks and sections, as one `Operation`. A single part dropped on a track stays a clip | A fixture type-1 file's tracks, tempo ramp and markers land to the tick; MIDI Master's real drag from its window is a `Live-To-Do.md` row | Owner, 2026-10-28 (*"keep the song mode in MIDI Master to be able to drag into Wavelyne"*); TASK-361C |
| FR-081 | P0 | **The sound kept across the drag**: each dropped part plays on Crucible with MIDI Master's preset for it, from the same factory library (FR-066). What the drag carries for that is agreed with MIDI Master's session | A dropped part with its preset renders the same as MIDI Master's render of it, within the factory's own tolerance | TASK-361D–E |
| FR-082 | P0 | **Flipcopy hosted**, on a track like any device. Its *Scan from track* captures 1–16 bars of Wavelyne's audio. Its printed pages (MIDI) and stems (audio) are dragged back onto Wavelyne's tracks as clips, and its state is saved in the project | Loaded from the bundled release plugin: a scan from a track, and a page's MIDI dropped back as a clip; the physical drag is a `Live-To-Do.md` row | Owner, 2026-10-28 (*"Flipcopy is staying just a plugin that works with Wavelyne, i do not want Flipcopy to be right inside of Wavelyne"*); TASK-361F |
| FR-083 | P0 | **Takelight hosted: Wavelyne's stock vocal plugin**, inserted on an audio track like any effect. Its sidechain is fed from another track for *Auto Key* from the beat. It reports its latency, so PDC holds, and its state is saved. No extra buttons | Inserted on a recorded vocal from the bundled release plugin: a chain loads, the PDC null test holds, and the project reopens with its state | Owner, 2026-10-28 (*"a vocal plugin that is a stock plugin that pairs well with vocal recordings"*); TASK-361H |
| FR-084 | P0 | **The tutorial**: finding the three in the browser; generating a song in MIDI Master and dragging it onto the arrangement; copying a loop to MIDI and back with Flipcopy; Takelight on a recorded vocal, with an artist, an era and a role chosen. In 18 languages and both themes, with reduced motion honoured. ☐ Its form (an in-app walkthrough, a docs-site page, or both) is asked in TASK-350 | Every step reachable and its target real; the locale gate | Owner, 2026-10-28 (*"i think i will have a tutorial or something so that flipcopy and midi master can be used within Wavelyne"*); TASK-361G |
| FR-085 | P0 | **Handscore's page through one seam.** Its bridge (`Bridge::handle`, `{id, command, args}`) sits behind one Tauri command, with its handlers re-pointed at Wavelyne's engine and project, and every mutation is an `Operation`. Its `ipc.ts` moves onto `invoke`, and its stores sit beside Wavelyne's. It moves onto **one UI kit**, Wavelyne's (Flipcopy's), with nothing of the second kit kept. The 18 catalogs are merged without the generation strings, and the 42 English lines that speak of a host DAW are rewritten | The commands gate (the forwarded set included); a mutation through the bridge is one undoable `Operation`; no generation command is registered; `check-ui-kit`; the locale gate | `handoff-merge-plan.md` § 3; TASK-351–354 |
| FR-086 | P0 | **One clock.** Handscore's looping clock does not come in. Everything its page shows reads Wavelyne's transport (PPQ 960 with its 2^16 subticks), its loop and its tempo map | A search test that no second scheduler exists | `handoff-merge-plan.md` § 6 (*the hard seams*); TASK-366 |
| FR-087 | P0 | **Intake: audio or MIDI into parts** (import, not generation). An audio file (WAV, AIFF, FLAC, MP3, M4A, OGG) keeps its melody, chords and bass and ignores the drums. A `.mid` is split into parts. Either becomes parts on tracks. The import overlay, the Audio ↔ MIDI blend and the match check fold into Wavelyne's drop and explorer | A rendered phrase's parts found by the corpus test | Handscore FR-033–036, FR-077; TASK-362 |
| FR-088 | P0 | **The hit-readiness grade**: A–F and out of 100, by craft rules, with drop and drop-out suggestions, read from any arrangement's sections. An analysis, never a generation | Craft's tests through Wavelyne's call | Handscore FR-121; owner, 2026-10-28 (kept); TASK-364 |
| FR-089 | P0 | **Drags out of the DAW**: a track, several tracks or the whole arrangement dragged to the OS or another app, as MIDI (a `.mid` per part, or type 1) or as audio with the mix kept (`freally-drag`) | The spool's files read back; the physical drop is a `Live-To-Do.md` row | Handscore FR-031, FR-109–110, FR-187; TASK-367 |
| FR-090 | P0 | **Exports carry hosted plugins**: a bounce, a stem and every master run each hosted plugin offline in its own process | The test plugin's signature in an export; the bundled MIDI Master playing a part is heard in the bounce | TASK-098 → TASK-368 |

#### M3 — The stage · `v0.9.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-091 | P0 | **three.js in the page without breaking the shell**: three `0.186` loaded only when the stage first opens; the 17 GLB models as resources; Handscore's WebGL fallback kept | Cold start unchanged (§ 7); the stage module evaluates under a frozen `Object.prototype` (watched failing on a planted prototype write) and under the CSP | Handscore FR-009, FR-045; TASK-371 |
| FR-092 | P0 | **The stage follows any MIDI track on Wavelyne's transport**: pick a track, and the stage shows its instrument's model and plays its notes from the playhead, through the tempo map, the loop and a scrub | The stage's note at a tick equals the track's | Handscore FR-002 (re-defined for a standalone DAW), FR-117; TASK-372 |
| FR-093 | P0 | **The pianos**: Grand, Acoustic, Upright, Honky-Tonk; the fingering planner and finger numbers 1–5; key-front labels (white keys, all keys, off); natural hands across the keyboard | The planner's fixtures (`wavelyne-score`) | Handscore FR-010–019; Handscore's TASK-386; TASK-373 |
| FR-094 | P0 | **The guitars**: steel, nylon, electric, muted, overdriven and distortion (through the amp, FR-099); strum and pick hands; slides, hammer-ons and pull-offs; left-handed players; the fret-wire choice; *Plays* (Chords, Melody, Counter) and *Backing* | The fret planner's fixtures | Handscore FR-056–068; TASK-374 |
| FR-095 | P0 | **The basses**: pluck (4 or 5 strings), slap, upright pizzicato | — its spec | Handscore FR-056, FR-060; TASK-375 |
| FR-096 | P0 | **The drums on stage**: the 16-pad controller, lit as it is hit and played by finger-drumming hands; the studio kit, played by sticks and feet with Handscore's sticking | The sticking planner's fixtures | Handscore FR-136–139, FR-148–150; TASK-376 |
| FR-097 | P0 | **The cameras and the shots**: Front, Top and Side (`V` / `Shift+V`, a 1.4 s glide); the hand shots; the quality presets (Auto's 2-second frame probe); skin tone | Every camera and shot in one pass | Handscore FR-013, FR-030; TASK-377 |
| FR-098 | P0 | **Handscore's sounds as devices, never two of the same**: the voice layer and its envelope editor (DAHDSR plus 16 breakpoints, tempo sync, A/B morph) and Granular, each measured against Crucible's and the strip's. What is kept becomes a device with a face, presets and automation, and what is not leaves | A render test per kept voice; `no_alloc` over each `process` | Handscore FR-089–090; TASK-378 |
| FR-099 | P0 | **The amp as a device** (`wavelyne-amp`), the rock guitars' crunch and high gain on any track, measured against Furnace and Baffle | `wavelyne-amp`'s tests | `handoff-merge-plan.md` § 3; TASK-379 |
| FR-100 | P0 | **The drum machine as an instrument**: 16 pads with up to 4 layers (velocity or round robin), per-pad envelopes, tune, filter, trim, fades, reverse, choke groups, mute and solo; the one-shots panel; Handscore's four synthesized electronic kits; the step sequencer folded into Wavelyne's drum grid; the Drum Map; the pad controller's Learn | Render tests (a choke cuts, a layer by velocity); measured against Skin, Bronze and Wavelyne's kits | Handscore FR-085, FR-138, FR-144–147, FR-152; TASK-380 |
| FR-101 | P0 | **Live keys and the whole of hardware MIDI**: the mouse on the 3D keys, the computer-keyboard row, a MIDI keyboard; the Chords toggle; transpose, bend range and velocity curve; **pitch bend, the mod wheel and pressure reaching every device and the stage** | `midiin` tests (bend, CC1 and channel pressure reach a device, no allocation); the hardware half a `Live-To-Do.md` row | Handscore FR-008; this repo's known gap (TASK-303); TASK-381 |
| FR-102 | P0 | **The instrument browser: all 1,648 instruments** (MIDI Master's 248 core and 1,400 expansion, `freally-library`): categories, folders, chips, virtualised rows, search and stars; moving onto an instrument plays the track's own MIDI through it; *save a sound*. **Wavelyne's own UI**, in its kit | Every instrument loads and sounds; every category walked | Owner, 2026-10-28 (*Wavelyne's own UI on `freally-library`'s browser and audition*); TASK-382 |
| FR-102A | P1 | *If* TASK-370 keeps it: **PACK**, up to 25 one-shots from any instrument, auditioned, swapped and exported (a MIDI Master tool, not a generator) | — its spec, if kept | MIDI Master's PACK; TASK-382 |
| FR-103 | P0 | **The genre defaults; no two alike in a set; a real piano** (Phase 10.6 carried) | As TASK-212 and TASK-213 say | This roadmap's Phase 10.6; MIDI Master's TASK-234–236; TASK-383 |
| FR-104 | P0 | **The stage under WebKit's rules, and for everyone**: where the engine cannot composite in 3D (`paints3d()`), it stands still and says why; a focus ring the engine would paint off its element is drawn by the element's own canvas; keyboard focus is told by the press. Every control is keyboard-reachable and named for a screen reader, reduced motion means no glide, in both themes | A test pinning each WebKit rule; axe over the stage, no violation | Owner, 2026-10-24 (the WebKit rules); charter rule 6; Handscore FR-043; TASK-385–386 |

#### M4 — Sheets · `v0.10.0` (*never notation* reversed — owner, 2026-10-27)

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-105 | P0 | **Engraving any MIDI track** (VexFlow): treble, bass or grand staff from the track's range; key and time signatures from Wavelyne's maps; ties, tuplets, rests; rehearsal marks from the arrangement's markers or sections; multi-measure rests; pages like paper (a title, *page n of N*) | The engraving fixtures; a 4/4 → 7/8 → 3/4 song engraved bar for bar | Handscore FR-025–026, FR-074; owner's instruction 159, confirmed 2026-10-27 (TASK-300); TASK-391 |
| FR-106 | P0 | **TAB and drum sheets**: six-string TAB with chord diagrams and strum arrows, four-line bass TAB, drum sheets with R / L / RF / LF sticking | The fixtures | Handscore FR-061, FR-140, FR-154; TASK-392 |
| FR-107 | P0 | **The sheet tray**: a chip per track (solo, mute, lock, a drag grip), *Drag all*, the full score and the Audio ↔ MIDI slider, in its own band, never over the view. ⚠ The roadmap's TASK-393 also lists *re-roll*, which is generation: it stays out (no generator in Wavelyne; owner, 2026-10-28) | Every chip control worked | Handscore FR-029; Handscore's TASK-384; TASK-393 |
| FR-108 | P0 | **The reader**: click a sheet or press 1–4 to open it full width; its pages turn by themselves; the highlight is always the sounding note; the section navigator; Esc goes back | The note lit at a tick is the one sounding | Handscore FR-027, FR-029; TASK-394 |
| FR-109 | P0 | **One lyrics feature**: Wavelyne's Lyric Lane and prompter (FR-025) and Handscore's lyrics made one. Syllables (`-` splits, `_` holds), the fit check, stress marks, rhyme colours and scheme labels, the flow grid and *Rap it*, the lead sheet. The dictionary: 327,395 words; Tab completes, a word is corrected as it ends, and Shift+Tab or ✓ keeps a word in `words.json` | The dictionary's tests (12 misspellings, under 5 ms a suggestion) | FR-025; Handscore FR-091–093, FR-128, FR-130–131; TASK-395 |
| FR-110 | P0 | **The PDF**: a cover page (key, tempo, bars, note counts), the credits (writers, vocalists, producers, samples, label, from the Ledger's authorship where it knows them), every part and the full score; print | The PDF parses with every page | Handscore FR-075; TASK-396 |

#### M5 — Lessons · `v0.11.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-111 | P0 | **The lesson engine and its 15 courses**: Piano, Reading, Rhythm, Ear, Theory, Songwriting, Lyrics, Rap & Flow, Arrangement, Mixing, Finger Drumming, Drum Kit, Guitar, Classical Guitar, Bass. The day player: the course map; Wait, In time, Perform and Ask checks; hands separately; the A/B loop; the tempo ladder; mastery and spaced review; *Continue* resumes exactly | The lesson engine's tests (`wavelyne-score`); a day walked in each of the fifteen | Handscore FR-094–100, FR-103, FR-122–127, FR-135, FR-143, FR-155; TASK-401 |
| FR-112 | P0 | **Lessons never change the producer's project.** A lesson works in a scratch project of its own, and its making steps open the DAW's own tools there: the arrangement, the mixer, the piano roll, and the bundled MIDI Master where a step generates | A lesson run leaves the open project byte-identical | Handscore FR-127, FR-132; TASK-400, TASK-402 |
| FR-113 | P0 | ***Show me***: the stage plays a step before you do, grading nothing | — its spec | Handscore's PRD § 6, *Lessons*; TASK-403 |
| FR-114 | P0 | ***Read Aloud***: the lesson spoken by **the OS's own voices** (no model shipped, charter rule 2), with the karaoke highlight and the reader bar (rewind, play, stop, fast-forward, pace, voice) | No voice model in the build (the denylist) | Handscore FR-101–102; TASK-404 |
| FR-115 | P0 | **Live listening through Wavelyne's input.** Handscore's own capture is retired: the lesson hears the input Wavelyne records from, at the latency it already measured. Pitch and onsets, chords, the kit's strokes, rap syllables; latency calibration; the tuner (A4 415–466 Hz); lessons marked *judged by ear*; the privacy light; **no audio ever saved** | Synthesized fixtures (`listensynth`), never recorded; a privacy gate (Handscore's `check-listen-private.mjs`) | Handscore FR-157–166; TASK-405 |
| FR-116 | P0 | **The grade**: feedback that names the bar, the beat and the fix; a creative target marked *intended*; the grade coaching the courses | — its spec | Handscore FR-097, FR-133; TASK-406 |
| FR-117 | P0 | **History and the portfolio** in Wavelyne's data folder: progress and clocks, the working song and its notebook pages, named versions with their diffs, the lead sheet. **Handscore's stores are brought over on first run**: found in Handscore's data folder and copied in, the originals never changed | A first run over a fixture Handscore data folder copies every store and changes none | Handscore FR-100, FR-129, FR-131; owner, 2026-10-28 (TASK-301 (l)); TASK-407 |
| FR-118 | P0 | **The classics and the passages**: Handscore's 62 public-domain songs (only their chords may be dragged) and its passages, opened as lesson material or as a project. Re-Dream of a classic goes through the bundled MIDI Master or is left out | — its spec | Handscore FR-037–038; TASK-408 |

#### M6 — The studio's own · `v0.12.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-119 | P0 | **Never two of the same**: each of `wavelyne-studio`'s overlapping modules (eq, de-esser, gate, glue, saturation, limiter, loudness, delay, reverb, width) measured against Wavelyne's device (aliasing, THD, the standard's test cases, CPU, latency); one kept, the other's code removed | The table in the Done block | `handoff-merge-plan.md` § 7; TASK-411 |
| FR-120 | P0 | **Pitch moves on an audio clip**: a span chosen on the waveform moved ±12 semitones and ±50 cents, **formants kept** (TD-PSOLA from a YIN track), worked out off the audio thread, as one `Operation` | The formant test on a 110 Hz "ah", with a chipmunk control that must fail it | Handscore FR-178; TASK-412 |
| FR-121 | P0 | **Pitch-preserving stretch**: a clip's tempo changed without its pitch (warp markers stay Part II's TASK-173) | — its spec | TASK-173 (its half), TASK-413 |
| FR-122 | P0 | **Every device face drawn live**: the analyser and the gain-reduction needle live; every effect card draws what it does and the sound moving through it; the audio thread copies a shown card's signal without allocating | `no_alloc` over the copy | Handscore FR-171 (its TASK-396); TASK-414 |
| FR-123 | P0 | **The doubler** as a device: 1–4 voices, detune, delay, spread, mix; seeded, so a print is the same every time | Two prints byte-identical | Handscore FR-175; TASK-415 |
| FR-124 | P0 | **The ducker, keyed by another track**: a sidechain input in the graph (the key track chosen by name), depth, threshold, attack, hold, release and the key's high-pass; PDC kept across the key | The PDC null test across the key | Handscore FR-176; TASK-416 |
| FR-125 | P0 | **A master for each destination**: tick destinations from the platform table (FR-035's, extended: each row's loudness, ceiling and file, with its source and date); one master each from the same mix, exported together | Each master measured against its row | Handscore FR-181; TASK-124, TASK-417 |
| FR-126 | P0 | **The car and phone checks, and *hear it as***: every master checked as a phone and a car would play it, with Finalcheck's Speaker Lens profiles (laptop, a small Bluetooth speaker, earbuds, flat); level-matched A/B; monitoring only, never bounced | A bounce never carries a check's sound | Handscore FR-182; Freally Finalcheck's `product-roadmap.md`; TASK-418 |
| FR-127 | P0 | **The Loudness Staircase and the Spec Gate**: per-section loudness from the arrangement's sections (a target, a tolerance, the chorus-over-verse margin); the Spec Gate over the exported file (13 rule kinds, a gain-fix solver, editable targets) with an HTML, JSON or PDF report | Each rule kind's fixture | Freally Finalcheck's `product-roadmap.md` § 1–15; TASK-419 |
| FR-128 | P0 | **A suggestion on every card, and *Mix it for me***: each card measures what it is given and suggests, with Apply; one key sets the whole mix and master for the ticked destinations, as one undoable `Operation`. **By rule and measurement, no model** (charter rule 2) | One undo reverts the whole of *Mix it for me* | Handscore FR-183–184; TASK-420 |
| FR-129 | P0 | **Exports past ten minutes**: the cap lifted, the writer streaming to disk | An export past ten minutes written as it renders, its memory flat | TASK-422 |
| FR-130 | P0 | **The strip's knobs, one set**: Handscore's Granular and strip compressor against Wavelyne's seven knobs (TASK-410's answer) | — the answer's spec | Handscore FR-089, FR-104; TASK-423 |

#### M7 — MixSir paired · `v0.13.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-131 | P0 | **MixSir paired and shipped**: the QR drawn with `qrcode`; the sidecar shipped; the phone's browser downloads the master and the stems as files that still play off the network, mixes them (gain, pan, mute, solo) and exports locally; the live stream at the desk. Where MIDI Master's own MixSir lets the phone generate, it asks the bundled MIDI Master, never a generator of Wavelyne's | A paired phone's downloads play with the network off (a `Live-To-Do.md` row for a real phone) | Owner, 2026-10-28 (TASK-301 (d)); MIDI Master's `build-mixsir-prompts.md` § 0; Handscore FR-191–192; TASK-194, TASK-437 |

#### M8 — Device wave 1, the low end and the groove · `v0.14.0`

Each plan's Must-Haves are the spec, read in its own folder and never written there. Whatever only made sense inside another DAW gives way to the DAW's own routing: a plugin's shared-memory link, a virtual MIDI port, a lookahead reported for MIDI the DAW can read ahead.

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-132 | P0 | **The low-end core**: a 24-band log filterbank (25–320 Hz), per-band envelopes and T20 decay, onset detection, YIN pitch (`wavelyne-studio`'s, not a second one) | The plan's acceptance | Freally Lowend's `product-roadmap.md`; TASK-441 |
| FR-133 | P0 | **Kick Handshake**: the bass ducked by the kick's own spectrum, the kick chosen as a sidechain key (FR-124's routing): Spectrum or Bell, Tune-in, Depth 0–24 dB, Width Q, Follow, Hold, Range Lock, lookahead 0–5 ms (reported to PDC), Mid-only; 8 presets | PDC holds; no allocation | Freally Lowend (FR-001–048 there); TASK-442 |
| FR-134 | P0 | **Reese Phase Rotator**: a mono-safe reese, 2–8 voices, ±35 cents, 4–12 all-pass stages, rate free or synced, crossover 40–300 Hz, Width 0–150 %, Mix, Weight; 8 presets | The plan's acceptance | Freally Lowend; TASK-443 |
| FR-135 | P0 | **Sub Matchmaker**: kick and bass pairs ranked (interval, roughness, low-frequency overlap, decay fit), the retune given in cents, a pair auditioned. ☐ An explorer panel or a device (TASK-440) | The ranking's fixtures | Freally Lowend; TASK-444 |
| FR-136 | P0 | **Feel's format and engine**: `.feel.toml` (per lane and step, `offset_ms` and `vel_ratio`, 12 or 16 steps); each offset scaled by the tempo ratio to the lane's exponent, two feels blended; the 40 feels, ☐ written by the owner or drafted for his approval (TASK-440), with a provenance gate (no imported template) | The engine's fixtures; the provenance gate | Freally Feel's `product-roadmap.md` (FR-001–016 there); TASK-445 |
| FR-137 | P0 | **Feel as an instrument, a note device and an editor**: its 12-lane synthesized kit; a note device that re-times the drums before it (clip MIDI read ahead with no latency, live input with the lookahead); feel A and B, Blend, Depth, per-lane offsets, a user library, a feel printed to a MIDI clip | No latency on clip MIDI | Freally Feel; TASK-446–447 |
| FR-138 | P0 | **Chorder** as a note device: a three-zone map, 24 or more chord shapes, latch, strum 0–60 ms, nearest-note voice leading, the inversion selector, a user chord library; 12 presets; large targets, keyboard and switch-scanning control | The voice-leading fixtures; the a11y suite | Freally Playmaker's `product-roadmap.md` (FR-040–046 there for its access rules); TASK-448 |
| FR-139 | P0 | **Slide** as a note device: seven placement rules, slide time 5 ms–2 s or synced, six curves, a 1–4-bar Slide / Hold / Skip lane, 14-bit bends, the bend-range handshake (RPN) with Wavelyne's instruments and hosted ones, legato, Clamp or Split past the range; Chorder's bass feeding it; 12 drill presets | A bend's range agreed by RPN with a hosted test instrument | Freally Playmaker; TASK-449 |

#### M9 — Device wave 2, the sound designer's instruments · `v0.15.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-140 | P0 | **Klaxon's siren and its sounds**: Police Wail, Air-Raid, Two-Tone, Dub; band-limited oscillators; the rotor's inertia (spin-down 0.2–12 s); the alarm-pattern sequencer; two ADSRs, three LFOs, a 16-step modulation sequencer and a 12-slot matrix; 60 or more presets and 12 rotor models, a render the same every time | Two renders byte-identical; aliasing under the plan's bound | Freally Klaxon's `product-roadmap.md` (FR-001–016 there); TASK-461, TASK-463 |
| FR-141 | P0 | **LADDER and the tape delay** as an audio effect: 1–512 dispersive all-pass stages, the dispersion curve, feedback with a limiter inside the loop, the stereo offset; the tape delay (1 ms–2 s, wow and flutter) | Feedback never exceeds the limiter's ceiling | Freally Klaxon; TASK-462 |
| FR-142 | P0 | **Stratum**: up to 8 sample layers; the grain engine (pitch and time apart, three interpolation tiers); the drill, Erosion, Uplift, Fold, Fault, Unconformity; 16 voices; seeded; the cross-section drawn live (it stands still under WebKit's rules where it must); samples from the explorer, relinked or embedded, a 1 GiB budget shown; 12 factory presets from synthesized layers. ☐ Per-note expression (Wavelyne's note-expression lanes, or Part II's TASK-184 moved in) at TASK-460 | Seeded renders byte-identical; no allocation | Freally Stratum's `product-roadmap.md` (FR-001–022 there); TASK-464–466 |
| FR-143 | P0 | **Downpour**: rain (Marshall–Palmer drop sizes, Poisson arrivals, 8 surfaces, Minnaert bubbles), thunder (a drawn lightning path, ISO 9613-1 air absorption) and wind; the storm map; played by notes and CC1 / CC11 / CC74 and bend; three stem outputs as a render option; 60 or more presets; Draft, Normal and Ultra, its tables built off the audio thread. Nothing loops and no sample is used. **Stereo**, unless the owner lifts surround (TASK-460) | No dropout while a table builds | Freally Downpour's `product-roadmap.md` (FR-001–023 there); TASK-467–469 |

#### M10 — Wave 3, capture and find · `v0.16.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-144 | P0 | **Backroll, the last minutes always**: audio input and MIDI held in RAM (30 s to 60 min) with a live waveform; one key saves all, the last N seconds or a selection **as a clip on a track** (or a WAV with BWF timestamps); capture Always, while Playing or while Armed; the gate, auto-calibrated; MIDI captured to a clip | A capture saved as a clip at the right tick | Freally Backroll's `product-roadmap.md` (FR-001–030 there); TASK-481 |
| FR-145 | P0 | **Backroll's trust rules**: an indicator that cannot be hidden while capturing, a panic wipe, silent during offline bounces, the input's permission asked, the RAM it holds shown | A bounce while capturing carries nothing of it | Freally Backroll; TASK-482 |
| FR-146 | P1 | **Backroll's triggers**: the in-app key, a MIDI foot-switch, and the global hotkey *if* TASK-480 allows one outside the window | The foot-switch half a `Live-To-Do.md` row | Freally Backroll; TASK-483 |
| FR-147 | P0 | **Doppel, find similar in the explorer**: a sample or a MIDI loop as the reference; the tiers (metadata; BLAKE3 of the file and of its decoded audio; envelope correlation; landmark hashing; ratio hashes for pitch and stretch); MIDI by step-grid edit distance and IOI DTW; a score out of 100 with a plain reason; A, B and A+B preview; scans on a worker pool, never the UI or audio threads; ☐ the store (TASK-480); a synthesized corpus, never downloaded | The corpus's recall and false-positive rates against the plan's | Freally Doppel's `product-roadmap.md` (FR-001–046 there); TASK-484–486 |

#### M11–M18 — The flagship standard (owner, 2026-10-31; the roadmap's *⛔⛔ THE FLAGSHIP STANDARD*)

Every stock device as good as the most famous plugin of its kind, under Wavelyne's own name, face and code; a new device only where nothing on the roster matches (*never two of the same*). The spec is `build-prompts-guide.md` § F-39–§ F-48; each FR names its tasks and its **register row** (§ F-40, counted by TASK-602), and the register's own rows are the acceptance for *every feature of the reference*. ⛔ The clean-room rule holds everywhere: features, workflows, ranges and measured behaviour may match; code, names, looks, presets, samples and manual text never. Sounds and presets come from MIDI Master's library by tag or from code (rule 5). The roster is **89 devices before M11**, **91 after it** (Wavelyne Sub, Wavelyne Width).

##### M11 — The flagship standard and the low-end pair · `v0.17.0`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-192 | P0 | **The register, counted**: every reference's current version, feature list (from its own manual) and factory preset count, each dated and sourced, mapped to its Wavelyne device and phase; a feature only a model can do marked *in-house model* or *gap* with its reason; a count no maker publishes carried as *provisional* until the owner counts it | `check-flagship-register.mjs`: a device with no row fails, a count with no date or source fails, a phase's devices short of their count fail at its closeout | § F-40, all rows; TASK-602 |
| FR-193 | P0 | **The clean-room gate**: the denylist grown with every register row (brands, products, modules, modes, distinctive controls, the hardware names); the grep over device names, preset names, every UI string in the 18 locales and the docs site's pages | A planted reference preset name, hardware UI string and mode name each fail it; the tree passes | § F-39, § F-40 (every row); TASK-603 |
| FR-194 | P0 | **The preset gate**: every factory preset renders its category's test phrase clean (no NaN, no denormal stall, no clip), sits in its category's loudness window, is no near-copy of another, carries tags and macros, has a name of ours and a provenance of `midi-master-library@<tag>` or `code:<generator>` | A silent, a clipping, two near-identical presets and an outside provenance each fail it | § F-48; TASK-604 |
| FR-195 | P0 | **Wavelyne Sub** (new): the tracking sub (the studio's one YIN, Hz or note readout, gain −60…+12 dB, attack, decay, Align phase-locked to the source's fundamental, Low Mute, solo); the band sub (Freq, Width, Smooth, octave or semitones, polarity, mono or stereo, Best/Balanced/Light, each its own pitch shifter); Tone (Tube, Tape, Transistor, Rectifier; oversampling); Steady (spectral compression under ~150 Hz, automatic make-up); the detector's range, Blend, in and out levels with meters, Bypass; the 10–320 Hz analyser whose resolution never changes the sound | The tracking sub within ±1 ¢ of a gliding 808; Align's sum never below the source at its fundamental; the band sub an octave down within 1 ¢; Steady's variance under 150 Hz down ≥ 6 dB; `no_alloc`; its library to the register's count through the preset gate | § F-40 *Bassmaker*; § F-41; TASK-605–607, TASK-612 |
| FR-196 | P0 | **Wavelyne Width** (new): three bands on movable Linkwitz–Riley 24 dB/oct crossovers (400 Hz, 4 kHz), width 0–200 % per band, Strength, band solo, the width added to the side only (a decorrelated copy of the mid), mono and stereo sources; Stereo, Side and Mid monitoring, automatic level match, Power, a correlation meter and a goniometer | `(L+R)` out equals `(L+R)` in within −120 dB at every setting; the crossovers flat within ±0.05 dB; the Side monitor nulls against out − in; its library to the register's count | § F-40 *Bandwidth*; § F-41; TASK-608–609, TASK-612 |
| FR-197 | P0 | **The pair, linked**: one crossover shared by Sub and Width, on one track or across tracks by name (TASK-600 (d)); Width never widens below it; each face shows the other's band; *Insert the pair*; pair presets holding both; the link one undoable `Operation` | The low band's correlation 1.0 under the link with Width at 200 %; a pair preset round-trips; the PDC null test with both on a track | § F-41; TASK-610, TASK-613 |
| FR-198 | P0 | **The phone's *Generate***: the paired phone presses the bundled MIDI Master's own Generate through its command door (a hidden stepped parameter, `Generate` in `Freally Door v1`, built by MIDI Master's session); the key shown only when the hosted MIDI Master has the door. ⛔ Wavelyne generates nothing (*THE MERGE*); Wavelyne opens MIDI Master's window before it presses (the door's first rung acts through its page), and the take is undone in MIDI Master's own history — a plugin's state never goes on Wavelyne's undo stack | The relay's tests against a stand-in plugin that has the door and one that has not; the real sidecar driven: door shut, opened, pressed, refused without the token | TASK-437N → TASK-617 |
| FR-199 | P0 | **Per-note expression for hosted plugins**: a note's own pressure and timbre (the roll's per-note Mod Y and Mod X), its own bend, and a step's fine pitch and pan reach a hosted VST 3 as note expression (pressure as poly pressure) and a CLAP plugin as note expressions, each strike on its own note id; ⛔ a plugin that takes none hears what it always did — never a note's expression smeared across the channel — and a MIDI-only CLAP gets a note's pressure as poly aftertouch | Each expression arriving on its own strike's note id at a stand-in plugin (VST 3), on CLAP's events; the block's note-offs never pushed out by expressions | TASK-437T → TASK-618 |

##### M12–M18 — planned (each phase's first task asks the owner before it is built)

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-200 | P0 | **Whetstone, upgraded**: the register's EQ features (bands, every shape, slopes to brickwall, per-band stereo placement, three phase modes, dynamic and spectral-dynamic bands, character, sketch, match, grab, collisions, the instance list, piano display, auto gain) | Its register row, feature by feature | § F-40 *Pro-Q 4* and its EQ rows; § F-42; TASK-621 |
| FR-201 | P0 | **Vise, upgraded**: compressor styles of ours, knee, range, lookahead, hold, sidechain EQ and key, M/S, parallel mix, the level and reduction history | Its register row | § F-40 the compressor rows; TASK-622 |
| FR-202 | P0 | **Weld, upgraded**: the console bus compressor's ratios, attack and release, sidechain high-pass, mix and the mastering bus features | Its register row | § F-40 the bus-compressor rows; TASK-623 |
| FR-203 | P0 | **Ceiling, upgraded**: limiting algorithms named ours, true peak, oversampling, loudness targets, unity-gain listening, dither | Its register row | § F-40 the limiter rows; TASK-624 |
| FR-204 | P0 | **Strata, upgraded**: up to six bands, three crossover phase modes, floating bands, compression and expansion both ways, a key per band | Its register row | § F-40 the multiband rows; TASK-625 |
| FR-205 | P0 | **Quench, upgraded**: single-voice and all-round detection, split-band or wideband, lookahead, stereo link | Its register row | § F-40 the de-esser rows; TASK-626 |
| FR-206 | P0 | **Parry, upgraded**: gate, expander and ducker styles, range, hold, lookahead, hysteresis, key filter | Its register row | § F-40 the gate rows; TASK-627 |
| FR-207 | P0 | **Guard, upgraded**: the same as Parry's where it applies | Its register row | § F-40 the gate rows; TASK-627 |
| FR-208 | P0 | **Temper, upgraded**: the passive program EQ's curves modelled, the make-up stage, an air shelf | Its register row | § F-40 the program-EQ rows; TASK-628 |
| FR-209 | P0 | **Hilt, upgraded**: the console channel strip's EQ families (described generically), proportional Q | Its register row | § F-40 the channel-strip rows; TASK-629 |
| FR-210 | P0 | **Peen, upgraded**: attack and sustain over up to four bands, spectral transient shaping | Its register row | § F-40 the transient rows; TASK-630 |
| FR-211 | P0 | **Wavelyne Resonance** (new): *Tame* (resonances cut only while they ring) and *Balance* (masked detail up, the dominant tamed, by a hearing model in DSP) | Its register rows | § F-40 the resonance rows; § F-42; TASK-631–632 |
| FR-212 | P0 | **Stance, upgraded**: Width's width algorithm if measured the better (TASK-600 (c)); phase rotation and mono fold kept | The measurement in the Done block | § F-40 the imager rows; TASK-633 |
| FR-213 | P0 | **The saturators, upgraded** (Rasp, Triode, Oxide, Shear and the multiband saturator TASK-640 places) | Each one's register row | § F-40 the saturation rows; TASK-641 |
| FR-214 | P0 | **The echoes, upgraded** (Spool, Relay) | Each one's register row | § F-40 the delay rows; TASK-642 |
| FR-215 | P0 | **The reverbs, upgraded** (Chamber, Foil, Vault) | Each one's register row | § F-40 the reverb rows; TASK-643 |
| FR-216 | P0 | **The modulation effects, upgraded** (Shoal, Veer, Comb) | Each one's register row | § F-40 the modulation rows; TASK-644 |
| FR-217 | P0 | **Edge, Sparks, Wear and Feint, upgraded** | Each one's register row | § F-40 their rows; TASK-645–647, TASK-652 |
| FR-218 | P0 | **The amp line, upgraded** (the Guitar Amp, Baffle) | Its register row | § F-40 the amp-suite rows; TASK-648 |
| FR-219 | P0 | **Wavelyne Shaper** (new): a stack of drawn-curve shapers (volume, pan, filter, time and more) | Its register row | § F-40 the shaper rows; § F-43; TASK-649 |
| FR-220 | P0 | **Wavelyne Voice Changer** (new): pitch and formant apart, robot, scale quantize, drive, mix, a low-latency mode | Its register row | § F-40 its row; TASK-650 |
| FR-221 | P0 | **Wavelyne Echo Reverb** (new): a feedback network of long delays, its modes to the reference's count | Its register row | § F-40 its rows; TASK-651 |
| FR-222 | P0 | **Wavelyne Wavetable** (new): the voice engine, wavetable, sample, granular and spectral modes, the table editor, the mixer and routing, two filters, modulation, the arpeggiator and clip sequencer, the effects rack of Wavelyne's own devices, microtuning, layers and MPE | Its register row; its budget | § F-40 the wavetable-synth rows; § F-44; TASK-661–675 |
| FR-223 | P0 | **Wavelyne Analog** (new): zero-delay-feedback component models of oscillators and filters | Its register row; its budget | § F-40 the analog-synth rows; TASK-681–682 |
| FR-224 | P0 | **Crucible, upgraded**: four layers per patch, the matrix, the multi of eight parts | Its register row; its budget | § F-40 the layered-synth rows; TASK-683–684 |
| FR-225 | P0 | **Quiver, upgraded**: every instrument preset browsed by type, genre and character, eight macros, a two-part multi | Its register row | § F-40 its row; TASK-685 |
| FR-226 | P0 | **Armory and Flint, upgraded**: groups with start conditions, the mapping editor, without scripting | Their register row | § F-40 the sampler rows; TASK-686 |
| FR-227 | P0 | **The drum devices, upgraded** (Bench, Skin, Bronze, Sideband) | Each one's register row | § F-40 the drum rows; TASK-687 |
| FR-228 | P0 | **The simple-instruments shelf** | Its register row | § F-40 its row; TASK-688 |
| FR-229 | P0 | **Wavelyne Retake** (built in from Freally Retake by tag) | Retake's own specs, named in `coverage.json` | § F-45, § F-46, § F-49; TASK-712–718 |
| FR-230 | P0 | **The in-house model rules as gates**: every model file under `models/` with its provenance record; any other ML crate or model file fails the build | A planted model file with no record fails | § F-47; TASK-721 |
| FR-231 | P0 | **The training data, made here**: multitracks rendered from MIDI Master's library and code, stems known exactly, on Retake's corpus generator by tag | Its provenance records | § F-47; TASK-722 |
| FR-232 | P0 | **The separation model**, trained here, measured on held-out renders | The measurement in the register | § F-47; TASK-723 |
| FR-233 | P0 | **Wavelyne Master** (new): a mastering chain of Wavelyne's devices, the assistant (rules first), the stem features, the remaining modules accounted for | Its register rows | § F-40 the mastering rows; TASK-724–727 |
| FR-234 | P0 | **Sift, upgraded**: the repair suite's modules | Its register row | § F-40 the repair rows; TASK-728 |
| FR-235 | P0 | **Wavelyne Spectral Editor** (new): a clip as a spectrogram, selections, attenuate, replace and interpolate | Its register row | § F-40 its row; TASK-729 |
| FR-236 | P0 | **Quarry and the mix**: unmasking and the mix assistant, rules first | Its register row | § F-40 its row; TASK-730 |
| FR-237 | P0 | **The note devices, upgraded** (Stack, Weave, Revoice, Runner and the rest TASK-740 names), with no generator built in | Each one's register row | § F-40 the chord and arpeggiator rows; TASK-741 |
| FR-238 | P0 | **The signature effects, the racks and the utilities** closed against their nearest references or kept their own | Each one's register row or its *kept* line | § F-48 *The sweep*; TASK-742–743 |
| FR-239 | P0 | **Every factory library matched** and through the preset gate; every preset name screened | `check-flagship-register.mjs` whole-product; the preset gate | § F-48; TASK-744 |
| FR-240 | P0 | **The register closed**: every row built, upgraded or a named gap; the check switched to the whole product; the public device count matching the roster | `check-flagship-register.mjs`; `the_public_claims_match_the_roster.rs` | § F-40; TASK-746–747 |

#### MB — The merged beta · `v1.0.0-beta.N`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-148 | P0 | **One look across the merged app**: every surface that came in on the UI kit and the hardware set, both themes, the cursor and the toggles; no flat button; keys side by side one width | `check-ui-kit`, `toggles.test.ts`, the cursor kit's gate; both themes screenshotted per surface and looked at | Owner, 2026-10-06 (the family look); TASK-502 |
| FR-149 | P0 | **All 18 languages, every merged string**: English first in the picker, the other 17 alphabetically; RTL on every new surface | The locale gate | Charter; TASK-503 |
| FR-150 | P0 | **WCAG 2.1 AA on everything that came in** | The a11y suite over every surface | Charter rule 6; TASK-504 |
| FR-151 | P0 | **The installer, with everything inside** (the models and the three bundled plugins at their own `v1.0.0`): NSIS and MSI; an upgrade over `v0.16.0` keeps settings and projects; an uninstall leaves only the user's own files and the three plugins; its size written down | THE END-TO-END RELEASE BUILD's steps 2–6 on Windows | Owner, 2026-10-28 (TASK-301 (k): everything in the installer); TASK-507 |
| FR-152 | P0 | **The docs site and the documents rewritten for the merged DAW**, in 18 languages, still with no downloads: the home, the features, the documentation, the changelog, the screenshots; `README.md`, `EULA.md` (free), `SECURITY.md`, the privacy page, `ATTRIBUTION.md`, `THIRD-PARTY-NOTICES.md` | `npm run check:docs`, `check-no-private-docs.mjs`, `check-licences.mjs`; published only on the owner's word | Charter rule 5; TASK-505–506 |

#### MR — The merged RC · `v1.0.0-rc.N`

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-153 | P0 | **The state sweep**: empty, loading, error and populated for every view that came in (§ 8) | Each state screenshotted in both themes | TASK-142's way; TASK-521 |
| FR-154 | P0 | **Every new input fuzzed**: SMF import, audio intake, the lessons' TOML, `.feel.toml`, a project carrying score and lesson data, the bridge's envelope, MixSir's protocol, Doppel's index | Each a target in the fuzz gate | TASK-141's way; TASK-522 |
| FR-155 | P0 | **The merged app within its budgets** (§ 7): cold start, memory and an eight-hour soak with the stage open, a lesson listening and Backroll capturing, HiDPI 100–300 % on every merged surface, crash safety and recovery over the merged state | Each against § 7's number | TASK-523–527 |
| FR-156 | P0 | **THE RC MARK, its five parts**: `/simplify` over the whole tree; `/code-review` + `/security-review` over the whole tree; the wiring check (every control, command, setting, menu item, shortcut and message traced to its handler and back); the release app tested in full on release builds; `Live-To-Do.md` ticked from the runs | The five parts, each with its evidence in the Done block | Owner, 2026-10-24 (the fleet rule *THE RC MARK*); TASK-528–533 |
| FR-157 | P0 | **The release app tested end to end, every feature** (§ 7 *Release testing*): Freally Handscore's app leg is built here, after the beta's freeze, and run in full over every feature from Phase 0 through MB. That run is `v1.0.0`'s. The WebKit leg runs the same list | Every `coverage.json` entry has its spec, green on the release build; the whole leg under 15 minutes | Owner, 2026-10-28 (*"start doing the tests with the configure.json after we get v1.0.0 done … i want to finish the v1.0.0 of this product and then do the v1.0.0 playwright configure.json tests across the board and ensure that every feature works right away"*); TASK-320–335, TASK-532 |

#### MV — Stable · `v1.0.0` (on the owner's word)

| ID | P | Requirement | Acceptance | Source |
|---|---|---|---|---|
| FR-158 | P0 | **Signing**, as the owner decides: unsigned with the click-through steps written (Q8's decision for `v1.0.0`), or a paid path | — TASK-541's decision | TASK-152 → TASK-541 |
| FR-159 | P0 | **No public download at `v1.0.0`** until the owner decides: the three bans stay, the private builds' SHA-256 and signatures are checked, and the updater stays opt-in and quiet with no public feed. Betas and RCs are offered stable, never the reverse, and a shelved `1.0.0RC` install is offered the merged `1.0.0` | The updater's comparator tests; every private artefact's hash | Owner, 2026-10-28 (TASK-301 (g): *not public yet*); TASK-542–545 |
| FR-160 | P0 | **The QA matrix**: every `Live-To-Do.md` row on Windows; macOS and Linux as TASK-540 decides, with the WebKit leg's verdict standing for their engine | Every row ticked or carried with its reason | TASK-546 |

---

## 7. Non-Functional Requirements

| Area | Requirement |
|---|---|
| **Latency** | < 10 ms round trip at 128 frames / 48 kHz, WASAPI exclusive. Audio callback must never allocate, lock or block — asserted by a counting allocator and a per-block budget test. |
| **Startup** | Cold start to a usable arrangement < 3 s on a 2020 mid-range laptop, **with three.js, the 17 GLB models and the three bundled plugins in the build**: three.js loads only when the stage first opens (TASK-371), and the bundled plugins load only when a track uses them. ⚠ The splash, the owner's logo, plays for about 3.9 s on purpose (owner, 2026-09-17), so on a warm machine the app is ready before it ends. |
| **The stage (M3)** | Stage open → first stage frame ≤ 1.5 s (models cached after the first load). **≥ 60 fps median and ≥ 50 fps at the 5th percentile** at 1440×900, *High*, while a song plays, on the reference laptop. ≥ 30 fps at *Low* on an Intel Iris Xe laptop. UI-thread work ≤ 4 ms a frame. Scene: ≤ 1.5 M triangles visible, ≤ 250 draw calls, textures ≤ 256 MB. The audio thread holds its budget with the stage open (TASK-384). From Handscore's PRD § 7, where these were measured inside a host; here they are re-measured standalone. |
| **Sheets (M4)** | Four sheets engraved ≤ 150 ms (Handscore's budget). 200 bars engraved and a page turned under the thresholds TASK-397 sets. The audio thread is untouched while a sheet engraves. |
| **Listening (M5)** | The lesson's analysis takes ≤ 5 % of a 128-sample block at 48 kHz, runs only the detectors the course needs, and allocates nothing (Handscore FR-158). |
| **The studio (M6)** | The busiest studio project (every effect on every strip, the returns, the master chain with its limiter) at the audio thread's 25 % p95 of the period, no block over it, zero allocations. Eight effect cards drawn within the frame budget. Masters made at ≥ 4× real time. From Handscore's PRD § 7, TASK-424. |
| **The devices (M8–M10)** | Each new device's CPU at its heaviest setting, no allocation, and its latency reported to PDC (TASK-450, TASK-470). Downpour's tables are built off the audio thread, never a dropout. |
| **The flagship devices (M11–M18)** | **The roster: 89 devices before M11, 91 after it** (Wavelyne Sub and Wavelyne Width; `registry::ROSTER_SIZE`). Each new or upgraded device at its heaviest setting within its budget, no allocation, its latency reported to PDC (TASK-613, 636, 655, 675, 691, 733); the busiest flagship project within the studio's budget (TASK-748). Each factory library at its register count (TASK-602), through the preset gate. |
| **Generation** | ⛔ **Wavelyne sets no generation budget, because it generates nothing.** Generation time is MIDI Master's own, in its plugin, against its own PRD. Wavelyne holds only its side: a bundled plugin's part lands as a clip, and the audio thread keeps its budget while MIDI Master plays live. |
| **Installer size** | **Everything in the installer** (owner, 2026-10-28, TASK-301 (k)): the 17 GLB models (29 MB) and the three bundled plugins, with no download on first use. There is no cap. The size is written down at every closeout from M2 on, so growth is seen, and at MB (TASK-507). |
| **UI performance** | 60 fps with 200 tracks and 2,000 clips visible; scroll and zoom never drop below 30 fps. |
| **Memory** | < 700 MB with an empty project, the stage closed; project memory scales with audio, not track count. With the stage open, measured at M3 and written here. Backroll's ring shows the RAM it holds (FR-145). |
| **Stability** | No hosted plugin can crash the DAW, the bundled three included. Autosave every 30 s. Crash recovery on next launch. An eight-hour soak with the stage open, a lesson listening and Backroll capturing (TASK-524). A lost WebGL context is restored without losing state (Handscore § 7). |
| **Collaboration** | ≤3 s to a room code; ≤60 s to a second peer inside; ≤3.1 Mbps upload worst case at 4 peers. |
| **Accessibility** | WCAG 2.1 AA on every surface, full keyboard operation, screen-reader labelling, reduced-motion path, no colour-only meaning. |
| **Localisation** | 18 locales with exact key parity; RTL correct; no clipped strings at 150 % scale. |
| **Portability** | Windows 10 **1607+** (`IAudioClient3`; ⛔ Windows 11 is not required), macOS 12+, Linux (Ubuntu 22.04+/Fedora 39+). Feature parity except AU (macOS). ⚠ ASIO is no longer an exception because it is no longer in the product. |
| **Privacy** | Zero telemetry, zero analytics, zero crash reporting, zero automatic network access. Any network request is user-initiated and named in the UI. |
| **Supply chain** | No GPL/LGPL anywhere. No AI/ML runtime, model file or inference crate but the in-house models' one runtime and their recorded files (FR-230, from M16). No HTTP client outside `wavelyne-link`. All three enforced as build gates. ⚠ The stage's 17 GLB *models* are 3D meshes, not machine-learning models. |
| **Scale** | 500 tracks, 10,000 clips and 100,000 notes must load and remain editable, degrading visibly rather than failing. |

### Release testing — the owner's answer, 2026-10-28

The owner's words: *"start doing the tests with the configure.json after we get
v1.0.0 done to ensure that this product works well right out of the box on the
v1.0.0 side, and then when it gets to v2.0.0 and v3.0.0 i will do the complete
testing of all features doing the configure.json Playwright tests with those
versions as well"*. His *configure.json* is `e2e/app/coverage.json`. Asked which
tests he meant: *"the same one's from "Freally Handscore"?"*. And then: *"i want
every closeout to add the features that were added to "coverage.json" so that
way when we get to v2.0.0 and v3.0.0 it will have them all as features to be
tested"*. The rule is written in the roadmap's *THE WEBKIT LEG › Freally
Wavelyne: three times* and its testing table at the top (*And on 2026-10-28,
the testing*).

1. **The tests are Freally Handscore's app leg.** `npm run test:e2e:app` builds
   the **release** app and starts it on a scratch profile with a dummy audio
   backend. Playwright then drives the real window over CDP, one spec per
   feature of `e2e/app/coverage.json`, each with the sweep and the guard. Its
   `perf`, `coverage` and `inventory` projects run last, and the benchmarks run
   against this section's thresholds.
2. **`coverage.json` is started in M1** (TASK-319A, FR-071), listing every
   feature Wavelyne has. **Every closeout adds its phase's features to it**,
   before `v1.0.0` and after, so the big runs find every feature listed.
3. **The app leg is built after `v1.0.0`'s features**, in Phase MR (TASK-320–335,
   moved from M1, FR-157). It then runs in full over every feature from Phase 0
   through MB, and that is `v1.0.0`'s run. **It runs in full again at `v2.0.0`
   and at `v3.0.0`**, at each one's RC. Every closeout before MR skips the run
   and says why. Until then, a user-facing task is proven by its own tests and
   by driving the shipped window over CDP (`CLAUDE.md`).
4. **The WebKit leg runs the same list** in Playwright's WebKit, on the release
   build, in the `ci:linux` container, at the same three marks: `v1.0.0`
   (TASK-532), `v2.0.0` and `v3.0.0`. That is macOS's and Linux's engine.
5. Whether the closeouts between `v1.0.0` and `v2.0.0` also run the app leg is
   asked at Part II's first build.

---

## 8. UI/UX Requirements — screen by screen

Each screen specifies **empty / loading / error / populated**, plus its
collaboration state where one exists.

### 8.1 Splash
**The owner's Freally logo animation, centred in its own window, and nothing
else** (owner, 2026-09-17: *"just play this gif here for like 3.5-4 seconds"*,
*"have it center screen"*, *"nothing else around it, no form, no exit button,
nothing"*). It plays twice, about 3.9 s, then the window closes onto the
arrangement. *Loading:* the animation is the loading state. *Reduced motion*
(the system's, or the producer's own *Reduce*): one still frame and a shorter
hold (`src/splash/Splash.tsx`). ⚠ **A dated note:** until 2026-09-17 the splash
was the old name's mascot, a figure leaping and striking, with a diagonal wipe;
the owner replaced it, and its artwork was deleted.

### 8.2 Titlebar
Logo · menus (File, Edit, Create, View, Options, Help) · transport (play, stop,
record, loop, metronome, tempo, time signature, position) · master meter ·
panel image-buttons · − □ ✕. *Collaboration:* peer avatars appear left of the
window buttons; clicking one focuses their cursor.
⛔ **The bar follows the theme — dark in dark mode — and carries NO title**
(TASK-208): the turning wordmark *is* the title (owner, 2026-09-16), so no other
text names the product. `tauri.conf.json`'s `title` stays, because it is
what the OS shows in the taskbar and is never drawn in the window. A detached
panel's bar follows the same theme and names only its region (*Mixer*,
*Explorer*…), so a person can tell their windows apart.
⛔ **Reduced motion lays the wordmark flat and still; Quick turns it in half
the time** (TASK-F01/F02) — Settings ▸ Appearance, beside the system's own
setting, which still applies on its own.

### 8.3 Arrangement view
Ruler with bars/beats/time, markers, loop brace. Track headers: name, colour,
arm, monitor, mute, solo, height, freeze (⛔ no generator badge: Wavelyne has no
generator, and a track with the bundled MIDI Master shows it in its device rack
like any plugin). Lanes below each
track for automation and takes.
*Empty:* "No tracks yet. Press **T** for an audio track, **M** for MIDI, or drag
a file in from the browser." *Loading:* clip bodies draw progressively; skeletons
never lie about content. *Error:* a clip whose source is missing draws hatched
with the filename and a *Locate…* action. *Collaboration:* peer cursors carry a
handle chip in the peer's colour; a track under Takeover shows a coloured rail.

### 8.4 Editor pane — piano roll / drum grid / automation / device rack
Tabbed, resizable, collapsible. Piano roll: keyboard gutter with scale
highlighting and folding, velocity lane, CC lanes, snap selector, tool selector.
*Empty:* "Select a clip, or double-click the timeline to make one."

### 8.5 Mixer rack
Channel strips: input, device chain slots, sends, pan, fader, meter, mute/solo/
arm, name, colour. Master strip carries true-peak, LUFS and the platform table.
*Empty:* master only. *Error:* a crashed device is greyed with *Reload*.
⛔ **A mixer is Freally Flipcopy's mixer** (owner, 2026-10-06 — this replaces the
2026-10-05 *"Wavelyne matches MIDI Master's look"* for the mixer): Flipcopy's
channel strip in Wavelyne's own panel — a knob grid with seven real per-strip
effects (Low, Mid, High ±18 dB, Room, Echo, Heat, Pitch Mod; switched out at
zero, bit-exact), pan, a long thin fader beside an LED meter, Solo and Mute, the
master at the far end. Every knob, fader, key and toggle is the Freally
playbook's **Blender render**, adopted byte for byte (§9). **The meter:** 24
LEDs, green below −12 dBFS, yellow to −3, red above, the clip LED at 0 dBFS
latched until clicked — never colour alone; ballistics unchanged (instant
attack, 300 ms decay, 1.5 s peak hold). ⚠ Wavelyne keeps its own gestures
(`useDragValue`: drag, fine-drag, wheel, double-click to default, keys) under
the family's art.

### 8.6 File Explorer
Tree + list + **preview strip along the bottom**: the selected file's waveform
full width, play/pause/stop, a tracking playhead, and click-or-drag anywhere to
play from that point — feature-for-feature with Freally MIDI Master's. Tabs:
Files, Plugins, Presets, Room (shared folders). ⛔ **No Generators tab:** the
bundled MIDI Master, Flipcopy and Takelight are listed under Plugins as **stock
plugins**, there on a fresh profile with no scan, with no Generate or Copy keys
(owner, 2026-10-28). From M3 the instrument browser (§ 8.13) and from M10
Doppel's *find similar* (FR-147) live here too.
*Empty:* "Add a folder to browse your samples." *Loading:* an indexing bar with
a file count, never an indeterminate spinner. *Error:* an unreadable folder
names the reason.

### 8.7 Room panel
Camera tiles (2×2), self-preview, per-peer mute/hide, chat, roster with handles
and colours, the room code with its *Treat this like a password* label, Kumite
controls, Takeover controls, and a connection-quality readout that names the
actual problem.
*Empty:* "Nobody else is here. **Create a room** to get a code, or **Join** with
one." *Loading:* "Preparing your code…" with the 1–3 s explanation.
*Error:* the specific diagnosis from FR-C09.

### 8.8 Settings modal
Same layout, tokens and behaviour as Freally MIDI Master's, with DAW sections:
Audio, MIDI, Plugins, Recording, Appearance (theme — System, Dark or Light;
Speed — Normal or Quick; Reduced motion — follow the system or Reduce; the
interface sounds' On/Off; skip the splash; the scale readout),
Language (English first, 17 alphabetical), Collaboration (broker, STUN list and
which one was contacted, TURN credentials, bandwidth caps read-only),
Shortcuts, Credits, About.

### 8.9 Device windows
Stock devices render in-app in the Wavelyne shell with realistic knobs. Hosted
plugins open their own native window, parented and remembered per project, and
the bundled three are hosted plugins like any other.

⚠ **The merge's screens below are each made exact by their phase's
questions-first task** before they are built. What is written here is what the
plan and the owner have settled so far.

### 8.10 The stage (M3)
**A view, beside the arrangement and the mixer** (owner, 2026-10-27, TASK-301
(c)). It holds the 3D stage, the hands and the instrument of the MIDI track it
follows, the camera (Front, Top, Side) and the hand shots, and the quality
preset. *Empty:* no MIDI track chosen yet, so it asks for one. *Loading:* the
models load the first time it opens, with a determinate bar. *Error:* no WebGL
shows Handscore's fallback, which names the reason. *WebKit with no 3D
compositing:* it stands still and says why (FR-104). *Reduced motion:* no camera
glide, but the hands still play, because they carry information.

### 8.11 Sheets (M4)
The sheet tray, a chip per track, in **its own band, never over the view**. The
reader opens a sheet full width. ✅ **A Sheets panel of its own** (owner,
2026-11-02, TASK-390): like the Stage, a titlebar button, View ▸ Sheets and a
`Mod+` number, hidden by default; the tray is its top band and the reader opens
inside it. The stage's music desk shows the same sheets. A sheet is read only.
*Empty:* no MIDI track to engrave. *Error:* a track that cannot be engraved
names why.

### 8.12 Lessons (M5)
**A view** (TASK-301 (c)). It has the course map, the day player and the reader
bar, with the privacy light whenever a lesson listens. A lesson works in a
scratch project of its own, never the producer's (FR-112). ✅ **A Lessons panel
of its own** (owner, 2026-11-04, TASK-400): like the Stage and Sheets, a
titlebar key, View ▸ Lessons and a `Mod+` number, hidden by default; the stage
follows the lesson's track. Entering a Day **parks the producer's project in
memory, untouched** (its unsaved changes and undo history kept), and the
lesson's scratch project fills the arrangement, the mixer and the piano roll;
leaving puts the producer's back exactly. A lesson waits while a room is
shared. The lesson text is English until the merged beta (TASK-503); every
control around it is in 18. A **Monitor** switch in the lesson bar, off by
default, lets the learner hear their input (guitar and bass through the stock
amp). *Error:* no input device names the device it needs.

### 8.13 The instrument browser (M3)
**Wavelyne's own UI** on `freally-library`'s browser and audition (owner,
2026-10-28). It shows all 1,648 instruments in categories, folders and chips,
in virtualised rows, with search and stars. Moving onto an instrument plays the
track's own MIDI through it.

### 8.14 The tutorial (M2)
It shows the bundled three within Wavelyne (FR-084), in 18 languages and both
themes, with reduced motion honoured. ☐ Its form (an in-app walkthrough, a
docs-site page, or both) is asked in TASK-350.

---

## 9. Design System

Defined once in `docs/product-vision.md` § 5 and implemented in
`src/styles/tokens.css`. ⛔⛔ **Since 2026-10-06 the palette is the Freally UI
kit's, not MIDI Master's** (owner: *"i want all my apps to be done in light and
dark mode with the 'Freally green' for all apps in my fleet"*, *"just like
Flipcopy"*): `src/ui-kit/theme.css`, synced byte for byte from `Freally
Bugs/ui-kit` and held by `scripts/check-ui-kit.mjs`, imported first by
`tokens.css`. **Exactly two themes, light and dark, on Freally green**
(`--color-primary` `#79d920` in both) — ⛔ **no skins** (owner, 2026-10-06:
*"i only want light and dark mode"*). Lime is a fill and a glow only; green text
and lines use `--color-primary-ink`, focus rings `--color-focus`. *System* is
resolved in `state/theme.ts` and written to `html[data-theme]`; there is no
`prefers-color-scheme` rule anywhere. **The controls are the Freally
playbook's Blender hardware set** (`public/ui/fader/{dark,light}`, `npm run
art:fader`, gate `hardware-art`) — fixed 2× renders, so TASK-023's *"SVG, not
canvas"* has its one exception back: the renders are crisp at DPR 1 and 2 and
may soften above it, while the value arc, the pointer and the readout stay live.
Every button that had a button's face is a rendered key, **one width**
(`--hard-key-w`, 260 px) that fits every label in all 18 languages; text-styled
buttons stay text, and **the transport stays plain icon buttons** (owner,
2026-10-06: *"do not keep the play stop pause"* as keys). **Interface sounds**
(`public/ui/sfx`, `npm run art:ui-sfx`) play for each dialog, panel and
pop-out move, exactly as long as the move (`motion.json`), on the output after
the master — never in a bounce, an export, a recording or a room stream — with
an On/Off in Settings. The only deliberate divergence from the family is
typography, which uses the OS UI stack rather than vendored Noto. Four token tests ship beside the file:
`tokens.defined`, `tokens.contrast`, `classes.defined`, `motion.reduced`.

⛔ **Two fleet looks Wavelyne owes, built at M1** (owner, 2026-10-23, for
every app). **The fleet cursor:** a ring with a dot at its heart, from the
cursor kit synced into `src/cursor-kit/` (FR-069). **Toggles under the
pointer:** gray off, white off under the pointer, and Freally green on, with or
without the pointer (FR-070). ⛔ **Handscore's page comes onto this kit, not its
own** (FR-085). Its kit was MIDI Master's `41e81fd5`, and nothing of it stays.

---

## 10. Auth Implementation

**None.** There are no accounts, no logins, no identity provider and no session
tokens, because there is no server. Identity inside a room is a **handle** the
user types and a **colour index** the room assigns; neither is verified and the
UI never implies otherwise. Room membership is capability-based: possession of
the code is the capability, which is exactly why the code is labelled a secret.

---

## 11. Payment Integration

**None.** No payment provider, no billing code path, no donation gate, no
activation. Freally Wavelyne is free permanently, and so are the three plugins
it ships. If donations are ever accepted they will be a link on the docs site
and will never touch the application.

⚠ **A dated note.** From 2026-10-09 to 2026-10-27 the fleet planned to sell
every app through Polar, with a trial edition and licence keys. The merge
reversed that, and everything is free (owner, 2026-10-27, Handscore's
instruction 164 (3, 8); confirmed in TASK-300). None of it was built.

---

## 12. Edge Cases & Error Handling

| Situation | Behaviour |
|---|---|
| Audio device disappears mid-session (USB unplugged) | Transport stops, a named banner appears, the project is untouched, and reconnecting the device offers *Resume* |
| Sample rate changes underneath us | Graph rebuilds, clips re-resample off the audio thread, a notice states the new rate |
| Buffer underrun | A visible xrun counter with the actual count. ⛔ Never silent, never a fake-smooth meter |
| Hosted plugin hangs (does not crash) | Watchdog on the sandbox; after the timeout the device is bypassed and reported by name |
| Hosted plugin missing on load | Named placeholder retaining its state and automation; *Locate…* re-binds it |
| Project from a newer schema | Refuses to open, states the version, and offers to open read-only where possible. Never silently drops data |
| Corrupt/hostile project file | Bounds-checked before allocation; errors with a reason. ⛔ Never aborts the process |
| Disk full during record | Recording stops, the take up to that point is kept and named, the reason is stated |
| Room code pasted twice / stale | "This code has expired or is already in use. Ask for a new one." |
| Peer disconnects mid-edit | Their operations up to their last stamp stay; their cursor and Takeover release; the roster updates |
| Peer on an incompatible version | Refused at `Hello` with both version numbers shown |
| Two peers edit the same note | Last stamp wins per note; both see the same result |
| Peer sends a malformed operation | Dropped, counted, and the peer is warned; three strikes disconnects them |
| NAT traversal fails | The specific diagnosis in FR-C09, plus the TURN field |
| Camera or mic already in use | Names the device and the likely owning application |
| Kumite turn ends mid-drag | The drag completes and then the pen passes; nothing is lost mid-gesture |
| Clip conversion finds no notes (FR-074) | Says so plainly and makes no clip, rather than fabricating one |
| A bundled plugin is missing or broken at launch (deleted by hand, or another DAW's installer replaced it) | The same as any missing plugin: a named placeholder that keeps its state; the browser says which and why. The installer never downgrades a newer copy (FR-076) |
| An incoming Handscore command the bridge does not know, or a malformed envelope | Refused with a reason, counted, and never touching the project (FR-085) |
| No WebGL, or the WebGL context is lost | The stage shows Handscore's fallback with the reason; a lost context is restored on `webglcontextrestored` without losing state |
| A lesson's input device is gone or in use | The lesson says which device it needs and stops listening; the privacy light goes out; nothing is recorded |
| Handscore's data folder is absent or partly unreadable on first run | Nothing is brought over from what cannot be read, the rest is, and the first run says so; the originals are never changed (FR-117) |
| A song dragged from MIDI Master carries a tempo map or meter the project does not have | It lands as the song's own, as one `Operation`, so undo restores the project's (FR-080) |
| Export target unwritable | Fails before rendering, not after |
| Locale string missing | The locale-parity test fails the build. There is no runtime fallback that hides it |
| `prefers-reduced-motion` | Splash still, cut becomes a cross-fade, meter smoothing off |
| Display scaling change while running | Layout re-flows; a layout that no longer fits collapses panels in the documented order |

---

## 13. Dependencies & Integrations

**Third-party services:** none. No API keys, no accounts, no SaaS. Public STUN
servers are the only external hosts contacted, only during room setup, and which
one was contacted is shown in Settings.

**Runtime dependencies:** as listed in §2.2, all MIT / Apache-2.0 / BSD /
MPL-2.0 / ISC. ⛔ `deny.toml` allowlists exactly those; GPL and LGPL are denied,
and a denied licence fails the build rather than warning.

**Assets:** the owner's logo animations (`images/freally-logo-gif.gif`, the
splash; `images/freally-logo-gif-2.gif`, the status strip), owner-supplied, with
rights recorded in `ATTRIBUTION.md`; an in-house icon set; lucide-react (ISC).
Fonts are the OS's own, so none are shipped. Coming in with the merge:
Handscore's 17 GLB models (M3), VexFlow and the Bravura font it embeds (M4, see
Q9), the CMU Pronouncing Dictionary and Handscore's dictionary sources (M4),
and Handscore's 62 public-domain classics (M5). Each is recorded in
`ATTRIBUTION.md` as it lands, with its provenance (TASK-506).

**The shared crates and the bundled plugins:** Freally MIDI Master's shared
crates come in by git tag from its repository, and `ci-linux.mjs`' checkout
covers every one that is pinned (FR-066). The signed release builds of
MIDI Master, Flipcopy and Takelight come from each one's own repository, at
the tag and SHA-256 in `bundled-plugins.lock` (FR-077). Each is asked for by
message to its session, never written into that repo. MIDI Master's
repository also stays the shared-crate library.

**Build-time:** Rust toolchain pinned in `rust-toolchain.toml`; Node ≥ 22.12;
`cargo-deny`, `cargo-audit`, Playwright browsers. ⛔ **No C++ toolchain** — this
line used to name one "for the VST3 bridge", and Phase 6 removed the bridge:
the SDK went MIT and the Rust bindings ship pre-generated, so there is nothing to
compile. ⚠ **And no `clap-validator` or `pluginval` either**: `scripts/host-conformance.mjs`
drives Wavelyne's **own** shipped sandbox binary, which is the thing that has to
work, and downloads nothing — a build that fetches an executable and runs it is
the supply-chain shape § 2.7 spends a row forbidding. Free plugins pinned by
SHA256 are loaded from a local cache when they are present, and their absence is
reported rather than skipped.

---

## 14. Out of Scope

Rewritten for the merge, 2026-10-28. It matches `docs/product-vision.md` § 3
*Explicitly out of scope* and is restated so no agent has to cross-reference:

- **No AI or ML but the in-house models** (charter rule 2, narrowed by the
  owner, 2026-10-31: the roadmap's *⛔⛔ THE FLAGSHIP STANDARD*, § *The
  in-house models*). Only for the features `build-prompts-guide.md` § F-47
  lists: a model designed and trained here from scratch, on data this project
  renders, run offline by one permissive Rust runtime, its provenance checked by
  CI, with a DSP or rules path beside it. ⛔ No pretrained weights, no
  third-party model, no fine-tune of another's, no hosted API, no outside
  dataset. MIDI Master's generators and Handscore's listening and grading are
  rules and DSP, with no model. The stage's models are 3D meshes. *Read Aloud*
  uses the OS's own voices.
- **No build for another DAW** of any flagship device: they are Wavelyne's
  stock devices only. Only MIDI Master, Flipcopy, Takelight and Retake ship for
  other DAWs.
- **No embedded scripting language** (a sampler's scripts, a synth's formula
  beyond a pure math expression).
- **No outside sound or preset**: no sample, impulse response, wavetable,
  preset or dataset from outside, free or not (*THE FLAGSHIP STANDARD* rule 5).
- ⛔ **No generator in Wavelyne's own code.** The bundled Freally MIDI Master
  is its generator and its song tool (owner, 2026-10-28), so Song Mode, the
  styles, Re-Dream and the dataset stay in MIDI Master. Wavelyne syncs no
  dataset. Handscore's Generate buttons and its Song view's generation do not
  come in.
- **Flipcopy's copy machine and Takelight's modules are not rebuilt here**:
  each stays its own plugin, shipped in the installer (owner, 2026-10-28).
  Wavelyne's own clip conversion (FR-074) stays.
- No cloud sync, accounts or servers; no more than four peers; no
  project-funded TURN.
- No stem separation of finished records (Handscore's intake keeps a part
  and ignores the drums; it separates nothing).
- No mobile DAW (MixSir mixes on a phone, and that is not this).
- No marketplace or store, and nothing sold.
- No video editing beyond Session Timelapse.
- No surround or Atmos. Downpour's 5.1 and 7.1 outputs stay stereo unless the
  owner lifts this (TASK-460).
- **No downloads or installers published anywhere, the docs site included,
  before `v1.0.0`, and none public at `v1.0.0` until the owner decides**
  (2026-10-28, TASK-301 (g)).
- Freally Songbench and Freally Glowform are **dropped** (owner, 2026-10-28,
  TASK-301 (e)).

⛔ **Notation leaves this list** (owner's instruction 159, confirmed 2026-10-27,
TASK-300). Handscore's sheets come in: engraving, TAB, the reader and the PDF
(FR-105–110). A sheet is read, never edited (owner, 2026-11-02, TASK-390).

---

## 15. Open Questions

| # | Question | Why it matters | Needed by |
|---|---|---|---|
| Q1 | **What exactly are the current VST3 SDK terms, in writing?** ✅ **CLOSED, 2026-08-28 — TASK-065.** The `LICENSE.txt` inside the pinned revision was read and recorded verbatim in `docs/legal/vst3-sdk.md`: the **MIT License**, `Copyright (c) 2025, Steinberg Media Technologies GmbH`, at SDK `v3.8.0_build_66` — the revision `vst3` 0.3.0's shipped bindings derive from. Free of charge, proprietary closed-source use permitted, no registration, and the only condition is the notice. ⛔ The **trademark** is recorded separately and is **declined**. ⛔ TASK-069's C++ bridge is not built | Closed | ✅ **Closed** |
| Q2 | Do we ship **AU hosting** on macOS? Logic users have AU-only plugins, and the AudioUnit SDK is Apple's. | Scope | Before v1.0.0 planning freeze |
| Q3 | ✅ **ANSWERED 2026-08-25 — stay WASAPI-only.** The SDK was dual-licensed in October 2025 (GPLv3-or-later, or the free proprietary agreement). ⛔ **Neither is taken**: GPLv3 would put Wavelyne's source under copyleft and **expressly permits others to sell it**; the proprietary agreement is free and one signature but was declined rather than sign a contract for what WASAPI already delivers. ⚠ Reversible at any time — nothing in the code depends on it. See standing decision 0a. | Windows credibility | ⛔ **Closed** |
| Q4 | **MP3/AAC export.** Encoders are a patent and licence minefield. Is WAV/AIFF/FLAC/OGG enough at 1.0, with MP3 behind a permissive encoder if one qualifies? | Export scope | Before the export phase |
| Q5 | **Session Timelapse container.** FFmpeg is GPL/LGPL and therefore out. Options: an in-house VP8/WebM writer reusing the codec already linked for video, or an animated image format. | Feature viability | Before the timelapse phase |
| Q6 | **Listen-in ceiling.** Mesh audio to spectators costs upload. Is 3, or 6, the number we print in the UI? | FR-C15 | Post-1.0 |
| Q7 | **Which 18th locale?** Settled as: none — Wavelyne ships Freally MIDI Master's exact 18 (English + 17). Recorded here so the question is closed rather than re-asked. | — | ✅ Closed 2026-08-24 |
| Q8 | **Code signing.** Unsigned binaries trip SmartScreen and Gatekeeper. A certificate costs money, which conflicts with the $0 constraint. Ship unsigned with documented instructions, or find a free path? ▶ **Decided for `v1.0.0`:** unsigned on Windows (Freally File Manager's position), the SmartScreen click-through written in the README and the release notes, SHA-256 for every artifact; the updater stays minisign-signed. The paid path is `packaging/SIGNING_UPGRADE.md`, a configuration change. | v1.0.0 release | ✅ Closed 2026-10-09 |
| Q9 | **The Bravura font inside VexFlow** is under the SIL Open Font License 1.1, and charter rule 4's list (MIT, Apache-2.0, BSD, MPL-2.0, ISC, CC BY 4.0) does not name it. Accept it as a font licence, or engrave with another font. ✅ **Accepted for fonts only** (owner, 2026-11-02): Bravura is credited in `ATTRIBUTION.md` and the notices | Charter rule 4; the sheets | ✅ Closed 2026-11-02 (TASK-390) |
| Q10 | **The tutorial's form**: an in-app walkthrough, a docs-site page, or both | FR-084 | M2's questions (TASK-350) |
| Q11 | **What MIDI Master's whole-song drag carries** for the sound to survive it (a meta event or a sidecar file) | FR-080–081 | MIDI Master's session, by message (TASK-361E) |
| Q12 | **Where the sheets live**: the tray under the stage, a view of their own, or beside the piano roll; whether a sheet is ever edited. ✅ **A Sheets panel of its own; read only** (owner, 2026-11-02) | § 8.11 | ✅ Closed 2026-11-02 (TASK-390) |
| Q13 | **Downpour's 5.1 and 7.1 outputs** (surround is out of scope); **Stratum's per-note expression** | FR-142–143 | M9's questions (TASK-460) |
| Q14 | **Backroll's global hotkey and tray** outside the window: allowed, opt-in, or not at all; **Doppel's index store** (the explorer's index, or SQLite) | FR-146–147 | M10's questions (TASK-480) |
| Q15 | **Downloads after `v1.0.0`**: when the installer becomes public, and whether the updater then reads a real feed or stays notify-only | FR-159 | The owner, when he decides (TASK-540, TASK-543) |

### 15.1 The VST3 licence, and what it changes — recorded 2026-08-24

⛔ **Two separate things were tangled together, and untangling them removes a
phase of work from Phase 6.**

**What was true.** `vst3-sys` (RustAudio) is GPLv3 — and that is a fact about
*that crate*, which was written as a derivative of the old GPLv3 SDK headers. It
is not, and never was, a fact about VST3 or about Rust. It became folklore
because `nih-plug` uses it for VST3 export, so "Rust plus VST3 equals GPL" is
what everybody repeats.

**What is true now.** Steinberg relicensed the VST 3 SDK to the **MIT licence**
with **VST 3.8**, in late 2025, dropping the GPLv3-or-proprietary dual model
entirely. VSTGUI and the bundled `mda` files remain under a BSD-like licence.

**And a permissive Rust path existed even before that.** `vst3` /
`vst3-bindgen` (coupler-rs) are dual MIT **and** Apache-2.0, generated from the
headers, and written specifically so the interfaces could be used from **closed
-source hosts** — which is exactly Wavelyne's case.

| Consequence | Where it lands |
|---|---|
| ⛔ **TASK-069's `cxx` C++ bridge is probably unnecessary.** A pure-Rust binding removes a C++ toolchain from the build, from CI on three runners, and from the README's build requirements — and "the bridge is the only C++ in the repository" becomes "there is no C++ in the repository" | TASK-069, and § 2.2's VST3 row |
| ⚠ **`vst3-sys` stays banned in `deny.toml`** — but for a narrower reason. Not "VST3 is GPL"; *that one binding* is | `deny.toml` |
| ⚠ **MIT covers the code, not the trademark.** Calling the product VST-compatible and showing the VST logo are still governed by Steinberg's trademark terms, and TASK-065 still has to read and record them | TASK-065, `ATTRIBUTION.md` |
| ✅ CLAP is unaffected — `clack` was already MIT | TASK-068 |

⚠ **This was established from public sources, not from the licence file.**
TASK-065 does not go away; it gets much shorter. Read the `LICENSE` in the
pinned SDK revision, record it verbatim, and confirm the trademark terms.

Sources: Sound On Sound, *Steinberg adopt MIT License for VST3*; Steinberg VST 3
Developer Portal, *VST 3 License*; CDM, *Open Steinberg: VST3 and ASIO SDKs now
have open source licenses*; `github.com/coupler-rs/vst3-rs`.
