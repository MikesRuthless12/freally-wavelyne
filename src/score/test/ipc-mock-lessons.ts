/**
 * ⛔⛔ **THE LESSONS' STAND-IN, FOR THE PAGE'S TESTS** — Phase M5, TASK-401 to TASK-408. Never
 * imported by the app.
 *
 * ▶ Carried from Freally Handscore's `src/lib/ipc-mock-lessons.ts` at `7949472` — the part the
 * page's tests read: each course's map and the Days its golden holds (`ipc-lessons.json`, a cut of
 * Handscore's, the plugin's own answers), the learner's progress kept as the bridge keeps it (the
 * course open last, the place, the clocks, Read Aloud's choices, the notebook pages, the targets
 * marked intended, the Listen and Monitor switches — the latter Wavelyne's own `listen_monitor`),
 * the classics and the passages, the working
 * song's named versions, and Handscore's listening stand-in for every `listen_*` command
 * (`ipc-mock-listen.ts`).
 *
 * ⚠ **What it cannot do, it says it cannot**, as Handscore's did: a Day the golden does not hold is
 * refused with `bridge.badArgs`; a take is never judged (the store's own tests play the runs, each
 * with the answers it needs); a making step's Check finds what the golden's checks found, each
 * target not in them not yet met unless marked intended. `tts_speak` is refused (`bridge.unknown
 * Command`): the page's tests run where no voice speaks, as WebKitGTK does.
 *
 * ⛔ **The commands and their arguments are exactly Handscore's**, so a test against this is a test
 * of the shapes Wavelyne's bridge answers.
 */

import type {
  Arrangement,
  Clocks,
  MatchReport,
  PartKind,
  Place,
  ReadAloud,
} from '../../bindings/score';
import type {
  ClassicInfo,
  CourseView,
  DayView,
  FixtureInfo,
  FlowTakeStarted,
  FlowTakeStatus,
  ListenDevices,
  MakeChecked,
  MonitorAnswer,
  NotebookPage,
  NumberChartView,
  RappedTake,
  SongOpened,
  SongView,
} from '../lib/bridge-types';
import { BridgeRefusal, type InvokeArgs } from '../lib/ipc';
import { mockListen, type ListenBridge, type MockCall } from './ipc-mock-listen';
import LESSONS from './ipc-lessons.json';

interface Golden {
  courses: Record<string, CourseView>;
  days: DayView[];
  charts: Record<string, NumberChartView | null>;
  checks: Record<
    string,
    { target: string; pass: boolean; key: string; args: Record<string, string>; words: string[] }[]
  >;
}

const GOLDEN = LESSONS as unknown as Golden;

/** One course's part of the learner's progress. */
interface CourseProgress {
  passed: number[];
  place: Place | null;
  clocks: Clocks;
  intended: Record<string, string[]>;
}

/** The learner's progress and work, as the bridge keeps them. */
export interface LessonsMock {
  open: boolean;
  last: string;
  courses: Record<string, CourseProgress>;
  readAloud: ReadAloud;
  notebook: Record<string, string>;
  listen: Record<string, boolean>;
  monitor: Record<string, boolean>;
  versions: { name: string }[];
  /** What the arrangement holds: the producer's own project, or the lesson's scratch one. */
  project: 'producer' | 'lesson';
  /** The classic or the passage last loaded, and with the lessons open or not. */
  loaded: { id: string; open: boolean } | null;
  /**
   * A take rapped over the working song (`lessons_flow_take_*`): the syllables "heard" so far — a
   * test sets them — and whether its stop has settled once; `null`, none under way.
   */
  rap: { heard: number; settled: boolean } | null;
  /** The last take's syllables, kept for the step's Check (only until then). */
  rapped: number | null;
}

/** The syllables the stand-in's working song places, for a rapped take's timing. */
export const MOCK_RAP_SYLLABLES = 8;

const fresh = (): CourseProgress => ({
  passed: [],
  place: null,
  clocks: { perDay: {}, total: 0, daysPractised: [] },
  intended: {},
});

