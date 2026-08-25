# Changelog

All notable changes to Freally Ronin are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
the version numbers follow the ladder published on the docs site.

⚠ **There are no releases yet, and no downloads before `v1.0.0`.** Rung tags
before then exist so the ladder is verifiable; their artifacts are built and
verified but not published.

## [Unreleased]

**The shell.** Phase 1 of the `v0.1.0` rung. ⚠ **Not a rung tag** — `v0.1.0`
covers Phases 1 and 2 together and is tagged when Ronin makes a sound.

### Added

- **A borderless window with its own titlebar** and − □/❐ ✕. The drag region
  excludes the controls, double-click maximises, and aero-snap keeps working
  because the drag is handed to the operating system's own move loop. Window
  position and size are remembered per machine — and **never restored onto a
  display that is no longer connected**.
- **The panel system**: File Explorer, Generators, Editor, Mixer and Room, each
  shown and hidden by an image button that *is* the region's state, on
  `Ctrl/⌘+1…5`.
- **Twelve panel glyphs**, drawn in-house on a 24 × 24 grid in `currentColor`,
  and a gate that renders every one of them at 16 px and fails if any two share
  a silhouette.
- **The layout frame** — the grid from the design, keyboard-operable splitters,
  and regions that collapse in a documented order as the window narrows, with
  the button for a region that cannot fit disabled and saying why.
- **Proportional resizing**: one scale factor, computed in one place, with type
  scaling more slowly than geometry, swept at eight widths from 1280 to 3840 for
  dead gutters and undersized hit targets.
- **Three themes states — system, light and dark — remembered per machine**, and
  the swap rides the cut.
- **The cut**: one diagonal wipe, on one axis, used by every modal, every panel
  and the theme swap. Under `prefers-reduced-motion` it is a different path
  rather than a shorter one, and the wipe layer is never mounted.
- **The Settings modal** with all ten sections, `Esc`, a focus trap, live apply
  and per-machine persistence. Sections with no subsystem behind them yet say
  so rather than drawing controls that change nothing.
- **A remappable keyboard shortcut table** — one table, read by the handlers and
  rendered into Settings, with conflicts refused by name.
- **Six core controls** — Knob, Fader, Meter, Toggle, Selector and NumberField —
  sharing one gesture, with meter ballistics that are pure and tested frame by
  frame.
- **The splash**: the Ronin leaps, the blade strikes, and the cut wipes it away
  to reveal the arrangement. Any key or click skips it, it never extends cold
  start, and the 2 MB artwork is downscaled at build time.
- **The first-run agreement**, rendered from `EULA.md` itself and recorded
  against a hash of that text, so a materially changed agreement asks again.
  Nothing works before acceptance — including every keyboard shortcut.
- **Bug and crash reporting.** A Rust panic writes a report before the process
  goes; a render failure writes one and **leaves playback running**. Reports are
  local, shown in full, capped at the newest twenty, and redacted of every
  absolute path and address. ⛔ Nothing is ever transmitted automatically, and
  *open a pre-filled issue* hands a URL to your browser rather than making the
  request.

### Changed

- The `bindings` gate is a real drift gate rather than a test that overwrites
  what it checks: it snapshots, regenerates and compares, and fails when the
  export produces nothing at all.
- The Playwright gates select by **project** rather than by naming spec files —
  a new spec used to run locally and never in CI.

### Fixed

- The cut's mask animation ran the wrong way, so every modal, every region and
  the splash faded to **completely invisible** about 260 ms after appearing,
  while remaining clickable. Found by eye; now pinned by a keyframe assertion
  and by tests that compare real pixels.
- A preference changed within 250 ms of quitting was lost, because the write is
  debounced and nothing flushed it on the way out.

**Found by the phase gate's own reviews, and fixed here:**

- ⛔ **A crash report left the machine unredacted.** The Rust side redacted on
  the way to disk, but the dialog re-joined the raw error itself — so the copy a
  user could put on the clipboard, download, or paste into a **public GitHub
  issue** was the one nothing had redacted, under a banner promising it
  contained no file paths. There is now one report: composed and redacted once,
  in Rust, and that is the text shown and the only text that can be sent. With
  no backend to redact with, the send buttons are not offered at all.
- ⛔ **Quitting maximised destroyed the window's real size.** The stored
  rectangle was the maximised one, so un-maximising next launch restored to the
  size it already was, and the arranged size was gone for good.
- ⛔ **The two processes that write `preferences.json` could each erase the
  other's half.** On close the front end's flush and Rust's geometry save fire
  together; whichever landed second won the whole file, costing either the
  window position or the last quarter-second of theme, layout and acceptance.
  Both writes now merge, so the order stops mattering.
