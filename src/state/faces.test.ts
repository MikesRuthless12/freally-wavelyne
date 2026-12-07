/**
 * ⛔ The live faces' poll, on the page — TASK-414. Driven through
 * `publishFaces`, the exact path the frame loop drives.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as FaceBridge from '../lib/faceBridge';
import {
  NEED_SPECTRUM,
  NEED_STEREO,
  type FaceReading,
  type FacesSnapshot,
  type FaceWant,
} from '../lib/faceBridge';

import {
  HISTORY_KEPT,
  SPECTRUM_FALL_MS,
  facesWanted,
  publishFaces,
  resetFaces,
  showFace,
  useFaces,
} from './faces';
import { usePanels } from './panels';

// ⚠ The engine's door, watched: what the page asks of it is what this file is about.
const { readFaces } = vi.hoisted(() => ({
  readFaces: vi.fn((_wants: readonly FaceWant[]) => Promise.resolve<FacesSnapshot | null>(null)),
}));
vi.mock('../lib/faceBridge', async (actual) => ({
  ...(await actual<typeof FaceBridge>()),
  readFaces,
}));

const DEVICE = '00112233-4455-6677-8899-aabbccddeeff';

function reading(overrides: Partial<FaceReading> = {}): FaceReading {
  return {
    device: DEVICE,
    cursor: 3,
    entries: [
      { frames: 128, levelIn: 0.5, levelOut: 0.25, reductionDb: 6 },
      { frames: 128, levelIn: 0.5, levelOut: 0.25, reductionDb: 6.5 },
      { frames: 128, levelIn: 0.5, levelOut: 0.25, reductionDb: 7 },
    ],
    bandsIn: null,
    bandsOut: null,
    scope: [],
    sampleRate: 48_000,
    tempo: 120,
    beatsPerBar: 4,
    beatUnit: 4,
    correlation: null,
    lost: 0,
    ...overrides,
  };
}

/** The frame loop's next callback, run by hand. */
let nextFrame: FrameRequestCallback | undefined;

beforeEach(() => {
  nextFrame = undefined;
  vi.stubGlobal(
    'requestAnimationFrame',
    vi.fn((callback: FrameRequestCallback) => {
      nextFrame = callback;
      return 1;
    }),
  );
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
  readFaces.mockReset();
  readFaces.mockImplementation(() => Promise.resolve(null));
});