/** The classics the shelf lists: three of Handscore's 62, enough to search and open. */
export const MOCK_CLASSICS: ClassicInfo[] = [
  {
    id: 'fur-elise',
    title: 'Für Elise',
    credit: 'Ludwig van Beethoven',
    year: 1867,
    parts: ['melody', 'chords'],
    bars: 8,
    bpm: 72,
    loopTicks: 7680,
    notes: [
      [0, 240, 76],
      [240, 240, 75],
      [480, 240, 76],
    ],
    current: false,
  },
  {
    id: 'ode-to-joy',
    title: 'Ode to Joy',
    credit: 'Ludwig van Beethoven',
    year: 1824,
    parts: ['melody', 'chords'],
    bars: 8,
    bpm: 100,
    loopTicks: 7680,
    notes: [
      [0, 960, 64],
      [960, 960, 64],
      [1920, 960, 65],
    ],
    current: false,
  },
  {
    id: 'greensleeves',
    title: 'Greensleeves',
    credit: 'Traditional, 1580',
    year: 1580,
    parts: ['melody', 'chords'],
    bars: 16,
    bpm: 90,
    loopTicks: 15360,
    notes: [[0, 480, 69]],
    current: false,
  },
];

/** The passages the hands play (Handscore's four). */
export const MOCK_PASSAGES: FixtureInfo[] = ['scale', 'arpeggio', 'two-five-one', 'crossing'].map(
  (id, i) => ({
    id,
    name: id,
    loopTicks: 3840,
    notes: [[0, 480, 60 + i]],
    current: false,
  }),
);

const refuse = (command: string): never => {
  throw new BridgeRefusal({ key: 'bridge.badArgs', args: { command } });
};

/**
 * ⛔⛔ **A classic or a passage opened, answered in `open_song`'s shape** (`SongOpened`; Wavelyne's
 * `crates/wavelyne-app/src/score/lessons/classics.rs`): the tracks it made, the stage's reading of
 * the melody's, the melody check, and whether it went into a lesson. ▶ This answered `null` — so no
 * test saw the page hand the whole answer to `useSong.setLoaded` as a `Told` and throw, which the
 * closeout's release-window probe did (425.5b). ⚠ A classic's melody (every part but its chords) is
 * locked, as `matching::check` locks it; a passage is no classic and locks nothing.
 */
function songOpened(command: string, id: string, asLesson: boolean): SongOpened {
  const classic = command === 'classic_load' ? MOCK_CLASSICS.find((c) => c.id === id) : undefined;
  const passage = MOCK_PASSAGES.find((p) => p.id === id);
  const parts: PartKind[] = classic?.parts ?? ['melody'];
  const match: MatchReport = {
    locked: classic ? parts.filter((part) => part !== 'chords') : [],
    wholeSong: classic === undefined,
    matches: [],
    tiedTo: classic?.title ?? null,
    classic: classic !== undefined,
  };
  const tracks = parts.map((part, i) => ({ id: `track-${id}-${String(i)}`, name: part }));
  const followed = tracks.find((track) => track.name === 'melody') ?? tracks[0];
  const arrangement: Arrangement = {
    id: `song-${id}`,
    origin: classic ? { type: 'classic', id } : { type: 'hand' },
    bpm: classic?.bpm ?? 100,
    timeSig: [4, 4],
    keyRoot: 0,
    scale: 'major',
    bars: classic?.bars ?? 2,
    ppq: 480,
    voicing: 'playable',
    parts: [],
    loopTicks: classic?.loopTicks ?? passage?.loopTicks ?? 3840,
    lyrics: [],
  };
  return {
    loaded: followed
      ? {
          trackId: followed.id,
          stand: null,
          revision: `${id}-1`,
          arrangement,
          handPlan: null,
          match,
          racks: {},
          undo: false,
          redo: false,
          staged: 'new',
        }
      : null,
    match,
    tracks,
    asLesson,
  };
}

