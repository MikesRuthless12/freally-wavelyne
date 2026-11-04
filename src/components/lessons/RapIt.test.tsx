/**
 * ⛔⛔ **RAP IT IN RAP & FLOW'S FLOW STEP** — Phase M5 (Handscore's FR-161, its flow grid's *Rap it*
 * at `7949472`, ported into the making step), against the lessons' stand-in:
 *
 * - offered in Rap & Flow's flow steps only — with its Listen switch off, the switch itself;
 * - Rap it: the take starts on the bridge (`lessons_flow_take_start`), the privacy light asked, the
 *   syllables heard counted as they come (`lessons_flow_take_status`, polled);
 * - Stop: its last syllables settle, then it is timed — how many were heard of how many, and its
 *   pocket, as the flow grid says it;
 * - ⛔ a take let go (another step) is stopped and its input closed — nothing of it kept.
 */

import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { CourseView, DayView } from '../../score/lib/bridge-types';
import type * as IpcModule from '../../score/lib/ipc';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { resetListen } from '../../score/state/listen';
import { mockLessons, type LessonsBridge } from '../../score/test/ipc-mock-lessons';
import { MakeStep } from './MakeStep';
import type * as LayoutModule from '../../state/layout';
import type * as TransportModule from '../../state/transport';

const { invoke, stopTransport } = vi.hoisted(() => ({
  invoke: vi.fn(),
  stopTransport: vi.fn(() => Promise.resolve()),
}));
vi.mock('../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));
vi.mock('../../state/layout', async (importOriginal) => ({
  ...(await importOriginal<typeof LayoutModule>()),
  showPanel: vi.fn(),
}));
vi.mock('../../state/transport', async (importOriginal) => ({
  ...(await importOriginal<typeof TransportModule>()),
  stop: stopTransport,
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
  stopTransport.mockClear();
  resetLessonsForTest();
  resetListen();
});

/** The lessons open on `course`'s Day `n`, on its step `step`, Listen on or off. */
async function onStep(course: string, n: number, step: number, listen: boolean) {
  bridge.state.open = true;
  bridge.state.listen[course] = listen;
  const map = await bridge.invoke<CourseView>('lessons_course', { course });
  const day = await bridge.invoke<DayView>('lessons_day', { course, day: n, today: 1 });
  useLessons.setState({ open: true, course: map, day, step });
  const shown = day.steps[step]!;
  render(<MakeStep step={shown} />);
  return shown;
}

describe('⛔⛔ Rap it (FR-161)', () => {
  it('is offered in Rap & Flow’s flow step, its Listen switch first while it is off', async () => {
    await onStep('rap', 1, 6, false);
    expect(screen.queryByTestId('make-rap-it')).toBeNull();
    const listen = screen.getByTestId('make-rap-listen');
    // ⛔ The hardware set's rendered switch (`controls/Toggle`), off.
    expect(listen.getAttribute('role')).toBe('switch');
    expect(listen.getAttribute('aria-checked')).toBe('false');
    await act(async () => {
      fireEvent.click(listen);
      await Promise.resolve();
    });
    expect(bridge.sent('listen_set')).toEqual([{ courses: { rap: true } }]);
    expect(screen.getByTestId('make-rap-it').textContent).toBe('Rap it');
    // The privacy light stands beside it.
    expect(screen.getByTestId('make-rap-light')).toBeTruthy();
  });

  it('is not offered in another course’s step, nor in Rap & Flow’s steps that are not a flow', async () => {
    const step = await onStep('songwriting', 6, 2, true);
    expect(step.tool).toBe('lyrics');
    expect(screen.queryByTestId('make-rap')).toBeNull();
    cleanup();
    const flow = await onStep('rap', 30, 4, true);
    expect(flow.tool).toBe('flow');
    expect(screen.getByTestId('make-rap')).toBeTruthy();
  });

  it('starts a take, counts the syllables heard, and times it once its last ones settle', async () => {
    await onStep('rap', 1, 6, true);
    await act(async () => {
      fireEvent.click(screen.getByTestId('make-rap-it'));
      await Promise.resolve();
    });
    expect(bridge.sent('lessons_flow_take_start')).toEqual([undefined]);
    expect(screen.getByTestId('make-rap-heard').textContent).toBe('Syllables heard: 0');
    // The privacy light asked of the bridge as the take opened its input.
    expect(bridge.sent('listen_status').length).toBeGreaterThan(0);
    bridge.state.rap!.heard = 5;
    await waitFor(() =>
      expect(screen.getByTestId('make-rap-heard').textContent).toBe('Syllables heard: 5'),
    );
    await act(async () => {
      fireEvent.click(screen.getByTestId('make-rap-stop'));
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByTestId('make-rapped')).toBeTruthy());
    // Settled once, then timed: 5 of the 8 placed, its pocket as the flow grid says it.
    expect(bridge.sent('lessons_flow_take_stop')).toHaveLength(2);
    expect(screen.getByTestId('make-rapped').textContent).toBe(
      'Your take: 5 of 8 syllables heard · Pocket: 12 ms behind the grid · 18 ms off it on average',
    );
    // ⛔ Kept for the step's Check, on the bridge — never here.
    expect(bridge.state.rapped).toBe(5);
    expect(useLessons.getState().rap).toEqual({
      kind: 'idle',
      rapped: expect.objectContaining({ matched: 5, syllables: 8 }) as unknown,
    });
  });

  it('says why the bridge refused a take, and starts none', async () => {
    await onStep('rap', 1, 6, true);
    // Rap & Flow's Listen switched off on the bridge's side meanwhile: refused.
    bridge.state.listen.rap = false;
    await act(async () => {
      fireEvent.click(screen.getByTestId('make-rap-it'));
      await Promise.resolve();
    });
    expect(useLessons.getState().rap.kind).toBe('idle');
    expect(useLessons.getState().problem?.key).toBe('bridge.badArgs');
    expect(screen.queryByTestId('make-rap-heard')).toBeNull();
  });

  it('⛔ lets a take go when the step is left: the song stopped, the input closed', async () => {
    await onStep('rap', 1, 6, true);
    await act(async () => {
      fireEvent.click(screen.getByTestId('make-rap-it'));
      await Promise.resolve();
    });
    expect(useLessons.getState().rap.kind).toBe('rapping');
    act(() => {
      useLessons.getState().goStep(0);
    });
    expect(useLessons.getState().rap).toEqual({ kind: 'idle', rapped: null });
    expect(stopTransport).toHaveBeenCalled();
    expect(bridge.sent('listen_close')).toContainEqual({ purpose: 'lesson' });
  });
});
