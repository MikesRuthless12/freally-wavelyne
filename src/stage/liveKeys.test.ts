/**
 * ⛔ The stage's live keys (TASK-381's stage half, TASK-373): the mouse on the 3D keys plays the
 * armed track through the one door (`note_play`, Chords and all) and puts the key down at once;
 * what every door holds on the armed track — the mouse, the roll's board and its typing bed, a
 * MIDI keyboard — and the wheels are asked for while the stage plays live, and let go when it stops.
 */

import { fireEvent } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { MidiWheels } from '../bindings/MidiWheels';
import type { NeckHit } from './guitars/play';
import type { PadHit } from './pads/layout';
import {
  AT_REST_WHEELS,
  LIVE_POLL_MS,
  LIVE_VELOCITY,
  playKeys,
  wheelReadings,
  watchLive,
} from './liveKeys';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(undefined),
  ),
}));
vi.mock('../lib/backend', () => ({ callBackend }));

/** A stage whose keys are 10 px wide from C4 at x = 0, and records what it is told. */
function fakeStage() {
  const told: unknown[][] = [];
  return {
    told,
    press: (pitch: number, velocity: number, down: boolean) => {
      told.push(['press', pitch, velocity, down]);
    },
    keyAt: (x: number, y: number) => (y > 50 || x < 0 ? null : 60 + Math.floor(x / 10)),
    setHostPitches: (pitches: readonly number[]) => {
      told.push(['host', [...pitches]]);
    },
    // A piano stands: no neck under any point.
    guitarAt: (_x: number, _y: number): NeckHit | null => null,
    pluck: (hit: NeckHit, down: boolean) => {
      told.push(['pluck', hit, down]);
    },
    // …and no pad (TASK-376).
    padAt: (_x: number, _y: number): PadHit | null => null,
    pressPad: (pad: number, down: boolean) => {
      told.push(['pad', pad, down]);
    },
  };
}

/** A stage with the pad controller standing: pad `x / 10` of the bottom row, notes from 36. */
function padStage() {
  const stage = fakeStage();
  return {
    ...stage,
    keyAt: () => null,
    padAt: (x: number, y: number): PadHit | null =>
      y > 50 || x < 0 ? null : { pad: Math.floor(x / 10), note: 36 + Math.floor(x / 10) },
  };
}

/** A stage with a guitar standing: string `y / 10`, fret `x / 10`, on a guitar tuned in fourths. */
function guitarStage() {
  const stage = fakeStage();
  return {
    ...stage,
    keyAt: () => null,
    guitarAt: (x: number, y: number): NeckHit | null =>
      y > 50 || x < 0
        ? null
        : {
            string: Math.floor(y / 10),
            fret: Math.floor(x / 10),
            pitch: 40 + 5 * Math.floor(y / 10) + Math.floor(x / 10),
          },
  };
}

describe('⛔ the mouse on a guitar’s neck (TASK-374, TASK-381’s stage half)', () => {
  it('plucks the string at its fret at once and plays its note through the one door', () => {
    const canvas = document.createElement('canvas');
    const stage = guitarStage();
    const stop = playKeys(canvas, stage);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 35, clientY: 12 });
    const third = { string: 1, fret: 3, pitch: 48 };
    expect(stage.told).toEqual([['pluck', third, true]]);
    expect(sent()).toEqual([['note_play', { note: 48, velocity: LIVE_VELOCITY }]]);
    // A slide along the string: the fret left is let go before the next sounds.
    fireEvent.pointerMove(canvas, { pointerId: 1, buttons: 1, clientX: 45, clientY: 12 });
    expect(stage.told.slice(1)).toEqual([
      ['pluck', third, false],
      ['pluck', { string: 1, fret: 4, pitch: 49 }, true],
    ]);
    expect(sent().slice(1)).toEqual([
      ['note_release', { note: 48 }],
      ['note_play', { note: 49, velocity: LIVE_VELOCITY }],
    ]);
    fireEvent.pointerUp(window, { pointerId: 1 });
    expect(sent().at(-1)).toEqual(['note_release', { note: 49 }]);
    expect(stage.told.at(-1)).toEqual(['pluck', { string: 1, fret: 4, pitch: 49 }, false]);
    // ⚠ The keyboard's press is never told: no key stands.
    expect(stage.told.filter(([what]) => what === 'press')).toEqual([]);
    stop();
  });
});

const sent = () => callBackend.mock.calls.map(([command, args]) => [command, args]);

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockResolvedValue(undefined);
});

afterEach(() => {
  vi.useRealTimers();
});

