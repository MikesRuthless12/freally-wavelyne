/**
 * ⛔⛔ **THE LESSONS, AS THE PAGE HOLDS THEM** — Phase M5, TASK-401 to TASK-408 (the page's half).
 *
 * The courses and the learner's place in each, the Day open and its step, Read Aloud's switch,
 * pace and voice, the practice tools (hands, the A/B loop, the tempo), and the step's run — a
 * demonstration, Wait mode's next keys, an ear drill asked question by question, a take counted
 * in, played and judged — or a making step's work checked by its targets, and a chart step's
 * Nashville chart. The bridge keeps the progress (in Wavelyne's data folder) and judges every
 * take; the page asks and shows.
 *
 * ▶ **Carried from Freally Handscore's `src/state/lessons.ts` at `7949472`**, its commands and
 * their arguments exactly Handscore's (the bridge answers them in Handscore's shapes,
 * `crates/wavelyne-app/src/score/`). What changed is Wavelyne's, each marked where it is:
 *
 * - ⛔ **The producer's project is parked, and swapped back** (owner, 2026-11-04, TASK-400):
 *   `lessons_enter` sets it aside in memory, untouched, and fills the arrangement, the mixer and
 *   the piano roll with the lesson's scratch project; `lessons_exit` puts it back exactly. The page
 *   re-reads the project after each (`projectSwapped`), as an Open does — Handscore's own timeline
 *   and session re-reads did not come.
 * - ⛔ **The making steps open Wavelyne's own tools** (owner, 2026-11-04): the Song view → the
 *   arrangement; the lyric lane and the flow grid → the Lyric Lane and its flow grid
 *   (`state/lyricLane.ts`); the mixer → Wavelyne's mixer, opened the way its titlebar key opens
 *   it (`showPanel`); the notebook → a page inside the Lessons panel. Handscore's tabs (`useUi`)
 *   did not come.
 * - ⚠ **A refusal is kept and shown in the panel** (`problem`), as the grade keeps its own
 *   (`state/grade.ts`): Handscore's session toast (`said`) did not come.
 * - ⛔ **The Monitor switch** (TASK-400's answer): per course, off by default, through Wavelyne's
 *   own `listen_monitor { course, on }` (the lesson's track monitoring the input, one `Operation`
 *   on the lesson's project), read back from the listening settings (`settings.monitor`).
 * - The stage's camera is Wavelyne's (`stage/views.ts`): a step's view and Show me's hand shot
 *   are asked of it, and the stage frames them on what stands.
 *
 * **Listening** (FR-164): with a course's Listen switch on, the bridge hears a run; it opens its
 * input for the lesson and closes it once the run is judged — the page closes it at Halt, and asks
 * after a take heard again once its last notes have settled. ⛔ No audio is ever saved.
 */

import { create } from 'zustand';

import type { Hands, ListenKind, ReadAloud, Clocks } from '../../bindings/score';
import { localDay } from '../../lessons/lessonClock';
import { clampPace, read, stop as stopReading } from '../../lessons/readAloud';
import { previewShot, sentenceAt, sentenceForTick, speedBpm } from '../../lessons/showMe';
import type { NeckGuide } from '../../stage/frets/dots';
import type { Shot } from '../../stage/camera/order';
import { setView, useStageShot } from '../../stage/views';
import { forgetLoadedContent, projectChanged } from '../../state/arrangement';
import { showPanel } from '../../state/layout';
import {
  NO_GUIDES,
  padsGuide,
  publishLessonGuides,
  type LessonGuides,
} from '../../state/lessonGuides';
import { askForLyricLane } from '../../state/lyricLane';
import { refreshProject } from '../../state/project';
import { useProject } from '../../state/seam';
import { play as playTransport, stop as stopTransport } from '../../state/transport';
import type {
  AskStatus,
  CourseView,
  DayView,
  FlowTakeStarted,
  FlowTakeStatus,
  LessonMode,
  LessonOutcome,
  LessonShown,
  MakeChecked,
  MakeStarted,
  MonitorAnswer,
  NotebookPage,
  NumberChartView,
  PreviewMark,
  PreviewShown,
  RappedTake,
  StepView,
  TakeStatus,
  Told,
  WaitStatus,
} from '../lib/bridge-types';
import { invoke, refusalOf, type BridgeError } from '../lib/ipc';
import { closeListening, lessonInputClosed, lessonInputOpened, untilSettled } from './listen';
import { useSong } from './song';

/**
 * ⛔ **A take rapped over the working song** (Rap & Flow's *Rap it*, Handscore's FR-161, ported
 * from its flow grid into the making step): none under way — the last one's timing, if any — the
 * syllables heard so far, or its last syllables settling before it is timed.
 */
export type RapTake =
  | { kind: 'idle'; rapped: RappedTake | null }
  | { kind: 'rapping'; heard: number }
  | { kind: 'settling' };

/** No take rapped. */
export const NO_RAP: RapTake = { kind: 'idle', rapped: null };

/** Rap & Flow: the course whose Listen switch *Rap it* answers to (Live Listening decision 11). */
export const RAP_COURSE = 'rap';

/** How often a rapped take is asked how it stands (ms): Handscore's. */
export const RAP_POLL_MS = 250;

/** The step's run. */
export type TakeState =
  | { kind: 'idle' }
  | { kind: 'watching' }
  | { kind: 'waiting'; next: number[]; wrong: number | null }
  | { kind: 'countIn'; beats: number }
  | { kind: 'playing' }
  | { kind: 'asking'; q: number; of: number }
  | { kind: 'answering'; q: number; of: number; next: number[]; wrong: number | null }
  | { kind: 'checking' }
  | { kind: 'checked'; result: MakeChecked }
  | { kind: 'judged'; outcome: LessonOutcome };

/** The practice tools (FR-098): the hands the learner plays, the loop's bars, the tempo. */
export interface Practice {
  hands: Hands;
  from: number | null;
  to: number | null;
  /** The tempo asked for; `null` is the exercise's own (or its ladder's rung). */
  bpm: number | null;
}

export type Reader = 'stopped' | 'reading' | 'paused' | 'scrubbing';

