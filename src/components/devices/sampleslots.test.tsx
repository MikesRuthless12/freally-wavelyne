/**
 * ⛔⛔ **A SAMPLER'S FILES** — TASK-380D: *Add samples…* on Wavelyne Sampler's, Wavelyne Multisampler's,
 * Wavelyne Drum Sampler's and Wavelyne Granular Player's faces fills from the first empty slot, each slot shows
 * its file and takes it off, and a refusal is said in words.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { callBackend, callBackendResult } from '../../lib/backend';
import { useRack } from '../../state/plugins';
import { refreshOpenDevicePanel } from './openPanel';
import { SampleSlots } from './SampleSlots';
import { firstOpen } from './samplers';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const SLOTS = [
  { slot: 0, id: 'z1r1', file: 'Kick A' },
  { slot: 1, id: 'z1r2', file: null },
  { slot: 2, id: 'z1r3', file: null },
];

beforeEach(() => {
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve((command === 'device_samples' ? SLOTS : undefined) as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

async function shown() {
  render(<SampleSlots track="t1" device="d1" />);
  await act(async () => {
    await Promise.resolve();
  });
}

describe('a sampler’s files', () => {
  it('⛔ Add samples… fills from the first empty slot', async () => {
    await shown();
    expect(screen.getByTestId('sample-slot-0').textContent).toContain('Kick A');
    await act(async () => {
      fireEvent.click(screen.getByTestId('sample-slots-add'));
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('device_samples_pick', {
      track: 't1',
      device: 'd1',
      slot: 1,
    });
    expect(firstOpen([{ slot: 0, id: 'sample', file: 'x' }])).toBe(0);
  });

  it('⛔ takes a file off its slot, and says why when it cannot', async () => {
    vi.mocked(callBackendResult).mockImplementation(() =>
      Promise.resolve({ error: 'that device cannot change that slot' } as never),
    );
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('sample-slot-0-off'));
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('device_sample_clear', {
      track: 't1',
      device: 'd1',
      slot: 0,
    });
    expect((await screen.findByRole('alert')).textContent).toContain('cannot change');
  });
});

/**
 * ⛔⛔ **THE SLOTS FOLLOW THE PROJECT** — R5-1 and S5-3, M3's closeout
 * (2026-10-31).
 *
 * ▶ They were read when the panel opened and after their own gestures, and
 * after nothing else: an undo of *Add samples…* left the file drawn on its
 * slot, and its ✕ cleared a slot the project no longer filled. And two reads
 * out at once landed in whichever order they answered.
 */