afterEach(() => {
  resetFaces();
  usePanels.setState({ awake: true });
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('the watch', () => {
  it('holds a face while anything draws it, asking for everything they need', () => {
    const first = showFace(DEVICE, NEED_SPECTRUM);
    const second = showFace(DEVICE, NEED_STEREO);
    expect(facesWanted()).toEqual([
      { device: DEVICE, since: 0, needs: NEED_SPECTRUM | NEED_STEREO },
    ]);
    first();
    expect(facesWanted()).toEqual([{ device: DEVICE, since: 0, needs: NEED_STEREO }]);
    // ⚠ Releasing twice is releasing once.
    first();
    expect(facesWanted()).toHaveLength(1);
    second();
    expect(facesWanted()).toEqual([]);
    expect(cancelAnimationFrame).toHaveBeenCalled();
  });

  it('sends back the cursor each poll answered', () => {
    const release = showFace(DEVICE, 0);
    publishFaces({ faces: [reading()], full: false }, 1_000, false);
    expect(facesWanted()).toEqual([{ device: DEVICE, since: 3, needs: 0 }]);
    release();
  });

  it('starts a face again when the engine had no room for it', () => {
    const release = showFace(DEVICE, 0);
    publishFaces({ faces: [reading()], full: false }, 1_000, false);
    publishFaces({ faces: [], full: true }, 1_016, false);
    expect(facesWanted()[0]?.since).toBe(0);
    expect(useFaces.getState().full).toBe(true);
    release();
  });
});

describe('a face, folded', () => {
  it('keeps every block in order, its newest as the reading', () => {
    const release = showFace(DEVICE, 0);
    publishFaces({ faces: [reading()], full: false }, 1_000, false);
    publishFaces(
      {
        faces: [
          reading({
            cursor: 4,
            entries: [{ frames: 128, levelIn: 0.5, levelOut: 0.5, reductionDb: 0 }],
          }),
        ],
        full: false,
      },
      1_016,
      false,
    );
    const face = useFaces.getState().faces[DEVICE];
    expect(face?.history.map((entry) => entry.reductionDb)).toEqual([6, 6.5, 7, 0]);
    expect(face?.latest?.reductionDb).toBe(0);
    release();
    expect(useFaces.getState().faces[DEVICE]).toBeUndefined();
  });

  it('keeps no more than its history', () => {
    const release = showFace(DEVICE, 0);
    const many = Array.from({ length: HISTORY_KEPT + 10 }, (_, at) => ({
      frames: 128,
      levelIn: 0,
      levelOut: 0,
      reductionDb: at,
    }));
    publishFaces({ faces: [reading({ entries: many })], full: false }, 0, false);
    const face = useFaces.getState().faces[DEVICE];
    expect(face?.history).toHaveLength(HISTORY_KEPT);
    expect(face?.history[0]?.reductionDb).toBe(10);
    release();
  });

  it('lets a spectrum band fall, and with reduced motion shows only what was measured', () => {
    const release = showFace(DEVICE, NEED_SPECTRUM);
    const loud = Array.from({ length: 61 }, () => -10);
    const quiet = Array.from({ length: 61 }, () => -70);
    publishFaces({ faces: [reading({ bandsIn: loud, bandsOut: loud })], full: false }, 0, false);
    publishFaces(
      { faces: [reading({ bandsIn: quiet, bandsOut: quiet })], full: false },
      SPECTRUM_FALL_MS,
      false,
    );
    // ⛔ One time constant down: 63 % of the way, not all of it.
    const fell = useFaces.getState().faces[DEVICE]?.bandsOut?.[0] ?? 0;
    expect(fell).toBeCloseTo(-70 + 60 * Math.exp(-1), 3);
    // ⚠ A louder reading is taken at once.
    publishFaces({ faces: [reading({ bandsIn: loud, bandsOut: loud })], full: false }, 316, false);
    expect(useFaces.getState().faces[DEVICE]?.bandsOut?.[0]).toBe(-10);
    // ⛔ Reduced motion: the reading, no fall for show.
    publishFaces({ faces: [reading({ bandsIn: quiet, bandsOut: quiet })], full: false }, 332, true);
    expect(useFaces.getState().faces[DEVICE]?.bandsOut?.[0]).toBe(-70);
    release();
  });

  it('⛔ a NaN band does not stay: the next reading is drawn (425.2, F2R3)', () => {
    // ⚠ The engine measures the device's raw output, and a NaN sample (a
    // hosted plugin upstream misbehaving — the meters skip them for that
    // reason) makes a NaN band. Fallen from, it was NaN for ever after.
    const release = showFace(DEVICE, NEED_SPECTRUM);
    const loud = Array.from({ length: 61 }, () => -10);
    const broken = loud.map((db, band) => (band === 0 ? Number.NaN : db));
    const quiet = Array.from({ length: 61 }, () => -70);
    publishFaces({ faces: [reading({ bandsIn: loud, bandsOut: loud })], full: false }, 0, false);
    publishFaces(
      { faces: [reading({ bandsIn: broken, bandsOut: broken })], full: false },
      16,
      false,
    );
    publishFaces({ faces: [reading({ bandsIn: quiet, bandsOut: quiet })], full: false }, 32, false);
    expect(Number.isFinite(useFaces.getState().faces[DEVICE]?.bandsOut?.[0])).toBe(true);
    expect(useFaces.getState().faces[DEVICE]?.bandsOut?.[0]).toBe(-70);
    release();
  });

  it('drops a reading for a face released while its poll was in flight', () => {
    const release = showFace(DEVICE, 0);
    release();
    publishFaces({ faces: [reading()], full: false }, 0, false);
    expect(useFaces.getState().faces[DEVICE]).toBeUndefined();
  });
});

/** One frame of the poll. */
function tick(): void {
  const run = nextFrame;
  expect(run, 'no frame asked for').toBeDefined();
  run?.(0);
}

/** Lets the promises queued so far settle. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

/** Every watch sent to the engine, in order. */
const sent = () => readFaces.mock.calls.map(([wants]) => wants.map((want) => want.device));

describe('⛔⛔ a window that cannot be seen shows the engine no face (425.2, F1R6)', () => {
  it('⛔ releases every face the moment the window goes hidden, and asks again when it shows', async () => {
    // ⚠ One instant throughout: the poll after waking must not wait on the wall clock (it went
    // red under load, when the frames came within a read period of each other).
    vi.spyOn(performance, 'now').mockReturnValue(1_000);
    // ▶ A hidden window polled nothing, and so told the engine nothing: up to sixteen faces stayed
    // shown, the audio thread copying each one every block, for a window nobody could see.
    readFaces.mockImplementationOnce(() => Promise.resolve({ faces: [reading()], full: false }));
    const release = showFace(DEVICE, NEED_SPECTRUM);
    tick();
    await settle();
    expect(sent()).toEqual([[DEVICE]]);
    expect(facesWanted()[0]?.since).toBe(3);

    usePanels.setState({ awake: false });
    await settle();
    expect(sent(), '⛔ the engine was never told').toEqual([[DEVICE], []]);
    // ⚠ Hidden, nothing is polled.
    tick();
    await settle();
    expect(sent()).toHaveLength(2);

    usePanels.setState({ awake: true });
    tick();
    await settle();
    expect(sent()).toEqual([[DEVICE], [], [DEVICE]]);
    // ⚠ From the start of its history: the engine gave the face a slot afresh.
    expect(readFaces.mock.calls[2]?.[0]).toEqual([
      { device: DEVICE, since: 0, needs: NEED_SPECTRUM },
    ]);
    release();
  });

  it('⚠ sends the release after a poll still on its way, so the engine hears it last', async () => {
    let answer: (snapshot: FacesSnapshot | null) => void = () => {};
    readFaces.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    );
    const release = showFace(DEVICE, 0);
    tick();
    usePanels.setState({ awake: false });
    await settle();
    expect(sent(), 'the release overtook the poll before it').toEqual([[DEVICE]]);
    answer(null);
    await settle();
    expect(sent()).toEqual([[DEVICE], []]);
    release();
  });

  it('⚠ the last face going, with a poll on its way, releases after it too', async () => {
    let answer: (snapshot: FacesSnapshot | null) => void = () => {};
    readFaces.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    );
    const release = showFace(DEVICE, 0);
    tick();
    release();
    await settle();
    expect(sent()).toEqual([[DEVICE]]);
    answer(null);
    await settle();
    expect(sent()).toEqual([[DEVICE], []]);
  });

  it('⚠ a window hidden with no face shown sends nothing', async () => {
    usePanels.setState({ awake: false });
    await settle();
    expect(readFaces).not.toHaveBeenCalled();
  });
});
