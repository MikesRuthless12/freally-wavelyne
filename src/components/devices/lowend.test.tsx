/**
 * ⛔⛔ **THE LOW-END PAIR'S FACES** — TASK-607, TASK-610, TASK-611: Wavelyne Sub's analyser and
 * readings (the pitch in hertz or as a note, its marks, the pair's shaded side and Width's
 * crossovers), and Wavelyne Width's bands (each as tall as it is wide), its link chosen by track,
 * its presets and the pair's; and the browser's *Insert the pair*. ⛔ Every refusal is the
 * backend's own sentence, said where the producer is looking.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PairView } from '../../bindings/PairView';
import type { PanelParam } from '../../bindings/PanelParam';
import { callBackend, callBackendResult } from '../../lib/backend';
import { useEditorFace } from '../../state/layout';
import { useRack } from '../../state/plugins';
import { InsertPairButton, SubFace, WidthFace } from './LowEndFaces';
import { refreshOpenDevicePanel } from './openPanel';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const LEVELS = Array.from({ length: 96 }, (_, at) => -60 + at * 0.2);

const SUB_VIEW = {
  readings: {
    pitchHz: 55,
    voiced: true,
    sub1Db: -9,
    sub2Db: -14.5,
    sub2Hz: 50,
    steadyDb: -2.5,
    inputDb: -6,
    outputDb: -4,
  },
  inputDb: LEVELS,
  outputDb: LEVELS.map((db) => db + 3),
};

const PRESETS = [
  { index: 0, name: 'Deep Follow', tags: ['808', 'trap', 'deep'] },
  { index: 1, name: 'Octave Under', tags: ['bass', 'house', 'warm'] },
];

const PAIR_FOR_WIDTH: PairView = {
  linked: true,
  gone: false,
  partner: { track: 'T808', trackName: '808', device: 'DSUB' },
  crossoverHz: 120,
  subBand: [30, 120],
  widthBands: null,
  candidates: [
    { track: 'T808', trackName: '808', device: 'DSUB' },
    { track: 'TBASS', trackName: 'Bass', device: 'DSUB2' },
  ],
};

/** A Sub's view: its partner is its first linked Width. */
const PAIR_FOR_SUB: PairView = {
  linked: true,
  gone: false,
  partner: { track: 'TPAD', trackName: 'Pad', device: 'DWIDTH' },
  crossoverHz: 120,
  subBand: [30, 120],
  widthBands: [120, 4_000, [0, 100, 180]],
  candidates: [],
};

/** What `pair_view` answers for a Sub, per test. */
let pairForSub: PairView = PAIR_FOR_SUB;
/** What `pair_view` answers for the Width, per test. */
let pairForWidth: PairView = PAIR_FOR_WIDTH;

/** ⚠ `callBackendResult` answering `command` with `answer`, and every other command with nothing. */
function refuseOrLand(command: string, answer: { value?: unknown; error?: string }) {
  vi.mocked(callBackendResult).mockImplementation((asked: string) =>
    Promise.resolve((asked === command ? answer : { value: undefined }) as never),
  );
}

/** Panel controls by id — what the faces read. */
function params(values: Record<string, number>): PanelParam[] {
  return Object.entries(values).map(([id, value]) => ({ id, value }) as unknown as PanelParam);
}

/** How many times the faces have asked for the pair. */
function pairReads(): number {
  return vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'pair_view').length;
}

beforeEach(() => {
  pairForSub = PAIR_FOR_SUB;
  pairForWidth = PAIR_FOR_WIDTH;
  useEditorFace.setState({ face: 'clip' });
  // ⚠ `clearAllMocks` keeps an implementation, so a test's refusal never leaks into the next.
  vi.mocked(callBackendResult).mockImplementation(() =>
    Promise.resolve({ value: undefined } as never),
  );
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.mocked(callBackend).mockImplementation((command: string, args?: unknown) => {
    const answer =
      command === 'sub_view'
        ? SUB_VIEW
        : command === 'factory_presets'
          ? PRESETS
          : command === 'pair_view'
            ? (args as { device: string }).device === 'width1'
              ? pairForWidth
              : pairForSub
            : undefined;
    return Promise.resolve(answer as never);
  });
});

