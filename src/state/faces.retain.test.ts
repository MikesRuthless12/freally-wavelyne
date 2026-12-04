/**
 * ⛔ **FIFTY FACES OPENED AND CLOSED LEAVE NOTHING BEHIND** — TASK-679D (the release-window
 * probe, 2026-11-14: the Editor's web view grew to about 2 GB in a long run that opened every
 * device's panel).
 *
 * ▶ The faces' shared plumbing is what every device's face in the Editor rides, and it keeps
 * per-face state at module level: the watch, the cursor, the store of blocks
 * (`kept`, TASK-679D's own), the face drawn, the riders, the window's key listeners. A face closed
 * must take all of it with it, or a session that opens a hundred panels holds a hundred faces'
 * histories for ever. This counts what is held after N open/poll/close cycles, at most
 * `HISTORY_KEPT` blocks each. Coverage id: `@perf.ram-growth`.
 */

import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as FaceBridge from '../lib/faceBridge';
import type { FacesSnapshot, FaceWant } from '../lib/faceBridge';

const { readFaces } = vi.hoisted(() => ({
  readFaces: vi.fn((_wants: readonly FaceWant[]) => Promise.resolve<FacesSnapshot | null>(null)),
}));
vi.mock('../lib/faceBridge', async (actual) => ({
  ...(await actual<typeof FaceBridge>()),
  readFaces,
}));

const { HISTORY_KEPT, facesRetainedForTest, publishFaces, resetFaces, showFace, useFaceRider } =
  await import('./faces');

const NOTHING = {
  wanted: 0,
  cursors: 0,
  kept: 0,
  riders: 0,
  faces: 0,
  listening: 0,
  looping: 0,
};

function device(at: number): string {
  return `00112233-4455-6677-8899-${String(at).padStart(12, '0')}`;
}

/** A full history's worth of blocks for `id`. */
function full(id: string): FacesSnapshot {
  return {
    faces: [
      {
        device: id,
        cursor: HISTORY_KEPT,
        entries: Array.from({ length: HISTORY_KEPT }, () => ({
          frames: 128,
          levelIn: 0.5,
          levelOut: 0.5,
          reductionDb: 1,
        })),
        bandsIn: Array.from({ length: 61 }, () => -20),
        bandsOut: Array.from({ length: 61 }, () => -20),
        scope: [[0.1, 0.1]],
        sampleRate: 48_000,
        tempo: 120,
        beatsPerBar: 4,
        beatUnit: 4,
        correlation: 0.5,
        lost: 0,
      },
    ],
    full: false,
  };
}

beforeEach(() => {
  resetFaces();
  readFaces.mockReset();
  readFaces.mockImplementation(() => Promise.resolve(null));
  vi.stubGlobal('requestAnimationFrame', () => 1);
  vi.stubGlobal('cancelAnimationFrame', () => undefined);
});

afterEach(() => {
  resetFaces();
  vi.unstubAllGlobals();
});

describe('⛔ faces opened and closed', () => {
  it('⛔ fifty faces, each with a full history read, leave nothing held', () => {
    for (let at = 0; at < 50; at += 1) {
      const id = device(at);
      const release = showFace(id, 3);
      for (let poll = 0; poll < 3; poll += 1) publishFaces(full(id), poll * 16, false);
      expect(facesRetainedForTest().kept).toBe(1);
      release();
    }
    expect(facesRetainedForTest()).toEqual(NOTHING);
  });

  it('⛔ two panels on one face: the first closing keeps it, the second lets it go', () => {
    const id = device(1);
    const first = showFace(id, 1);
    const second = showFace(id, 2);
    publishFaces(full(id), 0, false);
    first();
    expect(facesRetainedForTest().kept).toBe(1);
    second();
    expect(facesRetainedForTest()).toEqual(NOTHING);
  });

  it('⛔ fifty riders mounted and unmounted leave nothing riding', () => {
    for (let at = 0; at < 50; at += 1) {
      const { unmount } = renderHook(() =>
        useFaceRider(
          () => Promise.resolve(at),
          () => false,
          100,
          String(at),
        ),
      );
      unmount();
    }
    expect(facesRetainedForTest()).toEqual(NOTHING);
  });
});