/** The course map as the bridge answers it: the golden's, with the learner's progress. */
function courseView(state: LessonsMock, id: string): CourseView {
  const map = GOLDEN.courses[id] ?? refuse('lessons_course');
  const own = (state.courses[id] ??= fresh());
  return {
    ...structuredClone(map),
    courses: map.courses.map((c) => ({
      ...c,
      passed: (state.courses[c.id] ?? fresh()).passed.length,
    })),
    passed: [...own.passed],
    place: own.place,
    placeText: own.place
      ? (GOLDEN.days.find((d) => d.course === id && d.day === own.place?.day)?.steps[own.place.step]
          ?.text ?? '')
      : '',
    clocks: structuredClone(own.clocks),
    readAloud: { ...state.readAloud },
    listen: state.listen[id] ?? false,
    // ⛔ Wavelyne's: the Monitor switch kept for the course.
    monitor: state.monitor[id] ?? false,
  };
}

/** The courses in the map's own order (each map lists them all). */
const COURSE_ORDER: string[] = (Object.values(GOLDEN.courses)[0]?.courses ?? []).map((c) => c.id);

/** ⛔ Wavelyne's `lessons_notebook_pages`: every page kept, by course, then Day, then step. */
function notebookPages(state: LessonsMock): NotebookPage[] {
  const rank = (course: string) => {
    const at = COURSE_ORDER.indexOf(course);
    return at < 0 ? COURSE_ORDER.length : at;
  };
  return Object.entries(state.notebook)
    .flatMap(([item, text]) => {
      const match = /^([^/]+)\/day-(\d+)\/(.+)$/.exec(item);
      if (!match || text.trim() === '') return [];
      const first = text.split('\n').find((line) => line.trim() !== '') ?? '';
      return [
        {
          course: match[1]!,
          day: Number(match[2]),
          step: match[3]!,
          preview: [...first.trim()].slice(0, 80).join(''),
        },
      ];
    })
    .sort(
      (a, b) =>
        rank(a.course) - rank(b.course) ||
        a.course.localeCompare(b.course) ||
        a.day - b.day ||
        a.step.localeCompare(b.step),
    );
}

const str = (args: InvokeArgs | undefined, key: string): string => {
  const value = args?.[key];
  return typeof value === 'string' ? value : refuse(key);
};
const num = (args: InvokeArgs | undefined, key: string): number => {
  const value = args?.[key];
  return typeof value === 'number' ? value : refuse(key);
};

