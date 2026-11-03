/**
 * ⛔ **The bridge's replies, as Handscore's page reads them** — the commands
 * Phase M2 answers (TASK-351). Each later phase brings its own replies with
 * its view.
 *
 * ⛔ **Hand-mirrored, and pinned on the Rust side**:
 * `crates/wavelyne-app/tests/the_score_bridge_answers.rs` (and, for
 * `song_craft`, `the_score_bridge_grades.rs`) reads this file and
 * holds every interface's fields to what `crates/wavelyne-app/src/score/`
 * actually sends, so renaming one side without the other fails `cargo test`
 * rather than leaving a control bound to `undefined` (Handscore's
 * `wire_names.rs`, carried). The song's own types come from
 * `src/bindings/score.ts`, which ts-rs writes.
 */

import type {
  Arrangement,
  FretEvent,
  FrettedSpec,
  Grade,
  HandPlan,
  InstrumentId,
  KitPlan,
  MatchReport,
  PartKind,
  PlayedNote,
  Scale,
  SectionKind,
  StrokeEvent,
  View,
} from '../../bindings/score';
import type { LyricTrack } from '../../bindings/LyricTrack';
import type { Marker } from '../../bindings/Marker';
import type { TempoMark } from '../../bindings/TempoMark';
import type { TimeSigMark } from '../../bindings/TimeSigMark';

/**
 * The build's own facts (`app_info`).
 *
 * ⚠ Four of Handscore's nine fields: its style dataset and edition were
 * generation's, its session refusals a host's, and its shared tag is
 * Wavelyne's own *About*. See `score/app_info.rs`.
 */
export interface AppInfo {
  product: string;
  version: string;
  build: 'debug' | 'release';
  /** ⛔ Always `standalone`: Wavelyne is the DAW, never inside one. */
  surface: 'plugin' | 'standalone';
}

/**
 * ⛔ **Where Wavelyne's transport is** (`transport_get`, TASK-366): one clock,
 * the engine's. Handscore's own clock did not come in.
 *
 * ⚠ The position, and whether it moves, ride Wavelyne's meter snapshot every
 * frame as well — `state/transport.ts` takes them from there and asks this only
 * for what the snapshot does not carry.
 */
export interface TransportState {
  /** The music is moving: playing, counting in or recording. */
  playing: boolean;
  /**
   * ⛔ The playhead in ticks at **PPQ 960** — Handscore's resolution and
   * Wavelyne's — with Wavelyne's subticks as the fraction.
   */
  tick: number;
  /** The tempo at the playhead, off the project's tempo map. */
  bpm: number;
  /**
   * ⛔ Where the loop the transport is wrapping at starts, in ticks. Handscore's
   * loop always began at 0; Wavelyne's brace can begin anywhere.
   */
  loopStart: number;
  /** Its length in ticks; `0` when the transport is not looping. */
  loopTicks: number;
  /** The project's serial, as `arrangement_get`'s id: a new one, a new song. */
  arrangementId: string;
}

/**
 * The song on stage (`arrangement_get`): the project's first four MIDI tracks
 * as Handscore's parts (`score/stage.rs` writes the mapping down).
 *
 * ⚠ `handPlan` is `null` until the stage plans the hands (Phase M3), and
 * `match` until the intake checks a melody (TASK-362).
 */
export interface Loaded {
  arrangement: Arrangement;
  handPlan: HandPlan | null;
  match: MatchReport | null;
}

/** `arrangement_get` when no MIDI track holds a note the stage could play. */
export interface NothingLoaded {
  arrangement: null;
  handPlan: null;
  match: null;
}

/**
 * ⛔ **What stands for the followed track** (`stage_get`'s `stand`, TASK-372) — the bridge's one
 * decision (`score/stage.rs`' `stand_of`), spelt as `src/stage/input.ts`' `StageInstrument`
 * spells it: a piano or a guitar or a bass for a melodic track — the one its instrument is, or the
 * one the stage's header chose (TASK-373, TASK-374, TASK-375) — and for a drum track the 16-pad
 * controller (the drum machine's) or the kit (any other), or the one the header chose (TASK-376).
 * ⚠ `piano` is the stage's own name for a piano (`pianos/ids.ts`' `PIANOS`), checked where it is
 * read (`stage/follow.ts`' `instrumentFor`).
 */
