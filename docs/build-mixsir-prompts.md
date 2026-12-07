# Freally MixSir — Build Prompts

How a phone becomes a second pair of speakers **and** a way out of the studio,
and what an agent building it is held to.

`docs/product-roadmap.md` **FMM-N67** points here. This file is the
specification; the roadmap is the checkbox. Read this once, then work the
prompts in § 11 in order.

⛔ **Freally MixSir is the COMPANION, not a rename of the host.** Freally MIDI
Master keeps its name, its `CLAP_ID` and its VST3 class id — the identity a DAW
saves inside a project file. MixSir is the thing the phone runs, the way
‹vendor›' *Mix Link* is a separate thing from their plugins. Nothing in this
document touches the host's identity.

Owner, 2026-09-01: *"get it 'Mixer', but spelled 'MixSir'"*.

⛔ **This file is written to be portable**, because MixSir is built in **Freally
MIDI Master** *and* handed to **Freally Ronin** (the DAW) — owner, 2026-09-01:
*"i also want to ensure that 'MixSir' is on 'Freally Ronin' as a feature as well
... so that i can build the same type of companion"*. It names behaviour and the
reasoning behind it rather than one codebase's symbols. Where a rule is specific
to one product, § 1 says so.

---

## ⛔ 0. THE ONE RULE THAT OUTRANKS EVERYTHING ELSE HERE

**What the phone receives has to survive leaving the building.**

Owner's scenario, in his words: *"you leave your house and go to [your friend's]
and they don't have the app yet or they haven't seen what kind of instruments
you used"*.

That sentence contains the whole architecture, because a friend's house is a
**different network**. A live stream dies at the front door. A file does not.

⚠ **So the download is the product and the stream is the bonus** — not the other
way round, which is how this feature is usually built and why the usual version
disappoints. Every one of the owner's stated payoffs — showing a friend, posting
to Discord, hearing it on phone speakers — is served by a file on the phone.
Exactly one of them (the reference check at the desk) needs the stream.

▶ **Ship the file first.** It is also the cheaper half, and it builds every piece
the stream needs anyway: the sidecar, the pairing, the token, the phone page.

⛔ **And no app install.** The phone opens a browser; the QR carries a URL. Mix
Link requires installing Mix Link, which fails the owner's scenario on its own
terms — *"they don't have the app yet"* is the whole point. A companion that has
to be installed before a stranger can hear your track is not a companion.

---

## 1. Where this lives in each product

| | Freally MIDI Master | Freally Wavelyne (DAW) |
|---|---|---|
| The sidecar | `link/`, feature `sidecar` — `str0m`, `tungstenite`, `audiopus`, `aec3` | **`crates/wavelyne-link`** — *"the collaboration sidecar: rooms, signalling, capture and media encode"*. Same shape, already named for it. |
| Why the host must not link it | The CLAP loads inside somebody else's DAW; a C codec in that binary moves binary size and the `cargo deny` graph on three OSes | Wavelyne **is** the host, so the pressure is different — but the sidecar still owns the socket, because a DAW that binds a port in-process trips a firewall prompt at launch |
| What a "part" is | The **five generators** — drums, melody, countermelody, bassline, chords. A fixed, known set. | ⚠ **Arbitrary tracks.** The phone mixer mirrors the project's tracks, so the strip count is discovered, not fixed. |
| The arrangement | `engine::pattern::Song`'s `sections` (§ 8) | The DAW's own timeline |
| §§ 0, 4, 5, 6, 7 (rule, shape, token, page, mixing) | unchanged | unchanged |

⛔ **§ 0 and § 5 are the parts that must not be re-derived.** If the two products
disagree about whether the phone gets a file or a stream, or about whether the QR
carries a secret, then a producer who uses both is holding two different security
models and two different offline stories — and will be wrong about whichever one
they used second.

▶ **Same rule the synth crate and the explorer already follow**
(`build-prompts-guide.md` § "The spec files"): author once, adapt the wrapper.
*Writing a violin twice is how the two violins start differing.*

⚠ **The strip count is the one real divergence**, and it is contained: § 7's
mixer takes a list of stems and draws a strip per stem. Five or fifty, the
gesture and the export are identical.

---

## 2. What already exists — verified, do not rebuild

⚠ **Checked in the tree on 2026-09-01.** This project has shipped a finished
module with no caller more than once, so each row says what was actually looked
at.

