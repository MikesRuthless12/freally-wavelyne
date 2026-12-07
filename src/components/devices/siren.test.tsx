/**
 * ⛔⛔ **WAVELYNE SIREN'S FACE** — TASK-461, TASK-463: its sixty-two sounds applied as one step,
 * the alarm pattern's steps (gate, accent, tie, pitch), the modulation sequence and the matrix —
 * each change the WHOLE block, built on the block it read (`siren_state_set`'s `basedOn`), and a
 * write the siren answers "moved" sent once more on the block it holds.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { SirenState } from '../../bindings/SirenState';
import { callBackend } from '../../lib/backend';
import { useRack } from '../../state/plugins';
import { refreshOpenDevicePanel } from './openPanel';
import { SirenFace } from './SirenFace';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

function block(): SirenState {
  return {
    version: 1,
    pattern: Array.from({ length: 32 }, () => ({
      gate: true,
      pitch: 0,
      accent: false,
      tie: false,
    })),
    modSeq: Array.from({ length: 16 }, () => 0),
    matrix: Array.from({ length: 12 }, () => ({ source: 'none', destination: 'none', depth: 0 })),
  };
}

const PRESETS = [
  { index: 0, name: 'Police Wail', kind: 'siren' },
  { index: 1, name: 'Laser Zap', kind: 'zap' },
];

let held: SirenState = block();

beforeEach(() => {
  held = block();
  vi.mocked(callBackend).mockImplementation((command: string) => {
    const answers: Record<string, unknown> = {
      siren_presets: PRESETS,
      siren_state_get: held,
      siren_state_set: { seam: undefined, panel: null },
      siren_preset_apply: { seam: undefined, panel: null },
    };
    return Promise.resolve(answers[command] as never);
  });
});

afterEach(() => {
  vi.clearAllMocks();
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
  });
}

async function shown(steps = 16) {
  render(<SirenFace track="t1" device="d1" steps={steps} pattern />);
  await settle();
}

/** The blocks `siren_state_set` was sent, in order. */
function sent(): { basedOn: SirenState; state: SirenState }[] {
  return vi
    .mocked(callBackend)
    .mock.calls.filter(([command]) => command === 'siren_state_set')
    .map(([, args]) => args as { basedOn: SirenState; state: SirenState });
}

describe('Wavelyne Siren’s face', () => {
  it('⛔ applies a chosen sound as one step, then reads the block again', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('siren-presets'));
      await Promise.resolve();
    });
    act(() => {
      fireEvent.click(screen.getByRole('option', { name: /Laser Zap/ }));
    });
    await settle();
    expect(callBackend).toHaveBeenCalledWith('siren_preset_apply', {
      track: 't1',
      device: 'd1',
      index: 1,
    });
    const reads = vi
      .mocked(callBackend)
      .mock.calls.filter(([command]) => command === 'siren_state_get');
    expect(reads.length, 'the block was not read again after the preset').toBeGreaterThanOrEqual(2);
  });

  it('⛔ shows as many steps as the pattern plays, each named, its gate a toggle', async () => {
    await shown(20);
    expect(screen.getAllByRole('button', { name: /^Step \d+ sounds$/ })).toHaveLength(20);
    const third = screen.getByRole('button', { name: 'Step 3 sounds' });
    expect(third.getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('button', { name: 'Step 3 accent' }).getAttribute('aria-pressed')).toBe(
      'false',
    );
    expect(screen.getByRole('button', { name: 'Step 3 ties into the next' })).toBeTruthy();
    expect(screen.getByRole('spinbutton', { name: 'Step 3 pitch' })).toBeTruthy();
  });

  it('⛔ writes a step as the whole block, built on the block it read — a value, never a flip', async () => {
    await shown();
    act(() => {
      fireEvent.click(screen.getByRole('button', { name: 'Step 3 sounds' }));
    });
    await settle();
    const [write] = sent();
    expect(write?.basedOn).toEqual(block());
    expect(write?.state.pattern[2]?.gate).toBe(false);
    expect(write?.state.pattern[3]?.gate).toBe(true);
    act(() => {
      fireEvent.click(screen.getByRole('button', { name: 'Step 5 accent' }));
    });
    await settle();
    expect(sent()[1]?.state.pattern[4]?.accent).toBe(true);
  });

  it('⛔ a write the siren answers "moved" goes once more on the block it holds, quietly', async () => {
    await shown();
    const theirs = block();
    theirs.pattern[9] = { gate: false, pitch: 5, accent: true, tie: false };
    let first = true;
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'siren_state_get') return Promise.resolve((first ? held : theirs) as never);
      if (command === 'siren_state_set') {
        if (first) {
          first = false;
          return Promise.resolve({ moved: true } as never);
        }
        return Promise.resolve({ seam: undefined, panel: null } as never);
      }
      return Promise.resolve(undefined as never);
    });
    act(() => {
      fireEvent.click(screen.getByRole('button', { name: 'Step 1 sounds' }));
    });
    await settle();
    const writes = sent();
    expect(writes).toHaveLength(2);
    expect(writes[1]?.basedOn).toEqual(theirs);
    expect(writes[1]?.state.pattern[9]).toEqual(theirs.pattern[9]);
    expect(writes[1]?.state.pattern[0]?.gate).toBe(false);
    expect(screen.queryByRole('alert'), '"moved" is quiet, never a banner').toBeNull();
  });

  it('⛔ routes a matrix slot: its source, its destination, its depth', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('siren-slot-1-source'));
      await Promise.resolve();
    });
    act(() => {
      fireEvent.click(screen.getByRole('option', { name: 'LFO 2' }));
    });
    await settle();
    expect(sent()[0]?.state.matrix[0]?.source).toBe('lfo2');
    await act(async () => {
      fireEvent.click(screen.getByTestId('siren-slot-1-destination'));
      await Promise.resolve();
    });
    act(() => {
      fireEvent.click(screen.getByRole('option', { name: 'Tone' }));
    });
    await settle();
    expect(sent()[1]?.state.matrix[0]?.destination).toBe('tone');
    const depth = screen.getByRole('spinbutton', { name: 'Slot 1 depth' });
    act(() => {
      fireEvent.change(depth, { target: { value: '-40' } });
      fireEvent.blur(depth);
    });
    await settle();
    expect(sent()[2]?.state.matrix[0]?.depth).toBeCloseTo(-0.4, 6);
  });

  it('⛔ edits the sequence: sixteen steps, each a named number', async () => {
    await shown();
    const fields = screen.getAllByRole('spinbutton', { name: /^Sequence step \d+$/ });
    expect(fields).toHaveLength(16);
    const fourth = screen.getByRole('spinbutton', { name: 'Sequence step 4' });
    act(() => {
      fireEvent.change(fourth, { target: { value: '75' } });
      fireEvent.blur(fourth);
    });
    await settle();
    expect(sent()[0]?.state.modSeq[3]).toBeCloseTo(0.75, 6);
  });
});

