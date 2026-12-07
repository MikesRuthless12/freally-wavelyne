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
  Chart,
  Clocks,
  FretEvent,
  FrettedSpec,
  Grade,
  HandPlan,
  Hands,
  InstrumentId,
  KitPlan,
  ListenKind,
  MatchReport,
  OpenString,
  PartKind,
  Place,
  PlayedNote,
  ReadAloud,
  Scale,
  SectionKind,
  SongDoc,
  Strings,
  StrokeEvent,
  Summary,
  Tool,
  View,
} from '../../bindings/score';
import type { BridgeError } from './ipc';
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
  /** ⛔ A touched family's instrument (Phase M14.2, TASK-950): its model and its family. */
  | { kind: 'touch'; model: string; family: string }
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
  /** ⛔⛔ Its notes as `[tick, pitch, tag]`: the tags the engine plays them under — what the
   * stand underlines and turns on (step 4). */
  tags?: [number, number, number][];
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
  /** ⛔⛔ Each of its notes as `[tick, pitch, tag]`: the tag the engine plays it under — what the
   * reader underlines when the engine says it is playing it (step 4; never a tick's lookup). Absent
   * on a sheet the page builds itself (the desk's), which the engine does not play. */
  tags?: [number, number, number][];
}

/*
 * ⛔⛔ **THE LESSONS' REPLIES** — Phase M5, TASK-401 to TASK-408 (the page's half).
 *
 * ▶ Carried from Freally Handscore's `src/lib/bridge-types.ts` at `7949472`, **field for field**:
 * the bridge's `lessons_*`, `listen_*`, `classics_list`/`classic_load`, `fixtures_list`/
 * `fixture_load` and `song_version*` answers, which Wavelyne's bridge gives in Handscore's shapes
 * (`crates/wavelyne-app/src/score/`). ⚠ `Loaded` above is Wavelyne's (its plan and match may be
 * `null`), so `Told` extends that one. ⚠ Handscore's lesson-side `SongCraft` did not come: the
 * `song_craft` command is the hit-readiness grade here (TASK-364, `SongCraft` above), and the
 * lyric lane's checks are Wavelyne's own (`lyrics_craft`).
 */

/** One of the passages the hands play (`fixtures_list`). */
export interface FixtureInfo {
  id: string;
  /** Its English name; the catalogs name it by `id`. */
  name: string;
  /** Its length, and its notes as `[start, length, pitch]` (ticks) — what its card draws. */
  loopTicks: number;
  notes: [number, number, number][];
  /** It is the song on stage. */
  current: boolean;
}

/** One of the public-domain classics to learn (`classics_list`; Handscore's PRD FR-037). */
export interface ClassicInfo {
  id: string;
  title: string;
  /** The composer or "Traditional", with the first publication. */
  credit: string;
  /** The year the tune was first published. */
  year: number;
  parts: PartKind[];
  bars: number;
  bpm: number;
  /** Its length, and its notes as `[start, length, pitch]` (ticks) — what its card draws. */
  loopTicks: number;
  notes: [number, number, number][];
  /** It is the song on stage. */
  current: boolean;
}

/** How a song came on stage: made again, the same one changed, a project reopened — `null` when only asked for. */
export type Staged = 'new' | 'changed' | 'reopened' | null;

/** What the bridge tells the page with every lesson song: each part's rack, whether an edit can be taken back or done again, and how it came. */
export interface Told extends Loaded {
  /** Each part's rack — and the drums'. */
  racks: Partial<Record<PartKind | 'drums', { slot: number; dreams: number }>>;
  undo: boolean;
  redo: boolean;
  staged: Staged;
}

/**
 * ⛔⛔ **`classic_load` / `fixture_load`'s answer** (TASK-408) — `open_song` in
 * `crates/wavelyne-app/src/score/lessons/classics.rs`, field for field. ⚠ Wavelyne's, NOT
 * Handscore's: Handscore answered a bare `Told`, and a page that took this answer for one handed
 * the wrapper to `useSong.setLoaded` — `.arrangement` undefined, a throw, and nothing after the
 * load ran (the closeout's release-window probe, 425.5b).
 */
