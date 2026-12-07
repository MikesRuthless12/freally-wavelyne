# Freally Wavelyne — Flagship Features

**What Wavelyne does today, as built.** Every line here is in the source on
the working line. Anything still to come is marked *planned*, and the
[README](README.md#where-it-is-today) says how far along each part is.

> **It is free. All of it. Forever.** No paid tier, no licence key, no in-app
> purchase, no subscription, no ads. The source is public under the
> [AGPL-3.0](LICENSE). **What you make with it is yours**, with no royalty and
> no attribution requirement.
>
> ⚠ **There are no installers and no downloads.** You build Wavelyne from the
> source on your own machine ([Building from source](README.md#building-from-source)).

---

## The numbers

Each figure is counted from the source today.

| | |
| --- | --- |
| **Its own devices** | **91** built of a roster of 97; the other 6 are named, greyed, and each has a written reason |
| **Courses** | **24**, a day at a time, one for every instrument family on the stage |
| **Public-domain classics** | **62**, each crediting who wrote it and when |
| **Vocal chains** | **79** on the Chains shelf |
| **People in one room** | up to **4**, peer to peer, with no server |
| **Languages** | **18**, every control and every device choice |
| **Servers you depend on** | **0** |

---

## Make music with other people

### The room: paste a code, and you're in the same session
Press *Create a room code*, send it to somebody, paste the code they send back.
You share one session: their pointer moves on your arrangement, their edits
land on your screen, and you have chat, voice, camera tiles and screen share,
with a *talking* word beside whoever is speaking. A third and fourth person
cost one exchange each. **There is no server anywhere**: the code *is* the
connection, so it stays free, and nobody can switch it off.

### Your undo is yours
`Ctrl+Z` takes back your last change and never somebody else's, even while
their edits are arriving.

### Takeover
Hand one track to someone and take it back with one key. While they hold it,
they are the only one who can write to it, you included, and that is enforced
where edits are checked, not just in the interface.

### Kumite, a beat battle
Each turn owns its own bars. The countdown is only a countdown: **the bars are
the rule**, so two computers can never disagree about whose edit was legal.

### The Split Sheet
Who wrote what, worked out from the edit log, with work anybody undid netted
out.

### Takes travel, samples never do
A recording made in the room lands on everybody's timeline. A sample is sent
as a named reference, never as the file.

### Your mix on your phone (MixSir)
*Send to my phone* shows a QR code. A phone on your Wi-Fi opens the mix and
every part in its browser, with nothing to install: a strip for each part, with
gain, pan, mute and solo, and any part saved to the phone as a WAV or an MP3.

---

## Write and arrange

### The arrangement, with every tool
Paint a pattern along a lane, zoom from the bar above the timeline, and give
every tool its own key. Chop at the grid, at transients or at a file's own
regions; merge, group, clone and insert or delete time, each one press of undo.
**Several arrangements live in one project**, sharing its tracks and mixer.

### A clip launcher with scenes
Launch clips and scenes on the bar, let one scene follow another, and record
the performance back into the arrangement in one undo step.

### The Cut
Draw a blade stroke across the arrangement and it splits every clip it
crosses. The angle sets the crossfade slope.

### Session Rewind
Scrub your session's history like a video, and branch from any point.

### Kata
Draw an automation shape once and stamp it everywhere.

### Shadow Takes
The takes you didn't choose are never deleted.

### Session Timelapse
Wavelyne exports a finished "how I made this" video of your session.

### The piano roll
About 90 scales with highlighting, snapping and folding; ghost notes from any
other clip; paint, mute and slice tools; chord stamps and note colours; slide
and glide-in notes; release, pan, fine-pitch and per-note mod lanes; and a ruler
of its own for a time selection.

### A recording becomes notes, and a pattern becomes a recording
Right-click a clip and it converts to the other kind, beside itself, in one
undo step. A pattern is printed through whatever is on its track.

### Pitch moves and stretch on audio
Move a span of a recording up or down with its formants kept, or fit a clip to
the tempo with its pitch kept. Your file is never touched.

### One track plays another track's plugin
Point a track at another track's arpeggiator or chord device and it plays
those notes in the same block, not one behind. Arm it and record to keep them.

### Wavelyne Retro Record
The last minutes of your audio input and your MIDI keyboard, held in memory
only, so the take you played before pressing record can still be saved. It asks
first, and a light that can't be hidden shows while it holds anything.

---

## Its own devices

### Devices that read the arrangement
A plugin can't see the song it is inside. These can. **Wavelyne Section
Compressor** is already holding the chorus when it arrives. **Wavelyne Smart
Gate** opens for a hit two bars before it happens. **Wavelyne Ducking Delay**
empties *into* the bar line, so the tail runs out instead of being cut.
Reading the structure costs nothing, so all three report **zero** latency.
Three more re-roll exactly from the project's seed, so a stutter that sounded
right on the third pass is still there on the fortieth.

### The studio's effects, rebuilt to the best of their kind
Every equaliser, compressor, limiter, gate, saturator, echo, reverb, modulation
effect and amp, each with a face drawn live from its own sound and a factory
library of level-matched presets.
- **Wavelyne EQ**: twenty-four bands of every shape, from 6 to 96 dB an octave
  and brickwall, zero latency, natural or linear phase, any band dynamic or
  spectral. Sketch a curve and the bands fit it, and tune every Wavelyne EQ in
  the project from one list.
- **Wavelyne Compressor**, thirteen styles; **Wavelyne Bus Compressor**;
  **Wavelyne Limiter**, eight algorithms, true peak and a multiband mode;
  **Wavelyne Multiband**, up to six floating bands; the de-esser, the gates and
  the transient shaper. Most take a key from another track.
- **Wavelyne Resonance** cuts a resonance only while it rings. **Wavelyne
  Shaper** is a stack of drawn curves. **Wavelyne Voice Changer** moves pitch
  and formant apart, with a robot voice that follows MIDI. **Wavelyne Echo
  Reverb** has shimmer and freeze.
- The console strip and the program EQ, the saturator, drive, tube, tape and
  clipper, the tape echo and delay, the reverb, plate and room, the chorus,
  phaser, flanger, filter, pitch delay, lo-fi and stutter, and the amp line:
  amp, head, cabinet and pedals.

### Wavelyne Wavetable
Three oscillators, a sub and noise, unison to 16. Each oscillator plays a
wavetable with its warps, a sample, a multisample, grains or a spectrum. Its
wavetable editor draws, takes a formula, or imports audio and pictures. Two
filters, envelopes, LFOs, macros, a modulation matrix, an arpeggiator and a clip
sequencer, microtuning and MPE.

### Wavelyne Tune
Pitch correction for a voice. It starts chromatic and pulls each note to the
key you choose, with retune speed, humanize and flex, in a Mix mode or a
low-latency Tracking mode. Its face shows the note you sing, how many cents off
it is, and the note it is pulling you to.

### The low end
**Wavelyne Sub** puts a sub under what you play and keeps it in phase.
**Wavelyne Width** widens above it without ever moving the mono sum. Linked, on
one track or across two, they share one crossover. **Wavelyne Kick Carve**
turns the bass down only where and while the kick sounds, and **Wavelyne Bass
Unison** is a wide bass whose sub stays mono.

### Instruments and note devices
**Wavelyne Siren** on a spinning rotor, **Wavelyne Grain Layers** reading your
samples as layers of rock, **Wavelyne Storm**'s rain, thunder and wind made
from their physics, **Wavelyne Dispersion Delay** with up to 512 all-pass
stages, a four-operator FM synth, modelled drum voices, samplers, and every
instrument of Freally MIDI Master's synth. **Wavelyne Groove** has forty named
feels, **Wavelyne Chord Trigger** plays a whole chord from one key (and works
by switch scanning), and **Wavelyne Glide** slides a sub from note to note.

### Seventy-nine vocal chains
Pick one on the Chains shelf and it lands on the selected audio track as one
undo step: equaliser, de-esser, compression, warmth, doubling, echo and space.

### Recipe strings
A device's settings copy as one line you can paste into a chat, and a whole
rack, stock devices and hosted plugins together, saves as a file that still
loads on a machine missing one of its plugins.

### Your plugins, safely
VST 3 and CLAP plugins each run in a process of their own, so a plugin that
crashes greys out one device instead of taking your session with it. Delay
compensation covers the whole graph and is proved by a null test, and a plugin
this machine doesn't have stays a named placeholder that still keeps time.

---

## Find the sound you mean

### Find Similar
Pick a sound or a MIDI loop and it ranks the look-alikes across every folder
you gave it, each with its reason in words: a re-save, a gain change, a trim, a
pitch shift, a stretch, the same rhythm. It is measurement, not a model.

### Kick and Bass Match
Pick a kick and every other WAV in the folder is ranked against it out of 100,
with the retune in cents and a bar of the pair to hear.

---

## Finish the record

### The final check
Your masters are numbers you set (loudness, ceiling, tolerance and file), with
the platforms' published figures beside them for reference. *Export the
masters* makes one for each from the same mix, measures each from its file, and
checks it as a phone and a car would play it.
- **Hear it as** a phone, a car, a laptop, a small speaker or earbuds,
  level-matched and for monitoring only.
- **The Loudness Staircase** measures each section against its own step, so a
  chorus lifts over its verse.
- **The Spec Gate** holds a file to a delivery spec's thirteen rules, finds the
  one gain change that meets them all, and writes the report as HTML, JSON or
  PDF.

### Suggest, Mix it for me, Land the master
**Suggest** on every effect card measures what reaches it and proposes a
setting with its reasons. **Mix it for me** sets the cards from what each track
sounds like, and **Land the master** brings your first master to its numbers.
Each is one undo step, by rule and measurement: the same mix gets the same
answer.

### The session leaves as ordinary files
*Export companion folder* writes a full-length stem per track, a MIDI file per
part, the parts again as one `.mid`, a tempo map and a README, so a
collaborator without Wavelyne can line it all up at bar 1. Any length, at the
format, depth and sample rate you chose.

---

## Learn

### Twenty-four courses, and the stage shows you how
Piano, reading, rhythm, ear training, theory for producers, songwriting, lyric
writing, rap and flow, song arrangement, mixing, finger drumming, drum kit,
guitar, classical guitar and bass, then nine more of 150 days each: keys and
organ, accordion and harmonica, folk strings, harp, mallets and tuned
percussion, bowed strings, woodwinds, brass and hand percussion. *Show me*
plays each step on the stage first, and *Read Aloud* reads it in your
computer's own voices.

### It listens, and keeps nothing
A course that listens hears your instrument or your voice through your own
audio input: the notes you play, a kit's hits, rap syllables. It names the bar,
the beat and the fix. **No recording is made and nothing is sent**: the only
thing it keeps is a small settings file of numbers and names, and a build gate
and a test hold it to that.

### Your project is set aside, untouched
A lesson puts your project aside in memory, with its unsaved changes and its
undo history, and puts it back exactly as it was.

### 62 public-domain classics
Each opens as a lesson or as a project, and each credits who wrote it and when.

---

## See the music

### Every instrument family on the stage
A 3D stage under the arrangement, where hands play any MIDI track along with
the transport: pianos, keys and organ, a synth keyboard, guitars, basses,
drums, accordion and harmonica, folk strings, the harp, mallets, bowed strings,
woodwinds, brass and hand percussion.

### Sheet music
Engraved notation, guitar TAB, the words under the staff, and the PDF. The
reader underlines the notes the engine is playing.

---

## Freally MIDI Master, inside Wavelyne

Freally MIDI Master is no longer a separate product. Its code (the generator
engine, its instrument library and synth, and the audio-to-MIDI extractor) is
part of Wavelyne's own workspace, under Wavelyne's licence, built and tested
with the rest. Its generators place every pitch by fixed rules.

*Planned next:* its panel in Wavelyne's window, and dragging between MIDI
Master and the arrangement in both directions.

---

## Built for everyone

### Accessibility
*Settings ▸ Accessibility*: colour vision (red-green, blue-yellow and
monochrome, on a colour-blind-safe palette), contrast with Windows' own
high-contrast mode respected, text size from 100 to 200 %, and reduce motion. A
screen reader hears the transport, a clip arriving, and what is selected. The
editors work from the keyboard and say what they are on.

### Eighteen languages, two themes
Every control, every device choice and every preset tag reads in all eighteen
languages, in light and dark.

---

## Why it is built the way it is

### Nothing generative, and no model but its own
Today the build holds no model and no inference runtime at all, and a build
gate fails on any it was not told to admit. *Suggest*, *Mix it for me*, Find
Similar and the lessons' listening are rules and measurement.

### It doesn't phone home
No telemetry, no analytics, no crash reporting sent anywhere. Wavelyne uses the
network only when you start it: a room you open, the lookup that connects it,
an update check (off at launch unless you turn it on), and MixSir on your own
network. *Report* opens your browser or your mail app with the details filled
in; you send it, not Wavelyne.

### Nothing of anyone else's
Every feature was checked for patents, copyright and trademarks before it was
built, and every decision is recorded in [`docs/legal/`](docs/legal/) and the
register, [`docs/legal-review.md`](docs/legal-review.md). Other makers'
instruments carry plain names, and wherever a search found a live patent that
covered a feature, the feature was changed or taken out. (A search can only say
what it found, and the register says it that way.)

---

## What is still coming

- Freally MIDI Master's panel in Wavelyne's window, and drag both ways.
- Six devices named and greyed, each with its reason in the changelog.
- A browser build is planned and is not built.
- 514 feature ideas, with the owner's first 100 picks planned as Phases M20 to
  M22 ([`docs/feature-candidates.md`](docs/feature-candidates.md)).
- Installers: none until the owner's own testing of `v1.0.0` is done, and then
  only where he decides.

Other companies' product names in this repository are their owners'
trademarks, mentioned only as plain facts.
