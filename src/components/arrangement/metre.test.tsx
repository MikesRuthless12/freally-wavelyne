/**
 * ⛔ **The metre, which the model has always had and nothing could change.**
 *
 * `setTimeSignature` has existed since TASK-051, the project has carried the
 * map since Phase 3, `bars.ts` reads it and the ruler draws it — and there was
 * **no control anywhere in the interface**. TASK-051 was ticked for both this
 * and marker removal. HANDOFF § OPEN item 8.
 *
 * ⚠ Which is why this asserts on the COMMAND. A test that only checked the
 * picker rendered would have passed on the three phases where it did not exist.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({ value: undefined } as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { Arrangement } = await import('./Arrangement');

const PPQ = 960;
const BAR = PPQ * 4;

function view(overrides: Partial<ArrangementView> = {}): ArrangementView {
  return {
    tracks: [],
    lengthTicks: BAR * 40,
    contentEndTicks: BAR * 40,
    maxLengthTicks: BAR * 4000,
    maxLengthMinutes: 120,
    ppq: PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    loopSpan: { start: 0, end: BAR * 4, enabled: false },
    markers: [],
    settings: { snapTicks: 0, metronome: false, scale: { root: 0, kind: 'major' }, seed: 0 },
    lengthSeconds: 80,
    ...overrides,
  };
}

function seed(overrides: Partial<ArrangementView> = {}): void {
  act(() => {
    useArrangement.setState({ view: view(overrides) });
  });
}

/** The map the last `setTimeSigMap` carried, if any. */
function sentMap(): { numerator: number; denominator: number }[] | null {
  const call = callBackendResult.mock.calls
    .filter(
      ([command, args]) =>
        command === 'arrangement_edit' &&
        (args as { edit?: { do?: string } } | undefined)?.edit?.do === 'setTimeSigMap',
    )
    .at(-1);
  if (call === undefined) return null;
  return (call[1] as { edit: { map: { numerator: number; denominator: number }[] } }).edit.map;
}

beforeEach(() => {
  resetArrangementForTest();
  callBackendResult.mockClear();
});

afterEach(() => {
  resetArrangementForTest();
});

describe('the metre', () => {
  it('⛔ choosing one commits it to the project', () => {
    seed();
    render(<Arrangement />);

    const picker = screen.getByTestId('arrangement-metre');
    expect(picker).toHaveValue('4/4');

    fireEvent.change(picker, { target: { value: '6/8' } });

    const map = sentMap();
    expect(map).not.toBeNull();
    expect(map?.[0]).toMatchObject({ numerator: 6, denominator: 8 });
  });

  it('⛔ it draws what the PROJECT says, so undo moves it too', () => {
    seed({ timeSigMap: [{ tick: 0, numerator: 7, denominator: 8 }] });
    render(<Arrangement />);
    expect(screen.getByTestId('arrangement-metre')).toHaveValue('7/8');
  });

  it('⚠ a metre the stock list does not have is offered rather than silently redrawn', () => {
    // A project file can carry anything. Showing 4/4 for a project in 11/16
    // would be a control that lies about the session it is in.
    seed({ timeSigMap: [{ tick: 0, numerator: 11, denominator: 16 }] });
    render(<Arrangement />);
    expect(screen.getByTestId('arrangement-metre')).toHaveValue('11/16');
  });
});
