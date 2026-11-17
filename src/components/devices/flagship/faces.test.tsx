/**
 * ⛔⛔ **PHASE M13'S SIX FACES** — TASK-654: Wavelyne Tape, Clipper, Chorus, Phaser, Flanger and
 * Filter. Each draws its head, its main controls and every other control behind its tabs (every
 * one reachable); a knob, a switch, a choice and a hardware key each reach the device through the
 * one door (`onParam`); each live figure draws from the readings it is given and nothing without
 * them; a rail follows what the device is doing; the Phaser's and the Filter's modulation block is
 * written whole, one undo step a gesture, and written again on the block a *moved* answer reads;
 * and no inline cursor anywhere.
 *
 * ⚠ The controls are the registry's own (`crates/wavelyne-dsp/src/registry.rs`), read here.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { ComponentType } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { PanelParam } from '../../../bindings/PanelParam';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { resetFaces } from '../../../state/faces';
import { violations } from '../../../test/axe';
import { panelParam } from '../../../test/devices';

import { idsOf, type FaceLayout } from './layout';
import {
  CHORUS_LAYOUT,
  CLIPPER_LAYOUT,
  FILTER_LAYOUT,
  FLANGER_LAYOUT,
  PHASER_LAYOUT,
  TAPE_LAYOUT,
} from './layouts';
import { FLAGSHIP_FACES, type FlagshipFaceProps } from './index';
import { READ_EVERY_MS } from './useDeviceReadings';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  // ⚠ No engine: the faces' poll reads nothing, and the readings come from the mock alone.
  hasBackend: vi.fn(() => false),
}));

const REGISTRY = readFileSync(
  join(__dirname, '..', '..', '..', '..', 'crates', 'wavelyne-dsp', 'src', 'registry.rs'),
  'utf8',
);

/** ⚠ The lists a choice names rather than spells — each as long as the registry's. */
const NAMED: Readonly<Record<string, readonly string[]>> = {
  SYNC_DIVISIONS: ['Free', '1/1', '1/2', '1/4', '1/8', '1/16'],
  PHASER_STYLES: ['Custom', ...Array.from({ length: 69 }, (_, at) => `Style ${String(at + 1)}`)],
  LFO_RANGES: ['x1', 'x10'],
  NAMES: [],
};