afterEach(() => {
  vi.clearAllMocks();
  vi.useRealTimers();
  useRack.setState({ panel: undefined, panelFor: undefined, refusal: undefined });
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
  });
}

describe('Wavelyne Sub’s face', () => {
  it('⛔ draws the analyser, Sub 1’s pitch and Sub 2’s landing, and the pair’s side shaded', async () => {
    render(<SubFace track="t1" device="sub1" params={params({ resolution: 1, readout: 0 })} />);
    await settle();
    expect(callBackend).toHaveBeenCalledWith('sub_view', { device: 'sub1', resolution: 1 });
    const analyser = screen.getByRole('img', { name: /55\.0 Hz/ });
    expect(analyser.querySelectorAll('path[data-kind]')).toHaveLength(2);
    expect(screen.getByTestId('sub-mark-sub1')).toBeTruthy();
    expect(screen.getByTestId('sub-mark-sub2')).toBeTruthy();
    expect(screen.getByTestId('sub-width-side')).toBeTruthy();
    expect(screen.getByTestId('sub-pitch').textContent).toBe('55.0 Hz');
    expect(screen.getByTestId('sub-level-1').textContent).toBe('-9.0 dB');
    expect(screen.getByTestId('sub-steady').textContent).toBe('-2.5 dB');
    expect(screen.getByTestId('sub-pair').textContent).toContain('Pad');
  });

  it('⛔ TASK-610: marks its linked Width’s crossovers inside its range, and says its bands', async () => {
    render(<SubFace track="t1" device="sub1" params={params({ resolution: 1, readout: 0 })} />);
    await settle();
    // Crossover 1 (120 Hz) lands in 10–320 Hz; Crossover 2 (4 kHz) does not.
    const marks = screen.getByTestId('sub-width-crossovers').querySelectorAll('line');
    expect(marks).toHaveLength(1);
    expect(marks[0]?.getAttribute('data-kind')).toBe('crossover');
    // The shared crossover's mark sits on the shaded side's edge.
    expect(marks[0]?.getAttribute('x1')).toBe(
      screen.getByTestId('sub-width-side').getAttribute('x'),
    );
    expect(
      screen.getByRole('img', { description: /Width's bands: low 0 % under 120 Hz/ }),
    ).toBeTruthy();
  });

  it('⛔ TASK-610: marks nothing of a Width when none is linked', async () => {
    pairForSub = { ...PAIR_FOR_SUB, linked: false, partner: null, widthBands: null };
    render(<SubFace track="t1" device="sub1" params={params({ resolution: 1, readout: 0 })} />);
    await settle();
    expect(screen.queryByTestId('sub-width-crossovers')).toBeNull();
    expect(screen.getByTestId('sub-analyser').hasAttribute('aria-describedby')).toBe(false);
    expect(screen.getByTestId('sub-pair').textContent).toBe('Not linked');
  });

  it('⛔ says the pitch as a note when its Readout says Note, and reads again while shown', async () => {
    render(<SubFace track="t1" device="sub1" params={params({ resolution: 2, readout: 1 })} />);
    await settle();
    // 55 Hz is A1.
    expect(screen.getByTestId('sub-pitch').textContent).toBe('A1');
    expect(callBackend).toHaveBeenCalledWith('sub_view', { device: 'sub1', resolution: 2 });
    const reads = () =>
      vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'sub_view').length;
    const before = reads();
    await act(async () => {
      vi.advanceTimersByTime(350);
      await Promise.resolve();
    });
    expect(reads()).toBeGreaterThan(before);
  });

  it('⛔ applies a factory preset as one undo step', async () => {
    render(<SubFace track="t1" device="sub1" params={params({})} />);
    await settle();
    fireEvent.click(screen.getByTestId('sub-presets'));
    fireEvent.click(await screen.findByRole('option', { name: /Octave Under/ }));
    await settle();
    // ⚠ Through the door that keeps the refusal's sentence (see the refused preset below).
    expect(callBackendResult).toHaveBeenCalledWith('factory_apply', {
      track: 't1',
      device: 'sub1',
      index: 1,
    });
  });

  it('⛔ a refused preset says the backend’s own sentence, never only that it failed', async () => {
    // ▶ Code review, M11: `factory_apply` refuses with a sentence (a locked or frozen track, a
    // device that has gone), and the face said "That preset could not be applied." over it.
    const sentence = 'Bass is locked — unlock it to change its notes or clips';
    refuseOrLand('factory_apply', { error: sentence });
    render(<SubFace track="t1" device="sub1" params={params({})} />);
    await settle();
    fireEvent.click(screen.getByTestId('sub-presets'));
    fireEvent.click(await screen.findByRole('option', { name: /Octave Under/ }));
    await settle();
    expect(screen.getByText(sentence, { exact: false }).getAttribute('role')).toBe('status');
  });

  it('⚠ a preset refused with no sentence says the face’s own, as the fallback', async () => {
    refuseOrLand('factory_apply', { error: '' });
    render(<SubFace track="t1" device="sub1" params={params({})} />);
    await settle();
    fireEvent.click(screen.getByTestId('sub-presets'));
    fireEvent.click(await screen.findByRole('option', { name: /Octave Under/ }));
    await settle();
    expect(screen.getByText('That preset could not be applied.').getAttribute('role')).toBe(
      'status',
    );
  });

  it('⛔ asks for the pair again when a control it draws moves, never for any other, and as the project moves', async () => {
    const controls = { crossover: 120, sub2_freq: 50, sub2_width: 1, sub1_gain: -6 };
    const { rerender } = render(<SubFace track="t1" device="sub1" params={params(controls)} />);
    await settle();
    expect(pairReads()).toBe(1);
    // Sub 1's level is not in the pair's view: no ask per tick of its drag.
    rerender(<SubFace track="t1" device="sub1" params={params({ ...controls, sub1_gain: -3 })} />);
    await settle();
    expect(pairReads()).toBe(1);
    // The crossover is.
    rerender(<SubFace track="t1" device="sub1" params={params({ ...controls, crossover: 90 })} />);
    await settle();
    expect(pairReads()).toBe(2);
    // ⚠ An undo, a peer's edit, the Width linked elsewhere: the open panel is read again, and the
    // pair with it.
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
      panelFor: 'sub1',
    });
    await act(async () => {
      await refreshOpenDevicePanel();
    });
    await settle();
    expect(pairReads()).toBe(3);
  });
});

