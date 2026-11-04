/**
 * ⛔⛔ **THE DAY PLAYER'S LESSON BAR** — Phase M5, TASK-405 (Handscore's PRD FR-164, FR-165;
 * TASK-400's answer). Carried from Freally Handscore's `src/components/Lessons/LessonText.test.tsx`
 * at `7949472`, with Wavelyne's held:
 *
 * - the Listen switch beside Start only in a course that listens, kept for the course;
 * - ⛔ **the Monitor switch beside it, off by default**, kept per course through Wavelyne's own
 *   `listen_monitor` and read back from the listening settings;
 * - ⛔ **the privacy light lit exactly while the lesson's input is open** — the bridge's word,
 *   never the switch's;
 * - Input… opens the Listen dialog; a take heard says it was judged by ear;
 * - the karaoke highlight: the word being read lit, inside its sentence, only while reading;
 * - the lesson's text English (`lang="en"`), everything around it the producer's language.
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { ListenKind, Summary } from '../../bindings/score';
import { CLOSED, type CourseView, type DayView, type StepView } from '../../score/lib/bridge-types';
import type * as IpcModule from '../../score/lib/ipc';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { resetListen, useListen } from '../../score/state/listen';
import { Feedback } from './Feedback';
import { LessonDay } from './LessonDay';
import type * as LayoutModule from '../../state/layout';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));
vi.mock('../../state/layout', async (importOriginal) => ({
  ...(await importOriginal<typeof LayoutModule>()),
  showPanel: vi.fn(),
}));

afterEach(() => {
  cleanup();
  invoke.mockReset();
  resetListen();
  resetLessonsForTest();
});

const TRY: StepView = {
  kind: 'try',
  text: 'Find the two black keys, from the middle up. Then play them both.',
  exercise: 'day-001/two-blacks-rh',
  view: null,
  slow: false,
  memory: false,
  reps: 3,
  seconds: null,
  item: null,
  tool: null,
  targets: [],
  minutes: null,
  start: null,
  made: false,
  intended: [],
};

const day = (course: string, steps: StepView[] = [TRY]): DayView => ({
  course,
  day: 1,
  title: 'Day 1',
  minutes: 20,
  review: false,
  checkpoint: false,
  steps,
  exercises: [],
});

const map = (course: string, listens: ListenKind | null, listen = false): CourseView => ({
  course,
  courses: [{ id: course, after: null, days: 100, passed: 0, listens }],
  sections: [],
  days: [],
  passed: [],
  place: null,
  placeText: '',
  clocks: { perDay: {}, total: 0, daysPractised: [] },
  readAloud: { on: false, voice: null, pace: 1 },
  listen,
});

function open(course: string, listens: ListenKind | null, listen = false, steps?: StepView[]) {
  useLessons.setState({
    open: true,
    course: map(course, listens, listen),
    day: day(course, steps),
  });
  render(<LessonDay />);
}

/** The listening settings as the bridge keeps them, with no Monitor switch on. */
const SETTINGS = { device: null, channel: null, a4: 440, strings: null, courses: {}, latency: {} };

/**
 * ⛔ A lesson switch's state — and that it is the hardware set's rendered switch (`controls/
 * Toggle`: `role="switch"`, `aria-checked`), never a flat toggle key of the panel's own.
 */
const pressed = (id: string) => {
  const control = screen.getByTestId(id);
  expect(control.getAttribute('role'), id).toBe('switch');
  expect(control.className, id).toBe('wavelyne-toggle');
  return control.getAttribute('aria-checked');
};

