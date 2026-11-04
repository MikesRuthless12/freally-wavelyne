/**
 * The tuner (TASK-405; Handscore's PRD FR-163) against the test's mocked bridge: showing it opens
 * the input for the tuner; the note, its cents on the needle and in words (never colour alone);
 * A4 and the guitar's or the bass's strings chosen and kept, the nearest string named.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/Tuner.test.tsx` at `7949472`, its
 * in-page mock (`window.__handscore`) swapped for `score/test/ipc-mock-listen.ts`'s dispatcher.
 * ⚠ A4 is Wavelyne's slider and the strings its selector (`Tuner.tsx`), so a step is the slider
 * moved and a tuning chosen from the list, where Handscore pressed − and + and a segment.
 */

import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';
import type * as IpcModule from '../../../score/lib/ipc';
import {
  A4_RANGE,
  loadDevices,
  refreshListen,
  resetListen,
  useListen,
} from '../../../score/state/listen';
import { mockListen, type ListenBridge } from '../../../score/test/ipc-mock-listen';
import { Tuner } from './Tuner';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

let bridge: ListenBridge;
const settle = () => new Promise((r) => setTimeout(r, 0));
/** `hz` detuned by `cents`. */
const detuned = (hz: number, cents: number) => hz * 2 ** (cents / 1200);
const sets = () => bridge.calls.filter((c) => c.command === 'listen_set');
const lastSet = () => sets().at(-1)?.args;

/** The mocked input hears a steady tone; the next status reads it. */
const tone = (hz: number | null) =>
  act(async () => {
    bridge.hooks.listenTone(hz);
    await refreshListen();
  });

/** A choice made on a control — the slider moved, a tuning picked — and its answer read. */
const change = (testId: string, value: string) =>
  act(async () => {
    fireEvent.change(screen.getByTestId(testId), { target: { value } });
    await settle();
    await refreshListen();
  });

const a4Text = () => screen.getByTestId('listen-a4').textContent;
const words = () => screen.getByTestId('listen-tuner-words').textContent;

/** The tuner shown, the settings loaded as the Listen dialog loads them (its choices answer
 * then). */
async function tuner() {
  await act(async () => {
    render(<Tuner />);
    await loadDevices();
    await settle();
  });
  await waitFor(() =>
    expect(screen.getByTestId<HTMLSelectElement>('listen-tuner-strings').disabled).toBe(false),
  );
}

beforeEach(() => {
  bridge = mockListen();
  invoke.mockImplementation(bridge.invoke);
});
afterEach(() => {
  cleanup();
  resetListen();
  invoke.mockReset();
});