/** Show me (TASK-403): the step's exercise shown before it is played. */
export interface Preview {
  item: string;
  /** The exercise's length, in ticks. */
  length: number;
  /** The first bar's number (0, an upbeat), and each bar's first tick. */
  firstBar: number;
  barTicks: number[];
  marks: PreviewMark[];
  /** The tempo at 1×, and the speed it plays at. */
  bpm: number;
  speed: number;
  /** The bars looped, first and last; `null`, the whole exercise. */
  loop: [number, number] | null;
  /** The camera before it, put back after. */
  view: Shot;
}

/** The twenty-four courses, in the course map's order (PRD § 8.12; TASK-401). */
export const COURSES = [
  'piano',
  'reading',
  'rhythm',
  'ear',
  'theory',
  'songwriting',
  'lyrics',
  'rap',
  'arrangement',
  'mixing',
  'fingerdrumming',
  'drumkit',
  'guitar',
  'classicalguitar',
  'bass',
  // ⛔ Phase M14.2 (TASK-961): a course for each of the stage's other families.
  'keys',
  'reeds',
  'folkstrings',
  'harp',
  'mallets',
  'bowed',
  'woodwinds',
  'brass',
  'handpercussion',
] as const;

interface Lessons {
  open: boolean;
  course: CourseView | null;
  day: DayView | null;
  step: number;
  take: TakeState;
  /** Correct takes in a row on this step, and how many pass it. */
  streak: number;
  reps: number;
  practice: Practice;
  /** The tempo the run plays at (the ladder's rung once it climbs). */
  bpm: number | null;
  /** Read Aloud's word in the step's text (a character offset). */
  word: number;
  reader: Reader;
  /**
   * ⛔ Wavelyne's: no voice could speak (none in the web view, the bridge's speech refused) — the
   * reader bar says so (TASK-404).
   */
  voiceless: boolean;
  /** A making step's notebook page, and when the step was opened (its timer). */
  notebook: string;
  openedAt: number;
  /** A chart step's chart: `undefined` until it comes, `null` for a song with no chords. */
  chart: NumberChartView | null | undefined;
  /** What the run on stage is heard by (FR-164); `null`: played on the keys. */
  heard: ListenKind | null;
  /** The step shown before it is played (TASK-403), or `null`. */
  preview: Preview | null;
  /** ⛔ Wavelyne's: why the last ask was refused, shown in the panel — or `null`. */
  problem: BridgeError | null;
  /** A take rapped over the working song (Rap & Flow's flow step, FR-161). */
  rap: RapTake;
  /**
   * ⛔ Wavelyne's: every notebook page the portfolio keeps, every course's (`null`: not asked
   * yet) — the history's (TASK-407).
   */
  pages: readonly NotebookPage[] | null;
  /**
   * ⛔ Wavelyne's: the Monitor switch by course, as `listen_monitor` last answered it — a course
   * not named here reads the listening settings' own (`monitorOf`), and is off by default.
   */
  monitored: Readonly<Record<string, boolean>>;
  enter: () => Promise<void>;
  /** Another course on the map (FR-122). */
  pickCourse: (id: string) => Promise<void>;
  exit: () => Promise<void>;
  resume: () => Promise<void>;
  openDay: (n: number, step?: number, word?: number) => Promise<void>;
  goStep: (step: number) => void;
  setWord: (at: number) => void;
  setReader: (reader: Reader) => void;
  setReadAloud: (next: ReadAloud) => void;
  setPractice: (change: Partial<Practice>) => void;
  /** Begin the step's run (watch, Wait, or a take). */
  start: () => Promise<void>;
  /** Let the run go: nothing listened to — a lesson's input closed — the clock still. */
  halt: () => void;
  /** Show me: the step's exercise demonstrated before it is played, on the hands' shot. */
  showMe: () => Promise<void>;
  /** The preview at another speed, or looping other bars (`null`: all of it). */
  previewSet: (change: { speed?: number; loop?: [number, number] | null }) => Promise<void>;
  /** The preview left: the step back as it was, the camera too. */
  leavePreview: () => Promise<void>;
  /** The course's Listen switch, kept on this computer (FR-164). */
  setListen: (on: boolean) => Promise<void>;
  /** ⛔ The course's Monitor switch, kept on this computer, off by default (TASK-400's answer). */
  setMonitor: (on: boolean) => Promise<void>;
  /** The clocks as the bridge keeps them (its answer to the time counted). */
  setClocks: (clocks: Clocks) => void;
  /** A making step's work brought up (its example loaded when `fresh`, or when it is empty). */
  makeStart: (fresh?: boolean) => Promise<void>;
  /** A making step's targets checked on the work. */
  makeCheck: () => Promise<void>;
  /** A target marked intended, or unmarked. */
  setIntended: (target: string, on: boolean) => Promise<void>;
  /** The notebook page, as typed (kept a moment after the typing stops). */
  setNotebook: (text: string) => void;
  /**
   * ⛔ *Rap it*: the working song rolls, the input hears the syllables (nothing recorded), the
   * count polled — only in Rap & Flow, its Listen switch on.
   */
  rapStart: () => Promise<void>;
  /** The take stopped: its last syllables settle, then it is timed against the placed ones. */
  rapStop: () => Promise<void>;
  /** Every notebook page the portfolio keeps, asked of the bridge (`lessons_notebook_pages`). */
  loadPages: () => Promise<void>;
  /** ⛔ A notebook page opened where it was written: its course, its Day, its step. */
  openPage: (page: NotebookPage) => Promise<void>;
}

/** How often the place is saved while reading or playing. */
export const PLACE_EVERY_MS = 5000;
/** How often a run asks the bridge how it stands. */
export const POLL_MS = 50;
/** Read Aloud's choices are kept once a drag of the pace has settled this long. */
const KEEP_AFTER_MS = 250;

let lastSaved = 0;
let polling: number | null = null;
let keepReadAloud: number | null = null;
let keepNotebook: number | null = null;
/** A notebook page is kept this long after the typing stops. */
const KEEP_NOTEBOOK_MS = 600;

const today = () => localDay(new Date());

/**
 * ⛔ Handscore's `said`, kept in the store: the panel shows it until the next answer — the
 * bridge's own refusal, or `bridge.unavailable` for nothing (`refusalOf`). ⚠ The classics' loads
 * say theirs here too (`score/state/classics.ts`).
 */
