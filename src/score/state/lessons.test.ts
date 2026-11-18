/**
 * ⛔⛔ **THE LESSONS' STORE** — Phase M5, TASK-401 to TASK-405 (the page's half).
 *
 * ▶ Carried from Freally Handscore's `src/state/lessons.test.ts` at `7949472` — the place to
 * continue from, the stage's guides, a run heard, Show me — with Wavelyne's changes held:
 *
 * - ⛔ a making step opens Wavelyne's own tools (TASK-402): the mixer the way its key opens it,
 *   the Lyric Lane and its flow grid, the stage for a step that plays;
 * - ⛔ entering parks the producer's project and leaving puts it back (TASK-400's answer): the page
 *   re-reads the project after each, and a refused enter (a room shared) is said, nothing opened;
 * - ⛔ the Monitor switch: off by default, per course, through `listen_set`, and put back when the
 *   bridge refuses it;
 * - a refusal is kept in the store (`problem`), Handscore's session toast gone.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ProjectSummary } from '../../bindings/ProjectSummary';
import type { ListenKind } from '../../bindings/score';
import { useLyricCraft } from '../../lyrics/craft';
import { resetViewsForTest, useStageShot } from '../../stage/views';
import { resetLyricLaneAskForTest, useLyricLaneAsk } from '../../state/lyricLane';
import { useProject } from '../../state/seam';
import type { CourseView, DayView, ListenStatus } from '../lib/bridge-types';
import type { BridgeError } from '../lib/ipc';
import type * as IpcModule from '../lib/ipc';
import {
  COURSES,
  enterCourse,
  inDrumLesson,
  inGuitarLesson,
  inKitLesson,
  labelFade,
  litKeys,
  neckGuide,
  padsGuide,
  POLL_MS,
  resetLessonsForTest,
  toolOf,
  useLessons,
  type TakeState,
} from './lessons';
import { CLOSED, resetListen, useListen } from './listen';

vi.mock('../lib/ipc', async (actual) => ({
  ...(await actual<typeof IpcModule>()),
  invoke: vi.fn(),
}));
const { invoke, BridgeRefusal } = await import('../lib/ipc');

// ⛔ The project's own re-reads and the panels' doors, watched: the store calls them, and what
// they do is their own modules' (each tested there).
const { projectChanged, forgetLoadedContent, refreshProject, showPanel } = vi.hoisted(() => ({
  projectChanged: vi.fn(async () => {}),
  forgetLoadedContent: vi.fn(),
  refreshProject: vi.fn(async () => {}),
  showPanel: vi.fn(),
}));
vi.mock('../../state/arrangement', () => ({ projectChanged, forgetLoadedContent }));
vi.mock('../../state/project', () => ({ refreshProject }));
vi.mock('../../state/layout', () => ({ showPanel }));

const step = (kind: DayView['steps'][number]['kind']) => ({
  kind,
  text: 'Sit on the front half of the bench, feet flat on the floor.',
  exercise: null,
  view: null,
  slow: false,
  memory: false,
  reps: 0,
  seconds: null,
  item: null,
  tool: null,
  targets: [],
  minutes: null,
  start: null,
  made: false,
  intended: [],
});

const DAY: DayView = {
  course: 'piano',
  day: 12,
  title: 'The thumb passes under',
  minutes: 30,
  review: false,
  checkpoint: false,
  steps: [step('read'), step('read'), step('read'), step('read')],
  exercises: [],
};

const course = (place: CourseView['place']): CourseView => ({
  course: 'piano',
  courses: [],
  sections: [{ id: 'beginner', first: 1, last: 90 }],
  days: [],
  passed: [],
  place,
  placeText: '',
  clocks: { perDay: {}, total: 0, daysPractised: [] },
  readAloud: { on: true, voice: null, pace: 1 },
});

/** A mocked `invoke` answering as `answer` does (each answer a settled promise). */
const answering =
  (answer: (command: string, args?: unknown) => unknown) =>
  (command: string, args?: unknown): Promise<never> =>
    Promise.resolve(answer(command, args) as never);

/** The places sent to the bridge, in order. */
const placesSent = () =>
  vi
    .mocked(invoke)
    .mock.calls.filter(([command]) => command === 'lessons_place_set')
    .map(([, args]) => (args as { place: { day: number; step: number; word: number } }).place);

afterEach(() => {
  vi.mocked(invoke).mockReset();
  projectChanged.mockClear();
  forgetLoadedContent.mockClear();
  refreshProject.mockClear();
  showPanel.mockClear();
  resetLessonsForTest();
  resetViewsForTest();
  resetLyricLaneAskForTest();
});

