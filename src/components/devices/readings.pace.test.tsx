/**
 * ⛔⛔ **EVERY FACE'S OWN READINGS RIDE THE FACES' ONE LOOP** — TASK-679D.
 *
 * ▶ Seven hooks read a face's own figures (`device_readings`, a view command, the Wavetable's
 * glance), each on an interval of its own: ten to twenty asks a second for as long as the face
 * was mounted, the session silent and stopped or not, and two of them in a hidden window too.
 * Now each asks through `state/faceAsk.ts`, on `state/faces.ts`' loop: at its own rate while
 * its answer changes, once a second while it does not, and never in a hidden window.
 * Coverage id: `@perf.idle` (each face at rest).
 */
import { act, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { callBackend } from '../../lib/backend';
import { resetFaceAsks } from '../../state/faceAsk';
import { resetFaces } from '../../state/faces';
import { publishSnapshot, resetMetersForTest } from '../../state/meters';
import { resetPanelsForTest, usePanels } from '../../state/panels';
import { pass, startFacesClock, stopFacesClock } from '../../test/facesClock';
import { idleSnapshot } from '../../test/snapshot';
import { useEchoReadings } from './echoreverb/readings';
import { useDeviceReadings } from './faceReadings';
import { useDeviceReadings as useFlagshipReadings } from './flagship/useDeviceReadings';
import { usePolled } from './m12faces/live';
import { useReadings } from './m13b/readings';
import { useShaperReadings } from './shaper/live';
import { useWavetableLivePoll } from './wavetable/live';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

/** ⚠ Whether each answer differs from the last: something sounding. */
let lively = false;
let turn = 0;

const asks = (command: string) =>
  vi.mocked(callBackend).mock.calls.filter(([asked]) => asked === command).length;

beforeEach(() => {
  lively = false;
  turn = 0;
  resetPanelsForTest();
  startFacesClock();
  vi.mocked(callBackend).mockImplementation((command: string) => {
    if (lively) turn += 1;
    if (command === 'device_readings') return Promise.resolve([turn, 0.5, 0, 0] as never);
    if (command === 'eq_view') return Promise.resolve({ curve: [turn, 1, 2] } as never);
    if (command === 'wavetable_live') return Promise.resolve({ voices: turn } as never);
    return Promise.resolve(undefined as never);
  });
});

afterEach(() => {
  resetFaceAsks();
  resetFaces();
  resetMetersForTest();
  vi.clearAllMocks();
  stopFacesClock();
});

function Plain() {
  useDeviceReadings('d1');
  return null;
}
function Flagship() {
  useFlagshipReadings('d1');
  return null;
}
function Polled() {
  usePolled<{ curve: number[] }>('eq_view', { device: 'd1' });
  return null;
}
function Thirteen() {
  useReadings('d1');
  return null;
}
function Echo() {
  useEchoReadings('d1');
  return null;
}
function Shaper() {
  useShaperReadings('d1');
  return null;
}
function Wavetable() {
  useWavetableLivePoll('d1');
  return null;
}

/** Each hook: what mounts it, the command it asks, and how many asks a second while lively. */
const HOOKS = [
  {
    name: 'the faces’ own readings (faceReadings)',
    Face: Plain,
    command: 'device_readings',
    fast: 10,
  },
  { name: 'the flagship faces’ readings', Face: Flagship, command: 'device_readings', fast: 10 },
  { name: 'the M12 faces’ views (usePolled)', Face: Polled, command: 'eq_view', fast: 10 },
  { name: 'the M13 faces’ readings', Face: Thirteen, command: 'device_readings', fast: 10 },
  { name: 'Echo Reverb’s readings', Face: Echo, command: 'device_readings', fast: 10 },
  { name: 'the Shaper’s readings', Face: Shaper, command: 'device_readings', fast: 20 },
  { name: 'the Wavetable’s glance', Face: Wavetable, command: 'wavetable_live', fast: 16 },
] as const;

describe.each(HOOKS)('⛔ $name', ({ Face, command, fast }) => {
  it('⛔ asks once a second while its answer does not change', async () => {
    render(<Face />);
    // ⚠ Lively first: half a second at frame rate, then quiet.
    await pass(1_000);
    const before = asks(command);
    await pass(3_000);
    const quiet = asks(command) - before;
    expect(quiet).toBeGreaterThanOrEqual(2);
    expect(quiet).toBeLessThanOrEqual(4);
  });

  it('⛔ asks at its own rate while its answer changes', async () => {
    lively = true;
    render(<Face />);
    await pass(1_000);
    const before = asks(command);
    await pass(1_000);
    const busy = asks(command) - before;
    expect(busy).toBeGreaterThanOrEqual(Math.floor(fast * 0.75));
    expect(busy).toBeLessThanOrEqual(fast + 1);
  });

  it('⛔ asks nothing in a hidden window', async () => {
    lively = true;
    render(<Face />);
    await pass(500);
    act(() => {
      usePanels.setState({ awake: false });
    });
    await pass(200);
    const before = asks(command);
    await pass(2_000);
    expect(asks(command) - before).toBe(0);
    // ⚠ Shown again, it asks again.
    act(() => {
      usePanels.setState({ awake: true });
    });
    await pass(500);
    expect(asks(command) - before).toBeGreaterThan(0);
  });

  it('⛔ asks nothing when it is mounted in a hidden window, until the window shows', async () => {
    act(() => {
      usePanels.setState({ awake: false });
    });
    render(<Face />);
    await pass(2_000);
    expect(asks(command)).toBe(0);
    act(() => {
      usePanels.setState({ awake: true });
    });
    await pass(100);
    expect(asks(command)).toBeGreaterThan(0);
  });

  it('⛔ stops asking when its face goes', async () => {
    lively = true;
    const view = render(<Face />);
    await pass(500);
    view.unmount();
    await pass(100);
    const before = asks(command);
    await pass(2_000);
    expect(asks(command) - before).toBe(0);
  });
});

describe('⛔ a still session that starts to sound', () => {
  it('⛔ a level on the meters brings the asks back at once, not a second later', async () => {
    publishSnapshot(idleSnapshot());
    render(<Plain />);
    // ⚠ Still: the asks have slowed to one a second, and one has just gone.
    await pass(2_050);
    const before = asks('device_readings');
    // A channel sounds: the meters' own news.
    act(() => {
      publishSnapshot(
        idleSnapshot({}, { channels: [{ peak: 0.5, rms: 0.3, clipped: false, frames: 480 }] }),
      );
    });
    await pass(250);
    // ⚠ Within a quarter of a second, where a still session would have waited most of one.
    expect(asks('device_readings') - before).toBeGreaterThanOrEqual(1);
  });

  it('a quiet snapshot wakes nothing', async () => {
    publishSnapshot(idleSnapshot());
    render(<Plain />);
    await pass(2_050);
    const before = asks('device_readings');
    act(() => {
      publishSnapshot(idleSnapshot());
    });
    await pass(250);
    expect(asks('device_readings') - before).toBe(0);
  });
});

describe('⛔ one question, however many faces ask it', () => {
  it('⛔ two faces on one device share one ask', async () => {
    lively = true;
    render(
      <>
        <Plain />
        <Thirteen />
        <Echo />
      </>,
    );
    await pass(1_000);
    const before = asks('device_readings');
    await pass(1_000);
    const busy = asks('device_readings') - before;
    // ⚠ Ten a second, not thirty.
    expect(busy).toBeLessThanOrEqual(11);
    expect(busy).toBeGreaterThanOrEqual(7);
  });
});
