/**
 * ⛔⛔ **A LESSON'S ASK FOR THE LYRIC LANE, AS THE ARRANGEMENT TAKES IT** — TASK-402, 425.2
 * (F2R6, F2R7).
 *
 * - ⛔ **Only a new ask shows the lane** (F2R7): the arrangement mounted again — docked back from
 *   a window of its own — showed a lane the producer had hidden, from an ask made long before.
 * - ⛔ **An ask made in another window reaches it** (F2R6): the Lessons panel is always in the
 *   application window and the arrangement can be a window of its own; the arrangement follows
 *   the asks Rust keeps beside the attention (`state/lyricLane.ts`).
 *
 * ⚠ The real `<Arrangement />`, `lyricwiring.test.tsx`'s way: the toggle a producer presses, the
 * lane it draws.
 */

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { resetArrangementForTest, setCanvasWidth, useArrangement } from '../../state/arrangement';
import { askForLyricLane, resetLyricLaneAskForTest } from '../../state/lyricLane';
import { resetLyricsForTest } from '../../state/lyrics';
import { publishSnapshot, resetMetersForTest } from '../../state/meters';
import { useMixer } from '../../state/seam';
import { idleSnapshot } from '../../test/snapshot';

import { Arrangement } from './Arrangement';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { emptyView } from '../../test/arrangement';

const TRACK = '11111111-2222-3333-4444-555555555555';

/** What Rust keeps of the asks (F2R6's Rust half). */
const held = { asked: 0, flow: false };

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<unknown>(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

function track(): ArrangementTrack {
  return {
    id: TRACK,
    kind: 'audio',
    name: 'Lead vocal',
    color: 0,
    height: 100,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 0,
    drumKit: false,
    comp: [],
  };
}

async function settle(): Promise<void> {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

const lane = () => screen.queryByTestId('lyric-lane');

beforeEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
  resetLyricLaneAskForTest();
  held.asked = 0;
  held.flow = false;
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) => {
    if (command === 'attention') {
      return Promise.resolve({ selected: null, clip: null, lyricLane: { ...held } });
    }
    return Promise.resolve(undefined);
  });
  callBackendResult.mockImplementation(() => Promise.resolve({ value: undefined }));
  act(() => {
    useArrangement.setState({ view: emptyView({ tracks: [track()] }) });
    useMixer.setState({ selected: TRACK });
  });
  setCanvasWidth(800);
});

afterEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
  resetLyricLaneAskForTest();
});

describe('⛔ a lesson’s ask for the lyric lane', () => {
  it('⛔ shows the lane; the producer’s toggle hides it again', async () => {
    render(<Arrangement />);
    await settle();
    expect(lane()).toBeNull();
    act(() => {
      askForLyricLane();
    });
    await settle();
    expect(lane()).not.toBeNull();
    await userEvent.click(screen.getByTestId('arrangement-lyrics'));
    await settle();
    expect(lane()).toBeNull();
  });

  it('⛔⛔ an old ask does not show the lane again when the arrangement mounts again (F2R7)', async () => {
    // ▶ Docked back from a window of its own, the arrangement mounts afresh — and every ask ever
    // made showed the lane, though the producer had hidden it.
    const first = render(<Arrangement />);
    await settle();
    act(() => {
      askForLyricLane();
    });
    await settle();
    await userEvent.click(screen.getByTestId('arrangement-lyrics'));
    await settle();
    expect(lane()).toBeNull();
    first.unmount();

    render(<Arrangement />);
    await settle();
    expect(lane(), '⛔ an old ask showed the hidden lane again').toBeNull();
    // ⚠ A new one still does.
    act(() => {
      askForLyricLane();
    });
    await settle();
    expect(lane()).not.toBeNull();
  });

  it('⛔⛔ an ask made in another window shows the lane in this one (F2R6)', async () => {
    // ▶ The Lessons panel is in the application window; this arrangement may be in a window of
    // its own. Rust keeps the ask beside the attention and moves the attention counter.
    render(<Arrangement />);
    await settle();
    await act(async () => {
      publishSnapshot(idleSnapshot({ attention: 1 }));
      await Promise.resolve();
    });
    await settle();
    expect(lane()).toBeNull();

    held.asked = 1;
    await act(async () => {
      publishSnapshot(idleSnapshot({ attention: 2 }));
      await Promise.resolve();
    });
    await settle();
    expect(lane(), '⛔ the other window’s ask never reached this arrangement').not.toBeNull();
  });
});
