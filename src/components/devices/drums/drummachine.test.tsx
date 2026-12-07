/**
 * ⛔⛔ **THE DRUM MACHINE'S FACE SENDS WHAT IT SHOWS** — TASK-380.
 *
 * The face reads the machine's pads block (`drum_pads_get`), shows the sixteen
 * pads and the selected pad's sound, and every gesture writes a whole new block
 * (`drum_pads_set`) — one undo step. These hold the gestures to the block they
 * write, and the pure helpers to the blocks they make.
 */

import { isDeepStrictEqual } from 'node:util';

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { DrumPads } from '../../../bindings/DrumPads';
import { callBackend, callBackendResult } from '../../../lib/backend';
import {
  EMPTY,
  groupOf,
  loadPads,
  ownLayer,
  padIn,
  putSound,
  resetDrumPadsForTest,
  resetPad,
  showPads,
  useDrumPads,
  withPad,
  withoutLayer,
} from '../../../state/drumPads';
import { useRack } from '../../../state/plugins';

import { refreshOpenDevicePanel } from '../openPanel';
import { DrumMachineFace } from './DrumMachineFace';

/** How long a knob rests before it writes — `drumPads.ts`'s `SETTLE_MS`. */
const SETTLE = 250;

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const SUB: DrumPads = {
  version: 1,
  kit: 'sub',
  pads: [],
};

const SOUNDS = [
  { id: 'kick', notes: [36], choke: 0 },
  { id: 'snare', notes: [38, 34], choke: 0 },
  { id: 'hat_closed', notes: [42], choke: 1 },
  { id: 'clap', notes: [39], choke: 0 },
];

function answer(command: string): unknown {
  if (command === 'drum_pads_get') return SUB;
  if (command === 'drum_kit_sounds') return SOUNDS;
  if (command === 'browser_home') return { kits: [] };
  return undefined;
}