describe('⛔ the slots follow the project', () => {
  const EMPTY_SLOTS = SLOTS.map((slot) => ({ ...slot, file: null }));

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

  it('⛔ an undo reaches them: the file it took back is no longer drawn', async () => {
    await shown();
    expect(screen.getByTestId('sample-slot-0').textContent).toContain('Kick A');
    // ⚠ Ctrl+Z took the file back; every path that moves the project re-reads
    // the open panel (`state/windows.ts`'s `followTheProject`).
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'device_samples' ? EMPTY_SLOTS : undefined) as never),
    );
    await act(async () => {
      await refreshOpenDevicePanel();
    });
    expect(screen.queryByTestId('sample-slot-0'), 'the undone file is still drawn').toBeNull();
  });

  it('⛔ an older answer landing after a newer one changes nothing', async () => {
    const answers: { device: string; answer: (slots: unknown) => void }[] = [];
    vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) =>
      command === 'device_samples'
        ? new Promise((resolve) => {
            answers.push({ device: String(args?.device), answer: resolve });
          })
        : Promise.resolve(undefined as never),
    );
    const { rerender } = render(<SampleSlots track="t1" device="d1" />);
    rerender(<SampleSlots track="t1" device="d2" />);
    expect(answers.map((each) => each.device)).toEqual(['d1', 'd2']);
    await act(async () => {
      answers[1]?.answer([{ slot: 0, id: 'z1r1', file: 'Snare B' }]);
      await Promise.resolve();
    });
    await act(async () => {
      answers[0]?.answer([{ slot: 0, id: 'z1r1', file: 'Kick A' }]);
      await Promise.resolve();
    });
    expect(
      screen.getByTestId('sample-slot-0').textContent,
      'the device left behind answered last and was drawn',
    ).toContain('Snare B');
  });

  // ⛔ F2P-4, M3's closeout round two (2026-10-31). ▶ Reads and gestures took
  // one ticket, so the project moving while *Add samples…*'s dialog was open
  // took a newer one, and the pick's answer — the files it had just put on —
  // was dropped: drawn missing until the project moved again.
  it('⛔ a read asked while Add samples… is out never drops the files it picked', async () => {
    /** The slots the backend holds: the pick's files once it commits. */
    let held: unknown = SLOTS;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'device_samples' ? held : undefined) as never),
    );
    let picked: (answer: { value: unknown }) => void = () => undefined;
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      command === 'device_samples_pick'
        ? new Promise((resolve) => {
            picked = (answer) => {
              held = answer.value;
              resolve(answer);
            };
          })
        : Promise.resolve({ value: undefined } as never),
    );
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('sample-slots-add'));
      await Promise.resolve();
    });
    // ⚠ The project moves while the dialog is open: the read answers with the
    // slots as they stood before the pick.
    await act(async () => {
      await refreshOpenDevicePanel();
    });
    const after = SLOTS.map((slot) => (slot.slot === 1 ? { ...slot, file: 'Snare B' } : slot));
    await act(async () => {
      picked({ value: after });
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(
      screen.getByTestId('sample-slot-1').textContent,
      'the pick was overtaken by a read asked while it was out',
    ).toContain('Snare B');
  });

  // ⛔ F3P-6, M3's closeout round three (2026-10-31). ▶ A gesture overtaken by a newer one
  // returned before it looked at the read owed: two gestures out across a project move, the
  // newer answering first, and the read asked while they were out — dropped, as older than the
  // newer gesture's answer — was never asked again. The move stayed undrawn until the next one.
  it('⛔ two gestures out across a project move: the read owed is asked when the last lands', async () => {
    type Slot = { slot: number; id: string; file: string | null };
    const put = (slots: readonly Slot[], at: number, file: string | null): Slot[] =>
      slots.map((slot) => (slot.slot === at ? { ...slot, file } : slot));
    /** The slots the backend holds. */
    let held: readonly Slot[] = SLOTS;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'device_samples' ? held : undefined) as never),
    );
    /** ⚠ The two gestures' answers, held until each is let go; anything else answers at once. */
    const answers = new Map<string, (answer: unknown) => void>();
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      command === 'device_sample_clear' || command === 'device_samples_pick'
        ? new Promise((resolve) => {
            answers.set(command, resolve as (answer: unknown) => void);
          })
        : Promise.resolve({ value: undefined } as never),
    );
    const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
    await shown();
    // ⚠ The older gesture takes Kick A off the first slot; the newer, Add samples…, fills the second.
    await act(async () => {
      fireEvent.click(screen.getByTestId('sample-slot-0-off'));
      fireEvent.click(screen.getByTestId('sample-slots-add'));
      await settle();
    });
    // ⚠ The project moves while both are out — a peer puts Hat C on the third.
    const withHat = put(SLOTS, 2, 'Hat C');
    held = withHat;
    await act(async () => {
      await refreshOpenDevicePanel();
    });
    // ⚠ The newer gesture answers first, with the slots as its own commit left them…
    held = put(withHat, 1, 'Snare B');
    await act(async () => {
      answers.get('device_samples_pick')?.({
        value: { slots: put(SLOTS, 1, 'Snare B'), note: null },
      });
      await settle();
    });
    // …then the older one, overtaken.
    held = put(held, 0, null);
    await act(async () => {
      answers.get('device_sample_clear')?.({ value: withHat });
      await settle();
    });
    expect(
      screen.queryByTestId('sample-slot-2')?.textContent ?? '',
      'the project moved while two gestures were out, and the move was never drawn',
    ).toContain('Hat C');
    expect(screen.getByTestId('sample-slot-1').textContent).toContain('Snare B');
    expect(screen.queryByTestId('sample-slot-0')).toBeNull();
  });
});

/**
 * ⛔⛔ **A SAMPLER'S FILES, LAID OUT** — THE LAYOUT PASS, TASK-437I: *Add
 * samples…* and each slot's ✕ are small named icons now, no rendered key left.
 */
describe('a sampler’s files, laid out (TASK-437I)', () => {
  it('⛔ adds from a named icon, and takes a file off from a named icon', async () => {
    await shown();
    const add = screen.getByTestId('sample-slots-add');
    expect(add).toHaveClass('wavelyne-kit-cap');
    expect(add).toHaveAccessibleName('Add samples…');
    const off = screen.getByTestId('sample-slot-0-off');
    expect(off).toHaveClass('wavelyne-kit-cap');
    expect(off).toHaveAccessibleName('Take Kick A off this slot');
    expect(document.querySelectorAll('.wavelyne-hard-button')).toHaveLength(0);
  });
});