export interface SongOpened {
  /**
   * The stage's reading of the track it follows — the melody's, else the first it made — with the
   * melody check as its `match`; `null` when it made no track. ⚠ Its `arrangement` is `null` when
   * the stage reads nothing on that track (`stage_get`'s `song: null`).
   */
  loaded:
    | (Omit<Told, 'arrangement'> & {
        arrangement: Arrangement | null;
        trackId: string;
        /** What the stage stands for it (`stage_get`'s `instrument`); `null`, the track's own. */
        stand: string | null;
        revision: string | null;
      })
    | null;
  /** ⛔ The melody check: `locked` names each part that may not leave Wavelyne (FR-118). */
  match: MatchReport;
  /** The tracks it made, in the project's order. */
  tracks: { id: string; name: string }[];
  /** Whether it went into the lesson's scratch project (a lesson open) or the producer's own. */
  asLesson: boolean;
}

/** A course on the picker (Handscore's PRD FR-122): the course it follows, its Days, how many passed. */
export interface CourseCard {
  id: string;
  after: [string, number] | null;
  days: number;
  passed: number;
  /** What it listens for with Listen on (FR-164); `null`: it does not listen. */
  listens?: ListenKind | null;
}

/** The course map (`lessons_enter`, `lessons_course`; FR-095, FR-100, FR-122). */
export interface CourseView {
  /** The course this map is of. */
  course: string;
  courses: CourseCard[];
  sections: { id: string; first: number; last: number }[];
  days: { day: number; title: string; minutes: number; review: boolean; checkpoint: boolean }[];
  passed: number[];
  place: Place | null;
  /** The place's step text, for Continue's few words. */
  placeText: string;
  clocks: Clocks;
  readAloud: ReadAloud;
  /** Listen switched on for this course on this computer (FR-164). */
  listen?: boolean;
  /**
   * ⛔ Wavelyne's: the lesson bar's Monitor switch kept for this course on this computer — off by
   * default (TASK-400's answer).
   */
  monitor?: boolean;
}

/** What a making step starts from, or the song a chart step charts (FR-126, FR-127). */
export interface StartView {
  style: string;
  seed: string;
  song: boolean;
  bars: number | null;
}

/** One step of a Day (`lessons_day`). */
export interface StepView {
  kind:
    | 'read'
    | 'watch'
    | 'try'
    | 'timed'
    | 'perform'
    | 'review'
    | 'break'
    | 'free'
    | 'ask'
    | 'make'
    | 'chart';
  text: string | null;
  /** The item it plays, `day-NNN/<id>`. */
  exercise: string | null;
  view: View | null;
  slow: boolean;
  memory: boolean;
  /** Correct takes in a row that pass it (0: nothing checked). */
  reps: number;
  seconds: number | null;
  /** A making step's item, tool, targets and timer (minutes). */
  item: string | null;
  tool: Tool | null;
  targets: string[];
  minutes: number | null;
  start: StartView | null;
  /** A making step already passed, and its targets marked intended. */
  made: boolean;
  intended: string[];
}

/** An exercise a Day's steps play. */
export interface ExerciseView {
  item: string;
  tempo: number;
  meter: [number, number];
  hands: Hands;
  bars: number;
  ladder: { from: number; to: number; step: number; at: number } | null;
  lead: boolean;
  /** Each bar's first note shown while the guides are hidden (an ear drill's given). */
  given: boolean;
  /** What it is heard by with Listen on (FR-164); `null`: played on the keys only. */
  listens?: ListenKind | null;
}

/** A Day as the page plays it (`lessons_day`). */
export interface DayView {
  course: string;
  day: number;
  title: string;
  minutes: number;
  review: boolean;
  checkpoint: boolean;
  steps: StepView[];
  exercises: ExerciseView[];
}