describe('Wavelyne Width’s face', () => {
  it('⛔ draws three bands as tall as they are wide, the crossovers, and its Sub’s band shaded', async () => {
    render(
      <WidthFace
        track="t2"
        device="width1"
        params={params({
          low_width: 0,
          mid_width: 100,
          high_width: 200,
          crossover1: 120,
          crossover2: 4_000,
          link: 1,
        })}
      />,
    );
    await settle();
    const bands = screen.getByTestId('width-bands').querySelectorAll('rect[data-band]');
    expect(bands).toHaveLength(3);
    const heights = Array.from(bands, (band) => Number(band.getAttribute('height')));
    expect(heights[0]).toBe(0);
    expect(heights[2]).toBeGreaterThan(heights[1] ?? 0);
    expect(screen.getByTestId('width-sub-band')).toBeTruthy();
    expect(screen.getByTestId('width-band-2').textContent).toBe('200 %');
  });

  it('⛔ links to a Sub chosen by its track’s name, and unlinks', async () => {
    render(<WidthFace track="t2" device="width1" params={params({ link: 1 })} />);
    await settle();
    fireEvent.click(screen.getByTestId('width-link'));
    fireEvent.click(await screen.findByRole('option', { name: 'Bass' }));
    await settle();
    expect(callBackendResult).toHaveBeenCalledWith('pair_link', {
      track: 't2',
      device: 'width1',
      subTrack: 'TBASS',
      subDevice: 'DSUB2',
    });
    fireEvent.click(screen.getByTestId('width-link'));
    fireEvent.click(await screen.findByRole('option', { name: /not linked/i }));
    await settle();
    expect(callBackendResult).toHaveBeenCalledWith('pair_unlink', {
      track: 't2',
      device: 'width1',
    });
  });

  it('⛔ a Width whose Sub has gone reads gone, not “Not linked”, and “Not linked” unlinks it', async () => {
    // ▶ Code review, M11: the Sub deleted, `partner` is null, so the picker read "Not linked"
    // while the Width was still linked — Link on, the DSP still holding the low band — and
    // choosing "Not linked" was no change, so nothing could ever unlink it from its face.
    pairForWidth = { ...PAIR_FOR_WIDTH, gone: true, partner: null, subBand: null };
    render(<WidthFace track="t2" device="width1" params={params({ link: 1 })} />);
    await settle();
    const picker = screen.getByTestId('width-link');
    expect(picker.getAttribute('data-value'), '⛔ the gone Sub is a value of its own').not.toBe('');
    expect(picker.textContent).not.toContain('Not linked');
    expect(picker.textContent).toContain('Its Sub has gone.');
    fireEvent.click(picker);
    fireEvent.click(await screen.findByRole('option', { name: /not linked/i }));
    await settle();
    expect(callBackendResult).toHaveBeenCalledWith('pair_unlink', {
      track: 't2',
      device: 'width1',
    });
  });

  it('⛔ applies a pair preset to both devices, through the Sub it is linked to', async () => {
    render(<WidthFace track="t2" device="width1" params={params({ link: 1 })} />);
    await settle();
    fireEvent.click(screen.getByTestId('width-pair-presets'));
    fireEvent.click(await screen.findByRole('option', { name: /Deep Follow/ }));
    await settle();
    expect(callBackendResult).toHaveBeenCalledWith('pair_apply_preset', {
      subTrack: 'T808',
      subDevice: 'DSUB',
      widthTrack: 't2',
      widthDevice: 'width1',
      index: 0,
    });
  });
});

