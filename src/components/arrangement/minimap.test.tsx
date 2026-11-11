/**
 * ⛔⛔ **A MINI PREVIEW OF THE SONG ON THE ZOOM BAR** — TASK-437S (FL Studio draws the playlist's
 * clips small along its scrollbar). The whole song's clips, coarsely — per track, the runs a clip
 * covers (`arrangement_overview`, Rust's `playlist::overview`) — drawn under the thumb across the
 * bar's own scale, one lane a track, in its colour; read again when the clips change. ⚠ A
 * picture: it takes no pointer and says nothing to a screen reader the bar does not.
 * Coverage id: `@arrange.zoom-bar-preview`.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementOverview } from '../../bindings/ArrangementOverview';
import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const OVERVIEW: ArrangementOverview = {
  endTick: FIXTURE_BAR * 40,
  lanes: [
    { track: 'drums', color: 0x00c8_5a5a, spans: [[0, FIXTURE_BAR * 8]] },
    {
      track: 'bass',
      color: 0x005a_9bc8,
      spans: [
        [FIXTURE_BAR * 4, FIXTURE_BAR * 8],
        [FIXTURE_BAR * 16, FIXTURE_BAR * 20],
      ],
    },
  ],
};

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { Scrollbar } = await import('./Scrollbar');

beforeEach(() => {
  resetArrangementForTest();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'arrangement_overview' ? OVERVIEW : undefined),
  );
});

afterEach(() => {
  resetArrangementForTest();
  callBackend.mockReset();
});

async function shown(): Promise<HTMLElement> {
  act(() => {
    useArrangement.setState({ view: emptyView({ clipRevision: 'r1' }) });
  });
  render(<Scrollbar />);
  await act(async () => {
    await Promise.resolve();
  });
  return screen.getByTestId('arrangement-minimap');
}

describe('⛔ the zoom bar’s mini preview', () => {
  it('⛔ draws every run of every track, one lane each, across the song', async () => {
    const map = await shown();
    expect(callBackend).toHaveBeenCalledWith('arrangement_overview', {});
    const runs = [...map.querySelectorAll('rect')].map((rect) => ({
      x: Number(rect.getAttribute('x')),
      y: Number(rect.getAttribute('y')),
      width: Number(rect.getAttribute('width')),
    }));
    expect(runs).toEqual([
      { x: 0, y: 0, width: FIXTURE_BAR * 8 },
      { x: FIXTURE_BAR * 4, y: 1, width: FIXTURE_BAR * 4 },
      { x: FIXTURE_BAR * 16, y: 1, width: FIXTURE_BAR * 4 },
    ]);
    // ⚠ Across the bar's own scale: the song's whole length, the view box's width.
    expect(map.getAttribute('viewBox')).toBe(`0 0 ${String(FIXTURE_BAR * 40)} 2`);
  });

  it('⚠ is a picture: hidden from a screen reader, never under the pointer', async () => {
    const map = await shown();
    expect(map).toHaveAttribute('aria-hidden', 'true');
    expect(map.getAttribute('class')).toContain('wavelyne-arr-minimap');
  });

  it('⛔ is read again when the clips change', async () => {
    await shown();
    callBackend.mockClear();
    await act(async () => {
      useArrangement.setState({ view: emptyView({ clipRevision: 'r2' }) });
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('arrangement_overview', {});
  });
});