/** How an exercise comes on stage (`lessons_show`). */
export type LessonMode = 'watch' | 'wait' | 'timed' | 'perform' | 'ask';

/** `lessons_show`'s answer: the song on stage, and the run's tempo and count. */
export interface LessonShown {
  loaded: Told;
  bpm: number;
  reps: number;
  streak: number;
  /** Wait: the keys to play first, and whether they are a given note (lit with the guides
   * hidden). */
  next: number[] | null;
  given?: boolean;
  /** Timed and Perform: the count-in, in ticks. */
  countIn: number;
  /** The exercise's length, in ticks. */
  length: number;
  /** An ear drill's questions. */
  questions?: number;
  /** What the run listens for (FR-164): `null`, played on the keys. */
  listen?: ListenKind | null;
  /** Listen on, but its input could not be opened (`listen.failed`): the run is on the keys. */
  listenFailed?: BridgeError | null;
}

/** A step's mark on Show me's timeline: a chord symbol or a dynamic as written, a breath, where
 * the ritardando starts. */
export interface PreviewMark {
  tick: number;
  kind: 'symbol' | 'dynamic' | 'breathe' | 'rit';
  text: string | null;
}

/** `lessons_preview`: the step's exercise on stage, demonstrated, nothing judged. */
export interface PreviewShown {
  /** `null`: only the stretch looped changed, the stage as it was. */
  loaded: Told | null;
  bpm: number;
  /** The exercise's length, in ticks. */
  length: number;
  /** The first bar's number: 0 for an upbeat, else 1. */
  firstBar: number;
  /** Each bar's first tick, from `firstBar`. */
  barTicks: number[];
  marks: PreviewMark[];
  /** The stretch looped, `[from, to)` in ticks; `null`, the whole exercise. */
  loop: [number, number] | null;
}

/** `lessons_take_stop` of a take heard, the first time (FR-164): its last notes are still on
 * their way — ask again after this many milliseconds. */
export interface Settling {
  settling: number;
}

/** A take or a Wait run judged (FR-097, FR-099). */
export interface LessonOutcome {
  summary: Summary;
  correct: boolean;
  streak: number;
  reps: number;
  passed: boolean;
  eased: boolean;
  bpm: number;
  dayPassed: boolean;
}

/** `lessons_wait_status`. */
export interface WaitStatus {
  next: number[] | null;
  wrong: number | null;
  done: boolean;
  /** The next note is a given one (shown with the guides hidden). */
  given?: boolean;
  outcome?: LessonOutcome;
}

/** `lessons_ask_status` (FR-125): the stage asking question `q`, the learner answering. */
export interface AskStatus {
  state: 'idle' | 'asking' | 'answering' | 'done';
  q?: number;
  of?: number;
  /** The given note to light, if any. */
  next?: number[] | null;
  wrong?: number | null;
  /** The stage's new song (the next question, or a rhythm's silent bars). */
  loaded?: Told | null;
  outcome?: LessonOutcome;
}

/** One target checked (`lessons_make_check`, FR-127): found, and marked intended. */
export interface FoundView {
  target: string;
  pass: boolean;
  /** Its sentence: `lessons.found.<key>`. */
  key: string;
  args: Record<string, string>;
  /** The args that are catalog words themselves (`lessons.word.*`). */
  words: string[];
  intended: boolean;
}

/** `lessons_make_check`. */
export interface MakeChecked {
  found: FoundView[];
  passed: boolean;
  dayPassed: boolean;
}

/** What every song command answers (Handscore's `bridge/song.rs`): the learner's working song,
 * and whether a step can be taken back or done again. */
export interface SongView {
  /** The song (its versions' songs stay with the bridge). */
  doc: SongDoc | null;
  /** Its named versions, oldest first (FR-129). */
  versions?: string[];
  canUndo: boolean;
  canRedo: boolean;
  /** The song on stage, changed by the command — `null` when it is not on stage. */
  stage: Told | null;
  /** The whole song's rack while it stands (FR-120): the one shown (0 the take) and how many Dreams. */
  rack?: { slot: number; dreams: number } | null;
  /** Its hit-readiness (FR-121), graded afresh with every change; `null` with no sections. */
  grade?: Grade | null;
}

