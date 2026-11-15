/**
 * ⛔⛔ **WAVELYNE PITCH DELAY'S, LO-FI'S AND STUTTER'S FACES** — TASK-654. Every control of each
 * device drawn exactly once and reachable (the registry's own list, `controls.fixture.json`,
 * written by `wavelyne_app::m13cview`'s test and held to the roster there); a turn, a press and a
 * choice reach the device through the one door (`onParam`); every picture drawn from the
 * engine's readings and nothing without them; Stutter's grid read from its bank and edited
 * through `stutter_edit`; the fleet's rules (no inline cursor, the tokens only); axe in both
 * themes.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { StutterGridView } from '../../../bindings/StutterGridView';
import { callBackend, callBackendResult } from '../../../lib/backend';
import type * as Faces from '../../../state/faces';
import type { LiveFace } from '../../../state/faces';
import { useLiveFace } from '../../../state/faces';
import { violations } from '../../../test/axe';
import { ltr } from '../../controls/figure';
import { OWN_CONTROLS } from '../ownControls';

import fixture from './controls.fixture.json';
import { kindOf } from './controls';
import { LO_FI_LAYOUT, LO_FI_MODULES, LoFiFace } from './LoFiFace';
import { PITCH_DELAY_LAYOUT, PitchDelayFace } from './PitchDelayFace';
import { LO_FI, PITCH_DELAY, STUTTER, VOICE_RING, repeatsOf } from './readings';
import { LANE_FAMILIES, STUTTER_LAYOUT, StutterFace } from './StutterFace';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

vi.mock('../../../state/faces', async (original) => ({
  ...(await original<typeof Faces>()),
  useLiveFace: vi.fn(() => undefined),
}));

const PITCH = fixture.pitch_delay.params as unknown as PanelParam[];
const LOFI = fixture.lo_fi.params as unknown as PanelParam[];
const STUT = fixture.stutter.params as unknown as PanelParam[];

/** Every id a layout names, flattened. */
function idsOf(layout: unknown): string[] {
  if (typeof layout === 'string') return [layout];
  if (Array.isArray(layout)) return layout.flatMap(idsOf);
  if (typeof layout === 'object' && layout !== null) return Object.values(layout).flatMap(idsOf);
  return [];
}

/** The device's own answer to `device_readings`, per test. */
let readings: number[] | null = null;
/** The bank `stutter_grid` answers with, per test. */
let grid: StutterGridView | null = null;

function emptyGrid(): StutterGridView {
  return {
    patterns: Array.from({ length: 12 }, () => ({
      on: Array.from({ length: 19 }, () => 0),
      start: Array.from({ length: 19 }, () => 0),
    })),
    order: Array.from({ length: 19 }, (_, lane) => lane),
  };
}

beforeEach(() => {
  readings = null;
  grid = emptyGrid();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(
      (command === 'device_readings'
        ? readings
        : command === 'stutter_grid'
          ? grid
          : undefined) as never,
    ),
  );
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: null } as never));
  vi.mocked(useLiveFace).mockReturnValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  delete document.documentElement.dataset.theme;
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
  });
}

/**
 * Every control drawn now, for `type`, by id. ⚠ A control's parts carry its test id and a suffix
 * (`-list`, a segment's `-1`, a gate step's `-0`); a control's id never has a hyphen.
 */
function drawn(type: string): string[] {
  const prefix = `${type}-param-`;
  return [...document.querySelectorAll(`[data-testid^="${prefix}"]`)]
    .map((element) => (element.getAttribute('data-testid') ?? '').slice(prefix.length))
    .filter((id) => /^[a-z0-9_]+$/.test(id));
}

/** Clicks every tab of a section rail in turn, gathering every control drawn on the way. */
function everyControl(type: string, rail: string): Set<string> {
  const seen = new Set<string>(drawn(type));
  const tabs = within(screen.getByTestId(rail)).getAllByRole('tab');
  for (const tab of tabs) {
    fireEvent.click(tab);
    for (const id of drawn(type)) seen.add(id);
  }
  return seen;
}

/** The index of control `id` in the device's own order. */
function indexOf(params: readonly PanelParam[], id: string): number {
  return params.findIndex((param) => param.id === id);
}

