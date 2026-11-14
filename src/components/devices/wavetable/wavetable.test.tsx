/**
 * ⛔⛔ **WAVELYNE WAVETABLE'S FACE** — TASK-674: every one of its controls reachable and turned
 * through the one door (`onParam`); every picture drawn from the data it is given and nothing
 * without it (the table, the envelopes, the LFOs, the filters, the newest voice); a source
 * dragged from the dock onto a knob routed there; the matrix as a table; the racks as cards.
 */
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { CurvesView } from '../../../bindings/CurvesView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { PatchView } from '../../../bindings/PatchView';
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
    ...change,
  };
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

  it('⛔⛔ draws every one of its controls somewhere, each reachable', async () => {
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
        }
      }
      view.unmount();
    }
    const missing = PARAMS.map((param) => param.id).filter((id) => !seen.has(id));
    expect(missing).toEqual([]);
  });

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

describe.each(['dark', 'light'] as const)('⛔ axe over the face — %s theme', (theme) => {
  afterEach(() => {
    delete document.documentElement.dataset.theme;
  });

  it('finds nothing in any section', async () => {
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
});