beforeEach(() => {
  resetDrumPadsForTest();
  useDrumPads.setState({
    device: undefined,
    pads: EMPTY,
    selected: 0,
    sounds: {},
    refusal: undefined,
  });
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(answer(command) as never),
  );
  vi.mocked(callBackendResult).mockImplementation(() =>
    Promise.resolve({ value: undefined } as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

/** The face, its block read and its kit's sounds listed. */
async function face() {
  render(<DrumMachineFace track="t1" device="d1" root={36} />);
  await act(async () => {
    await Promise.resolve();
  });
  await screen.findByTestId('drum-machine-face');
}

/** Every write queued so far, sent (`sendLatest` runs them in turn). */
async function settle(): Promise<void> {
  await act(async () => {
    for (let turn = 0; turn < 10; turn++) await Promise.resolve();
  });
}

/** The block the last `drum_pads_set` sent. */
function sent(): DrumPads {
  const call = vi
    .mocked(callBackendResult)
    .mock.calls.filter(([command]) => command === 'drum_pads_set')
    .at(-1);
  expect(call, 'nothing was written').toBeDefined();
  return (call?.[1] as { pads: DrumPads }).pads;
}

describe('the pads block', () => {
  it('puts a sound on a pad, layers up to four and takes one away', () => {
    let pads = putSound(EMPTY, 3, 'floor', 'kick', false);
    expect(padIn(pads, 3)?.layers.map((l) => l.sample)).toEqual([
      { kind: 'own', kit: 'floor', sound: 'kick' },
    ]);
    for (const sound of ['snare', 'clap', 'rim', 'cowbell']) {
      pads = putSound(pads, 3, 'wire', sound, true);
    }
    expect(padIn(pads, 3)?.layers).toHaveLength(4);
    pads = withoutLayer(pads, 3, 0, ownLayer('floor', 'kick'));
    expect(padIn(pads, 3)?.layers[0]?.sample).toEqual({ kind: 'own', kit: 'wire', sound: 'snare' });
    // ⚠ Put, not layered: the pad's other layers go.
    pads = putSound(pads, 3, 'neon', 'clap', false);
    expect(padIn(pads, 3)?.layers).toHaveLength(1);
    expect(padIn(resetPad(pads, 3), 3)).toBeUndefined();
  });

  it('files each sound under its group', () => {
    expect(groupOf('kick2')).toBe('kicks');
    expect(groupOf('rim')).toBe('snares');
    expect(groupOf('hat_open')).toBe('hats');
    expect(groupOf('ride_bell')).toBe('cymbals');
    expect(groupOf('riser')).toBe('effects');
    expect(groupOf('conga')).toBe('percussion');
  });
});

describe('the face', () => {
  it('shows sixteen pads, the bottom row first from the root, and selects one', async () => {
    await face();
    for (let pad = 0; pad < 16; pad++) expect(screen.getByTestId(`drum-pad-${pad}`)).toBeTruthy();
    // ⚠ Pad 1 is the kick at C1: its kit's sound for its note.
    expect(screen.getByTestId('drum-pad-0').textContent).toContain('Kick');
    expect(screen.getByTestId('drum-pad-0').getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(screen.getByTestId('drum-pad-2'));
    expect(screen.getByTestId('drum-pad-2').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('drum-pad-0').getAttribute('aria-pressed')).toBe('false');
  });

  it('puts a kit sound on the selected pad, and layers another, each one edit', async () => {
    await face();
    fireEvent.click(screen.getByTestId('drum-pad-2'));
    fireEvent.click(screen.getByTestId('drum-shot-clap-put'));
    await settle();
    expect(padIn(sent(), 2)?.layers.map((l) => l.sample)).toEqual([
      { kind: 'own', kit: 'sub', sound: 'clap' },
    ]);
    fireEvent.click(screen.getByTestId('drum-shot-snare-layer'));
    await settle();
    expect(padIn(sent(), 2)?.layers).toHaveLength(2);
  });

  it('hears a kit sound alone on a click', async () => {
    await face();
    fireEvent.click(screen.getByTestId('drum-shot-kick'));
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('drum_sound_audition', {
      kit: 'sub',
      sound: 'kick',
    });
  });

  it('switches the kit and the pads take turns, each written whole', async () => {
    await face();
    fireEvent.change(screen.getByTestId('drum-kit'), { target: { value: 'wire' } });
    await settle();
    expect(sent().kit).toBe('wire');
    fireEvent.click(screen.getByTestId('drum-round-robin'));
    await settle();
    expect(padIn(sent(), 0)?.roundRobin).toBe(true);
  });

  it('puts the block back and says why when the machine refuses it', async () => {
    vi.mocked(callBackendResult).mockImplementation(() =>
      Promise.resolve({ error: 'the drum machine cannot play those pads' } as never),
    );
    await face();
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-shot-kick-put'));
      await Promise.resolve();
    });
    expect(await screen.findByRole('alert')).toBeTruthy();
    expect(padIn(useDrumPads.getState().pads, 0)).toBeUndefined();
  });
});

/**
 * ⛔⛔ **TASK-380D — the producer's files onto the drum machine's pads**: *Add
 * samples…* (the backend's own dialog) and a pack's one-shot (⤓), each onto
 * the selected pad, and a pad named by the file on it.
 */
describe('the one-shots panel, with files', () => {
  const PACK = { id: 'p1', name: 'Pack', path: 'C:/packs/p1' };
  const LISTING = {
    path: 'C:/packs/p1',
    entries: [{ kind: 'audio', name: 'Rim 04.wav', path: 'C:/packs/p1/Rim 04.wav' }],
  };

  it('⛔ Add samples… picks files for the selected pad', async () => {
    await face();
    fireEvent.click(screen.getByTestId('drum-pad-3'));
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-oneshots-add'));
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('device_samples_pick', {
      track: 't1',
      device: 'd1',
      slot: 3,
    });
  });

  it('⛔ a pack one-shot goes on the selected pad, and the pad is named by its file', async () => {
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'browser_home') return Promise.resolve({ kits: [PACK] } as never);
      if (command === 'preview_browse') return Promise.resolve(LISTING as never);
      return Promise.resolve(answer(command) as never);
    });
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(
        (command === 'device_sample_load'
          ? { value: [{ slot: 2, id: 'pad3', file: 'Rim 04' }] }
          : { value: undefined }) as never,
      ),
    );
    await face();
    fireEvent.click(screen.getByTestId('drum-pad-2'));
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-pack-p1'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(await screen.findByTestId('drum-pack-shot-Rim 04.wav-put'));
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('device_sample_load', {
      track: 't1',
      device: 'd1',
      slot: 2,
      path: 'C:/packs/p1/Rim 04.wav',
    });
    expect(screen.getByTestId('drum-pad-2').textContent).toContain('Rim 04');
  });
});

