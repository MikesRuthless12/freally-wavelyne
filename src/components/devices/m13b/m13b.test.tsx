/**
 * ⛔⛔ **THE FACES OF WAVELYNE VOICE CHANGER, REVERB, PLATE AND ROOM** — TASK-654. Each draws
 * every one of its controls (the registry's own list, `controls.fixture.json`, written by
 * `wavelyne_app::m13bview`'s test) in its groups, the detail behind a tab rail and an equaliser one
 * band at a time, so the panel's grid stands aside; each turns a control through the one door;
 * each draws its readings and curves from what the engine answered, and nothing before; its
 * toggles are the kit's (the four looks), no inline cursor, its colours the themes' tokens.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../../i18n';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { SpaceView } from '../../../bindings/SpaceView';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { resetFaces } from '../../../state/faces';
import { usePanels } from '../../../state/panels';
import { usePreferences } from '../../../state/preferences';
import { landParamChanged } from '../../../state/plugins';
import {
  contrastRatio,
  resolveColour,
  stripComments,
  themeDeclarations,
} from '../../../styles/tokens.parse';
import { violations } from '../../../test/axe';
import { OWN_CONTROLS } from '../ownControls';
import { valueFromTravel } from '../taper';

import { kindOf } from './controls';
import fixture from './controls.fixture.json';
import { decayPath, tonePath, yOfSeconds } from './curves';
import { LAYOUTS, placedIds } from './layouts';
import { READINGS, noteText, peakText, secondsText } from './readings';
import { M13B_FACES } from '.';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

vi.mock('../../../state/plugins', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  landParamChanged: vi.fn(),
}));

type Device = keyof typeof fixture;
const DEVICES = Object.keys(fixture) as Device[];

const TRACK = 'track-1';
const DEVICE = 'dev-1';

/** A device's controls as the panel holds them, each at its default unless `over` says. */
function controls(device: Device, over: Record<string, number> = {}): PanelParam[] {
  return (fixture[device].params as PanelParam[]).map((spec) => ({
    ...spec,
    value: over[spec.id] ?? spec.default,
  }));
}

/** Where a control sits in its device's list — the index `onParam` is sent. */
function indexOf(device: Device, id: string): number {
  return fixture[device].params.findIndex((spec) => spec.id === id);
}

/** ⚠ What the engine answers each command with, per test. */
let answers: Record<string, unknown>;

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

function face(device: Device, params = controls(device), onParam = vi.fn()) {
  const Face = M13B_FACES[device];
  if (Face === undefined) throw new Error(`no face for ${device}`);
  return render(<Face track={TRACK} device={DEVICE} params={params} onParam={onParam} />);
}

/** Every `param-…` test id now on screen. */
function seen(into: Set<string>): void {
  for (const element of document.querySelectorAll('[data-testid^="param-"]')) {
    const id = element.getAttribute('data-testid') ?? '';
    // ⚠ A segmented switch's own choices wear `param-<id>-<n>`; the switch is `param-<id>`.
    if (!/-list$/.test(id)) into.add(id.slice('param-'.length));
  }
}

/** Clicks every tab of `device`'s rail and every band of each banded section. */
function walkEverything(device: string, then: () => void): void {
  then();
  const rail = screen.queryByTestId(`${device}-sections`);
  if (rail === null) return;
  const count = within(rail).getAllByRole('tab').length;
  for (let at = 0; at < count; at += 1) {
    const tab = within(screen.getByTestId(`${device}-sections`)).getAllByRole('tab')[at];
    fireEvent.click(tab as HTMLElement);
    then();
    const bands = screen.queryByTestId(`${device}-band`);
    if (bands === null) continue;
    for (const band of within(bands).getAllByRole('radio')) {
      fireEvent.click(band);
      then();
    }
  }
}