describe('the fixture and the layouts', () => {
  it.each([
    ['pitch_delay', PITCH, PITCH_DELAY_LAYOUT],
    ['lo_fi', LOFI, LO_FI_LAYOUT],
    ['stutter', STUT, STUTTER_LAYOUT],
  ] as const)(
    '⛔ %s: the layout names every control the device has, each once',
    (_, params, layout) => {
      const named = idsOf(layout);
      expect(new Set(named).size).toBe(named.length);
      expect([...named].sort()).toEqual(params.map((param) => param.id).sort());
    },
  );

  it('⛔ every reading is read from the place the Rust side writes it', () => {
    expect(PITCH_DELAY).toEqual(fixture.pitch_delay.readings);
    expect(LO_FI).toEqual(fixture.lo_fi.readings);
    expect(STUTTER).toEqual(fixture.stutter.readings);
    expect(fixture.stutter.lanes).toBe(19);
    expect(STUTTER_LAYOUT.lanes).toHaveLength(19);
    expect(LANE_FAMILIES.all).toHaveLength(19);
    expect(
      new Set([...LANE_FAMILIES.time, ...LANE_FAMILIES.tone, ...LANE_FAMILIES.space]).size,
    ).toBe(19);
  });

  it('⛔ the panel’s grid stands aside for all three', () => {
    for (const type of ['pitch_delay', 'lo_fi', 'stutter'])
      expect(OWN_CONTROLS.has(type)).toBe(true);
  });

  it('a control is drawn as what it is', () => {
    expect(kindOf({ choices: ['Off', 'On'] })).toBe('toggle');
    expect(kindOf({ choices: [] })).toBe('knob');
    expect(kindOf({ choices: ['Grains', 'Splice'] })).toBe('segmented');
    expect(kindOf({ choices: Array.from({ length: 8 }, (_, n) => String(n)) })).toBe('dropdown');
  });

  it('⛔ the repeats fall by the feedback, and stop under −60 dB', () => {
    const repeats = repeatsOf(250, 7, 50, 8);
    expect(repeats.map((repeat) => repeat.ms)).toEqual([
      250, 500, 750, 1000, 1250, 1500, 1750, 2000,
    ]);
    expect(repeats[1]?.level).toBeCloseTo(0.5, 9);
    expect(repeats[2]?.st).toBe(21);
    expect(repeatsOf(250, 0, 0, 8)).toHaveLength(1);
  });
});

