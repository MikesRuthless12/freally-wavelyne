/**
 * ⛔⛔ **A MARKER CAN BE TAKEN OFF AGAIN.**
 *
 * ▶ **Found by the whole-tree sweep at TASK-139.** `removeMarker` existed in
 * `state/arrangement.ts`, worked, and had **zero callers anywhere** — this
 * project's signature defect, *a mechanism that outlived its only caller*,
 * recorded eighteen times now and this one **user-visible**: a producer could
 * put flags on the timeline and had no way at all to take one off.
 *
 * ⚠ **The button is a toggle decided at PRESS time**, because knowing whether a
 * marker is under the playhead needs the playhead, and subscribing to it in this
 * component is a measured regression the file already records — `usePlayhead()`
 * there re-rendered two hundred rows twelve thousand times a second for a number
 * nothing was drawing.
 *
 * ⛔ **So these assert on the COMMAND the press sends**, which is the only thing
 * that reaches the model. `ProjectField::Markers` is one compound field, so both
 * halves are the same `setMarkers` edit with a different list — and a test that
 * checked the button's label would pass over a press that sent nothing.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({ value: undefined } as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { addMarker, removeMarker, resetArrangementForTest, useArrangement } =
  await import('../../state/arrangement');

function view(markers: ArrangementView['markers']): ArrangementView {
  return emptyView({
    markers: markers,
    settings: {
      snap: 'bar',
      metronome: false,
      scaleLock: false,
      scale: { root: 0, kind: 'major' },
      seed: 0,
      mixerView: 'full',
      masterEffectsOff: false,
    },
  });
}

/** The marker list the last `setMarkers` edit carried, if any. */
function sentMarkers(): { tick: number }[] | null {
  const calls = callBackendResult.mock.calls.filter(
    ([command, args]) =>
      command === 'arrangement_edit' &&
      (args as { edit?: { do?: string } } | undefined)?.edit?.do === 'setMarkers',
  );
  const last = calls.at(-1);
  if (last === undefined) return null;
  return (last[1] as { edit: { markers: { tick: number }[] } }).edit.markers;
}

beforeEach(() => {
  callBackendResult.mockClear();
  resetArrangementForTest();
});

afterEach(() => {
  resetArrangementForTest();
});

describe('⛔⛔ the state can take a marker off, and something calls it', () => {
  it('removeMarker sends the list WITHOUT that marker', async () => {
    act(() => {
      useArrangement.setState({
        view: view([
          { tick: 0, name: 'A', color: 0 },
          { tick: FIXTURE_BAR, name: 'B', color: 0 },
        ]),
      });
    });

    await removeMarker(FIXTURE_BAR);

    const sent = sentMarkers();
    expect(sent, 'removeMarker sent no edit at all').not.toBeNull();
    expect(sent?.map((marker) => marker.tick)).toEqual([0]);
  });

  it('addMarker sends the list WITH it', async () => {
    act(() => {
      useArrangement.setState({ view: view([]) });
    });

    await addMarker(FIXTURE_BAR * 2, 'Chorus');

    expect(sentMarkers()?.map((marker) => marker.tick)).toEqual([FIXTURE_BAR * 2]);
  });

  it('⛔ and the two are inverses — add then remove leaves what was there', async () => {
    // ⚠ The rounding matters: `addMarker` rounds, so `removeMarker` has to be
    // given the rounded tick or it takes nothing off and the press does
    // nothing at all. ▶ That is the bug a tolerance-free comparison would hide.
    act(() => {
      useArrangement.setState({ view: view([{ tick: 0, name: 'A', color: 0 }]) });
    });

    await addMarker(FIXTURE_BAR + 0.4, 'Drop');
    const after = sentMarkers() ?? [];
    expect(after.map((marker) => marker.tick)).toEqual([0, FIXTURE_BAR]);

    act(() => {
      useArrangement.setState({ view: view(after as ArrangementView['markers']) });
    });
    await removeMarker(FIXTURE_BAR);
    expect(sentMarkers()?.map((marker) => marker.tick)).toEqual([0]);
  });
});

describe('the button on the arrangement', () => {
  it('⛔ carries a label that names BOTH things it does', async () => {
    // ⛔ A control whose meaning you have to discover by pressing it is worse
    // than two controls. ⚠ Against the catalogue's own words, so a translation
    // that dropped half the sentence is caught rather than the key's presence.
    const { Arrangement } = await import('./Arrangement');
    act(() => {
      useArrangement.setState({ view: view([]) });
    });
    render(<Arrangement />);

    const button = screen.getByTestId('arrangement-add-marker');
    const label = button.getAttribute('aria-label') ?? '';
    expect(label).toMatch(/marker/i);
    // ⚠ The English catalogue says "…, or take one off if it is already there".
    expect(label).toMatch(/take one off/i);
  });

  it('pressing it with no marker there ADDS one', async () => {
    const { Arrangement } = await import('./Arrangement');
    act(() => {
      useArrangement.setState({ view: view([]) });
    });
    render(<Arrangement />);

    fireEvent.click(screen.getByTestId('arrangement-add-marker'));
    await act(async () => {
      await Promise.resolve();
    });

    expect(sentMarkers()?.length, 'the press sent no edit').toBe(1);
  });

  it('⛔⛔ pressing it with a marker ALREADY THERE takes it off', async () => {
    // ⛔⛔ **THIS IS THE ONE THAT MATTERS, and the first version of this file
    // could not fail it.** That version seeded an empty marker list and asserted
    // only that *some* `setMarkers` edit was sent — which an add-only button, the
    // one that actually shipped, does perfectly well. ▶ Found by putting the
    // shipped behaviour back and watching the file stay green.
    //
    // ⚠ `playheadNow()` answers `null` with no engine, so `atTick()` is 0 — which
    // is why the marker is seeded at tick 0 rather than somewhere prettier.
    const { Arrangement } = await import('./Arrangement');
    act(() => {
      useArrangement.setState({ view: view([{ tick: 0, name: 'A', color: 0 }]) });
    });
    render(<Arrangement />);

    fireEvent.click(screen.getByTestId('arrangement-add-marker'));
    await act(async () => {
      await Promise.resolve();
    });

    expect(sentMarkers(), 'the press sent no edit').not.toBeNull();
    expect(sentMarkers(), 'the marker under the playhead was not taken off').toEqual([]);
  });
});
