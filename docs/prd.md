
⟦RECOVERY: 147456 bytes of this file could not be recovered here⟧
 `ATTRIBUTION.md` and the notices | Charter rule 4; the sheets | ✅ Closed 2026-11-02 (TASK-390) |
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