describe('the place to continue from (TASK-401)', () => {
  it('is saved as it changes: a Day opened, a step moved to, the reader paused on a word', async () => {
    vi.mocked(invoke).mockImplementation(
      answering((command: string) => (command === 'lessons_day' ? DAY : null)),
    );
    const lessons = useLessons.getState();
    await lessons.openDay(12, 2, 0);
    useLessons.getState().goStep(3);
    useLessons.getState().setWord(41);
    useLessons.getState().setReader('paused');
    expect(placesSent().map((p) => [p.day, p.step, p.word])).toEqual([
      [12, 2, 0],
      [12, 3, 0],
      [12, 3, 41],
    ]);
  });

  it('opens where it was, the word held, with the hand, bars, tempo and view it had', async () => {
    vi.mocked(invoke).mockImplementation(
      answering((command: string) => (command === 'lessons_day' ? DAY : null)),
    );
    useLessons.setState({
      course: course({
        day: 12,
        step: 2,
        word: 40,
        bars: [3, 4],
        tempo: 72,
        hand: 'left',
        view: 'top',
      }),
    });
    await useLessons.getState().resume();
    const s = useLessons.getState();
    expect([s.day?.day, s.step, s.word, s.reader]).toEqual([12, 2, 40, 'paused']);
    expect(s.practice).toEqual({ hands: 'left', from: 3, to: 4, bpm: 72 });
    expect(useStageShot.getState().view).toBe('top');
  });
});

describe('⛔⛔ the producer’s project parked, and swapped back (TASK-400’s answer)', () => {
  it('enters: the project re-read, the stage shown, Day 1 opened the first time', async () => {
    vi.mocked(invoke).mockImplementation(
      answering((command: string) => {
        if (command === 'lessons_enter') return course(null);
        if (command === 'lessons_day') return { ...DAY, day: 1 };
        return null;
      }),
    );
    await useLessons.getState().enter();
    const s = useLessons.getState();
    expect(s.open).toBe(true);
    expect(s.day?.day).toBe(1);
    // The scratch project is in the producer's place: every view reads it again.
    expect(forgetLoadedContent).toHaveBeenCalled();
    expect(projectChanged).toHaveBeenCalled();
    expect(refreshProject).toHaveBeenCalled();
    expect(showPanel).toHaveBeenCalledWith('stage');
  });

  it('⛔ is refused while a room is shared: said, nothing opened, the project never re-read', async () => {
    const refusal: BridgeError = { key: 'lessons.roomShared' };
    vi.mocked(invoke).mockRejectedValue(new BridgeRefusal(refusal));
    await useLessons.getState().enter();
    const s = useLessons.getState();
    expect(s.open).toBe(false);
    // ⚠ The command named beside it (BR11), so a key no catalogue holds still says which.
    expect(s.problem).toEqual({ ...refusal, args: { command: 'lessons_enter' } });
    expect(projectChanged).not.toHaveBeenCalled();
  });

  it('⛔ with nothing behind the page, says the lessons cannot be reached', async () => {
    vi.mocked(invoke).mockRejectedValue(new Error('no bridge'));
    await useLessons.getState().enter();
    expect(useLessons.getState().problem).toEqual({
      key: 'bridge.unavailable',
      args: { command: 'lessons_enter' },
    });
  });

  it('exits: lessons_exit asked, the place kept first, the project re-read, nothing left open', async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    useLessons.setState({ open: true, course: course(null), day: DAY, step: 1 });
    await useLessons.getState().exit();
    const asked = vi.mocked(invoke).mock.calls.map(([command]) => command);
    expect(asked.indexOf('lessons_place_set')).toBeLessThan(asked.indexOf('lessons_exit'));
    expect(asked).toContain('lessons_exit');
    const s = useLessons.getState();
    expect([s.open, s.day, s.take.kind]).toEqual([false, null, 'idle']);
    expect(projectChanged).toHaveBeenCalled();
  });

  it('⛔⛔ a refused exit keeps the band: the lesson still holds the arrangement, and why is said', async () => {
    // ▶ 425.2: `exit()` dropped the band (`open: false`) whatever `lessons_exit` answered, as
    // Handscore's did — and a refused one leaves the producer's project parked, the lesson's
    // scratch project in the arrangement, with no *Back to my project* left to press.
    vi.mocked(invoke).mockImplementation((command: string) =>
      command === 'lessons_exit'
        ? Promise.reject(new Error('the road went'))
        : Promise.resolve(null),
    );
    useLessons.setState({ open: true, course: course(null), day: DAY, step: 1, reader: 'reading' });
    await useLessons.getState().exit();
    const s = useLessons.getState();
    expect(s.open, '⛔ the band went with the lesson still open').toBe(true);
    // ⛔ 425.2's last pass: the reading was stopped on the way out, so its key says so — it went
    // on showing Pause over a silent reader, its first press doing nothing to hear.
    expect(s.reader).toBe('stopped');
    expect(s.problem).toEqual({ key: 'bridge.unavailable', args: { command: 'lessons_exit' } });
    // Nothing was swapped: no view reads the project again, the Day still there to go on with.
    expect(projectChanged).not.toHaveBeenCalled();
    expect(s.day).toBe(DAY);
    // ⚠ And *Back to my project* asked again, answered: out, the refusal no longer the news.
    vi.mocked(invoke).mockResolvedValue(null);
    await useLessons.getState().exit();
    expect([useLessons.getState().open, useLessons.getState().problem]).toEqual([false, null]);
    expect(projectChanged).toHaveBeenCalled();
  });

  it('⛔ the bridge’s own refusal of an exit is said as it came', async () => {
    const refusal: BridgeError = { key: 'bridge.refused', args: { command: 'lessons_exit' } };
    vi.mocked(invoke).mockImplementation((command: string) =>
      command === 'lessons_exit'
        ? Promise.reject(new BridgeRefusal(refusal))
        : Promise.resolve(null),
    );
    useLessons.setState({ open: true, course: course(null), day: DAY, step: 1 });
    await useLessons.getState().exit();
    expect([useLessons.getState().open, useLessons.getState().problem]).toEqual([true, refusal]);
  });

  it('opens a course from the map: entered, then moved to it', async () => {
    vi.mocked(invoke).mockImplementation(
      answering((command: string, args?: unknown) => {
        if (command === 'lessons_enter') return { ...course(null), place: { day: 3 } };
        if (command === 'lessons_course')
          return { ...course(null), course: (args as { course: string }).course };
        if (command === 'lessons_day') return { ...DAY, course: 'bass', day: 1 };
        return null;
      }),
    );
    await enterCourse('bass');
    expect(vi.mocked(invoke)).toHaveBeenCalledWith('lessons_course', { course: 'bass' });
    expect(useLessons.getState().course?.course).toBe('bass');
  });

  it('names the twenty-four courses in the map’s order', () => {
    expect([...COURSES]).toEqual([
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
      'keys',
      'reeds',
      'folkstrings',
      'harp',
      'mallets',
      'bowed',
      'woodwinds',
      'brass',
      'handpercussion',
    ]);
  });
});