/**
 * ⛔⛔ **THE FACE FOLLOWS THE PROJECT, AND WRITES WHAT IS TRUE** — R5-1, R5-4,
 * S5-2 and S5-3, M3's closeout (2026-10-31).
 *
 * ▶ The face read its block when it opened and after its own gestures, and
 * after nothing else — and every gesture writes the WHOLE block. So an undo of
 * a pad edit, then any knob, wrote the undone edit straight back (and a
 * collaborator's edit was written over the same way). ⚠ Every path that moves
 * the project re-reads the open device panel (`state/windows.ts`'s
 * `followTheProject` → `refreshOpenDevicePanel`); these drive that call.
 */
describe('⛔ the face follows the project', () => {
  /** The block with pad 1 tuned up five semitones — the edit an undo takes back. */
  const TUNED: DrumPads = withPad(SUB, 0, (pad) => ({ ...pad, tune: 5 }));
  let held: DrumPads = TUNED;
  /** The panel the face sits under, open on `d1`. */
  const PANEL_OPEN = {
    view: {
      track: 't1',
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
    panel: undefined,
    panelFor: 'd1',
  };

  beforeEach(() => {
    held = TUNED;
    useRack.setState(PANEL_OPEN);
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'drum_pads_get' ? held : answer(command)) as never),
    );
  });

  /** The knob of pad 1's pan, turned one step. */
  function turnPan(): void {
    fireEvent.keyDown(screen.getByTestId('drum-knob-pan'), { key: 'ArrowUp' });
  }

  /** The knob comes to rest and its write goes out. */
  async function rest(): Promise<void> {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, SETTLE + 50));
    });
    await settle();
  }

  /** Ctrl+Z took the tune back, and the project moved under the face. */
  async function undo(): Promise<void> {
    held = SUB;
    await act(async () => {
      await refreshOpenDevicePanel();
    });
    await settle();
  }

  it('⛔ an undo reaches the face, and the next knob writes the block as it now stands', async () => {
    await face();
    await undo();
    turnPan();
    await rest();
    expect(padIn(sent(), 0)?.tune, 'the undone edit was written back').toBe(0);
    expect(padIn(sent(), 0)?.pan).toBeGreaterThan(0);
  });

  it('⛔ a knob still resting when the project moves keeps its turn, on the new block', async () => {
    await face();
    turnPan();
    await undo();
    await rest();
    const writes = vi
      .mocked(callBackendResult)
      .mock.calls.filter(([command]) => command === 'drum_pads_set');
    expect(writes, 'the turn was written more than once').toHaveLength(1);
    expect(padIn(sent(), 0)?.tune, 'the undone edit was written back').toBe(0);
    expect(padIn(sent(), 0)?.pan, 'the turn in the hand was lost').toBeGreaterThan(0);
  });

  it('⛔ a knob’s write goes out before a file is put on the pad, never after it', async () => {
    const PACK = { id: 'p1', name: 'Pack', path: 'C:/packs/p1' };
    const LISTING = {
      path: 'C:/packs/p1',
      entries: [{ kind: 'audio', name: 'Rim 04.wav', path: 'C:/packs/p1/Rim 04.wav' }],
    };
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'drum_pads_get') return Promise.resolve(held as never);
      if (command === 'browser_home') return Promise.resolve({ kits: [PACK] } as never);
      if (command === 'preview_browse') return Promise.resolve(LISTING as never);
      return Promise.resolve(answer(command) as never);
    });
    await face();
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-pack-p1'));
      await Promise.resolve();
    });
    turnPan();
    await act(async () => {
      fireEvent.click(await screen.findByTestId('drum-pack-shot-Rim 04.wav-put'));
      await Promise.resolve();
    });
    await rest();
    const order = vi
      .mocked(callBackendResult)
      .mock.calls.map(([command]) => command)
      .filter((command) => command === 'drum_pads_set' || command === 'device_sample_load');
    expect(order, 'the knob’s older block landed over the file').toEqual([
      'drum_pads_set',
      'device_sample_load',
    ]);
  });

  it('⛔ a read answered after a newer one changes nothing', async () => {
    const reads: ((pads: DrumPads) => void)[] = [];
    vi.mocked(callBackend).mockImplementation((command: string) =>
      command === 'drum_pads_get'
        ? new Promise((resolve) => {
            reads.push(resolve);
          })
        : Promise.resolve(answer(command) as never),
    );
    // ⚠ The face opening, then reading again (F3P-3: only the face moves the face).
    const older = showPads('t1', 'd1');
    const newer = loadPads('t1', 'd1');
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(reads).toHaveLength(2);
    reads[1]?.(SUB);
    await newer;
    reads[0]?.(TUNED);
    await older;
    expect(
      padIn(useDrumPads.getState().pads, 0),
      'the older block was put back over the newer',
    ).toBeUndefined();
  });

  it('⛔ a refused knob turn goes back to the block the machine has (R5-4)', async () => {
    held = SUB;
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(
        (command === 'drum_pads_set'
          ? { error: 'the drum machine cannot play those pads' }
          : { value: undefined }) as never,
      ),
    );
    await face();
    turnPan();
    expect(padIn(useDrumPads.getState().pads, 0)?.pan).toBeGreaterThan(0);
    await rest();
    expect(await screen.findByRole('alert')).toBeTruthy();
    expect(
      padIn(useDrumPads.getState().pads, 0),
      'the refused turn is still on the face',
    ).toBeUndefined();
  });

  it('⛔ a knob turned just before the face closes is written, not dropped (S5-2)', async () => {
    held = SUB;
    render(<DrumMachineFace track="t1" device="d1" root={36} />);
    await act(async () => {
      await Promise.resolve();
    });
    await screen.findByTestId('drum-machine-face');
    turnPan();
    cleanup();
    await rest();
    expect(padIn(sent(), 0)?.pan, 'the turn was lost with the face').toBeGreaterThan(0);
  });

  // ⛔ F2P-3, M3's closeout round two (2026-10-31). ▶ The knob's rest wrote the
  // block ON THE FACE, and a write takes a newer ticket than any read out: an
  // undo whose read had not answered yet when the knob rested had the pre-undo
  // block written straight back, and the read that would have shown the undo
  // was dropped as overtaken.
  it('⛔ a knob resting across an undo whose read is still out writes the undone block', async () => {
    await face();
    turnPan();
    let read: (pads: DrumPads) => void = () => undefined;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      command === 'drum_pads_get'
        ? new Promise((resolve) => {
            read = resolve;
          })
        : Promise.resolve(answer(command) as never),
    );
    await act(async () => {
      void refreshOpenDevicePanel();
      await Promise.resolve();
    });
    await rest();
    await act(async () => {
      read(SUB);
      await Promise.resolve();
    });
    await rest();
    expect(padIn(sent(), 0)?.tune, 'the pre-undo block was written back').toBe(0);
    expect(padIn(sent(), 0)?.pan, 'the turn in the hand was lost').toBeGreaterThan(0);
  });

  // ⛔ F4-1, M3's closeout round four (2026-10-31). ▶ A click between an undo
  // and the face's read of it wrote the block ON THE FACE — the one from
  // before the undo — and the undone tune came straight back with the sound.
  // ⚠ Every gesture is a change now, sent with the block it was put on; the
  // machine answers "moved", and the change goes once more on its block.
  it('⛔ a click across an undo the face has not read puts its change on the undone block', async () => {
    const sets: { basedOn?: DrumPads; pads: DrumPads }[] = [];
    vi.mocked(callBackendResult).mockImplementation(
      (command: string, args?: Record<string, unknown>) => {
        if (command !== 'drum_pads_set') return Promise.resolve({ value: undefined } as never);
        const sent = args as { basedOn?: DrumPads; pads: DrumPads };
        sets.push(sent);
        if (sent.basedOn !== undefined && !isDeepStrictEqual(sent.basedOn, held)) {
          return Promise.resolve({ value: { moved: true } } as never);
        }
        held = sent.pads;
        return Promise.resolve({ value: undefined } as never);
      },
    );
    await face();
    // ⚠ Ctrl+Z took the tune back; the face's follow read has not been asked.
    held = SUB;
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-shot-clap-put'));
      await Promise.resolve();
    });
    for (let turn = 0; turn < 4; turn++) await settle();
    expect(padIn(held, 0)?.tune, '⛔⛔ the undone tune came back with the click').toBe(0);
    expect(padIn(held, 0)?.layers.map((layer) => layer.sample)).toEqual([
      { kind: 'own', kit: 'sub', sound: 'clap' },
    ]);
    expect(sets, 'the click was not sent once more, on the new block').toHaveLength(2);
    expect(screen.queryByRole('alert'), '"moved" is quiet, never a banner').toBeNull();
    expect(padIn(useDrumPads.getState().pads, 0)?.tune, 'the face kept the undone tune').toBe(0);
  });

  // ⛔ F2P-3. ▶ A knob turned while a pack's file was going onto the pad rested
  // and wrote the block from BEFORE the file — taking the pad off it again.
  it('⛔ a knob turned while a file goes on the pad waits for it, and keeps the file', async () => {
    const PACK = { id: 'p1', name: 'Pack', path: 'C:/packs/p1' };
    const LISTING = {
      path: 'C:/packs/p1',
      entries: [{ kind: 'audio', name: 'Rim 04.wav', path: 'C:/packs/p1/Rim 04.wav' }],
    };
    /** Pad 1 pointed at its file — what the machine holds once the file is on it. */
    const FILED: DrumPads = withPad(SUB, 0, (pad) => ({
      ...pad,
      layers: [{ ...ownLayer('sub', 'kick'), sample: { kind: 'slot' } }],
    }));
    held = SUB;
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'drum_pads_get') return Promise.resolve(held as never);
      if (command === 'browser_home') return Promise.resolve({ kits: [PACK] } as never);
      if (command === 'preview_browse') return Promise.resolve(LISTING as never);
      return Promise.resolve(answer(command) as never);
    });
    let loaded: () => void = () => undefined;
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      command === 'device_sample_load'
        ? new Promise((resolve) => {
            loaded = () => {
              held = FILED;
              resolve({ value: [{ slot: 0, id: 'pad1', file: 'Rim 04' }] });
            };
          })
        : Promise.resolve({ value: undefined } as never),
    );
    await face();
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-pack-p1'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(await screen.findByTestId('drum-pack-shot-Rim 04.wav-put'));
      await Promise.resolve();
    });
    turnPan();
    await rest();
    await act(async () => {
      loaded();
      await Promise.resolve();
    });
    await settle();
    await rest();
    expect(padIn(sent(), 0)?.layers[0]?.sample.kind, 'the file was taken off the pad').toBe('slot');
    expect(padIn(sent(), 0)?.pan, 'the turn in the hand was lost').toBeGreaterThan(0);
  });

  it('⛔ the files of a device left behind never land on the one shown (S5-3)', async () => {
    held = SUB;
    let first: (slots: unknown) => void = () => undefined;
    vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command === 'device_samples') {
        return args?.device === 'd1'
          ? new Promise((resolve) => {
              first = resolve;
            })
          : Promise.resolve([{ slot: 0, id: 'pad1', file: 'Two' }] as never);
      }
      return Promise.resolve((command === 'drum_pads_get' ? held : answer(command)) as never);
    });
    const { rerender } = render(<DrumMachineFace track="t1" device="d1" root={36} />);
    rerender(<DrumMachineFace track="t1" device="d2" root={36} />);
    await settle();
    expect((await screen.findByTestId('drum-pad-0')).textContent).toContain('Two');
    await act(async () => {
      first([{ slot: 0, id: 'pad1', file: 'One' }]);
      await Promise.resolve();
    });
    expect(
      screen.getByTestId('drum-pad-0').textContent,
      'the device left behind answered last and was drawn',
    ).toContain('Two');
  });
});