/** `lessons_make_start`: a song tool's song view, the Mixer's loop on stage (`kept` when the
 * same loop stays), or the notebook's page. */
export type MakeStarted = Partial<SongView> & {
  loaded?: Told | null;
  kept?: boolean;
  text?: string;
};

/** The Nashville chart of a lesson's song (`lessons_chart`, FR-126). */
export type NumberChartView = Chart;

/** A take rapped over the learner's song, timed against its placed syllables (FR-161). */
export interface RappedTake {
  /** The pocket it was rapped in: the mean offset from the grid (ms, late positive) and the
   * mean distance from it. */
  lean: number;
  off: number;
  /** Onsets heard, syllables an onset was heard for, and syllables placed. */
  heard: number;
  matched: number;
  syllables: number;
  /** Each heard syllable's offset from where it is placed (ms, late positive), in its flow
   * grid cell: its bar (from 0) and its sixteenth. */
  cells: { bar: number; cell: number; ms: number }[];
}

/**
 * ⛔ Wavelyne's `lessons_notebook_pages` (TASK-407): one notebook page the portfolio keeps — its
 * course, its Day and its step, and its first words (the first line written, at most 80
 * characters). The bridge sends every page, in the courses' order, then by Day, then by step.
 */
export interface NotebookPage {
  course: string;
  day: number;
  step: string;
  preview: string;
}

/** `lessons_flow_take_start`: the count-in (ticks) and the song on stage. */
export interface FlowTakeStarted {
  countIn: number;
  stage: Told | null;
}

/** `lessons_flow_take_status`: the syllables heard so far. */
export interface FlowTakeStatus {
  state: 'idle' | 'rapping';
  heard: number;
}

/** `lessons_flow_take_stop`: settling first, then the take timed (`null`: a song with nothing to
 * time it against). */
export type FlowTakeStopped = Settling | { rapped: RappedTake | null };

/** `lessons_take_status`. */
export interface TakeStatus {
  state: 'idle' | 'counting' | 'playing';
  beatsLeft?: number;
  tick?: number;
  length?: number;
}

/** What the input is open for (`listen::Purpose`, FR-157). */
export type ListenPurpose = 'dialog' | 'lesson' | 'tuner' | 'calibrate';

/** Whose open strings the tuner names (`null`: only the note). */
export type TunerStrings = Strings;
/** The open string a tuner reading is nearest: whose, which (from 0, the lowest), its note, and
 * how far the pitch is from it (whole cents). */
export type { OpenString };

/** The tuner's reading (FR-163): the pitch, its note and how far from it (whole cents, positive
 * is sharp), how clear (0–255), and the nearest open string. */
export interface TunerReading {
  hz: number;
  midi: number;
  cents: number;
  clarity: number;
  string: OpenString | null;
}

/** How a latency is measured (FR-162): a click looped back, or played along with. */
export type CalibrationMethod = 'loop' | 'playAlong';

/** A latency calibration as `listen_status` follows it (FR-162): its state and way, the clicks
 * sounded and found so far (of eight), and — measured — the latency and its spread (ms). */
export interface CalibrationStatus {
  state: 'idle' | 'running' | 'done' | 'refused';
  method: CalibrationMethod | null;
  sent: number;
  found: number;
  of: number;
  ms: number | null;
  spreadMs: number | null;
}

/** The chord the Listen dialog heard last (FR-159): its root (a pitch class, 0 = C) and its
 * quality. */
/**
 * ⛔ What the Listen dialog's input heard at a strum or a chord: its notes' pitch classes (0 = C),
 * from the bass up — never a chord's name (US 10,283,101 B2; `ChordReadout`).
 */
export interface ChordHeard {
  notes: number[];
}

