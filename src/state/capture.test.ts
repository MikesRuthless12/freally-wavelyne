/**
 * ⛔⛔ **A SLOT THE PANEL SAYS IS OFF HAS NO LIVE TRACK** — CRS3, a privacy
 * defect.
 *
 * ▶ Found by the code review, 2026-09-24. `startCapture` guarded against being
 * overtaken with ONE `generation` shared by all three slots. So turning the
 * camera off while the microphone was still opening made the microphone's own
 * start believe IT had been stopped: it returned without marking the slot on —
 * and without taking its stream back out of `live`. The microphone stayed open
 * and on the wire while the panel said it was off. Pressing it on again opened a
 * SECOND stream over the first, which nothing could then stop: the hardware
 * light stayed on for the session.
 *
 * ⚠ The assertion that matters is one invariant, checked after every case:
 * **every track this machine opened is either stopped, or in a slot the panel
 * shows as on.**
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const { place, held } = vi.hoisted(() => {
  const held = new Map<string, { wait: Promise<void>; open: () => void }>();
  return {
    held,
    place: vi.fn(async (_halves: unknown, slot: string, track: unknown) => {
      // ⚠ Only a PUT is parked — a take-down (`null`) must never wait, or a
      // stop in the middle of a held start could not run.
      const gate = held.get(slot);
      if (gate !== undefined && track !== null) await gate.wait;
    }),
  };
});

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: () => true,
}));

vi.mock('../lib/room/peer', () => ({ place }));

vi.mock('./room', () => ({ liveHalves: () => [] }));

vi.mock('../lib/room/gate', () => ({
  attachMeter: () => ({ stop: () => undefined, level: () => 0 }),
  attachGate: () => ({ stop: () => undefined, level: () => 0, open: () => true }),
}));

import {
  closeCapture,
  resetCaptureForTest,
  startCapture,
  stopCapture,
  useCapture,
} from './capture';
import type { MediaSlot } from '../lib/room/peer';

/** A fake track that remembers whether it was stopped, and which slot asked. */
interface FakeTrack {
  readonly slot: MediaSlot;
  stopped: boolean;
}

/** Every track `getUserMedia`/`getDisplayMedia` handed out, in order. */
let opened: FakeTrack[] = [];

function stream(slot: MediaSlot): MediaStream {
  const record: FakeTrack = { slot, stopped: false };
  opened.push(record);
  const track = {
    kind: slot === 'voice' ? 'audio' : 'video',
    stop: () => {
      record.stopped = true;
    },
    getSettings: () => ({}),
    applyConstraints: () => Promise.resolve(),
    addEventListener: () => undefined,
  };
  return { getTracks: () => [track] } as unknown as MediaStream;
}

/** Parks `place` for a slot until the returned hand opens it. */
function hold(slot: MediaSlot): () => void {
  let open = (): void => undefined;
  const wait = new Promise<void>((resolve) => {
    open = resolve;
  });
  held.set(slot, { wait, open });
  return () => {
    held.delete(slot);
    open();
  };
}

/** Lets every pending continuation run. */
const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

/** ⛔ The invariant: nothing is live that the panel says is off. */
function expectNothingLiveThatIsShownOff(): void {
  const { on } = useCapture.getState();
  const leaked = opened.filter((track) => !track.stopped && !on[track.slot]);
  expect(leaked, 'a track is live while its slot is shown off').toEqual([]);
  // ⚠ And at most one live track per slot — a second is one nothing can stop.
  for (const slot of ['voice', 'camera', 'screen'] as const) {
    expect(opened.filter((track) => track.slot === slot && !track.stopped).length).toBeLessThan(2);
  }
}

beforeEach(() => {
  opened = [];
  held.clear();
  place.mockClear();
  resetCaptureForTest();
  vi.stubGlobal('navigator', {
    mediaDevices: {
      getUserMedia: (constraints: MediaStreamConstraints) =>
        Promise.resolve(stream(constraints.audio === false ? 'camera' : 'voice')),
      getDisplayMedia: () => Promise.resolve(stream('screen')),
    },
  });
  vi.stubGlobal(
    'AudioContext',
    class {
      close(): Promise<void> {
        return Promise.resolve();
      }
    },
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('⛔ one slot stopping does not strand another one opening', () => {
  it('⛔⛔ turning the camera off while the microphone opens leaves the mic ON, not orphaned', async () => {
    const releaseVoice = hold('voice');
    const opening = startCapture('voice');
    await settle();

    // ⚠ The mic's stream is open and it is waiting to be put on the links.
    await stopCapture('camera');
    releaseVoice();
    await opening;

    expectNothingLiveThatIsShownOff();
    // ⛔ The producer pressed the MICROPHONE on and the CAMERA off. Both should
    // be what they asked for.
    expect(useCapture.getState().on.voice).toBe(true);
  });

  it('⛔ pressing the mic again afterwards does not open a second stream over the first', async () => {
    const releaseVoice = hold('voice');
    const opening = startCapture('voice');
    await settle();
    await stopCapture('screen');
    releaseVoice();
    await opening;

    await startCapture('voice');

    expectNothingLiveThatIsShownOff();
  });
});

describe('⛔ a start that lost its race cleans up all of itself', () => {
  it('⚠ stopping the SAME slot mid-open leaves it off, with the track stopped', async () => {
    const releaseVoice = hold('voice');
    const opening = startCapture('voice');
    await settle();

    await stopCapture('voice');
    releaseVoice();
    await opening;

    expect(useCapture.getState().on.voice).toBe(false);
    expectNothingLiveThatIsShownOff();
  });

  it('⚠ leaving the room mid-open stops every slot, whichever was opening', async () => {
    const releaseCamera = hold('camera');
    const opening = startCapture('camera');
    await settle();

    await closeCapture();
    releaseCamera();
    await opening;

    expect(useCapture.getState().on.camera).toBe(false);
    expectNothingLiveThatIsShownOff();
  });

  it('⛔ a start that THROWS after the stream opened stops the stream', async () => {
    place.mockImplementationOnce(() => Promise.reject(new Error('the link went away')));

    await startCapture('voice');

    expect(useCapture.getState().on.voice).toBe(false);
    expectNothingLiveThatIsShownOff();
  });
});
