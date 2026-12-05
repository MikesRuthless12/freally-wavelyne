/**
 * ⛔⛔ **WAVELYNE WAVETABLE'S FACE** — TASK-674: every one of its controls reachable and turned
 * through the one door (`onParam`); every picture drawn from the data it is given and nothing
 * without it (the table, the envelopes, the LFOs, the filters, the newest voice); a source
 * dragged from the dock onto a knob routed there; the matrix as a table; the racks as cards.
 *
 * ⛔ TASK-674's second half: the multi-segment envelopes' node editor, the trackers' curves and
 * the voice table drawn, the spectral mask over its spectrum, the racks' routes, a sample's
 * waveform with its region, loop and slices (found, gridded, by hand), the modulation ring
 * dragged, the clip's note lengths and velocities, and a warp slot's Curve Map drawn — each a
 * gesture one edit, each picture drawn from its data and nothing without it.
 */
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { CurvesView } from '../../../bindings/CurvesView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { MsegDrawing } from '../../../bindings/MsegDrawing';
import type { PatchView } from '../../../bindings/PatchView';
import type { SampleView } from '../../../bindings/SampleView';
import type { SpectrumView } from '../../../bindings/SpectrumView';
import type { TableView } from '../../../bindings/TableView';
import type { WavetableCatalogue } from '../../../bindings/WavetableCatalogue';
import type { WavetableLive } from '../../../bindings/WavetableLive';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { resetFaces } from '../../../state/faces';
import { violations } from '../../../test/axe';
import fixture from './controls.fixture.json';
import { FaceProvider } from './controls';
import { useModDrag, type FaceState } from './face';
import { EnvelopeView, FilterView, LfoView } from './Lines';
import { publishLive, resetLive } from './live';
import { ModDock } from './ModDock';
import { resetCatalogue } from './patch';
import { WavetableFace } from './WavetableFace';
import { WaveView } from './WaveView';

/**
 * ⚠ A sweep over a whole face takes seconds: 2.5–3.5 s alone, past vitest's 5 s default with
 * the full suite beside a cargo build on half the CPU (676.4's run, 2026-11-18). The work is the
 * sweep's, not a hang; what it checks is reachability, never speed.
 */
const SWEEP_TIMEOUT_MS = 30_000;

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

const PARAMS = fixture as unknown as PanelParam[];
const INDEX = new Map(PARAMS.map((param, index) => [param.id, index] as const));
const at = (id: string) => INDEX.get(id) ?? -1;

/** The controls with `changes` moved. */
function paramsWith(changes: Record<string, number>): PanelParam[] {
  return PARAMS.map((param) =>
    param.id in changes ? { ...param, value: changes[param.id] ?? param.value } : param,
  );
}

const TABLE: TableView = {
  oscillator: 0,
  source: 'factory',
  name: 'Saw',
  frames: 4,
  shown: [0, 1, 2, 3],
  points: 8,
  samples: Array.from({ length: 32 }, (_, i) => Math.sin(((i % 8) / 8) * Math.PI * 2)),
};

const CATALOGUE: WavetableCatalogue = {
  sources: [
    { id: 1, name: 'Envelope 1' },
    { id: 8, name: 'LFO 1' },
    { id: 24, name: 'Macro 1' },
    { id: 32, name: 'Velocity' },
  ],
  units: [
    { kind: 'rack.split', name: 'Splitter', unit: true },
    { kind: 'chorus', name: 'Wavelyne Chorus', unit: false },
  ],
  rackSources: ['Macro 1'],
  instruments: [{ id: 'factory.piano', name: 'Piano', family: 'Keys' }],
  formulas: [{ name: 'Sine', harmonics: false, text: 'sin(2*pi*x)' }],
  destinations: [at('osc1_position'), at('filter1_cutoff')],
};

function patchWith(change: Partial<PatchView> = {}): PatchView {
  return {
    matrix: [],
    racks: [[], [], []],
    patterns: Array.from({ length: 12 }, () => ({
      lanes: [[1, 1, 0, 2], [127], [100], [0], [0], [100], [0]],
    })),
    clips: Array.from({ length: 12 }, () => ({ length: 384, notes: [] })),
    tuning: { scale: null, degrees: 12, mapped: false },
    layers: ['', ''],
    samples: Array.from({ length: 3 }, () => ({
      root: 0,
      slices: 0,
      sliceStarts: [],
      edits: {
        fadeIn: 0,
        fadeOut: 0,
        normalise: false,
        reverse: false,
        trimStart: 0,
        trimEnd: 1,
      },
      instrument: '',
      instrumentName: '',
      layout: { step: 4, low: 24, high: 108, layers: 2, takes: 1, hold: 2 },
    })),
    masks: [null, null, null],
    imageColumns: 0,
    drawn: Array.from({ length: 10 }, () => []),
    recipes: [false, false, false],
    xyTargets: [null, null, null],
    msegs: Array.from({ length: 4 }, () => ({ drawing: MSEG, drawn: false })),
    trackers: Array.from({ length: 4 }, () => []),
    voiceTable: [],
    warpCurves: Array.from({ length: 6 }, () => []),
    ...change,
  };
}

/** The engine's default multi-segment envelope. */
const MSEG: MsegDrawing = {
  start: 0,
  nodes: [
    { duration: 0.02, level: 1, kind: 0, curve: 0, setting: 0 },
    { duration: 0.3, level: 0.5, kind: 0, curve: 0.6, setting: 0 },
    { duration: 0.1, level: 0.5, kind: 1, curve: 0, setting: 0 },
    { duration: 0.3, level: 0, kind: 0, curve: 0.6, setting: 0 },
  ],
  loopStart: 2,
  loopEnd: 2,
};

/** Every curve the face asks for, none of the new lines yet. */
const NO_LINES = { msegs: [], trackers: [], warpCurves: [] };

/** A pad laid out at 0,0 and `width` × `height` (jsdom lays nothing out). */
function laidOut(element: Element, width = 480, height = 160) {
  vi.spyOn(element, 'getBoundingClientRect').mockReturnValue({
    left: 0,
    top: 0,
    width,
    height,
    right: width,
    bottom: height,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  });
}

