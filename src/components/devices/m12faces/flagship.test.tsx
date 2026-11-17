/**
 * ⛔⛔ **THE FLAGSHIP FACES** — TASK-635: Wavelyne EQ, Resonance, Compressor, Bus Compressor and
 * Limiter. Each face, on its device's real controls (`panels.fixture.json`, the roster's, held to
 * it by `flagview.rs`'s `the_faces_fixture_is_the_rosters`):
 *
 * - draws its groups, and **every control the device has is reachable** — through its head, its
 *   main group, its band or node and its tabs;
 * - turns a control through the one door (`onParam`), with the control's own index;
 * - draws each measurement from what the engine answers, and **nothing without it**;
 * - its switches are the kit's icon toggles (whose four looks `toggles.test.ts` holds) and the
 *   word beside each wears them too, the on rule with its own `:hover`;
 * - asks for no cursor inline, and paints with the tokens alone.
 */
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { CompressorView } from '../../../bindings/CompressorView';
import type { EqInstance } from '../../../bindings/EqInstance';
import type { EqView } from '../../../bindings/EqView';
import type { LimiterView } from '../../../bindings/LimiterView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { ResonanceView } from '../../../bindings/ResonanceView';
import type { Sensitivity } from '../../../bindings/Sensitivity';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { publishFaces, resetFaces } from '../../../state/faces';

import { BusCompressorFace, CompressorFace } from './CompressorFaces';
import { EqFace } from './EqFace';
import { H, W, sketchCurve } from './eqGeometry';
import { LimiterFace } from './LimiterFace';
import { dbText, hzNoteText, hzText, linePath, noteOf, yAt } from './live';
import { ResonanceFace } from './ResonanceFace';
import FIXTURE from './panels.fixture.json';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

type Device = 'eq' | 'resonance' | 'compressor' | 'bus_compressor' | 'limiter';

/** A device's controls as the panel holds them, with some moved. */
function panel(device: Device, moved: Record<string, number> = {}): PanelParam[] {
  return (FIXTURE[device] as unknown as PanelParam[]).map((param) =>
    param.id in moved ? { ...param, value: moved[param.id] ?? param.value } : param,
  );
}

/** What the backend answers each command with, per test. */
let answers: Record<string, unknown> = {};

const SPECTRUM = Array.from({ length: 256 }, (_, at) => -60 + 20 * Math.sin(at / 20));

const COMPRESSOR_VIEW: CompressorView = {
  readings: {
    detectorDb: -18,
    thresholdDb: -24,
    ratio: 4,
    kneeDb: 6,
    makeupDb: 3,
    keyDb: -20,
    gainMaxDb: 0,
    clipping: true,
  },
  transfer: Array.from({ length: 61 }, (_, at) => ({
    inputDb: at - 60,
    outputDb: at - 60 > -24 ? -24 + (at - 60 + 24) / 4 : at - 60,
  })),
  keyCurveDb: SPECTRUM.map(() => 0),
  spectra: { inputDb: SPECTRUM, outputDb: SPECTRUM, keyDb: SPECTRUM },
};

const LIMITER_VIEW: LimiterView = {
  momentary: -12,
  shortTerm: -13,
  integrated: -14.2,
  range: 5.5,
  truePeak: -1.1,
  plr: 13.1,
  loudestMomentary: -9,
  loudestShortTerm: -11,
  bandReductionDb: [-6, -2, -1, 0, 0],
};

const RESONANCE_VIEW: ResonanceView = {
  readings: {
    cutDb: -9.5,
    cutHz: 3_150,
    raiseDb: 2,
    coverage: 0.25,
    brightness: -0.4,
    keyDb: -120,
    inputDb: -6,
    outputDb: -7,
  },
  spectra: { inputDb: SPECTRUM, outputDb: SPECTRUM.map((db) => db - 3), keyDb: null },
};

const SENSITIVITY: Sensitivity = {
  nodes: [
    {
      on: true,
      shape: 'bell',
      hz: 3_000,
      db: 6,
      q: 1,
      slope: 24,
      focus: 0,
      listen: 'off',
    },
  ],
  curveDb: SPECTRUM.map(() => 0),
};