export function said(error: unknown, command: string): void {
  useLessons.setState({ problem: refusalOf(error, command) });
}

/**
 * ⛔ **`command` answered: a refusal it left is no longer the news** — the line said it until the
 * next answer, and an answer that worked is one (425.2's last pass: a notebook page or a version
 * kept at the second try went on reading as failed). A refusal of anything else is left as it is.
 */
export function answered(command: string): void {
  const { problem } = useLessons.getState();
  if (problem?.args?.['command'] === command) useLessons.setState({ problem: null });
}

/**
 * ⛔⛔ **THE PROJECT WAS SWAPPED UNDER THE PAGE** (TASK-400's answer): entering parks the producer's
 * project and fills the arrangement with the lesson's scratch one; leaving puts the producer's
 * back; a classic or a passage loaded fills it with the song (`score/state/classics.ts`). Every
 * view re-reads it, as after an Open (`state/project.ts`' `replacing`).
 */
export async function projectSwapped(): Promise<void> {
  forgetLoadedContent();
  void refreshProject();
  await projectChanged();
}

function savePlace(force = false): void {
  const { day, step, word, practice } = useLessons.getState();
  if (!day) return;
  const now = performance.now();
  if (!force && now - lastSaved < PLACE_EVERY_MS) return;
  lastSaved = now;
  const bars: [number, number] | null =
    practice.from !== null && practice.to !== null ? [practice.from, practice.to] : null;
  const place = {
    day: day.day,
    step,
    word,
    bars,
    // The tempo the learner asked for, not the run's: a ladder's rung is the progress's, and
    // kept as the practice tempo it would hold the run at that rung after Continue.
    tempo: practice.bpm,
    hand: practice.hands === 'both' ? null : practice.hands,
    // A preview's hand shot is not the place: the view it will go back to is.
    view: useLessons.getState().preview?.view ?? useStageShot.getState().view,
  };
  void invoke('lessons_place_set', { course: day.course, place }).catch(() => {});
}

function stopPolling(): void {
  if (polling !== null) window.clearInterval(polling);
  polling = null;
}

/** The step open, if any. */
export function currentStep(): StepView | null {
  const { day, step } = useLessons.getState();
  return day?.steps[step] ?? null;
}

/** Wait mode's next keys, lit on the stage (none outside Wait mode); an ear drill's given note. */
const NONE: number[] = [];
export const litKeys = (s: { take: TakeState }): number[] =>
  s.take.kind === 'waiting' || s.take.kind === 'answering' ? s.take.next : NONE;

/** A lesson in the finger-drumming course: the pads its instrument (FR-143). */
export const inDrumLesson = (s: { open: boolean; course: CourseView | null }): boolean =>
  s.open && s.course?.course === 'fingerdrumming';

/** A lesson in the drum-kit course: the kit its instrument, the drummer on stage (FR-155). */
export const inKitLesson = (s: { open: boolean; course: CourseView | null }): boolean =>
  s.open && s.course?.course === 'drumkit';

/** The fretted courses: a guitar, or a bass, their instrument. */
const FRETTED_COURSES: readonly string[] = ['guitar', 'classicalguitar', 'bass'];

/** A lesson in a guitar or a bass course: a guitar or a bass its instrument, its dots on the neck. */
export const inGuitarLesson = (s: { open: boolean; course: CourseView | null }): boolean =>
  s.open && FRETTED_COURSES.includes(s.course?.course ?? '');

/**
 * A guitar lesson's dots on the neck: Wait mode's next notes where the song plays them; in tempo
 * (and the demonstration), each coming note from `leadMs` before it; between takes the exercise's
 * whole shape — none from memory.
 */
export function neckGuide(take: TakeState, memory: boolean, leadMs: number): NeckGuide {
  if (take.kind === 'waiting')
    return take.next.length ? { mode: 'next', pitches: take.next } : { mode: 'off' };
  if (memory) return { mode: 'off' };
  if (take.kind === 'watching' || take.kind === 'countIn' || take.kind === 'playing')
    return { mode: 'tempo', leadMs };
  return { mode: 'whole' };
}

/** What the open course listens for with Listen on (FR-164); `null`: it does not listen. */
export const courseListens = (s: { course: CourseView | null }): ListenKind | null =>
  s.course?.courses.find((c) => c.id === s.course?.course)?.listens ?? null;

/**
 * A finger-drumming run's guide on the pads (FR-137) — ⚠ `state/lessonGuides.ts`' own, where the
 * stage reads it without loading this store; here for the panel's pads (`DrumLesson`).
 */
export { padsGuide };

/**
 * ⛔ **How long before a coming note its dot shows on the neck, in tempo** (TASK-314): Handscore's
 * own default (`DOT_LEAD.initial`). ⚠ Its slider did not come (the page port's note): a second.
 */
export const DOT_LEAD_MS = 1000;

/**
 * ⛔⛔ **What the run on stage asks the stage to light** (TASK-401): Wait mode's next keys, the
 * names fading by the Days passed, a guitar lesson's dots and a finger-drumming lesson's pads —
 * none of them outside a lesson. Published to `state/lessonGuides.ts` as the store changes (below),
 * which is what `StageView` reads: never this store, which loads with its panel.
 */
export function guidesOf(s: Lessons): LessonGuides {
  if (!s.open) return NO_GUIDES;
  const memory = s.day?.steps[s.step]?.memory ?? false;
  // ⚠ Read defensively: this runs on every change of the store, whatever a caller set in it.
  const passed: unknown = s.course?.passed;
  return {
    lit: litKeys(s),
    labelFade: labelFade(Array.isArray(passed) ? passed.length : 0),
    neck: inGuitarLesson(s) ? neckGuide(s.take, memory, DOT_LEAD_MS) : { mode: 'off' },
    pads: inDrumLesson(s) ? s.take : null,
  };
}

/**
 * How much of each key's name shows in a lesson (FR-098): all of it for the first two weeks of
 * Days passed, fading to none by sixty; outside the lessons (`null`) all of it.
 */
export function labelFade(passed: number | null): number {
  return passed === null ? 1 : Math.min(1, Math.max(0, (60 - passed) / 46));
}

