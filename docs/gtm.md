# Freally Wavelyne — Go-To-Market

**Date:** 2026-08-24 · **Rewritten for the merge:** 2026-10-28 (TASK-305) · **Owner:** Mike Weaver
**Read `docs/product-vision.md` first** — audience, positioning, brand voice and
the competitive narrative live there and are not repeated here.

⛔ **This document is private** (`.gitignore` — see the roadmap's
*private-documents rule*). Nothing in it is published as written.

⛔⛔⛔ **THE MERGE changes this document in three ways** (owner, 2026-10-27/28):
1. **The audience is producers *and* learners.** Handscore's stage, sheets and
   lessons come in, and MIDI Master, Flipcopy and Takelight ship inside the
   installer.
2. **There is no store and nothing is sold, ever.** Everything is free, so
   there is no launch-week selling, no price, no checkout and no funnel.
3. **No public download at `v1.0.0`** until the owner decides (2026-10-28,
   TASK-301 (g)). So *launch week* below is a plan for the day he opens
   downloads, not a date that follows the tag. Until then the builds stay
   private, and the channel and the community are the whole of the work.

⚠ **The name, a dated note:** this product was *Freally Ronin* until 2026-09-10
(`f44b549`), and this document kept that name until 2026-10-28.

---

## The one-paragraph version

There is nothing to download until `v1.0.0`, and none public at `v1.0.0` until
the owner decides. That is the whole strategy, not an obstacle to it. The product
is free and there is no store, so there is no revenue to optimise and no funnel
to build. The only thing worth building before launch is **an audience that is
already waiting**. That audience is producers and the people learning to play
what they make. Both are reached by other producers and players, and they
gather in two places: **Discord and YouTube**. So the plan is to build in public,
make the version ladder on the docs site the public scoreboard, and turn the beta
into an event that a thousand people already care about. Then two things turn
every user into a channel: Session Timelapse, and the stage, a performance worth
filming.

---

## 1. Market context

### The landscape

