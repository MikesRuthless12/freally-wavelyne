<div align="center">

# Freally Ronin

**A DAW where four producers work in the same session at once.**

Arrangement view, piano roll, mixer, VST3 and CLAP hosting, its own instruments —
and a room you open by pasting a code into Discord.
**Free, offline-first, and 100% AI-free.**

Windows · macOS · Linux

</div>

---

> **Status: in development. There are no downloads.**
>
> **There are no downloads, and there will not be until `v1.0.0`.** No beta on
> this page, no preview build, no early access. A DAW that half-works is worse
> than one that is not there yet, so it ships when the QA matrix is green on
> every operating system. **Until then the only way to run it is to build it** —
> see [Building from source](#building-from-source), which is a supported path
> rather than a workaround.
>
> **It is free, permanently.** No tier, no trial, no account, no licence key, no
> in-app purchase, no advertising. Every feature is in the free build or is not
> in the build.
>
> **It contains no AI.** No model, no inference, no training, no "smart"
> anything — and that is enforced by a build gate
> (`scripts/check-denylist.mjs`), not left as a promise.
>
> **It does not phone home.** No telemetry, no analytics, no crash reporting.
> The only network traffic Ronin makes is a collaboration connection you opened,
> a STUN lookup that Settings names, and an update check you pressed.
>
> **Documentation:** *(GitHub Pages site goes live at `v1.0.0b`)*

## Where it is today

⚠ **"What's in it" below describes the finished product.** This is what is
actually built, so nobody has to guess which half they are reading.

**Done — the shell.** Ronin opens a borderless window it draws itself, in both
themes and all 18 languages: the panel system with its twelve in-house glyphs,
the resizable layout frame, the Settings modal, the keyboard shortcut table, the
core controls, the splash, the first-run agreement, and local crash reporting
that never sends anything.

**Done — it makes a sound.** Audio device I/O, the transport, the mixer with
real metering, recording to disk and MIDI input. The engine renders with no
allocation, lock or syscall in the callback — enforced by a counting allocator
armed around the callback rather than by inspection. The shell and the sound are
the two halves of the `v0.1.0` rung.

**Done — it keeps your work.** The `.ronin` project file, the operation log
every change goes through, unlimited per-author undo, save and open with a
session history, a default session `New Project` opens, and crash recovery to
the moment of the crash. A corrupt or hostile project file errors with a reason
rather than taking the process down, and every length in it is bounds-checked
before it reaches an allocator.

**Done — the arrangement.** A timeline you work in: a ruler with bars and beats,
a grid that follows the zoom, track headers down the side, and clips drawn from
what they actually are — a real waveform for audio, real notes for a pattern.
Move, copy, trim, split, fade, loop, group, mark and recolour, and **every one of
them is a single press of undo** however many clips it touched. The playhead is
drawn from the position the audio thread actually reached and never predicts it.
The arrangement and the project are the two halves of the `v0.2.0` rung.

⚠ **And the mixer is part of the project now.** A fader move, a mute, a solo, an
arm and a rename all go into the operation log, into the file and into the crash
journal — because a track is a project entity and the mixer is a projection of
it, in one direction.

**Done — the editors.** The piano roll, the drum grid, the automation lane and
the waveform editor, all sharing one set of gestures. Clips play: the arrangement
you build is one you can hear.

**Done — plugin hosting.** Ronin loads the **VST 3 and CLAP** plugins you already
own, each in a **process of its own**, and it scans for them without ever making
you wait. A device rack shows what is on a track, what format each device is, how
much delay it costs you in samples *and* milliseconds, and lets you bypass,
reorder, remove and open it. Plugin-delay compensation is graph-wide and is
proved by a null test — the same signal through a latency-reporting device and
around it, cancelling to silence.

⛔ **What is not there yet, stated plainly.** Ronin has **no instruments or
effects of its own** — hosting somebody else's is done, writing our own is the
next phase — so a MIDI clip still needs a plugin to make a sound. And nothing
collaborative exists yet: no room, no split sheet, no peers. The ladder is in the
changelog.

## What it is

Every DAW is single-player software. Making a record with someone in another
country still means exporting stems, uploading them, waiting, re-importing, and
losing the thread — and six months later nobody remembers who wrote the bassline.

Freally Ronin is a full DAW built around the opposite assumption. You paste a
room code into Discord and up to three other producers drop into your session:
you see their cameras, you hear them, their cursors move on your timeline, and
when you are finished it prints a **split sheet** saying who wrote what.

It is free forever because **there is no server behind it.** The room code *is*
the connection offer, so the first person to join pastes a code and after that
the room relays for everybody else. Nothing to keep running, nothing to pay for,
nothing anybody can switch off.

## What's in it

**The DAW**
- Arrangement view with unlimited audio and MIDI tracks, clips drawn from their
  own content, automation lanes, comping, groups, markers, tempo and
  time-signature maps
- A piano roll measured against FL Studio's and Ableton's — ~90 scales with
  highlighting, snapping and folding, ghost notes from any other clip, a
  velocity lane with per-note handles, and a playable keyboard where one key
  plays a whole chord
- Mixer rack with realistic faders, green→yellow→red metering, true-peak and
  LUFS on the master, and a masking view that is arithmetic rather than a model
- **VST3 and CLAP hosting, out of process** — a plugin that crashes greys out a
  device instead of losing your session
- Its own instruments and effects, including **Freally Secretarium**, and stock
  devices whose knobs draw the curve they are changing
- Audio recording and MIDI keyboard input on Windows, macOS and Linux
- A File Explorer with a full-width waveform preview strip, drag MIDI onto MIDI
  tracks and audio onto audio tracks

**The room**
- Up to four producers, peer to peer, no account and no server
- Live cursors, chat, voice, camera tiles and screen share
- **Takeover** — hand one track to someone else and take it back with one key
- **Kumite** — a beat battle mode with turns, a shared clock and end-of-battle
  playback
- **The Split Sheet** — who wrote what, derived from the edit log, exported as
  Markdown, CSV or PDF
- A **shared File Explorer** — drag a sample out of somebody else's library

**Things no other DAW has**
- **The Cut** — draw a blade stroke across the arrangement and it splits every
  clip it crosses; the angle sets the crossfade slope
- **Session Rewind** — scrub your session's history like a video, and branch from
  any point
- **Stem-to-Generators** — drop audio in and get five role-split generator tracks
- **Kata** — automation shapes you draw once and stamp everywhere
- **Shadow Takes** — the takes you didn't choose are never deleted
- **Session Timelapse** — the DAW exports a finished "how I made this" video

## Building from source

This is a supported path, not a workaround — until `v1.0.0` it is the only way
to run Ronin, so it is expected to work on a clean machine.

**You need**

- **Node ≥ 22.12** (`.nvmrc` pins the version CI uses)
- **A Rust toolchain.** ⚠ Do not install a version by hand:
  `rust-toolchain.toml` pins it exactly, and `rustup` reads that file and
  fetches the right compiler the first time you build.
- **Platform build tools** — Visual Studio Build Tools with the C++ workload
  and the WebView2 runtime on Windows; Xcode Command Line Tools on macOS;
  `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libasound2-dev`, `librsvg2-dev` and
  `patchelf` on Debian and Ubuntu.

⛔ **There is no C++ in this repository, and hosting VST 3 did not add any.**
Steinberg relicensed the VST 3 SDK to MIT with 3.8, and the Rust bindings Ronin
uses ship pre-generated — so there is no SDK to vendor, no bridge to build and
no extra toolchain on any of the three runners. What the licence says, read from
the file inside the pinned revision rather than from a news article, is recorded
in [`docs/legal/vst3-sdk.md`](docs/legal/vst3-sdk.md).

```bash
npm ci                   # `ci`, not `install` — build from the lockfile
npm run tauri dev        # run it
npm run ci:local         # every gate, with CI's own environment
npm run ci:local -- --slow   # …and the supply-chain checks, before a release
```

`npm run ci:local --list` prints the gates. Each one exits non-zero on failure,
and so does the runner.

## Privacy, and how to check it rather than trust it

Every claim on this page is a property of the build, not a setting:

| Claim | What enforces it |
|---|---|
| No AI, no model, no inference | `scripts/check-denylist.mjs` fails the build on any ML runtime or model file |
| Nothing phones home | The same script walks the dependency graph: **no HTTP client is reachable from any Ronin component** except the collaboration sidecar |
| Every dependency free and permissively licensed | `deny.toml` and `scripts/check-licences.mjs`. GPL and LGPL are denied; an unreadable licence is a **failure**, not a warning |
| Both themes, 18 languages, WCAG 2.1 AA | A contrast test over every token pair in both themes, and an 18 × 2 screenshot sweep in CI |
| A plugin cannot take the DAW down with it | Every hosted plugin runs in a `ronin-hostproc` process of its own. ⛔ The application binary does not even *link* a plugin loader — that lives behind a feature only the sandbox turns on, so the process you run cannot open somebody else's shared library at all |

The component list in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) is
generated from the actual dependency graph on every build, so it cannot drift
from what is linked.

## Licence

**Proprietary — All Rights Reserved.** © Mike Weaver, trading as Havoc Software.
The source is published for transparency, evaluation and contribution; it is not
open source. See [`LICENSE`](LICENSE), [`EULA.md`](EULA.md),
[`CONTRIBUTING.md`](CONTRIBUTING.md) and the plain-language
[disclaimer](docs/legal/disclaimer.md).

**What you make with it is yours.** Ronin's author claims no ownership of, and
asserts no licence over, the projects, MIDI, audio or renders you create with it.
Use them for anything lawful, including commercial release, with no royalty and
no attribution requirement.

Third-party components are listed in
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md), generated from the build —
every one of them free of charge and permissively licensed. GPL and LGPL
dependencies are denied by `cargo deny` and the build fails if one appears.