const sameKeys = (a: number[], b: number[]) =>
  a.length === b.length && a.every((k, i) => k === b[i]);

/**
 * Asks `ask` every `ms`, never with an answer still on its way; the interval's id. ⚠ One loop for
 * the run's poll and Rap it's ([`pollRap`]), each kept in its own handle.
 */
function every(ms: number, ask: () => Promise<void>): number {
  let asking = false;
  return window.setInterval(() => {
    if (asking) return;
    asking = true;
    void ask()
      .catch(() => {})
      .finally(() => {
        asking = false;
      });
  }, ms);
}

/** Poll `ask` every `POLL_MS`, never with an answer still on its way. */
function poll(ask: () => Promise<void>): void {
  stopPolling();
  polling = every(POLL_MS, ask);
}

/** The mode a step's run plays in. */
export function modeOf(step: StepView): LessonMode | null {
  switch (step.kind) {
    case 'watch':
      return 'watch';
    case 'try':
      return 'wait';
    case 'timed':
    case 'review':
      return 'timed';
    case 'perform':
      return 'perform';
    case 'ask':
      return 'ask';
    default:
      return null;
  }
}

/** Whether a making step's tool works on the learner's song (the arrangement, its lyric lane or
 * its flow grid; `Tool::on_song`). */
export const onSong = (tool: StepView['tool'] | undefined): boolean =>
  tool === 'song' || tool === 'lyrics' || tool === 'flow';

/**
 * ⛔ **The Wavelyne tool a step opens** (TASK-402; owner, 2026-11-04): the stage for a step that
 * plays or reads; the arrangement for the Song view's steps, with the Lyric Lane for the lyric
 * lane's and its flow grid for the flow's; the mixer for the mixer's; the notebook is a page of
 * the Lessons panel itself.
 */
export type LessonTool = 'stage' | 'arrangement' | 'lyrics' | 'flow' | 'mixer' | 'notebook';

export function toolOf(step: StepView | null): LessonTool {
  switch (step?.kind === 'make' ? step.tool : null) {
    case 'song':
      return 'arrangement';
    case 'lyrics':
      return 'lyrics';
    case 'flow':
      return 'flow';
    case 'mixer':
      return 'mixer';
    case 'notebook':
      return 'notebook';
    default:
      return 'stage';
  }
}

/** ⛔ Opens the tool a step works in — each the way its own key opens it. */
export function openTool(tool: LessonTool): void {
  switch (tool) {
    case 'stage':
      showPanel('stage');
      return;
    case 'mixer':
      showPanel('mixer');
      return;
    case 'lyrics':
      askForLyricLane();
      return;
    case 'flow':
      askForLyricLane(true);
      return;
    case 'arrangement':
    case 'notebook':
      // ⚠ The arrangement is always on screen (it has no hide), and the notebook is the panel's.
      return;
  }
}

/** Each chart step's chart, by its style and seed. */
const charts = new Map<string, Promise<NumberChartView | null>>();

/** The beat in ticks of a metre (PPQ 960; Handscore's `beatTicks`). */
const beatTicks = (meter: [number, number]): number => (960 * 4) / meter[1];

/** A step's own opening: a making step's work brought up and its tool shown, a chart fetched. */
function opened(): void {
  const step = currentStep();
  openTool(toolOf(step));
  useLessons.setState({ chart: undefined, notebook: '', openedAt: performance.now() });
  if (step?.kind === 'make') void useLessons.getState().makeStart();
  if (step?.kind === 'chart' && step.start) {
    const { style, seed } = step.start;
    // A style's song at a seed is always the same song: its chart is asked for once.
    const key = `${style}/${seed}`;
    const asked =
      charts.get(key) ?? invoke<NumberChartView | null>('lessons_chart', { style, seed });
    charts.set(key, asked);
    void asked
      .then((chart) => {
        if (currentStep() === step) useLessons.setState({ chart });
      })
      .catch(() => charts.delete(key));
  }
}

const IDLE: TakeState = { kind: 'idle' };
const FREE: Practice = { hands: 'both', from: null, to: null, bpm: null };

const INITIAL = {
  open: false,
  course: null,
  day: null,
  step: 0,
  take: IDLE,
  streak: 0,
  reps: 0,
  practice: FREE,
  bpm: null,
  word: 0,
  reader: 'stopped' as Reader,
  voiceless: false,
  notebook: '',
  openedAt: 0,
  chart: undefined,
  heard: null,
  preview: null,
  problem: null,
  monitored: {},
  rap: NO_RAP,
  pages: null,
};