describe('⛔ the mouse on the pads (TASK-376, TASK-381’s pad hits)', () => {
  it('strikes the pad under it at once and plays its note through the one door', () => {
    const canvas = document.createElement('canvas');
    const stage = padStage();
    const stop = playKeys(canvas, stage);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 25, clientY: 10 });
    // ⛔ Lit at once, never waiting on the round trip — and the snare's note sent to the door.
    expect(stage.told).toEqual([['pad', 2, true]]);
    expect(sent()).toEqual([['note_play', { note: 38, velocity: LIVE_VELOCITY }]]);
    // On the same pad: nothing more.
    fireEvent.pointerMove(canvas, { pointerId: 1, buttons: 1, clientX: 27, clientY: 12 });
    expect(sent()).toHaveLength(1);
    // A slide onto the next pad: the first let go, the next struck.
    fireEvent.pointerMove(canvas, { pointerId: 1, buttons: 1, clientX: 35, clientY: 12 });
    expect(stage.told.slice(1)).toEqual([
      ['pad', 2, false],
      ['pad', 3, true],
    ]);
    expect(sent().slice(1)).toEqual([
      ['note_release', { note: 38 }],
      ['note_play', { note: 39, velocity: LIVE_VELOCITY }],
    ]);
    fireEvent.pointerUp(window, { pointerId: 1 });
    expect(stage.told.at(-1)).toEqual(['pad', 3, false]);
    expect(sent().at(-1)).toEqual(['note_release', { note: 39 }]);
    stop();
  });
});

describe('⛔ the fleet cursor over a live instrument (TASK-373A)', () => {
  const pressable = (canvas: HTMLElement) =>
    canvas.classList.contains('wavelyne-stage-canvas--pressable');

  it('⛔ grows its ring over a key, a string or a pad — never over the room around them', () => {
    for (const stage of [fakeStage(), guitarStage(), padStage()]) {
      const canvas = document.createElement('canvas');
      const stop = playKeys(canvas, stage);
      // Over what plays: the class the stylesheet asks the hand for, which the kit's ring reads.
      fireEvent.pointerMove(canvas, { pointerId: 1, clientX: 15, clientY: 10 });
      expect(pressable(canvas)).toBe(true);
      // Off it (below the keys, the strings, the pads): the plain ring again.
      fireEvent.pointerMove(canvas, { pointerId: 1, clientX: 15, clientY: 90 });
      expect(pressable(canvas)).toBe(false);
      fireEvent.pointerMove(canvas, { pointerId: 1, clientX: 15, clientY: 10 });
      // ⚠ Taken off live — or gone — nothing on it can be pressed.
      stop();
      expect(pressable(canvas)).toBe(false);
    }
  });

  it('asks the stage nothing while a key is held: a slide is already the key’s', () => {
    const canvas = document.createElement('canvas');
    const stage = fakeStage();
    let asked = 0;
    const counting = {
      ...stage,
      keyAt: (x: number, y: number) => {
        asked += 1;
        return stage.keyAt(x, y);
      },
    };
    const stop = playKeys(canvas, counting);
    fireEvent.pointerMove(canvas, { pointerId: 1, clientX: 5, clientY: 10 });
    expect(asked).toBe(1);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 5, clientY: 10 });
    fireEvent.pointerMove(canvas, { pointerId: 1, buttons: 1, clientX: 25, clientY: 10 });
    // The press and the slide each ask once (`playKeys`' own), the hover not again.
    expect(asked).toBe(3);
    expect(pressable(canvas)).toBe(true);
    stop();
  });
});

