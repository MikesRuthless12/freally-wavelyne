/**
 * ⛔⛔ **WAVELYNE ECHO REVERB'S FACE** — TASK-654. It draws every one of the device's controls
 * exactly once (the registry's own list, `controls.fixture.json`, written by
 * `wavelyne_app::echoreverbview`'s test), the detail behind a tab rail, so the panel's grid
 * stands aside; each control turns through the one door; Hold to freeze sends the engine a hold
 * and never an edit; the readings and the network are drawn from what the engine answered and
 * nothing before; its toggles are the kit's (the four looks), no inline cursor, its colours the
 * themes' tokens.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../../i18n';

import type { EchoReverbView } from '../../../bindings/EchoReverbView';
import type { PanelParam } from '../../../bindings/PanelParam';
import { callBackend } from '../../../lib/backend';
import { resetFaces } from '../../../state/faces';
import { usePanels } from '../../../state/panels';
import {
  contrastRatio,
  resolveColour,
  stripComments,
  themeDeclarations,
} from '../../../styles/tokens.parse';
import { violations } from '../../../test/axe';
import { OWN_CONTROLS } from '../ownControls';
import { valueFromTravel } from '../taper';

import { kindOf, wiringRevision, byId } from './controls';
import fixture from './controls.fixture.json';
import { DELAY_TIMING, HEAD, MAIN, SECTIONS, placedIds } from './layout';
import { APART, HEIGHT, barEnd, linksOf, meterBox, stagesOf, yOfLine } from './network';
import { GROUPS, READINGS, decayText, levelText, meterFill, timeText } from './readings';
import { EchoReverbFace } from '.';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

const DEVICE_ID = 'echo_reverb';
const TRACK = 'track-1';
const DEVICE = 'dev-1';
// ⛔ A retired control is on no face (Warp, 2026-12-07: a room-size control under a live patent).
const SPECS = (fixture.echo_reverb.params as PanelParam[]).filter((spec) => spec.retired !== true);

/** The device's controls as the panel holds them, each at its default unless `over` says. */
function controls(over: Record<string, number> = {}): PanelParam[] {
  return SPECS.map((spec) => ({ ...spec, value: over[spec.id] ?? spec.default }));
}

/** Where a control sits in the device's list — the index `onParam` is sent. */
function indexOf(id: string): number {
  return SPECS.findIndex((spec) => spec.id === id);
}

/** ⚠ What the engine answers each command with, per test. */
let answers: Record<string, unknown>;

// ⚠ The words asserted in, as the catalogues hold them once this face's fragment is merged — so
// the figures are asserted whether it has been or not.
beforeAll(() => {
  i18n.addResource('en', 'translation', 'echoReverbFace.playsAt', 'Plays {{time}}');
  i18n.addResource(
    'en',
    'translation',
    'echoReverbFace.groupLevel',
    'lines {{from}}–{{to}}: {{level}}',
  );
  i18n.addResource('en', 'translation', 'echoReverbFace.energySaid', 'energy: {{levels}}');
});

beforeEach(() => {
  answers = {};
  usePanels.setState({ awake: true });
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(answers[command] as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
  resetFaces();
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 8; turn += 1) await Promise.resolve();
  });
}

function face(params = controls(), onParam = vi.fn()) {
  return render(<EchoReverbFace track={TRACK} device={DEVICE} params={params} onParam={onParam} />);
}

/** Every `param-…` test id now on screen, each as often as it is drawn. */
function seen(): string[] {
  const ids: string[] = [];
  for (const element of document.querySelectorAll('[data-testid^="param-"]')) {
    const id = element.getAttribute('data-testid') ?? '';
    // ⚠ A segmented switch's own choices wear `param-<id>-<n>`, a list `param-<id>-list`.
    if (/-\d+$|-list$/.test(id)) continue;
    ids.push(id.slice('param-'.length));
  }
  return ids;
}

/** The engine's answer to `device_readings`: `values` over a silent eight. */
function readings(values: Partial<Record<number, number | null>> = {}): (number | null)[] {
  return Array.from({ length: 8 }, (_, slot) => (slot in values ? (values[slot] ?? null) : 0));
}