- ⛔ **The window's minimum size was declared in logical pixels** while every
  other use of the same constants is physical. At 150 % scaling the first
  window opened screen-sized and hanging off the edge instead of centred, and
  the collapse breakpoints below 1280 could never fire.
- ⛔ **A peer address at the end of a sentence, or with a port, was not
  redacted** — the token carried the full stop, so it split into five parts
  instead of four and the check failed open. IPv6 was never redacted at all.
- ⛔ **Two crash reports in the same second overwrote each other**, on a feature
  whose rule is never to ask a user to reproduce before collecting the file.
- ⛔ **The reflow lock was a flag rather than a count**, so the first pointer
  released cleared a hold another drag still owned — the window reflowing under
  a hand still dragging, which is the exact failure § F-35 forbids.
- A shortcut rebound to `+` could never fire: the chord's separator and its key
  are the same character, so the key parsed as empty. It stored, displayed and
  did nothing.
- The declined agreement card had no focus trap, so a keyboard user could Tab
  out through the opaque scrim and press the titlebar's buttons.
- `initialLocale`'s stored-locale rule was unreachable code; the real decision
  skipped its validation, handing a language Ronin does not ship straight to
  i18next. The footer's language picker also never persisted the choice.
- Focus was returned only when a modal stayed mounted, and two of the three
  unmount instead.

**Gates that could not fail, now made real:**

- The `bindings` drift gate never emptied the directory before regenerating, and
  ts-rs only writes — so its "stale binding" and "nothing generated at all"
  branches were both unreachable. Verified by planting an orphan binding and
  watching the gate go red.
- Four e2e assertions resolved against state that was already true before the
  keystroke they were testing, and `dismissSplash` sampled for a splash that had
  not mounted yet — letting the overlay swallow the next click in every test
  that opened the application.

---

## [0.0.1] — 2026-08-24

**Foundation, the repository, and the CI spine.** An empty window that builds,
runs, and is defended by every gate this project will ever rely on — written
before there is anything worth defending, because a gate added later is a gate
that has to be retrofitted through everything built without it.

⚠ **A tag, not a release. There are no downloads and will not be until
`v1.0.0`.** The installers for this rung were built, installed, launched and
hashed, and then **retained rather than published**.

### Added

- The repository, the All Rights Reserved licence, the EULA, and a `.gitignore`
  that keeps the private planning documents out **from the first commit**.
- A Cargo workspace of thirteen members — every crate the architecture calls
  for, each a compiling stub — and the Tauri 2 shell.
- The React 19 / Vite / TypeScript / Tailwind 4 front end, and Ronin's design
  tokens: both themes, with the light palette named exactly once.
- All 18 locale catalogues, bundled rather than fetched, English first in the
  picker and the other 17 alphabetically.
- **Fifteen gates**, and `npm run ci:local` to run them the way CI does:
  formatting, linting, types, unit tests, clippy under `-D warnings`, the
  licence allowlist, the generated credits, the product-name check, the
  no-AI/no-telemetry/no-HTTP check, Playwright, and an 18 × 2 theme and
  language sweep.
- GitHub Actions across Windows, macOS and Linux, with every action pinned to a
  commit SHA and every downloaded executable checked against a SHA256.
- `THIRD-PARTY-NOTICES.md` and the in-app credits data, both generated from the
  real dependency graph so neither can drift from what is actually linked.

---

## The ladder

| Version | What it will land |
|---|---|
| `v0.0.1` | Foundation, CI spine, licence and EULA, and an empty window that already installs on three operating systems |
| `v0.1.0` | The shell and the audio engine — it looks like Ronin and it makes a sound |
| `v0.2.0` | The project and the arrangement view — it is a DAW |
| `v0.2.5` | The editors — piano roll, drum grid, automation, comping, the Cut, Kata, Session Rewind |
| `v0.3.0` | Plugin hosting and the stock devices |
| `v0.4.0` | The generators, the File Explorer and Stem-to-Generators |
| `v0.5.0` | The room, core — serverless connection, presence, sync, chat |
| `v0.5.5` | The room, live — voice, video, screen share, Takeover, Kumite, the Split Sheet |
| `v0.6.0` | Identity — the Lyric Lane, Session Timelapse, session cards, the credits page |
| `v1.0.0b` | The public beta, the auto-updater, the docs site and the illustrated manual |
| `v1.0.0-rc.N` | Hardening, optimisation and the full review sweep, aimed by the beta |
| `v1.0.0` | Stable — and the first downloads that have ever existed |