export const useLessons = create<Lessons>((set, get) => ({
  ...INITIAL,

  async enter() {
    let course: CourseView;
    try {
      course = await invoke<CourseView>('lessons_enter');
    } catch (error) {
      // ⛔ Refused — a room shared (TASK-400's answer), or nothing behind the page: said.
      said(error, 'lessons_enter');
      return;
    }
    set({ open: true, course, problem: null });
    // ⛔ The producer's project parked, the lesson's in its place: every view reads it.
    await projectSwapped();
    // The stage follows the lesson's track.
    showPanel('stage');
    // The first time: Day 1. After that, the map and Continue.
    if (!course.place) await get().openDay(1);
  },

  async pickCourse(id) {
    if (get().course?.course === id) return;
    get().halt();
    let course: CourseView;
    try {
      course = await invoke<CourseView>('lessons_course', { course: id });
    } catch (error) {
      said(error, 'lessons_course');
      return;
    }
    set({ course, day: null, step: 0, take: IDLE, problem: null });
    if (course.place) await get().resume();
    else await get().openDay(1);
  },

  async exit() {
    savePlace(true);
    get().halt();
    stopReading();
    // ⛔ *Back to my project*: the producer's project put back exactly (TASK-400's answer).
    let studio: Told | null;
    try {
      studio = await invoke<Told | null>('lessons_exit');
    } catch (error) {
      // ⛔⛔ Refused (or nothing answered): the lesson still holds the arrangement and the
      // producer's project is still parked — so the band stays, with *Back to my project* to
      // press again, and why is said. ▶ 425.2: Handscore's `.catch(() => null)` dropped the band
      // whatever the answer, leaving the lesson's scratch project with no way back. ⚠ The reading
      // was stopped on the way out (`stopReading` above), so its key says so.
      set({ reader: 'stopped' });
      said(error, 'lessons_exit');
      return;
    }
    set({
      open: false,
      day: null,
      take: IDLE,
      reader: 'stopped',
      chart: null,
      preview: null,
      problem: null,
    });
    useSong.getState().setLoaded(studio);
    await projectSwapped();
  },

  async resume() {
    const place = get().course?.place;
    if (!place) return;
    set({
      practice: {
        hands: place.hand ?? 'both',
        from: place.bars?.[0] ?? null,
        to: place.bars?.[1] ?? null,
        bpm: place.tempo ?? null,
      },
    });
    if (place.view) setView(place.view);
    await get().openDay(place.day, place.step, place.word);
  },

  async openDay(n, step = 0, word = 0) {
    get().halt();
    const course = get().course?.course ?? 'piano';
    let day: DayView;
    try {
      day = await invoke<DayView>('lessons_day', { course, day: n, today: today() });
    } catch (error) {
      said(error, 'lessons_day');
      return;
    }
    set({
      day,
      step: Math.max(0, Math.min(step, day.steps.length - 1)),
      take: IDLE,
      streak: 0,
      word,
      // A word to continue from is lit, held as by Pause.
      reader: word > 0 ? 'paused' : 'stopped',
      bpm: null,
      problem: null,
    });
    savePlace(true);
    opened();
  },

  goStep(step) {
    const day = get().day;
    if (!day) return;
    get().halt();
    set({
      step: Math.max(0, Math.min(step, day.steps.length - 1)),
      take: IDLE,
      streak: 0,
      word: 0,
      reader: 'stopped',
      practice: FREE,
      bpm: null,
    });
    savePlace(true);
    opened();
  },

  setWord(at) {
    set({ word: at });
    savePlace();
  },

  setReader(reader) {
    set({ reader });
    // Pause and Stop are places worth keeping at once.
    if (reader !== 'reading' && reader !== 'scrubbing') savePlace(true);
  },

  setReadAloud(next) {
    const course = get().course;
    if (course) set({ course: { ...course, readAloud: next } });
    // A drag of the pace sends one choice, when it settles.
    if (keepReadAloud !== null) window.clearTimeout(keepReadAloud);
    keepReadAloud = window.setTimeout(() => {
      keepReadAloud = null;
      void invoke('lessons_read_aloud_set', next).catch(() => {});
    }, KEEP_AFTER_MS);
  },

  setPractice(change) {
    set({ practice: { ...get().practice, ...change } });
    // A slider dragged is many changes: the place is kept every few seconds, and at once on
    // every step or Day moved to.
    savePlace();
  },

  async start() {
    const { day } = get();
    const step = currentStep();
    if (!day || !step?.exercise) return;
    const mode = modeOf(step);
    if (!mode) return;
    // The run before let go — its input left to the bridge, which opens it again for this one.
    stop(false);
    const { practice } = get();
    const own = day.exercises.find((e) => e.item === step.exercise);
    // A slow demonstration: half the tempo (FR-098).
    const bpm = practice.bpm ?? (step.slow && own ? Math.round(own.tempo / 2) : null);
    let shown: LessonShown;
    try {
      shown = await invoke<LessonShown>('lessons_show', {
        day: day.day,
        item: step.exercise,
        mode,
        hands: practice.hands,
        from: practice.from,
        to: practice.to,
        bpm,
        reps: step.reps,
        review: step.kind === 'review',
      });
    } catch (error) {
      said(error, 'lessons_show');
      return;
    }
    // Listen on, but its input could not be opened: the run is on the keys, and why is said.
    set({ problem: shown.listenFailed ?? null });
    // Another step or Day opened (or Start pressed again) while the stage was asked: that one's.
    if (get().day !== day || currentStep() !== step) return;
    useSong.getState().setLoaded(shown.loaded);
    set({
      bpm: shown.bpm,
      reps: shown.reps,
      streak: shown.streak,
      heard: shown.listen ?? null,
    });
    // Heard, where Listen is on for the course (FR-164; the bridge reads its switch and decides
    // per exercise): the light read, and kept on by asking.
    if (shown.listen) lessonInputOpened();
    if (step.view) setView(step.view);
    if (mode === 'ask') {
      // An ear drill (FR-125): the stage asks, the learner answers, a question at a time.
      set({ take: { kind: 'asking', q: 0, of: shown.questions ?? 0 } });
      poll(async () => {
        const s = await invoke<AskStatus>('lessons_ask_status', { today: today() });
        if (s.loaded) useSong.getState().setLoaded(s.loaded);
        if (s.state === 'done' && s.outcome) {
          stopPolling();
          judged(s.outcome);
          return;
        }
        const q = s.q ?? 0;
        const of = s.of ?? 0;
        const take = get().take;
        if (s.state === 'asking' && (take.kind !== 'asking' || take.q !== q))
          set({ take: { kind: 'asking', q, of } });
        if (s.state === 'answering') {
          const next = s.next ?? [];
          const wrong = s.wrong ?? null;
          if (
            take.kind !== 'answering' ||
            take.q !== q ||
            take.wrong !== wrong ||
            !sameKeys(take.next, next)
          )
            set({ take: { kind: 'answering', q, of, next, wrong } });
        }
      });
      return;
    }
    if (mode === 'watch') {
      set({ take: { kind: 'watching' } });
      // ⛔ Wavelyne's own transport plays it: the bridge has no second clock (TASK-366).
      await playTransport().catch(() => {});
      return;
    }
    if (mode === 'wait') {
      // With the guides hidden (from memory), only a given note is lit.
      const hidden = (keys: number[] | null, given?: boolean) =>
        step.memory && given !== true ? [] : (keys ?? []);
      set({ take: { kind: 'waiting', next: hidden(shown.next, shown.given), wrong: null } });
      poll(async () => {
        const raw = await invoke<WaitStatus>('lessons_wait_status', { today: today() });
        const next = raw.next && hidden(raw.next, raw.given);
        if (raw.done && raw.outcome) {
          stopPolling();
          judged(raw.outcome);
          return;
        }
        // Only a change is drawn: the same keys again leave the stage alone.
        const take = get().take;
        if (
          next &&
          take.kind === 'waiting' &&
          (raw.wrong !== take.wrong || !sameKeys(next, take.next))
        )
          set({ take: { kind: 'waiting', next, wrong: raw.wrong } });
      });
      return;
    }
    // The count-in, in beats (the bridge gives it in ticks).
    const beat = own ? beatTicks(own.meter) : shown.countIn;
    set({ take: { kind: 'countIn', beats: Math.round(shown.countIn / beat) } });
    let lastTick = 0;
    poll(async () => {
      const s = await invoke<TakeStatus>('lessons_take_status');
      const take = get().take;
      if (s.state === 'counting') {
        const beats = s.beatsLeft ?? 0;
        if (take.kind !== 'countIn' || take.beats !== beats)
          set({ take: { kind: 'countIn', beats } });
      } else if (s.state === 'playing') {
        if (take.kind !== 'playing') set({ take: { kind: 'playing' } });
        // The exercise played through: judged — heard, once its last notes have settled.
        if ((s.tick ?? 0) >= (s.length ?? shown.length) - 1 || (s.tick ?? 0) < lastTick) {
          stopPolling();
          const outcome = await untilSettled<LessonOutcome>(
            'lessons_take_stop',
            { today: today() },
            // Halted, or another step opened, while it settled: nothing to judge.
            () => get().take.kind === 'playing' && currentStep() === step,
          );
          if (outcome) judged(outcome);
        }
        lastTick = s.tick ?? 0;
      }
    });
  },

  halt() {
    stop(true);
  },

  async showMe() {
    const { day, practice } = get();
    const step = currentStep();
    const mode = step ? modeOf(step) : null;
    if (!day || !step?.exercise || mode === null || mode === 'ask') return;
    get().halt();
    const own = day.exercises.find((e) => e.item === step.exercise);
    // At the tempo the run would play at: the one asked, a slow demonstration's half (FR-098).
    const bpm = practice.bpm ?? (step.slow && own ? Math.round(own.tempo / 2) : null);
    let shown: PreviewShown;
    try {
      shown = await invoke<PreviewShown>('lessons_preview', {
        day: day.day,
        item: step.exercise,
        bpm,
      });
    } catch (error) {
      said(error, 'lessons_preview');
      return;
    }
    // Another step or Day opened while the stage was asked: the step back as it was.
    if (get().day !== day || currentStep() !== step) {
      void invoke('lessons_preview_end').catch(() => {});
      return;
    }
    useSong.getState().setLoaded(shown.loaded);
    set({
      preview: {
        item: step.exercise,
        length: shown.length,
        firstBar: shown.firstBar,
        barTicks: shown.barTicks,
        marks: shown.marks,
        bpm: shown.bpm,
        speed: 1,
        loop: null,
        view: useStageShot.getState().view,
      },
      take: { kind: 'watching' },
    });
    // ⛔ The stage plays it, nothing graded (TASK-403): shown, on the hands' shot.
    showPanel('stage');
    setView(previewShot(day.course, own?.hands ?? 'both'));
  },

  async previewSet(change) {
    const { day, preview } = get();
    if (!day || !preview) return;
    const next = { ...preview, ...change };
    let shown: PreviewShown;
    try {
      shown = await invoke<PreviewShown>('lessons_preview', {
        day: day.day,
        item: preview.item,
        bpm: speedBpm(preview.bpm, next.speed),
        from: next.loop?.[0] ?? null,
        to: next.loop?.[1] ?? null,
      });
    } catch (error) {
      said(error, 'lessons_preview');
      return;
    }
    if (get().preview?.item !== preview.item) return;
    // A new stretch only: the stage stays as it is.
    if (shown.loaded) useSong.getState().setLoaded(shown.loaded);
    set({
      preview: { ...next, length: shown.length, barTicks: shown.barTicks, marks: shown.marks },
    });
  },

  async leavePreview() {
    const preview = get().preview;
    if (!preview) return;
    set({ preview: null, take: IDLE });
    const told = await invoke<Told | null>('lessons_preview_end').catch(() => null);
    useSong.getState().setLoaded(told);
    setView(preview.view);
  },

  async setListen(on) {
    const course = get().course;
    if (!course) return;
    set({ course: { ...course, listen: on } });
    try {
      await invoke('listen_set', { courses: { [course.course]: on } });
    } catch (error) {
      // ⛔ Not kept: the switch goes back, as the Monitor's does — the run reads the bridge's
      // switch, so one shown on that the bridge kept off is a Listen over a run on the keys
      // (425.2). ⚠ Only while that course is still the one shown.
      const now = get().course;
      if (now?.course === course.course)
        set({ course: { ...now, listen: course.listen === true } });
      said(error, 'listen_set');
    }
  },

  async setMonitor(on) {
    const id = get().course?.course;
    if (id === undefined) return;
    const before = get().monitored;
    set({ monitored: { ...before, [id]: on } });
    let answer: MonitorAnswer;
    try {
      // ⛔ Wavelyne's own command (TASK-405): the switch kept for the course on this machine, and
      // the lesson's instrument track monitoring the input — one `Operation` on the lesson's
      // project, never the producer's.
      answer = await invoke<MonitorAnswer>('listen_monitor', { course: id, on });
    } catch (error) {
      // ⛔ Not kept: the switch goes back — never shown on while nothing is heard.
      set({ monitored: before });
      said(error, 'listen_monitor');
      return;
    }
    set({ monitored: { ...answer.monitor, [id]: answer.monitor[id] === true }, problem: null });
    // The lesson's track changed (its monitor, its amp): the mixer and the arrangement read it.
    void projectChanged();
  },

  setClocks(clocks) {
    const course = get().course;
    if (course) set({ course: { ...course, clocks } });
  },

  async makeStart(fresh = false) {
    const { day } = get();
    const step = currentStep();
    if (!day || step?.kind !== 'make' || !step.item) return;
    const started = await invoke<MakeStarted>('lessons_make_start', {
      course: day.course,
      day: day.day,
      step: stepId(step),
      fresh,
    }).catch((error: unknown) => {
      said(error, 'lessons_make_start');
      return null;
    });
    if (!started || currentStep() !== step) return;
    if (started.loaded) useSong.getState().setLoaded(started.loaded);
    if (typeof started.text === 'string') set({ notebook: started.text });
    // ⛔ The scratch project may have changed under the arrangement and the mixer (an example
    // loaded, the lesson's loop put on stage): they read it again.
    if (fresh || started.loaded || onSong(step.tool)) void projectChanged();
  },

  async makeCheck() {
    const { day, openedAt } = get();
    const step = currentStep();
    if (!day || step?.kind !== 'make') return;
    set({ take: { kind: 'checking' } });
    const result = await invoke<MakeChecked>('lessons_make_check', {
      course: day.course,
      day: day.day,
      step: stepId(step),
      seconds: Math.round((performance.now() - openedAt) / 1000),
      today: today(),
    }).catch((error: unknown) => {
      said(error, 'lessons_make_check');
      return null;
    });
    if (currentStep() !== step) return;
    if (!result) {
      set({ take: IDLE });
      return;
    }
    set({ take: { kind: 'checked', result } });
    const course = get().course;
    if (result.dayPassed && course && !course.passed.includes(day.day))
      set({ course: { ...course, passed: [...course.passed, day.day] } });
  },

  async setIntended(target, on) {
    const { day } = get();
    const step = currentStep();
    if (!day || step?.kind !== 'make') return;
    const intended = await invoke<string[]>('lessons_intended', {
      course: day.course,
      day: day.day,
      step: stepId(step),
      target,
      on,
    }).catch((error: unknown) => {
      said(error, 'lessons_intended');
      return null;
    });
    if (!intended) return;
    // The step's own list, and the shown result's marks.
    const steps = day.steps.map((s) => (s === step ? { ...s, intended } : s));
    set({ day: { ...day, steps } });
    const take = get().take;
    if (take.kind === 'checked') {
      const found = take.result.found.map((f) => ({
        ...f,
        intended: intended.includes(f.target),
      }));
      const passed = found.every((f) => f.pass || f.intended);
      set({ take: { kind: 'checked', result: { ...take.result, found, passed } } });
    }
  },

  setNotebook(text) {
    set({ notebook: text });
    const { day } = get();
    const step = currentStep();
    if (!day || step?.kind !== 'make') return;
    if (keepNotebook !== null) window.clearTimeout(keepNotebook);
    keepNotebook = window.setTimeout(() => {
      keepNotebook = null;
      // ⛔ Not kept: said, never swallowed (425.2) — the learner's words are the one thing here
      // nothing else can bring back. They stay in the page.
      void invoke('lessons_notebook', {
        course: day.course,
        day: day.day,
        step: stepId(step),
        text,
      }).then(
        () => answered('lessons_notebook'),
        (error: unknown) => said(error, 'lessons_notebook'),
      );
    }, KEEP_NOTEBOOK_MS);
  },

  async rapStart() {
    if (get().rap.kind !== 'idle') return;
    try {
      // ⛔ The bridge refuses it unless Rap & Flow listens and the working song is on stage.
      await invoke<FlowTakeStarted>('lessons_flow_take_start');
    } catch (error) {
      said(error, 'lessons_flow_take_start');
      return;
    }
    set({ rap: { kind: 'rapping', heard: 0 }, problem: null });
    // The bridge opened its input for the take: the light read, and kept on by asking.
    lessonInputOpened();
    pollRap();
  },

  async rapStop() {
    if (get().rap.kind !== 'rapping') return;
    stopRapPolling();
    set({ rap: { kind: 'settling' } });
    // Stopped, a take heard settles for its last syllables before it is timed.
    let rapped: RappedTake | null = null;
    try {
      const stopped = await untilSettled<{ rapped: RappedTake | null }>(
        'lessons_flow_take_stop',
        undefined,
        () => get().rap.kind === 'settling',
      );
      rapped = stopped?.rapped ?? null;
      // Timed: the bridge closed the take's input.
      lessonInputClosed();
    } catch (error) {
      said(error, 'lessons_flow_take_stop');
      void closeListening('lesson');
    }
    // ⚠ Let go meanwhile (another step, Back to my project): nothing to show.
    if (get().rap.kind !== 'settling') return;
    set({ rap: { kind: 'idle', rapped } });
  },

  async loadPages() {
    try {
      set({ pages: await invoke<NotebookPage[]>('lessons_notebook_pages') });
    } catch (error) {
      said(error, 'lessons_notebook_pages');
    }
  },

  async openPage(page) {
    if (get().course?.course !== page.course) await get().pickCourse(page.course);
    if (get().course?.course !== page.course) return;
    if (get().day?.day !== page.day) await get().openDay(page.day);
    const at = get().day?.steps.findIndex((s) => s.kind === 'make' && stepId(s) === page.step);
    if (at !== undefined && at >= 0) get().goStep(at);
  },
}));