/** The device's own default network, as the fixture carries it. */
const DEFAULT_VIEW = fixture.echo_reverb.view as EchoReverbView;

/** A ring of four in every group (the Fourfold mode at Density 0). */
const RING_VIEW: EchoReverbView = {
  ...DEFAULT_VIEW,
  mode: 17,
  fed: Array.from({ length: 16 }, (_, line) => (line % 4 === 0 ? Math.floor(line / 4) % 2 : null)),
  heard: Array.from({ length: 16 }, (_, line) =>
    line % 4 === 3 ? Math.floor(line / 4) % 2 : null,
  ),
  order: Array.from({ length: 16 }, (_, line) => (line & ~3) | ((line + 1) & 3)),
  turn: 0,
  build: null,
  cuts: 'loop',
  diffusion: 0,
};

describe('⛔ the layout places every control exactly once', () => {
  it('the layout is the device’s list, each control once', () => {
    const placed = placedIds();
    const ids = SPECS.map((spec) => spec.id);
    expect(new Set(placed).size, 'placed twice').toBe(placed.length);
    expect([...placed].sort()).toEqual([...ids].sort());
    expect(SPECS).toHaveLength(26);
  });

  it('it owns its controls, so the panel’s grid stands aside', () => {
    expect(OWN_CONTROLS.has(DEVICE_ID)).toBe(true);
  });

  it('a control is drawn as what it is: on/off a toggle, a short choice a switch, many a list', () => {
    const at = (id: string) => kindOf(controls()[indexOf(id)] as PanelParam);
    expect(at('mode')).toBe('dropdown');
    expect(at('shimmer_mode')).toBe('dropdown');
    expect(at('sync')).toBe('dropdown');
    expect(at('freeze')).toBe('toggle');
    expect(at('input_mute')).toBe('toggle');
    expect(at('mono_input')).toBe('toggle');
    expect(at('colour')).toBe('segmented');
    expect(at('echo_path')).toBe('segmented');
    expect(at('mix')).toBe('knob');
  });
});