describe('⛔ the layouts place every control exactly once', () => {
  it.each(DEVICES)('%s: its layout is its list', (device) => {
    const placed = placedIds(LAYOUTS[device] ?? { head: [], main: [], sections: [] });
    const ids = fixture[device].params
      .filter((spec) => !('retired' in spec && spec.retired))
      .map((spec) => spec.id);
    expect(new Set(placed).size, 'placed twice').toBe(placed.length);
    expect([...placed].sort()).toEqual([...ids].sort());
  });

  it('the four own their controls, so the panel’s grid stands aside', () => {
    for (const device of DEVICES) expect(OWN_CONTROLS.has(device)).toBe(true);
    expect(fixture.reverb.params).toHaveLength(129);
    expect(fixture.plate.params).toHaveLength(45);
    expect(fixture.voice_changer.params).toHaveLength(10);
  });

  it('a control is drawn as what it is: on/off a toggle, a short choice a switch, many a list', () => {
    const at = (device: Device, id: string) =>
      kindOf(controls(device)[indexOf(device, id)] as PanelParam);
    expect(at('reverb', 'freeze')).toBe('toggle');
    expect(at('reverb', 'era')).toBe('segmented');
    expect(at('reverb', 'mode')).toBe('dropdown');
    expect(at('reverb', 'size')).toBe('knob');
    expect(at('voice_changer', 'mode')).toBe('segmented');
    expect(at('plate', 'damper')).toBe('dropdown');
    expect(at('room', 'chamber')).toBe('dropdown');
    expect(at('room', 'mic_position')).toBe('segmented');
  });
});