describe('the Listen switch in the lesson bar (FR-164)', () => {
  it('is beside Start only in a course that listens', () => {
    open('songwriting', null);
    expect(screen.getByTestId('lesson-start')).toBeTruthy();
    expect(screen.queryByTestId('lesson-listen-switch')).toBeNull();
    expect(screen.queryByTestId('lesson-monitor')).toBeNull();
    cleanup();
    open('piano', 'notes');
    expect(pressed('lesson-listen-switch')).toBe('false');
    // Off: no input to choose.
    expect(screen.queryByTestId('lesson-listen-input')).toBeNull();
  });

  it('is kept for the course, and on, opens the Listen dialog from Input…', async () => {
    invoke.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'listen_devices'
          ? {
              sidechain: false,
              devices: [{ name: 'Mic', channels: 1, default: true }],
              settings: {
                device: null,
                channel: null,
                a4: 440,
                strings: null,
                courses: {},
                latency: {},
              },
            }
          : command.startsWith('listen_')
            ? CLOSED
            : null,
      ),
    );
    open('drumkit', 'kit');
    await act(async () => {
      fireEvent.click(screen.getByTestId('lesson-listen-switch'));
      await Promise.resolve();
    });
    expect(invoke).toHaveBeenCalledWith('listen_set', { courses: { drumkit: true } });
    expect(pressed('lesson-listen-switch')).toBe('true');
    await act(async () => {
      fireEvent.click(screen.getByTestId('lesson-listen-input'));
      await Promise.resolve();
    });
    expect(screen.getByTestId('listen-dialog')).toBeTruthy();
  });

  it('⛔⛔ is drawn over the whole window — out of the region’s wipe — and Esc still closes it', async () => {
    // ▶ The closeout's release-window probe (425.5b, `@listen.input`): Input… opened the input
    // (the light read Listening) but no dialog showed, and its ✕ was under the Arrangement's
    // header. The Lessons region wears the wipe's `mask-image` (`.wavelyne-cut[data-cut]`, kept
    // after the wipe ends), which makes it a stacking context and clips its painting to its own
    // box: a `position: fixed` scrim inside it was confined to the 380 px column, the centre
    // column painting over it. ⛔ So the dialog goes to `<body>`, as the walkthrough, the menus
    // and the flow grid do — and its keyboard contract goes with it.
    invoke.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'listen_devices'
          ? { sidechain: false, devices: [], settings: SETTINGS }
          : command.startsWith('listen_')
            ? CLOSED
            : null,
      ),
    );
    useLessons.setState({
      open: true,
      course: map('piano', 'notes', true),
      day: day('piano'),
    });
    render(
      <section className="wavelyne-region wavelyne-cut" data-cut="in" data-testid="region">
        <LessonDay />
      </section>,
    );
    const region = screen.getByTestId('region');
    const opener = screen.getByTestId('lesson-listen-input');
    opener.focus();
    await act(async () => {
      fireEvent.click(opener);
      await Promise.resolve();
    });
    const dialog = screen.getByTestId('listen-dialog');
    expect(region.contains(dialog), 'the dialog is inside the masked region').toBe(false);
    expect(screen.getByTestId('listen-scrim').parentElement).toBe(document.body);
    expect(opener.getAttribute('aria-expanded')).toBe('true');
    // Its keyboard contract crossed with it: focus taken in, and Esc closes it, focus given back.
    expect(dialog.contains(document.activeElement)).toBe(true);
    await act(async () => {
      fireEvent.keyDown(dialog, { key: 'Escape' });
      await Promise.resolve();
    });
    expect(screen.queryByTestId('listen-dialog')).toBeNull();
    expect(screen.queryByTestId('listen-scrim')).toBeNull();
    expect(opener.getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(opener);
  });
});

describe('⛔⛔ the Monitor switch (TASK-400’s answer)', () => {
  it('is off by default, in every course that listens', () => {
    for (const [course, listens] of [
      ['piano', 'notes'],
      ['guitar', 'notes'],
      ['bass', 'notes'],
      ['drumkit', 'kit'],
      ['rap', 'syllables'],
    ] as const) {
      open(course, listens, true);
      expect(pressed('lesson-monitor'), course).toBe('false');
      expect(screen.getByTestId('lesson-monitor')).toHaveAccessibleName('Monitor');
      cleanup();
    }
  });

  it('says why it is off by default, to the pointer and a screen reader', () => {
    open('guitar', 'notes');
    const monitor = screen.getByTestId('lesson-monitor');
    // The pointer: the switch's row's tooltip; a screen reader: the switch's own description.
    expect(monitor.closest('[title]')?.getAttribute('title')).toContain('headphones');
    expect(monitor).toHaveAccessibleDescription(expect.stringContaining('headphones'));
  });

  it('⛔ is kept per course through Wavelyne’s listen_monitor, and shows it on', async () => {
    const kept: Record<string, boolean> = {};
    invoke.mockImplementation((command: string, args?: { course: string; on: boolean }) => {
      if (command === 'listen_devices')
        return Promise.resolve({ sidechain: false, devices: [], settings: SETTINGS });
      if (command !== 'listen_monitor') return Promise.resolve(CLOSED);
      if (args?.on === true) kept[args.course] = true;
      else if (args) delete kept[args.course];
      return Promise.resolve({
        monitor: { ...kept },
        course: args?.course ?? null,
        on: args?.on ?? false,
        track: '7',
        input: 0,
        monitoring: args?.on ?? false,
        amp: true,
      });
    });
    open('guitar', 'notes', true);
    await act(async () => {
      fireEvent.click(screen.getByTestId('lesson-monitor'));
      await Promise.resolve();
    });
    expect(invoke).toHaveBeenCalledWith('listen_monitor', { course: 'guitar', on: true });
    expect(pressed('lesson-monitor')).toBe('true');
    await act(async () => {
      fireEvent.click(screen.getByTestId('lesson-monitor'));
      await Promise.resolve();
    });
    expect(invoke).toHaveBeenLastCalledWith('listen_monitor', { course: 'guitar', on: false });
    expect(pressed('lesson-monitor')).toBe('false');
  });

  it('⛔ reads the course map’s own Monitor, before the listening settings have come', () => {
    // No `listen_devices` answer (none in this case): the map the bridge sent says it is on.
    invoke.mockImplementation(() => new Promise(() => {}));
    useLessons.setState({
      open: true,
      course: { ...map('guitar', 'notes', true), monitor: true },
      day: day('guitar'),
    });
    render(<LessonDay />);
    expect(pressed('lesson-monitor')).toBe('true');
    cleanup();
    // ⚠ A `listen_monitor` answer outranks the map: the switch as last turned.
    useLessons.setState({
      open: true,
      course: { ...map('guitar', 'notes', true), monitor: true },
      day: day('guitar'),
      monitored: { guitar: false },
    });
    render(<LessonDay />);
    expect(pressed('lesson-monitor')).toBe('false');
  });

  it('reads back on where the bridge kept it on for the course, and off for the rest', async () => {
    invoke.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'listen_devices'
          ? {
              sidechain: false,
              devices: [],
              settings: {
                device: null,
                channel: null,
                a4: 440,
                strings: null,
                courses: {},
                latency: {},
                monitor: { bass: true },
              },
            }
          : CLOSED,
      ),
    );
    open('bass', 'notes', true);
    await act(async () => {
      await Promise.resolve();
    });
    expect(invoke).toHaveBeenCalledWith('listen_devices');
    expect(pressed('lesson-monitor')).toBe('true');
    cleanup();
    open('guitar', 'notes', true);
    expect(pressed('lesson-monitor')).toBe('false');
  });
});

