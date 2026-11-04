/**
 * ⛔⛔ **HISTORY AND THE PORTFOLIO** — Phase M5, TASK-407 (the app leg's `@lessons.history`,
 * `@lessons.portfolio`), against the lessons' stand-in:
 *
 * - closed, it says what it will show; open, the clocks and each course's Days passed;
 * - the working song's named versions (Handscore's `VersionsPanel`): kept under a name, the one just
 *   kept picked, what changed since said word for word, brought back;
 * - the notebook pages, each a key to its page;
 * - the lead sheet: the lesson's song in Wavelyne's own Sheets panel.
 */

import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { CourseView, DayView } from '../../score/lib/bridge-types';
import type * as IpcModule from '../../score/lib/ipc';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { mockLessons, type LessonsBridge } from '../../score/test/ipc-mock-lessons';
import { History } from './History';
import { changeOf } from './said';
import type * as LayoutModule from '../../state/layout';

const { invoke, showPanel } = vi.hoisted(() => ({ invoke: vi.fn(), showPanel: vi.fn() }));
vi.mock('../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));
vi.mock('../../state/layout', async (importOriginal) => ({
  ...(await importOriginal<typeof LayoutModule>()),
  showPanel,
}));

let bridge: LessonsBridge;

beforeEach(() => {
  bridge = mockLessons();
  invoke.mockImplementation((command: string, args?: Record<string, unknown>) =>
    bridge.invoke(command, args),
  );
});

afterEach(() => {
  cleanup();
  invoke.mockReset();
  showPanel.mockClear();
  resetLessonsForTest();
});

/** The lessons open on songwriting's Day 1, two Days of piano passed. */
async function open(onPage = vi.fn()) {
  const map = await bridge.invoke<CourseView>('lessons_course', { course: 'songwriting' });
  const day = await bridge.invoke<DayView>('lessons_day', {
    course: 'songwriting',
    day: 1,
    today: 1,
  });
  useLessons.setState({
    open: true,
    course: {
      ...map,
      courses: map.courses.map((c) => (c.id === 'piano' ? { ...c, passed: 2 } : c)),
      clocks: { perDay: { 1: 125 }, total: 3725, daysPractised: [1, 2] },
    },
    day,
  });
  render(<History onPage={onPage} />);
  await act(async () => {});
  return onPage;
}

describe('⛔⛔ history and the portfolio (TASK-407)', () => {
  it('closed, says what it will show', () => {
    render(<History onPage={vi.fn()} />);
    expect(screen.getByTestId('lesson-history').textContent).toBe(
      "Open a course to see your progress, your notebook and your song's versions here.",
    );
  });

  it('shows the clocks and each course’s Days passed', async () => {
    await open();
    expect(screen.getByTestId('clock-day').textContent).toContain('0 d 0 h 2 min 5 s');
    expect(screen.getByTestId('clock-total').textContent).toContain('0 d 1 h 2 min 5 s');
    expect(screen.getByTestId('clock-days').textContent).toContain('2');
    expect(screen.getByTestId('lesson-progress').textContent).toContain('Piano');
    expect(screen.getByTestId('lesson-progress').textContent).toContain('2 of');
  });

  it('keeps a version under a name, says what changed since, and brings it back', async () => {
    await open();
    expect(screen.getByTestId('song-versions-panel').textContent).toContain('No versions yet');
    fireEvent.change(screen.getByTestId('song-version-name'), { target: { value: 'First draft' } });
    await act(async () => {
      fireEvent.click(screen.getByTestId('song-version-save'));
      await Promise.resolve();
    });
    expect(bridge.sent('song_version_keep')).toEqual([{ name: 'First draft' }]);
    // The version just kept, picked, and its diff asked.
    await waitFor(() =>
      expect(screen.getByTestId<HTMLSelectElement>('song-version-pick').value).toBe('0'),
    );
    await waitFor(() =>
      expect(screen.getByTestId('song-diff-words').textContent).toBe(
        'Bar 1: “old line” → “new line”',
      ),
    );
    await act(async () => {
      fireEvent.click(screen.getByTestId('song-version-restore'));
      await Promise.resolve();
    });
    expect(bridge.sent('song_version_restore')).toEqual([{ index: 0 }]);
  });

  it('⛔ says why a version could not be kept or brought back — never nothing at all', async () => {
    // ▶ 425.2: the versions' asks swallowed every refusal (`catch { return false }`): a Keep or a
    // Restore the bridge refused did nothing, said nothing. Said in the panel's line now, as
    // every other lesson refusal is (`problem`).
    await open();
    invoke.mockImplementation((command: string, args?: Record<string, unknown>) =>
      command === 'song_version_keep'
        ? Promise.reject(new Error('the road went'))
        : bridge.invoke(command, args),
    );
    fireEvent.change(screen.getByTestId('song-version-name'), { target: { value: 'First draft' } });
    await act(async () => {
      fireEvent.click(screen.getByTestId('song-version-save'));
      await Promise.resolve();
    });
    expect(useLessons.getState().problem).toEqual({
      key: 'bridge.unavailable',
      args: { command: 'song_version_keep' },
    });
    // ⚠ The name typed stays, to keep again.
    expect(screen.getByTestId<HTMLInputElement>('song-version-name').value).toBe('First draft');
    // ⛔ 425.2's last pass: kept at the second try, the refusal is no longer the news — its line
    // went on saying the Keep had failed after it had worked.
    invoke.mockImplementation((command: string, args?: Record<string, unknown>) =>
      bridge.invoke(command, args),
    );
    await act(async () => {
      fireEvent.click(screen.getByTestId('song-version-save'));
      await Promise.resolve();
    });
    await waitFor(() => expect(useLessons.getState().problem).toBeNull());
  });

  it('says each kind of section change', () => {
    const t = ((key: string, args?: Record<string, unknown>) =>
      `${key}${args ? JSON.stringify(args) : ''}`) as never;
    expect(
      changeOf({ change: 'moved', from: 0, to: 2, name: { kind: 'verse', name: null } }, t),
    ).toContain('"from":1,"to":3');
    expect(
      changeOf(
        {
          change: 'notes',
          index: 1,
          name: { kind: 'hook', name: 'Big' },
          part: 'melody',
          added: 3,
          removed: 1,
        },
        t,
      ),
    ).toContain('"name":"Big"');
  });

  it('opens a notebook page on the Day', async () => {
    const onPage = await open();
    const pages = screen.getByTestId('lesson-notebook-pages').querySelectorAll('button');
    expect(pages.length).toBeGreaterThan(0);
    const first = pages[0]!;
    fireEvent.click(first);
    expect(onPage).toHaveBeenCalled();
    expect(useLessons.getState().day?.steps[useLessons.getState().step]?.tool).toBe('notebook');
  });

  it('⛔ lists every notebook page kept — every course’s, every Day’s — the open Day’s once', async () => {
    bridge.state.notebook['songwriting/day-001/map'] = 'Intro, verse, hook.';
    bridge.state.notebook['songwriting/day-006/log'] =
      '\n  Wrote the second verse on the bus.\nMore';
    bridge.state.notebook['lyrics/day-014/why'] = 'x'.repeat(200);
    await open();
    expect(bridge.sent('lessons_notebook_pages')).toEqual([undefined]);
    const kept = [...screen.getByTestId('lesson-notebook-pages').querySelectorAll('button')].filter(
      (b) => b.dataset.testid?.startsWith('lesson-notebook-kept-'),
    );
    // ⚠ Songwriting's Day 1 is the open Day: its page is its key, never a second one.
    expect(kept.map((b) => b.textContent)).toEqual([
      'Songwriting · Day 6',
      'Lyric Writing · Day 14',
    ]);
    // Its first words are its hint — the first line written, at most 80 characters.
    expect(kept[0]!.getAttribute('title')).toBe('Wrote the second verse on the bus.');
    expect(kept[1]!.getAttribute('title')).toBe('x'.repeat(80));
  });

  it('⛔ opens a page kept on another course’s Day, on its own step', async () => {
    bridge.state.notebook['lyrics/day-014/why'] = 'Because the object carries it.';
    const onPage = await open();
    await act(async () => {
      fireEvent.click(screen.getByTestId('lesson-notebook-kept-lyrics-14-why'));
      await Promise.resolve();
    });
    await waitFor(() => expect(onPage).toHaveBeenCalled());
    const { course, day, step } = useLessons.getState();
    expect(course?.course).toBe('lyrics');
    expect(day?.day).toBe(14);
    expect(day?.steps[step]?.item).toBe('lyrics/day-014/why');
  });

  it('opens the lead sheet in Wavelyne’s own Sheets panel', async () => {
    await open();
    fireEvent.click(screen.getByTestId('lesson-lead-sheet-open'));
    expect(showPanel).toHaveBeenCalledWith('sheets');
    expect(screen.getByTestId('lesson-lead-sheet-pdf').textContent).toBe('Portfolio PDF');
  });
});
