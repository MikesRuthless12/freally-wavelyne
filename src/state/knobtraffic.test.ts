/**
 * ⛔⛔ **A KNOB MOVEMENT COSTS ONE ROUND TRIP.**
 *
 * ▶ Owner report, 2026-09-06: *"playing with the knobs for an instrument did
 * nothing and it froze my app."*
 *
 * ## ⚠ This is the front-end half of a two-sided fix
 *
 * The Rust half is `Target::DeviceParam` — a knob used to write a **whole cloned
 * track** into the crash journal on every pointermove, non-coalescing, from a
 * synchronous command on the UI thread. `a_knob_drag_is_one_operation.rs` gates
 * that.
 *
 * This gates the other half: the page used to `await device_set_param` and then
 * `openDevicePanel`, so **every frame of a drag cost two commands** — and the
 * second rebuilt every control of the panel from the model.
 *
 * ⛔ **The panel is still Rust's answer.** The point was never to guess locally;
 * it was to stop asking twice. `device_set_param` returns both now.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { callBackend } from '../lib/backend';
import { setDeviceParam, useRack } from './plugins';

vi.mock('../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

vi.mock('./seam', () => ({ absorb: vi.fn() }));

const backend = vi.mocked(callBackend);

/** What the backend answers a knob with. */
const PANEL = { title: 'Wavelyne Compressor', controls: [] } as never;
const ANSWER = { seam: {}, panel: PANEL } as never;

describe('⛔ turning a knob', () => {
  beforeEach(() => {
    backend.mockReset();
    backend.mockResolvedValue(ANSWER);
    useRack.setState({ panel: undefined, panelFor: 'dev-1' });
  });

  it('⛔⛔ sends ONE command per movement, not two', async () => {
    await setDeviceParam('track-1', 'dev-1', 2, 0.5);

    const commands = backend.mock.calls.map(([command]) => command);
    expect(commands).toEqual(['device_set_param']);
    expect(commands).not.toContain('device_panel');
  });

  it('⛔ a whole drag stays one command per frame', async () => {
    // ⚠ **The shape that froze it.** Sixty-four moves used to be 128 commands,
    // each one a full reproject and a journal write on the UI thread.
    for (let step = 0; step < 64; step += 1) {
      await setDeviceParam('track-1', 'dev-1', 2, step / 64);
    }
    expect(backend.mock.calls).toHaveLength(64);
  });

  it("takes the panel from the backend's answer rather than guessing", async () => {
    await setDeviceParam('track-1', 'dev-1', 2, 0.5);
    expect(useRack.getState().panel).toEqual(PANEL);
  });

  it('⚠ does not reopen a panel the producer has closed', async () => {
    // ⛔ A reply is asynchronous, and a producer can close the panel while one
    // is in flight. Writing it back unconditionally would put it on screen
    // again with no gesture behind it.
    useRack.setState({ panel: undefined, panelFor: undefined });

    await setDeviceParam('track-1', 'dev-1', 2, 0.5);

    expect(useRack.getState().panel).toBeUndefined();
  });

  it('⚠ does not draw one device’s panel over another’s', async () => {
    // The reply names the device it is for; a late one for the previous device
    // must not land on the panel now showing.
    useRack.setState({ panel: undefined, panelFor: 'dev-2' });

    await setDeviceParam('track-1', 'dev-1', 2, 0.5);

    expect(useRack.getState().panel).toBeUndefined();
  });
});

describe('⛔ a knob turned on a card', () => {
  /** A card carrying two of its device's knobs, `cutoff` at index 2 and `drive` at 4. */
  const knobOf = (id: string, at: number, value: number) =>
    ({ at, param: { id, value, label: id } }) as never;
  const CARD = {
    id: 'dev-1',
    presetName: 'Init',
    knobs: [knobOf('cutoff', 2, 0.25), knobOf('drive', 4, 0.5)],
  } as never;
  const answerWith = (cutoff: number) =>
    ({
      seam: {},
      panel: {
        preset: null,
        params: [
          { id: 'mode', value: 0, label: 'mode' },
          { id: 'cutoff', value: cutoff, label: 'cutoff' },
          { id: 'drive', value: 0.5, label: 'drive' },
        ],
      },
    }) as never;
  const cardNow = () => useRack.getState().view.cards.find((card) => card.id === 'dev-1');

  beforeEach(() => {
    backend.mockReset();
    // ⚠ Its panel is not the one open: the card is all that shows the device.
    useRack.setState({
      panel: undefined,
      panelFor: undefined,
      view: { ...useRack.getState().view, cards: [CARD] },
    });
  });

  it('⛔ the card reads the value the engine answered, so its picture is asked again', async () => {
    // ⚠ Found by the release pass of 2026-11-17: the card's picture is asked again when its
    // knobs' values move, and they stayed at the last rack read: the engine answered another
    // curve and the card went on drawing the old one.
    backend.mockResolvedValue(answerWith(0.75));
    await setDeviceParam('track-1', 'dev-1', 2, 0.75);
    expect(cardNow()?.knobs.map(({ param }) => [param.id, param.value])).toEqual([
      ['cutoff', 0.75],
      ['drive', 0.5],
    ]);
  });

  it('⚠ the same card when nothing it shows has moved', async () => {
    backend.mockResolvedValue(answerWith(0.25));
    const before = useRack.getState().view;
    await setDeviceParam('track-1', 'dev-1', 2, 0.25);
    expect(useRack.getState().view).toBe(before);
  });
});