/** ⛔ The rapped take's count, asked every [`RAP_POLL_MS`] while it is under way. */
let rapPolling: number | null = null;

function stopRapPolling(): void {
  if (rapPolling !== null) window.clearInterval(rapPolling);
  rapPolling = null;
}

function pollRap(): void {
  stopRapPolling();
  rapPolling = every(RAP_POLL_MS, async () => {
    const status = await invoke<FlowTakeStatus>('lessons_flow_take_status');
    const rap = useLessons.getState().rap;
    if (rap.kind === 'rapping' && status.state === 'rapping' && status.heard !== rap.heard)
      useLessons.setState({ rap: { kind: 'rapping', heard: status.heard } });
  });
}

/**
 * A take rapped let go before it was stopped (Halt, another step or Day, Back to my project): the
 * count no longer asked, the song stopped, the input closed — nothing of it kept.
 */
function letRapGo(): void {
  const rap = useLessons.getState().rap;
  stopRapPolling();
  if (rap.kind === 'idle') {
    if (rap.rapped !== null) useLessons.setState({ rap: NO_RAP });
    return;
  }
  void stopTransport().catch(() => {});
  void closeListening('lesson');
  useLessons.setState({ rap: NO_RAP });
}

// ⛔⛔ TASK-401: the stage lit as the run asks — every change published to the stage's seam
// (`state/lessonGuides.ts`), which takes only what moved; a lesson left is no guide at all.
useLessons.subscribe((s) => {
  publishLessonGuides(guidesOf(s));
});