| Piece | Where | State |
|---|---|---|
| Sidecar process, socket, Opus codec, echo canceller | `link/`, feature `sidecar` — `str0m`, `tungstenite`, `audiopus`, `aec3` | **Built.** The architecture this feature needs already exists. |
| Handshake secret and origin allowlist | `link/` — `control::presented_secret`, `local::ALLOWED_ORIGINS` | **Built.** § 5's token is this idea, pointed at a phone. |
| Pattern to stereo audio | `plugin/src/audio/render.rs::to_stereo` | **Built.** |
| WAV stem export, per part, with progress | `editor.rs` `"export_stems"` with `{song, audio: true}`; folder `"<artist>-<genre>-<n>-stems"`; polled by `"export_status"`; UI `components/Kit/StemsPanel.tsx` to `state/stems.ts`; strings under `stems.*` | **Built.** Reuse it; do not write a second renderer. |

⛔ **`plugin/` depends on `freally-link` with `default-features = false`, and that
must not change.** `link/Cargo.toml` says why in its own words: the sidecar owns
the socket, the codec and the canceller so that `str0m`, `tungstenite`, `aec3`
and **`audiopus`, which builds libopus from C**, never enter the CLAP binary that
loads inside somebody's DAW. Every new dependency this feature needs goes on the
sidecar's side of that seam.

---

## 3. What does not exist — the actual work

### 3.1 There is no MP3 encoder

⚠ **Every `mp3` in the tree today is a DECODE path.** `audio/import.rs:367` and
`audio/kit.rs:726` are both tests that a *WAV misnamed `.mp3`* still loads —
symphonia reading imports, not us writing files. Encoding is a new dependency.

- **Licensing is not the obstacle.** The MP3 patents expired in 2017.
- ⛔ **The encoder goes in the SIDECAR.** This is not a preference; it is the
  decision `link/Cargo.toml` already made for `audiopus`, and an MP3 encoder is
  the same kind of thing — a C library — arriving for the same reason.
- ⚠ **Read the candidate's `build.rs` before choosing it.** This repo has been
  bitten: `audiopus_sys` uses `cc` on Windows and autotools elsewhere, so *a C
  dependency that builds here may not build on Unix*, and a green local build
  proves nothing about the other two CI legs.

### 3.2 There is no full mixdown

`export_stems` writes **one file per part**. Nothing sums the parts into a single
file. The phone's primary object is *the mix*, so this is a real gap and not a
packaging detail. It belongs beside `export_stems` and shares its renderer.

### 3.3 There is no LAN server, no pairing, and no phone page

The three genuinely new pieces. See § 4 to § 6.

---

## 4. The shape

```text
  DAW / standalone                      the phone
  +-------------------+                +--------------+
  | plugin (no codec) |                |   browser    |
  |        |          |                |              |
  |        v          |   HTTP / LAN   |  scans QR -> |
  |   sidecar --------+--------------->|  plays, saves|
  |   socket + codec  |  URL + token   |              |
  +-------------------+                +--------------+
```

⚠ **The plugin never opens the socket.** It asks the sidecar to, and hands it
rendered audio. A plugin that binds a port is a plugin that trips a firewall
prompt inside someone's DAW on first load.

### 4.1 ⛔ The transport is ICE, not a LAN-only HTTP server

Owner, 2026-09-02: *"let's implement ICE into MixSir"*, and *"across town or
across the world if you really wanted to as long as your Desktop was running"*.

⚠ **ICE is not written here — it is USED here.** `str0m` already speaks it, and
`link/` already carries the three pieces around it:

| Piece | Where | What it gives MixSir |
|---|---|---|
| ICE / DTLS / SRTP | `str0m`, behind `link/`'s `sidecar` feature | Candidate gathering, connectivity checks, the media path |
| STUN binding | `link/src/stun.rs` — hand-written, and its header says why | The server-reflexive candidate: what the desk's address looks like from outside |
| The join code | `link/src/code.rs` (FMM-C02) | The whole signalling channel, with **no server** |

▶ **`code.rs` already IS the across-town mechanism**, in its own words: *"There
is no server, so the only thing that travels between two producers before a
connection exists is a string one of them pasted into whatever channel they
already use"*, and *"a join code embeds the owner's public IP via ICE"*. MixSir
pairs by QR on the same network and by that same code off it — one mechanism,
two ways of delivering the string.

⚠ **Gather on EVERY interface and address family, and let ICE choose.** Do not
hard-code IPv4. `stun.rs` already parses both families (`0x01` → `Ipv4Addr`,
`0x02` → `Ipv6Addr`), which is what keeps this correct as networks move to IPv6
— where there is no NAT to traverse and the problem largely stops existing.

⚠ **A LAN pairing should still take the direct path.** ICE will find the host
candidate first; nothing should force traffic through a reflexive one just
because it exists.

---

## 5. ⛔ The token is not optional

