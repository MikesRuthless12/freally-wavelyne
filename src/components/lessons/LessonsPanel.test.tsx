/**
 * ⛔⛔ **THE LESSONS PANEL** — Phase M5, TASK-401 (owner, 2026-11-04, TASK-400's answer), against
 * the lessons' stand-in (`score/test/ipc-mock-lessons.ts`, Handscore's own answers):
 *
 * - closed, its first face is the twenty-four courses; nothing is set aside, there is no Day to play;
 * - a course's key opens its lessons: ⛔ **the producer's project is set aside — the band says so,
 *   safe — and *Back to my project* (`lessons_exit`) puts it back**;
 * - a refusal (a room shared, nothing behind the page) is said in the producer's language;
 * - ⛔ **the privacy light** is lit exactly while the lesson's input is open;
 * - in Arabic, everything around the lesson is Arabic and laid out right to left, and the lesson's
 *   own words stay English and say so (`lang="en"`, owner 2026-11-04);
 * - axe finds nothing, in the dark theme and the light.
 *
 * (The panel's registration — its key, View ▸ Lessons, `Mod+8`, hidden by default — is held by
 * `components/layout/panels.test.tsx`, `titlebar/PanelButtons.test.tsx` and `menus/menubar.test.tsx`.)
 */

import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ProjectSummary } from '../../bindings/ProjectSummary';
import i18n, { applyDocumentLocale } from '../../i18n';
import { CLOSED } from '../../score/lib/bridge-types';
import type * as IpcModule from '../../score/lib/ipc';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { resetListen, useListen } from '../../score/state/listen';
import { mockLessons, type LessonsBridge } from '../../score/test/ipc-mock-lessons';
import { LessonsPanel } from './LessonsPanel';
import { useProject } from '../../state/seam';
import { violations } from '../../test/axe';
import type * as LayoutModule from '../../state/layout';
import type * as ArrangementModule from '../../state/arrangement';
import type * as TransportModule from '../../state/transport';

