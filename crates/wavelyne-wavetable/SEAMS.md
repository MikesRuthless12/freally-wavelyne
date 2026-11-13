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
runs per voice inside the engine where no device-level one reaches: the SVF placeholder, the
half-band decimator (D9), and a SplitMix64 for seeded draws.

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
| `Filters` | `params/filter.rs` | **TASK-668** | 2 × 7, seeded |
| `Modulation` | `params/modulation.rs` | **TASK-669** | 246: 4 envelopes, 10 LFOs, 8 macros, 4 multi-segment envelopes, 4 random, 4 math, 4 trackers, scales and variation |
| `Sample` | `params/kinds.rs` | **TASK-664** | empty |
| `Granular` | `params/kinds.rs` | **TASK-665** | empty |
| `Spectral` | `params/kinds.rs` | **TASK-666** | empty |
| `Editor` | `params/kinds.rs` | **TASK-663** | empty |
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
id. Live readings: `devices::wavetable::reading` (slot 0: voices sounding).

## The state blob

`src/state/`. One versioned blob through `StockDevice::load_state`:
`"OSWT" version:u16 count:u16` then `tag:[u8;4] length:u32 payload` per section. ⛔ **Untrusted**:
it is read whole or refused, and the device keeps what it had. ⛔ **At most 64 KiB in all** (the
project's `MAX_DEVICE_STATE`) — **never a table's or a sample's samples**: those come through a
file slot (below).

| tag | type | file | owner |
|---|---|---|---|
| `MTRX` | `Matrix` | `modulation/matrix.rs` | core; TASK-669 grows it |
| `TBLS` | `Tables` | `state/sections/tables.rs` | TASK-663 |
| `LFOS` | `Lfos` | `state/sections/lfos.rs` | TASK-669 |
| `ENVS` | `Envelopes` | `state/sections/envelopes.rs` | TASK-669 |
| `SMPL` | `SampleZones` | `state/sections/sample.rs` | TASK-664 |
| `GRAN` | `Granular` | `state/sections/granular.rs` | TASK-665 |
| `SPEC` | `Spectral` | `state/sections/spectral.rs` | TASK-666 |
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

## The filters — `FilterModel` (TASK-668)

`src/filter/mod.rs`: a **model** is a `FilterModel` (one file each, `filter/svf.rs` is the seed);
a **type** in the selector is a model and a mode (`TYPES`, named by `TYPE_NAMES`); `MODELS` lists
each model's constructor. Add a model: its file, a constructor at the end of `MODELS`, its types
at the end of `TYPE_NAMES`/`TYPES` (⛔ never between: the selector's index is saved). A model
needing `wavelyne_dsp` goes in the device and comes in through `Engine::set_filter_model`.

- `process(voice, &FilterSettings, left, right)` — one voice's segment in place; coefficients
  once a segment are fine (a tick is 32 samples).
- `response_db` is what the face draws and your Verify measures against.
- `FilterSettings` carries mode, cutoff (key-tracked and modulated), resonance, drive, mix,
  rate. Add the type-dependent control, the stereo offset, the morph there and in
  `params/filter.rs` (your block), and fill them in `Voice::tick` (`voice.rs`, the filters loop).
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
block's start beat, rolling, the seed) comes with each call, so patterns land on the song's grid.
Install with `Engine::set_note_stage`; patterns arrive through `ARPS` / `CLIP`. A stage holding
notes past a block keeps them itself, and lets every one up on `NoteEvent::AllOff`.

## Tuning (TASK-672)

`src/tuning.rs`: `Tuning::pitch_of(note)` is the one function from a note to a pitch position
(equal-tempered semitones, A4 = 69); `Tuning::from_table(&[f64; 128], concert)` makes one from
each note's frequency — what a Scala scale on a KBM map becomes. Read the files from `TUNE`,
install with `Engine::set_tuning`. Bends and glides stay equal-tempered on top. The layers (two
sound layers, split or stacked) are `LAYR` and your block; MPE per-note bend, pressure and timbre
already reach each voice (`NoteEvent::Bend`/`Pressure`/`Timbre`, sources 37–39).

## The effects rack — `EffectChain` (TASK-671)

`src/mixer.rs`: three chains — `Bus::Master`, `Bus::Bus1`, `Bus::Bus2` — each `EmptyChain`
until installed. Bus 1 returns to the master or into bus 2 (`bus1_route`), bus 2 to the master,
the master through its own chain. ⛔ **Never a second set**: host Wavelyne's own devices, built
through `wavelyne_dsp::registry::build` (the one door), so a hosted device is bit-identical to
the same device on a track. Their controls and data go in `FXRK`, never in the parameter table.
⚠ **Latency**: the device declares `Engine::latency()` (the master chain's); a bus chain with
latency must be aligned against the dry path inside the synth, or it combs.

## Tables (TASK-663, TASK-673)

`src/table/`: a `Wavetable` is up to 256 frames of 2,048 samples, kept as ten mip levels at
sixteen samples a harmonic (min 256) and read with a four-point Lagrange — under −90 dB of
aliasing at 48 kHz across the keyboard (`a_saw_keeps_its_aliases_under_minus_ninety_db…`, worst
−96.2 dB). Build one from each frame's harmonics (`table::build`) or a file's samples
(`table::from_samples`), off the audio thread, through `Fourier` (the device's `tables::Fft`).

- **Factory tables** (`table/factory.rs`): written in code; TASK-673 appends to `NAMES` (the
  selector's "From File" is index 0, so the list grows at its end for ever) and adds its
  recipes. The device builds them once per process (`devices::wavetable::tables::factory`).
- **The editor** (TASK-663): a drawn, formula-filled or imported table is a file in the
  project (exported, then loaded through the oscillator's slot), never samples in the blob; its
  recipe (formula text, harmonic edits) can go in `TBLS`.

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
  `Wavetable::read` per sample.
- The bench (`the_wavetable_within_its_budget`, TASK-675's shape: 8 voices × 3 × 16 copies, both
  filters) measured 38 % of a 128-frame block on the owner's shared E-cores; it states half the
  block as its line for now. TASK-675 brings the whole synth to the PRD's line — the four-point
  read across copies (four at once) is where that speed is.

## Left open by the core (for the builders and the face)

- **Offline renders at the highest quality** (Serum's render override): `Context` does not say a
  block is offline; wire it when the host carries that.
- **Pitch modes**: Semitones and Harmonics are built; Ratio and Scale Step append to
  `PITCH_MODES` (Scale Step needs TASK-672's scale).
- **Sync's smoothness** is two warps (Hard Sync, Soft Sync), not a continuous control.
- **Curve Map** is a fixed S-curve until TASK-663/669 give it a drawn curve (`TBLS` or `LFOS`).
- **The noise** plays six colours made in code; a wavetable frame sent to it is TASK-663's.
- **Per-voice variation** (random pan, detune, cutoff, envelope times per voice): built by
  TASK-669 (`voice_*_variation`, each voice's seeded draws in its bank).