**The QR carries a URL *and* a one-session secret, and the server refuses
anything without it.**

Without that, every device on the same Wi-Fi can pull an unreleased track off the
laptop. That is not hypothetical: the places producers work — studios, shared
spaces, cafés, venues — are exactly the places with strangers on the network.

- One secret per pairing session; a new pairing invalidates the old one.
- The secret dies with the session. Nothing is persisted to disk.
- ⚠ Rate-limit, and reject on mismatch **without saying which part was wrong**.
- `control::presented_secret` already exists. Point it at the phone; do not
  invent a second scheme.

---

## 6. The phone page — "modern and sleek"

Owner: *"ensure that it will look good, modern and sleek"*.

⚠ **Sleek here means fast and thumb-sized, not decorated.** The page is opened
one-handed, often in a loud room, sometimes by someone who has never seen this
app. Judge every element against that.

- **One screen, no navigation.** Transport, the mix, the parts list, a save
  button. If it needs a menu, it is doing too much.
- **Touch targets at least 44px.** A producer taps this holding a phone, not a
  mouse.
- **The mix is the default object.** Individual generators are one tap below it,
  never a mode you have to enter first.
- ⛔ **Dark AND light, both first-class.** Owner: *"i also want a dark and light
  mode for that phone companion app as well"*. Not a dark app with a light
  afterthought: a studio is a dark room and a bus at midday is not, and this is
  the one Freally surface that gets used in both within the same hour. Follow the
  host's own token discipline (`src/styles/tokens.css`): define the palette once,
  redefine only the tokens per theme, and honour the phone's system setting as
  the default with an explicit override available.
- **It must survive a bad network** — a stall shows as a stall, never as silence
  that looks like a bug in the plugin.
- ⚠ **Say what each file is before it is saved.** "Drums — WAV — 4.2 MB" is the
  difference between a considered download and a phone full of `export-3.wav`.

---

## 7. ⛔ Mixing happens ON THE PHONE, and that is what makes § 0 work

Owner: *"the ability to mix it on your phone with realistic looking mixer knobs
before downloading so that way you can do the perfect mix on your phone before
exporting"*.

▶ **Send the phone the STEMS, not the mix.** Then the phone holds five files it
can balance locally, and three things fall out at once:

1. **The knobs are instant.** Gain and pan on five sources is ordinary Web Audio.
   Nothing round-trips to the desktop, so a fader move is not a network event and
   never feels like one.
2. **The export is local.** `OfflineAudioContext` renders the balanced mix on the
   phone in a second or two. The desktop is not asked to re-render.
3. ⛔ **It still works after you leave.** This is the decisive one. Once the stems
   are on the phone, the mixer and the export keep working **off the network, at
   your friend's house, on the bus** — which is § 0's rule reaching its
   conclusion. A design that mixed on the desktop would put the one feature that
   most needs to travel back on the Wi-Fi it was supposed to escape.

⚠ **Send stems even when the producer only wants the mix.** The mix is then just
the stems at unity, and the difference costs one download instead of two.

### The knobs

Owner asked for *"realistic looking mixer knobs"*, and this project already has
an opinion about drawn controls rather than styled form elements — the host's
`src/components/Knob/` (with its own `geometry.ts`) is the reference.

- **Draw them, do not style an `<input type=range>`.** The host draws its knobs;
  a companion that looks like a web form does not read as the same product.
- ⚠ **A knob is a poor touch target on its own.** Give each strip a large
  invisible drag area — vertical drag changes the value, and the knob is the
  *readout* of that gesture, not the hit box.
- **Per generator: gain, pan, mute, solo.** That is a mix. Anything more is a
  DAW, and the DAW is on the desktop.
- **Show the number.** On a phone, in a loud room, the pointer angle alone is not
  a value.

---

## 8. The arrangement travels with the song

Owner: *"i want to also be able to do the song arrangement in a download, so that
way you can download any full song with the arrangement intact ... full songs and
then get on the go ... in minutes instead of hours"*.

⚠ **A song is not a longer loop.** `engine::pattern::Song` carries
`sections: Vec<Section>` — that is the arrangement, and it is what makes the
download a *song* rather than eight bars a listener has to imagine the rest of.

**What exists:** `bridge.rs` `"export_song"` writes the arranged song as **MIDI**
(`song_to_smf`), with `check_song_for_export` refusing dangling references
because *"a dangling reference draws as an empty row and writes as silence"*.

⛔ **What does not exist: a song-level AUDIO render.** `export_stems` renders the
parts *on screen*, not the arrangement. So the work is to render a `Song` — its
sections in order — to audio, per part and summed. Reuse `export_song`'s refusal;
a silent section in a song a producer is about to play to a friend is the exact
failure that check already exists to prevent.