const { invoke, showPanel, projectChanged } = vi.hoisted(() => ({
  invoke: vi.fn(),
  showPanel: vi.fn(),
  projectChanged: vi.fn(async () => {}),
}));
vi.mock('../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));
vi.mock('../../state/layout', async (importOriginal) => ({
  ...(await importOriginal<typeof LayoutModule>()),
  showPanel,
}));
vi.mock('../../state/arrangement', async (importOriginal) => ({
  ...(await importOriginal<typeof ArrangementModule>()),
  projectChanged,
  forgetLoadedContent: vi.fn(),
}));
vi.mock('../../state/transport', async (importOriginal) => ({
  ...(await importOriginal<typeof TransportModule>()),
  play: vi.fn(async () => {}),
  stop: vi.fn(async () => {}),
}));

let bridge: LessonsBridge;

beforeEach(async () => {
  bridge = mockLessons();
  invoke.mockImplementation((command: string, args?: Record<string, unknown>) =>
    bridge.invoke(command, args),
  );
  await i18n.changeLanguage('en');
  applyDocumentLocale('en');
});

afterEach(async () => {
  cleanup();
  invoke.mockReset();
  showPanel.mockClear();
  projectChanged.mockClear();
  resetLessonsForTest();
  resetListen();
  delete document.documentElement.dataset.theme;
  await i18n.changeLanguage('en');
  applyDocumentLocale('en');
});

/** The panel open on `course`, its first Day shown. */
async function openCourse(course = 'piano') {
  render(<LessonsPanel />);
  await act(async () => {
    fireEvent.click(screen.getByTestId(`lesson-course-${course}`));
    await Promise.resolve();
  });
  await waitFor(() => expect(screen.getByTestId('lesson-text')).toBeTruthy());
}

describe('⛔⛔ the Lessons panel (TASK-401)', () => {
  it('closed: the twenty-four courses, nothing set aside, no Day to play', () => {
    render(<LessonsPanel />);
    const courses = screen.getByTestId('lesson-courses');
    expect(courses.querySelectorAll('button')).toHaveLength(24);
    expect(screen.getByTestId('lesson-course-classicalguitar').textContent).toBe(
      'Classical Guitar',
    );
    expect(screen.getByTestId('lesson-course-rap').textContent).toBe('Rap & Flow');
    expect(screen.queryByTestId('lessons-band')).toBeNull();
    expect(screen.getByTestId('lessons-tab-today')).toBeDisabled();
    fireEvent.click(screen.getByTestId('lessons-tab-history'));
    expect(screen.getByTestId('lesson-history').textContent).toContain('Open a course');
  });

  it('⛔ a course opens its lessons: the producer’s project set aside, said, the Day shown', async () => {
    await openCourse('songwriting');
    expect(bridge.sent('lessons_enter')).toHaveLength(1);
    expect(bridge.sent('lessons_course')).toEqual([{ course: 'songwriting' }]);
    expect(bridge.state.project).toBe('lesson');
    // Every view reads the lesson's scratch project.
    expect(projectChanged).toHaveBeenCalled();
    const band = screen.getByTestId('lessons-band');
    expect(band.textContent).toContain('Your project is set aside while you learn');
    expect(screen.getByTestId('lessons-back').textContent).toBe('Back to my project');
    expect(screen.getByTestId('lessons-tab-today').getAttribute('aria-selected')).toBe('true');
    expect(useLessons.getState().day?.course).toBe('songwriting');
  });

  it('⛔ Back to my project: lessons_exit, the band gone, the courses again', async () => {
    await openCourse();
    await act(async () => {
      fireEvent.click(screen.getByTestId('lessons-back'));
      await Promise.resolve();
    });
    expect(bridge.sent('lessons_exit')).toHaveLength(1);
    expect(bridge.state.project).toBe('producer');
    expect(screen.queryByTestId('lessons-band')).toBeNull();
    expect(screen.getByTestId('lessons-tab-courses').getAttribute('aria-selected')).toBe('true');
    expect(useLessons.getState().open).toBe(false);
  });

  it('⛔⛔ a lesson left through another door (File ▸ New): the band gone, the courses again', async () => {
    // ▶ 425.2 (HR6, AR17): Rust leaves a lesson for New, Open, a room's snapshot, sharing turned
    // on or a recovery, and the panel kept saying the producer's project was set aside.
    await openCourse();
    const read = (lesson: boolean) =>
      ({
        name: 'x',
        ...(lesson ? { lesson: { producer: 'My song', producerDirty: false } } : {}),
      }) as ProjectSummary;
    act(() => {
      useProject.setState({ summary: read(true) });
    });
    expect(screen.getByTestId('lessons-band')).toBeTruthy();
    const sent = bridge.sent('lessons_exit').length;
    act(() => {
      useProject.setState({ summary: read(false) });
    });
    expect(
      screen.queryByTestId('lessons-band'),
      '⛔ the band says a project is set aside',
    ).toBeNull();
    expect(screen.getByTestId('lessons-tab-courses').getAttribute('aria-selected')).toBe('true');
    expect(screen.getByTestId('lessons-tab-today')).toBeDisabled();
    // ⚠ Rust left already: it is not asked to again.
    expect(bridge.sent('lessons_exit')).toHaveLength(sent);
    act(() => {
      useProject.setState({ summary: undefined });
    });
  });

  it('says a refusal in the producer’s language, until it is dismissed', async () => {
    invoke.mockImplementation((command: string, args?: Record<string, unknown>) =>
      command === 'lessons_enter'
        ? Promise.reject(new Error('no bridge'))
        : bridge.invoke(command, args),
    );
    render(<LessonsPanel />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('lesson-course-piano'));
      await Promise.resolve();
    });
    const problem = screen.getByTestId('lessons-problem');
    expect(problem.getAttribute('role')).toBe('alert');
    expect(problem.textContent).toContain('could not be asked to do lessons_enter');
    expect(screen.queryByTestId('lessons-band')).toBeNull();
    fireEvent.click(screen.getByTestId('lessons-problem-dismiss'));
    expect(screen.queryByTestId('lessons-problem')).toBeNull();
  });

  it('⛔ says a refusal’s values as values: none of them is an option of the sentence', () => {
    // ▶ 425.2: the panel handed a refusal's `args` to `t` as its options, where `lib/refusal.ts`
    // hands them over as values only (Phase M4's review) — so a value named `lng` switched the
    // language of the line. One helper now (`said.ts`), the values handed over as values.
    useLessons.setState({
      problem: {
        key: 'bridge.refused',
        args: { command: 'lessons_exit', reason: 'busy', lng: 'ar' },
      },
    });
    render(<LessonsPanel />);
    // ⚠ The sentence, without its dismiss key's ✕.
    expect(screen.getByTestId('lessons-problem').firstElementChild?.textContent).toBe(
      'Freally Wavelyne could not do lessons_exit: busy',
    );
  });

  it('⛔ lights the privacy light exactly while the lesson’s input is open', async () => {
    await openCourse();
    const light = screen.getByTestId('lessons-band-light');
    expect(light.dataset.open).toBe('false');
    expect(light.textContent).toBe('');
    act(() => useListen.setState({ status: { ...CLOSED, open: true, purpose: 'lesson' } }));
    expect(light.dataset.open).toBe('true');
    expect(light.textContent).toBe('Listening');
    act(() => useListen.setState({ status: CLOSED }));
    expect(light.dataset.open).toBe('false');
    expect(light.textContent).toBe('');
  });

  it('asks the input as it stands when it comes up, so none is left open unasked', () => {
    render(<LessonsPanel />);
    expect(bridge.sent('listen_status').length).toBeGreaterThan(0);
  });

  it('in Arabic: every control Arabic and right to left, the lesson’s words English', async () => {
    await i18n.changeLanguage('ar');
    applyDocumentLocale('ar');
    await openCourse();
    expect(document.documentElement.dir).toBe('rtl');
    expect(screen.getByTestId('lessons-back').textContent).toBe('العودة إلى مشروعي');
    expect(screen.getByTestId('lessons-tab-courses').textContent).toBe('الدورات');
    // ⛔ The lesson text is English until the merged beta, and says so to a screen reader.
    expect(screen.getByTestId('lesson-words').getAttribute('lang')).toBe('en');
    // Handscore's own strings around it, in Arabic too: the reader bar's switch.
    expect(screen.getByTestId('read-aloud')).toHaveAccessibleName('القراءة بصوت عالٍ');
  });
});