/** The edits sent, in order. */
function edits(): unknown[] {
  return vi
    .mocked(callBackendResult)
    .mock.calls.filter(([command]) => command === 'wavetable_edit')
    .map(([, args]) => (args as { edit: unknown }).edit);
}

let patch = patchWith();

beforeEach(() => {
  patch = patchWith();
  resetCatalogue();
  vi.mocked(callBackend).mockImplementation((command: string) => {
    if (command === 'wavetable_patch') return Promise.resolve(patch as never);
    if (command === 'wavetable_catalogue') return Promise.resolve(CATALOGUE as never);
    if (command === 'device_samples') return Promise.resolve([] as never);
    return Promise.resolve(undefined as never);
  });
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: patch as never }));
});

afterEach(() => {
  vi.clearAllMocks();
  resetFaces();
  resetLive();
  useModDrag.setState({ source: null, over: null });
});

async function settle() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function shown(params = PARAMS, onParam = vi.fn()) {
  const view = render(<WavetableFace track="t1" device="d1" params={params} onParam={onParam} />);
  await settle();
  return { onParam, ...view };
}

/** Every control drawn now, by id. */
function drawn(): string[] {
  return [...document.querySelectorAll('[data-testid^="wt-param-"]')].map((node) =>
    (node.getAttribute('data-testid') ?? '').slice('wt-param-'.length),
  );
}

async function press(element: HTMLElement) {
  await act(async () => {
    fireEvent.click(element);
    await Promise.resolve();
  });
}

describe("Wavelyne Wavetable's face", () => {
  it('⛔ wears its own test id and its sections down a rail, the dock at its foot', async () => {
    await shown();
    expect(screen.getByTestId('face-wavetable')).toBeTruthy();
    const rail = screen.getByTestId('wt-sections');
    expect(rail.getAttribute('aria-orientation')).toBe('vertical');
    expect(within(rail).getAllByRole('tab')).toHaveLength(7);
    expect(screen.getByTestId('wt-dock')).toBeTruthy();
    for (let n = 1; n <= 8; n += 1)
      expect(screen.getByTestId(`wt-param-macro${String(n)}`)).toBeTruthy();
  });

  it(
    '⛔⛔ draws every one of its controls somewhere, each reachable',
    { timeout: SWEEP_TIMEOUT_MS },
    async () => {
      const seen = new Set<string>();
      const kinds = ['0', '1', '2', '3', '4'];
      for (const kind of kinds) {
        const params = paramsWith({
          osc1_kind: Number(kind),
          osc2_kind: Number(kind),
          osc3_kind: Number(kind),
        });
        const view = await shown(params);
        for (const source of ['osc1', 'osc2', 'osc3', 'sub', 'noise']) {
          await press(
            within(screen.getByTestId('wt-sources-which')).getAllByRole('radio')[
              ['osc1', 'osc2', 'osc3', 'sub', 'noise'].indexOf(source)
            ] as HTMLElement,
          );
          drawn().forEach((id) => seen.add(id));
        }
        if (kind === '0') {
          for (const section of ['shape', 'sequence', 'tuning', 'global']) {
            await press(screen.getByTestId(`wt-sections-${section}`));
            drawn().forEach((id) => seen.add(id));
          }
          await press(screen.getByTestId('wt-sections-motion'));
          for (const page of [
            'envelopes',
            'lfos',
            'msegs',
            'randoms',
            'maths',
            'trackers',
            'variation',
          ]) {
            await press(screen.getByTestId(`wt-motion-pages-${page}`));
            drawn().forEach((id) => seen.add(id));
            if (page === 'envelopes') {
              for (let n = 2; n <= 4; n += 1) {
                await press(screen.getByTestId(`wt-motion-envelope-${String(n)}`));
                drawn().forEach((id) => seen.add(id));
              }
            }
            if (page === 'lfos') {
              for (let n = 2; n <= 10; n += 1) {
                await press(screen.getByTestId(`wt-motion-lfo-${String(n)}`));
                drawn().forEach((id) => seen.add(id));
              }
            }
            if (page === 'msegs' || page === 'trackers') {
              const tabs = page === 'msegs' ? 'wt-motion-mseg' : 'wt-motion-tracker';
              for (let n = 2; n <= 4; n += 1) {
                await press(screen.getByTestId(`${tabs}-${String(n)}`));
                drawn().forEach((id) => seen.add(id));
              }
            }
          }
        }
        view.unmount();
      }
      // ⛔ A retired control (no live patent, 2026-12-05) is drawn nowhere; every other one is.
      const missing = PARAMS.filter((param) => param.retired !== true)
        .map((param) => param.id)
        .filter((id) => !seen.has(id));
      expect(missing).toEqual([]);
      for (const param of PARAMS.filter((each) => each.retired === true)) {
        expect(seen.has(param.id), param.id).toBe(false);
      }
    },
  );

  it('⛔ turns a knob through the one door, in its own units', async () => {
    const { onParam } = await shown();
    const knob = screen.getByTestId('wt-param-osc1_position');
    await act(async () => {
      fireEvent.keyDown(knob, { key: 'ArrowRight' });
      await Promise.resolve();
    });
    expect(onParam).toHaveBeenCalled();
    const [index, value] = onParam.mock.calls.at(-1) as [number, number];
    expect(index).toBe(at('osc1_position'));
    expect(value).toBeGreaterThan(0);
  });

  it('⛔ switches a source on with its toggle', async () => {
    const { onParam } = await shown();
    await press(
      within(screen.getByTestId('wt-sources-which')).getAllByRole('radio')[1] as HTMLElement,
    );
    const toggle = screen.getByTestId('wt-param-osc2_on');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    await press(toggle);
    expect(onParam).toHaveBeenCalledWith(at('osc2_on'), 1);
  });

  it('⛔ marks a knob the matrix moves with its depths, and says who moves it', async () => {
    patch = patchWith({
      matrix: [
        {
          source: 8,
          destination: at('osc1_position'),
          amount: 0.5,
          curve: 0,
          aux: 0,
          bipolar: false,
          unipolar: false,
          rectify: false,
          quantize: 0,
          rise: 0,
          fall: 0,
          auxCurve: 0,
          auxInvert: false,
          bypass: false,
          locked: false,
        },
      ],
    });
    await shown();
    const ring = screen.getByTestId(`wt-ring-${String(at('osc1_position'))}`);
    // ⚠ One tick a route, upward for a positive depth; its words name the source (in a catalogue
    // the merged fragment carries, so the test reads the shape).
    const ticks = ring.querySelectorAll('.wavelyne-wt-ring-tick');
    expect(ticks).toHaveLength(1);
    expect(ticks[0]?.getAttribute('data-sign')).toBe('up');
    expect(ring.getAttribute('aria-label')).toBeTruthy();
  });
});