/**
 * ⛔⛔ **A GESTURE RE-SENT ON A MOVED BLOCK DOES WHAT THE PRODUCER SAW** — R5C-4,
 * M3's closeout round five (2026-10-31).
 *
 * ▶ F4-1 sends a gesture as a change, and sends it once more on the block the
 * machine has when it has moved. A change written as *"the opposite of what is
 * there"* or *"layer 2"* means something else on the moved block: a toggle
 * clicked off across an undo came back on, and a layer removed after a peer
 * took off the one above it removed the one below. ⚠ The click's own value is
 * caught when it is made, and a layer is found by what it IS.
 */
describe('⛔⛔ a gesture re-sent on a moved block (R5C-4)', () => {
  const KICK = ownLayer('sub', 'kick');
  const SNARE = ownLayer('sub', 'snare');
  const CLAP = ownLayer('sub', 'clap');
  let held: DrumPads = SUB;
  const sets: { basedOn?: DrumPads; pads: DrumPads }[] = [];

  beforeEach(() => {
    sets.length = 0;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'drum_pads_get' ? held : answer(command)) as never),
    );
    // ⚠ The machine's compare-and-set: "moved" when it holds another block.
    vi.mocked(callBackendResult).mockImplementation(
      (command: string, args?: Record<string, unknown>) => {
        if (command !== 'drum_pads_set') return Promise.resolve({ value: undefined } as never);
        const asked = args as { basedOn?: DrumPads; pads: DrumPads };
        sets.push(asked);
        if (asked.basedOn !== undefined && !isDeepStrictEqual(asked.basedOn, held)) {
          return Promise.resolve({ value: { moved: true } } as never);
        }
        held = asked.pads;
        return Promise.resolve({ value: undefined } as never);
      },
    );
  });

  /** Every write and every read it causes, through. */
  async function landed(): Promise<void> {
    for (let round = 0; round < 4; round += 1) await settle();
  }

  /** The sounds on pad 1, in order. */
  const soundsOn = (pads: DrumPads): string[] =>
    padIn(pads, 0)?.layers.map((layer) =>
      layer.sample.kind === 'own' ? layer.sample.sound : '?',
    ) ?? [];

  it('⛔⛔ a toggle clicked OFF across an undo the face has not read stays off', async () => {
    held = withPad(SUB, 0, (pad) => ({ ...pad, roundRobin: true }));
    await face();
    expect(screen.getByTestId('drum-round-robin')).toHaveAttribute('aria-pressed', 'true');
    // ⚠ Ctrl+Z took it back; the face's follow read has not landed.
    held = SUB;
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-round-robin'));
      await Promise.resolve();
    });
    await landed();
    expect(padIn(held, 0)?.roundRobin ?? false, '⛔⛔ the undone round robin came back').toBe(
      false,
    );
  });

  it('⛔⛔ a layer’s switch clicked OFF across an undo stays off', async () => {
    const reversed = { ...KICK, edits: { ...KICK.edits, reverse: true } };
    held = withPad(SUB, 0, (pad) => ({ ...pad, layers: [reversed] }));
    await face();
    expect(screen.getByTestId('drum-layer-0-reverse')).toHaveAttribute('aria-pressed', 'true');
    held = withPad(SUB, 0, (pad) => ({ ...pad, layers: [KICK] }));
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-layer-0-reverse'));
      await Promise.resolve();
    });
    await landed();
    expect(padIn(held, 0)?.layers[0]?.edits.reverse, '⛔⛔ the undone reverse came back').toBe(
      false,
    );
  });

  it('⛔⛔ a layer removed across a peer’s edit takes off the layer it named', async () => {
    held = withPad(SUB, 0, (pad) => ({ ...pad, layers: [KICK, SNARE, CLAP] }));
    await face();
    // ⚠ A peer (or an undo) takes the kick off; the face has not read it.
    held = withPad(SUB, 0, (pad) => ({ ...pad, layers: [SNARE, CLAP] }));
    // The producer removes the SNARE — layer 2 on the face.
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-layer-1-remove'));
      await Promise.resolve();
    });
    await landed();
    expect(soundsOn(held), '⛔⛔ the wrong layer was taken off').toEqual(['clap']);
  });

  it('⚠ a layer already gone takes nothing else off, and writes nothing', async () => {
    held = withPad(SUB, 0, (pad) => ({ ...pad, layers: [KICK, SNARE, CLAP] }));
    await face();
    const before = withPad(SUB, 0, (pad) => ({ ...pad, layers: [KICK, CLAP] }));
    held = before;
    await act(async () => {
      fireEvent.click(screen.getByTestId('drum-layer-1-remove'));
      await Promise.resolve();
    });
    await landed();
    expect(soundsOn(held), '⛔⛔ another layer went in its place').toEqual(['kick', 'clap']);
    expect(held, '⛔⛔ a write that changed nothing was sent').toBe(before);
    expect(soundsOn(useDrumPads.getState().pads), 'the face kept the gone layer').toEqual([
      'kick',
      'clap',
    ]);
  });
});