const EQ_VIEW: EqView = {
  movementDb: Array.from({ length: 24 }, (_, at) => (at === 0 ? -4 : 0)),
  spectra: { inputDb: SPECTRUM, outputDb: SPECTRUM, keyDb: SPECTRUM },
  otherDb: SPECTRUM,
  collisions: SPECTRUM.map((_, at) => at > 100 && at < 110),
};

const INSTANCES: EqInstance[] = [
  {
    track: 'TV',
    trackName: 'Vocal',
    device: 'eq1',
    enabled: true,
    bandsOn: 4,
    curveDb: SPECTRUM.map(() => 0),
  },
  {
    track: 'TG',
    trackName: 'Guitar',
    device: 'eq2',
    enabled: true,
    bandsOn: 2,
    curveDb: SPECTRUM.map((db) => db / 10),
  },
];

beforeEach(() => {
  answers = {};
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(answers[command] as never),
  );
  vi.mocked(callBackendResult).mockImplementation(() =>
    Promise.resolve({ value: undefined } as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
  resetFaces();
});

/** Lets the polls' first answers land. */
async function settle(): Promise<void> {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

/** Every control id drawn under `prefix` in the document now. */
function drawnIds(prefix: string, ids: readonly string[]): Set<string> {
  const found = new Set<string>();
  for (const id of ids) {
    if (screen.queryByTestId(`${prefix}-${id}`) !== null) found.add(id);
  }
  return found;
}

/** Every control reached by walking the face's tabs. */
function reachedThroughTabs(prefix: string, tabs: readonly string[], ids: readonly string[]) {
  const reached = drawnIds(prefix, ids);
  for (const tab of tabs) {
    fireEvent.click(screen.getByTestId(`${prefix}-tabs-${tab}`));
    for (const id of drawnIds(prefix, ids)) reached.add(id);
  }
  return reached;
}

/** Shows a face's history to the page, as a poll would. */
function history(device: string, reductionDb: number) {
  act(() => {
    publishFaces(
      {
        full: false,
        faces: [
          {
            device,
            cursor: 3,
            entries: [1, 2, 3].map(() => ({
              frames: 128,
              levelIn: 0.5,
              levelOut: 0.3,
              reductionDb,
            })),
            bandsIn: null,
            bandsOut: null,
            scope: [],
            sampleRate: 48_000,
            tempo: 120,
            beatsPerBar: 4,
            beatUnit: 4,
            correlation: null,
            lost: 0,
          },
        ],
      },
      0,
      false,
    );
  });
}

describe('the faces’ arithmetic', () => {
  it('places a level, and a value that is not a number on the foot', () => {
    expect(yAt(0, 0, -60, 120)).toBe(0);
    expect(yAt(-30, 0, -60, 120)).toBe(60);
    expect(yAt(Number.NaN, 0, -60, 120)).toBe(120);
    expect(linePath([0, -60], 100, (db) => yAt(db, 0, -60, 10))).toBe('M0.0 0.0 L100.0 10.0');
  });

  it('writes levels, frequencies and notes as a producer reads them', () => {
    expect(dbText(-3.25)).toBe('-3.3 dB');
    expect(dbText(-120)).toBe('−∞');
    expect(hzText(63)).toBe('63.0 Hz');
    expect(hzText(1_250)).toBe('1.25 kHz');
    expect(noteOf(440)).toEqual({ midi: 69, cents: 0 });
    expect(hzNoteText(440)).toBe('440 Hz · A4');
  });

  it('turns a sketch into a rising curve, flat beyond what was drawn', () => {
    const drawn = sketchCurve([
      { x: W * 0.6, y: H * 0.4 },
      { x: W * 0.4, y: H * 0.5 },
      { x: W * 0.5, y: H * 0.3 },
    ]);
    const hz = drawn.map(([f]) => f);
    expect(hz).toEqual([...hz].sort((a, b) => a - b));
    expect(drawn[0]).toEqual([20, 0]);
    expect(drawn[drawn.length - 1]).toEqual([20_000, 0]);
    expect(sketchCurve([{ x: 10, y: 10 }])).toEqual([]);
  });
});

describe('Wavelyne Compressor’s face', () => {
  const ids = panel('compressor').map((param) => param.id);

  it('draws its groups and reaches every control', () => {
    render(<CompressorFace track="T" device="c1" params={panel('compressor')} onParam={vi.fn()} />);
    expect(screen.getByTestId('face-compressor')).toBeTruthy();
    expect(
      within(screen.getByTestId('compressor-main')).getByTestId('compressor-threshold'),
    ).toBeTruthy();
    const reached = reachedThroughTabs(
      'compressor',
      ['shape', 'sidechain', 'stereo', 'colour'],
      ids,
    );
    // ⚠ The side chain's six bands, one at a time.
    fireEvent.click(screen.getByTestId('compressor-tabs-sidechain'));
    for (const band of ['2', '3', '4', '5', '6']) {
      fireEvent.click(screen.getByTestId(`compressor-key-band-${band}`));
      for (const id of drawnIds('compressor', ids)) reached.add(id);
    }
    expect(ids.filter((id) => !reached.has(id))).toEqual([]);
  });

  it('turns a knob through the one door, with its own index', () => {
    const onParam = vi.fn();
    render(<CompressorFace track="T" device="c1" params={panel('compressor')} onParam={onParam} />);
    fireEvent.keyDown(screen.getByTestId('compressor-ratio'), { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalled();
    expect(onParam.mock.calls[0]?.[0]).toBe(ids.indexOf('ratio'));
  });

  it('draws nothing it has not been told, and the transfer, history and readings when it has', async () => {
    const { unmount } = render(
      <CompressorFace track="T" device="c1" params={panel('compressor')} onParam={vi.fn()} />,
    );
    await settle();
    expect(screen.queryByTestId('compressor-transfer')).toBeNull();
    expect(screen.queryByTestId('compressor-history')).toBeNull();
    expect(screen.getByTestId('compressor-reduction').textContent).toBe('—');
    unmount();

    answers = { compressor_view: COMPRESSOR_VIEW };
    render(<CompressorFace track="T" device="c2" params={panel('compressor')} onParam={vi.fn()} />);
    await settle();
    history('c2', 6);
    expect(screen.getByTestId('compressor-transfer-curve').getAttribute('d')).toMatch(/^M/);
    expect(screen.getByTestId('compressor-transfer-threshold')).toBeTruthy();
    expect(screen.getByTestId('compressor-dot')).toBeTruthy();
    expect(screen.getByTestId('compressor-history-reduction').getAttribute('d')).toMatch(/^M/);
    expect(screen.getByTestId('compressor-reduction').textContent).toBe('-6.0 dB');
    expect(screen.getByTestId('compressor-ratio-now').textContent).toBe('4.0:1');
    expect(screen.getByTestId('compressor-clip').getAttribute('data-state')).toBe('warn');
    // ⚠ Asked with the panel's own values, so the curve is the one the controls set.
    const asked = vi
      .mocked(callBackend)
      .mock.calls.find(([command]) => command === 'compressor_view');
    expect((asked?.[1] as { values: number[] }).values).toHaveLength(ids.length);
  });
});

describe('Wavelyne Bus Compressor’s face', () => {
  const ids = panel('bus_compressor').map((param) => param.id);

  it('reaches every control and draws its meter only from a reading', async () => {
    render(
      <BusCompressorFace
        track="T"
        device="b1"
        params={panel('bus_compressor')}
        onParam={vi.fn()}
      />,
    );
    expect(screen.getByTestId('face-bus_compressor')).toBeTruthy();
    expect(screen.queryByTestId('bus-compressor-meter')).toBeNull();
    const reached = reachedThroughTabs('bus-compressor', ['mastering', 'sidechain', 'output'], ids);
    expect(ids.filter((id) => !reached.has(id))).toEqual([]);
    answers = {
      bus_compressor_view: {
        detectorDb: -12,
        releaseS: 0.3,
        peakGainDb: -2,
        rmsGainDb: -1,
        fadeDb: 0,
        programme: 0.8,
        ratio: 4,
        gainDb: -3,
      },
    };
    history('b1', 3);
    await settle();
    expect(screen.getByTestId('bus-compressor-needle')).toBeTruthy();
    expect(screen.getByTestId('bus-compressor-reduction').textContent).toBe('-3.0 dB');
  });
});

describe('Wavelyne Limiter’s face', () => {
  const ids = panel('limiter').map((param) => param.id);

  it('reaches every control', () => {
    render(<LimiterFace track="T" device="l1" params={panel('limiter')} onParam={vi.fn()} />);
    expect(screen.getByTestId('face-limiter')).toBeTruthy();
    const reached = reachedThroughTabs(
      'limiter',
      ['links', 'multiband', 'loudness', 'output'],
      ids,
    );
    expect(ids.filter((id) => !reached.has(id))).toEqual([]);
  });

  it('draws the waveform, the loudness and each band’s reduction from the engine alone', async () => {
    const { unmount } = render(
      <LimiterFace
        track="T"
        device="l1"
        params={panel('limiter', { multiband: 1 })}
        onParam={vi.fn()}
      />,
    );
    await settle();
    fireEvent.click(screen.getByTestId('limiter-tabs-multiband'));
    expect(screen.queryByTestId('limiter-loudness')).toBeNull();
    expect(screen.queryByTestId('limiter-band-reduction-1')).toBeNull();
    expect(screen.getByTestId('limiter-integrated').textContent).toBe('—');
    unmount();

    answers = { limiter_view: LIMITER_VIEW };
    render(
      <LimiterFace
        track="T"
        device="l2"
        params={panel('limiter', { multiband: 1, loudness_view: 1 })}
        onParam={vi.fn()}
      />,
    );
    await settle();
    history('l2', 4);
    expect(screen.getByTestId('limiter-waveform-in').getAttribute('d')).toMatch(/^M/);
    expect(screen.getByTestId('limiter-loudness-momentary')).toBeTruthy();
    // ⚠ Relative to the −14 LUFS target, by the View the producer chose.
    expect(screen.getByTestId('limiter-integrated').textContent).toBe('-0.2 LU');
    expect(screen.getByTestId('limiter-true-peak').textContent).toBe('-1.1 dBTP');
    fireEvent.click(screen.getByTestId('limiter-tabs-multiband'));
    expect(
      Number(screen.getByTestId('limiter-band-reduction-1').getAttribute('height')),
    ).toBeGreaterThan(
      Number(screen.getByTestId('limiter-band-reduction-2').getAttribute('height')),
    );
  });
});

describe('Wavelyne Resonance’s face', () => {
  const ids = panel('resonance').map((param) => param.id);

  it('reaches every control in both modes', () => {
    const { unmount } = render(
      <ResonanceFace track="T" device="r1" params={panel('resonance')} onParam={vi.fn()} />,
    );
    expect(screen.getByTestId('face-resonance')).toBeTruthy();
    const reached = reachedThroughTabs(
      'resonance',
      ['nodes', 'shape', 'stereo', 'sidechain', 'output'],
      ids,
    );
    unmount();
    render(
      <ResonanceFace
        track="T"
        device="r1"
        params={panel('resonance', { mode: 1 })}
        onParam={vi.fn()}
      />,
    );
    for (const id of drawnIds('resonance', ids)) reached.add(id);
    expect(ids.filter((id) => !reached.has(id))).toEqual([]);
  });

  it('draws the spectrum, the reduction and the sensitivity curve from the engine alone', async () => {
    const { unmount } = render(
      <ResonanceFace track="T" device="r1" params={panel('resonance')} onParam={vi.fn()} />,
    );
    await settle();
    expect(screen.queryByTestId('resonance-spectrum')).toBeNull();
    unmount();
    answers = { resonance_view: RESONANCE_VIEW, resonance_curve: SENSITIVITY };
    render(<ResonanceFace track="T" device="r2" params={panel('resonance')} onParam={vi.fn()} />);
    await settle();
    expect(screen.getByTestId('resonance-in').getAttribute('d')).toMatch(/^M/);
    expect(screen.getByTestId('resonance-cut').getAttribute('d')).toMatch(/^M/);
    expect(screen.getByTestId('resonance-deepest')).toBeTruthy();
    expect(screen.getByTestId('resonance-sensitivity')).toBeTruthy();
    expect(screen.getByTestId('resonance-cut-hz').textContent).toContain('3.15 kHz');
  });

  it('writes a node moved by the keys, and a node added, as one step each', async () => {
    answers = { resonance_curve: SENSITIVITY };
    render(<ResonanceFace track="T" device="r1" params={panel('resonance')} onParam={vi.fn()} />);
    await settle();
    fireEvent.keyDown(screen.getByTestId('resonance-node-1'), { key: 'ArrowUp' });
    const moved = vi
      .mocked(callBackendResult)
      .mock.calls.find(([command]) => command === 'resonance_set_curve');
    expect((moved?.[1] as { nodes: { db: number }[] }).nodes[0]?.db).toBe(6.5);
    vi.mocked(callBackendResult).mockClear();
    fireEvent.click(screen.getByTestId('resonance-add-node'));
    const added = vi
      .mocked(callBackendResult)
      .mock.calls.find(([command]) => command === 'resonance_set_curve');
    expect((added?.[1] as { nodes: unknown[] }).nodes).toHaveLength(2);
  });
});

describe('Wavelyne EQ’s face', () => {
  const ids = panel('eq').map((param) => param.id);
  const globals = ids.filter((id) => !/\d+$/.test(id));

  it('reaches every control: a band at a time, its dynamics, and the device-wide ones', () => {
    render(
      <EqFace track="T" device="eq1" params={panel('eq', { dynamics7: 1 })} onParam={vi.fn()} />,
    );
    expect(screen.getByTestId('face-eq')).toBeTruthy();
    const reached = reachedThroughTabs('eq', ['output', 'dynamics', 'instances'], ids);
    expect(globals.filter((id) => !reached.has(id))).toEqual([]);
    // ⚠ Band 7 chosen (its dynamics on): its twenty controls, and band 1's are put away.
    fireEvent.click(screen.getByTestId('eq-which-band'));
    fireEvent.click(within(screen.getByTestId('eq-which-band-list')).getAllByRole('option')[6]!);
    const seven = ids.filter((id) => /\D7$/.test(id));
    expect(seven).toHaveLength(20);
    expect(seven.filter((id) => screen.queryByTestId(`eq-${id}`) === null)).toEqual([]);
    expect(screen.queryByTestId('eq-freq1')).toBeNull();
  });

  it('moves a band from its handle through the one door, and switches it off with Delete', () => {
    const onParam = vi.fn();
    render(<EqFace track="T" device="eq1" params={panel('eq')} onParam={onParam} />);
    const handle = screen.getByTestId('eq-band-handle-2');
    fireEvent.keyDown(handle, { key: 'ArrowRight' });
    expect(onParam).toHaveBeenCalledWith(ids.indexOf('freq2'), expect.any(Number));
    onParam.mockClear();
    fireEvent.keyDown(handle, { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalledWith(ids.indexOf('gain2'), expect.any(Number));
    onParam.mockClear();
    fireEvent.keyDown(handle, { key: 'Delete' });
    expect(onParam).toHaveBeenCalledWith(ids.indexOf('on2'), 0);
    // ⚠ A band that is off has no handle.
    expect(screen.queryByTestId('eq-band-handle-9')).toBeNull();
  });

  it('draws the spectra, the movement and the collisions from the engine alone', async () => {
    const { unmount } = render(
      <EqFace track="T" device="eq1" params={panel('eq', { dynamics1: 1 })} onParam={vi.fn()} />,
    );
    await settle();
    expect(screen.queryByTestId('eq-spectrum')).toBeNull();
    expect(screen.queryByTestId('eq-curve')).toBeNull();
    expect(screen.queryAllByTestId('eq-collision')).toHaveLength(0);
    unmount();
    answers = { eq_view: EQ_VIEW, eq_instances: INSTANCES };
    render(
      <EqFace
        track="T"
        device="eq1"
        params={panel('eq', { dynamics1: 1 })}
        onParam={vi.fn()}
        curve={[
          { hz: 20, db: 0 },
          { hz: 20_000, db: 0 },
        ]}
      />,
    );
    await settle();
    expect(screen.getByTestId('eq-curve').getAttribute('d')).toMatch(/^M/);
    expect(screen.getByTestId('eq-spectrum-in')).toBeTruthy();
    expect(screen.getByTestId('eq-spectrum-key')).toBeTruthy();
    expect(screen.getByTestId('eq-movement-1')).toBeTruthy();
    expect(screen.getAllByTestId('eq-collision').length).toBe(9);
    // ⚠ The analyser's lines are the producer's to hide.
    fireEvent.click(screen.getByTestId('eq-show-input'));
    expect(screen.queryByTestId('eq-spectrum-in')).toBeNull();
  });

  it('places a band, grabs a peak, sketches and matches — each through its command', async () => {
    answers = { eq_instances: INSTANCES };
    render(<EqFace track="T" device="eq1" params={panel('eq')} onParam={vi.fn()} />);
    await settle();
    const surface = screen.getByTestId('eq-surface');
    fireEvent.doubleClick(surface, { clientX: 0, clientY: 0 });
    const commands = () => vi.mocked(callBackendResult).mock.calls.map(([command]) => command);
    // ⚠ jsdom draws no box, so a press there places nothing — the command is not sent blind.
    expect(commands()).not.toContain('eq_add_band');
    fireEvent.click(screen.getByTestId('eq-resonances'));
    expect(commands()).toContain('eq_resonances');
    expect(screen.getByTestId('eq-match').hasAttribute('disabled')).toBe(true);
    fireEvent.click(screen.getByTestId('eq-compare-with'));
    fireEvent.click(within(screen.getByTestId('eq-compare-with-list')).getByText('Guitar'));
    await settle();
    fireEvent.click(screen.getByTestId('eq-match'));
    const match = vi
      .mocked(callBackendResult)
      .mock.calls.find(([command]) => command === 'eq_match');
    expect(match?.[1]).toMatchObject({ track: 'T', device: 'eq1', reference: 'eq2' });
  });

  it('lists every EQ in the project, searched by track', async () => {
    answers = { eq_instances: INSTANCES };
    render(<EqFace track="T" device="eq1" params={panel('eq')} onParam={vi.fn()} />);
    await settle();
    fireEvent.click(screen.getByTestId('eq-tabs-instances'));
    expect(screen.getByTestId('eq-instance-eq1').getAttribute('aria-current')).toBe('true');
    expect(screen.getByTestId('eq-open-eq1').hasAttribute('disabled')).toBe(true);
    fireEvent.change(screen.getByTestId('eq-instances-search'), { target: { value: 'gui' } });
    expect(screen.queryByTestId('eq-instance-eq1')).toBeNull();
    expect(screen.getByTestId('eq-instance-eq2')).toBeTruthy();
  });
});

describe('Wavelyne EQ’s handles on a stretched display', () => {
  it('⛔ draws each band’s handle round however wide the display is drawn (TASK-679I)', () => {
    // ⚠ The display's units are 640 × 220, drawn as wide as the panel and 220 px tall: twice as
    // wide here, so each handle is pressed back across by half, and stays round.
    const box = vi
      .spyOn(SVGSVGElement.prototype, 'getBoundingClientRect')
      .mockReturnValue({
        width: 1280,
        height: 220,
        top: 0,
        left: 0,
        right: 1280,
        bottom: 220,
        x: 0,
        y: 0,
        toJSON: () => ({}),
      });
    try {
      render(<EqFace track="T" device="eq1" params={panel('eq')} onParam={vi.fn()} />);
      const transform = screen.getByTestId('eq-band-handle-2').getAttribute('transform') ?? '';
      expect(transform).toMatch(/scale\(0\.5000 1\)$/);
    } finally {
      box.mockRestore();
    }
  });
});

describe('a face the engine had no room for', () => {
  it('says so, rather than a still picture that looks live', () => {
    act(() => {
      publishFaces({ full: true, faces: [] }, 0, false);
    });
    render(<LimiterFace track="T" device="l9" params={panel('limiter')} onParam={vi.fn()} />);
    expect(screen.getByTestId('face-full')).toBeTruthy();
    act(() => {
      publishFaces({ full: false, faces: [] }, 0, false);
    });
    expect(screen.queryByTestId('face-full')).toBeNull();
  });
});

describe('the faces’ looks', () => {
  const css = readFileSync(join(__dirname, 'flagship.css'), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );

  it('paints with the tokens alone — no colour written in', () => {
    expect(css.match(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/gi) ?? []).toEqual([]);
  });

  it('asks only for the system’s meaningful cursors, and none inline', () => {
    const cursors = [...css.matchAll(/cursor:\s*([a-z-]+)/g)].map((m) => m[1]);
    expect(
      cursors.every((cursor) => ['grab', 'grabbing', 'crosshair'].includes(cursor ?? '')),
    ).toBe(true);
    answers = { compressor_view: COMPRESSOR_VIEW, eq_view: EQ_VIEW, resonance_curve: SENSITIVITY };
    for (const [face, prefix] of [
      [<EqFace key="e" track="T" device="e" params={panel('eq')} onParam={vi.fn()} />, 'eq'],
      [
        <CompressorFace
          key="c"
          track="T"
          device="c"
          params={panel('compressor')}
          onParam={vi.fn()}
        />,
        'c',
      ],
      [
        <LimiterFace key="l" track="T" device="l" params={panel('limiter')} onParam={vi.fn()} />,
        'l',
      ],
      [
        <ResonanceFace
          key="r"
          track="T"
          device="r"
          params={panel('resonance')}
          onParam={vi.fn()}
        />,
        'r',
      ],
    ] as const) {
      const { container, unmount } = render(face);
      const inline = [...container.querySelectorAll<HTMLElement>('[style]')].filter(
        (element) => element.style.cursor !== '',
      );
      expect(inline, prefix).toEqual([]);
      unmount();
    }
  });

  it('⛔ a switch’s word wears the four looks: the on rule outranks the hover with its own', () => {
    expect(css).toMatch(/\.wavelyne-flag-switch-word\s*\{[^}]*color:\s*var\(--color-text-2\)/);
    expect(css).toMatch(
      /\.wavelyne-flag-switch:hover:not\(:disabled\) \.wavelyne-flag-switch-word\s*\{[^}]*color:\s*var\(--color-text\)/,
    );
    expect(css).toMatch(
      /\.wavelyne-flag-switch\[data-on='true'\] \.wavelyne-flag-switch-word,\s*\.wavelyne-flag-switch\[data-on='true'\]:hover:not\(:disabled\) \.wavelyne-flag-switch-word\s*\{[^}]*color:\s*var\(--color-primary-ink\)/,
    );
  });

  it('draws every switch as the kit’s icon toggle, in a cell of the look under its name', () => {
    render(
      <CompressorFace
        track="T"
        device="c"
        params={panel('compressor', { auto_release: 1 })}
        onParam={vi.fn()}
      />,
    );
    const toggle = screen.getByTestId('compressor-auto_release');
    expect(toggle.className).toBe('wavelyne-kit-cap');
    expect(toggle.getAttribute('aria-pressed')).toBe('true');
    // ⛔ TASK-679C: a cell of the look's grid, the switch named above it. Its state is the
    // toggle's own (`aria-pressed`): the fleet's four looks, never a wrapper's colour.
    const cell = toggle.closest('.wavelyne-look-cell');
    expect(cell?.getAttribute('data-kind')).toBe('toggle');
    expect(cell?.querySelector('.wavelyne-look-name')?.textContent).toBe(
      toggle.getAttribute('aria-label'),
    );
    expect(screen.getByTestId('compressor-limit').getAttribute('aria-pressed')).toBe('false');
  });
});