describe('the table, drawn our way', () => {
  it('draws nothing but a sentence before its table arrives', () => {
    render(
      <WaveView
        view={null}
        oscillator={0}
        position={0}
        playing={undefined}
        mode="3d"
        onPosition={vi.fn()}
      />,
    );
    expect(screen.getByTestId('wt-view-1-empty')).toBeTruthy();
    expect(document.querySelector('path')).toBeNull();
  });

  it('draws every frame of its table, the one it reads lit; the voice’s mark only while one sounds', () => {
    const { rerender } = render(
      <WaveView
        view={TABLE}
        oscillator={0}
        position={1}
        playing={undefined}
        mode="3d"
        onPosition={vi.fn()}
      />,
    );
    expect(document.querySelectorAll('[data-frame]')).toHaveLength(4);
    expect(
      screen.getByTestId('wt-view-1-lit').closest('[data-frame]')?.getAttribute('data-frame'),
    ).toBe('3');
    expect(screen.getByTestId('wt-view-1-knob')).toBeTruthy();
    expect(screen.queryByTestId('wt-view-1-voice')).toBeNull();
    rerender(
      <WaveView
        view={TABLE}
        oscillator={0}
        position={1}
        playing={0}
        mode="3d"
        onPosition={vi.fn()}
      />,
    );
    expect(screen.getByTestId('wt-view-1-voice')).toBeTruthy();
    expect(
      screen.getByTestId('wt-view-1-lit').closest('[data-frame]')?.getAttribute('data-frame'),
    ).toBe('0');
  });

  it('draws one frame in two dimensions, and scrubs its position through the door', () => {
    const onPosition = vi.fn();
    render(
      <WaveView
        view={TABLE}
        oscillator={1}
        position={0.5}
        playing={undefined}
        mode="2d"
        onPosition={onPosition}
      />,
    );
    const frame = screen.getByTestId('wt-view-2-frame');
    expect(frame.querySelector('path')?.getAttribute('d')).toMatch(/^M/);
    fireEvent.pointerDown(frame, { button: 0, clientY: 100, pointerId: 1 });
    fireEvent.pointerMove(frame, { clientY: 60, pointerId: 1 });
    expect(onPosition).toHaveBeenCalled();
    expect((onPosition.mock.calls.at(-1) as [number])[0]).toBeGreaterThan(0.5);
  });
});

describe('the shapes and the voice now', () => {
  const CURVES: CurvesView = {
    envelopes: [{ points: [0, 0.5, 1, 0.6, 0.6, 0], seconds: 1, release: 0.6 }],
    lfos: [[0, 1, 0, -1]],
    freqs: [20, 200, 2000, 20000],
    filters: [{ main: [0, 0, -12, -40], morph: null, morphAmount: 0 }],
    ...NO_LINES,
  };

  it('draws nothing without its line', () => {
    const { container } = render(
      <>
        <EnvelopeView line={undefined} level={0.5} label="e" testId="e" />
        <LfoView cycle={undefined} value={0.5} label="l" testId="l" />
        <FilterView curve={undefined} freqs={[]} cutoff={500} label="f" testId="f" />
      </>,
    );
    expect(container.querySelector('svg')).toBeNull();
  });

  it('draws each from its data, and the voice’s level only while one sounds', () => {
    const { rerender } = render(
      <EnvelopeView line={CURVES.envelopes[0]} level={undefined} label="e" testId="env" />,
    );
    expect(screen.getByTestId('env').querySelector('.wavelyne-wt-line-path')).toBeTruthy();
    expect(screen.queryByTestId('env-level')).toBeNull();
    rerender(<EnvelopeView line={CURVES.envelopes[0]} level={0.4} label="e" testId="env" />);
    expect(screen.getByTestId('env-level')).toBeTruthy();
  });

  it('says in words when a filter type has no fixed response', () => {
    render(
      <FilterView
        curve={{ main: null, morph: null, morphAmount: 0 }}
        freqs={CURVES.freqs}
        cutoff={undefined}
        label="f"
        testId="flt"
      />,
    );
    expect(screen.getByTestId('flt-nominal')).toBeTruthy();
  });

  it('shows the voices sounding, measured, and a dash while none is', async () => {
    await shown();
    expect(screen.getByTestId('wt-live-voices').textContent).toBe('—');
    const live: WavetableLive = {
      voices: 3,
      note: 60,
      positions: [0.5, null, null],
      envelopes: [0.8, null, null, null],
      lfos: Array.from({ length: 10 }, () => null),
      cutoffs: [null, null],
    };
    await act(async () => {
      publishLive('d1', live);
      await Promise.resolve();
    });
    expect(screen.getByTestId('wt-live-voices').textContent).toBe('3');
  });
});