describe('⛔ every control drawn, and reached through the one door', () => {
  it.each(DEVICES)('%s: every control is on its face, a tab or a band away', (device) => {
    face(device);
    expect(screen.getByTestId(`face-${device}`)).toBeTruthy();
    const found = new Set<string>();
    walkEverything(device, () => {
      seen(found);
    });
    const missing = fixture[device].params
      .filter((spec) => !('retired' in spec && spec.retired))
      .map((spec) => spec.id)
      .filter((id) => !found.has(id));
    expect(missing).toEqual([]);
  });

  it.each([
    ['voice_changer', 'pitch'],
    ['reverb', 'decay'],
    ['plate', 'decay'],
    ['room', 'mix'],
  ] as const)('%s: a turn of its main %s knob reaches the device', (device, id) => {
    const onParam = vi.fn();
    face(device, controls(device), onParam);
    const knob = within(screen.getByTestId(`${device}-main`)).getByTestId(`param-${id}`);
    fireEvent.keyDown(knob.querySelector('[role="slider"]') ?? knob, { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalled();
    const [index, value] = onParam.mock.calls.at(-1) as [number, number];
    expect(index).toBe(indexOf(device, id));
    // ⚠ A hundredth of the travel up, in the control's own units (its taper undone).
    const param = controls(device)[index] as PanelParam;
    expect(value).toBeCloseTo(valueFromTravel(param, param.travel + 0.01), 6);
    expect(value).toBeGreaterThan(param.value);
  });

  it('a switch, a segmented choice and a list each send their own value', () => {
    const onParam = vi.fn();
    face('reverb', controls('reverb'), onParam);
    fireEvent.click(screen.getByTestId('param-freeze'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('reverb', 'freeze'), 1);
    fireEvent.click(screen.getByTestId('param-era-2'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('reverb', 'era'), 2);
    fireEvent.click(screen.getByTestId('param-mode'));
    fireEvent.click(
      within(screen.getByTestId('param-mode-list')).getAllByRole('option')[5] as HTMLElement,
    );
    expect(onParam).toHaveBeenLastCalledWith(indexOf('reverb', 'mode'), 5);
  });

  it('⛔ the reverb’s freeze held is played, never written: the panel’s door is not used', () => {
    // ▶ It went through `onParam`: Freeze on at the press and off at the let-go, two edits, so
    // two undo steps for every hold, a dirty project and two messages to a room. A hold is a
    // performance: the engine plays the tail held (`device_hold`) and nothing is written, as
    // Wavelyne Echo Reverb's hold always did. The latched Freeze is the edit.
    const holds = () =>
      vi
        .mocked(callBackend)
        .mock.calls.filter(([command]) => command === 'device_hold')
        .map(([, args]) => args);
    const held = (on: boolean) => ({ track: TRACK, device: DEVICE, control: 'freeze', held: on });
    const onParam = vi.fn();
    const { unmount } = face('reverb', controls('reverb'), onParam);
    const hold = screen.getByTestId('reverb-hold-freeze');
    fireEvent.pointerDown(hold, { pointerId: 1 });
    expect(holds().at(-1)).toEqual(held(true));
    // ⚠ Held, the cap is on: the kit's own on state, like every toggle.
    expect(hold.getAttribute('aria-pressed')).toBe('true');
    fireEvent.pointerUp(hold, { pointerId: 1 });
    expect(holds().at(-1)).toEqual(held(false));
    expect(hold.getAttribute('aria-pressed')).toBe('false');
    fireEvent.keyDown(hold, { key: ' ' });
    fireEvent.keyDown(hold, { key: ' ', repeat: true });
    expect(holds().at(-1)).toEqual(held(true));
    fireEvent.keyUp(hold, { key: ' ' });
    expect(holds().at(-1)).toEqual(held(false));
    expect(holds()).toHaveLength(4);
    // ⚠ And it lets go when the face goes away with the hand still down.
    fireEvent.pointerDown(hold, { pointerId: 2 });
    unmount();
    expect(holds().map((args) => (args as { held: boolean }).held)).toEqual([
      true,
      false,
      true,
      false,
      true,
      false,
    ]);
    expect(onParam).not.toHaveBeenCalled();

    vi.mocked(callBackend).mockClear();
    face('reverb', controls('reverb', { freeze: 1 }), onParam);
    const latched = screen.getByTestId('reverb-hold-freeze');
    expect(latched).toBeDisabled();
    fireEvent.pointerDown(latched, { pointerId: 1 });
    fireEvent.pointerUp(latched, { pointerId: 1 });
    expect(holds()).toEqual([]);
    expect(onParam).not.toHaveBeenCalled();
  });

  it('a band switch shows that band’s controls and sends nothing itself', () => {
    const onParam = vi.fn();
    face('reverb', controls('reverb'), onParam);
    fireEvent.click(screen.getByTestId('reverb-tab-postEq'));
    expect(screen.getByTestId('param-band1_gain')).toBeTruthy();
    fireEvent.click(screen.getByTestId('reverb-band-4'));
    expect(screen.queryByTestId('param-band1_gain')).toBeNull();
    expect(screen.getByTestId('param-band4_gain')).toBeTruthy();
    expect(screen.getByTestId('param-auto_gain')).toBeTruthy();
    expect(onParam).not.toHaveBeenCalled();
  });
});

describe('⛔ the readings are the engine’s, from their own places, and nothing before', () => {
  it('the places are the Rust side’s own (`m13b_readings`, carried by the fixture)', () => {
    for (const device of DEVICES) {
      expect(READINGS[device]).toEqual(fixture[device].readings);
    }
  });

  it.each(DEVICES)('%s: no figures, no curves, until the engine answers', async (device) => {
    face(device);
    await settle();
    expect(screen.queryByTestId(`${device}-live`)).toBeNull();
    expect(document.querySelector('svg[role="img"]')).toBeNull();
  });

  it('the reverb’s figures say what it measured', async () => {
    const slot = READINGS.reverb;
    const readings = [0, 0, 0, 0, 0, 0, 0, 0];
    readings[slot.rt60] = 2.5;
    readings[slot.inPeak] = 0.5;
    readings[slot.outPeak] = 0.25;
    readings[slot.dynamicsDb] = -3;
    readings[slot.gate] = 1;
    answers.device_readings = readings;
    face('reverb');
    await settle();
    expect(screen.getByTestId('reverb-rt60').textContent).toBe('2.50 s');
    expect(screen.getByTestId('reverb-in').textContent).toBe(peakText(0.5));
    expect(screen.getByTestId('reverb-out').textContent).toBe('−12.0 dB');
    expect(screen.getByTestId('reverb-dynamics').textContent).toBe('−3.0 dB');
    expect(screen.getByTestId('reverb-gate').textContent).toBe('100 %');
  });

  it('the room lights its clip LEDs only when it clipped, each with its word', async () => {
    const slot = READINGS.room;
    const readings = [0, 0, 0, 0, 0, 0, 0, 0];
    readings[slot.inPeak] = 1.4;
    readings[slot.inClip] = 1;
    readings[slot.rt60] = 1.1;
    answers.device_readings = readings;
    face('room');
    await settle();
    expect(screen.getByTestId('room-clip-in').getAttribute('data-state')).toBe('stop');
    expect(screen.getByTestId('room-clip-out').getAttribute('data-state')).toBe('off');
    expect(screen.getByTestId('room-clip-in').textContent).not.toBe('');
    expect(screen.getByTestId('room-rt60').textContent).toBe(secondsText(1.1));
  });

  it('the voice changer says the pitch heard and sung, as notes, and the scale’s keys', async () => {
    const slot = READINGS.voice_changer;
    const readings = [0, 0, 0, 0, 0, 0, 0, 0];
    readings[slot.heardHz] = 220;
    readings[slot.sungHz] = 329.63;
    readings[slot.shift] = 7;
    readings[slot.voiced] = 1;
    readings[slot.key] = -1;
    readings[slot.latencyMs] = 40.8;
    readings[slot.note] = 64;
    answers.device_readings = readings;
    answers.voice_changer_scale = [
      true,
      false,
      true,
      false,
      true,
      true,
      false,
      true,
      false,
      true,
      false,
      true,
    ];
    face('voice_changer', controls('voice_changer', { mode: 1, scale: 0 }));
    await settle();
    expect(screen.getByTestId('voice-changer-heard').textContent).toBe('A3');
    expect(screen.getByTestId('voice-changer-sung').textContent).toBe(noteText(64));
    expect(screen.getByTestId('voice-changer-shift').textContent).toBe('+7.0 st');
    expect(screen.getByTestId('voice-changer-key').textContent).toBe('—');
    expect(screen.getByTestId('voice-changer-voiced').getAttribute('data-state')).toBe('on');
    // E (pitch class 4) is kept and being sung; C# (1) is not kept.
    expect(screen.getByTestId('voice-changer-key-4').getAttribute('data-sung')).toBe('true');
    expect(screen.getByTestId('voice-changer-key-4').getAttribute('data-kept')).toBe('true');
    expect(screen.getByTestId('voice-changer-key-1').getAttribute('data-kept')).toBe('false');
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('voice_changer_scale', {
      root: 0,
      scale: 0,
    });
  });

  it('the voice’s trace draws what was read, and stands still under reduced motion', async () => {
    vi.useFakeTimers();
    try {
      const slot = READINGS.voice_changer;
      const readings = [0, 0, 0, 0, 0, 0, 0, 0];
      readings[slot.heardHz] = 220;
      readings[slot.sungHz] = 220;
      readings[slot.voiced] = 1;
      readings[slot.key] = -1;
      readings[slot.note] = 57;
      answers.device_readings = readings;
      const { unmount } = face('voice_changer');
      // ⚠ The readings land first (one act), then the trace reads them as it polls (another).
      await act(async () => {
        await vi.advanceTimersByTimeAsync(0);
      });
      await act(async () => {
        await vi.advanceTimersByTimeAsync(400);
      });
      expect(screen.getByTestId('voice-changer-trace-sung').getAttribute('d')).toMatch(/^M/);
      unmount();
      usePreferences.setState((state) => ({ motion: { ...state.motion, reduce: 'reduce' } }));
      face('voice_changer');
      await act(async () => {
        await vi.advanceTimersByTimeAsync(400);
      });
      expect(screen.queryByTestId('voice-changer-trace')).toBeNull();
      expect(screen.getByTestId('voice-changer-sung')).toBeTruthy();
    } finally {
      usePreferences.setState((state) => ({ motion: { ...state.motion, reduce: 'followSystem' } }));
      vi.useRealTimers();
    }
  });
});

/** A space's curves as the device answers them: a 2 s middle, its top dying faster. */
function view(held = false): SpaceView {
  const hz = Array.from({ length: 96 }, (_, at) => 20 * 1000 ** (at / 95));
  return {
    hz,
    decayS: hz.map((each) => (held ? null : each < 4_000 ? 2 : 0.8)),
    toneDb: hz.map((each) => (each < 200 ? -6 : 0)),
  };
}

describe('⛔ the curves are the device’s own answer', () => {
  // ⚠ The words the pictures are said in, as the catalogues hold them once this face's fragment
  // is merged — so the numbers are asserted whether it has been or not.
  beforeAll(() => {
    i18n.addResource('en', 'translation', 'm13bFaces.decayAt', '{{decay}} at {{hz}}');
    i18n.addResource('en', 'translation', 'm13bFaces.toneAt', '{{level}} at {{hz}}');
  });

  it.each([
    ['reverb', 'reverb_view'],
    ['plate', 'plate_view'],
    ['room', 'room_view'],
  ] as const)('%s: drawn from %s, said in numbers', async (device, command) => {
    answers[command] = view();
    face(device);
    await settle();
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith(command, { track: TRACK, device: DEVICE });
    expect(screen.getByTestId(`${device}-curves-decay-path`).getAttribute('d')).toBe(
      decayPath(view()),
    );
    expect(screen.getByTestId(`${device}-curves-tone-path`).getAttribute('d')).toBe(
      tonePath(view()),
    );
    expect(screen.getByTestId(`${device}-curves-decay`).getAttribute('aria-label')).toContain(
      '2.00 s',
    );
  });

  it('asked again when a control moves, never on a render that moved nothing', async () => {
    answers.reverb_view = view();
    const { rerender } = face('reverb');
    await settle();
    const asked = () =>
      vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'reverb_view').length;
    const before = asked();
    const Face = M13B_FACES.reverb;
    if (Face === undefined) throw new Error('no reverb face');
    rerender(<Face track={TRACK} device={DEVICE} params={controls('reverb')} onParam={vi.fn()} />);
    await settle();
    expect(asked()).toBe(before);
    rerender(
      <Face
        track={TRACK}
        device={DEVICE}
        params={controls('reverb', { decay: 4 })}
        onParam={vi.fn()}
      />,
    );
    await settle();
    expect(asked()).toBe(before + 1);
  });

  it('a decay that never ends is drawn along the top and said', async () => {
    answers.reverb_view = view(true);
    face('reverb');
    await settle();
    expect(screen.getByTestId('reverb-curves-held').getAttribute('d')).toMatch(/^M0\.0 0\.0/);
    expect(screen.getByTestId('reverb-curves-decay-path').getAttribute('d')).toBe('');
  });

  it('a decay sits on a log axis: 1 s above 0.5 s, the top at the top', () => {
    expect(yOfSeconds(5, 5)).toBeCloseTo(0);
    expect(yOfSeconds(1, 5)).toBeLessThan(yOfSeconds(0.5, 5));
  });
});

describe('⛔ the reverb set from an impulse-response file', () => {
  it('the dialog’s match lands on the panel, as one step, and says so', async () => {
    const changed = { seam: {}, panel: null };
    vi.mocked(callBackendResult).mockResolvedValue({ value: changed });
    face('reverb');
    fireEvent.click(screen.getByTestId('reverb-tab-match'));
    fireEvent.click(screen.getByTestId('reverb-match-pick'));
    await settle();
    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith('reverb_match_impulse', {
      track: TRACK,
      device: DEVICE,
    });
    expect(vi.mocked(landParamChanged)).toHaveBeenCalledWith(DEVICE, changed);
    expect(screen.getByTestId('reverb-match-said').getAttribute('data-ok')).toBe('true');
  });

  it('a cancelled dialog changes nothing and says nothing', async () => {
    vi.mocked(callBackendResult).mockResolvedValue({ value: null });
    face('reverb');
    fireEvent.click(screen.getByTestId('reverb-tab-match'));
    fireEvent.click(screen.getByTestId('reverb-match-pick'));
    await settle();
    expect(vi.mocked(landParamChanged)).not.toHaveBeenCalled();
    expect(screen.queryByTestId('reverb-match-said')).toBeNull();
  });

  it('a sweep is refused in the producer’s words', async () => {
    vi.mocked(callBackendResult).mockResolvedValue({ error: 'impulse:notAnImpulse' });
    face('reverb');
    fireEvent.click(screen.getByTestId('reverb-tab-match'));
    fireEvent.click(screen.getByTestId('reverb-match-pick'));
    await settle();
    const said = screen.getByTestId('reverb-match-said');
    expect(said.getAttribute('data-ok')).toBe('false');
    expect(said.textContent).not.toContain('impulse:');
    expect(vi.mocked(landParamChanged)).not.toHaveBeenCalled();
  });
});

describe('⛔ the fleet’s rules', () => {
  it('every toggle is the kit’s icon toggle (its pip, the four looks), and no inline cursor', () => {
    for (const device of DEVICES) {
      const { container, unmount } = face(device);
      walkEverything(device, () => {
        for (const toggle of container.querySelectorAll('[aria-pressed]')) {
          expect(toggle.className).toBe('wavelyne-kit-cap');
          expect(toggle.querySelector('.wavelyne-kit-pip')).not.toBeNull();
        }
        for (const element of container.querySelectorAll<HTMLElement>('*')) {
          expect(element.style.cursor).toBe('');
        }
      });
      unmount();
    }
  });

  it('their stylesheet is the themes’ tokens only, logical, with no cursor and no toggle look', () => {
    const css = stripComments(readFileSync(join(__dirname, 'm13b.css'), 'utf8'));
    expect(css).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
    expect(css).not.toMatch(/\b(?:rgb|rgba|hsl|hsla)\(/);
    expect(css).not.toMatch(/\b(?:margin|padding|border)-(?:left|right)\b|\b(?:left|right)\s*:/);
    expect(css).not.toMatch(/cursor\s*:/);
    expect(css).not.toMatch(/aria-pressed|aria-checked|data-on/);
    // ⚠ The pictures read low to high, left to right, in every language.
    expect(css).toMatch(/\.wavelyne-m13b-plot svg,\s*\.wavelyne-m13b-trace \{\s*direction: ltr;/);
  });

  it('no file of theirs names a cursor, asks :focus-visible, or turns anything in 3D', () => {
    for (const file of readdirSync(__dirname).filter((name) => /\.tsx?$/.test(name))) {
      if (file.endsWith('.test.tsx') || file.endsWith('.test.ts')) continue;
      const source = readFileSync(join(__dirname, file), 'utf8');
      expect(source, file).not.toMatch(/cursor\s*:/);
      expect(source, file).not.toMatch(/focus-visible/);
      expect(source, file).not.toMatch(/rotate[XY3]|perspective|matrix3d|translate3d/);
    }
  });

  it('every pressable thing is a real control with a name, and the tab shows its panel', () => {
    for (const device of DEVICES) {
      const { container, unmount } = face(device);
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
      unmount();
    }
  });

  it.each(['dark', 'light'] as const)(
    '%s theme: no WCAG 2.1 A or AA violation on any face, live, every section open',
    async (theme) => {
      document.documentElement.dataset.theme = theme;
      answers.device_readings = [1, 0.5, 0.25, 0, 1, 0.1, 30, 60];
      answers.reverb_view = view();
      answers.plate_view = view();
      answers.room_view = view();
      answers.voice_changer_scale = Array.from({ length: 12 }, (_, at) => at % 2 === 0);
      try {
        for (const device of DEVICES) {
          const { container, unmount } = face(device);
          await settle();
          expect(await violations(container), device).toEqual([]);
          const rail = screen.queryByTestId(`${device}-sections`);
          for (const tab of rail === null ? [] : within(rail).getAllByRole('tab')) {
            fireEvent.click(tab);
            expect(await violations(container), `${device} ${tab.textContent ?? ''}`).toEqual([]);
          }
          unmount();
        }
      } finally {
        delete document.documentElement.dataset.theme;
      }
    },
    // ⚠ Axe over four faces and every one of their sections, in a theme: tens of runs.
    60_000,
  );

  /** [ink, ground, the least ratio, why]: text 4.5:1, a line or a state 3:1 (1.4.3, 1.4.11). */
  const PAIRS = [
    ['--color-display-ink', '--color-display-bg', 3, 'a decay, a tone, the voice sung'],
    ['--color-display-label', '--color-display-bg', 3, 'the voice heard, the grid'],
    ['--color-text-3', '--color-well', 4.5, 'a key the scale leaves out'],
    ['--color-text', '--color-well', 4.5, 'a key the scale keeps'],
    ['--color-on-primary', '--color-primary', 4.5, 'the note being sung'],
    ['--color-text-2', '--color-well', 3, 'a kept key’s edge'],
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
