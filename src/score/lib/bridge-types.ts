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

import type { Arrangement, Grade, HandPlan, MatchReport, SectionKind } from '../../bindings/score';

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
