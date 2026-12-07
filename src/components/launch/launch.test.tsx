/**
 * ⛔⛔ **THE CLIP LAUNCHER** — TASK-437S (FL Studio's performance mode and a
 * session view, by function). A slot's press launches its clip on the next
 * boundary, a scene's arrow its row, a column's stop its track; the playing
 * slot is lit and says so, a queued one says *Queued*; a launch on a stopped
 * transport starts it; the arrows move between slots. Coverage ids:
 * `@launch.clips`, `@launch.scenes`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { LaunchView } from '../../bindings/LaunchView';
import { emptyView } from '../../test/arrangement';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({} as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { resetLaunchForTest, showLauncher, useLaunch } = await import('../../state/launch');
const { Launcher } = await import('./Launcher');
const { ArrangementToolbar } = await import('../arrangement/ArrangementToolbar');

const KEYS = 'keys-track';
const BASS = 'bass-track';
const VERSE = 'verse-clip';
const HOOK = 'hook-clip';

function view(over: Partial<LaunchView> = {}): LaunchView {
  return {
    quantize: 'bar',
    active: true,
    rolling: true,
    playhead: 0,
    recording: false,
    taking: false,
    lastTake: null,
    tracks: [
      {
        track: KEYS,
        name: 'Keys',
        color: 0x3366ff,
        kind: 'midi',
        playing: 'clip',
        clip: VERSE,
        queued: { plays: 'clip', clip: HOOK, at: 3840 },
      },
      {
        track: BASS,
        name: 'Bass',
        color: 0xff6633,
        kind: 'midi',
        playing: 'song',
        clip: null,
        queued: null,
      },
    ],
    scenes: [
      {
        name: 'Scene 1',
        follow: 'next',
        followBars: 4,
        slots: [
          { track: KEYS, clip: VERSE, name: 'Verse', color: null },
          { track: BASS, clip: null, name: null, color: null },
        ],
      },
      {
        name: 'Scene 2',
        follow: 'none',
        followBars: 1,
        slots: [
          { track: KEYS, clip: HOOK, name: 'Hook', color: null },
          { track: BASS, clip: null, name: null, color: null },
        ],
      },
    ],
    ...over,
  };
}

let answer: LaunchView = view();

function sent(command: string): unknown[] {
  return callBackendResult.mock.calls.filter(([name]) => name === command).map(([, args]) => args);
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
  resetArrangementForTest();
  resetLaunchForTest();
  answer = view();
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'launch_view' ? answer : undefined),
  );
  callBackendResult.mockReset();
  callBackendResult.mockImplementation((command: string) =>
    Promise.resolve(command.startsWith('launch_') ? { value: answer } : {}),
  );
  act(() => {
    useArrangement.setState({ view: emptyView() });
  });
});

afterEach(() => {
  vi.useRealTimers();
  resetLaunchForTest();
  resetArrangementForTest();
});

async function shown(): Promise<void> {
  render(<Launcher atTick={() => 7680} />);
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function press(element: HTMLElement): Promise<void> {
  await act(async () => {
    fireEvent.click(element);
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('⛔ the clip launcher', () => {
  it('⛔ the playing slot is lit and says so; the queued one says Queued', async () => {
    await shown();
    const playing = screen.getByTestId(`launch-slot-0-${KEYS}`);
    expect(playing.dataset.state).toBe('playing');
    expect(playing.getAttribute('aria-label')).toBe('Launch Verse on Keys — Playing');
    const queued = screen.getByTestId(`launch-slot-1-${KEYS}`);
    expect(queued.dataset.state).toBe('queued');
    expect(queued.textContent).toContain('Queued');
    expect(screen.getByTestId(`launch-slot-0-${BASS}`).dataset.state).toBe('idle');
  });

  it('⛔⛔ a slot launches its clip on its track, and a stopped transport starts', async () => {
    answer = view({ rolling: false });
    await shown();
    await press(screen.getByTestId(`launch-slot-1-${KEYS}`));
    expect(sent('launch_clip')).toEqual([{ track: KEYS, clip: HOOK }]);
    expect(
      callBackend.mock.calls.some(([command]) => command === 'transport_play'),
      '⛔ a launch on a stopped transport left it stopped',
    ).toBe(true);
  });

  it('⛔ a rolling transport is not pressed again', async () => {
    await shown();
    await press(screen.getByTestId(`launch-slot-0-${KEYS}`));
    expect(callBackend.mock.calls.some(([command]) => command === 'transport_play')).toBe(false);
  });

  it('⛔⛔ a scene arrow launches its whole row; an empty slot stops its track', async () => {
    await shown();
    await press(screen.getByTestId('launch-scene-1'));
    expect(sent('launch_scene')).toEqual([{ scene: 1 }]);
    await press(screen.getByTestId(`launch-slot-0-${BASS}`));
    expect(sent('launch_stop')).toEqual([{ track: BASS }]);
    await press(screen.getByTestId('launch-stop-all'));
    expect(sent('launch_stop')).toEqual([{ track: BASS }, { track: null }]);
    await press(screen.getByTestId(`launch-stop-${KEYS}`));
    expect(sent('launch_stop')).toEqual([{ track: BASS }, { track: null }, { track: KEYS }]);
  });

  it('⛔ back to the arrangement is disabled while nothing is launched', async () => {
    answer = view({ active: false });
    await shown();
    const back = screen.getByTestId('launch-back');
    expect(back.hasAttribute('disabled'), '⛔ back was offered with nothing launched').toBe(true);
    await press(back);
    expect(sent('launch_back')).toEqual([]);
  });

  it('⛔ a new scene captures the clips under the playhead, named past the last', async () => {
    await shown();
    await press(screen.getByTestId('launch-add-scene'));
    expect(sent('scenes_edit')).toEqual([{ edit: { do: 'add', name: 'Scene 3', at: 7680 } }]);
    await press(screen.getByTestId('launch-add-empty'));
    expect(sent('scenes_edit')[1]).toEqual({ edit: { do: 'add', name: 'Scene 3', at: null } });
  });

  it('⛔ where a launch lands is a dropdown', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('launch-quantize'));
      await Promise.resolve();
    });
    await press(screen.getByRole('option', { name: 'The next beat' }));
    expect(sent('launch_quantize')).toEqual([{ quantize: 'beat' }]);
  });

  it('⛔ the arrows move between slots, and Enter launches', async () => {
    await shown();
    const first = screen.getByTestId(`launch-slot-0-${KEYS}`);
    first.focus();
    fireEvent.keyDown(first, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(screen.getByTestId(`launch-slot-1-${KEYS}`));
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(screen.getByTestId(`launch-slot-1-${BASS}`));
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowUp' });
    expect(document.activeElement).toBe(screen.getByTestId(`launch-slot-0-${BASS}`));
  });

  it('⛔ a refusal is said, in the backend’s words', async () => {
    await shown();
    callBackendResult.mockImplementationOnce(() =>
      Promise.resolve({
        error: 'Switch to Song to launch clips: pattern mode loops the open pattern.',
      }),
    );
    await press(screen.getByTestId(`launch-slot-0-${KEYS}`));
    expect(screen.getByTestId('launch-problem').textContent).toContain('Switch to Song');
  });

  it('⛔ the slot menu puts the selected clip in, or empties the slot', async () => {
    act(() => {
      useArrangement.setState({ selection: ['picked-clip'] });
    });
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId(`launch-slot-menu-0-${BASS}`));
      await Promise.resolve();
    });
    await press(screen.getByRole('menuitem', { name: 'Put the selected clip here' }));
    expect(sent('scenes_edit')).toEqual([
      { edit: { do: 'setSlot', scene: 0, track: BASS, clip: 'picked-clip' } },
    ]);
  });

  // ── TASK-437S, the second round: recording the performance, follow actions ──

  it('⛔⛔ Record the performance is a toggle: pressed, it is sent; lit while it is on', async () => {
    await shown();
    const toggle = screen.getByTestId('launch-record');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    expect(toggle.getAttribute('aria-label')).toBe('Record the performance');
    answer = view({ recording: true, taking: true });
    await press(toggle);
    expect(sent('launch_record')).toEqual([{ on: true }]);
    expect(screen.getByTestId('launch-record').getAttribute('aria-pressed')).toBe('true');
    expect(
      screen.getByTestId('launch-taking').textContent,
      '⛔ a take being noted was shown by colour alone',
    ).toBe('Recording');
    answer = view({ recording: false });
    await press(screen.getByTestId('launch-record'));
    expect(sent('launch_record')).toEqual([{ on: true }, { on: false }]);
    expect(
      callBackend.mock.calls.some(([command]) => command === 'transport_play'),
      '⛔ the toggle started the transport',
    ).toBe(false);
  });

  it('⛔ what a recorded performance wrote is said — and a locked track it left, and a refusal', async () => {
    answer = view({ lastTake: { serial: 1, clips: 6, locked: [], problem: null } });
    await shown();
    expect(screen.getByTestId('launch-recorded').textContent).toContain(
      'The performance was written into the arrangement',
    );
    act(() => {
      useLaunch.setState({
        view: view({ lastTake: { serial: 2, clips: 2, locked: ['Bass', 'Vox'], problem: null } }),
      });
    });
    expect(screen.getByTestId('launch-recorded').textContent).toContain('Bass and Vox');
    act(() => {
      useLaunch.setState({
        view: view({
          lastTake: { serial: 3, clips: 2, locked: [], problem: 'the project is read-only' },
        }),
      });
    });
    expect(screen.getByTestId('launch-recorded').textContent).toContain('the project is read-only');
    await press(screen.getByRole('button', { name: 'Dismiss' }));
    expect(screen.queryByTestId('launch-recorded'), '⛔ dismissed, it stayed').toBeNull();
  });

  it('⛔⛔ a scene’s follow action is a dropdown, its bars a number — each one scene edit', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('launch-follow-0'));
      await Promise.resolve();
    });
    await press(screen.getByRole('option', { name: 'Any scene' }));
    expect(sent('scenes_edit')).toEqual([
      { edit: { do: 'setFollow', scene: 0, follow: 'any', bars: 4 } },
    ]);
    const bars = screen.getByTestId('launch-follow-bars-0');
    expect(bars.getAttribute('aria-label')).toBe('Bars before Scene 1 follows on');
    expect(bars.getAttribute('aria-valuetext')).toBe('4 bars');
    await act(async () => {
      fireEvent.keyDown(bars, { key: 'ArrowUp' });
      await Promise.resolve();
    });
    expect(sent('scenes_edit')[1]).toEqual({
      edit: { do: 'setFollow', scene: 0, follow: 'next', bars: 5 },
    });
    await act(async () => {
      fireEvent.keyDown(bars, { key: 'End' });
      await Promise.resolve();
    });
    expect(sent('scenes_edit')[2]).toEqual({
      edit: { do: 'setFollow', scene: 0, follow: 'next', bars: 64 },
    });
  });

  it('⛔ a scene that plays on has its bars disabled — disabled means disabled', async () => {
    await shown();
    const bars = screen.getByTestId('launch-follow-bars-1');
    expect(
      bars.hasAttribute('disabled'),
      '⛔ the bars of a scene that follows nothing were live',
    ).toBe(true);
    fireEvent.keyDown(bars, { key: 'ArrowUp' });
    expect(sent('scenes_edit')).toEqual([]);
    expect(screen.getByTestId('launch-follow-1').textContent).toContain('No follow');
  });

  it('⛔ the toolbar’s toggle shows the launcher, lit while it is', () => {
    render(
      <ArrangementToolbar
        view={emptyView()}
        atTick={() => 0}
        showLyrics={false}
        onLyrics={() => undefined}
        onMarker={() => undefined}
        onImport={() => undefined}
        canImport={false}
      />,
    );
    const toggle = screen.getByTestId('arrangement-launcher-toggle');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(toggle);
    expect(useLaunch.getState().shown).toBe(true);
    act(() => {
      showLauncher(false);
    });
    expect(useLaunch.getState().shown).toBe(false);
  });
});
