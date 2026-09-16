/**
 * ⛔⛔ **A PRESS CAN NEVER LEAVE A NOTE HANGING** — B5-7.
 *
 * ▶ Owner, 2026-09-16: *"when you click a 'midi note' in the piano roll that it
 * plays that clip until you let up or until the end of the note"*, and *"if you
 * start dragging the note up or down … it stops playing the midi note"*.
 *
 * ⚠ **Every case here is a way the press ENDS**, because that is the half that
 * goes wrong. Starting a note is one call; stopping it has four paths — the
 * release, the note's own length, the drag, and the panel going away — and a
 * note left sounding is the defect a producer clears by restarting the program.
 *
 * ⛔ **The stale-answer case is the one no amount of care in the component would
 * catch.** `editor_note_on` is a round trip, and a producer can press, release
 * and press again inside one.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Auditioned } from '../bindings/Auditioned';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
}));

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

const { resetAuditionForTest, silence, sound, soundingForTest } = await import('./audition');

const CLIP = 'clip-1';
const NOTE = 'note-1';

/** What the model answers for a press. */
function answers(pitch: number, holdMs: number): Auditioned {
  return { pitch, velocity: 100, holdMs };
}

/** Every call made to one command, with its arguments. */
function calls(command: string): Record<string, unknown>[] {
  return vi
    .mocked(callBackendResult)
    .mock.calls.filter(([name]) => name === command)
    .map(([, args]) => args ?? {});
}

/** ⚠ Lets the pending `editor_note_on` answer arrive. */
async function settle(): Promise<void> {
  await Promise.resolve();
  await Promise.resolve();
}

beforeEach(() => {
  vi.useFakeTimers();
  resetAuditionForTest();
  vi.mocked(callBackendResult).mockReset();
  vi.mocked(callBackendResult).mockImplementation((command) =>
    Promise.resolve(command === 'editor_note_on' ? { value: answers(60, 500) } : { value: true }),
  );
});

afterEach(() => {
  vi.useRealTimers();
});

describe('auditioning a note', () => {
  it('⛔ sounds the note the model named, on the clip that is open', async () => {
    sound(CLIP, NOTE);
    await settle();

    expect(calls('editor_note_on')).toEqual([{ clip: CLIP, note: NOTE }]);
    expect(soundingForTest()).toEqual({ clip: CLIP, pitch: 60 });
  });

  it('⛔ stops it when the pointer comes up', async () => {
    sound(CLIP, NOTE);
    await settle();
    silence();

    // ⚠ **The PITCH, not the note id.** An edit between the press and the
    // release would otherwise silence a different pitch and leave this one
    // hanging.
    expect(calls('editor_note_off')).toEqual([{ clip: CLIP, pitch: 60 }]);
    expect(soundingForTest()).toBeNull();
  });

  it('⛔ stops it at the end of the note, with nobody letting go', async () => {
    // ▶ *"or until the end of the note"*. ⚠ The length is the MODEL's, measured
    // through the tempo map — the page never computes it.
    sound(CLIP, NOTE);
    await settle();
    expect(calls('editor_note_off')).toHaveLength(0);

    vi.advanceTimersByTime(499);
    expect(calls('editor_note_off')).toHaveLength(0);

    vi.advanceTimersByTime(2);
    expect(calls('editor_note_off')).toEqual([{ clip: CLIP, pitch: 60 }]);
  });

  it('⛔ does not stop it TWICE when the release beats the timer', async () => {
    // ⚠ A second note-off is a message to an instrument about a note it is no
    // longer playing — harmless in this engine, and exactly the kind of thing
    // that stops being harmless in a hosted plugin.
    sound(CLIP, NOTE);
    await settle();
    silence();
    vi.advanceTimersByTime(5_000);

    expect(calls('editor_note_off')).toHaveLength(1);
  });

  it('⛔ silences the previous note before starting another', async () => {
    // ▶ Two notes from one pointer is a producer holding a chord they did not
    // play. ⚠ This is also what makes a lost release cost ONE stuck note rather
    // than one per press.
    sound(CLIP, NOTE);
    await settle();
    sound(CLIP, 'note-2');
    await settle();

    expect(calls('editor_note_off')).toEqual([{ clip: CLIP, pitch: 60 }]);
    expect(soundingForTest()).toEqual({ clip: CLIP, pitch: 60 });
  });

  it('⛔⛔ drops the answer to a press that was already released', async () => {
    // ⛔⛔ **THE RACE NO CARE IN THE COMPONENT WOULD CATCH.** ▶ `editor_note_on`
    // is a round trip. A producer can press and release inside one — and
    // without a ticket the answer lands afterwards, registers itself as what is
    // sounding, and the note plays with nobody holding it and no release
    // coming.
    let answer: (result: { value?: unknown }) => void = () => undefined;
    vi.mocked(callBackendResult).mockImplementation((command) =>
      command === 'editor_note_on'
        ? new Promise((resolve) => {
            answer = resolve;
          })
        : Promise.resolve({ value: true }),
    );

    sound(CLIP, NOTE);
    silence(); // ⚠ Released before the model has answered.
    answer({ value: answers(60, 500) });
    await settle();

    expect(soundingForTest()).toBeNull();
    // ⚠ And the note that DID start is stopped: the answer proves a note-on
    // reached the engine, so leaving it would be a hang.
    expect(calls('editor_note_off')).toEqual([{ clip: CLIP, pitch: 60 }]);

    vi.advanceTimersByTime(5_000);
    expect(calls('editor_note_off')).toHaveLength(1);
  });

  it('⚠ a silence with nothing sounding sends nothing', async () => {
    // The negative control: every path calls `silence()` unconditionally, so
    // it has to be free when there is nothing to stop.
    silence();
    await settle();
    expect(calls('editor_note_off')).toHaveLength(0);
  });

  it('⚠ a model that answers nothing leaves nothing sounding', async () => {
    // ⚠ Outside Tauri, and for a clip or note that has just been deleted.
    vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: undefined }));
    sound(CLIP, NOTE);
    await settle();

    expect(soundingForTest()).toBeNull();
    expect(calls('editor_note_off')).toHaveLength(0);
  });
});