/**
 * ⚠ Whether a project read back since the lesson opened has said so (`ProjectSummary.lesson`):
 * only a lesson the page has seen can be seen to go.
 */
let lessonSeen = false;

/**
 * ⛔⛔ **THE LESSON RUST LEFT THROUGH ANOTHER DOOR** — 425.2 (HR6, AR17). File ▸ New, Open, Open
 * read-only, a room's snapshot or adopt, sharing turned on and a recovery each leave the lesson in
 * Rust (HR4), and nothing told the page: the panel stayed open, its band said the producer's
 * project was set aside (no longer true), and every lesson command went to a session with no
 * lesson. ▶ Every door re-reads the project, and the summary says whether a lesson is open; one
 * that says none, after one that said one, closes the lesson here as *Back to my project* does —
 * the place kept, the run let go, the reader stopped — without asking Rust to leave again.
 *
 * ⚠ **On the summary's landing, whichever door brought it** (`absorb`, `refreshProject`), never on
 * the lesson store's own changes: entering opens the store before the summary that says so comes
 * back, and a read already on its way may land first ([`lessonSeen`]). ⛔ A refused
 * `lessons_exit` keeps the band (425.2's BR5): the project read back still says a lesson.
 */
useProject.subscribe((state, before) => {
  if (state.summary === before.summary || state.summary === undefined) return;
  if (state.summary.lesson !== undefined) {
    lessonSeen = true;
    return;
  }
  if (!lessonSeen) return;
  lessonSeen = false;
  if (useLessons.getState().open) lessonLeft();
});