describe('Insert the pair', () => {
  it('⛔ a refused Insert the pair says the backend’s sentence where every refused rack gesture does', async () => {
    // ▶ Code review, M11: its refusal went to `() => undefined` — a full chain, a locked or
    // frozen track, and the press did nothing visible at all.
    const sentence = 'Bass is frozen — unfreeze it to change its devices';
    refuseOrLand('pair_insert', { error: sentence });
    render(<InsertPairButton track="t1" at={() => 2} />);
    fireEvent.click(screen.getByTestId('plugin-insert-pair'));
    await settle();
    expect(callBackendResult).toHaveBeenCalledWith('pair_insert', { track: 't1', at: 2 });
    expect(useRack.getState().refusal).toBe(sentence);
    // ⚠ A refused press moves nobody to a rack that did not change.
    expect(useEditorFace.getState().face).toBe('clip');
  });

  it('⛔ a landed Insert the pair reads the rack again and shows it, as an Add does', async () => {
    // ▶ Found beside the refusal: the window that made an edit never re-reads its own rack
    // (`windows.ts`), so the two devices it put in stayed off the rack until something else read it.
    useRack.setState({ refusal: 'the last thing that was refused' });
    refuseOrLand('pair_insert', { value: {} });
    render(<InsertPairButton track="t1" at={() => 2} />);
    fireEvent.click(screen.getByTestId('plugin-insert-pair'));
    await settle();
    expect(useRack.getState().refusal, '⛔ its own success takes the old sentence away').toBe(
      undefined,
    );
    expect(callBackend).toHaveBeenCalledWith('device_rack', { track: 't1' });
    expect(useEditorFace.getState().face).toBe('rack');
  });
});
