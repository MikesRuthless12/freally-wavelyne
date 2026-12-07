# Competitor matrix

⛔ Private (`.gitignore`). Candid assessments of named products.
**Last reviewed:** 2026-08-24.

| Capability | FL 2026 | Live 12.4.3 | Logic 11 | Studio One 7 | Cubase 14 | Bitwig 5 | Reaper 7 | Ardour | BandLab | **Wavelyne 1.0** |
|---|---|---|---|---|---|---|---|---|---|---|
| Price | $99–$899 | $99–$799 | $199 | $99–$399 | $99–$579 | $99–$399 | $60 | free | free/$ | **free** |
| Windows | ✅ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | web | **✅** |
| macOS | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | web | **✅** |
| Linux | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | web | **✅** |
| VST3 host | ✅ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | **✅** |
| CLAP host | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | ❌ | **✅** |
| Arrangement view | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | basic | **✅** |
| Comping | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | **✅** |
| **Live multi-user session** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ cloud | **✅ P2P** |
| **Video/voice in the DAW** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **No account required** | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | **✅** |
| **Authorship / split sheet** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **Battle / turn mode** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **Session history scrub + branch** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **Multi-clip angled slice** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **Role-split audio→MIDI** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **Reusable automation shapes** | ❌ | ❌ | ❌ | ❌ | ❌ | ~LFO | ❌ | ❌ | ❌ | **✅** |
| **Never-deleted takes** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ~ | ❌ | ❌ | **✅** |
| **Lyric lane on the timeline** | ❌ | ❌ | ~ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **Timelapse video export** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| **Style generators built in** | ~ | ❌ | ~ | ~ | ~ | ❌ | ❌ | ❌ | ~ | **✅** |
| Generative **AI** features | ✅ | ✅ | ✅ | ✅ | ✅ | ~ | ❌ | ❌ | ✅ | ⛔ **never** |
| Telemetry | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ | ⛔ **never** |

## Where the field's headline features fail our charter — and what we ship instead

| Their feature | Why it fails here | Wavelyne's answer |
|---|---|---|
| Cloud collaboration (BandLab, Soundtrap, Splice Studio) | Needs servers, accounts and a bill | Serverless room codes, four peers, $0 forever (§ F-07) |
| Stem separation (Live 12, Logic, Studio One) | Neural nets — charter rule 2 | Not shipped, and the docs say why. Stem-to-Generators (§ F-11) does the useful half with DSP |
| AI generation (FL, Live, Cubase) | Charter rule 2 | The five procedural generators from Freally MIDI Master, dataset-driven and seeded |
| Subscription tiers | Charter rule 1 | Everything in the free build |
| Marketplace / store | Needs payments and moderation | Discord, and recipe strings (§ F-18) |

## Lessons from the one that died

**Ohm Studio** (2011–2018) was the closest thing to Wavelyne that has ever shipped:
real-time multi-user DAW sessions, on a real DAW. It died because every session
went through its servers, and the servers had a bill that free users could not
cover. ⛔ **That is the failure Wavelyne's architecture is designed around** — no
server, no account, no relay, no SFU — and it is why the four-peer mesh limit is
accepted openly rather than engineered around.

## Re-review template

For each new competitor release: what did they add · does any of it need a
server · does any of it need a model · does it touch one of our unique features ·
does anything in it belong in Part II of the roadmap · does the matrix above
change. Record the date and the version reviewed.