▶ **Then a stem is a whole arranged part**, and § 7's phone mixer balances the
song rather than a loop — which is what turns "an idea" into "something you can
play to somebody".

---

## 9. Formats

| Object | WAV | MP3 |
|---|---|---|
| Full mix (the arranged song) | required | required |
| Each generator — drums, melody, countermelody, bassline, chords | required | required |
| The arranged song as MIDI | already built (`export_song`) | — |

⚠ **WAV is the reference and MP3 is the one that gets sent.** Both matter, for
opposite reasons: a producer checking a mix wants the uncompressed file; a
producer posting to Discord wants the one that uploads in three seconds. Offering
only one of them fails half of the owner's sentence.

▶ **Name files so they are still identifiable a week later on a phone** — carry
the artist/genre and the part, the way `export_stems` already names its folder,
not `mix.mp3`.

---

## 9b. ⛔ MixSir GENERATES — the phone is a remote, not just a receiver

Owner, 2026-09-02: *"i want to be able to do generations within MixSir ... do a
full song arrangement generation, change arists/change genres ... all while doing
it from the comfort of my phone ... without having to be at my cpu/laptop"*, and
*"i want to ensure that my phone lines up with whatever my vst3/clap/standalone
settings are and vice-versa"*.

### 9b.1 This adds a SECOND MODE. It does not repeal § 0.

| | **Connected** — same Wi-Fi as the desk | **Detached** — the friend's house, the bus |
|---|---|---|
| Generate, reroll, change artist/genre/instrument | ✅ | ❌ — the engine is on the desk |
| Full song arrangement generation | ✅ | ❌ |
| Hear the new mix | ✅ streamed, then downloaded | ✅ **whatever was downloaded** |
| Mix it with the drawn knobs, and export | ✅ | ✅ — § 7's stems are local |
| Share it | ✅ | ✅ |

⚠ **So § 0 stands and gets sharper**: control needs the network, and what you
*took with you* does not. A producer who generates ten ideas at the desk and
walks out with the good ones has used both modes exactly as intended. The failure
to design against is a phone that becomes an inert remote the moment it leaves —
which is what shipping ONLY this section would produce.

▶ **Download after every generation the producer keeps.** That is the seam
between the two modes, and it should be automatic rather than a button they must
remember before leaving the house.

### 9b.2 ⛔⛔ ONE SOURCE OF TRUTH, AND IT IS THE PLUGIN INSTANCE

**The phone renders the desk's state and sends commands. It never holds a second
copy of the truth.**

`link/src/authority.rs` already states the reason, about a different fact:

> *"A second copy here would be a second answer to 'is Dee's microphone muted',
> and the two would disagree the first time one of them refused a frame the other
> applied — which is a microphone drawn as off while it is live."*

Point that at the owner's *"and vice-versa"* and it answers it: the phone and the
plugin do not synchronise two states, because there is only one. The plugin
instance owns it; the phone shows it and asks it to change.

- **Phone → desk is a COMMAND** (`generate`, `set genre`, `reroll bass`), never a
  state write. `link/src/command.rs`'s `Command` enum is where these belong.
- **Desk → phone is a SNAPSHOT.** `protocol.rs` already ships *"the whole roster,
  the agreement and a session snapshot — around 490 bytes"*. That is the payload;
  do not invent a second one.
- ⛔ **A knob moved at the desk wins over a stale phone view, always** — not by
  merge, but because the phone had no claim on it. The phone re-renders.
- ⚠ **`authority.rs`'s three rules apply unchanged.** The phone is a peer with a
  scope; it is not the Owner seat.

⚠ **Show the producer which mode they are in.** A phone that silently stops
being able to generate is worse than one that says "not connected — you have 6
mixes with you".

### 9b.3 What the phone can ask for

1. **Generate / reroll**, per part or all — the same four generators the desk has.
2. **Change artist, change genre.** The roster already travels in the snapshot.
3. **Full song arrangement**, per § 8 — the phone asks, the desk renders sections.
4. **Random genre-specific instruments.** ▶ **This one is already built**:
   `plugin/src/synth/presets/palette.rs` is *"which instruments belong in a genre,
   for the parts a model does not describe"* — seven shelves, genre-to-palette
   exhaustive, written precisely so a draw is genre-aware. It exists because a
   family-based draw shipped **a soft-keys trap style's counter-melody as a Recorder**. MixSir's
   "surprise me" button is that function over the wire; do not write a second
   draw.

