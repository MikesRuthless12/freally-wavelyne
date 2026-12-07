/**
 * ⛔ **An audio-editor edit that lands clears the refusal before it** — DRIFT,
 * code review 2026-09-24.
 *
 * ▶ Every other surface's gesture clears its `problem` when a later one lands;
 * `audioEdit` was the one that never did. A producer refused once — reverse on
 * a clip that cannot — then did something that worked, and the refusal stayed
 * on screen describing a failure that was no longer true.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { SeamState } from '../bindings/SeamState';

const answers = vi.hoisted(() => [] as { value?: unknown; error?: string }[]);

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(answers.shift() ?? {})),
  hasBackend: vi.fn(() => true),
}));

const { audioEdit, resetAudioEditorForTest, useAudioEditor } = await import('./audioEditor');
const { resetSeamForTest } = await import('./seam');

/** The smallest answer `absorb` takes as a seam. */
function seam(serial: number): SeamState {
  return {
    serial,
    summary: {},
    mixer: { strips: [] },
    arrangement: { tracks: [] },
  } as unknown as SeamState;
}

beforeEach(() => {
  answers.length = 0;
  resetAudioEditorForTest();
  resetSeamForTest();
});

describe('an audio-editor edit, refused and then landed', () => {
  it('⛔ clears the refusal when a later edit lands', async () => {
    answers.push({ error: 'that clip cannot be reversed' });
    await audioEdit({ do: 'reverse', clip: 'clip-1' } as never);
    expect(useAudioEditor.getState().problem).toBe('that clip cannot be reversed');

    answers.push({ value: seam(1) });
    await audioEdit({ do: 'normalize', clip: 'clip-1' } as never);
    expect(useAudioEditor.getState().problem).toBeUndefined();
  });
});