describe('Wavelyne Pitch Delay’s face', () => {
  it('⛔ draws every control exactly once, the main four large', async () => {
    const onParam = vi.fn();
    render(<PitchDelayFace device="d1" params={PITCH} onParam={onParam} />);
    await settle();
    expect(screen.getByTestId('face-pitch_delay')).toBeTruthy();
    const main = screen.getByTestId('pitch-delay-main');
    for (const id of PITCH_DELAY_LAYOUT.main) {
      expect(within(main).getByTestId(`pitch_delay-param-${id}`)).toBeTruthy();
    }
    for (const id of drawn('pitch_delay')) {
      expect(document.querySelectorAll(`[data-testid="pitch_delay-param-${id}"]`)).toHaveLength(1);
    }
    const seen = everyControl('pitch_delay', 'pitch-delay-sections');
    expect([...seen].sort()).toEqual(PITCH.map((param) => param.id).sort());
  });

  it('⛔ a knob turned, a switch flipped and a choice made reach the device through onParam', async () => {
    const onParam = vi.fn();
    render(<PitchDelayFace device="d1" params={PITCH} onParam={onParam} />);
    await settle();
    fireEvent.keyDown(screen.getByTestId('pitch_delay-param-time'), { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalledWith(indexOf(PITCH, 'time'), expect.any(Number));
    const [, turned] = onParam.mock.calls.at(-1) as [number, number];
    expect(turned).toBeGreaterThan(PITCH[indexOf(PITCH, 'time')]?.value ?? 0);
    fireEvent.click(screen.getByTestId('pitch_delay-param-engine-1'));
    expect(onParam).toHaveBeenCalledWith(indexOf(PITCH, 'engine'), 1);
    fireEvent.click(screen.getByTestId('pitch_delay-param-size_lock'));
    expect(onParam).toHaveBeenCalledWith(indexOf(PITCH, 'size_lock'), 1);
  });

  it('⛔ draws the repeats, the voices and the figures from the engine — and nothing before it says', async () => {
    const { unmount } = render(<PitchDelayFace device="d1" params={PITCH} onParam={vi.fn()} />);
    await settle();
    expect(callBackend).toHaveBeenCalledWith('device_readings', { device: 'd1' });
    expect(screen.queryByTestId('pitch-delay-stairs')).toBeNull();
    expect(screen.queryByTestId('pitch-delay-voices')).toBeNull();
    expect(screen.queryByTestId('pitch-delay-readouts')).toBeNull();
    unmount();

    readings = [];
    readings[PITCH_DELAY.delayMs] = 250;
    readings[PITCH_DELAY.pitchSt] = 7;
    readings[PITCH_DELAY.feedback] = 50;
    readings[PITCH_DELAY.morphX] = 30;
    readings[PITCH_DELAY.morphY] = 60;
    readings[PITCH_DELAY.gate] = 1;
    readings[PITCH_DELAY.spliceMs] = 500;
    readings[PITCH_DELAY.voices] = 5;
    vi.mocked(useLiveFace).mockReturnValue({
      latest: { frames: 128, levelIn: 0.5, levelOut: 0.25, reductionDb: 0 },
    } as unknown as LiveFace);
    render(<PitchDelayFace device="d1" params={PITCH} onParam={vi.fn()} />);
    await settle();
    expect(screen.getAllByTestId('pitch-delay-repeat')).toHaveLength(8);
    expect(screen.getByTestId('pitch-delay-voices').getAttribute('data-lit')).toBe('5');
    expect(
      screen.getByTestId('pitch-delay-voices').querySelectorAll('[data-lit="true"]'),
    ).toHaveLength(5);
    expect(screen.getByTestId('pitch-delay-voices').querySelectorAll('circle')).toHaveLength(
      VOICE_RING,
    );
    expect(screen.getByTestId('pitch-delay-delay-now').textContent).toBe(ltr('250 ms'));
    expect(screen.getByTestId('pitch-delay-pitch-now').textContent).toBe(ltr('+7 st'));
    expect(screen.getByTestId('pitch-delay-feedback-now').textContent).toBe(ltr('50 %'));
    expect(screen.getByTestId('pitch-delay-in').textContent).toBe(ltr('−6.0 dB'));
    // The engine's morph, on the pad, once the Motion section is open.
    fireEvent.click(screen.getByTestId('pitch-delay-sections-motion'));
    expect(screen.getByTestId('pitch-delay-morph-now')).toBeTruthy();
  });

  it('⛔ the morph pad moves Morph X and Y from the keys', async () => {
    const onParam = vi.fn();
    render(<PitchDelayFace device="d1" params={PITCH} onParam={onParam} />);
    await settle();
    fireEvent.click(screen.getByTestId('pitch-delay-sections-motion'));
    const pad = screen.getByTestId('pitch-delay-morph-pad');
    fireEvent.keyDown(pad, { key: 'ArrowRight' });
    expect(onParam).toHaveBeenCalledWith(indexOf(PITCH, 'morph_x'), 1);
    fireEvent.keyDown(pad, { key: 'ArrowUp', shiftKey: true });
    expect(onParam).toHaveBeenCalledWith(indexOf(PITCH, 'morph_y'), 10);
    expect(screen.queryByTestId('pitch-delay-morph-now')).toBeNull();
  });
});

describe('Wavelyne Lo-Fi’s face', () => {
  it('⛔ draws every control exactly once: the six modules, the main three large', async () => {
    render(<LoFiFace device="d2" params={LOFI} onParam={vi.fn()} />);
    await settle();
    expect(screen.getByTestId('face-lo_fi')).toBeTruthy();
    for (const module of LO_FI_MODULES) {
      expect(screen.getByTestId(`lo-fi-module-${module}`)).toBeTruthy();
    }
    const main = screen.getByTestId('lo-fi-main');
    for (const id of LO_FI_LAYOUT.main) {
      expect(within(main).getByTestId(`lo_fi-param-${id}`)).toBeTruthy();
    }
    const seen = everyControl('lo_fi', 'lo-fi-sections');
    expect([...seen].sort()).toEqual(LOFI.map((param) => param.id).sort());
  });

  it('⛔ a module switched, a knob turned and the echo’s loop chosen reach the device', async () => {
    const onParam = vi.fn();
    render(<LoFiFace device="d2" params={LOFI} onParam={onParam} />);
    await settle();
    const surface = LOFI[indexOf(LOFI, 'surface')];
    fireEvent.click(screen.getByTestId('lo_fi-param-surface'));
    expect(onParam).toHaveBeenCalledWith(
      indexOf(LOFI, 'surface'),
      (surface?.value ?? 0) >= 0.5 ? 0 : 1,
    );
    fireEvent.keyDown(screen.getByTestId('lo_fi-param-amount'), { key: 'ArrowDown' });
    expect(onParam).toHaveBeenCalledWith(indexOf(LOFI, 'amount'), expect.any(Number));
    fireEvent.click(screen.getByTestId('lo-fi-sections-echo'));
    fireEvent.click(screen.getByTestId('lo_fi-param-echo_loop'));
    const list = screen.getByTestId('lo_fi-param-echo_loop-list');
    const grit = within(list).getAllByRole('option')[2];
    if (grit === undefined) throw new Error('no Grit option');
    fireEvent.click(grit);
    // ⚠ The options after *All*: Drift is bit 0, Grit bit 1.
    expect(onParam).toHaveBeenCalledWith(indexOf(LOFI, 'echo_loop'), 2);
  });

  it('⛔ each module’s movement and the record are the engine’s — and nothing before it says', async () => {
    const { unmount } = render(<LoFiFace device="d2" params={LOFI} onParam={vi.fn()} />);
    await settle();
    expect(screen.queryByTestId('lo-fi-moving-grit')).toBeNull();
    expect(screen.queryByTestId('lo-fi-head')).toBeNull();
    expect(screen.queryByTestId('lo-fi-readouts')).toBeNull();
    unmount();

    readings = [0, 0, 0.5, 0, 0, -0.25, 0.8, -0.4];
    render(<LoFiFace device="d2" params={LOFI} onParam={vi.fn()} />);
    await settle();
    expect(screen.getByTestId('lo-fi-moving-grit').textContent).toBe('+50 %');
    expect(screen.getByRole('img', { name: /\+50 %/ })).toBeTruthy();
    expect(screen.getByTestId('lo-fi-moving-loss').textContent).toBe('−25 %');
    expect(screen.getByTestId('lo-fi-moving-surface').textContent).toBe('0 %');
    expect(screen.getByTestId('lo-fi-speed').textContent).toBe(ltr('80 %'));
    expect(screen.getByTestId('lo-fi-head').textContent).toContain('−40 %');
  });
});

describe('Wavelyne Stutter’s face', () => {
  it('⛔ draws every control exactly once, a lane at a time', async () => {
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />);
    await settle();
    expect(screen.getByTestId('face-stutter')).toBeTruthy();
    const seen = everyControl('stutter', 'stutter-sections');
    fireEvent.click(screen.getByTestId('stutter-family-all'));
    for (const lane of within(screen.getByTestId('stutter-lanes')).getAllByRole('radio')) {
      fireEvent.click(lane);
      for (const id of drawn('stutter')) seen.add(id);
    }
    expect([...seen].sort()).toEqual(STUT.map((param) => param.id).sort());
  });

  it('⛔ draws the bank the device holds, and a step pressed is one move through stutter_edit', async () => {
    const shown = grid?.patterns[0];
    if (shown !== undefined) {
      shown.on[0] = 0b1111_0000;
      shown.start[0] = 0b0001_0000;
    }
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />);
    await settle();
    expect(callBackend).toHaveBeenCalledWith('stutter_grid', { track: 't1', device: 'd3' });
    expect(screen.getByTestId('stutter-cell-0-4').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('stutter-cell-0-4').getAttribute('data-start')).toBe('true');
    expect(screen.getByTestId('stutter-cell-0-5').getAttribute('data-start')).toBe('false');
    expect(screen.getByTestId('stutter-cell-0-3').getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByTestId('stutter-lane-repeat').getAttribute('data-used')).toBe('true');
    fireEvent.click(screen.getByTestId('stutter-cell-2-6'));
    await settle();
    expect(callBackendResult).toHaveBeenCalledWith('stutter_edit', {
      track: 't1',
      device: 'd3',
      edit: { do: 'toggle', pattern: 0, lane: 2, step: 6 },
    });
    // ⚠ Read again after the move, so the grid is the device's.
    expect(
      vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'stutter_grid').length,
    ).toBeGreaterThanOrEqual(2);
  });

  it('⛔ no bank read, no grid: the lanes stay pickable, no steps are drawn', async () => {
    grid = null;
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />);
    await settle();
    expect(screen.queryByTestId('stutter-steps')).toBeNull();
    expect(within(screen.getByTestId('stutter-lanes')).getAllByRole('radio')).toHaveLength(8);
  });

  it('⛔ the playhead is the engine’s step, drawn only while the pattern shown is placed', async () => {
    readings = [];
    readings[STUTTER.step] = 5;
    readings[STUTTER.lanesPlaying] = 2;
    readings[STUTTER.pattern] = 0;
    readings[STUTTER.placed] = 1;
    const { unmount } = render(
      <StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />,
    );
    await settle();
    expect(screen.getByTestId('stutter-cell-0-5').getAttribute('data-now')).toBe('true');
    expect(screen.getByTestId('stutter-cell-0-4').getAttribute('data-now')).toBe('false');
    expect(screen.getByTestId('stutter-step-now').textContent).toBe(ltr(6));
    expect(screen.getByTestId('stutter-lanes-now').textContent).toBe(ltr(2));
    unmount();

    readings[STUTTER.placed] = 0;
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />);
    await settle();
    expect(
      document.querySelectorAll('[data-testid^="stutter-cell-"][data-now="true"]'),
    ).toHaveLength(0);
    expect(screen.getByTestId('stutter-playing').getAttribute('data-state')).toBe('off');
  });

  it('⛔ the pattern’s tools and the lane’s are each one move', async () => {
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />);
    await settle();
    const sent = () =>
      vi
        .mocked(callBackendResult)
        .mock.calls.filter(([command]) => command === 'stutter_edit')
        .map(([, args]) => (args as { edit: unknown }).edit);
    fireEvent.click(screen.getByTestId('stutter-randomise'));
    fireEvent.click(screen.getByTestId('stutter-randomise-2'));
    fireEvent.click(screen.getByTestId('stutter-mutate'));
    fireEvent.click(screen.getByTestId('stutter-clear-pattern'));
    fireEvent.click(screen.getByTestId('stutter-copy'));
    fireEvent.click(screen.getByTestId('stutter-copy-3'));
    fireEvent.click(screen.getByTestId('stutter-lane-gate'));
    fireEvent.click(screen.getByTestId('stutter-fill'));
    fireEvent.click(screen.getByTestId('stutter-fill-4'));
    fireEvent.click(screen.getByTestId('stutter-clear-lane'));
    await settle();
    expect(sent()).toEqual([
      { do: 'randomise', pattern: 0, strength: 2 },
      { do: 'mutate', pattern: 0 },
      { do: 'clearPattern', pattern: 0 },
      { do: 'copy', from: 0, to: 3 },
      { do: 'fill', pattern: 0, lane: 2, every: 4 },
      { do: 'clear', pattern: 0, lane: 2 },
    ]);
  });

  it('⛔ a refusal is the backend’s own sentence', async () => {
    vi.mocked(callBackendResult).mockImplementation(() =>
      Promise.resolve({ value: undefined, error: 'that track is locked' } as never),
    );
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />);
    await settle();
    fireEvent.click(screen.getByTestId('stutter-cell-0-0'));
    await settle();
    expect(screen.getByTestId('stutter-refusal').textContent).toBe('that track is locked');
  });

  it('⛔ the gate lane’s sixteen steps write its pattern through onParam', async () => {
    const onParam = vi.fn();
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={onParam} />);
    await settle();
    fireEvent.click(screen.getByTestId('stutter-lane-gate'));
    const at = indexOf(STUT, 'gate_pattern');
    const mask = Math.round(STUT[at]?.value ?? 0);
    const bit0 = (mask & 1) !== 0;
    fireEvent.click(screen.getByTestId('stutter-param-gate_pattern-0'));
    expect(onParam).toHaveBeenCalledWith(at, bit0 ? mask & ~1 : mask | 1);
  });

  it('⛔ the arrows walk the grid from one tab stop', async () => {
    render(<StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />);
    await settle();
    const stops = [...document.querySelectorAll('[data-testid^="stutter-cell-"]')].filter(
      (cell) => cell.getAttribute('tabindex') === '0',
    );
    expect(stops).toHaveLength(1);
    const first = screen.getByTestId('stutter-cell-0-0');
    first.focus();
    fireEvent.keyDown(first, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(screen.getByTestId('stutter-cell-0-1'));
    fireEvent.keyDown(document.activeElement as Element, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(screen.getByTestId('stutter-cell-1-1'));
  });
});