/** A choice list named by a path (`crate::devices::motion::Source::NAMES`), as long as its own. */
function namedList(path: string): readonly string[] {
  const last = path.split('::').slice(-2).join('::');
  const lists: Readonly<Record<string, readonly string[]>> = {
    'Source::NAMES': [
      'LFO',
      'Rhythm',
      'Envelope',
      'Random',
      'Trigger Step',
      'ADSR',
      'Steps',
      'MIDI',
      'Drawn',
    ],
    'Wave::NAMES': ['Sine', 'Triangle', 'Ramp', 'Square'],
    'TriggerFrom::NAMES': ['Input', 'MIDI', 'Both'],
    'MidiValue::NAMES': ['Velocity', 'Note', 'Bend', 'Mod Wheel', 'Pressure', 'Controller'],
    'motion::GRID_NAMES': ['1/4', '1/8', '1/16', '1/32', '1/8T', '1/16T'],
    'Character::NAMES': ['Off', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven'],
    'resonant_lists::ROUTINGS': ['Series', 'Parallel', 'Series Pairs', 'Parallel Pairs'],
    'resonant_lists::SPLITS': ['Stereo', 'Left/Right', 'Mid/Side'],
    'resonant_lists::STYLES': Array.from({ length: 11 }, (_, at) => `Style ${String(at)}`),
    'resonant_lists::SHAPES': Array.from({ length: 8 }, (_, at) => `Shape ${String(at)}`),
    'resonant_lists::SLOPES': ['6', '12', '18', '24', '36', '48'],
    'resonant_lists::FILTER1_STYLES': Array.from({ length: 9 }, (_, at) => `Style ${String(at)}`),
    'resonant_lists::FILTER1_SHAPES': ['Mode', 'Bell', 'Low Shelf', 'High Shelf', 'All Pass'],
    'resonant_lists::FILTER1_SLOPES': ['Slope', '6 dB/oct', '36 dB/oct', '48 dB/oct'],
  };
  return lists[last] ?? NAMED[path] ?? [];
}

/** ⛔ Every control of a registry list, as the panel holds it (each at its default). */
function paramsOf(chunk: string, n?: number): PanelParam[] {
  return chunk
    .split('ParamSpec::')
    .slice(1)
    .map((entry) => {
      const field = /concat!\("filter", \$n, "_([a-z_]+)"\)/.exec(entry)?.[1];
      const id =
        n !== undefined && field !== undefined
          ? `filter${String(n)}_${field}`
          : (/^\w+\(\s*"([a-z0-9_]+)"/.exec(entry)?.[1] ?? '');
      if (entry.startsWith('choice')) {
        const inline = /&\[([^\]]*)\]/.exec(entry);
        const choices =
          inline !== null
            ? [...(inline[1] ?? '').matchAll(/"([^"]*)"/g)].map((match) => match[1] ?? '')
            : [...namedList(/,\s*([A-Za-z_:]+),\s*-?[\d.]+,?\s*\)/.exec(entry)?.[1] ?? '')];
        const value = Number(
          /,\s*(-?[\d.]+),?\s*\)\s*,?\s*$/m.exec(entry.split(')')[0] + ')')?.[1] ?? 0,
        );
        return panelParam(id, Number.isFinite(value) ? value : 0, choices, {
          max: Math.max(1, choices.length - 1),
          taper: 'stepped',
        });
      }
      const range = /Unit::\w+,\s*(-?[\d_.]+),\s*(-?[\d_.]+),\s*(-?[\d_.]+),\s*Taper::(\w+)/.exec(
        entry,
      );
      const number = (at: number) => Number((range?.[at] ?? '0').replaceAll('_', ''));
      return panelParam(id, number(3), [], {
        min: number(1),
        max: number(2),
        taper: (range?.[4] ?? 'Linear').toLowerCase(),
        travel: 0.5,
      });
    })
    .filter((param) => param.id !== '');
}

/** A `const <name> … = [ … ];` list's text. */
function listOf(name: string): string {
  const start = REGISTRY.search(new RegExp(`const ${name}\\b[^=]*=\\s*(?:&)?\\[`));
  return REGISTRY.slice(start, REGISTRY.indexOf('\n];', start));
}

function filterParams(): PanelParam[] {
  const macro = REGISTRY.slice(REGISTRY.indexOf('macro_rules! filter_block'));
  const block = macro.slice(0, macro.indexOf('\n}'));
  return [
    ...paramsOf(listOf('FILTER_OWN')),
    ...([2, 3, 4] as const).flatMap((n) => paramsOf(block, n)),
  ];
}

const DEVICES: Readonly<Record<string, readonly [FaceLayout, () => PanelParam[]]>> = {
  tape: [TAPE_LAYOUT, () => paramsOf(listOf('TAPE_PARAMS'))],
  clipper: [CLIPPER_LAYOUT, () => paramsOf(listOf('CLIPPER_PARAMS'))],
  chorus: [CHORUS_LAYOUT, () => paramsOf(listOf('CHORUS_PARAMS'))],
  flanger: [FLANGER_LAYOUT, () => paramsOf(listOf('FLANGER_PARAMS'))],
  phaser: [PHASER_LAYOUT, () => paramsOf(listOf('PHASER_PARAMS'))],
  filter: [FILTER_LAYOUT, filterParams],
};

/** The controls of `type`, some set: `{ id: value }`. */
function paramsFor(type: string, set: Readonly<Record<string, number>> = {}): PanelParam[] {
  const [, read] = DEVICES[type] ?? [];
  return (read?.() ?? []).map((param) =>
    set[param.id] === undefined ? param : { ...param, value: set[param.id] ?? param.value },
  );
}