describe('⛔ the mouse on the 3D keys', () => {
  it('plays the key under it through the one door, and slides from key to key', () => {
    const canvas = document.createElement('canvas');
    const stage = fakeStage();
    const stop = playKeys(canvas, stage);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 5, clientY: 10 });
    expect(stage.told).toEqual([['press', 60, LIVE_VELOCITY, true]]);
    expect(sent()).toEqual([['note_play', { note: 60, velocity: LIVE_VELOCITY }]]);
    // A slide: the key left is let go before the next sounds — a glissando, no trail.
    fireEvent.pointerMove(canvas, { pointerId: 1, buttons: 1, clientX: 25, clientY: 10 });
    expect(sent().slice(1)).toEqual([
      ['note_release', { note: 60 }],
      ['note_play', { note: 62, velocity: LIVE_VELOCITY }],
    ]);
    // Moving on the same key sends nothing.
    fireEvent.pointerMove(canvas, { pointerId: 1, buttons: 1, clientX: 27, clientY: 12 });
    expect(sent()).toHaveLength(3);
    // ⛔ Let go anywhere — off the canvas too — and the key comes up.
    fireEvent.pointerUp(window, { pointerId: 1 });
    expect(sent().at(-1)).toEqual(['note_release', { note: 62 }]);
    expect(stage.told.at(-1)).toEqual(['press', 62, LIVE_VELOCITY, false]);
    stop();
  });

  it('plays nothing off the keys, for another button, or for a second pointer', () => {
    const canvas = document.createElement('canvas');
    const stage = fakeStage();
    const stop = playKeys(canvas, stage);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 5, clientY: 90 });
    fireEvent.pointerDown(canvas, { pointerId: 2, button: 2, clientX: 5, clientY: 10 });
    expect(sent()).toEqual([]);
    fireEvent.pointerDown(canvas, { pointerId: 3, button: 0, clientX: 5, clientY: 10 });
    // ⛔ One pointer plays at a time: a second finger never replaces the held key.
    fireEvent.pointerDown(canvas, { pointerId: 4, button: 0, clientX: 35, clientY: 10 });
    fireEvent.pointerUp(window, { pointerId: 4 });
    expect(sent()).toEqual([['note_play', { note: 60, velocity: LIVE_VELOCITY }]]);
    stop();
  });

  it('⛔ lets the held key go when it stops — a stage closed mid-note hangs nothing', () => {
    const canvas = document.createElement('canvas');
    const stage = fakeStage();
    const stop = playKeys(canvas, stage);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 5, clientY: 10 });
    stop();
    expect(sent().at(-1)).toEqual(['note_release', { note: 60 }]);
    // And nothing answers afterwards.
    fireEvent.pointerDown(canvas, { pointerId: 2, button: 0, clientX: 15, clientY: 10 });
    expect(sent()).toHaveLength(2);
  });

  it('⛔ lets the held key go when its release was never heard — no held note, no phantom glissando (R1-4)', () => {
    const canvas = document.createElement('canvas');
    const stage = fakeStage();
    const stop = playKeys(canvas, stage);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 5, clientY: 10 });
    // ⚠ The button came up where nothing heard it (an OS dialog took the release): the next move
    // over the keys has no button down. The key comes up, and the key under it is NOT played.
    fireEvent.pointerMove(canvas, { pointerId: 1, buttons: 0, clientX: 25, clientY: 10 });
    expect(sent()).toEqual([
      ['note_play', { note: 60, velocity: LIVE_VELOCITY }],
      ['note_release', { note: 60 }],
    ]);
    expect(stage.told.at(-1)).toEqual(['press', 60, LIVE_VELOCITY, false]);
    // …and the pointer is free: the next press plays again.
    fireEvent.pointerDown(canvas, { pointerId: 2, button: 0, clientX: 35, clientY: 10 });
    expect(sent().at(-1)).toEqual(['note_play', { note: 63, velocity: LIVE_VELOCITY }]);
    stop();
  });

  it('⛔ lets the held key go when the capture is lost, or the window loses the focus (R1-4)', () => {
    const canvas = document.createElement('canvas');
    const stage = fakeStage();
    const stop = playKeys(canvas, stage);
    fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: 5, clientY: 10 });
    fireEvent(canvas, Object.assign(new Event('lostpointercapture'), { pointerId: 1 }));
    expect(sent().at(-1)).toEqual(['note_release', { note: 60 }]);
    fireEvent.pointerDown(canvas, { pointerId: 2, button: 0, clientX: 15, clientY: 10 });
    expect(sent().at(-1)).toEqual(['note_play', { note: 61, velocity: LIVE_VELOCITY }]);
    // Alt+Tab mid-note: the window never hears the release.
    fireEvent.blur(window);
    expect(sent().at(-1)).toEqual(['note_release', { note: 61 }]);
    fireEvent.pointerDown(canvas, { pointerId: 3, button: 0, clientX: 25, clientY: 10 });
    expect(sent().at(-1)).toEqual(['note_play', { note: 62, velocity: LIVE_VELOCITY }]);
    stop();
  });
});

