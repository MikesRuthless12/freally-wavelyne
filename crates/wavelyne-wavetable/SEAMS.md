# Wavelyne Wavetable — the seams

The map for every builder after M14's first (TASK-663 to TASK-675). Each seam is a trait or a
registry in its own module, with a placeholder that already works, so each of you can build in
your own files without touching anyone else's. Read **Where code lives** and **The parameter
blocks** first; then your own section.

## Where code lives

Two crates, and which one your code goes in is decided by one question: *does it need
`wavelyne_dsp`?*

| crate | path | what is in it |
|---|---|---|
| the engine | `crates/wavelyne-wavetable/` | voices, oscillators, warps, unison, mixer, filters, modulation, note stage, tuning, the state blob, the parameter table. **No dependencies at all.** |
| the device | `crates/wavelyne-dsp/src/devices/wavetable/` | the `StockDevice` host: the roster's `ParamSpec`s (`params.rs`), the tables built through `crate::fft` (`tables.rs`), the file slots, `load_state`, note conversion. |

The engine sits **below** `wavelyne-dsp` (the device hosts it), so it can name nothing there.
If your work needs `wavelyne_dsp` — `crate::sample`'s read heads and `SampleData`, `crate::granular`,
`crate::stft` / `crate::fft`, `crate::filter`'s sections, `crate::oversample`, `freally_library`'s
multisamples, or Wavelyne's own devices for the rack — write it under
`wavelyne-dsp/src/devices/wavetable/` (a `kinds/`, `filters/` or `rack/` folder of your own) and
**install it into the engine** off the audio thread from `Wavetable::new` or `load_state`:

| what | install | reach it again (to hand it data) |
|---|---|---|
| an oscillator kind | `Engine::set_kind(oscillator, KindId::…, Box<dyn OscKind>)` | `Engine::kind_mut(oscillator, kind)` → `as_any_mut().downcast_mut::<YourKind>()` |
| a filter model | `Engine::set_filter_model(model_index, &make)` | — (state through `FilterSettings`) |
| an effects chain | `Engine::set_chain(Bus::…, Box<dyn EffectChain>)` | `Engine::chain_mut(bus)` → `as_any_mut()` |
| the note stage | `Engine::set_note_stage(Box<dyn NoteStage>)` | `Engine::note_stage_mut()` → `as_any_mut()` |
| a tuning | `Engine::set_tuning(Tuning)` | — |
| the matrix | `Engine::set_matrix(Matrix)` | `Engine::matrix()` |
| a table | `Engine::set_table(oscillator, Some(Arc<Wavetable>))` — the old `Arc` comes back; drop it there | — |

The device re-exports the engine as `wavelyne_dsp::devices::wavetable::engine`, so the app and
`wavelyne-audio`'s tests reach its types without a dependency of their own.

⛔ **Never two of the same.** If `wavelyne_dsp` has it, use it from the device side; don't copy
it into the engine. The engine keeps exactly three small primitives of its own, each because it
runs per voice inside the engine where no device-level one reaches: the per-voice filter models
(`filter/`, TASK-668 — their shared pieces once, in `filter/math.rs`), the half-band decimator
(D9), and a SplitMix64 for seeded draws.

## The parameter blocks

`src/params/mod.rs`. The whole table (`params::PARAMS`, `COUNT` controls) is **blocks laid end to
end in `BlockId::ALL`'s order**, each its own `const` slice in its own file. A block's first index
is `params::base(BlockId::…)`, computed from the lengths before it; every reader adds its field to
that (`osc::index(n, osc::LEVEL)`, `filter::index(unit, filter::CUTOFF)`). So **you append inside
your own block, in your own file, and nobody renumbers by hand**: the blocks after yours move
with it, and every index that reads them is computed.