function show(type: string, params: PanelParam[], onParam = vi.fn()) {
  const Face = FLAGSHIP_FACES[type] as ComponentType<FlagshipFaceProps>;
  const view = render(<Face track="t1" device={`${type}-1`} params={params} onParam={onParam} />);
  return { ...view, onParam, Face };
}

/** Every control drawn now, by id. ⚠ A control's id has no hyphen; its parts' test ids do. */
function drawnIds(type: string): string[] {
  const prefix = `${type}-param-`;
  return [...document.querySelectorAll<HTMLElement>(`[data-testid^="${prefix}"]`)]
    .map((element) => (element.dataset.testid ?? '').slice(prefix.length))
    .filter((id) => !id.includes('-'));
}

let readings: number[] | null = null;
let block: Record<string, unknown> = {};

beforeEach(() => {
  readings = null;
  block = {};
  vi.mocked(callBackend).mockImplementation((command: string) => {
    if (command === 'device_readings') return Promise.resolve((readings ?? undefined) as never);
    if (command === 'motion_block_get') return Promise.resolve(block as never);
    return Promise.resolve(undefined as never);
  });
  vi.mocked(callBackendResult).mockImplementation(() =>
    Promise.resolve({ value: { seam: undefined, panel: null } as never }),
  );
});

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
  resetFaces();
});

/** Lets the face's first reads land. */
async function settled() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('⛔ every face draws every control, reachable through its tabs', () => {
  for (const type of Object.keys(DEVICES)) {
    it(type, async () => {
      const [layout] = DEVICES[type] ?? [];
      const params = paramsFor(type);
      show(type, params);
      await settled();
      expect(screen.getByTestId(`face-${type}`)).toBeTruthy();
      expect(screen.getByTestId(`${type}-main`)).toBeTruthy();
      const seen = new Set(drawnIds(type));
      for (const rail of layout?.rails ?? []) {
        for (const tab of rail.tabs) {
          fireEvent.click(screen.getByTestId(`${type}-tabs-${rail.key}-${tab.key}`));
          for (const id of drawnIds(type)) seen.add(id);
        }
      }
      expect([...seen].sort()).toEqual(params.map((param) => param.id).sort());
      expect(idsOf(layout as FaceLayout)).toHaveLength(params.length);
      // ⛔ The fleet cursor: no control asks for a cursor inline.
      const inline = [...document.querySelectorAll<HTMLElement>('[style]')].filter(
        (element) => element.style.cursor !== '',
      );
      expect(inline).toEqual([]);
    });
  }
});