| Segment | Who | What they charge | Collaboration |
|---|---|---|---|
| Premium DAWs | Ableton, FL Studio, Logic, Cubase, Studio One, Bitwig | $99–$999, upgrade-priced | **None** |
| Budget / free-ish | Reaper ($60), Cakewalk, Waveform Free, GarageBand | $0–$60 | **None** |
| Open source | Ardour, LMMS, Zrythm | $0 | **None** |
| Cloud collaboration | BandLab, Soundtrap, Amped Studio | free–$15/mo | Yes, but browser-bound and account-gated |
| Dead | Ohm Studio | — | Yes. Died of its server bill |
| Learning and performance (from Handscore's survey, 2026-10) | Synthesia, AR Pianist, falling-notes visualizers | Paid packs, or a subscription | **None**, and none of them is a DAW: they generate nothing and run outside the session |

**The gap is exactly the thing Wavelyne is:** a real DAW that collaborates, that
is free, that has no server behind it to pay for, and that plays every part back
with real hands and teaches it.

### Why now

1. **Subscription fatigue is real and loud.** Every DAW community has a thread
   about it every month.
2. **AI backlash in music is at its peak.** Producers watched generative audio
   flood the platforms they sell into. A DAW with a *written, gate-enforced*
   no-AI charter is a position, not a niche — and no competitor can copy it
   without abandoning their own roadmap.
3. **Remote collaboration is normal now** and the tooling never caught up. The
   default is still Dropbox and a screen share.
4. **CLAP has arrived**, which means a new DAW can host modern plugins without
   negotiating with anyone.
5. **Discord is where producers actually live**, and it costs nothing.
6. **The most-watched music-lesson content online is a camera on a player**
   (Handscore's founder's why). The stage makes that shot from any track.

### Opportunity size

Not a market-sizing exercise — a free product does not have a TAM. The honest
number is *how many producers would try a free DAW that lets them work with their
friends*, and the useful proxies are: r/WeAreTheMusicMakers ~2M, r/FL_Studio
~500k, the top ten beat-battle Discords ~300k combined. **Getting 1,000 of them
into a Discord before launch is the whole pre-launch goal**, and it is very
achievable.

---

## 2. Launch strategy

Three phases, mapped to the ladder rather than to a calendar — because the ladder
is what actually moves.

| Phase | Ladder rungs | Goal | Public |
|---|---|---|---|
| **Pre-launch** | `v0.0.1` → `v0.16.0` (PART M ends at M10) | Build the audience while there is nothing to download | YouTube + Discord running; the docs site with no downloads |
| **Soft launch** | `v1.0.0-beta.N` → `v1.0.0-rc.N` | Beta in testers' hands, defects found by real producers and learners | Docs site live **with no downloads**; ☐ who tests the merged beta is asked at TASK-500 |
| **Public launch** | `v1.0.0`, then **the owner's word** | The first downloads that have ever existed | ⛔ Not at the tag: only when the owner opens downloads (2026-10-28) |

⚠ **A dated note on the ladder:** until 2026-10-27 the rungs here were Wavelyne's
own (`v0.6.0`, `v1.0.0b`, `v1.0.0RC`). The merge shelved that RC and gave the
merged DAW the ladder above (TASK-301 (a)).

⛔ **The no-downloads rule is a marketing asset, not a limitation.** "There is no
beta, no preview, no early access — it ships when it's ready" is a promise almost
nobody in software makes, and it is repeatable content on its own.

---

## 3. Pre-launch playbook

Weeks are counted backwards from the merged beta (`v1.0.0-beta.1`), not from
`v1.0.0` — the beta is the moment that matters.

### Week −24 to −20 — the channel exists

- **YouTube:** channel up. Video 1: *"I'm building a free DAW where four people
  work in the same session, and real hands play every part. Here's why."* Show
  the splash, the family look, the roadmap's ladder. ⛔ Do not show a mock-up as if it were working
  software — this brand does not do that.
- **Discord:** server up. Five channels: `#announcements`, `#the-build`,
  `#feature-requests`, `#battles`, `#general`. ⚠ Do not open twenty channels for
  eleven people.
- Post video 1 to r/WeAreTheMusicMakers, r/FL_Studio, r/ableton, r/edmproduction,
  and three beat-battle Discords **after reading each one's self-promo rules**.

### Week −20 to −14 — the build series

- **One video per week, unbroken.** That is the whole discipline. Each one is
  15–25 minutes, follows one roadmap phase, and ends with what is next.
- The titles that work here are problem-shaped, not progress-shaped: *"Why every
  DAW's undo is broken, and what I did instead"* beats *"Phase 3 complete"*.
- **Shorts:** two per week, cut from the long video. The Cut gesture, a meter, a
  knob drawing its own curve, and from M3 the stage's hands. ⚠ These are the discovery engine; the
  long videos are the retention engine.
- Discord: a `#the-build` post per phase gate with screenshots. Ask one specific
  question each time — *"what's the shortcut you'd miss most?"* — and act on the
  answers visibly.

### Week −14 to −8 — the room

- ⛔ **The `v0.5.0` and `v0.5.5` videos are the most important content this
  project will make.** Two producers, two countries, one session, on camera. That
  clip is the product.
- ⛔ **And the `v0.9.0` video is the merge's.** A song dragged from MIDI Master
  plays while hands play its piano, guitar, bass and drums. That clip is the
  learner's half of the product (M3).
- Approach the beat-battle Discords with something concrete: *"Kumite is a battle
  mode built into the DAW. Would your server run an event on it?"*
- Start the **tester list** — a Discord role people opt into, capped at a number
  you can actually support (start at 100).

### Week −8 to −4 — the site and the manual

- Docs site live in 18 languages, ⛔ **with no downloads on it**.
- The illustrated documentation (§ F-33) lands here. *"The manual is done before
  the beta"* is itself a post — almost no free software can say it.
- Repo goes public. A video walking the codebase: the charter, the licence gate,
  the denylist gate, the eleven-step DoD. ⚠ This is the video that converts
  sceptics, because it is verifiable.

### Week −4 to 0 — the beta run-up

- Countdown posts on the ladder, weekly.
- A *what the beta is and is not* post: four peers, ~10 % connection failure,
  unsigned binaries, what to do when SmartScreen complains. ⛔ Say all of it
  **before** they hit it.
- Tester onboarding: how to install, how to report from inside the app
  (§ F-28), what a good report contains.

---

## 4. Beta week (`v1.0.0-beta.1`)

| Day | Action |
|---|---|
| **Mon** | The beta to its testers, privately (no public download, 2026-10-28). Video: *"It's in your hands"* — install, first sound, MIDI Master's first song on the arrangement, the stage, first room, in ten minutes. Tester role pings. |
| **Tue** | Live in `#beta-reports` all day. Answer everything. ⛔ Every report gets a reply, even "can't reproduce, here's what I need". |
| **Wed** | First patch build if anything is bad. Shipping a fix inside 48 hours is the single best trust signal available. |
| **Thu** | **First community Kumite battle**, run in Wavelyne, streamed. |
| **Fri** | Public post: what broke, what is fixed, what is not. ⛔ Publishing the bug list is on-brand and nobody else does it. |
| **Weekend** | Watch. Do not ship. |

---

## 5. Launch week — when the owner opens downloads

⛔ **Not the week of the `v1.0.0` tag** (owner, 2026-10-28: no public download at
`v1.0.0` until he decides). This is the plan for the week he opens them, and it
**sells nothing**: no price, no checkout, nothing to unlock.

| Day | Action |
|---|---|
| **Mon** | Downloads live, on the owner's word. The docs site's downloads section flips on (TASK-543, the three bans lifted together). Launch video: the whole thing, twelve minutes, no talking head at the start. |
| **Tue** | Reddit — one honest post per subreddit, written for that subreddit, plus the four-peer and no-TURN limits stated up front. ⛔ Never the same copy-paste in five places. |
| **Wed** | Hacker News: *"Show HN: A free DAW where four producers work in the same session, and real hands play every part — no server, no account, no AI"*. Be in the thread all day; the architecture is the interesting part there, not the music. |
| **Thu** | Producer YouTubers, music-lesson channels and the beat-battle Discords: a personal message each, with a 60-second clip, no press kit. |
| **Fri** | **Launch-day Kumite tournament**, streamed, with the community. |
| **Weekend** | Answer everything. Ship nothing. |
| **Following Mon** | *"What launch week actually looked like"* — numbers, bugs, what broke. |

---

## 6. Post-launch, weeks 1–12

- **Weeks 1–2:** defects only. A `v1.0.1` within two weeks is expected and is a
  good look, not a bad one.
- ⚠ These weeks count from the day downloads open, not from the tag.
- **Weeks 3–6:** the Build N1 drivers (JACK/PipeWire, AU) — the top request
  ⚠ **ASIO was removed from the plan on 2026-08-25** (owner's decision; see
  standing decision 0a). Windows low-latency ships earlier instead, as WASAPI
  exclusive + `IAudioClient3` at `v0.4.0`.
  from anyone who did not switch.
- **Weeks 7–12:** Build N2, the room's second half, and **a weekly community
  battle**, which is now the channel's recurring format.
- Throughout: one video a week, unbroken, and a monthly *"what shipped"* post.

**Iteration priorities, in order:** (1) anything that loses work, (2) anything
that stops a producer finishing a record, (3) connection failures, (4) requests
with the most independent voices behind them, (5) everything else.

---

## 7. Channel strategy, ranked by expected return

| Rank | Channel | Why | Cost |
|---|---|---|---|
| 1 | **YouTube (long-form build series)** | Producers learn from video; a build series compounds; every video is permanently searchable | Time |
| 2 | **Discord (own server)** | Where the loyalty lives, where battles run, where the beta happens | $0 |
| 3 | **YouTube Shorts / TikTok** | Discovery. The Cut, a live room and the stage's hands are 15-second-shaped, in 16:9 and 9:16 | Time |
| 4 | **Reddit** | High-intent, hostile to marketing, receptive to honest build posts | $0 |
| 5 | **Other producers' Discords** | Where the battle communities already are | Relationships |
| 6 | **Hacker News** | Once, at launch, for the architecture | $0 |
| 7 | **Producer YouTubers** | One good 10-minute review outperforms everything above — but only after 1.0 | Relationships |
| — | **Paid ads** | ⛔ No. No budget, and this audience does not convert on ads | — |
| — | **Press** | ⛔ Not chased. Music-tech press will come to a free DAW with live collaboration on its own | — |

---

## 8. Content strategy

**Three formats, and only three.**

1. **The build video** — weekly, 15–25 min, one phase or one hard problem.
   *"Why the audio thread can't allocate"*, *"How four people undo without
   undoing each other"*, *"Extracting MIDI from audio with no AI"*.
2. **The short** — 2×/week, 15–45 s, one gesture. Silent-friendly with captions,
   because most of them are watched muted.
3. **The written phase note** — one Discord + docs-site changelog post per phase
   gate, with screenshots.

**What makes this brand's content different:** it publishes what did not work.
The silent-pass tests, the GPL dependency that had to be replaced, the allocation
found on the audio thread. ⛔ **Nobody else does that, and it is the most
credible thing available to a solo developer competing with companies.**

**Never:** a video called "10 tips", a thumbnail with a shocked face, a title
with a number in it that is not a version, a claim the software cannot back, or
a mock-up shown as working software.

---

## 9. Community strategy

**Discord is the product's second surface.**

- `#announcements` — phase gates and releases only. Low volume, high signal.
- `#the-build` — screenshots, questions, decisions. **The owner posts here
  weekly, without fail.**
- `#feature-requests` — read, tagged, and answered. ⛔ A request that becomes a
  roadmap task gets its task id posted back into the thread. That single habit is
  what makes a community feel heard.
- `#battles` — Kumite events. This is the channel that grows on its own.
- `#learning` — from M5: a course finished, a part learned off the stage. The
  learners' half of the community.
- `#beta-reports` → `#bugs` after 1.0.
- `#showcase` — Session Timelapse videos and Discord Session Cards. ⛔ **This
  channel is the growth loop**: the product makes the content, the community
  posts it, other producers ask what it is.

**Rules:** every question answered, no exceptions in the first year. No
moderation drama — three clear rules, enforced quietly. **Never promise a date.**
The ladder is the only schedule and it has no dates on it.

---

## 10. Key metrics

| Stage | Metric | 90 days | 6 months | Launch +3 months |
|---|---|---|---|---|
| Acquisition | Discord members | 100 | 1,000 | 5,000 |
| Acquisition | YouTube subscribers | 250 | 2,000 | 10,000 |
| Acquisition | Videos published | 12 (unbroken) | 26 (unbroken) | 39 (unbroken) |
| Activation | Beta testers | — | 100 | — |
| Activation | Downloads | ⛔ 0, deliberately | ⛔ 0, deliberately | 10,000, counted from the day the owner opens downloads |
| Retention | Weekly `#showcase` posts | — | 5 | 50 |
| Retention | Community battles run in Wavelyne | — | 1 | 12 |
| Quality | Phases closed with real CI green on 3 OSes | 100 % | 100 % | 100 % |
| Revenue | — | $0, forever, by design: no store | | |

⚠ **Downloads before 1.0 is a metric whose target is zero.** It is on the table
so that nobody quietly redefines success.

---

## 11. Budget

**$0/month, and that is a design property rather than a constraint accepted
reluctantly.**

| Item | Cost |
|---|---|
| GitHub (repo, Actions, Pages) | $0 |
| Discord | $0 |
| YouTube | $0 |
| Servers, database, TURN, SFU, CDN, analytics | $0 — none exist |
| Domain (optional; `github.io` works) | ~$12/year |
| **Code signing (Q8)** | ⚠ $0 today. Azure Trusted Signing ≈ $10/month and the Apple Developer Program $99/year are the documented upgrade path in `packaging/SIGNING_UPGRADE.md` — a configuration change, not a rewrite |
| Recording gear | Already owned |

If donations are ever accepted, they are a link on the docs site and ⛔ **never
touch the application**.

---

## 12. GTM risks

| Risk | Mitigation |
|---|---|
| **The build series breaks its cadence** and the audience decays | Record two videos ahead. A phase gate always produces something showable. ⛔ Missing a week is worse than posting a short one |
| **The audience arrives before the product** and gets bored waiting | The ladder is public and moves visibly; the beta is a real event with a real date-free countdown |
| **"Free forever" is not believed** | The licence, the EULA, the credits page and the build gates are all public and checkable. Make the codebase-walkthrough video. ⚠ A dated note: the fleet's plan to sell (2026-10-09 to 2026-10-27, through Polar) was reversed by the merge before anything was built; say so plainly if asked |
| **The audience waits longer than the tag** (no public download at `v1.0.0`) | Say it before the tag, in the same voice as the four-peer limit: the builds are tested privately until the owner opens them |
| **Learners find a DAW too dense** | The lessons are a view of their own, with a scratch project, and the tutorial starts from the browser (FR-084) |
| **Connection failures dominate the reviews** | Say ~10 % up front, everywhere, before anyone hits it. FR-C09 diagnoses specifically. Ship the coturn guide at launch |
| **A big DAW announces live collaboration** | Theirs will need an account and a server. Ours is free and serverless — and Kumite, the Split Sheet and the Cut are not things a large company ships quickly |
| **Unsigned binaries scare people off** | A dedicated docs page with screenshots of the SmartScreen and Gatekeeper flows, and the signing upgrade path published rather than hidden |
| **Solo-developer burnout** | Phases are demoable, the community is motivating, and the Nice-to-Haves are explicitly post-1.0 |
| **A battle community adopts it and it breaks under them** | Kumite gets its own manual matrix in `Live-To-Do.md`; the first public battle is small and run by the owner |
