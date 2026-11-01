/**
 * ⛔⛔ **R4-3 — A STALE AUDITION IS NOT "NOTHING TO PLAY"** (M3's closeout,
 * 2026-10-31).
 *
 * ▶ A render through a track that a newer audition overtook answered exactly
 * as a track with no notes does, so the browser fell back and played the
 * instrument's own note — over the kit sound or slot just pressed. And a kit
 * sound auditioned from the drum machine claimed no ticket of the page's, so
 * the row's answer still looked current when it came back.
 *
 * The rule: `null` is *nothing to play* and falls back; anything else that is
 * not an answer — a newer audition won, or the render did not finish — is
 * handled, and plays nothing more.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend: () => true,
}));

import { auditionSound } from './drumPads';
import { playSlot } from './pack';
import {
  hearInstrument,
  previewDevice,
  previewFile,
  previewMidi,
  resetPreviewTicketForTest,
  usePreview,
} from './preview';
import { hearSound } from './soundbook';

/** A promise and the hand that settles it. */
function deferred<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

const ROW = { typeId: 'factory.cello', name: 'Cello', needsSample: false, domain: 'instrument' };

/** The commands sent, by name. */
const sent = (name: string): unknown[] =>
  callBackend.mock.calls.filter(([command]) => command === name).map(([, args]) => args);

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined));
  resetPreviewTicketForTest();
  usePreview.setState({ loaded: null, refusal: null });
});

/** ⛔ The backend's answer for an audition a newer one overtook (`Overtaken`). */
const STALE = { stale: true } as const;

/**
 * ⛔⛔ **F2P-1 — STALE IS AN ANSWER, AND THE PAGE SAYS NOTHING** (M3's
 * closeout, round two). ▶ R4-3 answered an overtaken audition as a refused
 * call, and the sync auditions as `false`: a `.wav` pressed while a row
 * rendered could be told it was *unreadable*, a device *had no voice*. ⚠ The
 * page's own ticket is still current in every case here — the backend's newer
 * audition was asked for by something the page did not number (a stop, a kit
 * sound) — so only the answer can say it was overtaken.
 */
describe('an audition the backend says a newer one overtook', () => {
  const answering = (command: string) =>
    callBackend.mockImplementation((asked: string) =>
      Promise.resolve(asked === command ? STALE : undefined),
    );
  const shown = () => {
    const { loaded, refusal } = usePreview.getState();
    return { loaded, refusal };
  };

  it('⛔ a file says nothing — not "unreadable"', async () => {
    answering('preview_file');
    await previewFile('C:/kick.wav', 'kick.wav');
    expect(shown()).toEqual({ loaded: null, refusal: null });
  });

  it('⛔ a device says nothing — not "no voice"', async () => {
    answering('preview_device');
    await previewDevice('factory.cello', 'Cello');
    expect(shown()).toEqual({ loaded: null, refusal: null });
  });

  it('⛔ a `.mid` says nothing, and loads nothing', async () => {
    answering('preview_midi');
    await previewMidi('C:/riff.mid', 'riff.mid');
    expect(shown()).toEqual({ loaded: null, refusal: null });
  });

  it('⛔ a row through a track neither falls back nor says anything', async () => {
    answering('preview_on_track');
    await hearInstrument(ROW, 'track-1');
    expect(sent('preview_device')).toEqual([]);
    expect(shown()).toEqual({ loaded: null, refusal: null });
  });

  it('⛔ a saved sound says nothing', async () => {
    answering('preview_sound');
    await hearSound('sound-1', 'Warm', null);
    expect(shown()).toEqual({ loaded: null, refusal: null });
  });

  it('⛔ a PACK slot says nothing — not "no voice"', async () => {
    answering('pack_play');
    await playSlot(0, 'Cello');
    expect(shown()).toEqual({ loaded: null, refusal: null });
  });
});

describe('an audition through a track that comes back with no sound', () => {
  it('⛔ a render that did not finish does not fall back to the one-shot', async () => {
    callBackend.mockImplementation((command: string) =>
      // ⚠ A render that never finished answers nothing at all; one a newer
      // audition overtook says so (`{ stale: true }`, below).
      Promise.resolve(command === 'preview_on_track' ? undefined : true),
    );
    await hearInstrument(ROW, 'track-1');
    expect(sent('preview_on_track')).toHaveLength(1);
    expect(sent('preview_device')).toEqual([]);
  });

  it('a track with nothing to play still falls back to the one-shot', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'preview_on_track' ? null : true),
    );
    await hearInstrument(ROW, 'track-1');
    expect(sent('preview_device')).toEqual([{ typeId: 'factory.cello' }]);
  });

  it('⛔ a kit sound pressed while a row renders is the newest audition', async () => {
    const rendering = deferred<null>();
    callBackend.mockImplementation((command: string) => {
      if (command === 'preview_on_track') return rendering.promise;
      return Promise.resolve(true);
    });
    const row = hearInstrument(ROW, 'track-1');
    await auditionSound('studio', 'kick');
    rendering.resolve(null);
    await row;
    expect(sent('drum_sound_audition')).toHaveLength(1);
    expect(sent('preview_device')).toEqual([]);
  });
});