describe('⛔ the keys held and the wheels, while the stage plays live', () => {
  const wheels: MidiWheels = { bend: 1.5, modulation: 0.4, pressure: 0 };

  it('asks every door’s held keys and the wheels, and tells the stage', async () => {
    vi.useFakeTimers();
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'live_keys' ? [[60, 64], wheels] : undefined),
    );
    const stage = fakeStage();
    const seen: MidiWheels[] = [];
    const stop = watchLive(stage, (w) => seen.push(w));
    await vi.advanceTimersByTimeAsync(LIVE_POLL_MS);
    expect(sent()).toEqual([['live_keys', undefined]]);
    expect(stage.told).toEqual([['host', [60, 64]]]);
    expect(seen).toEqual([wheels]);
    // ⛔ Stopped: the keys come up, the wheels read at rest, and nothing more is asked.
    stop();
    expect(stage.told.at(-1)).toEqual(['host', []]);
    expect(seen.at(-1)).toEqual(AT_REST_WHEELS);
    const asked = sent().length;
    await vi.advanceTimersByTimeAsync(LIVE_POLL_MS * 4);
    expect(sent()).toHaveLength(asked);
  });

  it('asks again only once the last answer is in', async () => {
    vi.useFakeTimers();
    let answer: (value: unknown) => void = () => undefined;
    callBackend.mockImplementation(
      () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    );
    const stop = watchLive(fakeStage(), () => undefined);
    await vi.advanceTimersByTimeAsync(LIVE_POLL_MS * 5);
    expect(sent()).toHaveLength(1);
    answer([[], AT_REST_WHEELS]);
    stop();
  });

  /**
   * ⛔⛔ TASK-679D: **one question a poll, and an answer that says nothing new tells nobody.** The
   * stage asked two (sixty a second, one of them on the window's own thread) and handed every
   * answer on, so the stage re-rendered thirty times a second with nothing held.
   */
  it('⛔ asks one question a poll, and tells the stage only what changed', async () => {
    vi.useFakeTimers();
    let answer: unknown = [[], AT_REST_WHEELS];
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'live_keys' ? answer : undefined),
    );
    const stage = fakeStage();
    const seen: MidiWheels[] = [];
    const stop = watchLive(stage, (w) => seen.push(w));
    await vi.advanceTimersByTimeAsync(LIVE_POLL_MS * 30);
    // ⚠ About a second of polls: thirty questions, not sixty.
    expect(sent().length).toBeGreaterThanOrEqual(25);
    expect(sent().length).toBeLessThanOrEqual(30);
    // ⚠ Nothing held, the wheels at rest, thirty times: said once.
    expect(stage.told).toEqual([['host', []]]);
    expect(seen).toEqual([AT_REST_WHEELS]);
    // ⛔ A key down is told at the next poll; the wheels, which did not move, are not.
    answer = [[60], AT_REST_WHEELS];
    await vi.advanceTimersByTimeAsync(LIVE_POLL_MS);
    expect(stage.told).toEqual([
      ['host', []],
      ['host', [60]],
    ]);
    expect(seen).toEqual([AT_REST_WHEELS]);
    // ⛔ A wheel moved is told; the held key, unchanged, is not again.
    answer = [[60], wheels];
    await vi.advanceTimersByTimeAsync(LIVE_POLL_MS);
    expect(stage.told).toHaveLength(2);
    expect(seen).toEqual([AT_REST_WHEELS, wheels]);
    stop();
  });

  it('reads nothing as nothing held and the wheels at rest (no Rust behind a browser render)', async () => {
    vi.useFakeTimers();
    const stage = fakeStage();
    const seen: MidiWheels[] = [];
    const stop = watchLive(stage, (w) => seen.push(w));
    await vi.advanceTimersByTimeAsync(LIVE_POLL_MS);
    expect(stage.told).toEqual([['host', []]]);
    expect(seen).toEqual([AT_REST_WHEELS]);
    stop();
  });
});

describe('the velocity', () => {
  // ⚠ S1-2 (the M3 review): it imports three and the whole stage INSIDE the case, so it has the
  // stage suites' time (`frozen.test.ts`' own), never Vitest's 5 s — under a loaded `ci:local`
  // the import alone outran that once.
  it(
    'is the stage’s own mouse velocity, which this module cannot import without three',
    { timeout: 60_000 },
    async () => {
      const { MOUSE_VELOCITY } = await import('./Stage');
      expect(LIVE_VELOCITY).toBe(MOUSE_VELOCITY);
    },
  );
});

describe('the wheels, as the stage reads them out', () => {
  it('reads out only the wheels off their rest, the bend signed', () => {
    expect(wheelReadings(AT_REST_WHEELS, 'en')).toEqual([]);
    expect(wheelReadings({ bend: 1.5, modulation: 0.4, pressure: 0 }, 'en')).toEqual([
      { wheel: 'bend', value: '+1.5' },
      { wheel: 'modulation', value: '40%' },
    ]);
    expect(wheelReadings({ bend: -2, modulation: 0, pressure: 1 }, 'en')).toEqual([
      { wheel: 'bend', value: '-2' },
      { wheel: 'pressure', value: '100%' },
    ]);
  });
});