⚠ **A generation is not instant, and the phone must say so.** Show progress,
keep the previous mix playable until the new one lands, and never leave the
producer holding a silent screen — § 6's stall rule, applied to the desk's work
instead of the network's.

---

## 10. Bounds — decided, not discovered

1. ⛔ **REACHABILITY IS A LADDER, AND ONLY THE DESK NEEDS TO BE REACHABLE.**
   Outbound connections always work, so the phone's own network matters far less
   than the desk's. In descending order of preference:
   1. **Same network** — ICE's host candidate. Direct, no STUN, no cost.
   2. **An inbound port on the desk** (UPnP / NAT-PMP / PCP, or a one-time manual
      forward). ▶ **This is the one that makes "across the world" ordinary**: the
      phone dials in from anywhere, including mobile data, and no hole punching
      is involved at all.
   3. **Hole punching** via the reflexive candidate. Works on most home Wi-Fi;
      fails on symmetric NAT.
   4. **A relay (TURN)** — the only case that needs a server and pays for
      bandwidth. ⚠ Owner, 2026-09-02, wants to avoid it by restricting the
      feature to Wi-Fi: that removes the biggest cause (carrier-grade NAT on
      mobile data) but not every one — hotel and corporate Wi-Fi are often
      symmetric too. Step 2 is the durable answer; TURN is a decision to defer,
      not a dependency to assume.

   ⛔ **When it cannot connect, SAY SO.** *"Can't reach your desktop from this
   network"* beats a spinner, every time — and it is the difference between a
   limit a producer can work around and a product that looks broken.
2. **macOS** needs no network entitlement to listen:
   `com.apple.security.network.server` applies only under the App Sandbox, which
   Wavelyne does not use (hardened runtime only; corrected in 488.2, C13), though
   macOS 15 may ask for Local Network access. **Windows Firewall** prompts on
   first bind. Plan both; neither is a surprise worth discovering from a user
   report.
3. **Nothing leaves the LAN.** No account, no cloud, no upload. The phone and the
   desktop talk to each other and to nothing else.

---

## 11. The prompts, in order

⚠ **The order is not arbitrary.** Each step is verifiable on its own, and the
network arrives late on purpose — everything before step 4 is testable without a
phone in the room.

1. **Render an arranged song to audio.** A `Song`'s sections in order, per part
   and summed, reusing `export_stems`' renderer and progress and
   `export_song`'s `check_song_for_export` refusal (§ 8). Verify: a two-section
   song is longer than one section, no section renders silent, and the sum is not
   any single part.
2. **Mix down.** The summed file from step 1 as a first-class object beside the
   stems. Verify: it is not silence and not one part.
3. **MP3 in the sidecar.** Add the encoder behind the `sidecar` feature. Verify:
   `plugin`'s dependency tree is **unchanged**, and the crate builds on all three
   CI legs — read the candidate's `build.rs` first (§ 3.1).
4. **Serve.** A minimal HTTP server in the sidecar, bound to the LAN, refusing
   every request without the token. Verify: a request without the token is
   refused; the plugin's dependency tree is still unchanged.
5. **Pair.** Generate a session secret, render the QR, show it in the app.
   Verify: a second pairing invalidates the first.
6. **The page, both themes.** § 6. Verify against § 6's list on a real phone in
   both light and dark, not a resized desktop window.
7. **Deliver the stems.** The phone receives the arranged parts (§ 7). Verify:
   all five arrive and play in sync.
8. **The mixer.** Drawn knobs, gain/pan/mute/solo per generator, Web Audio, no
   round trip (§ 7). Verify: a fader move is audible with no network traffic.
9. **Download.** The balanced mix rendered locally via `OfflineAudioContext`,
   plus each generator, WAV and MP3, named per § 9. ⛔ Verify **with the network
   off** — that is § 0's rule, and the step that proves it.
10. **Then, and only then, the stream.** Opus over the existing sidecar. Verify:
    everything in 1 to 9 still works when the stream is not running.
11. **The snapshot.** Desk → phone, using `protocol.rs`'s existing ~490-byte
    session snapshot (§ 9b.2). Verify: a knob moved at the desk redraws on the
    phone, and nothing on the phone writes state.
12. **The commands.** Phone → desk: generate, reroll, change artist, change
    genre, arrange, surprise-me instruments (§ 9b.3). Verify: each is a
    `Command`, `authority.rs`'s rules hold, and a generation shows progress with
    the previous mix still playable.
13. **The mode indicator, and the automatic take-home.** § 9b.1. ⛔ Verify by
    walking out of Wi-Fi range mid-session: the phone says it is detached, and
    every mix the producer kept is still there, still mixable, still exportable.