/**
 * ⛔⛔ **THE DRUM MACHINE'S KEYS, LAID OUT** — THE LAYOUT PASS, TASK-437I: the
 * face's long keys (*Reset to the kit's sound*, *Add samples…*) and its text
 * keys (⤓ put, + layer, ✕ remove a layer) are small named icons now. ⛔ The
 * knobs, the pads and the kit's picker are untouched.
 */
describe('the drum machine’s keys, laid out (TASK-437I)', () => {
  it('⛔ draws Reset, Add samples…, put and layer as named icons, no rendered key', async () => {
    await face();
    const reset = screen.getByTestId('drum-pad-reset');
    expect(reset).toHaveClass('wavelyne-kit-cap');
    expect(reset).toHaveAccessibleName("Reset to the kit's sound");
    const add = screen.getByTestId('drum-oneshots-add');
    expect(add).toHaveClass('wavelyne-kit-cap');
    expect(add).toHaveAccessibleName('Add samples…');
    const put = screen.getByTestId('drum-shot-clap-put');
    expect(put).toHaveClass('wavelyne-kit-cap');
    expect(put.getAttribute('aria-label')).toMatch(/^Put /);
    expect(screen.getByTestId('drum-shot-clap-layer')).toHaveClass('wavelyne-kit-cap');
    expect(
      screen.getByTestId('drum-machine-face').querySelectorAll('.wavelyne-hard-button'),
    ).toHaveLength(0);
  });
});