export type StageStand =
  | { kind: 'piano'; piano: string }
  | {
      kind: 'guitar';
      /**
       * ⛔ The card `Stage.setGuitar` stands (Handscore's `instruments_list` card, the three
       * fields the stage reads): `asset` the instrument (`muted`, `distortion`), `model` its neck
       * (`electric`, `rock`, `pluckBass5`) and `fretted` the neck it is played on.
       */
      card: { asset: string; model: string; fretted: FrettedSpec };
      /** What it plays the track as: a guitar's Chords, Melody or Counter, a bass's Bass. */
      plays: PartKind;
      /** Its strings: a guitar's 6, a bass's 4 — or 5, the bass guitars' choice. */
      strings: number;
    }
  /**
   * ⛔ The pad controller (TASK-376): `notes` the layout the fingers were planned on, the note each
   * of the sixteen pads plays from the bottom-left — what each pad is coloured by and plays.
   */
  | { kind: 'pads'; notes: number[] }
  /** The studio kit, mirrored for a left-handed drummer as its plan was made (TASK-376). */
  | { kind: 'kit'; leftHanded: boolean };

/** ⛔ The song the stage plays for one MIDI track (`stage_get`, TASK-372). */
export interface StageSongAnswer {
  /** The track alone: one part (a melodic track), or the drums and no part (a kit). */
  arrangement: Arrangement;
  /** The hands' plan for it: the keyboard's, the fretted planner's (`frets`, `strokes`), or the
   * kit's (`handPlan.kit`). */
  handPlan: HandPlan;
  stand: StageStand;
}

/**
 * ⛔⛔ **`stage_get { trackId, known?, instrument?, plays?, strings?, leftHanded?, padLayout?,
 * padFingers? }`'s answer** (TASK-372, `score/stage.rs`' `follow`). The header's choices:
 * `instrument`, one of the stage's thirteen by its asset id (TASK-373 to TASK-375), or `pads` or
 * `kit` for a drum track (TASK-376); `plays`, a guitar's Chords, Melody or Counter (TASK-374);
 * `strings`, a bass guitar's 4 or 5 (TASK-375); `leftHanded`, a left-handed drummer at the kit
 * (TASK-376); `padLayout` and `padFingers`, the pad controller as Settings ▸ MIDI keeps it
 * (TASK-380C).
 *
 * - `revision` names the song: the same revision, the same song. `null`: the track is not a MIDI
 *   track (audio, a group, gone) — nothing to follow.
 * - `song` is `null` too when `revision` is the `known` one the page sent: it holds that song
 *   already, so nothing was planned or sent again.
 * - ⛔ `tooMany` (R1-5, the M3 review): the track has more notes than the stage plays — `notes` of
 *   them, past the `most` it plays (Handscore's bounds: 4,096 a part, 200,000 a kit's hits) — so
 *   nothing was planned, under the session's lock, and `song` is `null`. Named by `revision` like
 *   any song: asked again unchanged, it is answered by name.
 */
export interface StageAnswer {
  revision: string | null;
  song: StageSongAnswer | null;
  tooMany?: StageTooMany;
}

/** ⛔ How far past the stage's bound a followed track is (`StageAnswer.tooMany`, R1-5). */
export interface StageTooMany {
  /** The notes the track plays (a kit's hits). */
  notes: number;
  /** The most the stage plays of a track like it. */
  most: number;
}

/**
 * ⛔ **An instrument's card, as Handscore's `instruments_list` sent it** —
 * Phase M3, TASK-371: the stage reads a card's `asset`, `model` and `fretted`
 * to stand a guitar (`src/stage/Stage.ts`' `setGuitar`). ▶ Carried as-is from
 * Freally Handscore's `src/lib/bridge-types.ts` at `7949472`.
 *
 * ⚠ **Nothing sends it whole.** Wavelyne's bridge answers no `instruments_list`:
 * the stage's guitars and basses (TASK-374, TASK-375) come as `stage_get`'s
 * `stand.card` — the three fields the stage reads — and the stage's tests
 * build whole cards from Handscore's mock records.
 */