describe('the dock', () => {
  function face(onAssign = vi.fn(), onPick = vi.fn()) {
    const state: FaceState = {
      track: 't1',
      device: 'd1',
      byId: new Map(PARAMS.map((param, index) => [param.id, { param, index }] as const)),
      onParam: vi.fn(),
      routes: new Map(),
      onDepth: vi.fn(),
      sources: new Map(CATALOGUE.sources.map((source) => [source.id, source] as const)),
      destinations: new Set(CATALOGUE.destinations),
    };
    render(
      <FaceProvider value={state}>
        <div data-wt-dest={String(at('filter1_cutoff'))} data-testid="target" />
        <ModDock sources={CATALOGUE.sources} onAssign={onAssign} onPick={onPick} />
      </FaceProvider>,
    );
    return { onAssign, onPick };
  }

  it('⛔ routes a source dragged onto a knob, at half depth', () => {
    const { onAssign } = face();
    const target = screen.getByTestId('target');
    // ⚠ jsdom lays nothing out: the point under the pointer is the knob, by hand.
    if (typeof document.elementFromPoint !== 'function') {
      Object.defineProperty(document, 'elementFromPoint', {
        value: () => null,
        configurable: true,
      });
    }
    const spy = vi.spyOn(document, 'elementFromPoint').mockReturnValue(target);
    const chip = screen.getByTestId('wt-source-8');
    fireEvent.pointerDown(chip, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerMove(chip, { clientX: 40, clientY: 40, pointerId: 1 });
    expect(useModDrag.getState().over).toBe(at('filter1_cutoff'));
    fireEvent.pointerUp(chip, { clientX: 40, clientY: 40, pointerId: 1 });
    expect(onAssign).toHaveBeenCalledWith(8, at('filter1_cutoff'));
    expect(useModDrag.getState().source).toBeNull();
    spy.mockRestore();
  });

  it('⛔ opens the matrix with a source pressed, not dragged', () => {
    const { onAssign, onPick } = face();
    fireEvent.click(screen.getByTestId('wt-source-1'));
    expect(onPick).toHaveBeenCalledWith(1);
    expect(onAssign).not.toHaveBeenCalled();
  });
});

describe('the matrix and the racks', () => {
  it('⛔ adds a routing from the matrix’s foot, and removes one', async () => {
    patch = patchWith({
      matrix: [
        {
          source: 1,
          destination: at('filter1_cutoff'),
          amount: 0.25,
          curve: 0,
          aux: 0,
          bipolar: false,
          unipolar: false,
          rectify: false,
          quantize: 0,
          rise: 0,
          fall: 0,
          auxCurve: 0,
          auxInvert: false,
          bypass: false,
          locked: false,
        },
      ],
    });
    await shown();
    await press(screen.getByTestId('wt-sections-motion'));
    await press(screen.getByTestId('wt-motion-pages-matrix'));
    expect(screen.getByTestId('wt-slot-1')).toBeTruthy();
    await press(screen.getByTestId('wt-slot-1-remove'));
    expect(callBackendResult).toHaveBeenCalledWith('wavetable_edit', {
      track: 't1',
      device: 'd1',
      edit: { op: 'removeSlot', index: 0 },
    });
  });

  it('⛔ shows each rack module as a card, switched and taken out by its own caps', async () => {
    patch = patchWith({
      racks: [
        [
          {
            kind: 'chorus',
            name: 'Wavelyne Chorus',
            known: true,
            unit: false,
            on: true,
            controls: [PARAMS[at('level')] as PanelParam],
            routes: [],
            bands: [],
          },
        ],
        [],
        [],
      ],
    });
    await shown();
    await press(screen.getByTestId('wt-sections-effects'));
    const card = screen.getByTestId('wt-card-master-1');
    expect(within(card).getByText('Wavelyne Chorus')).toBeTruthy();
    await press(screen.getByTestId('wt-card-master-1-on'));
    expect(callBackendResult).toHaveBeenCalledWith('wavetable_edit', {
      track: 't1',
      device: 'd1',
      edit: { op: 'moduleOn', at: { rack: 0, module: 0 }, on: false },
    });
    await press(screen.getByTestId('wt-card-master-1-remove'));
    expect(callBackendResult).toHaveBeenCalledWith('wavetable_edit', {
      track: 't1',
      device: 'd1',
      edit: { op: 'removeModule', at: { rack: 0, module: 0 } },
    });
  });
});

/** A matrix slot moving `destination` from `source` at `amount`. */
function slotOf(source: number, destination: number, amount: number) {
  return {
    source,
    destination,
    amount,
    curve: 0,
    aux: 0,
    bipolar: false,
    unipolar: false,
    rectify: false,
    quantize: 0,
    rise: 0,
    fall: 0,
    auxCurve: 0,
    auxInvert: false,
    bypass: false,
    locked: false,
  };
}

/** Real time passing, for the reads that wait a little (the shapes' 80 ms). */
async function wait(ms: number) {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, ms));
  });
}

