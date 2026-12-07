# Freally Wavelyne — Build Stock Plugins Prompts

The complete stock-device roster — **75 devices** — counted honestly against
what the field ships, and **the device standard every one of them is drawn to**.

> ⚠ **2026-10-30, Phase M3:** the roster is **76**. Guitar Amp (`amp`, TASK-379,
> Freally Handscore's amp) joined the audio effects as the twenty-ninth core
> effect. The counts below are the plan as it was written.

`docs/product-roadmap.md` Phase 7 points here. This file is the index and the
standard; the specs live in two places and this file says which:

| | Where the spec is | Count |
|---|---|---:|
| Instruments (the sounds) | `build-instruments-prompts.md` (Wavelyne) → `Freally MIDI Master/docs/build-instruments-prompts.md` (canonical) | 975 |
| Instrument **devices** (the players) | **§ 2 of this file** | 14 |
| Audio effects | `build-audio-midi-prompts.md` § 2.1 and § 2.2 | 45 |
| Note devices | `build-audio-midi-prompts.md` § 2.3 | 16 |
| **Total stock devices** | | **75** |

⛔ **§ 3 — the device standard — applies to all 75 and is not optional.** An
agent building a device reads § 3 before it writes a line of UI, whichever file
its DSP spec is in.

---

## ⛔ 0. THE INSTRUCTION

Owner, 2026-08-26:

- *"i need to have as many stock plugins as ableton does as well"*
- *"i do not want the 'Same' stock plugins … i want my own unique one's just as
  many though and with their own names relating to 'Freally Wavelyne'"*
- *"ensure that they are detailed and with ULTRA-REALISTIC knobs and devices"*
- *"ensure that my UI's are sleek and modern and gorgeous … like do realistic
  spectrums, devices, features"*

---

## 1. The count, done honestly

⚠ **"As many as Ableton" is a claim, so it gets counted rather than asserted.**
The figures below are from Live 12.4.3 Suite's own device tree
(`Resources/Builtin/Devices`), read on 2026-08-26 — not from a marketing page.

| Category | Live 12.4.3 Suite | Wavelyne | Note |
|---|---:|---:|---|
| Audio effects | 45 | **45** | Live's tree lists 48; three are containers or hosts (Audio Effect Rack, External Audio Effect, Max Audio Effect), not DSP |
| Legacy audio effects | 8 | 0 | ⛔ **Deliberately zero.** Live carries eight superseded devices for project compatibility. Wavelyne has no legacy to be compatible with, and shipping a worse version of a device beside the better one is a choice, not an inheritance |
| MIDI / note effects | 14 | **16** | Live's tree lists 16; two are containers or hosts |
| MIDI tools (piano-roll) | 2 | — | ⚠ Wavelyne's equivalents live in the piano roll itself (Phase 5), not as devices. Counted nowhere, on purpose |
| Instrument devices | 21 | **14** | ⚠ **Live's 21 counts its nine Drum Synth voices separately.** Wavelyne groups the same nine modelled voices into three devices — see § 2 — so the honest comparison is 21 vs 20 |
| Containers and hosts | 4 | 3 | Rack, drum rack, external instrument. ⛔ No Max-equivalent: Wavelyne has no embedded patching language and is not going to claim one |
| **Comparable total** | **80** | **75** | |

▶ **75 against 80, and the five-device gap is entirely Live's legacy shelf.**
On devices a producer would actually reach for, Wavelyne is ahead: 45 audio effects
of which **17 exist nowhere else**, 16 note devices against 14, and an
instrument set sitting on 975 modelled instruments rather than twelve engines.

⛔ **Do not restate this table anywhere else.** If a device is added or cut, this
table changes and the CI check in § 5 asserts the numbers against
`Device::ALL`. ⚠ A count in a README that drifts from the code is exactly the
failure `build-prompts-guide.md` records about the 132,192 preset claim.


---

## 2. The instrument devices (14)

These are the **players**, not the sounds. The 975 modelled instruments arrive
through `Crucible`; everything else here gives a producer's own material, or a
modelled drum voice, a front panel.

⚠ **Three of these devices hold nine modelled drum voices between them** —
`Skin` (kick, snare, tom, clap), `Bronze` (hat, cymbal, clang) and `Sideband`
(FM percussion). ⛔ **Every one of the nine is a physical or circuit model, not a
sample player**, which is why they are grouped by excitation type rather than
shipped as nine separate devices with nine separate panels to learn.

⛔ **`Crucible` is the important one and it is the one most likely to be
under-built.** It is the front panel for 37 synthesis engines, and a panel that
only exposes what a wavetable needs makes the other 36 unreachable. The engine
selects the parameter block; the panel follows it. `Freally MIDI Master`'s
TASK-147 solved this once for a plugin — read it as the specification, not as
code to move.


| Name | What it is | Mechanism | Controls | Realism gate |
|---|---|---|---|---|
| `Flint` | Fast one-shot and loop sampler for one sample | Decode through symphonia and rate-convert with rubato once at load into an f32 arena; the audio thread reads with a 32-point windowed-sinc head, warp switching between fixed transient slices and a preallocated phase vocoder, oldest-voice stealing at sixteen voices. | Sample, Start ms, End ms, Loop Mode, Loop Xfade ms, Warp Mode, Slice to Pads, Transpose st, Detune cents, Filter Hz, Resonance %, Attack ms, Decay/Release ms, Level dB | Aliasing floor at or below -96 dBFS on a 1 kHz sine transposed +24 st; loop crossfade nulls to -120 dB against a continuous source; zero heap allocation and zero lock acquisition on the audio thread across 10,000 blocks of 64 frames |
| `Armory` | Multisample instrument with key and velocity zones | A flat 128x128 key-by-velocity table indexes zone slots, so note dispatch is branch-free and O(1); one round-robin counter for the instrument, stepped once per onset instant (never a cycle per zone or note: Fable Sounds US 8,404,958 B2, to 2028-01-17; `docs/legal/decisions-2026-12-07.md` § 1), overlaps crossfade equal-power, and sample-start modulation offsets the sinc read phase rather than re-reading from disk. | Zone Map, Key Range, Velocity Range, Round Robin 1-8, Zone Xfade %, Sample Start ms, Start Mod ms per velocity, Filter Hz, Resonance %, Filter Env %, Amp ADSR ms, Pitch Env st, Voices 1-64, Level dB | Eight round-robins differ pairwise by at least 0.8 dB RMS or 3 ms onset; zone crossfade sums to 0.0 dB +/-0.1 dB across the whole overlap; zero allocation across 10,000 blocks with 64 voices sounding |
| `Bench` | Drum pad grid, one chain per pad | Sixteen pads, each its own chain and voice pool; choke groups are integer tags read at note-on that release the group with a five-millisecond fade rather than a hard cut, and browser drops instantiate off-thread then swap by pointer. | Pad Grid 4x4, Bank A-H, Pad Note, Choke Group 0-15, Choke Fade ms, Pad Level dB, Pad Pan %, Send A dB, Send B dB, Voices per Pad 1-16, Mute, Solo | Choke fade completes in 5.0 ms +/-0.2 ms with no step above -60 dBFS; pad hot-swap performs zero allocation on the audio thread across 10,000 blocks; 16 pads at 8 voices each hold under 35% of one core at 48 kHz and 64 frames |
| `Hammer` | Single-pad drum sampler with pitch, drive, envelopes | One sample, one voice, retriggered from sample zero behind a 0.5 ms de-click ramp; a sixteen-point sinc head reads at a fixed-point phase increment and drive is a static waveshaper at 4x oversampling with polyphase half-band filters. | Sample, Start ms, Pitch st, Pitch Env st, Pitch Env Time ms, Filter Type, Cutoff Hz, Resonance %, Drive dB, Attack ms, Hold ms, Decay ms, Pan %, Level dB | Retrigger click at or below -72 dBFS peak against the running tail; at full drive, intermodulation products folding back below 20 kHz sit 80 dB down; zero allocation across 10,000 blocks |
| `Skin` | Modelled kick, snare, tom and clap voices | One device, four voice models: a twenty-four-mode circular membrane bank coupled to a shell air mode, struck by a raised-cosine beater; snare adds a threshold nonlinearity for wire rattle, clap is a four-burst hand array. | Model kick/snare/tom/clap, Tune Hz, Beater Hardness %, Strike Position %, Tension N per m, Decay T60 s, Shell Depth mm, Air Coupling %, Wire Tension %, Noise Mix dB, Pitch Bend st, Bend Time ms, Drive dB, Level dB | Measured T60 tracks the Decay control within 5% from 60 ms to 2.0 s; kick fundamental holds +/-1 cent over a 4 s decay; identical parameters render byte-identical output, with no allocation and no denormal stall across 10,000 blocks |
| `Bronze` | Modelled hi-hat, cymbal and metallic clang voices | One device, three voice models: sixty-four inharmonic partials placed by a thin-plate dispersion relation, excited by a stick impulse or bow noise, with amplitude-dependent mode coupling for shimmer and a two-plate collision model for hat closure. | Model hat/cymbal/clang, Size cm, Alloy B8/B20/steel, Partial Spread %, Strike Position %, Stick Hardness %, Decay T60 s, Pedal Depth %, Closure ms, Coupling %, High Pass Hz, Tone Tilt dB, Level dB | Lowest sixteen partial ratios match the thin-plate reference table within 0.5%; open-to-closed pedal move completes within 8 ms with no zipper artefact above -80 dBFS; a 64-partial voice costs under 1.2% of one core at 48 kHz |
| `Sideband` | FM percussion voice for bells and metal hits | Four operators across eight fixed algorithms, phase accumulated in 32.32 fixed point, ratios either rational or free; the feedback operator self-modulates through a one-sample delay clamped for stability, and the sum is oversampled twice before the output filter. | Algorithm 1-8, Ratio A-D, Op Level A-D dB, Feedback %, Pitch Env st, Pitch Env Time ms, Attack ms, Decay ms, Noise Blend dB, Drive dB, Oversample 2x/4x, Level dB | At maximum index with a 7:1 ratio, aliasing sits 72 dB below the carrier up to 18 kHz; the feedback loop stays bounded under 1.0 absolute over a ten-minute parameter sweep; zero allocation across 10,000 blocks |
| `Crucible` | Front panel for the 37 modelled synthesis engines | A thin host over wavelyne-dsp's engine trait: all thirty-seven engines expose a fixed parameter block the panel binds by index, voices come from a pool sized at load, stealing is quietest-then-oldest, and the 975 instruments are parameter sets. | Engine 1-37, Instrument, Macro 1-8, Voices 1-64, Glide ms, Bend Range st, Unison 1-8, Detune cents, Cutoff Hz, Resonance %, Amp ADSR ms, Velocity Curve, Level dB | Engine switch allocates nothing and drops no block; all 975 instruments render 2 s with no NaN, no denormal stall and peak at or below 0 dBFS; 64 voices of the heaviest engine hold under 70% of one core at 48 kHz and 64 frames |
| `Quiver` | Layer, split and macro-map instruments in one rack | Up to eight chains take one MIDI stream; key and velocity ranges are half-open intervals with an optional fade region resolved at note-on, and macros are sixteen-bit values fanned through a precomputed target table with no per-block copies. | Chain 1-8, Key Zone, Velocity Zone, Zone Fade st, Chain Gain dB, Chain Pan %, Macro 1-8, Macro Map, Voice Limit 1-64, Mute, Solo, Level dB | Zone fade is equal-power to +/-0.1 dB across the overlap; macro fan-out to 128 targets adds no allocation and stays inside the 64-frame block budget over 10,000 blocks; an eight-chain sum is bit-identical to the chains summed separately |
| `Outpost` | Plays external hardware over MIDI, latency aligned | Notes and CC leave on a chosen port with sample-accurate timestamps while the hardware's audio returns on a named input; round-trip delay is measured by an impulse ping cross-correlated at load, not typed in by the user. | MIDI Port, MIDI Channel 1-16, Audio Return, Measure Latency, Round Trip ms, Extra Offset ms, Bank/Program, Bend Range st, Note Range, Voice Limit, Input Gain dB, Level dB | Measured round trip lands within 1 sample of a known loopback delay across 32 runs; MIDI timestamp jitter at or below 0.2 ms at 48 kHz and 64 frames; zero allocation on the audio thread across 10,000 blocks |
| `Ember` | Plays back what this track just played | A wait-free single-producer ring keeps the last thirty-two bars of this track's post-fader output; capture freezes the ring into an arena off-thread, cuts it at transport grid lines and maps the slices chromatically or across Anvil's pads. | Capture Bars 1-32, Capture, Source pre/post fader, Slice Grid 1/1-1/32, Root Note, Transpose st, Warp Mode, Start ms, Cutoff Hz, Attack ms, Release ms, Level dB | Captured audio is bit-identical to the track's rendered output over 32 bars; the ring write is wait-free with zero allocation across 10,000 blocks; slice boundaries land within 1 sample of the transport grid |
| `Filings` | Granular player fed by any timeline clip | Sixty-four grains drawn from a preallocated pool, each a sinc read under a Hann window; position, pitch and pan scatter come from rng::stream(seed, "grain") so a seed re-renders identically, and the source clip is rate-converted once at load. | Source Clip, Position %, Spray ms, Grain Size ms, Density grains per s, Pitch st, Pitch Spray cents, Pan Spray %, Window Shape, Seed, Re-roll, Freeze, Cutoff Hz, Level dB | Same seed renders bit-identical audio across runs and machines; 64 grains at 200 grains per second allocate nothing across 10,000 blocks; grain envelopes sum to unity within 0.2 dB at densities at or above 40 grains per second |
| `Muster` | Turns one part into a section of players | Wraps one instrument and runs two to twelve copies of its voice allocator, each offset in timing, tuning, attack and level by values drawn once from rng::stream(seed, "section") and held fixed for the session. | Players 2-12, Timing Spread ms, Tune Spread cents, Level Spread dB, Attack Spread ms, Width %, Seed, Re-roll, Spread Curve, Voice Limit 1-64, Level dB | Same seed yields identical per-player offsets across runs and machines; twelve players fit one preallocated pool with zero allocation across 10,000 blocks; at 12 ms spread, correlation with a single player falls below 0.5 above 2 kHz |
| `Salvage` | Builds a drum kit from your own folders | Walks folders you point at, sorting files by spectral centroid, crest factor and decay length into kick, snare, hat, clap and percussion bins off-thread, then fills pads by drawing from rng::stream(seed, "kit"). Pure DSP, no network. | Folders, Scan, Kit Size 8/16, Role Slots, Seed, Re-roll, Lock Pad, Tune Spread st, Level Match dB, Choke Preset, Swap Pad, Send to Anvil | Same seed and same folder contents produce the same kit pad for pad across runs and machines; classification makes zero network calls in CI; a 5,000-file scan touches the audio thread zero times and blocks the UI thread for under 16 ms per frame |


---

## 3. ⛔⛔ THE DEVICE STANDARD — all 75 panels, no exceptions

### 3.0 The thesis, because two of the words in the instruction pull against each other

Owner asked for panels that are **ULTRA-REALISTIC** and **sleek, modern and
gorgeous**. Taken naively those fight: photoreal hardware is brushed metal,
screws, wood end-cheeks and drop shadows, and that is 2008.

**The resolution, and it is the design decision this whole section rests on:**

> ⛔ **Realistic in behaviour, physics and measurement. Modern in form.**

A Wavelyne knob is *realistic* because it has inertia, a detent you can feel
through the pointer, a fine-grip zone, a travel arc that matches a real
potentiometer, and a shadow cast by the same light that lights every other
control on the panel. It is *modern* because it is a clean machined form in the
product's own palette, drawn as vector geometry, with no bolts and no leather.

A Wavelyne spectrum is *realistic* because it is a correctly-windowed FFT on a log
axis with calibrated dB, octave-dependent smoothing and standards-conformant
ballistics. It is *modern* because it is one confident translucent shape behind
the curve it belongs to, not a wall of green bars.

⚠ **Where the two genuinely conflict, physics wins on behaviour and design wins
on appearance.** A control must never *feel* wrong to make a panel look better,
and a panel must never look like a photograph to prove a control is honest.

⛔ **Every device is drawn from `DeviceShell`.** One shell, 75 devices, so they
read as a family — TASK-082's requirement, restated here because it is the
single thing that decides whether the set looks designed or assembled.

---

### 3.1 The shell

Every panel, top to bottom:

- **Chassis** — a single surface with one radius (`--radius-device`), one
  border, and a background that is a *token*, never a gradient image. Its
  material reads as anodised aluminium under diffuse light: a very slight
  vertical luminance gradient (≤ 4 % top to bottom) and nothing else. ⛔ No
  noise texture, no brushed-metal bitmap, no screws.
- **Header** — device name, an activity dot, bypass, preset menu, macro-map
  toggle, collapse, and a drag handle. Fixed height, identical on all 75.
- **Body** — the device's own layout, on the grid in § 3.4.
- **Footer** — only where the device has something honest to report: latency in
  samples and ms, oversampling factor in use, CPU. ⚠ **A device with a latency
  shows it.** Hiding it in a manual is how a producer discovers their drums are
  late.

⛔ **The chassis is `position: relative` and every layer inside it is
positioned.** `build-prompts-guide.md` records `.stage__error` sitting invisible
behind an FX layer for a whole phase because it was a static sibling of an
`inset: 0` element. Seventy-five panels with canvas layers is that trap
seventy-five times.

---

### 3.2 The visual language

- ⛔ **Tokens, never pixels or hex.** `var(--space-3)`, `var(--color-text-2)`,
  `var(--radius-control)`. A hard-coded `#1a1a1a` breaks the light theme, and
  the light theme is not optional.
- **One light source, one direction, across the entire product.** Top-left,
  fixed, non-parallax. Every knob cap, every recess, every indicator well casts
  its shadow the same way. ▶ **This is what makes a panel read as a physical
  object**, and it costs nothing but discipline — a single control lit from the
  wrong side undoes it for the whole panel.
- **Depth in three steps and no more**: flush (chassis), recessed (displays,
  wells), raised (knob caps, buttons). One elevation token each.
- **Typography** — one family. Device names in the display face; **every
  numeric readout in tabular figures**, so a value does not shimmy as it counts.
  ⚠ Proportional digits in a moving readout is the most common and most
  noticeable cheapness in a plugin UI.
- **Colour** — the chassis and its controls are neutral. **Colour means
  something**: signal (the trace), reduction (the GR shape), over (the clip
  flag), armed. ⛔ A device that uses an accent colour decoratively has spent the
  one thing the eye is meant to follow.
- ⛔ **Both themes are contrast-checked to WCAG 2.1 AA** and CI takes per-theme
  screenshots of all 75.

---

### 3.3 ⛔ THE CONTROL — where "ULTRA-REALISTIC" actually cashes out

This is the section to get right. A producer's hands are on these for hours.

**Form.** Drawn as **vector or SDF geometry at the device's resolution**.
⛔ **No film-strip knobs** — a pre-rendered frame sequence is the classic tell:
it steps visibly, it blurs on HiDPI, and it cannot honour a theme. Cap with a
knurled grip band, a machined indicator line, a recessed well, and an arc
track showing travel.

**Travel.** A pot sweeps **270°**, from −135° to +135°, and a bipolar control
centres at 0°. An endless encoder has no end stop and shows a relative arc
instead. ⚠ **They are different controls and must not look identical**, because
the producer's expectation of what happens at the end differs.

**Feel — the part that makes it real:**

- **Drag ratio matched to a hand, not to a pixel.** Full travel over ~200 px of
  vertical movement at default; the ratio is a token so every control agrees.
- **Fine mode** — `Shift` gives 10×, and the readout gains a decimal place so the
  producer can see the precision they just bought.
- **Grip zones** — grabbing the outer ring is coarse, grabbing near the centre
  is fine, exactly like a real hand on a real shaft. ⚠ Discoverable through
  the cursor changing, or it is a secret.
- **Detents with resistance, not snapping.** A bipolar control resists leaving
  centre — the value sticks through a few pixels of travel, then releases. ⛔ It
  must be **overridable by continuing to drag**, never a hard snap; a control
  that cannot be set to +0.3 dB because it wants 0 is broken.
- **Inertia on release, and almost none.** A settle of one or two frames, not a
  spin. ▶ The point is that the control feels like it has mass, not that it
  keeps moving.
- **Reset** — double-click and `Alt`/`Option`-click both return to default.
  Both, because producers arrive from different tools.
- **Wheel** works, and `Shift`+wheel is fine.
- ⛔ **Pointer capture on grab**, so a drag that leaves the panel keeps
  tracking. A knob that stops responding at the panel edge is the single
  most-reported control bug in every DAW.
- **Keyboard** — focusable, arrows nudge, `Shift`+arrows fine, `Home` resets,
  and the focus ring is visible in both themes. ⛔ WCAG, and a producer with a
  trackpad will thank you.

**The readout.** Value appears **on grab**, in the control's own well, in
tabular figures with units, and fades on release. ⛔ **The number shown is the
number the DSP uses.** `build-prompts-guide.md`: *"a readout that can lie will"*,
and *"a box reading 5 over a beat generated at 20 is worse than either"*.
Clamping happens once, at the edge, and the readout reflects it.

**⛔ Knobs draw the curve they affect.** This is FR-045 and the roadmap's
TASK-083: on grab the panel dims and the affected shape draws behind the
control — the EQ curve behind a frequency knob, the envelope behind an attack
knob, the transfer curve behind a ratio knob — fading on release.
⚠ **Under reduced motion the visual appears without the fade rather than not at
all: it is information, not decoration.**

**The other control types**, same rules, same light, same readout discipline:
faders (vertical, with a real cap and a scale), buttons (two states, one
elevation change), segmented selectors, XY pads (with the value at the
crosshair), envelope editors (draggable nodes with curve handles), and the
draggable curve overlays in § 3.5.

---

### 3.4 Layout — the panel grammar

▶ **Seventy-five devices laid out ad hoc is seventy-five devices to learn.** One
grammar, and a producer who learns one panel has learned the set.

- **A single column grid**, `--device-col` wide, with devices sized in whole
  columns. Panels are 4, 6, 8 or 12 columns. Nothing between.
- **Reading order is signal order, left to right.** Input and detector on the
  left, the processing in the middle, output and metering on the right. A
  compressor's threshold sits before its ratio because that is the order the
  audio meets them.
- **The Controls column of every spec row is the layout.** It is written in
  panel order, and an agent that reorders it should say why in the Done block.
- **The display is the biggest element.** Where a device has an analyser, a
  curve or a GR trace, it takes the top two-thirds and the controls sit under
  it. ⚠ **The display is what makes the panel gorgeous**; a device that gives it
  a strip along the bottom has thrown that away.
- **Three sizes.** Collapsed (header only), standard, and expanded (the display
  at full height). ⛔ The state is per-device-instance and is saved with the
  project.
- ⚠ **RTL is real** — `inset-inline-end`, never `right`.
- ⚠ **Eighteen locales.** Every control label goes in all 18 catalogs and
  `locales.test.ts` enforces exact key parity, identical placeholders, no
  mojibake and no untranslated English copies. ▶ **Unit strings are not
  translated** (dB, Hz, ms, %); they go in `PRESERVED` and nowhere else.

---

### 3.5 ⛔ REALISTIC DISPLAYS — the spectrum, the trace, the meters

**These are measurements, not decorations, and the difference is the whole
section.**

#### The analyser

- **Real FFT.** 4096-point default with a **Blackman–Harris** window at 75 %
  overlap. The size is a control where it matters, and the panel says which is
  in use.
- **Log frequency axis**, 20 Hz to 20 kHz, with a calibrated dB grid and a
  stated reference. ⛔ A grid that is drawn but not calibrated is a lie with
  gridlines on it.
- **Octave-dependent smoothing** — about 1/24-octave low, widening to 1/6 high.
  ▶ Without this the top of the display is grass and the producer learns to
  ignore it, which is the worst outcome an analyser can have.
- **Two traces**: instantaneous, and a slow-decay peak hold. **Ballistics are
  stated and constant** across every analyser in the product — one attack, one
  decay, so two devices never disagree about the same signal.
- **Pre and post overlaid**, with the difference readable at a glance.
- ⛔ **The curve the device applies draws on the same axes as the spectrum**, not
  beside it. An EQ curve floating above its own analyser is two pictures of one
  thing.
- **Drawn from a lock-free ring the audio thread writes to.** ⛔ The audio
  thread computes nothing for the display and allocates nothing for it. The
  worker does the FFT; the UI draws at its own rate.
- ⚠ **Under reduced motion the analyser keeps updating at a reduced rate.** It
  is information. `build-prompts-guide.md`: *"reduced motion is a different
  path, not a faster one."*

#### The gain-reduction display

- **A real GR trace scrolling in time**, in dB, on the same time axis as the
  input envelope drawn behind it — so the producer sees the compressor *respond*
  rather than sees a needle.
- **The transfer curve beside it**, with **the operating point moving on the
  curve** in real time. ▶ This one detail teaches a producer more about
  compression than any manual, and almost nothing ships it.
- **Real ballistics.** The trace is the actual gain applied, sampled from the
  DSP, not an approximation drawn from the settings.

#### The meters

- **Peak, true-peak, RMS and LUFS**, each with its standard's ballistics —
  BS.1770-4 K-weighting for loudness, and it says so on the panel.
- **A correlation meter** wherever stereo is processed.
- ⛔ **Honest loudness.** The roadmap already lists honest loudness as a Wavelyne
  identity feature; the metering layer is where it is built. A meter that
  flatters is worse than no meter.
- **Clip indication is true-peak and sticky**, with a click to clear.

#### Waveforms

- **One waveform renderer for the whole product** — the browser's preview strip,
  the sampler's display, the clip, the offline render. ⚠ The roadmap already
  requires this so a file *"previews exactly as it will sound once it is a
  pad"*; a device that draws its own is a second opinion about the same audio.

⛔ **All of this is GPU-drawn, at 60 fps, decoupled from the audio thread, and
it stops entirely when the panel is not visible.** Seventy-five devices each
running an idle analyser is how a DAW gets a reputation.

---

### 3.6 Motion

- **Short, and it means something.** A value settling, a panel expanding, a
  curve fading in behind a grabbed knob. Nothing loops. Nothing draws attention
  to itself.
- ⛔ **Reduced motion is a different path.** The generation FX never mounts its
  canvas under the setting; follow that shape rather than shortening a duration.
- **No motion on the audio-critical readouts.** A meter does not ease.



---

## 4. Roadmap wiring — where each of the 75 lands

⛔ **All of it is Phase 7, rung `v0.3.0` (2 of 2)**, and the existing tasks stay
where they are. This file does not renumber anything; it says what each existing
task now points at, and which new batches sit under it.

| Roadmap task | What it becomes | Batches |
|---|---|---|
| **TASK-077** — import the synth core | Unchanged, and now the gateway to 975 instruments | `build-instruments-prompts.md` RI-01 |
| **TASK-078** — the sampler | `Armory`, and `Flint` beside it | § 2, SP-01 |
| **TASK-079** — the drum sampler | `Bench`, `Hammer`, and the three modelled drum devices | § 2, SP-02 |
| **TASK-080** — effect rack part 1 | `Whetstone`, `Hilt`, `Temper`, `Vise`, `Weld`, `Strata`, `Parry`, `Ceiling`, `Stance` | AM-B1, AM-B2 |
| **TASK-080A** — stock note devices | ⚠ **The six it names become sixteen.** `Runner`, `Stack`, `Hone`, `Weight`, `Hold`, `Scatter` are the six; the other ten are new here | AM-D1, AM-D2 |
| **TASK-081** — effect rack part 2 | `Quench`, `Triode`, `Oxide`, `Rasp`, `Fold`, `Furnace`, `Baffle`, `Relay`, `Spool`, `Sparks`, `Chamber`, `Foil`, `Coil`, `Shoal`, `Veer`, `Comb`, `Edge`, `Shear`, `Peen` | AM-B3, AM-B4, AM-B5 |
| **TASK-082** — device shell and knob rendering | ⛔ **§ 3 of this file is its specification.** The task is no longer a one-line note | AM-A2, AM-A3 |
| **TASK-083** — knobs draw the curve they affect | Unchanged; § 3.3 restates it so an agent reading only this file still builds it | AM-A2 |
| **TASK-084** — device presets and recipe strings | Unchanged, now over 75 devices | — |
| **TASK-084A** — chain presets | Unchanged, and it is what the rack library in `build-instruments-prompts.md` RI-06/07 is saved as | — |
| **TASK-085** — Phase Gate 7 | Gains § 5's suite | — |

**New tasks, appended to Phase 7:**

- **TASK-191** — ⛔ **The signature seventeen** (`build-audio-midi-prompts.md`
  § 2.2). Batches AM-C1 through AM-C4. ▶ This is the task that makes Wavelyne's
  stock set a reason to switch rather than a reason not to leave.
- **TASK-192** — The remaining instrument devices in § 2 that TASK-078 and
  TASK-079 do not cover: `Crucible`, `Quiver`, `Outpost`, `Ember`, `Filings`,
  `Muster`, `Salvage`, `Sideband`. Batches SP-03, SP-04.
- **TASK-193** — **The full gate suite**, § 5 here plus
  `build-audio-midi-prompts.md` § 4, running in CI over all 75.

⚠ **Sequence: AM-A1 → AM-A2 → AM-A3 before anything else in Phase 7 that draws
a panel.** The shared DSP primitives, the shell and the metering layer are what
every one of the other 72 devices sits on, and a device batch that starts before
them will build its own oversampler and its own analyser — and then there are
two of each, and they will disagree.

---

## 5. ⛔ THE GATE SUITE — the UI half

`build-audio-midi-prompts.md` § 4 covers the DSP. These cover § 3, over all 75:

1. **Every device is drawn from `DeviceShell`.** A CI check that no device
   declares its own chassis, header or bypass. ⛔ The structural version of
   "they read as a family".
2. **No film-strip knobs, no bitmap controls.** A CI check that no control
   component references an image asset. ⚠ This is the single rule that keeps the
   controls sharp at every resolution and correct in both themes, and it is the
   easiest one to break under time pressure.
3. **Both themes, per-theme screenshots, all 75, at every size step**, with
   WCAG 2.1 AA contrast asserted rather than eyeballed.
4. **18 locales, exact key parity**, no mojibake, no untranslated English copy,
   units in `PRESERVED`.
5. **Reduced motion is a different path** — asserted per device: the analyser
   still updates, the curve-behind-the-knob still appears, nothing animates.
6. **Keyboard reachable, focus visible.** Every control focusable, arrows nudge,
   `Home` resets, focus ring visible in both themes.
7. **Pointer capture holds outside the panel.** A drag that leaves the chassis
   keeps tracking. ⛔ Test it, because it works in every dev build and breaks in
   every iframe.
8. **The readout equals the DSP value**, asserted per control across the full
   range including both clamps. ⛔ *"When two pieces of code can answer the same
   question, add a test that they agree."*
9. **The analyser is calibrated.** Feed a −20 dBFS sine at 1 kHz and assert the
   display reads −20 dB at 1 kHz, in every device that draws a spectrum. ▶ One
   test, run 20-odd times, and it is the difference between a real analyser and
   a moving picture.
10. **Nothing draws when it is not visible.** A collapsed or off-screen panel
    runs no analysis. Asserted by frame counter.
11. **The counts in § 1 match `Device::ALL`.** ⚠ Including the honest ones —
    if legacy devices are ever added, the "0" in that table moves in the same
    commit.
12. **No trademark**, over device names, control labels, preset names,
    descriptions and all 18 catalogs.

⛔ **Gates 2, 5, 7 and 10 assert absences and will be green against a device
that does nothing.** Watch each of them fail on purpose before its checkbox is
ticked.

---

## 6. What "done" means for a device

`build-prompts-guide.md` Part B, plus:

5. **Its panel meets § 3** — shell, light direction, control feel, layout
   grammar, display calibration — in both themes, at every size step, under
   reduced motion, in a language that is not English.
6. **Its DSP gates and its UI gates have each been watched to fail.**
7. **The Done block names the topology chosen** where the spec allowed more than
   one, and **the honest limit** of what the device does.
8. **A screenshot of the panel in both themes is in the PR.** ⚠ Not for
   approval — so that six months from now somebody can see what it looked like
   when it was signed off, and tell whether it drifted.

---

## 7. When you are stuck

- **A panel is correct and looks cheap** → check three things, in order: are the
  numeric readouts tabular; is every shadow cast from the same direction; is the
  display given two-thirds of the panel. It is almost always one of those three.
- **A control feels wrong and you cannot say why** → measure the drag ratio
  against § 3.3's token. A control that needs a 900-pixel drag or crosses its
  whole range in 40 feels broken long before a producer can name it.
- **A device needs a control type that does not exist** → build it in the shared
  control vocabulary, not in the device. ⛔ The second XY pad is how a product
  ends up with two that behave differently.
- **The analyser is heavy** → it is running on the audio thread, or it is
  running while hidden. Those are the only two causes and both are gates in § 5.
- **The spec's control list does not fit the panel grammar** → the grammar wins
  for *order* and the device wins for *what exists*. Say so in the Done block.