/**
 * ⛔⛔ **THE BLOCK FOLLOWS THE PROJECT** — R5-2 of 488.2 (M3's R5-1, one face on).
 *
 * ▶ The block was read when the face opened and after its own writes, and after nothing else: an
 * undo of a step (or a peer's edit) left the old pattern drawn while the siren played the new one.
 * ⚠ The compare-and-set kept the next write honest; the picture was still wrong until then.
 */
describe('⛔ the siren’s block follows the project', () => {
  beforeEach(() => {
    useRack.setState({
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
    });
  });

  it('⛔ an undo reaches it: the step it took back is drawn as the siren holds it', async () => {
    await shown();
    const third = () => screen.getByRole('button', { name: 'Step 3 sounds' });
    expect(third().getAttribute('aria-pressed')).toBe('true');
    // ⚠ Ctrl+Z (or a peer) silenced step 3; every path that moves the project re-reads the open
    // panel (`state/windows.ts`'s `followTheProject`).
    held = block();
    held.pattern[2] = { gate: false, pitch: 0, accent: false, tie: false };
    await act(async () => {
      await refreshOpenDevicePanel();
    });
    await settle();
    expect(third().getAttribute('aria-pressed'), 'the face still draws the old block').toBe(
      'false',
    );
  });

  it('⛔ a read asked before the face’s own write never draws over it — nor is the next write built on it', async () => {
    // ▶ VC-3 (488.2's verify pass): the newest-read ticket ordered the reads among themselves, but
    // a write took none. A read asked before a write landed after it and drew the block from
    // before it: the step just silenced showed as sounding until the next follow.
    await shown();
    const base = vi.mocked(callBackend).getMockImplementation();
    if (base === undefined) throw new Error('the siren’s backend is not mocked');
    // ⚠ From here the siren keeps what it is sent, and a read answers when told, with the block
    // the siren held when it was asked.
    const reads: (() => void)[] = [];
    vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command === 'siren_state_set') held = (args as { state: SirenState }).state;
      const answer = base(command, args);
      if (command !== 'siren_state_get') return answer;
      return new Promise<never>((resolve) => {
        reads.push(() => void answer.then((value) => resolve(value as never)));
      });
    });
    // ⚠ The project moved elsewhere (a peer's edit on another track): the face follows, and that
    // read is on its way, holding step 3 sounding.
    await act(async () => {
      void refreshOpenDevicePanel();
      await Promise.resolve();
    });
    expect(reads).toHaveLength(1);
    // ⚠ Step 3 silenced before it answers: drawn, written, and taken.
    act(() => {
      fireEvent.click(screen.getByRole('button', { name: 'Step 3 sounds' }));
    });
    await settle();
    const third = () => screen.getByRole('button', { name: 'Step 3 sounds' });
    expect(third().getAttribute('aria-pressed')).toBe('false');
    // ⚠ The read lands now, late.
    await act(async () => {
      reads.shift()?.();
      for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
    });
    expect
      .soft(third().getAttribute('aria-pressed'), 'a read older than the write drew over it')
      .toBe('false');
    // ⚠ The next write is built on the block the siren holds, never the one from before.
    act(() => {
      fireEvent.click(screen.getByRole('button', { name: 'Step 5 accent' }));
    });
    await settle();
    expect(sent()[1]?.basedOn.pattern[2]?.gate, 'built on the block from before the write').toBe(
      false,
    );
  });
});