export interface InstrumentInfo {
  id: InstrumentId;
  /** Its thumbnail and card ("grand", "nylon", "muted"): `core::instruments::asset`. */
  asset: string;
  /** Its stage model (`public/models/<model>.glb`): the muted guitar is the electric's, a bass
   * guitar on five strings the 5-string's (`pluckBass5`). */
  model: string;
  /** MIDI Master's own name: "Grand Piano", "Nylon Guitar". */
  name: string;
  /** "pianos" | "guitars" | "basses" (later families append). */
  family: string;
  libraryInstrument: string;
  /** Its camera shots, in the order V steps through them (`InstrumentSpec::shots`). */
  shots: View[];
  /** Its lowest and highest pitch. */
  range: [number, number];
  /** A guitar's neck; `null` for a keyboard. */
  fretted: FrettedSpec | null;
  /** The parts it can be asked to play (PRD FR-063): a piano every part, a guitar one of these,
   * a bass the Bass. */
  plays: PartKind[];
  /** The strings it can be chosen with (owner instruction 124): `[4, 5]` for a bass guitar,
   * none for anything else. */
  strings: number[];
  current: boolean;
}

/**
 * ⛔ **Why an arrangement has no grade** (`song_craft`): no MIDI note, no
 * marker opening a section, a section past a clip's 128 bars, or a song past
 * what the stage reads.
 */
export type Ungraded = 'noNotes' | 'noSections' | 'longSection' | 'tooBig';

/** One section the markers open, as the grade read it. */
export interface CraftSection {
  /** Its marker's name. */
  name: string;
  /** ⚠ For a name the grade does not know (`known` false), the kind it counts as. */
  kind: SectionKind;
  known: boolean;
  /** From 0. */
  firstBar: number;
  bars: number;
  /** 1 to 5 against the song's other sections; `null` before it is measured. */
  energy: number | null;
}

/** One part of the grade, and the track it was read from. */
export interface CraftPart {
  part: 'chords' | 'melody' | 'counter' | 'bass' | 'drums';
  track: string;
}

/** ⛔ Where the big drop goes — a suggestion, never applied. */
export interface CraftDrop {
  /** The section, by its place in `sections`. */
  section: number;
  /** It is named *Drop* already. */
  named: boolean;
  /** The energy of the section before it, if there is one. */
  from: number | null;
  to: number;
  /** The drums and the bass, where the song has them and this section does not. */
  bringIn: ('drums' | 'bass')[];
  /** The melody, where it plays in this section. */
  takeOut: 'melody'[];
}

/** ⛔ A beat of silence before a chorus: already there, or where it would go. */
export interface CraftDropOut {
  /** The chorus, by its place in `sections`. */
  before: number;
  /** The bar that beat ends, from 0: the last of the section before. */
  bar: number;
  present: boolean;
}

/**
 * ⛔⛔ **The hit-readiness grade of the arrangement** (`song_craft`, TASK-364):
 * read from its markers, its MIDI tracks and its lyric sheet
 * (`crates/wavelyne-app/src/score/grade.rs` writes the rules down). ⛔ An
 * analysis, never a generation, and never a chance.
 */
export interface SongCraft {
  /** The grade, or `null` with `ungraded` saying why. */
  grade: Grade | null;
  ungraded: Ungraded | null;
  /** The section past 128 bars, by name, when that is why. */
  long: string | null;
  /** The bars before the first marker, which nothing grades. */
  before: number;
  sections: CraftSection[];
  parts: CraftPart[];
  /** The track whose lyric sheet the words came from. */
  words: string | null;
  /** The song's title: the project's name. */
  title: string | null;
  drop: CraftDrop | null;
  dropOuts: CraftDropOut[];
  /** Whether a part sits out a section between two it plays in. */
  sitsOut: boolean | null;
}