describe('⛔⛔ a lesson Rust left through another door (425.2, HR6 + AR17)', () => {
  // ▶ File ▸ New, Open, Open read-only, a room's snapshot or adopt, sharing turned on and a
  // recovery each leave the lesson in Rust (HR4) — and nothing told the page: the panel stayed
  // open, its band said the producer's project was set aside (no longer true), and every lesson
  // command went to a session with no lesson. The page re-reads the project after each of those
  // doors, and the summary says whether a lesson is open (`ProjectSummary.lesson`).
  const summary = (lesson: boolean): ProjectSummary =>
    ({
      name: lesson ? 'Lesson' : 'Untitled',
      path: null,
      dirty: false,
      ...(lesson ? { lesson: { producer: 'My song', producerDirty: true } } : {}),
    }) as ProjectSummary;

  const inALesson = () => {
    useLessons.setState({ open: true, course: course(null), day: DAY, step: 2 });
    useProject.setState({ summary: summary(true) });
  };

  afterEach(() => {
    useProject.setState({ summary: undefined });
  });

  it('⛔⛔ closes the lesson on the page once the project read back has none: the band goes, the courses shown', () => {
    vi.mocked(invoke).mockResolvedValue(null);
    inALesson();
    useProject.setState({ summary: summary(false) });
    const s = useLessons.getState();
    expect([s.open, s.day, s.take.kind, s.reader], '⛔ the band stayed').toEqual([
      false,
      null,
      'idle',
      'stopped',
    ]);
    // ⚠ The learner's place is kept, as *Back to my project* keeps it.
    expect(placesSent().map((p) => [p.day, p.step])).toEqual([[12, 2]]);
    // ⛔ Rust has already left: it is not asked to again, and nothing is re-read twice.
    const asked = vi.mocked(invoke).mock.calls.map(([command]) => command);
    expect(asked).not.toContain('lessons_exit');
    expect(projectChanged).not.toHaveBeenCalled();
  });

  it('⚠ leaves a lesson the project still has alone — another read back, a fader moved', () => {
    vi.mocked(invoke).mockResolvedValue(null);
    inALesson();
    useProject.setState({ summary: { ...summary(true), dirty: true } });
    expect(useLessons.getState().open).toBe(true);
    expect(useLessons.getState().day).toBe(DAY);
  });

  it('⚠ is not fooled by a project read before the lesson’s own came back', () => {
    // Entering: the store opens before the summary that says so lands, and a read already on its
    // way (the producer's project) may land first. Only a lesson the page has seen can be left.
    vi.mocked(invoke).mockResolvedValue(null);
    useLessons.setState({ open: true, course: course(null), day: DAY, step: 2 });
    useProject.setState({ summary: summary(false) });
    expect(useLessons.getState().open).toBe(true);
    useProject.setState({ summary: summary(true) });
    expect(useLessons.getState().open).toBe(true);
  });

  it('⛔ keeps the refused-exit rule: the band stays while the project still says a lesson', async () => {
    vi.mocked(invoke).mockImplementation((command: string) =>
      command === 'lessons_exit'
        ? Promise.reject(new Error('the road went'))
        : Promise.resolve(null),
    );
    inALesson();
    await useLessons.getState().exit();
    // Nothing was swapped: the project read back (as any other door would) still has the lesson.
    useProject.setState({ summary: { ...summary(true), dirty: true } });
    expect(useLessons.getState().open, '⛔ the band went with the lesson still open').toBe(true);
    expect(useLessons.getState().problem).toEqual({
      key: 'bridge.unavailable',
      args: { command: 'lessons_exit' },
    });
    // ⚠ And then File ▸ New: the lesson goes, and the refusal about an exit with it.
    useProject.setState({ summary: summary(false) });
    expect([useLessons.getState().open, useLessons.getState().problem]).toEqual([false, null]);
  });

  it('⚠ a lesson left by Back to my project is not closed twice', async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    inALesson();
    await useLessons.getState().exit();
    vi.mocked(invoke).mockClear();
    useProject.setState({ summary: summary(false) });
    expect(useLessons.getState().open).toBe(false);
    expect(vi.mocked(invoke)).not.toHaveBeenCalled();
  });
});

