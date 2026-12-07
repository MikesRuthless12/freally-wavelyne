/**
 * ⛔⛔ **THE CLASSICS AND THE PASSAGES** — Phase M5, TASK-408 (the app leg's `@classics.play`,
 * `@classics.locked`, `@passages.play`), against the lessons' stand-in:
 *
 * - the classics listed, searched by title or composer, accents folded;
 * - ⛔ **no Re-Dream key** (owner, 2026-11-04: `@classics.redream` dropped) — each card opens as a
 *   lesson or as a project, and nothing else;
 * - ⛔ only a classic's chords may be dragged out, said on the shelf;
 * - *Open as a lesson*: the lessons entered (the producer's project parked), the song loaded with
 *   the lessons open, the stage shown, played;
 * - *Open as a project*: the lessons left first (the producer's project back), then loaded.
 */

import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type * as IpcModule from '../../score/lib/ipc';
import { openFromShelf } from '../../score/state/classics';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { resetSongForTest, useSong } from '../../score/state/song';
import { mockLessons, type LessonsBridge } from '../../score/test/ipc-mock-lessons';
import { Classics } from './Classics';
import { folded } from './said';
import type * as LayoutModule from '../../state/layout';
import type * as ArrangementModule from '../../state/arrangement';
import type * as TransportModule from '../../state/transport';