describe('the tuner', () => {
  it('opens the input for the tuner and names the note, its cents on the needle and in words', async () => {
    await tuner();
    expect(bridge.calls).toContainEqual({
      command: 'listen_open',
      args: { purpose: 'tuner', kind: 'tuner' },
    });
    expect(words()).toBe('Play one note and let it ring.');
    expect(screen.queryByTestId('listen-tuner-needle')).toBeNull();

    await tone(detuned(440, 12));
    expect(screen.getByTestId('listen-tuner-note').textContent).toBe('A4');
    expect(words()).toBe('12 cents sharp');
    const needle = screen.getByTestId('listen-tuner-needle');
    // 50 flat … 50 sharp across the scale: 12 sharp is 62 % along.
    expect(needle.style.left).toBe('62%');
    expect(needle.dataset.inTune).toBe('false');

    await tone(detuned(261.63, -7));
    expect(screen.getByTestId('listen-tuner-note').textContent).toBe('C4');
    expect(words()).toBe('7 cents flat');
    expect(screen.getByTestId('listen-tuner-needle').style.left).toBe('43%');

    await tone(detuned(440, 2));
    expect(words()).toBe('In tune');
    expect(screen.getByTestId('listen-tuner-needle').dataset.inTune).toBe('true');

    // Nothing pitched: it waits again.
    await tone(null);
    expect(screen.getByTestId('listen-tuner-note').textContent).toBe('—');
    expect(screen.queryByTestId('listen-tuner-needle')).toBeNull();
  });

  it('says in tune within 3 cents, and how far sharp or flat past it', async () => {
    await tuner();
    for (const [cents, said] of [
      [0, 'In tune'],
      [-3, 'In tune'],
      [3, 'In tune'],
      [4, '4 cents sharp'],
      [-4, '4 cents flat'],
      [-22, '22 cents flat'],
    ] as const) {
      await tone(detuned(440, cents));
      expect(words(), `${cents} cents`).toBe(said);
    }
  });

  it('⛔ judges in tune by one rule, in words and on the needle alike (425.2, BR13)', async () => {
    // ▶ The bridge reads fractions of a cent: at 3.4 sharp the words (rounded) said *In tune* and
    // the needle (raw) said it was not. ⚠ The mock bridge rounds, so the reading is set as the
    // bridge sends it.
    await tuner();
    const heard = (cents: number) =>
      act(() => {
        useListen.setState({
          status: {
            ...useListen.getState().status,
            open: true,
            tuner: { hz: detuned(440, cents), midi: 69, cents, clarity: 240, string: null },
          },
        });
      });
    for (const [cents, said, inTune] of [
      [3.4, 'In tune', 'true'],
      [-3.4, 'In tune', 'true'],
      [3.5, '4 cents sharp', 'false'],
      // ⚠ Flat and sharp alike: half a cent past the band is past it either way.
      [-3.5, '4 cents flat', 'false'],
      [-2.6, 'In tune', 'true'],
    ] as const) {
      heard(cents);
      expect(words(), `${cents} cents`).toBe(said);
      expect(screen.getByTestId('listen-tuner-needle').dataset.inTune, `${cents} cents`).toBe(
        inTune,
      );
    }
  });

  it('keeps A4 within 415–466 Hz and names the nearest open string of a guitar or a bass', async () => {
    await tuner();
    const slider = screen.getByTestId<HTMLInputElement>('listen-a4-slider');
    // The rendered slider: its name, its range, and its value in words.
    expect(screen.getByLabelText('A4')).toBe(slider);
    expect([slider.min, slider.max, slider.step]).toEqual([
      String(A4_RANGE[0]),
      String(A4_RANGE[1]),
      '1',
    ]);
    expect(a4Text()).toBe('440 Hz');
    expect(slider.getAttribute('aria-valuetext')).toBe('440 Hz');
    await change('listen-a4-slider', '441');
    expect(lastSet()).toEqual({ a4: 441 });
    expect(a4Text()).toBe('441 Hz');
    await change('listen-a4-slider', '439');
    expect(a4Text()).toBe('439 Hz');
    expect(slider.getAttribute('aria-valuetext')).toBe('439 Hz');
    // A4 lower, the same tone reads sharper.
    await tone(440);
    expect(words()).toBe('4 cents sharp');
    await change('listen-a4-slider', '440');

    // Chromatic until a guitar or a bass is chosen.
    const strings = screen.getByTestId<HTMLSelectElement>('listen-tuner-strings');
    expect(strings.value).toBe('chromatic');
    expect([...strings.options].map((o) => o.textContent)).toEqual(['Chromatic', 'Guitar', 'Bass']);
    expect(screen.getByLabelText('Tune')).toBe(strings);
    await tone(detuned(110, -30));
    expect(screen.queryByTestId('listen-tuner-string')).toBeNull();
    await change('listen-tuner-strings', 'guitar');
    expect(lastSet()).toEqual({ strings: 'guitar' });
    expect(strings.value).toBe('guitar');
    expect(screen.getByTestId('listen-tuner-note').textContent).toBe('A2');
    expect(words()).toBe('30 cents flat');
    // The guitar's strings count from the highest: A2 is the fifth.
    expect(screen.getByTestId('listen-tuner-string').textContent).toBe('String 5 (A2)');
    // A note between two strings: the nearest named, with how far from it.
    await tone(123.47);
    expect(screen.getByTestId('listen-tuner-note').textContent).toBe('B2');
    expect(screen.getByTestId('listen-tuner-string').textContent).toBe(
      'String 5 (A2): 200 cents sharp',
    );
    await change('listen-tuner-strings', 'bass');
    await tone(41.2);
    expect(screen.getByTestId('listen-tuner-string').textContent).toBe('String 4 (E1)');
    await change('listen-tuner-strings', 'chromatic');
    expect(lastSet()).toEqual({ strings: null });
    expect(screen.queryByTestId('listen-tuner-string')).toBeNull();
  });

  it('stops A4 at the ends of its range, and asks nothing past them', async () => {
    await tuner();
    await change('listen-a4-slider', '400');
    expect(a4Text()).toBe('415 Hz');
    expect(lastSet()).toEqual({ a4: 415 });
    const asked = sets().length;
    // At the end already: nothing more to ask.
    await change('listen-a4-slider', '300');
    expect(sets()).toHaveLength(asked);
    await change('listen-a4-slider', '500');
    expect(a4Text()).toBe('466 Hz');
    expect(lastSet()).toEqual({ a4: 466 });
  });

  it('waits for the settings before its choices answer', () => {
    render(<Tuner />);
    expect(screen.getByTestId<HTMLSelectElement>('listen-tuner-strings').disabled).toBe(true);
    expect(screen.getByTestId<HTMLInputElement>('listen-a4-slider').disabled).toBe(true);
  });
});