/** A number typed into a field and kept. */
async function typeInto(field: HTMLElement, value: string) {
  await act(async () => {
    fireEvent.change(field, { target: { value } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await Promise.resolve();
  });
}

/** Answers the face's reads the default fixtures do not: the shapes, a sample, a spectrum. */
function answering(answers: {
  readonly curves?: CurvesView;
  readonly sample?: SampleView;
  readonly spectrum?: SpectrumView;
  readonly slices?: number[];
}) {
  vi.mocked(callBackend).mockImplementation((command: string) => {
    if (command === 'wavetable_patch') return Promise.resolve(patch as never);
    if (command === 'wavetable_catalogue') return Promise.resolve(CATALOGUE as never);
    if (command === 'device_samples') return Promise.resolve([] as never);
    if (command === 'wavetable_curves') return Promise.resolve(answers.curves as never);
    if (command === 'wavetable_sample') return Promise.resolve(answers.sample as never);
    if (command === 'wavetable_spectrum') return Promise.resolve(answers.spectrum as never);
    return Promise.resolve(undefined as never);
  });
  vi.mocked(callBackendResult).mockImplementation((command: string) =>
    Promise.resolve(
      command === 'wavetable_detect_slices'
        ? { value: (answers.slices ?? []) as never }
        : { value: patch as never },
    ),
  );
}

/** Every line the face asks the engine for, as \`CurvesView\`. */
const LINES: CurvesView = {
  envelopes: [],
  lfos: [],
  freqs: [],
  filters: [],
  msegs: Array.from({ length: 4 }, () => ({ points: [0, 1, 0.5, 0.5, 0], length: 0.72 })),
  trackers: Array.from({ length: 4 }, () => [0, 0.5, 1]),
  warpCurves: Array.from({ length: 6 }, () => [-1, -0.69, 0, 0.69, 1]),
};

describe('⛔ the multi-segment envelopes’ node editor (TASK-674)', () => {
  async function opened() {
    await shown();
    await press(screen.getByTestId('wt-sections-motion'));
    await press(screen.getByTestId('wt-motion-pages-msegs'));
  }

  it('draws its nodes from the patch and the engine’s own line; says the default plays', async () => {
    answering({ curves: LINES });
    await opened();
    await wait(120);
    expect(screen.getByTestId('wt-mseg1-default')).toBeTruthy();
    expect(screen.getAllByTestId(/^wt-mseg1-node-\d+$/)).toHaveLength(4);
    expect(screen.getByTestId('wt-mseg1-line').getAttribute('data-kind')).toBe('engine');
    // ⚠ Its loop is drawn while its loop mode is on (While Held by default).
    expect(screen.getByTestId('wt-mseg1-loop')).toBeTruthy();
  });

  it('⛔ adds, changes and removes a node from the keyboard, each one edit', async () => {
    await opened();
    await press(screen.getByTestId('wt-mseg1-add'));
    const grown = edits().at(-1) as { op: string; mseg: number; envelope: MsegDrawing };
    expect(grown.op).toBe('drawMseg');
    expect(grown.mseg).toBe(0);
    expect(grown.envelope.nodes).toHaveLength(5);
    await typeInto(screen.getByTestId('wt-mseg1-level'), '-50');
    const levelled = edits().at(-1) as { envelope: MsegDrawing };
    expect(levelled.envelope.nodes.some((node) => node.level === -0.5)).toBe(true);
    await press(screen.getByTestId('wt-mseg1-remove'));
    expect((edits().at(-1) as { envelope: MsegDrawing }).envelope.nodes).toHaveLength(4);
  });

  it('⛔ a press on the pad adds a node there — the whole gesture one edit', async () => {
    await opened();
    const pad = screen.getByTestId('wt-mseg1-pad');
    laidOut(pad);
    const before = edits().length;
    fireEvent.pointerDown(pad, { button: 0, clientX: 300, clientY: 20, pointerId: 1 });
    fireEvent.pointerMove(pad, { clientX: 310, clientY: 30, pointerId: 1 });
    fireEvent.pointerUp(pad, { clientX: 310, clientY: 30, pointerId: 1 });
    await settle();
    expect(edits().length - before).toBe(1);
    const drawn = edits().at(-1) as { envelope: MsegDrawing };
    expect(drawn.envelope.nodes).toHaveLength(5);
  });

  it('⛔ goes back to the default shape: the edit carries no drawing', async () => {
    patch = patchWith({
      msegs: Array.from({ length: 4 }, (_, n) => ({ drawing: MSEG, drawn: n === 0 })),
    });
    await opened();
    expect(screen.getByTestId('wt-mseg1-drawn')).toBeTruthy();
    await press(screen.getByTestId('wt-mseg1-reset'));
    expect(edits().at(-1)).toEqual({ op: 'drawMseg', mseg: 0 });
  });
});

describe('⛔ the trackers’ curves and the voice table (TASK-674)', () => {
  it('draws a tracker’s curve: a press adds a point, one edit; the engine’s line its data', async () => {
    answering({ curves: LINES });
    await shown();
    await press(screen.getByTestId('wt-sections-motion'));
    await press(screen.getByTestId('wt-motion-pages-trackers'));
    await wait(120);
    expect(screen.getByTestId('wt-tracker1-line').getAttribute('data-kind')).toBe('engine');
    expect(screen.getByTestId('wt-tracker1-clear')).toHaveProperty('disabled', true);
    const pad = screen.getByTestId('wt-tracker1-draw');
    laidOut(pad);
    fireEvent.pointerDown(pad, { button: 0, clientX: 240, clientY: 20, pointerId: 1 });
    fireEvent.pointerUp(pad, { clientX: 240, clientY: 20, pointerId: 1 });
    await settle();
    const drawn = edits().at(-1) as { op: string; tracker: number; points: unknown[] };
    expect(drawn.op).toBe('drawTracker');
    expect(drawn.tracker).toBe(0);
    expect(drawn.points).toHaveLength(3);
  });

  it('sets the voice table’s rows and steps a bar, each one edit', async () => {
    await shown();
    await press(screen.getByTestId('wt-sections-motion'));
    await press(screen.getByTestId('wt-motion-pages-variation'));
    await typeInto(screen.getByTestId('wt-voice-table-rows'), '4');
    expect(edits().at(-1)).toEqual({
      op: 'voiceTable',
      rows: Array.from({ length: 4 }, () => ({ a: 0, b: 0 })),
    });
    await act(async () => {
      fireEvent.keyDown(screen.getByTestId('wt-voice-table-b-2'), { key: 'ArrowUp' });
      await Promise.resolve();
    });
    const stepped = edits().at(-1) as { rows: { a: number; b: number }[] };
    expect(stepped.rows[1]?.b).toBeCloseTo(0.05);
  });
});

describe('⛔ a warp slot’s Curve Map, drawn (TASK-674)', () => {
  it('shows its pad only while the slot is Curve Map, and a drawing is one edit', async () => {
    answering({ curves: LINES });
    const view = await shown();
    expect(screen.queryByTestId('wt-osc1-curve1')).toBeNull();
    view.unmount();
    await shown(paramsWith({ osc1_warp1: 12 }));
    await wait(120);
    expect(screen.getByTestId('wt-osc1-curve1')).toBeTruthy();
    expect(screen.queryByTestId('wt-osc1-curve2')).toBeNull();
    expect(screen.getByTestId('wt-osc1-curve1-line').getAttribute('data-kind')).toBe('engine');
    const pad = screen.getByTestId('wt-osc1-curve1-draw');
    laidOut(pad);
    fireEvent.pointerDown(pad, { button: 0, clientX: 60, clientY: 150, pointerId: 1 });
    fireEvent.pointerUp(pad, { clientX: 60, clientY: 150, pointerId: 1 });
    await settle();
    const drawn = edits().at(-1) as {
      op: string;
      oscillator: number;
      slot: number;
      points: unknown[];
    };
    expect([drawn.op, drawn.oscillator, drawn.slot]).toEqual(['drawWarpCurve', 0, 0]);
    // ⚠ The fixed S-curve's five points it started from, and the one pressed.
    expect(drawn.points).toHaveLength(6);
  });
});

describe('⛔ a sample’s waveform and its slices (TASK-674)', () => {
  const SAMPLE: SampleView = {
    file: 'loop.wav',
    seconds: 2,
    columns: 4,
    peaks: [-0.5, 0.5, -1, 1, 0, 0, -0.25, 0.25],
    rms: [0.3, 0.6, 0, 0.15],
  };

  it('draws its waveform from its own peaks and its slices over it; nothing without a file', async () => {
    answering({ sample: SAMPLE });
    patch = patchWith({
      samples: patchWith().samples.map((held, at) =>
        at === 0 ? { ...held, slices: 2, sliceStarts: [0, 0.5] } : held,
      ),
    });
    const view = await shown(paramsWith({ osc1_kind: 1 }));
    expect(screen.getByTestId('wt-osc1-wave-picture')).toBeTruthy();
    // ⛔ TASK-679I: in depth: the band, its two lit edges and the engine's loudness inside it,
    // lit with the kit's core ink.
    const layers = screen.getByTestId('wt-osc1-wave-layers');
    expect(layers.querySelector('.plot-wave-peak')?.getAttribute('d')).toMatch(/^M.* Z$/);
    expect(layers.querySelectorAll('.plot-wave-edge')).toHaveLength(2);
    expect(layers.querySelector('.plot-wave-body')?.getAttribute('fill')).toMatch(/core\)$/);
    expect(screen.getAllByTestId(/^wt-osc1-wave-slice-\d+$/)).toHaveLength(2);
    view.unmount();
    answering({ sample: { file: '', seconds: 0, columns: 600, peaks: [], rms: [] } });
    await shown(paramsWith({ osc1_kind: 3 }));
    expect(screen.getByTestId('wt-osc1-wave-empty')).toBeTruthy();
    expect(screen.queryByTestId('wt-osc1-wave-picture')).toBeNull();
  });

  it('⛔ slices on a grid, at the transients and clears them — each one edit', async () => {
    answering({ sample: SAMPLE, slices: [0, 0.25, 0.75] });
    await shown(paramsWith({ osc1_kind: 1 }));
    await press(screen.getByTestId('wt-osc1-wave-grid'));
    expect(edits().at(-1)).toEqual({
      op: 'setSlices',
      oscillator: 0,
      slices: [0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875],
    });
    await press(screen.getByTestId('wt-osc1-wave-detect'));
    await settle();
    expect(callBackendResult).toHaveBeenCalledWith('wavetable_detect_slices', {
      track: 't1',
      device: 'd1',
      oscillator: 0,
      threshold: 0.5,
      gap: 0.05,
    });
    expect(edits().at(-1)).toEqual({ op: 'setSlices', oscillator: 0, slices: [0, 0.25, 0.75] });
  });

  it('⛔ drags the region’s start through the one door', async () => {
    answering({ sample: SAMPLE });
    const { onParam } = await shown(paramsWith({ osc1_kind: 1 }));
    const picture = screen.getByTestId('wt-osc1-wave-picture');
    laidOut(picture, 600, 120);
    fireEvent.pointerDown(picture, { button: 0, clientX: 2, clientY: 60, pointerId: 1 });
    fireEvent.pointerMove(picture, { clientX: 150, clientY: 60, pointerId: 1 });
    fireEvent.pointerUp(picture, { clientX: 150, clientY: 60, pointerId: 1 });
    expect(onParam).toHaveBeenCalledWith(at('osc1_sample_start'), 25);
  });

  it('⛔ drags a slice, one edit when the press lets go; Alt-press takes one out', async () => {
    answering({ sample: SAMPLE });
    patch = patchWith({
      samples: patchWith().samples.map((held, at) =>
        at === 0 ? { ...held, slices: 3, sliceStarts: [0, 0.25, 0.5] } : held,
      ),
    });
    await shown(paramsWith({ osc1_kind: 1 }));
    const picture = screen.getByTestId('wt-osc1-wave-picture');
    laidOut(picture, 600, 120);
    const before = edits().length;
    fireEvent.pointerDown(picture, { button: 0, clientX: 150, clientY: 60, pointerId: 1 });
    fireEvent.pointerMove(picture, { clientX: 200, clientY: 60, pointerId: 1 });
    fireEvent.pointerMove(picture, { clientX: 240, clientY: 60, pointerId: 1 });
    fireEvent.pointerUp(picture, { clientX: 240, clientY: 60, pointerId: 1 });
    await settle();
    expect(edits().length - before).toBe(1);
    expect(edits().at(-1)).toEqual({ op: 'setSlices', oscillator: 0, slices: [0, 0.4, 0.5] });
    fireEvent.pointerDown(picture, {
      button: 0,
      clientX: 300,
      clientY: 60,
      pointerId: 1,
      altKey: true,
    });
    await settle();
    expect(edits().at(-1)).toEqual({ op: 'setSlices', oscillator: 0, slices: [0, 0.4] });
  });
});

describe('⛔ a spectral mask over its spectrum (TASK-674)', () => {
  const SPECTRUM: SpectrumView = {
    source: 'sample',
    cutoff: 1_000,
    octaves: 10,
    db: [-60, -20, -6, -20, -60],
  };

  it('draws the spectrum it is given, and says when there is none to draw', async () => {
    answering({ spectrum: SPECTRUM });
    const view = await shown(paramsWith({ osc1_kind: 4 }));
    expect(screen.getByTestId('wt-osc1-mask-spectrum').getAttribute('data-source')).toBe('sample');
    // ⚠ The mask is heard only through the Drawn Mask filter: said while it is not.
    expect(screen.getByTestId('wt-osc1-mask-unheard')).toBeTruthy();
    view.unmount();
    answering({ spectrum: { ...SPECTRUM, source: 'none', db: [] } });
    await shown(paramsWith({ osc1_kind: 4, osc1_spectral_filter: 9 }));
    expect(screen.getByTestId('wt-osc1-mask-no-spectrum')).toBeTruthy();
    expect(screen.queryByTestId('wt-osc1-mask-spectrum')).toBeNull();
    expect(screen.queryByTestId('wt-osc1-mask-unheard')).toBeNull();
  });

  it('⛔ paints the mask in one edit; flat and off are one edit each', async () => {
    answering({ spectrum: SPECTRUM });
    patch = patchWith({ masks: [Array.from({ length: 64 }, () => 128), null, null] });
    await shown(paramsWith({ osc1_kind: 4 }));
    const pad = screen.getByTestId('wt-osc1-mask-pad');
    laidOut(pad, 512, 140);
    const before = edits().length;
    fireEvent.pointerDown(pad, { button: 0, clientX: 0, clientY: 140, pointerId: 1 });
    fireEvent.pointerMove(pad, { clientX: 512, clientY: 140, pointerId: 1 });
    fireEvent.pointerUp(pad, { clientX: 512, clientY: 140, pointerId: 1 });
    await settle();
    expect(edits().length - before).toBe(1);
    expect(edits().at(-1)).toEqual({
      op: 'spectralMask',
      oscillator: 0,
      mask: Array.from({ length: 64 }, () => 0),
    });
    await press(screen.getByTestId('wt-osc1-mask-flat'));
    expect(edits().at(-1)).toEqual({
      op: 'spectralMask',
      oscillator: 0,
      mask: Array.from({ length: 64 }, () => 255),
    });
    await press(screen.getByTestId('wt-osc1-mask-off'));
    expect(edits().at(-1)).toEqual({ op: 'spectralMask', oscillator: 0 });
  });
});

describe('⛔ a rack module’s routes (TASK-674)', () => {
  const card = (routes: { control: number; source: number; amount: number }[]) =>
    patchWith({
      racks: [
        [
          {
            kind: 'chorus',
            name: 'Wavelyne Chorus',
            known: true,
            unit: false,
            on: true,
            controls: [PARAMS[at('level')] as PanelParam],
            routes,
            bands: [],
          },
        ],
        [],
        [],
      ],
    });

  it('adds a route, sets its depth and takes it out — each one edit', async () => {
    patch = card([]);
    const view = await shown();
    await press(screen.getByTestId('wt-sections-effects'));
    await press(screen.getByTestId('wt-card-master-1-routes-toggle'));
    await press(screen.getByTestId('wt-card-master-1-route-add'));
    expect(edits().at(-1)).toEqual({
      op: 'moduleRoutes',
      at: { rack: 0, module: 0 },
      routes: [{ control: 0, source: 0, amount: 0.5 }],
    });
    view.unmount();
    patch = card([{ control: 0, source: 0, amount: 0.5 }]);
    await shown();
    await press(screen.getByTestId('wt-sections-effects'));
    await press(screen.getByTestId('wt-card-master-1-routes-toggle'));
    await typeInto(screen.getByTestId('wt-card-master-1-route-1-depth'), '-25');
    expect(edits().at(-1)).toEqual({
      op: 'moduleRoutes',
      at: { rack: 0, module: 0 },
      routes: [{ control: 0, source: 0, amount: -0.25 }],
    });
    await press(screen.getByTestId('wt-card-master-1-route-1-remove'));
    expect(edits().at(-1)).toEqual({ op: 'moduleRoutes', at: { rack: 0, module: 0 }, routes: [] });
  });
});

describe('⛔ the modulation ring, dragged (TASK-674)', () => {
  it('sets its routing’s depth in one edit when the press lets go; the arrows step it', async () => {
    patch = patchWith({ matrix: [slotOf(8, at('osc1_position'), 0.5)] });
    await shown();
    const tick = screen.getByTestId(`wt-ring-${String(at('osc1_position'))}-0`);
    expect(tick.getAttribute('role')).toBe('slider');
    expect(tick.getAttribute('aria-valuenow')).toBe('50');
    const before = edits().length;
    fireEvent.pointerDown(tick, { button: 0, clientX: 100, pointerId: 1 });
    fireEvent.pointerMove(tick, { clientX: 105, pointerId: 1 });
    fireEvent.pointerMove(tick, { clientX: 110, pointerId: 1 });
    expect(tick.getAttribute('aria-valuenow')).toBe('75');
    fireEvent.pointerUp(tick, { clientX: 110, pointerId: 1 });
    await settle();
    expect(edits().length - before).toBe(1);
    expect(edits().at(-1)).toEqual({
      op: 'setSlot',
      index: 0,
      slot: slotOf(8, at('osc1_position'), 0.75),
    });
    await act(async () => {
      fireEvent.keyDown(tick, { key: 'ArrowLeft' });
      await Promise.resolve();
    });
    const stepped = edits().at(-1) as { slot: { amount: number } };
    expect(stepped.slot.amount).toBeCloseTo(0.45);
  });
});

describe('⛔ the clip’s note lengths and velocities (TASK-674)', () => {
  it('draws a note at the length chosen', async () => {
    await shown();
    await press(screen.getByTestId('wt-sections-sequence'));
    await press(screen.getByTestId('wt-clip-draw-length-4'));
    await press(screen.getByTestId('wt-clip-cell-60-1'));
    expect(edits().at(-1)).toEqual({
      op: 'setClip',
      clip: 0,
      length: 384,
      notes: [{ start: 0, length: 96, pitch: 60, velocity: 100 }],
    });
  });

  it('holds a note through its cells; Shift and the arrows lengthen it; its velocity steps', async () => {
    patch = patchWith({
      clips: Array.from({ length: 12 }, () => ({
        length: 384,
        notes: [{ start: 0, length: 48, pitch: 60, velocity: 100 }],
      })),
    });
    await shown();
    await press(screen.getByTestId('wt-sections-sequence'));
    expect(screen.getByTestId('wt-clip-cell-60-1').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('wt-clip-cell-60-2').getAttribute('data-held')).toBe('true');
    expect(screen.getByTestId('wt-clip-cell-60-3').getAttribute('aria-pressed')).toBe('false');
    await act(async () => {
      fireEvent.keyDown(screen.getByTestId('wt-clip-cell-60-1'), {
        key: 'ArrowRight',
        shiftKey: true,
      });
      await Promise.resolve();
    });
    expect(edits().at(-1)).toEqual({
      op: 'setClip',
      clip: 0,
      length: 384,
      notes: [{ start: 0, length: 72, pitch: 60, velocity: 100 }],
    });
    await act(async () => {
      fireEvent.keyDown(screen.getByTestId('wt-clip-velocity-1'), { key: 'ArrowUp' });
      await Promise.resolve();
    });
    expect(edits().at(-1)).toEqual({
      op: 'setClip',
      clip: 0,
      length: 384,
      notes: [{ start: 0, length: 48, pitch: 60, velocity: 101 }],
    });
  });

  it('⛔ a note’s first cell dragged sideways sets its length — one edit, and no toggle after', async () => {
    patch = patchWith({
      clips: Array.from({ length: 12 }, () => ({
        length: 384,
        notes: [{ start: 0, length: 24, pitch: 60, velocity: 100 }],
      })),
    });
    await shown();
    await press(screen.getByTestId('wt-sections-sequence'));
    const first = screen.getByTestId('wt-clip-cell-60-1');
    // ⚠ jsdom lays nothing out: the cell under the pointer is the fourth, by hand.
    if (typeof document.elementFromPoint !== 'function') {
      Object.defineProperty(document, 'elementFromPoint', {
        value: () => null,
        configurable: true,
      });
    }
    const spy = vi
      .spyOn(document, 'elementFromPoint')
      .mockReturnValue(screen.getByTestId('wt-clip-cell-60-4'));
    const before = edits().length;
    fireEvent.pointerDown(first, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerMove(first, { clientX: 60, clientY: 0, pointerId: 1 });
    expect(screen.getByTestId('wt-clip-cell-60-3').getAttribute('data-held')).toBe('true');
    fireEvent.pointerUp(first, { clientX: 60, clientY: 0, pointerId: 1 });
    await act(async () => {
      fireEvent.click(first);
      await Promise.resolve();
    });
    expect(edits().length - before).toBe(1);
    expect(edits().at(-1)).toEqual({
      op: 'setClip',
      clip: 0,
      length: 384,
      notes: [{ start: 0, length: 96, pitch: 60, velocity: 100 }],
    });
    spy.mockRestore();
  });
});

/**
 * ⚠ axe over the whole face takes seconds: 5–6 s on half the CPU beside a cargo build, past
 * vitest's 5 s default (the M12–M14 gates' run). The work is the audit's, not a hang.
 */
const AXE_TIMEOUT_MS = 30_000;

describe.each(['dark', 'light'] as const)('⛔ axe over the face — %s theme', (theme) => {
  afterEach(() => {
    delete document.documentElement.dataset.theme;
  });

  it('finds nothing in any section', { timeout: AXE_TIMEOUT_MS }, async () => {
    document.documentElement.dataset.theme = theme;
    patch = patchWith({
      racks: [
        [
          {
            kind: 'rack.shifter',
            name: 'Frequency Shifter',
            known: true,
            unit: true,
            on: true,
            controls: [PARAMS[at('level')] as PanelParam],
            routes: [],
            bands: [],
          },
        ],
        [],
        [],
      ],
    });
    await shown();
    const found: string[] = [];
    for (const section of [
      'sources',
      'shape',
      'motion',
      'sequence',
      'tuning',
      'effects',
      'global',
    ]) {
      await press(screen.getByTestId(`wt-sections-${section}`));
      if (section === 'motion') {
        await press(screen.getByTestId('wt-motion-pages-matrix'));
      }
      found.push(
        ...(await violations(screen.getByTestId('face-wavetable'))).map((v) => `${section}: ${v}`),
      );
    }
    expect(found).toEqual([]);
  });

  it(
    '⛔ finds nothing in the second half’s editors (TASK-674)',
    { timeout: AXE_TIMEOUT_MS },
    async () => {
      document.documentElement.dataset.theme = theme;
      answering({
        curves: LINES,
        sample: {
          file: 'loop.wav',
          seconds: 2,
          columns: 4,
          peaks: [-0.5, 0.5, -1, 1, 0, 0, -0.25, 0.25],
          rms: [0.3, 0.6, 0, 0.15],
        },
        spectrum: { source: 'table', cutoff: 1_000, octaves: 10, db: [-60, -20, -6, -20, -60] },
      });
      patch = patchWith({
        matrix: [slotOf(8, at('osc1_position'), -0.5)],
        voiceTable: [
          { a: 0.5, b: -0.5 },
          { a: -1, b: 1 },
        ],
        clips: Array.from({ length: 12 }, () => ({
          length: 384,
          notes: [{ start: 0, length: 72, pitch: 60, velocity: 90 }],
        })),
        samples: patchWith().samples.map((held) => ({ ...held, slices: 2, sliceStarts: [0, 0.5] })),
        racks: [
          [
            {
              kind: 'chorus',
              name: 'Wavelyne Chorus',
              known: true,
              unit: false,
              on: true,
              controls: [PARAMS[at('level')] as PanelParam],
              routes: [{ control: 0, source: 0, amount: 0.5 }],
              bands: [],
            },
          ],
          [],
          [],
        ],
      });
      const found: string[] = [];
      const check = async (where: string) => {
        found.push(
          ...(await violations(screen.getByTestId('face-wavetable'))).map((v) => `${where}: ${v}`),
        );
      };
      // A sample oscillator (its waveform), a spectral one (its mask), a Curve Map, the ring.
      const view = await shown(paramsWith({ osc1_kind: 1, osc1_warp1: 12, osc2_kind: 4 }));
      await wait(120);
      await check('sample, curve map and ring');
      await press(
        within(screen.getByTestId('wt-sources-which')).getAllByRole('radio')[1] as HTMLElement,
      );
      await check('spectral mask');
      await press(screen.getByTestId('wt-sections-motion'));
      for (const page of ['msegs', 'trackers', 'variation']) {
        await press(screen.getByTestId(`wt-motion-pages-${page}`));
        await check(page);
      }
      await press(screen.getByTestId('wt-sections-sequence'));
      await check('clip lengths and velocities');
      await press(screen.getByTestId('wt-sections-effects'));
      await press(screen.getByTestId('wt-card-master-1-routes-toggle'));
      await check('routes');
      view.unmount();
      expect(found).toEqual([]);
    },
  );
});