describe('the fleet’s rules', () => {
  const folder = __dirname;
  const sources = [
    'Control.tsx',
    'LoFiFace.tsx',
    'PitchDelayFace.tsx',
    'PitchPictures.tsx',
    'StepGrid.tsx',
    'StutterFace.tsx',
    'parts.tsx',
  ].map((file) => [file, readFileSync(join(folder, file), 'utf8')] as const);
  const css = readFileSync(join(folder, 'm13c.css'), 'utf8');

  it('⛔ no inline cursor: the arrow and the hand come from the stylesheets', () => {
    for (const [file, source] of sources) expect(source, file).not.toMatch(/cursor\s*:/);
    expect(css).not.toMatch(/cursor:\s*(?:default|pointer)\s*!important/);
  });

  it('⛔ both themes’ tokens only: no colour written out', () => {
    const body = css.replace(/\/\*[\s\S]*?\*\//g, '');
    expect(body).not.toMatch(/#[0-9a-f]{3,8}\b/i);
    expect(body).not.toMatch(/\b(?:rgb|rgba|hsl|hsla)\(/);
    for (const [file, source] of sources) expect(source, file).not.toMatch(/#[0-9a-f]{6}\b/i);
  });

  it('⛔ the toggles’ four looks: gray, white under the pointer, green on — the on rule its own `:hover`', () => {
    const body = css.replace(/\/\*[\s\S]*?\*\//g, '');
    const rules = [...body.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
      selectors: (m[1] ?? '').split(',').map((part) => part.trim()),
      decls: m[2] ?? '',
    }));
    for (const [name, state] of [
      ['wavelyne-m13c-cell', "[aria-pressed='true']"],
      ['wavelyne-m13c-lane', "[aria-checked='true']"],
    ] as const) {
      const rest = rules.find((rule) => rule.selectors.includes(`.${name}`));
      expect(rest?.decls, name).toMatch(/color:\s*var\(--color-text-2\)/);
      const hover = rules.find((rule) => rule.selectors.includes(`.${name}:hover:not(:disabled)`));
      expect(hover?.decls, name).toMatch(/var\(--color-text\)/);
      const on = rules.find((rule) => rule.selectors.includes(`.${name}${state}`));
      expect(on?.selectors, name).toContain(`.${name}${state}:hover:not(:disabled)`);
      expect(on?.decls, name).toMatch(/var\(--color-primary(?:-ink)?\)/);
      expect(on?.decls, name).not.toMatch(/--color-(?:signal|warning)/);
    }
  });

  it('⛔ reduced motion: nothing here animates or turns', () => {
    const body = css.replace(/\/\*[\s\S]*?\*\//g, '');
    expect(body).not.toMatch(/@keyframes|animation\s*:|transform\s*:/);
  });
});

describe.each(['dark', 'light'] as const)('⛔ axe over the three faces — %s theme', (theme) => {
  it('finds nothing, with the engine’s readings drawn', async () => {
    document.documentElement.dataset.theme = theme;
    readings = [250, 7, 50, 30, 60, 1, 500, 5];
    render(
      <>
        <PitchDelayFace device="d1" params={PITCH} onParam={vi.fn()} />
        <LoFiFace device="d2" params={LOFI} onParam={vi.fn()} />
        <StutterFace track="t1" device="d3" params={STUT} onParam={vi.fn()} />
      </>,
    );
    await settle();
    expect(await violations()).toEqual([]);
  });
});