describe('⛔ a making step opens Wavelyne’s own tools (TASK-402)', () => {
  const make = (tool: 'lyrics' | 'flow' | 'mixer' | 'song' | 'notebook') => ({
    ...step('make'),
    item: `x/day-001/${tool}`,
    tool,
  });

  it('maps each of Handscore’s tools to Wavelyne’s', () => {
    expect(toolOf(make('song'))).toBe('arrangement');
    expect(toolOf(make('lyrics'))).toBe('lyrics');
    expect(toolOf(make('flow'))).toBe('flow');
    expect(toolOf(make('mixer'))).toBe('mixer');
    expect(toolOf(make('notebook'))).toBe('notebook');
    expect(toolOf(step('try'))).toBe('stage');
    expect(toolOf(null)).toBe('stage');
  });

  it('opens the mixer the way its key does, and the Lyric Lane and its flow grid', async () => {
    vi.mocked(invoke).mockImplementation(
      answering((command: string) =>
        command === 'lessons_day'
          ? {
              ...DAY,
              course: 'lyrics',
              steps: [step('read'), make('lyrics'), make('flow'), make('mixer')],
            }
          : null,
      ),
    );
    useLyricCraft.setState({ flow: false });
    await useLessons.getState().openDay(1, 0, 0);
    expect(showPanel).toHaveBeenLastCalledWith('stage');
    expect(useLyricLaneAsk.getState().asked).toBe(0);
    useLessons.getState().goStep(1);
    expect(useLyricLaneAsk.getState().asked).toBe(1);
    expect(useLyricCraft.getState().flow).toBe(false);
    useLessons.getState().goStep(2);
    expect(useLyricLaneAsk.getState().asked).toBe(2);
    expect(useLyricCraft.getState().flow).toBe(true);
    useLessons.getState().goStep(3);
    expect(showPanel).toHaveBeenLastCalledWith('mixer');
  });

  it('keeps the notebook page a moment after the typing stops', async () => {
    vi.useFakeTimers();
    vi.mocked(invoke).mockResolvedValue(null);
    try {
      useLessons.setState({
        day: { ...DAY, steps: [make('notebook')] },
        step: 0,
        course: course(null),
      });
      useLessons.getState().setNotebook('A');
      useLessons.getState().setNotebook('AB');
      await vi.advanceTimersByTimeAsync(700);
      const pages = vi.mocked(invoke).mock.calls.filter(([c]) => c === 'lessons_notebook');
      expect(pages).toEqual([
        ['lessons_notebook', { course: 'piano', day: 12, step: 'notebook', text: 'AB' }],
      ]);
    } finally {
      vi.useRealTimers();
    }
  });

  it('⛔ says why a notebook page was not kept — never lets the words go quietly', async () => {
    // ▶ 425.2: a refused `lessons_notebook` (a page past the bridge's 20 KiB, nothing behind the
    // page) was swallowed: the learner typed on, nothing kept, nothing said.
    vi.useFakeTimers();
    const refusal: BridgeError = { key: 'bridge.badArgs', args: { command: 'lessons_notebook' } };
    vi.mocked(invoke).mockRejectedValue(new BridgeRefusal(refusal));
    try {
      useLessons.setState({
        day: { ...DAY, steps: [make('notebook')] },
        step: 0,
        course: course(null),
      });
      useLessons.getState().setNotebook('A page too long to keep');
      await vi.advanceTimersByTimeAsync(700);
      expect(useLessons.getState().problem).toEqual(refusal);
      // ⚠ The words stay in the page, to keep once the cause is put right.
      expect(useLessons.getState().notebook).toBe('A page too long to keep');
      // ⛔ 425.2's last pass: put right and kept, the refusal is no longer the news — its line
      // went on saying the page was not kept after it had been.
      vi.mocked(invoke).mockResolvedValue(null);
      useLessons.getState().setNotebook('A page');
      await vi.advanceTimersByTimeAsync(700);
      expect(useLessons.getState().problem).toBeNull();
      // …and a refusal of something else is left as it is.
      const other: BridgeError = { key: 'bridge.refused', args: { command: 'lessons_day' } };
      useLessons.setState({ problem: other });
      useLessons.getState().setNotebook('A page, again');
      await vi.advanceTimersByTimeAsync(700);
      expect(useLessons.getState().problem).toEqual(other);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('the stage in a lesson (FR-096, FR-098)', () => {
  it('lights Wait mode’s keys only, and the same nothing each time outside it', () => {
    expect(litKeys({ take: { kind: 'waiting', next: [61, 63], wrong: null } })).toEqual([61, 63]);
    expect(litKeys({ take: { kind: 'idle' } })).toBe(litKeys({ take: { kind: 'playing' } }));
  });

  it('shows the key names whole for two weeks of Days passed, gone by sixty, and all of them outside', () => {
    expect(labelFade(null)).toBe(1);
    expect(labelFade(0)).toBe(1);
    expect(labelFade(14)).toBe(1);
    expect(labelFade(37)).toBeCloseTo(0.5);
    expect(labelFade(60)).toBe(0);
    expect(labelFade(90)).toBe(0);
  });

  it('guides the pads: Wait’s next and its wrong one, the tempo’s, nothing else', () => {
    const notes = [36, 38, 42, 46];
    expect(padsGuide({ kind: 'waiting', next: [38, 46], wrong: 42 }, notes)).toEqual({
      guiding: { mode: 'wait', next: [1, 3] },
      wrong: [2],
    });
    expect(padsGuide({ kind: 'playing' }, notes)).toEqual({
      guiding: { mode: 'tempo' },
      wrong: [],
    });
    expect(padsGuide({ kind: 'idle' }, notes)).toEqual({ guiding: { mode: 'off' }, wrong: [] });
  });
});

describe('the drum courses on stage (FR-143, FR-155)', () => {
  const view = (id: string) => ({ course: id }) as unknown as CourseView;
  it('puts the pads up for finger drumming and the kit for the drum-kit course, only in a lesson', () => {
    expect(inDrumLesson({ open: true, course: view('fingerdrumming') })).toBe(true);
    expect(inKitLesson({ open: true, course: view('fingerdrumming') })).toBe(false);
    expect(inKitLesson({ open: true, course: view('drumkit') })).toBe(true);
    expect(inDrumLesson({ open: true, course: view('drumkit') })).toBe(false);
    expect(inKitLesson({ open: false, course: view('drumkit') })).toBe(false);
    expect(inKitLesson({ open: true, course: null })).toBe(false);
  });
});

describe('a guitar lesson’s dots on the neck', () => {
  const view = (id: string) => ({ course: id }) as unknown as CourseView;
  it('guides only the fretted courses: Wait mode’s next notes, the coming ones, the whole shape', () => {
    expect(inGuitarLesson({ open: true, course: view('guitar') })).toBe(true);
    expect(inGuitarLesson({ open: true, course: view('classicalguitar') })).toBe(true);
    // ⛔ The bass course shows its dots too (`LEFT-FOR-M4.md`: Handscore's upright test).
    expect(inGuitarLesson({ open: true, course: view('bass') })).toBe(true);
    expect(inGuitarLesson({ open: true, course: view('piano') })).toBe(false);
    expect(inGuitarLesson({ open: false, course: view('guitar') })).toBe(false);
    const waiting: TakeState = { kind: 'waiting', next: [64, 67], wrong: null };
    expect(neckGuide(waiting, false, 750)).toEqual({ mode: 'next', pitches: [64, 67] });
    // From memory Wait mode's notes are already hidden (none to wait for), and nothing else shows.
    expect(neckGuide({ kind: 'waiting', next: [], wrong: null }, true, 750)).toEqual({
      mode: 'off',
    });
    for (const kind of ['watching', 'playing'] as const) {
      expect(neckGuide({ kind }, false, 750)).toEqual({ mode: 'tempo', leadMs: 750 });
      expect(neckGuide({ kind }, true, 750)).toEqual({ mode: 'off' });
    }
    expect(neckGuide({ kind: 'idle' }, false, 750)).toEqual({ mode: 'whole' });
  });
});

describe('a run heard (FR-164, TASK-405)', () => {
  const ITEM = 'day-001/two-blacks-rh';
  const HEARD_DAY: DayView = {
    ...DAY,
    day: 1,
    steps: [{ ...step('timed'), exercise: ITEM, reps: 3 }],
    exercises: [
      {
        item: ITEM,
        tempo: 60,
        meter: [4, 4],
        hands: 'right',
        bars: 2,
        ladder: null,
        lead: false,
        given: false,
        listens: 'notes',
      },
    ],
  };
  const OUTCOME = {
    summary: { notes: 100, timing: 100, good: [], issues: [], next: null, heard: true },
    correct: true,
    streak: 1,
    reps: 3,
    passed: false,
    eased: false,
    bpm: 60,
    dayPassed: false,
  };
  /** The piano course, which listens by its notes, its switch as given. */
  const listeningCourse = (listen: boolean, listens: ListenKind | null = 'notes'): CourseView => ({
    ...course(null),
    courses: [{ id: 'piano', after: null, days: 400, passed: 0, listens }],
    listen,
  });
  const OPEN: ListenStatus = { ...CLOSED, open: true, purpose: 'lesson', kind: 'notes' };
  let stops = 0;
  /** What the bridge says the run is heard by (it reads the course's switch itself). */
  let heardBy: ListenKind | null = 'notes';
  /** Why the course's input could not be opened, if it could not. */
  let failedWith: BridgeError | null = null;

  beforeEach(() => {
    stops = 0;
    heardBy = 'notes';
    failedWith = null;
    vi.mocked(invoke).mockImplementation(
      answering((command: string) => {
        switch (command) {
          case 'lessons_show':
            return {
              loaded: null,
              bpm: 60,
              reps: 3,
              streak: 0,
              next: null,
              countIn: 960,
              length: 7680,
              listen: heardBy,
              listenFailed: failedWith,
            };
          case 'listen_status':
            return useLessons.getState().heard ? OPEN : CLOSED;
          case 'listen_close':
            return CLOSED;
          case 'lessons_take_status':
            return { state: 'playing', beatsLeft: 0, tick: 7679, length: 7680 };
          case 'lessons_take_stop':
            stops += 1;
            return stops === 1 ? { settling: 500 } : OUTCOME;
          default:
            return null;
        }
      }),
    );
  });
  afterEach(() => {
    vi.useRealTimers();
    resetListen();
  });

  const shownWith = () =>
    vi
      .mocked(invoke)
      .mock.calls.filter(([command]) => command === 'lessons_show')
      .map(([, args]) => args as Record<string, unknown>);

  it('leaves the switch to the bridge, and is heard as the bridge says', async () => {
    for (const by of ['notes', null] as const) {
      heardBy = by;
      useLessons.setState({ course: listeningCourse(true), day: HEARD_DAY, step: 0 });
      await useLessons.getState().start();
      // The bridge reads the course's switch itself: the page never sends it.
      expect(shownWith().at(-1)).not.toHaveProperty('listen');
      expect(useLessons.getState().heard).toBe(by);
      useLessons.getState().halt();
    }
  });

  it('plays the run on the keys, and says why, when the input cannot be opened', async () => {
    heardBy = null;
    failedWith = { key: 'listen.failed', args: { reason: 'no input device' } };
    useLessons.setState({ course: listeningCourse(true), day: HEARD_DAY, step: 0 });
    await useLessons.getState().start();
    expect(useLessons.getState().problem).toMatchObject({
      key: 'listen.failed',
      args: { reason: 'no input device' },
    });
    expect(useLessons.getState().heard).toBeNull();
    expect(useLessons.getState().take.kind).not.toBe('idle');
    useLessons.getState().halt();
  });

  it('reads the light once the bridge hears the run, and closes the input at Halt', async () => {
    useLessons.setState({ course: listeningCourse(true), day: HEARD_DAY, step: 0 });
    await useLessons.getState().start();
    expect(useLessons.getState().heard).toBe('notes');
    expect(useListen.getState().wanted).toBe('lesson');
    await vi.waitFor(() => expect(useListen.getState().status.open).toBe(true));
    useLessons.getState().halt();
    expect(invoke).toHaveBeenCalledWith('listen_close', { purpose: 'lesson' });
    expect(useLessons.getState().heard).toBeNull();
  });

  it('waits for a take heard to settle, then asks again and shows it judged by ear', async () => {
    vi.useFakeTimers();
    useLessons.setState({ course: listeningCourse(true), day: HEARD_DAY, step: 0 });
    await useLessons.getState().start();
    // The take plays through: its end asked for, the bridge says to wait.
    await vi.advanceTimersByTimeAsync(POLL_MS + 10);
    expect(stops).toBe(1);
    expect(useLessons.getState().take.kind).toBe('playing');
    await vi.advanceTimersByTimeAsync(400);
    expect(stops, 'not before it has settled').toBe(1);
    await vi.advanceTimersByTimeAsync(200);
    expect(stops).toBe(2);
    const take = useLessons.getState().take;
    expect(take.kind).toBe('judged');
    expect(take.kind === 'judged' && take.outcome.summary.heard).toBe(true);
  });

  it('keeps the Listen switch for the course on this computer', async () => {
    useLessons.setState({ course: listeningCourse(false) });
    await useLessons.getState().setListen(true);
    expect(invoke).toHaveBeenCalledWith('listen_set', { courses: { piano: true } });
    expect(useLessons.getState().course?.listen).toBe(true);
  });

  it('⛔ goes back, and says why, when the bridge refuses to keep it', async () => {
    // ▶ 425.2: it stayed shown on (Handscore's own), while the bridge — whose switch the run
    // reads — kept it off: the switch said *Listen* over a run played on the keys. The Monitor
    // switch's rule: never shown on while nothing is heard.
    const refusal: BridgeError = { key: 'bridge.badArgs', args: { command: 'listen_set' } };
    vi.mocked(invoke).mockRejectedValue(new BridgeRefusal(refusal));
    useLessons.setState({ course: listeningCourse(false) });
    await useLessons.getState().setListen(true);
    expect(useLessons.getState().course?.listen, '⛔ shown on, kept off').toBe(false);
    expect(useLessons.getState().problem).toEqual(refusal);
  });
});

describe('⛔⛔ the Monitor switch (TASK-400’s answer, TASK-405)', () => {
  /** `listen_monitor`'s answer, as Wavelyne's bridge gives it (`score/listen/`). */
  const answered = (monitor: Record<string, boolean>, course: string, on: boolean) => ({
    monitor,
    course,
    on,
    track: on ? '7' : null,
    input: on ? 0 : null,
    monitoring: on,
    amp: on && (course === 'guitar' || course === 'bass'),
  });

  it('is off by default: a course nothing has said about is not monitored', () => {
    useLessons.setState({ course: course(null) });
    expect(useLessons.getState().monitored).toEqual({});
  });

  it('is kept per course through Wavelyne’s listen_monitor, the lesson’s track re-read', async () => {
    vi.mocked(invoke).mockImplementation(
      answering((_command: string, args?: unknown) => {
        const { course: id, on } = args as { course: string; on: boolean };
        return answered(on ? { [id]: true } : {}, id, on);
      }),
    );
    useLessons.setState({ course: { ...course(null), course: 'guitar' } });
    await useLessons.getState().setMonitor(true);
    expect(invoke).toHaveBeenCalledWith('listen_monitor', { course: 'guitar', on: true });
    expect(useLessons.getState().monitored.guitar).toBe(true);
    // The lesson's track changed under the mixer: it is read again.
    expect(projectChanged).toHaveBeenCalled();
    await useLessons.getState().setMonitor(false);
    expect(invoke).toHaveBeenLastCalledWith('listen_monitor', { course: 'guitar', on: false });
    expect(useLessons.getState().monitored.guitar).toBe(false);
  });

  it('⛔ goes back off, and says why, when the bridge refuses it', async () => {
    const refusal: BridgeError = { key: 'listen.failed', args: { reason: 'no lesson is open' } };
    vi.mocked(invoke).mockRejectedValue(new BridgeRefusal(refusal));
    useLessons.setState({ course: { ...course(null), course: 'bass' } });
    await useLessons.getState().setMonitor(true);
    expect(useLessons.getState().monitored.bass).toBeUndefined();
    expect(useLessons.getState().problem).toEqual({
      key: 'listen.failed',
      args: { command: 'listen_monitor', reason: 'no lesson is open' },
    });
  });
});

describe('Show me (TASK-403)', () => {
  const ITEM = 'bass/day-027/susanna';
  const SHOW_DAY: DayView = {
    ...DAY,
    course: 'bass',
    day: 27,
    steps: [
      {
        ...step('try'),
        text: 'Count the pickup. Then play it through.',
        exercise: ITEM,
      },
      step('read'),
    ],
    exercises: [
      {
        item: ITEM,
        tempo: 66,
        meter: [4, 4],
        hands: 'both',
        bars: 9,
        ladder: null,
        lead: false,
        given: false,
      },
    ],
  };
  const previews = () =>
    vi
      .mocked(invoke)
      .mock.calls.filter(([command]) => command === 'lessons_preview')
      .map(([, args]) => args);
  const sent = (command: string) =>
    vi.mocked(invoke).mock.calls.filter(([c]) => c === command).length;

  beforeEach(() => {
    vi.mocked(invoke)
      .mockReset()
      .mockImplementation(
        answering((command: string, args?: unknown) => {
          if (command === 'lessons_preview') {
            const a = args as { bpm: number | null; from?: number | null; to?: number | null };
            return {
              loaded: null,
              bpm: a.bpm ?? 60,
              length: 12480,
              firstBar: 0,
              barTicks: [0, 960, 4800, 8640],
              marks: [{ tick: 960, kind: 'dynamic', text: 'mf' }],
              loop: a.from ? [960, 8640] : null,
            };
          }
          if (command === 'lessons_show')
            return { loaded: null, bpm: 60, reps: 1, streak: 0, next: [], countIn: 0 };
          return null;
        }),
      );
    useStageShot.setState({ view: 'front', stand: 'guitar' });
    useLessons.setState({
      course: { ...course(null), course: 'bass' },
      day: SHOW_DAY,
      step: 0,
      take: { kind: 'idle' },
      preview: null,
      practice: { hands: 'both', from: null, to: null, bpm: null },
    });
  });

  it('shows the step on the fretting hand, slowed and looped as asked, and puts it back', async () => {
    await useLessons.getState().showMe();
    let s = useLessons.getState();
    expect(previews()).toEqual([{ day: 27, item: ITEM, bpm: null }]);
    expect(s.preview).toMatchObject({
      item: ITEM,
      firstBar: 0,
      barTicks: [0, 960, 4800, 8640],
      bpm: 60,
      speed: 1,
      loop: null,
      view: 'front',
    });
    // ⛔ Demonstrated on the stage, nothing graded: a watch run's hands, nothing listened to.
    expect(s.take.kind).toBe('watching');
    expect(showPanel).toHaveBeenCalledWith('stage');
    expect(useStageShot.getState().view).toBe('frettingHand');
    // Half speed: the run's tempo halved, and bars 1–2 looped at it.
    await s.previewSet({ speed: 0.5 });
    await useLessons.getState().previewSet({ loop: [1, 2] });
    expect(previews().slice(1)).toEqual([
      { day: 27, item: ITEM, bpm: 30, from: null, to: null },
      { day: 27, item: ITEM, bpm: 30, from: 1, to: 2 },
    ]);
    s = useLessons.getState();
    expect(s.preview?.speed).toBe(0.5);
    expect(s.preview?.loop).toEqual([1, 2]);
    // The place kept is the view the step goes back to, not the preview's shot.
    await useLessons.getState().leavePreview();
    s = useLessons.getState();
    expect(sent('lessons_preview_end')).toBe(1);
    expect(s.preview).toBeNull();
    expect(s.take.kind).toBe('idle');
    expect(useStageShot.getState().view).toBe('front');
  });

  it('gives way to Start, and is put back when another step opens', async () => {
    await useLessons.getState().showMe();
    await useLessons.getState().start();
    // Start: the run takes the stage (the bridge lets the preview go), the camera back.
    expect(sent('lessons_show')).toBe(1);
    expect(sent('lessons_preview_end')).toBe(0);
    expect(useLessons.getState().preview).toBeNull();
    expect(useStageShot.getState().view).toBe('front');
    useLessons.getState().halt();
    await useLessons.getState().showMe();
    useLessons.getState().goStep(1);
    await vi.waitFor(() => expect(sent('lessons_preview_end')).toBe(1));
    expect(useLessons.getState().preview).toBeNull();
  });

  it('is not offered to an ear drill, and nothing is shown without an exercise', async () => {
    useLessons.setState({ day: { ...SHOW_DAY, steps: [{ ...step('ask'), exercise: ITEM }] } });
    await useLessons.getState().showMe();
    useLessons.setState({ day: { ...SHOW_DAY, steps: [step('try')] } });
    await useLessons.getState().showMe();
    expect(previews()).toEqual([]);
    expect(useLessons.getState().preview).toBeNull();
  });
});
