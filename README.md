<div align="center">

# Freally Wavelyne

**A DAW where four producers work in the same session at once.**

Arrangement view, piano roll, mixer, VST3 and CLAP hosting, its own instruments —
and a room you open by pasting a code into Discord.
**Free forever, offline-first, no ads: nothing generative, and no model but its own.**

Windows · macOS · Linux

**Licence: [AGPL-3.0-only](LICENSE), dual-licensed.** Free for everyone, forever. A closed-source
commercial licence is available on request: freallyproducts@gmail.com ([Licence](#licence)).

**Every flagship feature, as built today: [Flagship-Features.md](Flagship-Features.md).**

</div>

---

> **Status: public, open source, and growing rung by rung toward `v1.0.0`.**
> Wavelyne's source went public on 2026-12-07 under the AGPL-3.0. **There are no
> installers and no downloads**: you build it on your own machine
> ([Building from source](#building-from-source)), and nothing built is posted
> anywhere until the owner has finished testing `v1.0.0`. The last tagged rung
> is `v0.17.0`. Everything since then is on the working line
> (`merge/m12-eq-dynamics`) and gets the `v0.20.0` tag at its closeout. GitHub's
> own runners test every push on Windows, macOS and Linux.
>
> **New since the last tag.** Everything in this list is built and in the source:
>
> - **The studio's own effects, rebuilt** to the best of their kind, each with a
>   face of its own and a factory library: Wavelyne EQ (twenty-four bands, any of
>   them dynamic or spectral), the compressors, the limiter, the multiband, the
>   de-esser and the gates, the console strip and the program EQ, the saturator,
>   drive, tube, tape and clipper, the echoes and reverbs, the chorus, phaser,
>   flanger, filter, pitch delay, lo-fi and stutter, and the amp line. Five are
>   new: **Wavelyne Resonance, Wavelyne Shaper, Wavelyne Voice Changer, Wavelyne
>   Echo Reverb and Wavelyne Wavetable**, a wavetable synth with a wavetable
>   editor of its own.
> - **Wavelyne Tune**: pitch correction for a voice, pulled to the nearest note
>   of the key you choose. Its face shows the note you sing, how many cents off
>   it is, and the note it is pulling you to. It is Freally Takelight's tuner,
>   remade inside Wavelyne.
> - **Freally MIDI Master is built inside Wavelyne.** Its eight Rust crates (the
>   generator engine, its instrument library and synth, the audio-to-MIDI
>   extractor and the rest) are part of this workspace and under this licence.
>   ⚠ Its panel comes next, so its generators can't be reached from Wavelyne's
>   window yet.
> - **Every instrument family on the stage**: keys and organ with a synth
>   keyboard, accordion and harmonica, folk strings, the harp, mallets and tuned
>   percussion, bowed strings, woodwinds, brass and hand percussion now play
>   beside the pianos, guitars, basses and drums, each with hands that follow
>   the notes. **Nine new courses** of 150 days teach them, which brings the
>   Lessons panel to twenty-four courses.
> - **Accessibility**: *Settings ▸ Accessibility* (colour vision, contrast, text
>   size from 100 to 200 %, reduce motion). A screen reader hears the transport,
>   a clip arriving and what is selected. The arrangement, the piano roll, the
>   automation lane and the audio editor all work from the keyboard, and a room
>   shows who is talking.
> - **Seventy-nine vocal chains** on the Chains shelf, each landing on an audio
>   track in one undo step, and **a performance meter** in the title bar.
> - **The intro plays once**: the very first time Wavelyne opens, before the
>   licence agreement, and never again. The title bar shows the name as plain
>   text.
> - **Report**, on any error, opens a GitHub issue or an email with the details
>   already filled in. You read it and send it yourself; Wavelyne sends nothing.
> - **What a legal check changed.** Every feature was checked for patents,
>   copyright and trademarks, and each decision is recorded in
>   [`docs/legal/`](docs/legal/). Because of it, Wavelyne never names chords or
>   keys from a recording (listening shows the notes it heard) and never makes a
>   drum part from one. Your masters are numbers you set, with the platforms'
>   figures shown beside them for reference. Other makers' instruments carry
>   plain names (*Tine Electric Piano*, *Clav*). The reverbs have no room-size
>   control. A sampler's round robins take one turn for the whole instrument,
>   and MIDI Master places its pitches by fixed rules.
> - **Planned, in public:** 514 feature ideas, and the owner's first 100 picks
>   from them as Phases M20 to M22
>   ([`docs/feature-candidates.md`](docs/feature-candidates.md)). These are
>   plans, not features.
>
> **Earlier rungs**, in brief: `v0.17.0`, the low-end pair (Wavelyne Sub and
> Wavelyne Width); `v0.16.0`, the mix on your phone (MixSir), a new look on every
> panel and ten new devices; `v0.12.0`, lessons and the final check; `v0.10.0`,
> sheet music; `v0.9.0`, the 3D stage, a drum machine and the Pattern Rack;
> `v0.7.0`, one engine built on Freally MIDI Master's shared crates. `v0.8.0`
> bundled MIDI Master, Flipcopy and Takelight as plugins. That bundle is now held
> out of the build: MIDI Master is being built in instead, and Takelight's tuner
> is now Wavelyne Tune. The `v1.0.0` that was in the owner's testing is shelved
> (its tag is kept and was never published). The road to the new one is
> [the ladder](CHANGELOG.md#the-ladder).
>
> **The feature freeze of 11 September 2026 is lifted** while the new rungs
> are built. It will be declared again at the `v1.0.0` beta.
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
> **Nothing generative, and no model but its own.** Today the build holds no
> model and no inference runtime at all, and a build gate
> (`scripts/check-denylist.mjs`) fails on any model or runtime it was not told
> to admit. The one model planned, a stem separator for `v1.0.0`, is to be
> made here from the owner's own material only.
>
> **It does not phone home.** No telemetry, no analytics, no crash reporting.
> There are exactly four occasions on which Wavelyne uses the network and you
> started every one of them: a collaboration session you opened, the STUN lookup
> that establishes it, an update check you pressed — or one at launch, if you
> switched that on, which is **off by default** — and MixSir, which serves your
> mix to a phone on your own network only while you are sending it. The update
> check asks for one static file and sends nothing about you or your machine,
> every update is signed, and none is installed without your choice (none is
> published yet, so today it finds nothing). MixSir contacts nothing beyond
> your network and takes nothing from the phone. *Report* only opens your
> browser or your mail app with a report filled in; you send it, not Wavelyne.
>
> **Documentation:** the site is in [`docs/`](docs/), built by the Freally site
> kit and published to [freallyproducts.com/freally-wavelyne](https://freallyproducts.com/freally-wavelyne/)
> — home, features, the full manual with annotated screenshots, and the
> changelog, in all 18 languages. ⛔ It links no download until the owner's
> testing is done (2026-10-09).

## Where it is today

This is what is built, part by part. *What's in it*, further down, lists the
whole product as it stands today, and marks anything still planned as planned.

**Done — the shell.** Wavelyne opens a borderless window it draws itself, in both
themes and all 18 languages, with its name in the title bar as plain text: the
panel system with its twelve in-house glyphs, the resizable layout frame, the
Settings modal, the keyboard shortcut table, the core controls, the intro (once,
the very first time, before the licence agreement), the first-run agreement, and
local crash reporting that never sends anything (*Report* fills in an issue or
an email for you to send).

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

**Done — the arrangement, with every tool.** Pick a pattern or a clip in the
picker beside the tracks and paint it along a lane, linked copies end to end; a
zoom bar above the timeline scrolls and zooms, with a picture of the whole song
under its thumb. Every tool has its letter — **P** draw, **B** paint, **D**
erase, **T** mute, **S** slip, **C** cut, **V** select, **Y** audition — and
the arrange menu chops at the grid, at transients or at a file's own regions,
merges and groups clips, clones tracks, and inserts or deletes time, each one
press of undo. A marker can start the song, loop, skip or stop it. ⛔ **Several
arrangements live in one project**, each with its own clips, markers and undo
steps over the tracks and mixer they share, and **a clip launcher** above the
timeline plays clips and scenes on the bar, follows one scene with another, and
records what you launched back into the arrangement. ⚠ In a room, a change of
arrangement that would send more than 1,024 changes at once (about 500 clips) is
refused and says why.

⚠ **And the mixer is part of the project now.** A fader move, a mute, a solo, an
arm and a rename all go into the operation log, into the file and into the crash
journal — because a track is a project entity and the mixer is a projection of
it, in one direction.

**Done — the editors.** The piano roll, the drum grid, the automation lane and
the waveform editor, all sharing one set of gestures. Clips play: the arrangement
you build is one you can hear. The piano roll erases with a right-drag and
boxes with `Ctrl` whatever the tool, shows the snap on its grid, and has paint,
mute and slice tools, chord stamps, sixteen note colours, release, pan, fine-pitch and per-note
mod lanes, slide and glide-in notes, a properties dialog for every number of a
note, and a ruler of its own for a time selection, scrubbing and the song's
markers. ⚠ Per-note Mod X and Mod Y reach Wavelyne Grain Layers and Wavelyne
Siren note by note; every other instrument hears them for the whole track.

**Done — plugin hosting.** Wavelyne loads the **VST 3 and CLAP** plugins you already
own, each in a **process of its own**, and it scans for them without ever making
you wait. A device rack shows what is on a track, what format each device is, how
much delay it costs you in samples *and* milliseconds, and lets you bypass,
reorder, remove and open it. Plugin-delay compensation is graph-wide and is
proved by a null test — the same signal through a latency-reporting device and
around it, cancelling to silence.

**Done — its own devices.** **Ninety-one of a roster of ninety-seven**, and all
thirty-two of the core effects: the equalisers, the compressors, the drives and
amplifiers (Freally Handscore's guitar amp among them), the delays, the reverbs, the modulation,
a doubler that prints the same every time and a ducker keyed by another track, **every one of the nineteen
note devices** (Wavelyne Groove with its forty feels, Wavelyne Chord Trigger and
Wavelyne Glide among them), three modelled drum voices, a four-operator FM synth, five
samplers and a section of up to twelve players from one part. Beside them: Wavelyne Kick
Carve, which turns the bass down only where and while the kick sounds; Wavelyne Bass
Unison, a reese whose sub stays mono; Wavelyne Dispersion Delay, up to 512 all-pass
stages and a tape echo; and four new instruments — Wavelyne Siren on a spinning rotor,
Wavelyne Grain Layers reading your samples as rock layers, Wavelyne Storm's rain,
thunder and wind made from their physics, and Wavelyne Groove Kit; and the low-end pair —
Wavelyne Sub, a sub-bass that follows what you play, and Wavelyne Width, which widens above it
and never moves the mono sum, the two sharing one crossover when linked. Every panel is drawn from the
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
finds `Wavelyne Compressor`. ⚠ *Plugins* means the plugins **you** installed — Wavelyne's own live
in their own places, as they do in Ableton.

**Done — find the sound you mean.** **Kick and Bass Match** takes a kick and ranks
every other WAV in the folder against it out of 100 — interval, roughness, low-end
overlap and decay fit — with the retune in cents and a bar of the pair to hear.
**Find Similar** takes a sound or a MIDI loop and ranks its look-alikes across every
folder the explorer knows, each with its reason in words: a re-save, a gain change, a
trim, a pitch shift, a stretch, a different tone, the same rhythm. Both are
measurement, not a model. ⚠ WAV and MIDI files only, and Find Similar promises
nothing past three semitones of pitch or 12 % of stretch.

⛔ **Six of them do something no plugin can**, because a plugin cannot see the
arrangement it is inside or the seed the project was rolled from. Three read the
structure, and three re-roll identically from the seed — so a stutter that
sounded right on the third pass is still there on the fortieth, and a re-roll is
one undoable step rather than a gamble. `Wavelyne Section Compressor` is already holding the chorus when it
arrives rather than reacting to it. `Wavelyne Smart Gate` opens for a hit two bars before it
happens. `Wavelyne Ducking Delay` empties a delay *into* the bar line so the tail runs out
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

**Done — lessons.** Twenty-four courses in a Lessons panel of their own
(`Ctrl+8`, *View ▸ Lessons*), a day at a time. Freally Handscore's fifteen:
Piano, Reading, Rhythm, Ear training, Theory for producers, Songwriting, Lyric
Writing, Rap & Flow, Song Arrangement, Mixing, Finger Drumming, Drum Kit,
Guitar, Classical Guitar and Bass. Then nine more of 150 days each, one for
every other family on the stage: Keys & Organ, Accordion & Harmonica, Folk
Strings, Harp, Mallets & Tuned Percussion, Bowed Strings, Woodwinds, Brass and
Hand Percussion. An exercise moves onto the instrument on the stage, each
phrase by whole octaves into that instrument's own range.
A step's music plays on real tracks through Wavelyne's own transport while
the stage lights the keys, the neck or the pads; *Show me* plays it first and
grades nothing; *Read Aloud* reads it in the computer's own voices, because no
voice model ships; and the grade names the bar, the beat and the fix. A course
that listens hears your instrument or your voice through the input Wavelyne
records from — the notes you play (a chord's notes from the bass up, shown as
notes and never named), how many hits a kit heard (never which drum), rap
syllables — and scores your first try at a note, with a tuner (A4 415–466 Hz),
a latency calibration, and a *Monitor* switch that is off by default. Making
steps open Wavelyne's own arrangement, Lyric Lane and mixer. The 62
public-domain classics open as a lesson or as a project, each still crediting
who wrote it and when, and only their chords may be dragged out. ⛔ **A lesson never touches your project**: it is set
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

**Done — the final check.** A *Final check* window (`Ctrl+9`): your masters
are numbers you set (loudness, ceiling, tolerance and file), with the
platforms' published figures beside them for reference, each with its source
and the day it was read. *Export the masters* makes one for each from the same
mix, measures it from its file against your numbers, and checks it as a phone
and a car would play it. Its
*Speakers* tab is *hear it as* — a phone, a car, a laptop, a small speaker,
earbuds — level-matched and **monitoring only**, never printed. The Loudness
Staircase measures each section of the song against its step; the Spec Gate
holds a file to thirteen rules, finds the one gain change that meets them all
if there is one, and writes an HTML, JSON or PDF report. **Suggest** on every
effect card measures what reaches it and proposes a setting with its reasons;
**Mix it for me** sets the cards from what each track sounds like (never its
name); and **Land the master** is its own press, on your first master. Each is
one undo step, by rule and measurement, never a model.

**Done — the mix on your phone (MixSir).** *Send to my phone*, in the Room
panel, renders the mix and each part and shows a QR code. A phone on the same
Wi-Fi opens it in its browser, with nothing to install, and loads every part as
the page opens, so it plays on with the network off while the page stays open:
a strip for each, with gain, pan, mute and solo, any part saved to the phone as
a WAV (with its strip's gain and pan) or an MP3, and the mix streamed at the
desk. ⚠ The phone hears the song as it was when you pressed, up to ten minutes
of it, and the connection is your own network's plain HTTP behind a one-pairing
key — see [`SECURITY.md`](SECURITY.md).

**Done — Wavelyne Retro Record.** The last minutes of your audio input and
your MIDI keyboard, held in memory, so the take you played before pressing
record can still be saved: as a clip on a track at the bar you played it, or as
a WAV with its date and time. One key (`Ctrl+Shift+R`), a MIDI foot-switch,
and — off until you turn them on — a global hotkey and a tray icon. It asks
before it keeps anything and shows a light that cannot be hidden while it does;
what it holds, and what it never does, is in [Privacy](#privacy-and-how-to-check-it-rather-than-trust-it).

**Done — a new look on every panel.** Every panel and window laid out again in
one style, each with one main key and small icons, dropdowns, checklists,
switches and toggles for the rest; the knobs, faders and automation lanes as
they were, every word in all eighteen languages. The stage plays several parts
at once, a piano's bass and chords in the left hand and the melody in the right,
and its hands cross only where nothing else can play the passage.

**Done — the studio's own effects, rebuilt.** Every equaliser, compressor,
limiter, gate, saturator, echo, reverb, modulation effect and amp, each to the
best of its kind, with a face of its own and a factory library in which every
preset is level-matched and heard through the job it was made for. **Wavelyne
EQ** has twenty-four bands of every shape, from 6 to 96 dB an octave and
brickwall, at zero latency, natural or linear phase, any band dynamic or
spectral, and it tunes every Wavelyne EQ in the project from one list.
**Wavelyne Compressor** has thirteen styles, each named and voiced here;
**Wavelyne Limiter** has eight algorithms, true peak and a multiband mode;
**Wavelyne Multiband** floats up to six bands. Most of the dynamics take a key
from another track, and an effect that answers MIDI hears its track's notes.
New beside them: **Wavelyne Resonance**, which cuts a resonance only while it
rings; **Wavelyne Shaper**, a stack of drawn curves; **Wavelyne Voice Changer**,
pitch and formant apart, and a robot voice that follows MIDI; and **Wavelyne
Echo Reverb**, with shimmer and freeze.

**Done — Wavelyne Wavetable.** Three oscillators, a sub and noise, unison to 16;
each oscillator plays a wavetable with its warps, a sample, a multisample,
grains or a spectrum. Its wavetable editor draws, takes a formula, or imports
audio and pictures. Two filters, envelopes, LFOs, macros and a modulation
matrix, an arpeggiator and a clip sequencer, Wavelyne's own effects inside,
microtuning and MPE, and a face with a 3D view of the table.

**Done — Wavelyne Tune.** Pitch correction for a voice: it starts chromatic and
pulls each note to the nearest note of the key you choose, with retune speed,
humanize and flex, in a Mix mode or a low-latency Tracking mode. Its face shows
the note you sing, how many cents sharp or flat (in words, with a mark on a
bar), and the note it is pulling you to. It is Freally Takelight's tuner,
remade inside Wavelyne; Takelight's own chains never came across.

**Done — every family on the stage.** Beside the pianos, guitars, basses and
drums, the stage now plays keys and organ, a synth keyboard, accordion and
harmonica, folk strings, the harp, mallets and tuned percussion, bowed strings,
woodwinds, brass and hand percussion, each with hands that play it. A
squeezebox's bellows turn only between phrases. The stage's music stand and the
Sheets reader underline the notes the engine is playing.

**Done — accessibility.** *Settings ▸ Accessibility* offers colour vision
(red-green, blue-yellow and monochrome, on a colour-blind-safe palette),
contrast (with Windows' own high-contrast mode respected), text size from 100 to
200 %, and reduce motion. A screen reader hears the transport (*Playing*,
*Recording*, *Stopped*), a clip arriving, and what is selected in the
arrangement and the piano roll. The automation lane and the audio editor work
from the keyboard and say what they are on, and in a room a *talking* word
shows who is speaking.

**Done — Freally MIDI Master's code, inside Wavelyne.** MIDI Master's eight
Rust crates (its generator engine, instrument library and synth, the
audio-to-MIDI extractor, the encoder, the matcher, drag and picture) are
members of this workspace, under this licence, built and tested with the rest.
⚠ **Its panel is not wired in yet**: that, and dragging between MIDI Master and
the arrangement both ways, are the next steps.

⛔ **What is not there yet, stated plainly.** **Six devices are named and greyed
with no controls at all**, and every one has a written reason in the changelog
rather than a shrug. Four of them need to see something a device cannot: what
another track *sounds like* rather than what it is playing (`Wavelyne Frequency Carve`), audio
that has not been rendered yet (`Wavelyne Reverse Reverb`), a chain of other devices with
somewhere to keep their controls (`Wavelyne Chain Morph`), or this track's own recorded output
(`Wavelyne Track Replay`). One needs the producer's sample library, which is the File
Explorer's job (`Wavelyne Folder Kit`). One plays external hardware over a MIDI port, and
Wavelyne has MIDI input but no MIDI output yet (`Wavelyne Hardware`).
Converting a pattern on a track whose sampler has no file in it is **refused by
name** rather than handed back as silence. A moved or stretched audio clip is
still drawn as its file, not as the sound that plays. A song sent to a phone
is the song as it was when it was sent, and an edit after that needs another
send. Freally MIDI Master's panel is not in Wavelyne's window yet (its code
is), and the plugins `v0.8.0` bundled are held out of the build. The ladder is
in the changelog.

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

Everything in this list is built and in the source. Anything still to come is
marked as planned.

**The DAW**
- Arrangement view with unlimited audio and MIDI tracks, clips drawn from their
  own content, automation lanes, comping, groups, markers, tempo and
  time-signature maps — patterns painted along a lane, a zoom bar above the
  timeline, a key for every tool, and **several arrangements in one project**
- **A clip launcher with scenes** above the timeline: clips launched on the bar
  or the beat, scenes that follow one another, and the performance recorded
  back into the arrangement in one undo step
- A piano roll measured against FL Studio's and Ableton's — ~90 scales with
  highlighting, snapping and folding, ghost notes from any other clip, a
  velocity lane with per-note handles, and a playable keyboard where one key
  plays a whole chord; paint, mute and slice tools, chord stamps, note colours,
  slide and glide-in notes, release and per-note mod lanes, and a time
  selection to insert, delete and trim
- Mixer rack with realistic faders, green→yellow→red metering, true-peak and
  LUFS on the master, and a masking view that is arithmetic rather than a model;
  every strip has Low, Mid, High, Room, Echo, Heat, Pitch Mod and Granular
  knobs and a compressor of its own
- **Pitch moves and stretch on audio** — a span of a recording moved up or down
  with its formants kept, and a clip fitted to the tempo with its pitch kept;
  the file is never touched
- **VST3 and CLAP hosting, out of process** — a plugin that crashes greys out a
  device instead of losing your session
- **Ninety-one of its own instruments and effects**, every instrument of
  Freally MIDI Master's synth among them, with panels that draw the curve the
  device is applying — measured against the audio to a tenth of a decibel, not
  sketched
- **The studio's effects, each the best of its kind**: Wavelyne EQ's
  twenty-four bands (any of them dynamic or spectral), thirteen compressor
  styles, a limiter with eight algorithms, a six-band multiband, the saturators,
  tape, echoes, reverbs, modulation and the amp line, each with a factory
  library, and **Wavelyne Resonance, Shaper, Voice Changer and Echo Reverb**
- **Wavelyne Wavetable** — three oscillators, a sub and noise, a wavetable
  editor that draws, takes a formula or imports audio and pictures, a
  modulation matrix, an arpeggiator, microtuning and MPE
- **Wavelyne Tune** — pitch correction for a voice, to the key you choose, its
  face showing the note you sing and how far off it is
- **Seventy-nine vocal chains** on the Chains shelf, and **a performance
  meter** in the title bar
- **Wavelyne Kick Carve and Wavelyne Bass Unison** for the low end, **Wavelyne
  Groove** with forty named feels, **Wavelyne Chord Trigger** (a whole chord from
  one key, playable by switch scanning) and **Wavelyne Glide** for sub slides
- **Wavelyne Siren, Wavelyne Dispersion Delay, Wavelyne Grain Layers and
  Wavelyne Storm** — a siren on a spinning rotor, a laser-zap delay, your samples
  read as rock layers, and rain, thunder and wind made from their physics
- **Wavelyne Sub and Wavelyne Width**, the low-end pair — a sub that tracks the
  bass and a widener that leaves the mono sum alone, linked across tracks on one
  crossover, with fifty factory presets each and twelve for the pair
- **Recipe strings**: a device's settings as one line you can paste into a chat,
  and a whole rack saved as a file that still loads on a machine missing one of
  its plugins
- Audio recording, and a hardware MIDI keyboard on Windows, macOS and Linux —
  notes, velocity, the sustain pedal, pitch bend, the mod wheel and pressure
- A File Explorer with a full-width waveform preview strip, and **drag a file
  straight out of Explorer or Finder onto the timeline** — MIDI onto MIDI
  tracks, audio onto audio tracks, the wrong kind refused rather than silently
  given a lane of its own
- **Find Similar and Kick and Bass Match** in the explorer — a sound's
  look-alikes across your folders, each with its reason, and every bass in a
  folder ranked against a kick
- **Wavelyne Retro Record** — the last minutes of your input and your MIDI
  keyboard, kept in memory, saved after the fact as a clip where you played it
- **MixSir** — the mix and every part on your phone from a QR code, mixed
  there, and any part saved to the phone as a file
- **A face per device, drawn live.** A compressor shows what it is taking off as
  it takes it; an equaliser draws its curve over the sound passing through — and
  devices you group together carry **one** switch for the whole group
- **A doubler that prints the same every time, and a ducker keyed by another
  track**, the bass making room for the kick in time
- **Suggest** on every effect card — it measures what reaches the card and
  proposes a setting with its reasons — **Mix it for me**, which sets the cards
  from the sound, and **Land the master**, each one undo step. Rules and
  measurement, not a model: the same mix gets the same answer
- **Accessibility** — colour vision, contrast and text size settings, reduce
  motion, a screen reader told what plays and what is selected, and the editors
  worked from the keyboard

**The final check**
- **A master for each of your targets** — the loudness, ceiling and file you
  set, with the platforms' published figures beside them for reference —
  exported together from one mix, each measured from its file
- **Hear it as** a phone, a car, a laptop, a small speaker or earbuds,
  level-matched and monitoring only, and every master checked as a phone and a
  car would play it
- **The Loudness Staircase** — each section of the song against its own
  loudness step, each chorus lifting over its verse
- **The Spec Gate** — a file held to a delivery spec's thirteen rules, the one
  gain change that meets them all, and a report as HTML, JSON or PDF

**Lessons**
- **Twenty-four courses**, a day at a time, from piano, guitar, bass and the
  drums to theory, songwriting, lyrics, rap, arrangement and mixing, and one of
  150 days for every other family on the stage
- **Show me** plays each step on the stage first; **Read Aloud** reads it in
  your computer's own voices
- **It listens to you** through your own audio input — the notes you play, a
  kit's hits, rap syllables — on this computer only, recording nothing, and
  names the bar, the beat and the fix
- **Your project is set aside, untouched,** while you learn, and comes back
  exactly as it was
- **62 public-domain classics** and the passages, as a lesson or as a project,
  each crediting who wrote it

**The stage and the page**
- **A 3D stage** under the arrangement where hands play any MIDI track,
  following the transport: pianos, keys and organ, a synth keyboard, guitars,
  basses, drums, accordion and harmonica, folk strings, the harp, mallets,
  bowed strings, woodwinds, brass and hand percussion
- **Sheet music** — engraved notation, guitar TAB, the words under the staff and
  the PDF; the reader underlines the notes the engine is playing

**Freally MIDI Master, inside**
- **Its code is part of Wavelyne**: the generator engine, its instrument library
  and synth, and the audio-to-MIDI extractor, built and tested in this
  workspace
- *Planned next:* its panel in Wavelyne's window, and dragging between it and
  the arrangement both ways

**The room**
- Up to four producers, peer to peer, no account and no server
- Live cursors, chat, voice, camera tiles and screen share, with a *talking*
  word beside whoever is speaking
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
- **Kata** — automation shapes you draw once and stamp everywhere
- **Shadow Takes** — the takes you didn't choose are never deleted
- **Session Timelapse** — the DAW exports a finished "how I made this" video
- **Devices that read the arrangement** — a compressor already holding the
  chorus when it arrives, a gate that opens for a hit two bars before it
  happens, a delay that empties *into* the bar line. Reading two bars of audio
  ahead is latency; reading the structure costs nothing, and no plugin format
  exposes it

Other companies' product names on this page are their owners' trademarks,
mentioned only as plain comparisons.

## Building from source

This is the way to run Wavelyne, on every system: there are no installers and
no downloads, so it is expected to work on a clean machine. GitHub's runners
build and test it on Windows, macOS and Linux at every push.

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
| Nothing generative, no model or inference runtime (today, none at all) | `scripts/check-denylist.mjs` fails the build on any ML runtime or model file it was not told to admit |
| Nothing phones home | The same script walks the dependency graph: **no HTTP client is reachable from any Wavelyne component** except `wavelyne-link`, the one network crate, which builds the collaboration sidecar and MixSir's phone sidecar |
| Every dependency free and permissively licensed | `deny.toml` and `scripts/check-licences.mjs`. GPL and LGPL are denied; an unreadable licence is a **failure**, not a warning |
| Both themes, 18 languages, WCAG 2.1 AA | A contrast test over every token pair in both themes, and an automated accessibility check (axe, the WCAG 2.1 AA rules) over the panels in the unit tests |
| A plugin cannot take the DAW down with it | Every hosted plugin runs in a `wavelyne-hostproc` process of its own. ⛔ The application binary does not even *link* a plugin loader — that lives behind a feature only the sandbox turns on, so the process you run cannot open somebody else's shared library at all |
| Live listening keeps no sound | The `listen-private` CI gate (`scripts/check-listen-private.mjs`) fails the build if listening's code — the detectors, the engine's tap or the bridge — reaches for the file system, a sound file, an encoder or a take, if the bridge names any file but `listen.json`, or if the lessons' page opens the browser's own microphone or records it. `crates/wavelyne-app/tests/listening_keeps_nothing.rs` runs a whole listening session — the tuner, a lesson hearing notes, a calibration kept — with the data and temporary folders pointed at empty ones, and finds the temporary folder still empty and one file in the data folder: `listen.json`, under 8 KB, with no list in it longer than 16 values |
| Retro Record never reaches an export, and keeps nothing before your yes | `crates/wavelyne-audio/tests/retro_record_is_never_printed.rs` holds its buffer to one feeder, the live audio callback, and finds no offline renderer that names it; `crates/wavelyne-app/tests/a_bounce_never_feeds_retro_record.rs` exports a song three times while it captures and finds each export bit-identical to one made without it, and the buffer holding exactly the input. `retro::tests::nothing_is_captured_before_the_producer_says_yes` and `the_wipe_gives_the_memory_back` hold the consent and the wipe; `a_wipe_leaves_nothing_in_the_hand_over_rings` (in `wavelyne-audio`) and `the_wipe_leaves_nothing_in_the_workers_scratch` find nothing of the input left between the audio thread and the buffer after a wipe; `a_link_planted_at_the_temporary_is_never_written_through` and `a_save_that_fails_half_way_leaves_no_file_of_itself` hold a save to new files of its own, all or none |
| Find Similar's index holds no sound | `crates/wavelyne-explorer/src/similar/store.rs` writes and reads the one index file (what it keeps of a sound is measurements and hashes, never samples), and its tests refuse a truncated, foreign or hostile index whole before anything is reserved; nothing in the explorer crate opens a socket |

**Live listening in lessons.** When a lesson listens to you, or you use the
tuner or calibrate your input, Wavelyne hears the input of the audio device
chosen in *Settings ▸ Audio*, and only while the listening light is on. What it
hears is analysed on your computer as it arrives — into notes, drum hits,
syllables and timing — and then let go. No recording is made, no audio
is written to disk, and nothing is sent anywhere. The only thing listening
keeps is a small settings file, `listen.json`, in Wavelyne's data folder on
this computer: the input you chose, your A4 tuning, which courses listen, each
course's Monitor switch, and each input's measured latency in milliseconds.
That is numbers and names, never sound. *Monitor*, off by default, plays your
input through the lesson's own track so you can hear yourself; it records
nothing either.

**Wavelyne Retro Record.** Retro Record keeps the last minutes of your input —
the audio device's input (one input or a stereo pair) and your MIDI keyboard —
so you can save something you played before you pressed record. It asks once
before it keeps anything, and it listens only after you press *Capture*, never
by itself and never at launch; a light that cannot be hidden stays on screen in
every Wavelyne window while it captures or holds anything, with the time held
and the memory it takes. **What it holds is in your computer's memory only,
until you save**: 30 seconds to an hour of it (five minutes unless you choose),
the newest replacing the oldest, and no sound is written to disk on its own or
ever sent anywhere — Retro Record has no network code at all. Turning *Capture*
off keeps what is held until you wipe it or quit. *Save* writes only the part
you chose: as a clip on a track, its audio written at once as a WAV into
Wavelyne's *Takes* folder like any recorded take, or as a WAV file (with a
MIDI file beside it when you played notes) into a *Retro Record* folder beside
it, stamped with the local date and time. Each file is made new under a name
nothing else holds, so a save never writes over a file of yours, and one that
fails half way leaves none of its files behind. *Wipe everything* zeroes the
minutes it holds, and the few seconds still on their way from the audio thread
with them, lets the MIDI go and gives the memory back at once; taking back your
yes, or changing the length, the format or the input, does the same. Nothing of
it outlives quitting Wavelyne: the memory goes back to the operating system.
Its settings file, `retro.json`, holds your choices — your yes, the length, the
format, the input, the foot-switch, the two switches — never sound. The global
hotkey and the tray icon are off until you turn them on in *Settings ▸
Recording*; the hotkey then registers one key combination with your operating
system and reads no other key. A bounce never reaches it:
`crates/wavelyne-audio/tests/retro_record_is_never_printed.rs` holds the code
to one feeder, the live callback, and
`crates/wavelyne-app/tests/a_bounce_never_feeds_retro_record.rs` exports a
song while capturing and finds the buffer holding exactly the input.

**MixSir, the mix on your phone.** Only while you are sending to your phone, a
process of its own, `wavelyne-mixsir`, serves your song on port 7434 to any
device that can reach this computer on that port. What it serves is the mix and
one part for each track that has clips on it, rendered when you pressed *Send
to my phone* (as 16-bit WAV, as 192 kbps MP3 and, for *Listen at the desk*, as
Opus), with the project's name on the mix and each track's name on its part —
and nothing else: no project file, no MIDI, no file path, no plugin's state.
Everything but the page and its pictures needs the key in the QR's address, 32
random bytes made for that pairing alone, never written to disk; five requests
with a wrong key or none end the pairing. The phone sends nothing back — the
server answers only requests to fetch — and the phone keeps a part only when you
save it there. ⚠ The connection is plain HTTP on your own network, not
encrypted, and the key is in the address: anyone who has the code, or can watch
your Wi-Fi's traffic, can hear the song until you press *Stop*, pair again or
quit. Treat the code like a room code.

**Find Similar and Kick and Bass Match.** Find Similar keeps one index file,
`find-similar.index`, in Wavelyne's data folder on this computer, built in the
background from the WAV and MIDI files under the folders you gave the explorer
and the bundled drum packs. For each file it holds the file's full path, size
and date, and hashes of its bytes and of its decoded audio (a loop's: of its
notes). For a sound it adds its length, channels, rate and depth and coarse
measurements of its loudness and spectrum, and **no audio**: nothing in it can
be played back. For a MIDI loop it adds the loop's rhythm, its tempo, and the
lowest note of each onset, in order. It is sent nowhere, and deleting it costs
one re-read of your folders. Kick and Bass Match keeps nothing at all: its
ranking lives only on screen.

The component list in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) is
generated from the actual dependency graph on every build, so it cannot drift
from what is linked.

## Licence

Copyright (C) 2026 Mike Weaver. Freally Wavelyne is free software: you can redistribute it
and/or modify it under the terms of the GNU Affero General Public License, version 3 only
([`LICENSE`](LICENSE)). It comes with no warranty. Whoever shares a changed version, or lets
people use one over a network, offers them its source under the same licence. Third-party parts
keep their own licences ([`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md)), and the Freally
name and icons are not covered by the licence ([`TRADEMARKS.md`](TRADEMARKS.md)). See also
[`EULA.md`](EULA.md) and the plain-language [disclaimer](docs/legal/disclaimer.md).

**Dual licensing.** For anyone who wants to build the code into a closed-source product without
the AGPL's obligations, a commercial licence is available on request from
freallyproducts@gmail.com. It covers the author's own code only (third-party parts keep their own
terms) and never the Freally name or icons. ASIO stays out of a closed edition unless its buyer
takes Steinberg's own licence and signs it themselves. Wavelyne itself stays free for everyone,
forever.

**Earlier versions.** Wavelyne was proprietary until 2026-12-04, and no version of it was ever
published for download. Versions from 2026-12-04 on are AGPL-3.0-only.

**Contributions.** Issues and ideas are welcome. Code from others can't be merged yet: the dual
licence needs the author to hold the copyright of all of it, so a contribution would first need a
contributor licence agreement ([`CONTRIBUTING.md`](CONTRIBUTING.md)).

**What you make with it is yours.** Wavelyne's author claims no ownership of, and
asserts no licence over, the projects, MIDI, audio or renders you create with it.
Use them for anything lawful, including commercial release, with no royalty and
no attribution requirement.

Third-party components are listed in
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md), generated from the build —
every one of them free of charge and permissively licensed. `cargo deny` allows only permissive
licences (so a closed edition carries no one else's copyleft), and the build fails if another
appears.