/**
 * ⛔⛔ **`sheets_get { trackIds?, known?, songKnown? }`'s answer** — Phase M4, TASK-391/392
 * (`crates/wavelyne-app/src/score/sheets.rs` writes the rules down). Any MIDI track as its sheet
 * reads it, and the song's maps once.
 *
 * - `song.maps` is `null` when `songKnown` was its `revision` already: the page holds them.
 * - Each of `tracks` is one asked for (absent `trackIds`: every MIDI track, in the arrangement's
 *   order). Its `sheet` is `null` when `known` named its `revision` (the page holds it), when it
 *   is past the stage's bound (`tooMany`, R1-5), and — `revision` `null` too — when the id names
 *   no MIDI track of the project.
 */
export interface SheetsAnswer {
  song: SheetsSong;
  tracks: TrackSheetAnswer[];
  /**
   * ⛔ A cheap fingerprint of everything a sheet is made from (the clip revision, every MIDI
   * track's id, stand, name, drum map and lyrics, the maps, the scope). Sent back as `stampKnown`,
   * an unchanged project answers each known track by name alone, no notes read (M4's `/simplify`,
   * EFF#1).
   */
  stamp: string;
}

/** The song's maps and their revision (`SheetsAnswer.song`). */
export interface SheetsSong {
  revision: string;
  maps: SongMaps | null;
}

/**
 * ⛔ **The song's maps, whole**: the tempo map, the time-signature map and the key map wherever
 * they change, the markers (the arrangement's sections: `grade.rs`' rule 2), and the title.
 * ⚠ The key map is the project's one scale at tick 0 until the project holds key changes.
 */
export interface SongMaps {
  /** Ticks a quarter note: 960, the stage's and the sheets'. */
  ppq: number;
  /** The project's name: the sheets' title. */
  title: string;
  tempos: TempoMark[];
  metres: TimeSigMark[];
  keys: KeyMark[];
  markers: Marker[];
}

/** A key in force from `tick`: its root's pitch class (0 = C) and its scale, the engine's name. */
export interface KeyMark {
  tick: number;
  root: number;
  scale: Scale;
}

/** One track's answer (`SheetsAnswer.tracks`). */
export interface TrackSheetAnswer {
  trackId: string;
  revision: string | null;
  sheet: TrackSheet | null;
  tooMany?: StageTooMany;
}

/**
 * ⛔ **One MIDI track as its sheet reads it** (`sheets_get`): its notes where its clips play them,
 * numbered from 0 as `stage_get` numbers them; what it is by the stage's own rule (`keys`, a
 * fretted `guitar` or `bass`, or the `drums`); a fretted track's plan — the stage's own, so the
 * TAB is the stage's — and a drum track's kit plan (its sticking); the chords it strikes, named
 * for the key; and its words, the Lyric Lane's.
 */
export interface TrackSheet {
  name: string;
  family: 'keys' | 'guitar' | 'bass' | 'drums';
  /** The part it is played as (a guitar's Chords, Melody or Counter, a bass's Bass, a piano's
   * Melody); `null` for the drums. */
  plays: PartKind | null;
  /** A guitar's 6, a bass guitar's 4 (or 5); 0 for keys and drums. */
  strings: number;
  notes: PlayedNote[];
  /** A guitar's or a bass's neck (its `tuning` the TAB's lines); `null` for the rest. */
  fretted: FrettedSpec | null;
  /** The fretting plan, a string and a fret a note; empty but for a guitar or a bass. */
  frets: FretEvent[];
  strokes: StrokeEvent[];
  /** The kit's plan — each hit's limb and stroke — for the drums; `null` for the rest. */
  kit: KitPlan | null;
  /** The chords it strikes, each `[tick, name]`, the same chord again left out. */
  symbols: [number, string][];
  /** Its words: the Lyric Lane's newest sheet linked to it (`Project::lyrics_for`, what the lane
   * draws); `null` with none. */
  lyrics: LyricTrack | null;
}