/** The lesson closed on the page, Rust having left it already. */
function lessonLeft(): void {
  savePlace(true);
  useLessons.getState().halt();
  stopReading();
  useLessons.setState({
    open: false,
    day: null,
    take: IDLE,
    reader: 'stopped',
    chart: null,
    preview: null,
    // ⚠ A refusal said in the lesson (an exit refused among them) is about a lesson that is gone.
    problem: null,
  });
  useSong.getState().setLoaded(null);
}

/**
 * ⛔ **Opens the lessons on `course`** — the course map's card (TASK-401): entered, and moved to
 * that course when it is not the one the bridge opened on.
 */
export async function enterCourse(course: string): Promise<void> {
  const lessons = useLessons.getState();
  if (!lessons.open) await lessons.enter();
  if (useLessons.getState().open) await useLessons.getState().pickCourse(course);
}

/**
 * The run let go: polling stopped, a demonstration or a take under way stopped with the bridge's
 * clock — and, with `close`, a run heard has its input closed (Halt, FR-164).
 */
function stop(close: boolean): void {
  stopPolling();
  letRapGo();
  const { take, heard: by, preview } = useLessons.getState();
  // A preview ends with the run's place: put back (Halt, another step), or — a run started —
  // given way to it (the bridge drops it as the run takes the stage).
  if (preview) {
    if (close) void useLessons.getState().leavePreview();
    else {
      useLessons.setState({ preview: null });
      setView(preview.view);
    }
  }
  const kind = take.kind;
  if (
    kind === 'watching' ||
    kind === 'countIn' ||
    kind === 'playing' ||
    kind === 'asking' ||
    kind === 'answering'
  )
    void stopTransport().catch(() => {});
  if (close && by) void closeListening('lesson');
  useLessons.setState(close ? { take: IDLE, heard: null } : { take: IDLE });
}

/** Read Aloud reading `text` from character `from`, at the learner's pace (or `pace`) and voice. */
export function readOn(text: string, from: number, pace?: number): void {
  const { setReader, setWord, course } = useLessons.getState();
  setReader('reading');
  void read(text, {
    from,
    pace: clampPace(pace ?? course?.readAloud.pace ?? 1),
    voice: course?.readAloud.voice ?? null,
    onWord: setWord,
    onEnd: () => {
      setReader('stopped');
      setWord(0);
    },
    // ⛔ TASK-404: no voice anywhere — the reader bar says so.
    onNoVoice: () => useLessons.setState({ voiceless: true }),
  });
}

/**
 * Read Aloud follows a preview's place (TASK-403): moved to `tick`, the step's text goes to the
 * sentence that goes with it — read on from there while it reads, else lit and held there.
 */
export function followPreview(tick: number): void {
  const { preview, course, reader, word } = useLessons.getState();
  const step = currentStep();
  if (!preview || !step?.text || !course?.readAloud.on) return;
  const at = sentenceForTick(step.text, tick, preview.length);
  // Still in the sentence it is at (a drag along the timeline moves every few frames).
  if (reader !== 'stopped' && at === sentenceAt(step.text, word)) return;
  if (reader === 'reading') {
    stopReading();
    readOn(step.text, at);
  } else useLessons.setState({ word: at, reader: at > 0 ? 'paused' : 'stopped' });
}

/** A making step's own id: its item's last part (`day-NNN/<id>`). */
function stepId(step: StepView): string {
  return (step.item ?? '').split('/').pop() ?? '';
}

/** A run judged: its outcome shown, the streak and the tempo carried on, the Day marked. */
function judged(outcome: LessonOutcome): void {
  const { course, day, heard: by } = useLessons.getState();
  useLessons.setState({
    take: { kind: 'judged', outcome },
    streak: outcome.streak,
    bpm: outcome.bpm,
  });
  // Judged: the bridge has closed the run's input.
  if (by) lessonInputClosed();
  if (outcome.dayPassed && course && day && !course.passed.includes(day.day))
    useLessons.setState({ course: { ...course, passed: [...course.passed, day.day] } });
}

/** ⚠ For the tests, which share one module between cases: nothing open, nothing polled. */
export function resetLessonsForTest(): void {
  stopPolling();
  stopRapPolling();
  if (keepReadAloud !== null) window.clearTimeout(keepReadAloud);
  if (keepNotebook !== null) window.clearTimeout(keepNotebook);
  keepReadAloud = null;
  keepNotebook = null;
  lastSaved = 0;
  lessonSeen = false;
  charts.clear();
  useLessons.setState(INITIAL);
}