const { invoke, showPanel, play, projectChanged, forgetLoadedContent } = vi.hoisted(() => ({
  invoke: vi.fn(),
  showPanel: vi.fn(),
  play: vi.fn(async () => {}),
  projectChanged: vi.fn(async () => {}),
  forgetLoadedContent: vi.fn(),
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
  forgetLoadedContent,
}));
vi.mock('../../state/transport', async (importOriginal) => ({
  ...(await importOriginal<typeof TransportModule>()),
  play,
  stop: vi.fn(async () => {}),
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
  play.mockClear();
  projectChanged.mockClear();
  forgetLoadedContent.mockClear();
  resetLessonsForTest();
  resetSongForTest();
});

async function shelf() {
  render(<Classics />);
  await waitFor(() => expect(screen.getByTestId('picker-classic-fur-elise')).toBeTruthy());
}

describe('⛔⛔ the classics and the passages (TASK-408)', () => {
  it('lists the classics, each its notes, credit and year; and the passages', async () => {
    await shelf();
    const card = screen.getByTestId('picker-classic-fur-elise');
    expect(card.textContent).toContain('Für Elise');
    expect(card.textContent).toContain('Ludwig van Beethoven · 1867');
    expect(card.querySelector('svg')).not.toBeNull();
    await waitFor(() => expect(screen.getByTestId('picker-passage-scale')).toBeTruthy());
    expect(screen.getByTestId('picker-passage-two-five-one').textContent).toContain('ii–V–I in C');
  });

  it('searches by title or composer, accents folded', async () => {
    await shelf();
    const search = screen.getByTestId('picker-search');
    fireEvent.change(search, { target: { value: 'fur' } });
    expect(within(screen.getByTestId('picker-classics')).getAllByRole('listitem')).toHaveLength(1);
    fireEvent.change(search, { target: { value: 'beethoven' } });
    expect(within(screen.getByTestId('picker-classics')).getAllByRole('listitem')).toHaveLength(2);
    fireEvent.change(search, { target: { value: 'zzz' } });
    expect(screen.getByRole('status').textContent).toBe('No classic matches that.');
    expect(folded('Für Élise')).toBe('fur elise');
  });

  it('⛔ has no Re-Dream key: each card opens as a lesson or as a project, nothing else', async () => {
    await shelf();
    for (const card of screen.getAllByRole('listitem')) {
      const keys = [...card.querySelectorAll('button')].map((b) => b.textContent);
      expect(keys).toEqual(['Open as a lesson', 'Open as a project']);
    }
    expect(document.body.textContent).not.toMatch(/re-?dream/i);
    expect(document.querySelector('[data-testid*="redream"]')).toBeNull();
  });

  it('⛔ says only a classic’s chords may be dragged out', async () => {
    await shelf();
    expect(screen.getByTestId('picker-locked').textContent).toBe(
      "A classic's melody can't be dragged or exported: only its chords can.",
    );
  });

  it('opens a classic as a lesson: the lessons entered, then loaded, shown and played', async () => {
    await shelf();
    await act(async () => {
      fireEvent.click(screen.getByTestId('picker-lesson-fur-elise'));
      await Promise.resolve();
    });
    const order = bridge.calls.map((c) => c.command);
    expect(order.indexOf('lessons_enter')).toBeLessThan(order.indexOf('classic_load'));
    expect(bridge.sent('classic_load')).toEqual([{ id: 'fur-elise' }]);
    expect(bridge.state.loaded).toEqual({ id: 'fur-elise', open: true });
    expect(useLessons.getState().open).toBe(true);
    expect(showPanel).toHaveBeenCalledWith('stage');
    expect(play).toHaveBeenCalled();
  });

  it('opens a classic as a project: the lessons left first, the producer’s project back', async () => {
    await shelf();
    await act(async () => {
      fireEvent.click(screen.getByTestId('picker-lesson-ode-to-joy'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByTestId('picker-project-greensleeves'));
      await Promise.resolve();
    });
    const order = bridge.calls.map((c) => c.command);
    expect(order.lastIndexOf('lessons_exit')).toBeLessThan(order.lastIndexOf('classic_load'));
    expect(bridge.state.loaded).toEqual({ id: 'greensleeves', open: false });
    expect(useLessons.getState().open).toBe(false);
  });

  it('⛔ opens nothing as a project while the lessons could not be left: why is said', async () => {
    // ▶ 425.2: a refused `lessons_exit` left the lesson open, and the song was then loaded INTO
    // it — as lesson material on the lesson's stage — and the refusal wiped as if all was well.
    await shelf();
    await act(async () => {
      fireEvent.click(screen.getByTestId('picker-lesson-ode-to-joy'));
      await Promise.resolve();
    });
    invoke.mockImplementation((command: string, args?: Record<string, unknown>) =>
      command === 'lessons_exit'
        ? Promise.reject(new Error('the road went'))
        : bridge.invoke(command, args),
    );
    await act(async () => {
      fireEvent.click(screen.getByTestId('picker-project-greensleeves'));
      await Promise.resolve();
    });
    expect(bridge.sent('classic_load')).toEqual([{ id: 'ode-to-joy' }]);
    expect(bridge.state.loaded).toEqual({ id: 'ode-to-joy', open: true });
    expect(useLessons.getState().open).toBe(true);
    expect(useLessons.getState().problem).toEqual({
      key: 'bridge.unavailable',
      args: { command: 'lessons_exit' },
    });
  });

  it('⛔⛔ takes the bridge’s own answer and runs to the end, as a project and as a lesson', async () => {
    // ▶ The closeout's release-window probe (425.5b, `@classics.play`): opening a classic threw
    // `Cannot read properties of undefined (reading 'id')` in `useSong.setLoaded`. The bridge
    // answers `{ loaded, match, tracks, asLesson }` (`open_song`), the page took that whole answer
    // for Handscore's bare `Told` — and nothing after the load ran: no project swap, the refusal
    // left standing, as a lesson the stage not shown and nothing played. ⚠ The stand-in answered
    // `null`, which is why no test saw it; it answers `open_song`'s shape now.
    const stale = { key: 'bridge.unavailable', args: { command: 'classic_load' } };

    // As a project: no lesson open, so nothing is left first and the load is the only swap.
    useLessons.setState({ problem: stale });
    await expect(openFromShelf('classic', 'greensleeves', 'project')).resolves.toBe(true);
    expect(forgetLoadedContent).toHaveBeenCalledTimes(1);
    expect(projectChanged).toHaveBeenCalledTimes(1);
    expect(useLessons.getState().problem).toBeNull();
    expect(useSong.getState().loaded?.arrangement.id).toBe('song-greensleeves');
    expect(showPanel).not.toHaveBeenCalled();
    expect(play).not.toHaveBeenCalled();

    // As lesson material: the lessons already open, so again the load is the only swap.
    await act(async () => {
      await useLessons.getState().enter();
    });
    projectChanged.mockClear();
    forgetLoadedContent.mockClear();
    useLessons.setState({ problem: stale });
    await expect(openFromShelf('classic', 'fur-elise', 'lesson')).resolves.toBe(true);
    expect(forgetLoadedContent).toHaveBeenCalledTimes(1);
    expect(projectChanged).toHaveBeenCalledTimes(1);
    expect(useLessons.getState().problem).toBeNull();
    expect(useSong.getState().loaded?.arrangement.id).toBe('song-fur-elise');
    expect(showPanel).toHaveBeenCalledWith('stage');
    expect(play).toHaveBeenCalledTimes(1);

    // ⚠ And a passage, the same door (`fixture_load`).
    await expect(openFromShelf('passage', 'scale', 'lesson')).resolves.toBe(true);
    expect(projectChanged).toHaveBeenCalledTimes(2);
    expect(useSong.getState().loaded?.arrangement.id).toBe('song-scale');
    expect(play).toHaveBeenCalledTimes(2);
  });

  it('opens a passage as a lesson', async () => {
    await shelf();
    await waitFor(() => expect(screen.getByTestId('picker-lesson-scale')).toBeTruthy());
    await act(async () => {
      fireEvent.click(screen.getByTestId('picker-lesson-scale'));
      await Promise.resolve();
    });
    expect(bridge.sent('fixture_load')).toEqual([{ id: 'scale' }]);
  });

  it('says a refusal, and loads nothing', async () => {
    invoke.mockImplementation((command: string, args?: Record<string, unknown>) =>
      command === 'classic_load'
        ? bridge.invoke('classic_load', { id: 'no-such-classic' })
        : bridge.invoke(command, args),
    );
    await shelf();
    await act(async () => {
      fireEvent.click(screen.getByTestId('picker-project-fur-elise'));
      await Promise.resolve();
    });
    expect(useLessons.getState().problem).toMatchObject({ key: 'bridge.badArgs' });
    expect(play).not.toHaveBeenCalled();
  });
});