| block | file | owner | now |
|---|---|---|---|
| `Core` | `params/core.rs` | core (TASK-661) | 9: voice mode, voices, glide ×4, oversampling, velocity, level |
| `Oscillators` | `params/osc.rs` | core (TASK-661/662) | 3 × 33, written once by `oscillator_block!` |
| `Sub` | `params/osc.rs` | core | 10 |
| `Noise` | `params/osc.rs` | core | 12 |
| `Mixer` | `params/mixer.rs` | core (TASK-667) | 14 |
| `Filters` | `params/filter.rs` | **TASK-668** | 2 × 12: on, type, cutoff, resonance, drive, key track, mix, shape, stereo, clean, morph type, morph |
| `Modulation` | `params/modulation.rs` | **TASK-669** | 246: 4 envelopes, 10 LFOs, 8 macros, 4 multi-segment envelopes, 4 random, 4 math, 4 trackers, scales and variation |
| `Sample` | `params/sample.rs` | **TASK-664** | 3 × 18 (also read by Granular) |
| `Granular` | `params/granular.rs` | **TASK-665** | 3 × 23 |
| `Spectral` | `params/kinds.rs` | **TASK-666** | 3 × 16, `kinds::spectral` (built) |
| `Editor` | `params/kinds.rs` | **TASK-663** | empty — the editor runs off the audio thread and has no control |
| `Sequencing` | `params/sequencing.rs` | **TASK-670** | empty |
| `Effects` | `params/sequencing.rs` | **TASK-671** | empty |
| `Tuning` | `params/tuning.rs` | **TASK-672** | empty |
| `Appendix` | `params/tuning.rs` | everyone, after `v0.20.0` | empty |

⛔ **When `v0.20.0` ships, the layout freezes.** A project stores a stock device's controls by
position, so from that release no block grows again: a control added later goes in `Appendix`,
at its very end. (Before it nothing is saved, so blocks may grow freely.)

⚠ **Why computed bases rather than gaps of reserved placeholder controls**: every placeholder
would be a real control to the project file, the gate suite, the panel and the automation list,
for ever. Computed bases give the same independence with nothing to hide.

**Writing a control** (`ParamDef`): `ParamDef::new(id, name, unit, min, max, default, taper,
decimals)`, `ParamDef::percent(…)`, `ParamDef::choice(id, name, CHOICES, default)`,
`ParamDef::switch(id, name, on)`. Per-oscillator or per-unit blocks are three (two) copies by a
macro, as `oscillator_block!` and `filter_block!` are: the number goes into every id and label.
Give each field an index constant and a test that it names its control (see
`the_indices_name_the_controls_they_say` in each block file).

**Modulatable** — `ParamDef::modulatable`: a continuous control is a matrix destination unless
`.fixed()`; a selector or switch never is. Modulation moves a control by a fraction of its own
sweep, through its taper (`ParamDef::with_travel_offset`), so an amount means the same on a
cutoff as on a level. **Read your control through the voice's resolved value**, not
`params[i]`, or modulation will not reach it: in `voice.rs` that is `v(index)` inside
`Voice::tick` (the per-tick, per-voice value, matrix included).

**Labels**: each `name` is a locale key (`"Osc 1 Level"` → `controlLabels.osc1Level`). Reuse an
existing label wherever the meaning is the same; write new ones in your i18n fragment; raise the
count in `wavelyne-dsp/tests/every_label_has_a_key.rs`. Choice labels are not translated, but
they are clean-room checked: our own plain English, never a reference's mode name.