/** The lessons' commands; `undefined` for any other (the caller refuses it as unknown). */
export function lessonsCommand(state: LessonsMock, command: string, args?: InvokeArgs): unknown {
  switch (command) {
    case 'lessons_enter':
      state.open = true;
      state.project = 'lesson';
      return courseView(state, state.last);
    case 'lessons_course': {
      const id = str(args, 'course');
      if (!GOLDEN.courses[id]) return refuse(command);
      state.last = id;
      return courseView(state, id);
    }
    case 'lessons_exit':
      state.open = false;
      state.project = 'producer';
      return null;
    case 'lessons_day': {
      const course = str(args, 'course');
      const day = num(args, 'day');
      return structuredClone(
        GOLDEN.days.find((d) => d.course === course && d.day === day) ?? refuse(command),
      );
    }
    case 'lessons_place_set': {
      const course = str(args, 'course');
      (state.courses[course] ??= fresh()).place = args?.place as Place;
      return null;
    }
    case 'lessons_read_aloud_set':
      state.readAloud = { ...(args as unknown as ReadAloud) };
      return null;
    case 'lessons_clock_add': {
      const own = (state.courses[str(args, 'course')] ??= fresh());
      const day = num(args, 'day');
      const seconds = num(args, 'seconds');
      own.clocks.perDay[day] = (own.clocks.perDay[day] ?? 0) + seconds;
      own.clocks.total += seconds;
      const today = num(args, 'today');
      if (!own.clocks.daysPractised.includes(today)) own.clocks.daysPractised.push(today);
      return structuredClone(own.clocks);
    }
    case 'lessons_chart':
      return GOLDEN.charts[`${str(args, 'style')}/${str(args, 'seed')}`] ?? null;
    case 'lessons_make_start': {
      const item = `${str(args, 'course')}/day-${String(num(args, 'day')).padStart(3, '0')}/${str(args, 'step')}`;
      return { text: state.notebook[item] ?? '' };
    }
    case 'lessons_notebook': {
      const item = `${str(args, 'course')}/day-${String(num(args, 'day')).padStart(3, '0')}/${str(args, 'step')}`;
      state.notebook[item] = str(args, 'text');
      return null;
    }
    case 'lessons_notebook_pages':
      if (args !== undefined && Object.keys(args).length > 0) return refuse(command);
      return notebookPages(state);
    case 'lessons_flow_take_start':
      // ⛔ Rap it (FR-161): only a lesson open, with Rap & Flow's Listen switch on.
      if (!state.open || state.listen.rap !== true) return refuse(command);
      state.rap = { heard: 0, settled: false };
      return { countIn: 0, stage: null } satisfies FlowTakeStarted;
    case 'lessons_flow_take_status':
      return (
        state.rap ? { state: 'rapping', heard: state.rap.heard } : { state: 'idle', heard: 0 }
      ) satisfies FlowTakeStatus;
    case 'lessons_flow_take_stop': {
      const rap = state.rap ?? refuse(command);
      // Its last syllables settle once, then it is timed.
      if (!rap.settled) {
        rap.settled = true;
        return { settling: 1 };
      }
      state.rap = null;
      state.rapped = rap.heard;
      const matched = Math.min(rap.heard, MOCK_RAP_SYLLABLES);
      return {
        rapped: {
          lean: 12,
          off: 18,
          heard: rap.heard,
          matched,
          syllables: MOCK_RAP_SYLLABLES,
          cells: [],
        } satisfies RappedTake,
      };
    }
    case 'lessons_intended': {
      const own = (state.courses[str(args, 'course')] ??= fresh());
      const step = str(args, 'step');
      const target = str(args, 'target');
      const list = new Set(own.intended[step] ?? []);
      if (args?.on === true) list.add(target);
      else list.delete(target);
      own.intended[step] = [...list];
      return [...list];
    }
    case 'lessons_make_check': {
      const course = str(args, 'course');
      const day = num(args, 'day');
      const step = str(args, 'step');
      const item = `${course}/day-${String(day).padStart(3, '0')}/${step}`;
      const own = (state.courses[course] ??= fresh());
      const intended = own.intended[step] ?? [];
      const found = (GOLDEN.checks[item] ?? []).map((f) => ({
        ...f,
        intended: intended.includes(f.target),
      }));
      const passed = found.length > 0 && found.every((f) => f.pass || f.intended);
      // ⛔ The last rapped take is kept for this Check, and only until it (FR-165).
      state.rapped = null;
      return { found, passed, dayPassed: false } satisfies MakeChecked;
    }
    case 'classics_list':
      return MOCK_CLASSICS.map((c) => ({ ...c, current: state.loaded?.id === c.id }));
    case 'fixtures_list':
      return MOCK_PASSAGES.map((p) => ({ ...p, current: state.loaded?.id === p.id }));
    case 'classic_load':
    case 'fixture_load': {
      const id = str(args, 'id');
      const shelf: { id: string }[] = command === 'classic_load' ? MOCK_CLASSICS : MOCK_PASSAGES;
      if (!shelf.some((s) => s.id === id)) return refuse(command);
      state.loaded = { id, open: state.open };
      return songOpened(command, id, state.open);
    }
    case 'song_versions':
      return state.versions.map((v) => v.name);
    case 'song_version_keep': {
      const name = str(args, 'name').trim();
      if (!name) return refuse(command);
      state.versions = [...state.versions.filter((v) => v.name !== name), { name }].slice(-12);
      return songView(state);
    }
    case 'song_version_diff':
      if (!state.versions[num(args, 'index')]) return refuse(command);
      return {
        title: null,
        words: [{ bar: 0, before: 'old line', now: 'new line' }],
        sections: [],
      };
    case 'song_version_restore':
      if (!state.versions[num(args, 'index')]) return refuse(command);
      return songView(state);
    case 'listen_set': {
      // The Listen switch, per course, noted here; the answer is the listening stand-in's.
      const courses = args?.courses as Record<string, boolean> | undefined;
      if (courses) Object.assign(state.listen, courses);
      return undefined;
    }
    case 'listen_monitor': {
      // ⛔ Wavelyne's own (TASK-405): a course's Monitor switch, kept — and, a lesson open, its
      // track routed (the stand-in routes nothing: no track, no amp).
      const course = str(args, 'course');
      const on = args?.on;
      if (typeof on !== 'boolean' || !GOLDEN.courses[course]) return refuse(command);
      if (on) state.monitor[course] = true;
      else delete state.monitor[course];
      if (!state.open)
        throw new BridgeRefusal({ key: 'listen.failed', args: { reason: 'no lesson is open' } });
      return {
        monitor: { ...state.monitor },
        course,
        on,
        track: null,
        input: null,
        monitoring: false,
        amp: false,
      } satisfies MonitorAnswer;
    }
    default:
      return undefined;
  }
}