describe('⛔⛔ the privacy light (FR-165)', () => {
  it('is lit exactly while the lesson’s input is open — the bridge’s word, not the switch’s', () => {
    open('piano', 'notes', true);
    const light = screen.getByTestId('lesson-listen-light');
    expect(light.dataset.open).toBe('false');
    expect(light.textContent).toBe('');
    act(() => useListen.setState({ status: { ...CLOSED, open: true, purpose: 'lesson' } }));
    expect(light.dataset.open).toBe('true');
    expect(light.textContent).toBe('Listening');
    act(() => useListen.setState({ status: CLOSED }));
    expect(light.dataset.open).toBe('false');
  });

  it('is lit even with the Listen switch off, if the input is open', () => {
    open('piano', 'notes', false);
    act(() => useListen.setState({ status: { ...CLOSED, open: true, purpose: 'lesson' } }));
    expect(screen.getByTestId('lesson-listen-light').dataset.open).toBe('true');
  });
});

describe('the step’s words', () => {
  it('are English and said as English, under any language', () => {
    open('piano', 'notes');
    expect(screen.getByTestId('lesson-words').getAttribute('lang')).toBe('en');
  });

  it('light the word being read, inside its sentence, only while Read Aloud reads or holds it', () => {
    open('piano', 'notes');
    expect(screen.queryByTestId('lesson-lit')).toBeNull();
    act(() =>
      useLessons.setState((s) => ({
        course: s.course && { ...s.course, readAloud: { on: true, voice: null, pace: 1 } },
        reader: 'paused',
        word: TRY.text!.indexOf('Then'),
      })),
    );
    expect(screen.getByTestId('lesson-lit').textContent).toBe('Then');
    // Its sentence, faintly: the one it is in, and none of the one before.
    expect(screen.getByTestId('lesson-lit').parentElement?.textContent).toBe(
      'Then play them both.',
    );
    act(() => useLessons.setState({ reader: 'stopped' }));
    expect(screen.queryByTestId('lesson-lit')).toBeNull();
  });

  it('a notebook step’s page is in the panel itself', () => {
    open('songwriting', null, false, [
      {
        ...TRY,
        kind: 'make',
        exercise: null,
        item: 'songwriting/day-001/titles',
        tool: 'notebook',
      },
    ]);
    expect(screen.getByTestId('make-notebook')).toBeTruthy();
  });
});

describe('a take heard, in its feedback (FR-164)', () => {
  const summary = (heard: boolean): Summary => ({
    notes: 100,
    timing: 100,
    good: ['allNotes'],
    issues: [],
    next: null,
    heard,
  });

  it('says it was judged by ear, on its notes and time', () => {
    render(<Feedback summary={summary(true)} />);
    expect(screen.getByTestId('feedback-heard').textContent).toBe(
      'Judged by ear: the notes and the time.',
    );
    cleanup();
    render(<Feedback summary={summary(false)} />);
    expect(screen.queryByTestId('feedback-heard')).toBeNull();
  });

  it('names the bar, the beat and the fix', () => {
    render(
      <Feedback
        summary={{
          ...summary(false),
          good: [],
          issues: [{ kind: 'time', bar: 2, beat: 3, ms: 120, late: true }],
          next: { fromBar: 2, toBar: 3, bpm: 60, times: 3 },
        }}
      />,
    );
    expect(screen.getByTestId('feedback-issues').textContent).toBe(
      'Bar 2, beat 3: late by about 120 ms — look ahead to the next note.',
    );
    expect(screen.getByTestId('feedback-next').textContent).toBe(
      'Next: bars 2–3 at ♩ = 60, 3 times right.',
    );
  });
});
