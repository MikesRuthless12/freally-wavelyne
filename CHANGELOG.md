# Changelog

All notable changes to Freally Ronin are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
the version numbers follow the ladder published on the docs site.

⚠ **There are no releases yet, and no downloads before `v1.0.0`.** Rung tags
before then exist so the ladder is verifiable; their artifacts are built and
verified but not published.

## [Unreleased]

Nothing. The next entry will be `v0.0.1`.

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