⚠ `wavelyne_project::chain::MAX_DEVICE_PARAMS` was raised to 1,024 for this synth. Keep the
whole table under it (`params.rs`' test asserts it).

**The face** reads the same map: `wavelyne_wavetable::params` (blocks, bases, field constants),
re-exported as `wavelyne_dsp::devices::wavetable::params`. The ids follow the blocks
(`osc2_warp1_amount`, `filter1_cutoff`, `env1_attack`, `macro3`), so it can also find a control by
id. Live readings (TASK-674): the engine's `Glance` (`Engine::glance`: the voices sounding and the
newest voice's positions, envelope levels, LFO values and cutoffs, `None` for what does not run),
packed three bytes a reading by `devices::wavetable::reading::pack` and read back by `unpack`. What
the face draws of the controls goes through the engine's own code: `wavelyne_wavetable::face`
(an envelope's line, an LFO's cycle, a filter's curve).

## The state blob

`src/state/`. One versioned blob through `StockDevice::load_state`:
`"OSWT" version:u16 count:u16` then `tag:[u8;4] length:u32 payload` per section. ⛔ **Untrusted**:
it is read whole or refused, and the device keeps what it had. ⛔ **At most 64 KiB in all** (the
project's `MAX_DEVICE_STATE`) — **never a table's or a sample's samples**: those come through a
file slot (below).

| tag | type | file | owner |
|---|---|---|---|
| `MTRX` | `Matrix` | `modulation/matrix.rs` | core; TASK-669 grows it |
| `TBLS` | `Tables` | `state/sections/tables.rs` | TASK-663 (built: each oscillator's `Recipe`) |
| `LFOS` | `Lfos` | `state/sections/lfos.rs` | TASK-669 |
| `ENVS` | `Envelopes` | `state/sections/envelopes.rs` | TASK-669 (TASK-674: the Curve Maps' drawn curves) |
| `SMPL` | `SampleZones` | `state/sections/sample.rs` | TASK-664 (built: root, slices, edits, library instrument + layout) |
| `GRAN` | `Granular` | `state/sections/granular.rs` | TASK-665 (built: each X/Y point's second axis) |
| `SPEC` | `Spectral` | `state/sections/spectral.rs` | TASK-666 (built: masks, the image) |
| `ARPS` | `Arpeggios` | `state/sections/arpeggios.rs` | TASK-670 |
| `CLIP` | `Clips` | `state/sections/clips.rs` | TASK-670 |
| `FXRK` | `Rack` | `state/sections/rack.rs` | TASK-671 |
| `TUNE` | `TuningData` | `state/sections/tuning.rs` | TASK-672 |
| `LAYR` | `Layers` | `state/sections/layers.rs` | TASK-672 |

**Filling your section**: replace the `reserved_section!` line in your file with your own type
(`Clone + Debug + Default + PartialEq`), `fn decode(&[u8]) -> Result<Self, SectionError>` and
`fn encode(&self) -> Vec<u8>`. Bound every count and length before you trust it, refuse anything
not whole, and consume your payload exactly. Then hand it to the engine in
`Wavetable::load_state` (`wavelyne-dsp/src/devices/wavetable/mod.rs`) — the one line there is
the matrix's; add yours beside it. Until you do, a blob carrying content for your section is
refused whole. Test: round trip, and every truncation refused (see `state/mod.rs`' tests).

⚠ `Wavetable::recipe_leaves_out` answers `wavetablePatch` whenever the blob is not the default —
a recipe line is numbers and cannot carry it.

## The oscillator kinds — `OscKind` (TASK-664, 665, 666)

`src/osc/mod.rs` (the contract, read it whole), one file per kind: `osc/sample.rs`,
`osc/multisample.rs`, `osc/granular.rs`, `osc/spectral.rs` — silent stubs (`is_silent` true).
Each main oscillator holds one instance of every kind, so switching kinds on the audio thread
allocates nothing; a kind switched under a sounding voice is `start`ed there.

- **One instance serves every voice** of its oscillator: size per-voice state for
  `crate::SLOTS` (40) in `prepare`.
- **`render` ADDS** one voice's segment at unit level into stereo buffers. Read pitch from
  `OscFrame::increment` (cycles a sample at the note's frequency — multiply by your own root /
  sample-rate ratio), honour `OscFrame::unison` (each copy's `ratio`, `left`, `right`,
  `position` and `warp` offsets — so your unison behaves as the wavetable's), and read every
  value at `ramp.at(frame.offset + i)` — never accumulate a ramp, or the sound will depend on the
  host's block size.
- **The warps**: apply the two `OscFrame::warps` where they make sense for your kind
  (`crate::warp` is pure functions; `warp::Stage` says where each works); a source-taking warp's
  signal is in `OscFrame::sources` (empty slice = the oscillator's own feedback).
- **Data**: a sample or multisample arrives off the audio thread. **Add your file slots** to
  `SAMPLE_SLOTS` in `devices/wavetable/mod.rs` after the three table slots (`osc1_sample`, … — a
  slot is stored by id, so order is free) and route them in `Wavetable::load_sample` (slots 0–2
  are the oscillators' tables), then hand the data in through `kind_mut(…).as_any_mut()`.
  `SampleData` is `wavelyne_dsp`'s, so a kind reading it lives in `wavelyne-dsp`.
- **Seeds**: draw every random thing from `Start::seed` (per voice, per oscillator, from the
  project's seed) — TASK-665's Verify is a seed re-rendering identically.
- ⛔ **D10 (spectral)**: transients frame by frame by a broadband onset function (spectral flux
  with phase deviation) and phase reset at a transient frame; never peaks classed tonal/transient
  into two streams.
- ⛔ **A kind's own controls reach it through the voice** (added by TASK-664/665; one door
  for every kind): `params::kinds::blocks_of(kind)` names the per-oscillator blocks a kind
  reads, and the voice hands their fields for the kind's oscillator — resolved per voice per
  tick, the matrix included, continuous ones glided across the tick, selectors held — as
  `OscFrame::controls` (read with `frame.control(at, index, fallback)` / `control_now`).
  `OscFrame::held` says the key is still down; `OscFrame::tempo_bpm` is the song's tempo.
  Spectral's block is in `blocks_of` the same way (TASK-666 built its own door, `KindControls`;
  the integration kept this one, so there is one).
- **Built (TASK-664/665)**: `wavelyne_dsp::devices::wavetable::kinds` — `SampleKind` and
  `MultisampleKind` through one player (`kinds::player`), `GranularKind`; installed by the device
  in `Wavetable::new`, fed by `kinds::Kinds` from the `osc1_sample` … slots and `SMPL`.
- **Spectral is built** (TASK-666): `wavelyne_dsp::devices::wavetable::spectral`, installed over
  `osc/spectral.rs`'s placeholder in `Wavetable::new`. Its slots `osc1_spectral` …, its `SPEC`
  section (the drawn masks and the patch's image), its PNG reader (`spectral::read_png`,
  `spectral::with_image` for the app) — reusable for TASK-663's image import.

## The filters — `FilterModel` (TASK-668, built)

`src/filter/mod.rs`: a **model** is a `FilterModel` (one file each); a **type** in the selector is
a model and a mode, one row of `CATALOGUE` (its name, its model and mode, what its Shape does —
`ShapeRole` — and how it answers its response — `Kind`); `TYPE_NAMES` and `TYPES` are made from
it; `MODELS` lists each model's constructor. **111 types in 16 models**: the seeded svf, the
slopes (6–48 dB), the transistor ladder, the diode cascade, the Sallen-Key pair and the
saturating svf (all four on one zero-delay-feedback solver, `filter/network.rs`), pairs and
morphs, combs and flangers, phasers and all-passes, vowel and peak banks, shelves and bells,
sample-and-hold and ring, level-warped low passes, small rooms, a pole-zero section, and the
frequency shifter. Add a model: its file, a constructor at the end of `MODELS`, its types at the
end of `CATALOGUE` (⛔ never between: the selector's index is saved). A model needing
`wavelyne_dsp` goes in the device (`devices/wavetable/filters/`), holds its place here with a
`Wire` (as `MODEL_SHIFT` does), and comes in through `Engine::set_filter_model`.

- `process(voice, &FilterSettings, left, right)` — one voice's segment in place; coefficients
  once a segment (a tick is 32 samples), never smoothed across calls (the block-size test).
- `response_db` is what the face draws (`Engine::filter_response_db`) and the tests measure
  every `Kind::Exact`/`Rings` type against (`filter/tests.rs`, 0.1 dB).
- `FilterSettings`: mode, cutoff (key-tracked, modulated), resonance, drive, mix, rate, **shape**
  (−1 ..= 1), **stereo** (semitones: `cutoff_of(channel)`), **clean** (drive without the clip).
- ⛔ **The morph**: each unit has a second set of every model (`SETS` = 4: unit 1, unit 2,
  their morphs). The morph type filters a copy of the unit's input and the two cross-fade per
  sample (`voice.rs`, the filters loop); a model that starts under a sounding voice is reset.
- `filter/math.rs` holds the shared pieces (prewarp, the TPT stage and one-pole, the
  saturators, the drive, complex arithmetic for responses) — use them, never a second copy.
- The routing (series / parallel, each filter's level, pan and sends) is the mixer's, done.

## Modulation (TASK-669)

`src/modulation/`, built. Sources by stable id (`sources.rs`, its table the map): envelopes 1–4
(1–4), LFOs 1–10 (8–17) and their second axes (128–137), macros (24–31), the note and the player
(32–47: velocity, note, wheels, pressure, MPE, note random, alternate, constant, release velocity,
gate, the voice table's index and two values), the multi-segment envelopes (48–51), random (52–55),
math (56–59), trackers (60–63), the voice's own signals followed (64–70), the keyboard (71–74).
`SOURCE_NAMES`/`SOURCE_IDS` are what a source selector offers (append only). **Adding a source**:
its id in a free id of its family's range; `is_known`, `per_voice` and `bipolar` in `sources.rs`;
its controls in `params/modulation.rs` (appended; read through `envelope(n, env::…)`,
`lfo(n, lfo::…)`, `mseg`, `random`, `math`, `tracker`); its value in the voice's bank
(`modulation/bank.rs`: `Bank::value`, worked out in `Bank::tick` once a tick, and only when
`uses_of` says something reads it). Drawn shapes, paths, the multi-segment envelopes, the
trackers' curves and the voice table are data: `LFOS` / `ENVS` → `ModData` →
`Engine::set_modulation`.

⛔ **Sample-accurate at block edges** (TASK-669's Verify): a voice re-reads modulation every
`TICK` (32) of **its own** samples and ramps between readings. Every source is advanced per sample
by the voice (the envelopes), a **pure function of time** (the LFOs — chaotic ones read from loops
integrated once, `chaos.rs` — the multi-segment envelopes, the random kinds), or kept per voice
from tick to tick (slews, lags, glides, sample-and-holds). Never compute anything from the host's
block boundaries — `engine/modulation_tests.rs`' `every_source_is_the_same_at_every_block_size`,
`engine/tests.rs`' `modulation_is_the_same_at_every_block_size` and `wavelyne_dsp`'s
`instruments_hold_their_shape` hold it to a part in a billion.

The matrix (`matrix.rs`): 64 slots, source → destination (a modulatable control's index), amount,
curve, aux, bipolar; each slot's `Shaping` beside it (unipolar, rectify, quantize, rise and fall,
aux curve and invert, bypass, lock) so a `Slot` literal written before it still compiles.
Destinations resolve per voice per tick; the macros are destinations too (a source reads a macro as
last tick resolved it). Drag-and-drop's data model is the matrix's pure functions (`assign`,
`routes_to`, `remove`, `moved`, `with_slot`, `swap_sources`, `baked`, `keep_locked`, `sorted`).
⚠ Global controls (voice mode, oversampling, output level, bus levels) are `.fixed()`: the matrix
moves only per-voice controls.

## The note stage — `NoteStage` (TASK-670)

`src/note_stage.rs`. The engine hands each block's events (`event::TimedEvent`) to the stage and
plays what it writes (`EventBuffer`, bounded; say when it overflows). The transport (tempo, the
block's start beat, rolling, the seed) and the whole control table come with each call, so
patterns land on the song's grid. A stage holding notes past a block keeps them itself, and lets
every one up on `NoteEvent::AllOff`.

✅ **Built (TASK-670):** the engine's own stage is `note_stage::NoteSequencer` — the keyboard
(`keyboard.rs`: transpose, scale snap, key switch), the clip sequencer (`clips.rs`) and the
arpeggiator (`arp.rs`) in a row, on one beat clock locked to the transport (`clock.rs`). At its
defaults it is exactly a wire. Its controls are the `Sequencing` block; its banks arrive through
`ARPS` / `CLIP` in `Wavetable::load_state` (`note_stage_mut().as_any_mut()` → `NoteSequencer`).

## Tuning (TASK-672)

`src/tuning.rs`: `Tuning::note_target(note)` is where a struck note's glide aims and
`Tuning::hz_of(position)` turns a voice's position into hertz — read every pitch through these two
(`pitch_of` and `hz` stay for the arithmetic). A Scala scale and KBM map (`tuning::scala`, parsed
safely) become a table with `Tuning::from_scale`, kept against 440 Hz; `Engine::set_tuning` stores
it and the *Tuning* and *Concert Pitch* controls apply it (equal, at the note, or after
modulation). `Tuning::steps` is an oscillator's "Scale Steps" pitch mode.

✅ **Built (TASK-672):** `TUNE` (the parsed scale and map), `LAYR` (the layers' names), the
`Tuning` block (keyboard, tuning, bend smoothing, the two layers and each source's layer), and
`layers.rs` (a voice's `mask` of sounding sources, set at its note; each source's layer transpose
and level read once a tick). MPE per-note bend, pressure and timbre reach each voice
(`NoteEvent::Bend`/`Pressure`/`Timbre`, sources 37–39); the bend is smoothed by *Bend Smoothing*.

## The effects rack — `EffectChain` (TASK-671)

`src/mixer.rs`: three chains — `Bus::Master`, `Bus::Bus1`, `Bus::Bus2` — each `EmptyChain`
until installed. Bus 1 returns to the master or into bus 2 (`bus1_route`), bus 2 to the master,
the master through its own chain. ⛔ **Never a second set**: host Wavelyne's own devices, built
through `wavelyne_dsp::registry::build` (the one door), so a hosted device is bit-identical to
the same device on a track. Their controls and data go in `FXRK`, never in the parameter table.
⚠ **Latency**: the device declares `Engine::latency()` — the master chain's, plus both buses'
when either is late: `mixer::Alignment` delays every path so they arrive together (sized by
`Engine::set_chain`; a chain whose latency moves is installed again, never changed in place).

**Built (TASK-671)**: the data is `state::rack` (`Rack` → three `Chain`s → `Module`s: a kind, on,
controls by position, a hosted device's own data, modulation `Route`s from the macros, the mod
wheel or pressure, and a splitter's bands one level deep; `Chain::encode`/`Module::encode` are a
rack's and a module's own blobs for copy, paste and presets). The device side is
`wavelyne_dsp::devices::wavetable::rack`: `RackChain` (an `EffectChain`), `units` (which roster
devices a rack hosts — `hostable`, `controls_of` — and the rack's own four: `rack.split`,
`rack.convolver`, `rack.shifter`, `rack.filter`), built off the audio thread in `load_state` and
handed the synth's own `Context`, macros, wheels and note-ons each block. The shared DSP it adds
is `wavelyne_dsp::convolve` (zero-latency partitioned convolution, impulses made in code) and
`wavelyne_dsp::freqshift` (one shifter: the rack's unit and TASK-668's shifting filter types).
⚠ `rack.filter` builds its model through `devices::wavetable::filters::model` — the engine's
`filter::MODELS`, and the device side's own where it installs one (`Engine::set_filter_model`): a
new device-side model is added there too.

## Tables (TASK-663, TASK-673)

`src/table/`: a `Wavetable` is up to 256 frames of 2,048 samples, kept as ten mip levels at
sixteen samples a harmonic (min 256) and read with a four-point Lagrange — under −90 dB of
aliasing at 48 kHz across the keyboard (`a_saw_keeps_its_aliases_under_minus_ninety_db…`, worst
−96.2 dB). Build one from each frame's harmonics (`table::build`) or a file's samples
(`table::from_samples`), off the audio thread, through `Fourier` (the device's `tables::Fft`).

- **Factory tables** (`table/factory.rs`): written in code; TASK-673 appends to `NAMES` (the
  selector's "From File" is index 0, so the list grows at its end for ever) and adds its
  recipes. The device builds them once per process (`devices::wavetable::tables::factory`).
- **The editor** (TASK-663, built): `table::edit` — the table being edited (`edit::Frames`,
  32-bit floats, keyframes marked) and every operation as a pure function: `draw` (points and
  curves, grid tools, nudge, mirror), `formula` (⛔ a bounded math expression, never a script),
  `spectrum` (each harmonic's magnitude and phase), `morph` (five ways between keyframes),
  `process` (one frame or the table), `import` (pitch-detected cycles, resynthesis, a spectral
  split, any frame size resampled, a single cycle), `image`, and `wav` (the export, and a
  file's frame-size marker). The device's `tables::editor::TableEditor` runs them as
  serialisable `Command`s for the face, with undo; `tables::import` brings decoded audio in
  with `wavelyne-studio`'s YIN. A finished table is a file in the project (`export_wav`, then
  loaded through the oscillator's slot — built by the same path, so it plays to the bit as
  edited), never samples in the blob; its recipe (formula, drawing, keyframes, morph) is `TBLS`
  (`state::Recipe`), for the editor to open it again.

## What every builder keeps green

`cargo test -p wavelyne-wavetable`; `wavelyne-dsp`'s `the_gate_suite`,
`instruments_hold_their_shape`, `every_label_has_a_key`, `the_clean_room`;
`wavelyne-audio`'s `audio_thread` (`wavelyne_wavetable_allocates_nothing_at_full_polyphony` —
extend it over your own path); `the_wavetable_within_its_budget` (in the ALONE list).

## Speed, in every per-sample path

- ⛔ **No `f64::mul_add`, `floor`, `fract`, `trunc` or `rem_euclid` per sample.** The workspace
  builds for baseline x86-64, where each is a call into the C runtime: taking them out of the read
  path halved the oscillators' cost. Write `a * b + c`; `warp::floor` / `warp::fraction` truncate.
- Read a table through `Wavetable::view` once a segment (`View::read` per sample), not
  `Wavetable::read` per sample; many copies of one oscillator, four at once (`table::read4`, as
  the wavetable kind's plain path does). ⛔ The read is single precision (`table::lagrange4`) on
  the table's own `f32` samples, and its whole part comes from rounding against 1.5·2⁵² and the
  level's power-of-two mask (`table::split`) — no float-to-integer cast, which on baseline x86-64
  is a saturating dozen instructions (TASK-675: 14 → 6 ns a copy on a P-core).
- The bench (`the_wavetable_within_its_budget`) holds TASK-675's shape **with the rack** (8 voices ×
  3 × 16 copies, both filters, the factory library's master rack) under half a 128-frame block,
  no block over it: 26–30 % on a P-core, 53 % on a loaded E-core (TASK-675, 2026-11-15; 41–44 %
  and 63 % before). ⚠ The devices' quarter is not met yet: the rack's own devices take 11–13 %
  (P-core) at their defaults, and the reads the rest; see the bench's note for what is next.

## Left open by the core (for the builders and the face)

- **Offline renders at the highest quality** (Serum's render override): `Context` does not say a
  block is offline; wire it when the host carries that.
- **Pitch modes**: Semitones, Harmonics and Scale Steps (TASK-672) are built; Ratio appends to
  `PITCH_MODES`.
- **Sync's smoothness** is two warps (Hard Sync, Soft Sync), not a continuous control.
- **Curve Map**: built (TASK-674). Each oscillator's two warp slots may hold a drawn curve (`ENVS`
  tags 9–14, `Envelopes::warp_curves`), turned off the audio thread into a fixed 257-point table
  (`warp::CurveTable`, in `ModData`) and handed to every kind through `OscFrame::curves`; the
  amplitude stage reads it through `warp::amplitude_drawn`. Nothing drawn is the fixed S-curve,
  bit for bit. The face draws it over the engine's own transfer (`face::warp_curve_line`).
- **The noise** plays six colours made in code; a wavetable frame sent to it is TASK-663's.
- **Per-voice variation** (random pan, detune, cutoff, envelope times per voice): built by
  TASK-669 (`voice_*_variation`, each voice's seeded draws in its bank).
