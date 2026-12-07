/**
 * ⛔⛔ **WAVELYNE SUB'S ANALYSER RIDES THE FACES' ONE LOOP** — TASK-679D (L2).
 *
 * ▶ Its face read `sub_view` on an interval of its own, ten times a second for as long as it was
 * mounted: in a hidden window, with the transport stopped and nothing sounding. Now it reads on
 * `state/faces.ts`' loop (`useFaceRider`): every 100 ms while anything sounds, once a second
 * while the session is still, and not at all in a hidden window. Coverage id: `@perf.face-idle`.
 */
import { act, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PanelParam } from '../../bindings/PanelParam';
import { callBackend } from '../../lib/backend';
import { resetFaces } from '../../state/faces';
import { resetPanelsForTest, usePanels } from '../../state/panels';
import { pass, startFacesClock, stopFacesClock } from '../../test/facesClock';
import { SubFace } from './LowEndFaces';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

/** Sub's view with its levels in and out at `db`. */
function subView(db: number) {
  return {
    readings: {
      pitchHz: 55,
      voiced: db > -60,
      sub1Db: db,
      sub2Db: db,
      sub2Hz: 50,
      steadyDb: 0,
      inputDb: db,
      outputDb: db,
    },
    inputDb: Array.from({ length: 96 }, () => db),
    outputDb: Array.from({ length: 96 }, () => db),
  };
}

let level = -120;

const reads = () =>
  vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'sub_view').length;

beforeEach(() => {
  level = -120;
  resetPanelsForTest();
  startFacesClock();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve((command === 'sub_view' ? subView(level) : undefined) as never),
  );
});

afterEach(() => {
  resetFaces();
  vi.clearAllMocks();
  stopFacesClock();
});

const PARAMS = [
  { id: 'resolution', value: 1 },
  { id: 'readout', value: 0 },
] as unknown as PanelParam[];

describe('⛔ Sub’s analyser', () => {
  it('⛔ reads once a second while nothing sounds, not ten times', async () => {
    render(<SubFace track="t1" device="sub1" params={PARAMS} />);
    // ⚠ Lively first: half a second at frame rate, then quiet.
    await pass(1_000);
    const before = reads();
    await pass(3_000);
    const quiet = reads() - before;
    expect(quiet).toBeGreaterThanOrEqual(2);
    expect(quiet).toBeLessThanOrEqual(4);
  });

  it('⛔ reads ten times a second while it hears something', async () => {
    level = -12;
    render(<SubFace track="t1" device="sub1" params={PARAMS} />);
    await pass(1_000);
    const before = reads();
    await pass(1_000);
    const lively = reads() - before;
    expect(lively).toBeGreaterThanOrEqual(8);
    expect(lively).toBeLessThanOrEqual(11);
  });

  it('⛔ reads nothing in a hidden window', async () => {
    level = -12;
    render(<SubFace track="t1" device="sub1" params={PARAMS} />);
    await pass(500);
    act(() => {
      usePanels.setState({ awake: false });
    });
    const before = reads();
    await pass(2_000);
    expect(reads() - before).toBe(0);
    // ⚠ Shown again, it reads again.
    act(() => {
      usePanels.setState({ awake: true });
    });
    await pass(500);
    expect(reads() - before).toBeGreaterThan(0);
  });
});