/** One input's latency, kept with the listening settings (FR-162). */
export interface KeptLatency {
  ms: number;
  spreadMs: number;
  method: CalibrationMethod;
  /** The day it was measured (days since 1970 in the learner's time zone). */
  day: number;
}

/**
 * `listen_status` (and `listen_open`, `listen_close`, FR-157, FR-165): the light — on exactly
 * while the bridge's input is open — the meter since the last ask, and the silence.
 * ⛔ **No audio is ever saved** (TASK-405): these are readings, never samples.
 */
export interface ListenStatus {
  open: boolean;
  purpose: ListenPurpose | null;
  kind: ListenKind | null;
  /** The input's peak since the last ask, linear (0: nothing at all); read in dBFS as the
   * mixer's meters are. */
  peak: number;
  /** Whether it clipped since the last ask. */
  clip: boolean;
  /** How long it has been exact zeros (ms): a privacy setting, nothing routed. */
  silentMs: number;
  tuner: TunerReading | null;
  /** The input open, as its latency is kept. */
  input: string | null;
  latencyMs: number | null;
  calibration: CalibrationStatus;
  /** The chord heard last while the Listen dialog listens (`null`: none, or unsure). */
  chord: ChordHeard | null;
}

/** No calibration asked (FR-162: eight clicks). */
export const NO_CALIBRATION: CalibrationStatus = {
  state: 'idle',
  method: null,
  sent: 0,
  found: 0,
  of: 8,
  ms: null,
  spreadMs: null,
};

/** The status of an input that is closed. */
export const CLOSED: ListenStatus = {
  open: false,
  purpose: null,
  kind: null,
  peak: 0,
  clip: false,
  silentMs: 0,
  tuner: null,
  input: null,
  latencyMs: null,
  calibration: NO_CALIBRATION,
  chord: null,
};

/** The lowest and the highest A4 the tuner takes (Hz; TASK-405: 415–466). */
export const A4_RANGE = [415, 466] as const;

/** An input device the lesson can listen to. */
export interface InputDevice {
  name: string;
  channels: number;
  default: boolean;
}

/** What listening keeps on this computer, as the page reads it. */
export interface ListenSettings {
  /** The input (`null`: the system's default). */
  device: string | null;
  /** Its channel, from 1 (`null`: every channel, mixed). */
  channel: number | null;
  a4: number;
  /** The tuner's strings (`null`: chromatic, only the note). */
  strings: TunerStrings | null;
  courses: Record<string, boolean>;
  /** Each input's kept latency, by its key. */
  latency: Record<string, KeptLatency>;
  /** ⛔ Wavelyne's: listening on a stereo pair (the channel and the next). */
  pair?: boolean;
  /**
   * ⛔ **Wavelyne's: the lesson bar's *Monitor* switch, by course** (TASK-400's answer, owner
   * 2026-11-04) — hearing yourself while a lesson listens, guitar and bass through the stock amp.
   * A course not named is off, the default: a mic must not feed back through the speakers.
   */
  monitor?: Record<string, boolean>;
}

/**
 * ⛔⛔ **`listen_monitor { course, on }`'s answer** — Wavelyne's own command (TASK-405, TASK-400's
 * answer; `crates/wavelyne-app/src/score/listen/`): the switches as kept, by course, and what it
 * routed — the lesson's instrument track monitoring the input (one `Operation` on the lesson's
 * project, never the producer's), through the stock amp for a guitar or a bass.
 */
export interface MonitorAnswer {
  monitor: Record<string, boolean>;
  course: string | null;
  on: boolean;
  /** The lesson's track it routed, or `null`. */
  track: string | null;
  input: number | null;
  /** The track is monitoring the input now. */
  monitoring: boolean;
  /** The stock amp is on it. */
  amp: boolean;
}

/** `listen_devices`: the inputs, and `sidechain` (Handscore inside a host — never in Wavelyne,
 * which hears the input it records from). */
export interface ListenDevices {
  sidechain: boolean;
  devices: InputDevice[];
  settings: ListenSettings;
}
