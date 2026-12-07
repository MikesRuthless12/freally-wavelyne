# Freally Wavelyne — Product Vision

**Date:** 2026-08-24 · **Rewritten for the merge:** 2026-10-28 (TASK-305) · **Owner:** Mike Weaver · **Status:** PART M, the merge
**Product:** Freally Wavelyne — a free, cross-platform DAW for producers **and learners**: peer-to-peer collaboration, real hands on a 3D stage, sheets, lessons and a studio of its own, with Freally MIDI Master shipped inside as its generator
**Licence:** Proprietary, All Rights Reserved · **Price:** Free, permanently · **AI:** None, by charter

> ⛔⛔⛔ **THE MERGE (owner, 2026-10-27/28).** Freally Handscore comes into
> Wavelyne. **Freally MIDI Master, Flipcopy and Takelight stay their own free
> plugins and ship inside Wavelyne's installer** as stock plugins: MIDI Master
> as its generators and song tool, Flipcopy as its audio ↔ MIDI copier,
> Takelight as its vocal chain. Wavelyne generates nothing itself. Everything
> is free. There is **no store**, and **no public download at `v1.0.0`** until
> the owner decides. The roadmap's *⛔⛔⛔ THE MERGE* has his words and answers.
>
> ⚠ **The name, a dated note.** This product was *Freally Ronin*, and its brand
> was a masterless swordsman, until 2026-09-10 (`f44b549`). It is Freally
> Wavelyne since. This document kept the old name until 2026-10-28. § 4 keeps
> the traits that outlived it.

> This document is everything non-technical. `docs/prd.md` is the technical
> blueprint, `docs/product-roadmap.md` is the build plan, `docs/gtm.md` is the
> launch. Where this document and any of those disagree, **this one is wrong** —
> fix it here rather than forking the decision.

---

## 1. Vision & Mission

### Vision statement

**Every producer's DAW is a room, not a seat.** In ten years nobody will accept
that making a record with someone in another country means exporting stems and
waiting. Freally Wavelyne exists to make that obvious a decade early — and to
prove that the software which does it can be free, owned by nobody, and built
without a single machine-learning model in it.

**And every part on the record can be seen played and read.** That is the
merge's half. The owner: *"i think that we could take this to a DAW on a
completely different level with everything that Wavelyne and Handscore were
both ever going to have and reach heights never seen before within a DAW"*
(2026-10-27). The DAW that writes a song also shows real hands playing it,
engraves it as a sheet, and teaches it back to whoever made it.

### Mission statement

Build a DAW that a producer would choose over FL Studio and Ableton on the
merits of its arrangement view alone — and then put three other producers inside
it, live, for nothing. Ship it with Freally MIDI Master as its generator, so an
idea becomes a song in any of 2,413 styles. And let anyone who opens it see
their parts played, read them, and learn to play them, in the same window.

### The founder's why

Seven products already exist and each one solved a piece of this.

| Product | What it proved |
|---|---|
| **Freally MIDI Master** | A generator can be original, offline, dataset-driven and 100 % AI-free. ⛔ It is not lifted into Wavelyne: it **ships inside Wavelyne's installer** as its generators and song tool, a polished product of its own (owner, 2026-10-28: *"i think this would be better to ship an already polished product into Wavelyne as its generators and song arrangement tool"*). Its repository stays the shared-crate library Wavelyne pins by tag. |
| **Freally Handscore** | Generated parts can be **played by real-looking hands** with the technique a teacher would accept, engraved as sheets and TAB, and taught in fifteen courses that listen, all by rule, with no model. It merges into Wavelyne (owner, 2026-10-27). |
| **Freally Flipcopy** | Audio can become MIDI and MIDI audio, by a copy machine a producer drags from. It stays its own plugin and ships with Wavelyne. |
| **Freally Takelight** | An artist's and an era's vocal chain can be one plugin. It stays its own plugin and ships with Wavelyne as its stock vocal chain. |
| **Freally Secretarium** | A competitive wavetable synthesiser can be written in Rust and shipped as CLAP, VST3 and standalone by one person. |
| **Freally Teleprompt** | Lyrics, speech alignment and a transport can live in one Tauri app that works offline. |
| **Freally File Manager** | A file explorer, and a peer-to-peer companion link, at production quality. |

The industry's answer to "how do producers work together" is still Dropbox. Its
answer to "how do we add value in 2026" is a generative model trained on the
records its own customers made. Both answers are wrong, and one person with
seven shipped Rust codebases is in an unusually good position to say so with
software rather than an argument.

### Core values

These are constraints with teeth, not adjectives. Each one has a gate behind it
in CI or it is not a value.

1. **Free is a promise, not a price point.** No tier, no account, no upsell, no
   donation-gated feature, and no store (reaffirmed by the merge, owner,
   2026-10-27). Enforced by the fact that there is no
   payment code path anywhere in the product, and by `check-denylist.mjs`
   refusing any dependency that requires a paid service.
2. **No AI, ever, and it is checkable.** No model, no inference, no training, no
   "smart" anything. Enforced by a denylist gate that fails the build if an
   ML runtime, a model file or an inference crate enters the dependency graph.
3. **Nothing phones home.** No telemetry, no analytics, no crash reporting, no
   update check the user did not press. The only network traffic Wavelyne ever
   makes is a peer connection the user deliberately opened, and two panels the
   user turns on: Downloads and Voting (the owner, 2026-11-14). Enforced by a
   gate that fails the build if an HTTP client is linked outside the `link`
   crate and the one crate those two share.
4. **State the limit out loud.** Four peers. No TURN, so roughly one pair in ten
   will not connect. Stem separation only by our own model, trained here from
   scratch (the owner, 2026-11-14). Every one of those appears in the UI and in the docs, in the
   same voice as the features.
5. **A readout that can lie will.** If a meter shows a number, the engine uses
   that number. If a progress bar moves, work is happening. Where two pieces of
   code can answer the same question, a test asserts they agree.
6. **Every dependency is free of charge and permissively licensed.** MIT,
   Apache-2.0, BSD, MPL-2.0, CC BY 4.0 or equivalent. **GPL and LGPL are
   excluded** — so the closed commercial licence stays possible beside the AGPL (2026-12-04), and
   `cargo deny` is what stops one arriving through a transitive dependency at
   two in the morning. Freally MIDI Master already caught `vst3-sys` this way.
7. **Both themes, all 18 locales, every phase.** Not a polish task. A string
   added in one language and a colour hard-coded in one theme are both build
   failures.

---

## 2. User Research

### Primary persona — Deshawn, 24

Makes beats in FL Studio in his bedroom. Six years in. Fluent in a piano roll,
a mixer and a sampler; has never paid for a plugin he did not have to. Posts to
YouTube and TikTok. Lives in three Discord servers where beats get traded daily
and battles run weekly on screen shares and an honour system.

- **What he has:** a Windows machine, an audio interface, a MIDI keyboard, a
  cracked-plugin folder he is quietly nervous about, and a collaborator in
  another country he has been mailing stems to for a year.
- **What he wants:** to work with that collaborator *in the session*, and to
  stop paying for upgrades.
- **What he will not tolerate:** an account, a subscription, a DAW that only
  runs on one OS, and AI-generated anything near his work — he watched it flood
  the market he is trying to sell into.
- **What would make him switch:** the arrangement view has to be at least as
  good as what he already has. Collaboration is the reason he tries it; the
  arrangement view is the reason he stays.

### Secondary personas

| Persona | Why Wavelyne | Their sharpest need |
|---|---|---|
| **The topliner** — writes and c
⟦RECOVERY: 45110 bytes of this file could not be recovered here⟧
