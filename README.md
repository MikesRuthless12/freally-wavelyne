<div align="center">

# Freally Wavelyne

**A DAW where four producers work in the same session at once.**

Arrangement view, piano roll, mixer, VST3 and CLAP hosting, its own instruments —
and a room you open by pasting a code into Discord.
**Free, offline-first, and 100% AI-free.**

Windows · macOS · Linux

</div>

---

> **Status: Wavelyne is growing into a larger free DAW, rung by rung.**
> `v0.12.0` brings **lessons and the studio's own**: a Lessons panel with
> fifteen courses that show you how on the stage and then listen as you play,
> through your own audio input, recording nothing; and a Final check window
> that exports a master for each destination together, checks each as a phone
> and a car would play it, and holds a file to a delivery spec. Beside them
> come pitch moves and a pitch-keeping stretch on audio clips, every device
> face drawn live, a doubler and a ducker keyed by another track, Granular and
> a compressor on every mixer strip, *Suggest* on every effect card and *Mix it
> for me*.
> `v0.10.0` brought **sheet music**: engraved notation, guitar TAB, the words
> under the staff, and the PDF.
> `v0.9.0` brought **the stage**: a 3D stage under the arrangement where hands
> play any MIDI track on pianos, guitars, basses and drums, following the
> transport. Beside it come a drum machine with its own kits and a step
> sequencer, a guitar amp, an instrument browser with all 1,648 instruments,
> a Pattern Rack that works the way FL Studio's does (with a Pattern / Song
> switch), a MIDI keyboard's pitch bend, mod wheel and pressure on every
> instrument, and a new dark graphite knob.
> `v0.8.0` ships **Freally MIDI Master, Freally Flipcopy and Freally Takelight
> inside its installer**, as stock plugins in its browser: MIDI Master as its
> generators and song tool, Flipcopy as its audio↔MIDI copier, Takelight as
> its vocal chain, with an in-app tutorial for all three. The installer puts
> them in the system's VST3 and CLAP folders, so every DAW on the machine sees
> them, and uninstalling Wavelyne leaves them there. A song dragged from MIDI
> Master lands whole (a track per part, its tempo map and sections), an export
> carries every hosted plugin, a file comes in as parts, a track drags out as
> MIDI or audio, and the hit-readiness grade reads any arrangement.
> `v0.7.0` put the DAW on one engine: its instruments, their library and the
> audio-to-MIDI extractor are Freally MIDI Master's shared crates, pinned at
> one tag rather than copied.
> The `v1.0.0` that was in the owner's testing is shelved (its tag is kept and
> was never published); the road to the new `v1.0.0` is
> [the ladder](CHANGELOG.md#the-ladder). **There are no downloads**, and there
> won't be at `v1.0.0` until the owner decides.
>
> ⚠ **The Windows installers are not code-signed** (`packaging/SIGNING_UPGRADE.md`),
> so SmartScreen says *"Windows protected your PC"* the first time: **More
> info** → check the file name → **Run anyway**. Updates *are* signed.
>
> **macOS and Linux follow in a later release**, built from source meanwhile —
> see [Building from source](#building-from-source).
>
> **The feature freeze of 11 September 2026 is lifted** while the new rungs
> are built, and declared again at the `v1.0.0` beta.
>
> **What Wavelyne is:** a **standalone desktop application** for Windows, macOS and
> Linux. It installs, it runs offline, and it needs no browser and no account.
>
> ⚠ **A browser build is planned and is not built.** The question *"can this
> DSP run in a web page?"* has been answered yes and a WASM/native numeric parity
> gate is already in the build, but **there is no web app to use today** and
> nothing on any site links to one. When there is, it will be said here first.
>
> **It is free.** No tier, no account, no licence key, no in-app purchase, no
> advertising, and nothing in the build asks for payment. Every Freally product
> is free (the owner, 2026-10-27).
>
> **It contains no AI.** No model, no inference, no training, no "smart"
> anything — and that is enforced by a build gate
> (`scripts/check-denylist.mjs`), not left as a promise.
>
> **It does not phone home.** No telemetry, no analytics, no crash reporting.
> There are exactly three occasions on which Wavelyne uses the network and you
> started every one of them: a collaboration session you opened, the STUN lookup
> that establishes it, and an update check you pressed — or one at launch, if you
> switched that on, which is **off by default**. The update check asks for one
> static file and sends nothing about you or your machine, every update is
> signed, and none is installed without your choice.
>
> **Documentation:** the site is in [`docs/`](docs/), built by the Freally site
> kit and published to [freallyproducts.com/freally-wavelyne](https://freallyproducts.com/freally-wavelyne/)
> — home, features, the full manual with annotated screenshots, and the
> changelog, in all 18 languages. ⛔ It links no download until the owner's
> testing is done (2026-10-09).

## Where it is today

⚠ **"What's in it" below describes the finished product.** This is what is
actually built, so nobody has to guess which half they are reading.

**Done — the shell.** Wavelyne opens a borderless window it draws itself, in both
themes and all 18 languages: the panel system with its twelve in-house glyphs,
the resizable layout frame, the Settings modal, the keyboard shortcut table, the
core controls, the splash, the first-run agreement, and local crash reporting
that never sends anything.

**Done — it makes a sound.** Audio device I/O, the transport, the mixer with
real metering, recording to disk and MIDI input. The engine renders with no
allocation, lock or syscall in the callback — enforced by a counting allocator
armed around the callback rather than by inspection. The shell and the sound are
the two halves of the `v0.1.0` rung.

⚠ **MIDI input was a promise until 2026-09-25**: the driver was built and
nothing ever opened a port. It is real now. Pick a keyboard in *Settings ▸
MIDI* and it plays the armed track and records into takes, exactly as the
on-screen keyboard does — notes, velocity and the sustain pedal, with a note
released on the track it was played on, and every note stopped if the keyboard
is unplugged. Since `v0.9.0` pitch bend, the mod wheel and pressure play too:
the wheel bends held notes, and the mod wheel and pressure bring in vibrato, on
every instrument and in hosted VST3 and CLAP plugins.

**Done — it keeps your work.** The `.wavelyne` project file, the operation log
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

**Done — plugin hosting.** Wavelyne loads the **VST 3 and CLAP** plugins you already
own, each in a **process of its own**, and it scans for them without ever making
you wait. A device rack shows what is on a track, what format each device is, how
much delay it costs you in samples *and* milliseconds, and lets you bypass,
reorder, remove and open it. Plugin-delay compensation is graph-wide and is
proved by a null test — the same signal through a latency-reporting device and
around it, cancelling to silence.

**Done — its own devices.** **Seventy-three of a roster of seventy-nine**, and all
thirty-two of the core effects: the equalisers, the compressors, the drives and
amplifiers (Freally Handscore's guitar amp among them), the delays, the reverbs, the modulation,
a doubler that prints the same every time and a ducker keyed by another track, **every one of the sixteen
note devices**, three modelled drum voices, a four-operator FM synth, five
samplers and a section of up to twelve players from one part. Every panel is drawn from the
device's own description, so the readout on the knob is the number the DSP is
using rather than a second one that agrees most of the time. **A device's
settings copy as one line you can paste into a chat**, and a whole rack — stock
devices and hosted plugins together — saves as a file and recalls onto any track
in one undo step.

⚠ **You can hear one before you use it.** A preview player under the File
Explorer plays a device's own demonstration — a note chosen and a length
measured per instrument, so a wavetable patch gets the seconds it needs to open
and a kick gets the tail it actually has — with a waveform, a playhead, a loop,
and ← / → to run it backwards or forwards. Point it at a folder and it previews
your samples the same way. ⚠ Five of the instruments are samplers and say so
rather than playing silence; they cannot sound until you load a file.

⚠ **And the File Explorer is a browser, set up the way Ableton's is.** A home
screen of places — *Instruments*, *Audio Effects*, *MIDI Effects*, *Plugins* —
that you click into, a **Choose folder** button, and the folders you have added
listed by name; click one and you get its tree. The ← and → above the list
navigate: back to the categories, forward into the folder you were last in. The
filter searches what a device *is* as well as what it is called, so `compressor`
finds `Vise`. ⚠ *Plugins* means the plugins **you** installed — Wavelyne's own live
in their own places, as they do in Ableton.

⛔ **Six of them do something no plugin can**, because a plugin cannot see the
arrangement it is inside or the seed the project was rolled from. Three read the
structure, and three re-roll identically from the seed — so a stutter that
sounded right on the third pass is still there on the fortieth, and a re-roll is
one undoable step rather than a gamble. `Waypoint` is already holding the chorus when it
arrives rather than reacting to it. `Guard` opens for a hit two bars before it
happens. `Lantern` empties a delay *into* the bar line so the tail runs out
instead of being cut. ▶ Reading two bars of *audio* ahead is latency and every
producer pays for it; reading the arrangement's *structure* costs nothing, and
all three declare **zero**.

**Done — your plugins are actually in the signal path.** ⛔⛔ **And until Phase 8
they were not.** A VST 3 or a CLAP would scan, load, activate, report its latency
and open its own window, and the audio went straight past it — what you heard was
the track without your plugin on it, with the plugin's window open in front of
you. That is fixed: a hosted plugin sits anywhere in a strip's chain, in the
order you put it, with its delay compensated like everything else. ⚠ A plugin
this machine does not have is a **named placeholder that still costs its
samples**, so a project opened somewhere else stays in time.

**Done — a plugin's own window opens, and reopens.** Its real editor, not a
list of sliders: the sandbox that hosts your plugin owns a proper window, so the
interface you bought is the interface you get. ⚠ **Close it and open it again
and it comes back** — at the size it was, without deleting the device to reset
it. A plugin that has no window of its own says so, which is a different thing
from one that crashed.

**Done — tempo-synced plugins are told the truth.** A hosted plugin is handed
the transport every block: where the playhead is in beats *and in samples*, the
tempo, the meter, the loop, and whether you are recording. ⛔ The sample position
is **derived from the playhead** rather than counted alongside it — two clocks
drift apart the first time you jump the playhead, and one cannot. So a synced
delay lands on your grid in 7/8 as well as in four-four, and stays there after
you loop.

**Done — the browser follows the lane you have selected.** An audio lane does
not offer you instrument plugins, because it has no notes to give them; a
category that does not fit says so instead of going blank. ⚠ Wavelyne's own audio
effects are never hidden — they belong on both kinds of track. And a track header
now says **MIDI** or **Audio** in a word, so you know what you can put on it
before you go looking.

**Done — one track can play another track's plugin output.** What Ableton calls
*MIDI From*. Put an arpeggiator or a chord device on one track, point another
track at it, and you hear the second instrument playing the first plugin's notes
— **in the same block**, not one behind. Arm the second track and press record
and you **keep** them, as one undoable step: a pattern and the clip that places
it, in a single press of undo.

**Done — Settings ▸ Audio.** Choose your output, choose how much of the device to
take, and see **which mode you actually got and why** — because trading latency
against sharing the device with your browser is your decision, not ours. On
Windows the choice is made against the audio engine's real period, asked of
`IAudioClient3` directly.

**Done — it can update itself, and it asks first.** *Settings ▸ Updates* names
the exact address that would be contacted and the last time one actually was.
⛔ Checking at launch is a switch and it is off; with it off nothing is
contacted and the panel shows no result at all. It never draws *"you are up to
date"* over a check that did not happen, because those are different facts.
Every update is signed and one that does not verify is refused.

**Done — a documentation site, in eighteen languages.** Home, the full manual
with annotated screenshots of the real build, the changelog and the version
ladder — no CDN, no analytics, no tracker, no embedded font, no third-party
script, enforced by a build gate. ⛔ **No downloads on it**, and none before
`v1.0.0`.

**Done — a recording becomes notes, and a pattern becomes a recording.**
Right-click a clip in the arrangement and it converts to the other kind, **beside
itself** rather than over itself, in a single press of undo — including the track
it makes to put the result on. A recording is listened to for where each note
starts and what pitch it is; a pattern is played through **whatever is on that
track**: the instrument in its slot and then every audio effect after it, each one
named when it finishes. ⚠ A device you switched off, or a group you switched off,
is not in the render, and the track's fader and pan deliberately are not — the new
clip plays through them, so printing them would apply them twice.

⚠ **It will be imperfect and it says so.** A drum loop converts to **nothing at
all** and tells you how many hits it could not read a pitch from. A melody your
recording does not contain would be worse than an honest refusal.

**Done — the session leaves as ordinary files.** *File ▸ Export companion
folder…* writes a full-length stem per track, a MIDI file per part, the same
parts again in one type-1 `.mid`, a tempo map and a README, so a collaborator
without Wavelyne drops the stems at bar 1 and they line up. Everything is
rendered in the format, depth and **sample rate you chose** in *Settings ▸
Export*, with the song's tempo map and its volume automation in the audio.
⚠ **An export can be any length**: it is written to disk as it renders (until
`v0.12.0` it stopped at ten minutes). A WAV or AIFF past 4 GB is refused, and
a track dragged out as audio still stops at ten minutes. Your VST 3 and CLAP
plugins are in it since `v0.8.0`, each run offline in a process of its own.
⚠ Until 2026-09-25 an export played only the notes at the very start of the
song and always came out at 48 kHz; the changelog has the rest.

✅ **The room opens.** Press *Create a room code*, send the code to somebody,
paste the code they send back, and you are in the same session — with a roster,
their pointer moving on your arrangement, chat, and your edits landing on each
other's screens. ⛔ **There is no server anywhere in this design and there never
will be** — the code *is* the information, which is what makes collaboration
free permanently rather than free until somebody stops paying for a signalling
server.

⛔ **A third and fourth person cost one exchange each.** Once two people are
connected, that connection carries the introductions for everybody else, so a
four-person room is three exchanges rather than six.

⛔ **Your undo is yours.** `Ctrl+Z` takes back your last change and never
somebody else's, even while their edits are arriving.

✅ **A person joining receives your project** (TASK-106A), cleaned on the way
out and checked on the way in: a sample reaches them as a named reference they
can go and buy, never as the file. ⚠ Corrected on 2026-09-25 — this paragraph
went on saying the opposite long after it was built. So did the next one about
the split sheet and video, which Phase 9.5 built.

**Done — lessons.** Freally Handscore's fifteen courses, in a Lessons panel of
their own (`Ctrl+8`, *View ▸ Lessons*): Piano, Reading, Rhythm, Ear training,
Theory for producers, Songwriting, Lyric Writing, Rap & Flow, Song
Arrangement, Mixing, Finger Drumming, Drum Kit, Guitar, Classical Guitar and
Bass, a day at a time.
A step's music plays on real tracks through Wavelyne's own transport while
the stage lights the keys, the neck or the pads; *Show me* plays it first and
grades nothing; *Read Aloud* reads it in the computer's own voices, because no
voice model ships; and the grade names the bar, the beat and the fix. A course
that listens hears your instrument or your voice through the input Wavelyne
records from — notes, chords, a kit's strokes, rap syllables — with a tuner
(A4 415–466 Hz), a latency calibration, and a *Monitor* switch that is off by
default. Making steps open Wavelyne's own arrangement, Lyric Lane and mixer.
The 62 public-domain classics open as a lesson or as a project, and only their
chords may be dragged out. ⛔ **A lesson never touches your project**: it is set
aside in memory with its unsaved changes and its undo history, and put back
exactly. History and the portfolio are kept in Wavelyne's data folder, and
Handscore's are brought over once, its own files never changed. ⚠ The lessons'
own text is in English until the beta; every control around it is in all 18
languages.

**Done — the studio's own.** A span of an audio clip moved up to an octave
either way with its **formants kept**, and *Fit to tempo ▸ Stretch* that keeps
the pitch — both worked out away from the audio thread, one undo step each, and
your file never touched. **Every device face drawn live**, from the device's
own sound while its card shows, with nothing allocated on the audio thread. Two
new core effects: **Wavelyne Doubler**, seeded so a print is the same every
time, and **Wavelyne Ducker**, the first stock device keyed by another track,
kept in time across the key. Every mixer strip gains **Granular and a
compressor of its own** beside its seven knobs. ⛔ **Never two of the same:**
where Freally Handscore's studio brought an effect Wavelyne already had, the
two were measured and the better DSP went inside the device that keeps its
name — the LUFS meter is now the studio's — and the other copy is gone. Panel
windows that were open when Wavelyne closed open again at launch, where they
were.

**Done — the final check.** A *Final check* window (`Ctrl+9`): tick the
destinations from the platform table (streaming services, a CD, a club,
broadcast, each row with its source and the day it was read), and *Export the
masters* makes one for each from the same mix, measures it from its file
against its row, and checks it as a phone and a car would play it. Its
*Speakers* tab is *hear it as* — a phone, a car, a laptop, a small speaker,
earbuds — level-matched and **monitoring only**, never printed. The Loudness
Staircase measures each section of the song against its step; the Spec Gate
holds a file to thirteen rules, finds the one gain change that meets them all
if there is one, and writes an HTML, JSON or PDF report. **Suggest** on every
effect card measures what reaches it and proposes a setting with its reasons,
and **Mix it for me** sets the whole mix and lands the master on the first
destination ticked — each one undo step, by rule and measurement, never a
model.

⛔ **What is not there yet, stated plainly.** **Six devices are named and greyed
with no controls at all**, and every one has a written reason in the changelog
rather than a shrug. Four of them need to see something a device cannot: what
another track *sounds like* rather than what it is playing (`Quarry`), audio
that has not been rendered yet (`Herald`), a chain of other devices with
somewhere to keep their controls (`Bevel`), or this track's own recorded output
(`Track Replay`). One needs the producer's sample library, which is the File
Explorer's job (`Folder Kit`). One plays external hardware over a MIDI port, and
Wavelyne has MIDI input but no MIDI output yet (`Hardware Instrument`).
Converting a pattern on a track whose sampler has no file in it is **refused by
name** rather than handed back as silence. A moved or stretched audio clip is
still drawn as its file, not as the sound that plays. The ladder is in the
changelog.

## What it is

Every DAW is single-player software. Making a record with someone in another
country still means exporting stems, uploading them, waiting, re-importing, and
losing the thread — and six months later nobody remembers who wrote the bassline.

Freally Wavelyne is a full DAW built around the opposite assumption. You paste a
room code into Discord and up to three other producers drop into your session:
you see their cameras, you hear them, their cursors move on your timeline, and
when you are finished it prints a **split sheet** saying who wrote what.

It costs nothing to run because **there is no server behind it.** The room code *is*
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
  LUFS on the master, and a masking view that is arithmetic rather than a model;
  every strip has Low, Mid, High, Room, Echo, Heat, Pitch Mod and Granular
  knobs and a compressor of its own
- **Pitch moves and stretch on audio** — a span of a recording moved up or down
  with its formants kept, and a clip fitted to the tempo with its pitch kept;
  the file is never touched
- **VST3 and CLAP hosting, out of process** — a plugin that crashes greys out a
  device instead of losing your session
- **Seventy-three of its own instruments and effects**, including **Freally
  Secretarium**, with panels that draw the curve the device is applying —
  measured against the audio to a tenth of a decibel, not sketched
- **Recipe strings**: a device's settings as one line you can paste into a chat,
  and a whole rack saved as a file that still loads on a machine missing one of
  its plugins
- Audio recording, and a hardware MIDI keyboard on Windows, macOS and Linux —
  notes, velocity, the sustain pedal, pitch bend, the mod wheel and pressure
- A File Explorer with a full-width waveform preview strip, and **drag a file
  straight out of Explorer or Finder onto the timeline** — MIDI onto MIDI
  tracks, audio onto audio tracks, the wrong kind refused rather than silently
  given a lane of its own
- **A face per device, drawn live.** A compressor shows what it is taking off as
  it takes it; an equaliser draws its curve over the sound passing through — and
  devices you group together carry **one** switch for the whole group
- **A doubler that prints the same every time, and a ducker keyed by another
  track**, the bass making room for the kick in time
- **Suggest** on every effect card — it measures what reaches the card and
  proposes a setting with its reasons — and **Mix it for me**, which sets the
  whole mix and lands the master in one undo step. Rules and measurement, not a
  model: the same mix gets the same answer

**The final check**
- **A master for each destination** — streaming services, a CD, a club,
  broadcast — exported together from one mix, each measured from its file
  against its row
- **Hear it as** a phone, a car, a laptop, a small speaker or earbuds,
  level-matched and monitoring only, and every master checked as a phone and a
  car would play it
- **The Loudness Staircase** — each section of the song against its own
  loudness step, each chorus lifting over its verse
- **The Spec Gate** — a file held to a delivery spec's thirteen rules, the one
  gain change that meets them all, and a report as HTML, JSON or PDF

**Lessons**
- **Fifteen courses**, a day at a time, from piano, guitar, bass and the drums to
  theory, songwriting, lyrics, rap, arrangement and mixing
- **Show me** plays each step on the stage first; **Read Aloud** reads it in
  your computer's own voices
- **It listens to you** through your own audio input — notes, chords, a kit's
  strokes, rap syllables — on this computer only, recording nothing, and names
  the bar, the beat and the fix
- **Your project is set aside, untouched,** while you learn, and comes back
  exactly as it was
- **62 public-domain classics** and the passages, as a lesson or as a project

**The room**
- Up to four producers, peer to peer, no account and no server
- Live cursors, chat, voice, camera tiles and screen share
- **Takeover** — hand one track to someone else and take it back with one key.
  While they hold it they are the only writer for it, **including you** — and it
  is enforced where edits are checked, not in the interface
- **Kumite** — a beat battle mode where each turn owns its own bars. The
  countdown is a countdown; **the bars are the rule**, so two computers can never
  disagree about whose edit was legal
- **The Split Sheet** — who wrote what, derived from the edit log, with work
  anybody undid netted out. *Export to Markdown, CSV and PDF is still to come*
- **Takes travel automatically** — a recording made in the room lands on
  everybody's timeline. ⚠ **Samples never do**: a room sends the reference to a
  sample, never the file, because byte-identical is what piracy produces.
  Browsing somebody else's library is *not built* and may not be

**Things no other DAW has**
- **The Cut** — draw a blade stroke across the arrangement and it splits every
  clip it crosses; the angle sets the crossfade slope
- **Session Rewind** — scrub your session's history like a video, and branch from
  any point
- **Stem-to-Generators** — drop audio in and get five role-split generator tracks
- **Kata** — automation shapes you draw once and stamp everywhere
- **Shadow Takes** — the takes you didn't choose are never deleted
- **Session Timelapse** — the DAW exports a finished "how I made this" video
- **Devices that read the arrangement** — a compressor already holding the
  chorus when it arrives, a gate that opens for a hit two bars before it
  happens, a delay that empties *into* the bar line. Reading two bars of audio
  ahead is latency; reading the structure costs nothing, and no plugin format
  exposes it

## Building from source

This is a supported path, not a workaround — on macOS and Linux it is the way
to run Wavelyne `v1.0.0` until their installers follow, so it is expected to
work on a clean machine.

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
Steinberg relicensed the VST 3 SDK to MIT with 3.8, and the Rust bindings Wavelyne
uses ship pre-generated — so there is no SDK to vendor, no bridge to build and
no extra toolchain on any of the three runners. What the licence says, read from
the file inside the pinned revision rather than from a news article, is recorded
in [`docs/legal/vst3-sdk.md`](docs/legal/vst3-sdk.md).

```bash
npm ci                   # `ci`, not `install` — build from the lockfile
npm run tauri dev        # run it
npm run ci:local         # every gate, with CI's own environment
npm run ci:local -- --slow   # …and the supply-chain checks and the benchmarks, before a release
```

`npm run ci:local --list` prints the gates. Each one exits non-zero on failure,
and so does the runner.

## Privacy, and how to check it rather than trust it

Every claim on this page is a property of the build, not a setting:

| Claim | What enforces it |
|---|---|
| No AI, no model, no inference | `scripts/check-denylist.mjs` fails the build on any ML runtime or model file |
| Nothing phones home | The same script walks the dependency graph: **no HTTP client is reachable from any Wavelyne component** except the collaboration sidecar |
| Every dependency free and permissively licensed | `deny.toml` and `scripts/check-licences.mjs`. GPL and LGPL are denied; an unreadable licence is a **failure**, not a warning |
| Both themes, 18 languages, WCAG 2.1 AA | A contrast test over every token pair in both themes, and an 18 × 2 screenshot sweep in CI |
| A plugin cannot take the DAW down with it | Every hosted plugin runs in a `wavelyne-hostproc` process of its own. ⛔ The application binary does not even *link* a plugin loader — that lives behind a feature only the sandbox turns on, so the process you run cannot open somebody else's shared library at all |
| Live listening keeps no sound | The `listen-private` CI gate (`scripts/check-listen-private.mjs`) fails the build if listening's code — the detectors, the engine's tap or the bridge — reaches for the file system, a sound file, an encoder or a take, if the bridge names any file but `listen.json`, or if the lessons' page opens the browser's own microphone or records it. `crates/wavelyne-app/tests/listening_keeps_nothing.rs` runs a whole listening session — the tuner, a lesson hearing notes, a calibration kept — with the data and temporary folders pointed at empty ones, and finds the temporary folder still empty and one file in the data folder: `listen.json`, under 8 KB, with no list in it longer than 16 values |

**Live listening in lessons.** When a lesson listens to you, or you use the
tuner or calibrate your input, Wavelyne hears the input of the audio device
chosen in *Settings ▸ Audio*, and only while the listening light is on. What it
hears is analysed on your computer as it arrives — into notes, chords, drum
strokes, syllables and timing — and then let go. No recording is made, no audio
is written to disk, and nothing is sent anywhere. The only thing listening
keeps is a small settings file, `listen.json`, in Wavelyne's data folder on
this computer: the input you chose, your A4 tuning, which courses listen, each
course's Monitor switch, and each input's measured latency in milliseconds.
That is numbers and names, never sound. *Monitor*, off by default, plays your
input through the lesson's own track so you can hear yourself; it records
nothing either.

The component list in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) is
generated from the actual dependency graph on every build, so it cannot drift
from what is linked.

## Licence

**Proprietary — All Rights Reserved.** © Mike Weaver.
The source is published for transparency, evaluation and contribution; it is not
open source. See [`LICENSE`](LICENSE), [`EULA.md`](EULA.md),
[`CONTRIBUTING.md`](CONTRIBUTING.md) and the plain-language
[disclaimer](docs/legal/disclaimer.md).

**What you make with it is yours.** Wavelyne's author claims no ownership of, and
asserts no licence over, the projects, MIDI, audio or renders you create with it.
Use them for anything lawful, including commercial release, with no royalty and
no attribution requirement.

Third-party components are listed in
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md), generated from the build —
every one of them free of charge and permissively licensed. GPL and LGPL
dependencies are denied by `cargo deny` and the build fails if one appears.