describe('⛔ every control drawn once, and reached through the one door', () => {
  it('the head, the four main controls and every section hold each control once', () => {
    face();
    expect(screen.getByTestId('face-echo_reverb')).toBeTruthy();
    const head = within(screen.getByTestId('echo-reverb-head'));
    for (const id of HEAD) expect(head.getByTestId(`param-${id}`)).toBeTruthy();
    const main = within(screen.getByTestId('echo-reverb-main'));
    for (const id of [...MAIN, ...DELAY_TIMING]) {
      expect(main.getByTestId(`param-${id}`)).toBeTruthy();
    }
    const found = new Set(seen());
    const tabs = within(screen.getByTestId('echo-reverb-sections')).getAllByRole('tab');
    expect(tabs).toHaveLength(SECTIONS.length);
    for (const [at, tab] of tabs.entries()) {
      fireEvent.click(tab);
      const shown = seen();
      // ⛔ Never two of one control on screen at once.
      expect(new Set(shown).size, `section ${String(at)}`).toBe(shown.length);
      for (const id of SECTIONS[at]?.ids ?? []) expect(shown).toContain(id);
      for (const id of shown) found.add(id);
    }
    const missing = SPECS.map((spec) => spec.id).filter((id) => !found.has(id));
    expect(missing).toEqual([]);
  });

  it.each(['mix', 'delay', 'feedback', 'density'])(
    'a turn of the main %s knob reaches the device',
    (id) => {
      const onParam = vi.fn();
      face(controls(), onParam);
      const knob = within(screen.getByTestId('echo-reverb-main')).getByTestId(`param-${id}`);
      fireEvent.keyDown(knob.querySelector('[role="slider"]') ?? knob, { key: 'ArrowUp' });
      expect(onParam).toHaveBeenCalled();
      const [index, value] = onParam.mock.calls.at(-1) as [number, number];
      expect(index).toBe(indexOf(id));
      // ⚠ A hundredth of the travel up, in the control's own units (its taper undone).
      const param = controls()[index] as PanelParam;
      expect(value).toBeCloseTo(valueFromTravel(param, param.travel + 0.01), 6);
      expect(value).toBeGreaterThan(param.value);
    },
  );

  it('a switch, a segmented choice and a list each send their own value', () => {
    const onParam = vi.fn();
    face(controls(), onParam);
    fireEvent.click(screen.getByTestId('param-freeze'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('freeze'), 1);
    fireEvent.click(screen.getByTestId('param-mono_input'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('mono_input'), 1);
    fireEvent.click(screen.getByTestId('param-mode'));
    fireEvent.click(
      within(screen.getByTestId('param-mode-list')).getAllByRole('option')[17] as HTMLElement,
    );
    expect(onParam).toHaveBeenLastCalledWith(indexOf('mode'), 17);
    fireEvent.click(screen.getByTestId('echo-reverb-tab-space'));
    fireEvent.click(screen.getByTestId('param-colour-2'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('colour'), 2);
    fireEvent.click(screen.getByTestId('echo-reverb-tab-preDelay'));
    fireEvent.click(screen.getByTestId('param-echo_path-1'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('echo_path'), 1);
  });

  it('every knob is named above its cap and shows its value under it, nothing over either', () => {
    const { container } = face();
    const check = () => {
      for (const slider of container.querySelectorAll<HTMLElement>('[role="slider"]')) {
        const id = (slider.dataset.testid ?? '').replace(/^param-/, '');
        const param = controls()[indexOf(id)];
        // ⛔ TASK-679C: a cell of the look's grid.
        const cell = slider.closest('.wavelyne-look-cell');
        const name = cell?.querySelector('.wavelyne-look-name');
        const value = cell?.querySelector('.wavelyne-knob-readout');
        expect(param, id).toBeDefined();
        expect(name?.textContent, id).toBe(slider.getAttribute('aria-label'));
        expect((name?.textContent ?? '').trim(), id).not.toBe('');
        expect(value?.textContent, id).toBe(param?.readout);
        // ⛔ The name, then the cap, then the value: each in its own place, in reading order.
        expect(name?.compareDocumentPosition(slider), id).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
        expect(
          value === null || value === undefined ? 0 : slider.compareDocumentPosition(value),
          id,
        ).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
      }
    };
    check();
    for (const tab of within(screen.getByTestId('echo-reverb-sections')).getAllByRole('tab')) {
      fireEvent.click(tab);
      check();
    }
    const css = readFileSync(join(__dirname, 'echoreverb.css'), 'utf8');
    // ⚠ A long name wraps over its knob rather than running into its neighbour: the look's
    // cell (TASK-679C) breaks it anywhere, on two lines at most, never on one cut line.
    const look = readFileSync(join(__dirname, '..', 'look', 'look.css'), 'utf8');
    // ⚠ The name's own rule (at a line's start), not a cell's rule that ends with its class.
    const name = /^\.wavelyne-look-name \{([^}]*)\}/m.exec(look)?.[1] ?? '';
    expect(name).toMatch(/overflow-wrap: anywhere;/);
    expect(name).toMatch(/-webkit-line-clamp: 2;/);
    expect(name).not.toMatch(/white-space: nowrap/);
    expect(css).not.toMatch(/position:\s*absolute/);
  });

  it('a synced Delay says what it plays, as the device measured it', async () => {
    answers.device_readings = readings({ [READINGS.delayMs]: 375 });
    face(controls({ sync: 3, dotted: 1 }));
    await settle();
    expect(screen.getByTestId('echo-reverb-plays-at').textContent).toContain('375 ms');
  });
});

describe('⛔⛔ Hold to freeze: a performance, never an edit', () => {
  const holds = () =>
    vi
      .mocked(callBackend)
      .mock.calls.filter(([command]) => command === 'device_hold')
      .map(([, args]) => args);

  it('held, the engine holds the tail; let go, it lets go — and the panel’s door is never used', () => {
    const onParam = vi.fn();
    face(controls(), onParam);
    const hold = screen.getByTestId('echo-reverb-hold-freeze');
    fireEvent.pointerDown(hold, { pointerId: 1 });
    expect(holds().at(-1)).toEqual({
      track: TRACK,
      device: DEVICE,
      control: 'freeze',
      held: true,
    });
    // ⛔ Held, the cap is on — the kit's own on state (`aria-pressed`), so it is green with the
    // pointer over it or not (TASK-678); let go, it is off again.
    expect(hold.getAttribute('aria-pressed')).toBe('true');
    fireEvent.pointerUp(hold, { pointerId: 1 });
    expect(hold.getAttribute('aria-pressed')).toBe('false');
    expect(holds().at(-1)).toEqual({
      track: TRACK,
      device: DEVICE,
      control: 'freeze',
      held: false,
    });
    fireEvent.keyDown(hold, { key: ' ' });
    fireEvent.keyDown(hold, { key: ' ', repeat: true });
    expect(holds().at(-1)?.held).toBe(true);
    fireEvent.keyUp(hold, { key: ' ' });
    expect(holds().at(-1)?.held).toBe(false);
    expect(holds()).toHaveLength(4);
    // ⛔ No operation: nothing went through the door every edit goes through.
    expect(onParam).not.toHaveBeenCalled();
  });

  it('a hold lets go when the window loses focus, and when the face goes away', () => {
    const { unmount } = face();
    const hold = screen.getByTestId('echo-reverb-hold-freeze');
    fireEvent.pointerDown(hold, { pointerId: 1 });
    act(() => {
      window.dispatchEvent(new Event('blur'));
    });
    expect(holds().map((args) => args?.held)).toEqual([true, false]);
    fireEvent.pointerDown(hold, { pointerId: 2 });
    unmount();
    expect(holds().map((args) => args?.held)).toEqual([true, false, true, false]);
  });

  it('with Freeze latched the hold waits, and says why', () => {
    face(controls({ freeze: 1 }));
    const hold = screen.getByTestId('echo-reverb-hold-freeze');
    expect(hold).toBeDisabled();
    fireEvent.pointerDown(hold, { pointerId: 1 });
    fireEvent.pointerUp(hold, { pointerId: 1 });
    expect(holds()).toEqual([]);
  });

  it('latched mid-hold, the hold lets go (the latch keeps the tail)', () => {
    const { rerender } = face();
    fireEvent.pointerDown(screen.getByTestId('echo-reverb-hold-freeze'), { pointerId: 1 });
    rerender(
      <EchoReverbFace
        track={TRACK}
        device={DEVICE}
        params={controls({ freeze: 1 })}
        onParam={vi.fn()}
      />,
    );
    expect(holds().map((args) => args?.held)).toEqual([true, false]);
  });
});

describe('⛔ the readings are the engine’s, from their own places, and nothing before', () => {
  it('the places are the Rust side’s own (`echo_reverb_face::reading`, carried by the fixture)', () => {
    const places = fixture.echo_reverb.readings;
    expect(READINGS).toEqual({
      delayMs: places.delayMs,
      predelayMs: places.predelayMs,
      decayS: places.decayS,
      freeze: places.freeze,
      energy: places.energy,
    });
    expect(GROUPS).toBe(places.groups);
  });

  it('no figures, no network, until the engine answers', async () => {
    face();
    await settle();
    expect(screen.queryByTestId('echo-reverb-live')).toBeNull();
    expect(document.querySelector('svg[role="img"]')).toBeNull();
  });

  it('the figures say what the device measured', async () => {
    answers.device_readings = readings({
      [READINGS.delayMs]: 375,
      [READINGS.predelayMs]: 1_500,
      [READINGS.decayS]: 4.2,
      [READINGS.freeze]: 0.5,
    });
    face();
    await settle();
    expect(screen.getByTestId('echo-reverb-delay').textContent).toBe('375 ms');
    expect(screen.getByTestId('echo-reverb-predelay').textContent).toBe('1.50 s');
    expect(screen.getByTestId('echo-reverb-decay').textContent).toBe('4.20 s');
    expect(screen.getByTestId('echo-reverb-freeze').textContent).toBe('50 %');
    expect(screen.getByTestId('echo-reverb-frozen').getAttribute('data-state')).toBe('off');
  });

  it('frozen, the decay is endless (the engine sends infinity as no number) and the LED says so', async () => {
    answers.device_readings = readings({ [READINGS.decayS]: null, [READINGS.freeze]: 1 });
    face();
    await settle();
    expect(screen.getByTestId('echo-reverb-decay').textContent).toBe('∞');
    expect(screen.getByTestId('echo-reverb-frozen').getAttribute('data-state')).toBe('on');
    expect(screen.getByTestId('echo-reverb-frozen').textContent).not.toBe('');
  });

  it('a level reads in decibels, silence as −∞; a time and a decay as a producer reads them', () => {
    expect(levelText(0.5)).toBe('−6.0 dB');
    expect(levelText(0)).toBe('−∞');
    expect(levelText(null)).toBeNull();
    expect(timeText(250)).toBe('250 ms');
    expect(timeText(2_000)).toBe('2.00 s');
    expect(decayText(Infinity)).toBe('∞');
    expect(decayText(12.34)).toBe('12.3 s');
    expect(meterFill(1)).toBe(1);
    expect(meterFill(0)).toBe(0);
    expect(meterFill(null)).toBe(0);
    expect(meterFill(10 ** (-36 / 20))).toBeCloseTo(0.5, 6);
  });
});

describe('⛔ the network is the device’s own answer', () => {
  it('drawn from `echo_reverb_view`: a bar a line, its length the line’s share of the Delay', async () => {
    answers.echo_reverb_view = DEFAULT_VIEW;
    face();
    await settle();
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('echo_reverb_view', {
      track: TRACK,
      device: DEVICE,
    });
    for (const [line, share] of DEFAULT_VIEW.lengths.entries()) {
      const bar = screen.getByTestId(`echo-reverb-network-line-${String(line)}`);
      expect(Number(bar.getAttribute('x2'))).toBeCloseTo(barEnd(share), 6);
      expect(Number(bar.getAttribute('y1'))).toBeCloseTo(yOfLine(line), 6);
    }
    // Quick Cloud: every line fed and heard, apart before the mix, all sixteen mixed.
    const picture = screen.getByTestId('echo-reverb-network-picture');
    expect(picture.querySelectorAll('path.wavelyne-echoreverb-mark')).toHaveLength(16);
    expect(picture.querySelectorAll('circle.wavelyne-echoreverb-mark')).toHaveLength(16);
    expect(picture.querySelectorAll('.wavelyne-echoreverb-link')).toHaveLength(0);
    expect(picture.querySelectorAll('.wavelyne-echoreverb-stage')).toHaveLength(
      DEFAULT_VIEW.stages,
    );
    expect(picture.getAttribute('aria-label')).toContain('Quick Cloud');
    // No readings, no meters: never a resting energy that looks live.
    expect(screen.queryByTestId('echo-reverb-network-meter-0')).toBeNull();
  });

  it('a ring of four hands each line to the next; a stage at no turn is drawn apart', async () => {
    answers.echo_reverb_view = RING_VIEW;
    face(controls({ mode: 17, density: 0 }));
    await settle();
    const picture = screen.getByTestId('echo-reverb-network-picture');
    expect(picture.querySelectorAll('.wavelyne-echoreverb-link')).toHaveLength(16);
    expect(picture.querySelectorAll('path.wavelyne-echoreverb-mark')).toHaveLength(4);
    for (const stage of picture.querySelectorAll('.wavelyne-echoreverb-stage')) {
      expect(stage.getAttribute('data-apart')).toBe('true');
    }
    // The left side filled, the right hollow: shape as well as colour.
    const sides = [...picture.querySelectorAll('path.wavelyne-echoreverb-mark')].map((mark) =>
      mark.getAttribute('data-side'),
    );
    expect(sides).toEqual(['left', 'right', 'left', 'right']);
  });

  it('each four lines’ energy fills its meter, and is said', async () => {
    answers.echo_reverb_view = DEFAULT_VIEW;
    answers.device_readings = readings({
      [READINGS.delayMs]: 250,
      [READINGS.energy]: 0.5,
      [READINGS.energy + 1]: 0.25,
      [READINGS.energy + 2]: 0,
      [READINGS.energy + 3]: 1,
    });
    face();
    await settle();
    const levels = [0.5, 0.25, 0, 1];
    for (const [group, level] of levels.entries()) {
      const fill = screen.getByTestId(`echo-reverb-network-fill-${String(group)}`);
      expect(Number(fill.getAttribute('height'))).toBeCloseTo(
        meterBox(group, meterFill(level)).fillHeight,
        6,
      );
    }
    expect(Number(screen.getByTestId('echo-reverb-network-fill-2').getAttribute('height'))).toBe(0);
    const said = screen.getByTestId('echo-reverb-network-picture').getAttribute('aria-label') ?? '';
    expect(said).toContain('lines 1–4: −6.0 dB');
    expect(said).toContain('lines 9–12: −∞');
  });

  it('asked again when the mode, Warp or Density moves — and never for another knob', async () => {
    answers.echo_reverb_view = DEFAULT_VIEW;
    const { rerender } = face();
    await settle();
    const asked = () =>
      vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'echo_reverb_view')
        .length;
    const before = asked();
    const again = (over: Record<string, number>) =>
      rerender(
        <EchoReverbFace track={TRACK} device={DEVICE} params={controls(over)} onParam={vi.fn()} />,
      );
    again({ mix: 80, feedback: 90 });
    await settle();
    expect(asked()).toBe(before);
    again({ mix: 80, density: 20 });
    await settle();
    expect(asked()).toBe(before + 1);
    again({ mix: 80, density: 20, mode: 4 });
    await settle();
    expect(asked()).toBe(before + 2);
  });

  it('the geometry: rows in their groups, a link said once a pair, stages at their turns', () => {
    expect(yOfLine(4) - yOfLine(3)).toBeGreaterThan(yOfLine(3) - yOfLine(2));
    expect(yOfLine(15)).toBeLessThan(HEIGHT);
    expect(barEnd(2)).toBe(barEnd(1));
    expect(barEnd(Number.NaN)).toBe(barEnd(0));
    const swap = Array.from({ length: 16 }, (_, line) => line ^ 1);
    expect(linksOf(swap)).toHaveLength(8);
    expect(linksOf(Array.from({ length: 16 }, (_, line) => line))).toHaveLength(0);
    const built = stagesOf({ ...DEFAULT_VIEW, stages: 4, turn: 1, build: 0.16 });
    expect(built.map((stage) => stage.span)).toEqual([2, 4, 8, 16]);
    expect(built[3]?.turn).toBeCloseTo(0.16, 6);
    expect(stagesOf({ ...DEFAULT_VIEW, stages: 1, turn: 0 })[0]?.turn).toBeLessThan(APART);
    expect(wiringRevision(byId(controls()))).toBe(
      wiringRevision(byId(controls({ mix: 10, swell: 40 }))),
    );
  });
});

describe('⛔ the fleet’s rules', () => {
  /** Clicks every tab of the rail, running `then` on each. */
  function walk(then: () => void): void {
    then();
    for (const tab of within(screen.getByTestId('echo-reverb-sections')).getAllByRole('tab')) {
      fireEvent.click(tab);
      then();
    }
  }

  it('every toggle is the kit’s icon toggle (its pip, the four looks), and no inline cursor', () => {
    const { container } = face();
    walk(() => {
      for (const toggle of container.querySelectorAll('[aria-pressed]')) {
        expect(toggle.className).toBe('wavelyne-kit-cap');
        expect(toggle.querySelector('.wavelyne-kit-pip')).not.toBeNull();
      }
      for (const element of container.querySelectorAll<HTMLElement>('*')) {
        expect(element.style.cursor).toBe('');
      }
    });
  });

  it('its stylesheet is the themes’ tokens only, logical, with no cursor and no toggle look', () => {
    const css = stripComments(readFileSync(join(__dirname, 'echoreverb.css'), 'utf8'));
    expect(css).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
    expect(css).not.toMatch(/\b(?:rgb|rgba|hsl|hsla)\(/);
    expect(css).not.toMatch(/\b(?:margin|padding|border)-(?:left|right)\b|\b(?:left|right)\s*:/);
    expect(css).not.toMatch(/cursor\s*:/);
    // ⛔ TOGGLES UNDER THE POINTER (TASK-678): no toggle look of its own — the hold draws through
    // the kit's on state, so the kit's gray, white and green are the only ones.
    expect(css).not.toMatch(/aria-pressed|aria-checked|data-on|data-held/);
    expect(css).not.toMatch(/transition|animation/);
    // ⚠ The picture reads as the signal runs, left to right, in every language.
    expect(css).toMatch(/\.wavelyne-echoreverb-network > svg \{\s*direction: ltr;/);
  });

  it('no file of its names a cursor, asks :focus-visible, or turns anything in 3D', () => {
    for (const file of readdirSync(__dirname).filter((name) => /\.tsx?$/.test(name))) {
      if (file.endsWith('.test.tsx') || file.endsWith('.test.ts')) continue;
      const source = readFileSync(join(__dirname, file), 'utf8');
      expect(source, file).not.toMatch(/cursor\s*:/);
      expect(source, file).not.toMatch(/focus-visible/);
      expect(source, file).not.toMatch(/rotate[XY3]|perspective|matrix3d|translate3d/);
    }
  });

  it('every pressable thing is a real control with a name, and the tab shows its panel', () => {
    const { container } = face();
    walk(() => {
      for (const button of container.querySelectorAll('button')) {
        const named =
          (button.getAttribute('aria-label') ?? '').trim() !== '' ||
          (button.getAttribute('aria-labelledby') ?? '').trim() !== '' ||
          (button.textContent ?? '').trim() !== '';
        expect(named).toBe(true);
      }
      for (const tab of container.querySelectorAll('[role="tab"][aria-selected="true"]')) {
        const panel = container.querySelector(
          `#${CSS.escape(tab.getAttribute('aria-controls') ?? '')}`,
        );
        expect(panel?.getAttribute('role')).toBe('tabpanel');
      }
    });
  });

  it.each(['dark', 'light'] as const)(
    '%s theme: no WCAG 2.1 A or AA violation, live, every section open',
    async (theme) => {
      document.documentElement.dataset.theme = theme;
      answers.device_readings = readings({
        [READINGS.delayMs]: 250,
        [READINGS.decayS]: 3,
        [READINGS.energy]: 0.3,
      });
      answers.echo_reverb_view = DEFAULT_VIEW;
      try {
        const { container } = face();
        await settle();
        expect(await violations(container)).toEqual([]);
        for (const tab of within(screen.getByTestId('echo-reverb-sections')).getAllByRole('tab')) {
          fireEvent.click(tab);
          expect(await violations(container), tab.textContent ?? '').toEqual([]);
        }
      } finally {
        delete document.documentElement.dataset.theme;
      }
    },
    // ⚠ Axe over the face and each of its seven sections, in a theme.
    60_000,
  );

  /** [ink, ground, the least ratio, why]: text 4.5:1, a line or a state 3:1 (1.4.3, 1.4.11). */
  const PAIRS = [
    ['--color-display-ink', '--color-display-bg', 3, 'a line, a mark, a meter’s fill'],
    [
      '--color-display-label',
      '--color-display-bg',
      3,
      'a link, a stage left apart, a meter’s well',
    ],
    ['--color-primary-ink', '--color-cap-latched', 3, 'the held cap’s icon and edge'],
  ] as const;
  const dark = themeDeclarations('dark');
  const light = themeDeclarations('light');
  for (const theme of ['dark', 'light'] as const) {
    for (const [ink, ground, least, why] of PAIRS) {
      it(`${theme}: ${ink} on ${ground} ≥ ${String(least)}:1 — ${why}`, () => {
        const mapping = theme === 'dark' ? new Map<string, string>() : light;
        const fg = resolveColour(ink, dark, mapping);
        const bg = resolveColour(ground, dark, mapping);
        expect(fg, ink).not.toBeNull();
        expect(bg, ground).not.toBeNull();
        if (fg === null || bg === null) return;
        expect(contrastRatio(fg, bg)).toBeGreaterThanOrEqual(least);
      });
    }
  }
});
