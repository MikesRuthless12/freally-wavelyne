# Freally Wavelyne — Unique Features, for approval

**Date:** 2026-08-24 · **Owner:** Mike Weaver
**Status:** ✅ **APPROVED IN FULL, 2026-08-24.** Mike read every entry end to end
and approved all of them. Every feature below is in `docs/product-roadmap.md`
with a `TASK-` id, a phase and a version rung, and is specified in
`docs/build-prompts-guide.md` § F-01 – § F-37. Nothing was parked and nothing was
quietly deferred — the *"Things I would drop"* table in § 6 is the only list of
what is **not** being built.

⛔ This document is private (`.gitignore`). It is kept as the record of what was
approved and when, not as an open question.

This is the one document that gates the others. `product-roadmap.md`,
`prd.md`, `product-vision.md`, `gtm.md` and `build-prompts-guide.md` are written
**after** this comes back ticked, because a roadmap that plans features you did
not want is worse than no roadmap.

---

## How to use this file

⚠ **Historical.** This section describes how the list was meant to be used
before it was approved in full. It is left in place so the process is on the
record.

Put an `x` in the box for every feature you want in Freally Wavelyne. Leave the
rest empty — an empty box is a **no**, not a "maybe later", and anything you
leave empty will not appear in the roadmap at all.

```
- [x]  yes, build this
- [ ]  no
```

If you want something changed rather than dropped, tick it and write your change
on the line underneath. If you want something that isn't here, add it at the
bottom under **§ 8 — Mike's additions**.

Three things to know while you read:

- **Everything here is free to build and free forever for the user.** Nothing
  below needs a server you pay for, an API key, a subscription, or a licence
  that costs money. Where a feature has a cost or a hard limit, the entry says
  so in its own line rather than hiding it.
- **Nothing here is AI.** No model, no inference, no training, no "smart"
  anything. Every feature below is DSP, music theory, or plain deterministic
  software. This is the same charter Freally MIDI Master ships under and it is
  a selling point, not a limitation.
- **Each entry names what nobody else has.** If FL Studio 2026, Ableton 12.4.3,
  Bitwig 5, Studio One 7, Reaper 7, Logic 11, Cubase 14, Reason 13, Waveform or
  Ardour already ships it, it is not on this list. Where something *nearly*
  exists somewhere, the entry says what is different.

---

## § 1 — Collaboration: the thing you actually build the DAW around

You already have the room, the cameras, the voice and the chat in the brief.
These are the features that make a *session* out of a video call.

- [x] **1.1 — Kumite (Beat Battle Mode).**
      A room can be switched into turns. Each producer gets N bars and a clock;
      when the clock runs out the transport hands the pen to the next person,
      the previous person's parts lock, and the room hears the record grow one
      turn at a time. A "rounds" counter, a shared timer, and an end-of-battle
      playback that plays every round back to back.
      *Nobody has it.* Beat battles are the single biggest live format in
      producer culture — Rhythm Roulette, beat cyphers, Discord battle servers —
      and every one of them is currently run with a screen share and an honour
      system. This is the feature Wavelyne gets known for.
      *Cost: $0. It is a state machine over the room you are already building.*

- [x] **1.2 — Takeover ("you drive").**
      Hand a specific track, device or window to another producer in the room
      for as long as you want, then take it back with one key. Their cursor
      moves in *your* project, scoped to exactly what you handed over, and
      everything they do is one undo step on your side.
      *Nobody has it.* Screen share shows; this lets them touch. Scoping is what
      makes it safe, and scoping is what nobody has attempted.

- [x] **1.3 — The Split Sheet (authorship ledger).**
      Every note, clip, automation point and device change in a room is
      attributed to whoever made it. At the end of a session Wavelyne can print a
      **split sheet** — who contributed what, by part, by bar count, with a
      contribution percentage you can edit — plus a credits block for the
      release.
      *Nobody has it, and it is the single most-asked-for thing in real remote
      collaborations.* Splits get argued about six months later, over text
      messages nobody kept. This is a receipt.

- [x] **1.4 — Bar-Ahead Jam (honest low-latency playing).**
      Real-time playing across the internet under 30 ms is physically
      impossible and every product that claims otherwise is lying about
      distance. Wavelyne does the honest thing instead: what you play is quantised
      to the **next bar** on every other peer's timeline, so all four of you
      hear one coherent grid with nobody's part smeared. A visible "you are
      playing into bar 9" readout, and a local-monitoring path that is always
      instant for *you*.
      *Nobody in a DAW has it.* JamKazam and Sonobus chase zero latency and
      break outside a metro area; this chases *musical* coherence and works
      London-to-Los-Angeles.

- [x] **1.5 — Listen-in rooms (spectators).**
      Up to a set number of people can join a session as **listeners** — they
      hear the master and the chat, they see the arrangement scroll, and they
      cannot touch anything. A one-click "open the doors" from inside the DAW.
      *Nobody has it.* This is a livestream that originates inside the session
      instead of through OBS, and it is the direct feed for your YouTube and
      Discord.
      ⚠ *This one has a real limit: mesh audio to many listeners costs upload
      bandwidth. Realistically 3–6 listeners without a server. Ticking it means
      accepting that ceiling.*

- [x] **1.6 — Shared File Explorer.**
      Any producer in the room can browse — and audition — anybody else's
      sample folders, and drag a sample straight out of someone else's library
      into their own arrangement. The file transfers over the same peer
      connection, one file at a time, with the owner able to revoke a folder at
      any point.
      *Nobody has it.* Everybody currently does this with Dropbox and a
      forty-minute delay.

- [x] **1.7 — Room codes with no server at all.**
      One producer copies a room code into Discord. Everyone else pastes it in.
      There is no account, no login, no signalling server that can go down,
      nothing to keep running and nothing anybody can switch off.
      *Nobody has it* — everyone else needs an account because everyone else
      needs a server. This is the same design that Freally MIDI Master's
      collaboration epic settled on and it is the reason it can be free forever.

- [x] **1.8 — The phone as a control surface.**
      Point your phone's browser at the same room and it becomes an XY pad, a
      bank of faders, a transport remote, and a second camera angle — over the
      exact same peer connection, no app to install.
      *Nobody has it as a first-class feature.* Touchable and Lemur are separate
      paid apps over a local network; this is in the box and works across the
      internet.

---

## § 2 — Writing and arranging: what makes the arrangement view better than Ableton's

- [x] **2.1 — The Cut (draw a slash, and it slices).**
      Draw a stroke across the arrangement at any angle with the blade tool. It
      splits **every clip it crosses** at the exact point of intersection, and
      the *angle* of the stroke sets the crossfade slope — a steep stroke is a
      hard cut, a shallow one is a long blend.
      *Nobody has it.* Every DAW has a scissors that cuts one clip at one point.
      This is one gesture for what is currently thirty clicks, and it is the
      single most on-brand interaction the app could have.

- [x] **2.2 — Session Rewind (scrub your own history).**
      A second timeline — not of the song, of **the session**. Drag it and watch
      the arrangement rebuild itself backwards. Stop anywhere and press
      **Branch** to fork the project from
⟦RECOVERY: 12899 bytes of this file could not be recovered here⟧