describe('⛔ each control turns the device through the one door', () => {
  it('a main knob: its own units, at its own index', () => {
    const params = paramsFor('tape');
    const { onParam } = show('tape', params);
    fireEvent.keyDown(screen.getByTestId('tape-param-input'), { key: 'ArrowUp' });
    const at = params.findIndex((param) => param.id === 'input');
    expect(onParam).toHaveBeenCalledTimes(1);
    expect(onParam.mock.calls[0]?.[0]).toBe(at);
    // ⚠ Half way along −12 … 18 dB, a hundredth of the travel up: 3.3 dB.
    expect(onParam.mock.calls[0]?.[1]).toBeCloseTo(3.3, 6);
  });

  it('a switch, a segmented choice and a dropdown', () => {
    const params = paramsFor('clipper');
    const { onParam } = show('clipper', params);
    const index = (id: string) => params.findIndex((param) => param.id === id);
    fireEvent.click(screen.getByTestId('clipper-param-delta'));
    expect(onParam).toHaveBeenLastCalledWith(index('delta'), 1);
    fireEvent.click(screen.getByTestId('clipper-param-mode-2'));
    expect(onParam).toHaveBeenLastCalledWith(index('mode'), 2);
    fireEvent.click(screen.getByTestId('clipper-param-knee-3'));
    expect(onParam).toHaveBeenLastCalledWith(index('knee'), 3);
  });

  it('the tape stop is the hardware set’s toggle key, lit while stopped', () => {
    const params = paramsFor('tape');
    const { onParam, rerender, Face } = show('tape', params);
    const key = screen.getByTestId('tape-param-transport');
    expect(key.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(key);
    const at = params.findIndex((param) => param.id === 'transport');
    expect(onParam).toHaveBeenLastCalledWith(at, 1);
    const stopped = paramsFor('tape', { transport: 1 });
    rerender(<Face track="t1" device="tape-1" params={stopped} onParam={onParam} />);
    expect(screen.getByTestId('tape-param-transport').getAttribute('aria-pressed')).toBe('true');
  });

  it('a seed is typed', () => {
    const params = paramsFor('flanger');
    const { onParam } = show('flanger', params);
    const field = screen.getByTestId('flanger-param-seed');
    fireEvent.change(field, { target: { value: '42' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onParam).toHaveBeenLastCalledWith(
      params.findIndex((param) => param.id === 'seed'),
      42,
    );
  });
});

describe('⛔ a rail follows what the device does; a section says whether it is heard', () => {
  it('Chorus: the tab follows the Mode, the ensemble’s four are hardware keys', () => {
    const { onParam, rerender, Face } = show('chorus', paramsFor('chorus', { mode: 1 }));
    expect(
      screen.getByTestId('chorus-tabs-chorusDetail-doubler').getAttribute('aria-selected'),
    ).toBe('true');
    const ensemble = paramsFor('chorus', { mode: 2 });
    rerender(<Face track="t1" device="chorus-1" params={ensemble} onParam={onParam} />);
    expect(
      screen.getByTestId('chorus-tabs-chorusDetail-ensemble').getAttribute('aria-selected'),
    ).toBe('true');
    expect(screen.getByTestId('chorus-heard-ensemble').dataset.state).toBe('on');
    const key = screen.getByTestId('chorus-param-ensemble_2');
    expect(key.className).toBe('wavelyne-hard-toggle');
    fireEvent.click(key);
    expect(onParam).toHaveBeenLastCalledWith(
      ensemble.findIndex((param) => param.id === 'ensemble_2'),
      1,
    );
  });

  it('Clipper: the Mode lights its own part, and only Slam shows its reduction', () => {
    const { rerender, Face, onParam } = show('clipper', paramsFor('clipper', { mode: 0 }));
    expect(screen.getByTestId('clipper-heard-clipShape').dataset.state).toBe('on');
    expect(screen.getByTestId('clipper-heard-slam').dataset.state).toBe('off');
    expect(screen.queryByTestId('clipper-reduction')).toBeNull();
    rerender(
      <Face
        track="t1"
        device="clipper-1"
        params={paramsFor('clipper', { mode: 2 })}
        onParam={onParam}
      />,
    );
    expect(screen.getByTestId('clipper-heard-slam').dataset.state).toBe('on');
    expect(screen.getByTestId('clipper-reduction')).toBeTruthy();
  });

  it('Phaser: the modulation rail follows the source', () => {
    show('phaser', paramsFor('phaser', { mod_source: 7 }));
    expect(screen.getByTestId('phaser-tabs-modulation-midi').getAttribute('aria-selected')).toBe(
      'true',
    );
  });

  it('Filter: a later filter is lit while the count puts it in the chain', () => {
    const { rerender, Face, onParam } = show('filter', paramsFor('filter', { filter_count: 0 }));
    fireEvent.click(screen.getByTestId('filter-tabs-filters-filter3'));
    expect(screen.getByTestId('filter-heard-filterTone').dataset.state).toBe('off');
    rerender(
      <Face
        track="t1"
        device="filter-1"
        params={paramsFor('filter', { filter_count: 2 })}
        onParam={onParam}
      />,
    );
    expect(screen.getByTestId('filter-heard-filterTone').dataset.state).toBe('on');
  });
});

describe('⛔ a live figure draws from its readings, and nothing without them', () => {
  it('Tape: nothing until the engine answers — never a resting level', async () => {
    show('tape', paramsFor('tape'));
    await settled();
    expect(screen.getByTestId('tape-in-value').textContent).toBe('—');
    expect(screen.queryByTestId('tape-in-fill')).toBeNull();
    expect(screen.queryByTestId('tape-circuits-lamp')).toBeNull();
  });

  it('Tape: its levels, its tape and circuits against their knees, its reels', async () => {
    vi.useFakeTimers();
    readings = [-12, -6, 3, -2, 1, 0, 0, 0];
    show('tape', paramsFor('tape'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(READ_EVERY_MS);
    });
    expect(screen.getByTestId('tape-in-value').textContent).toBe('-12.0 dB');
    expect(screen.getByTestId('tape-out-value').textContent).toBe('-6.0 dB');
    expect(screen.getByTestId('tape-in-fill').getAttribute('data-share')).toBe('0.800');
    expect(screen.getByTestId('tape-circuits-lamp').dataset.state).toBe('warn');
    expect(screen.getByTestId('tape-reels').dataset.state).toBe('on');
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('device_readings', { device: 'tape-1' });
  });

  it('Phaser: the sweep where the device says it is, the source and the follower', async () => {
    vi.useFakeTimers();
    readings = [0.5, -3, 1000, 0.1, 0, 0, 0, 0];
    show('phaser', paramsFor('phaser'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(READ_EVERY_MS);
    });
    expect(screen.getByTestId('phaser-sweep-value').textContent).toBe('1.00 kHz');
    // ⚠ On the shared log axis, 20 Hz–20 kHz: log(50) / log(1000) of the way.
    expect(screen.getByTestId('phaser-sweep-needle').style.left).toBe('56.6%');
    expect(screen.getByTestId('phaser-modulation-value').textContent).toBe('+0.50');
    expect(screen.getByTestId('phaser-follower-value').textContent).toBe('-20.0 dB');
  });

  it('Clipper: the change the curve makes, signed', async () => {
    vi.useFakeTimers();
    readings = [-4, -1, 0, 2.5, 0, 0, 0, 0];
    show('clipper', paramsFor('clipper'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(READ_EVERY_MS);
    });
    expect(screen.getByTestId('clipper-change-value').textContent).toBe('+2.5 dB');
    expect(screen.getByTestId('clipper-drive-value').textContent).toBe('-4.0 dB');
  });
});

describe('⛔ the modulation block: one undo step a gesture, built on the block it read', () => {
  it('a step moved from the keys writes all sixteen, on the block read', async () => {
    show('phaser', paramsFor('phaser', { mod_source: 6, steps: 8 }));
    await settled();
    const steps = screen.getByTestId('phaser-steps');
    expect(within(steps).getAllByRole('slider')).toHaveLength(8);
    fireEvent.keyDown(screen.getByTestId('phaser-steps-0'), { key: 'ArrowUp' });
    await settled();
    const [command, args] = vi.mocked(callBackendResult).mock.calls[0] ?? [];
    expect(command).toBe('motion_block_set');
    const sent = args as { basedOn: unknown; block: { steps: { value: number }[] } };
    expect(sent.basedOn).toEqual({});
    expect(sent.block.steps).toHaveLength(16);
    expect(sent.block.steps[0]?.value).toBeCloseTo(-0.95, 9);
    expect(sent.block.steps[1]?.value).toBeCloseTo(-0.75, 9);
  });

  it('a pattern cell switched, and written again on the block a moved answer reads', async () => {
    show('filter', paramsFor('filter', { mod_source: 1, grid: 1, bars: 1 }));
    await settled();
    const cells = within(screen.getByTestId('filter-pattern')).getAllByRole('button');
    expect(cells).toHaveLength(8);
    expect(cells.every((cell) => cell.getAttribute('aria-pressed') === 'true')).toBe(true);
    vi.mocked(callBackendResult)
      .mockResolvedValueOnce({ value: { moved: true } })
      .mockResolvedValueOnce({ value: { seam: undefined, panel: null } });
    block = { pattern: [true, false] };
    fireEvent.click(screen.getByTestId('filter-pattern-2'));
    await settled();
    await settled();
    const calls = vi.mocked(callBackendResult).mock.calls;
    expect(calls).toHaveLength(2);
    const first = calls[0]?.[1] as { basedOn: unknown; block: { pattern: boolean[] } };
    expect(first.basedOn).toEqual({});
    expect(first.block.pattern).toEqual([true, true, false, true, true, true, true, true]);
    const second = calls[1]?.[1] as { basedOn: unknown; block: { pattern: boolean[] } };
    expect(second.basedOn).toEqual({ pattern: [true, false] });
    expect(second.block.pattern).toEqual([true, false, false, false, true, false, true, false]);
  });

  it('a drawn cycle: undrawn is the sine, dashed; Add point starts it as five points', async () => {
    show('filter', paramsFor('filter', { mod_source: 8 }));
    await settled();
    expect(screen.getByTestId('filter-drawn-curve').getAttribute('data-undrawn')).toBe('true');
    fireEvent.click(screen.getByTestId('filter-drawn-add'));
    await settled();
    const sent = vi.mocked(callBackendResult).mock.calls[0]?.[1] as {
      block: { drawn: { x: number }[] };
    };
    expect(sent.block.drawn).toHaveLength(5);
  });

  it('a pattern is time: its arrows run left to right in Arabic too', async () => {
    document.documentElement.dir = 'rtl';
    try {
      show('filter', paramsFor('filter', { mod_source: 1, grid: 1, bars: 1 }));
      await settled();
      const first = screen.getByTestId('filter-pattern-0');
      first.focus();
      fireEvent.keyDown(first, { key: 'ArrowRight' });
      expect(document.activeElement).toBe(screen.getByTestId('filter-pattern-1'));
      fireEvent.keyDown(document.activeElement as Element, { key: 'ArrowDown' });
      expect(document.activeElement).toBe(screen.getByTestId('filter-pattern-7'));
    } finally {
      document.documentElement.dir = '';
    }
  });

  it('nothing is drawn before the block is read', () => {
    vi.mocked(callBackend).mockImplementation(() => new Promise(() => undefined));
    show('phaser', paramsFor('phaser', { mod_source: 6 }));
    expect(screen.queryByTestId('phaser-steps')).toBeNull();
  });
});

describe.each(['dark', 'light'] as const)('⛔ axe over the six faces — %s theme', (theme) => {
  afterEach(() => {
    delete document.documentElement.dataset.theme;
  });

  // ⚠ Real timers: axe waits on its own. The readings' first read is at mount.
  it('finds nothing on any face, its readings live', { timeout: 30_000 }, async () => {
    document.documentElement.dataset.theme = theme;
    readings = [-12, -6, 3, -2, 1, 0, 0, 0];
    for (const type of Object.keys(DEVICES)) {
      const view = show(type, paramsFor(type));
      await settled();
      expect(await violations(), type).toEqual([]);
      view.unmount();
    }
  });

  it('finds nothing in the modulation block’s editors', async () => {
    document.documentElement.dataset.theme = theme;
    block = {
      pattern: [true, false],
      drawn: [
        { x: 0, y: -1 },
        { x: 0.5, y: 1, law: 'sine' },
      ],
    };
    show('filter', paramsFor('filter', { mod_source: 6 }));
    await settled();
    expect(screen.getByTestId('filter-steps')).toBeTruthy();
    expect(screen.getByTestId('filter-pattern')).toBeTruthy();
    expect(await violations(), 'rhythm and steps').toEqual([]);
    fireEvent.click(screen.getByTestId('filter-tabs-modulation-lfo'));
    expect(screen.getByTestId('filter-drawn-point-1')).toBeTruthy();
    expect(await violations(), 'drawn cycle').toEqual([]);
  });
});