// ⚠ axe's contrast is measured elsewhere (`lessons.css.test.ts`): jsdom has no layout.
describe.each(['dark', 'light'] as const)('⛔ axe over the Lessons panel — %s theme', (theme) => {
  beforeEach(() => {
    document.documentElement.dataset.theme = theme;
  });

  it('closed: the courses', async () => {
    const { container } = render(<LessonsPanel />);
    expect(await violations(container)).toEqual([]);
  });

  it('open: the band, the Day, the reader bar', async () => {
    await openCourse();
    expect(await violations(document.body)).toEqual([]);
  });

  it('the classics', async () => {
    const { container } = render(<LessonsPanel />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('lessons-tab-classics'));
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByTestId('picker-classic-fur-elise')).toBeTruthy());
    expect(await violations(container)).toEqual([]);
  });
});

describe('⛔⛔ TASK-437H: the Lessons panel laid out — a journey track', () => {
  it('the courses: a strip of cartridges, each a press, each with its LED bar', () => {
    render(<LessonsPanel />);
    const strip = screen.getByTestId('lesson-courses');
    expect(strip.querySelectorAll('.wavelyne-lessons-cartridge')).toHaveLength(24);
    expect(strip.querySelectorAll('.wavelyne-lessons-ledbar')).toHaveLength(24);
    // ⛔ No long key left: the cartridges are the panel's own, Continue its one rendered key.
    expect(strip.querySelectorAll('.wavelyne-hard-button')).toHaveLength(0);
  });

  it('⛔ every Day a node on one track; the arrows move along it, Home and End to its ends', async () => {
    await openCourse();
    fireEvent.click(screen.getByTestId('lessons-tab-courses'));
    const nodes = document.querySelectorAll('.wavelyne-lessons-track .wavelyne-lessons-node');
    expect(nodes.length).toBeGreaterThan(7);
    const first = screen.getByTestId('lesson-day-1');
    expect(first.getAttribute('aria-label')).toMatch(/^Day 1/);
    act(() => {
      first.focus();
    });
    fireEvent.keyDown(first, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(screen.getByTestId('lesson-day-2'));
    fireEvent.keyDown(document.activeElement as Element, { key: 'End' });
    expect(document.activeElement).toBe(nodes[nodes.length - 1]);
    fireEvent.keyDown(document.activeElement as Element, { key: 'Home' });
    expect(document.activeElement).toBe(first);
    // ⚠ One tab stop on the track, so Tab passes it in one step.
    expect([...nodes].filter((node) => (node as HTMLElement).tabIndex === 0)).toHaveLength(1);
  });

  it('a Day opened from the track plays it', async () => {
    await openCourse();
    fireEvent.click(screen.getByTestId('lessons-tab-courses'));
    await act(async () => {
      fireEvent.click(screen.getByTestId('lesson-day-2'));
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.getByTestId('lessons-tab-today').getAttribute('aria-selected')).toBe('true');
    });
  });

  /** The course open, no Day open, its place kept at `day`: the map shown. */
  async function placedAt(day: number) {
    await openCourse();
    act(() => {
      const { course } = useLessons.getState();
      if (course === null) throw new Error('no course open');
      useLessons.setState({
        day: null,
        course: {
          ...course,
          place: { day, step: 0, word: 0, bars: null, tempo: null, hand: null, view: null },
        },
      });
    });
    fireEvent.click(screen.getByTestId('lessons-tab-courses'));
  }

  it('⛔ R1-3 (488.2): one tab stop on the track even when the place kept is off it', async () => {
    // ▶ A place the track does not have (a progress file another version wrote, or one edited by
    // hand — the store keeps it as read): the one tab stop was that Day's, no node had it, and Tab
    // passed the whole track by.
    await placedAt(9999);
    const nodes = [
      ...document.querySelectorAll<HTMLElement>('.wavelyne-lessons-track .wavelyne-lessons-node'),
    ];
    expect(nodes.filter((node) => node.tabIndex === 0)).toHaveLength(1);
  });

  it('⛔ R1-4 (488.2): a Day is named for what its shape shows — where you are, a review, a checkpoint', async () => {
    // ▶ The shapes (a ring, a notch, a diamond) said it to the eye alone: Day 14 is a review and a
    // checkpoint, and its title (English only) names neither in the learner's words.
    await placedAt(3);
    const said = (day: number) =>
      (screen.getByTestId(`lesson-day-${String(day)}`).getAttribute('aria-label') ?? '').split(
        ' — ',
      );
    expect(screen.getByTestId('lesson-day-14')).toHaveAttribute('data-review', 'true');
    expect(screen.getByTestId('lesson-day-14')).toHaveAttribute('data-checkpoint', 'true');
    expect(said(14)).toEqual(expect.arrayContaining(['Review', 'Checkpoint']));
    expect(screen.getByTestId('lesson-day-3')).toHaveAttribute('data-state', 'today');
    expect(said(3)).toContain('Where you are');
    // ⚠ And nothing a Day's shape does not show.
    expect(said(2)).not.toContain('Where you are');
    expect(said(2)).not.toContain('Review');
  });
});