/** What a song command answers: the versions' names. */
function songView(state: LessonsMock): SongView {
  return {
    doc: null,
    versions: state.versions.map((v) => v.name),
    canUndo: false,
    canRedo: false,
    stage: null,
  };
}

/** A fresh learner: nothing passed, the piano open last, every switch off. */
export function lessonsState(): LessonsMock {
  return {
    open: false,
    last: 'piano',
    courses: {},
    readAloud: { on: false, voice: null, pace: 1 },
    notebook: {},
    listen: {},
    monitor: {},
    versions: [],
    project: 'producer',
    loaded: null,
    rap: null,
    rapped: null,
  };
}

/** A mocked bridge's lessons: its state, the asks made, and the `invoke` to route a test's `lib/ipc` to. */
export interface LessonsBridge {
  readonly state: LessonsMock;
  readonly listen: ListenBridge;
  readonly calls: MockCall[];
  readonly invoke: <T>(command: string, args?: InvokeArgs) => Promise<T>;
  /** The asks of `command`, in order. */
  sent(command: string): (InvokeArgs | undefined)[];
}

/**
 * ⛔ **The dispatcher a test routes `invoke` to**: the lessons' commands here, the listening ones
 * to Handscore's listening stand-in, anything else refused as unknown — each ask kept, each answer
 * a copy.
 */
export function mockLessons(): LessonsBridge {
  const state = lessonsState();
  const listen = mockListen();
  const calls: MockCall[] = [];
  return {
    state,
    listen,
    calls,
    invoke: <T>(command: string, args?: InvokeArgs): Promise<T> => {
      calls.push(args === undefined ? { command } : { command, args });
      let answer: unknown;
      try {
        answer = lessonsCommand(state, command, args);
      } catch (error) {
        return Promise.reject(
          error instanceof BridgeRefusal
            ? error
            : new BridgeRefusal({ key: 'bridge.badArgs', args: { command } }),
        );
      }
      if (answer !== undefined) return Promise.resolve(structuredClone(answer) as T);
      // ⛔ The settings as Wavelyne's bridge keeps them: Handscore's, with the Monitor switch.
      if (command === 'listen_devices')
        return listen.invoke<ListenDevices>(command, args).then(
          (devices) =>
            ({
              ...devices,
              settings: { ...devices.settings, monitor: { ...state.monitor } },
            }) as T,
        );
      if (command.startsWith('listen_')) return listen.invoke<T>(command, args);
      return Promise.reject(new BridgeRefusal({ key: 'bridge.unknownCommand', args: { command } }));
    },
    sent: (command) => calls.filter((c) => c.command === command).map((c) => c.args),
  };
}
