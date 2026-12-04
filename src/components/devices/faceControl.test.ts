/**
 * ⛔⛔ **ONE OF EACH HELPER THE FACES SHARE** (*never two of the same*; the gates of M12–M14).
 *
 * ▶ The faces were built by family, and each family wrote its own of the same small things: the
 * device's controls by id (ten copies), what a control is drawn as (nine, with five different
 * limits, two of them measuring the language in use), a shown device's readings (four). These
 * hold the one copy of each: by reading every source under this folder, by each family's own
 * name for a helper being the shared one, and by the fold having changed what no face draws.
 */

import { beforeAll, describe, expect, it } from 'vitest';

// ⚠ The catalogues: the rule measures a choice in every language, once i18next has started.
import i18n from '../../i18n';

import type { PanelParam } from '../../bindings/PanelParam';
import { panelParam } from '../../test/devices';

import { choiceControlKind, SEGMENT_ROOM, type SegmentRoom } from './choices';
import DYNAMICS from './dynfaces.fixture.json';
import * as echoReverb from './echoreverb/controls';
import ECHO_REVERB from './echoreverb/controls.fixture.json';
import { controlsById, isOn, isSwitch, kindOf, useControlsById, valueOf } from './faceControl';
import * as shown from './faceReadings';
import * as flagship from './flagship/controls';
import * as flagshipReadings from './flagship/useDeviceReadings';
import M12_FLAGSHIP from './m12faces/panels.fixture.json';
import * as m13b from './m13b/controls';
import M13_ROOMS from './m13b/controls.fixture.json';
import * as m13c from './m13c/controls';
import M13_TOOLS from './m13c/controls.fixture.json';
import * as shaperLive from './shaper/live';
import * as wavetable from './wavetable/face';

/** Every source under this folder that is not a test, by its path from here. */
const SOURCES = import.meta.glob<string>(['./**/*.{ts,tsx}', '!./**/*.test.{ts,tsx}'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** The sources matching `pattern`, but for `home`. */
function elsewhere(pattern: RegExp, home: string): string[] {
  return Object.entries(SOURCES)
    .filter(([path, text]) => path !== home && pattern.test(text))
    .map(([path]) => path)
    .sort();
}

describe('one of each helper the faces share', () => {
  it('reads this folder’s sources', () => {
    expect(Object.keys(SOURCES)).toContain('./choices.ts');
    expect(Object.keys(SOURCES).length).toBeGreaterThan(100);
  });

  it('⛔ what a control is drawn as is decided in choices.ts alone', () => {
    // ⚠ A switch is two choices, the first `Off`; a segmented switch a few short ones. Neither
    // test, nor a limit of its own, may be written anywhere else.
    expect(elsewhere(/choices\[0\] === 'Off'/, './choices.ts')).toEqual([]);
    expect(elsewhere(/const (SEGMENTS|SHORT) = \d|SEGMENTED_LETTERS/, './choices.ts')).toEqual([]);
    expect(elsewhere(/measured: '/, './choices.ts')).toEqual([]);
  });

  it('⛔ a device’s controls are put by id in faceControl.ts alone', () => {
    expect(elsewhere(/\[param\.id, \{ param, index \}\]/, './faceControl.ts')).toEqual([]);
  });

  it('⛔ a face’s readings are read, and its device marked shown, in faceReadings.ts alone', () => {
    expect(elsewhere(/function readingAt\b/, './faceReadings.ts')).toEqual([]);
    expect(elsewhere(/\bshowFace\(/, './faceReadings.ts')).toEqual([]);
  });

  it('⛔ each family’s own name for a helper is the shared one itself', () => {
    expect(flagship.isSwitch).toBe(isSwitch);
    expect(echoReverb.byId).toBe(controlsById);
    expect(m13b.byId).toBe(controlsById);
    expect(m13c.useFound).toBe(useControlsById);
    expect(wavetable.useById).toBe(useControlsById);
    expect(echoReverb.isOn).toBe(isOn);
    expect(m13b.isOn).toBe(isOn);
    expect(m13c.isOn).toBe(isOn);
    expect(echoReverb.valueOf).toBe(valueOf);
    expect(m13b.valueOf).toBe(valueOf);
    expect(wavetable.valueOf).toBe(valueOf);
    expect(flagshipReadings.readingAt).toBe(shown.readingAt);
    expect(shaperLive.readingAt).toBe(shown.readingAt);
    expect(flagshipReadings.useDeviceReadings).toBe(shown.useShownReadings);
  });

  it('finds a device’s controls by id, each with its place', () => {
    const params = [panelParam('mix', 0.25), panelParam('crack', 1, ['Off', 'On'])];
    const byId = controlsById(params);
    expect(byId.get('crack')).toEqual({ param: params[1], index: 1 });
    expect(valueOf(byId, 'mix')).toBe(0.25);
    expect(valueOf(byId, 'gone', 7)).toBe(7);
    expect(isOn(byId.get('crack')?.param)).toBe(true);
    expect(isOn(byId.get('gone')?.param)).toBe(false);
  });

  it('reads one reading by its slot, and nothing for what cannot be drawn', () => {
    expect(shown.readingAt([1, Number.NaN, Infinity], 0)).toBe(1);
    expect(shown.readingAt([1, Number.NaN, Infinity], 1)).toBeNull();
    expect(shown.readingAt([1, Number.NaN, Infinity], 2)).toBeNull();
    expect(shown.readingAt([1], 4)).toBeNull();
    expect(shown.readingAt(null, 0)).toBeNull();
    expect(shown.readingAt(undefined, 0)).toBeNull();
  });
});

describe('what a face draws a control as', () => {
  /** Erosion Clock’s three choices under their shipped keys: Sync is Синхронизация in Russian. */
  const clock = panelParam('clock', 0, ['Free', 'Sync', 'Per Note'], {
    choiceKeys: ['free', 'sync', 'perNote'],
  });

  beforeAll(async () => {
    await i18n.changeLanguage('en');
  });

  it('⛔ the rule reads every language: short in English is not enough', () => {
    expect(choiceControlKind(clock)).toBe('dropdown');
    expect(kindOf(clock)).toBe('dropdown');
  });

  it('keeps the rest of the rule', () => {
    expect(kindOf(panelParam('crack', 0, ['Off', 'On']))).toBe('toggle');
    expect(isSwitch(panelParam('crack', 0, ['Off', 'On']))).toBe(true);
    expect(isSwitch(panelParam('pair', 0, ['A', 'B']))).toBe(false);
    expect(kindOf(panelParam('level', 0))).toBe('knob');
    expect(kindOf(panelParam('five', 0, ['A', 'B', 'C', 'D', 'E']))).toBe('segmented');
    expect(kindOf(panelParam('six', 0, ['A', 'B', 'C', 'D', 'E', 'F']))).toBe('dropdown');
  });

  it('a room is each choice’s share, all of them between them, or both', () => {
    const three = panelParam('three', 0, ['Twelve Wide.', 'Short', 'Mid']);
    const english = (room: Omit<SegmentRoom, 'measured'>) =>
      choiceControlKind(three, { ...room, measured: 'english' });
    expect(english({ each: 12 })).toBe('segmented');
    expect(english({ each: 11 })).toBe('dropdown');
    expect(english({ together: 20 })).toBe('segmented');
    expect(english({ together: 19 })).toBe('dropdown');
    expect(english({ each: 12, together: 19 })).toBe('dropdown');
  });

  it('⛔ a room measured in the language in use follows it (the two M12 families’ way)', async () => {
    // ⚠ What those faces did before the fold, kept: THE LOOK settles it (TASK-679C).
    expect(choiceControlKind(clock, SEGMENT_ROOM.m12Flagship)).toBe('segmented');
    await i18n.changeLanguage('ru');
    try {
      expect(choiceControlKind(clock, SEGMENT_ROOM.m12Flagship)).toBe('dropdown');
      // ⚠ …where a room measured in English does not.
      expect(choiceControlKind(clock, SEGMENT_ROOM.m13Tools)).toBe('segmented');
    } finally {
      await i18n.changeLanguage('en');
    }
  });
});

describe('⛔ the fold changed what no face draws', () => {
  // ▶ Each family’s own rule, as it stood before the fold, over every choice control of the
  // faces’ fixtures: the one function at that family’s room answers the same for every one.
  type Was = (param: PanelParam) => boolean;
  const each =
    (limit: number): Was =>
    (param) =>
      param.choices.length <= 5 && param.choices.every((choice) => choice.length <= limit);
  const together36: Was = (param) =>
    param.choices.length <= 5 &&
    param.choices.reduce((sum, choice) => sum + choice.length, 0) <= 36;

  /** A fixture’s devices, each a list of controls. */
  function devicesOf(fixture: unknown): [string, PanelParam[]][] {
    return Object.entries(fixture as Record<string, unknown>).flatMap(([device, held]) => {
      const params = Array.isArray(held) ? held : (held as { params?: unknown }).params;
      if (!Array.isArray(params)) return [];
      // ⚠ An older fixture holds no choice keys: then each choice is measured by its English.
      const whole = (params as Partial<PanelParam>[]).map(
        (param) => ({ ...param, choiceKeys: param.choiceKeys ?? [] }) as PanelParam,
      );
      return [[device, whole] as const];
    });
  }

  const FAMILIES: [string, unknown, Was, (param: PanelParam) => string][] = [
    ['Wavelyne Echo Reverb', ECHO_REVERB, together36, echoReverb.kindOf],
    ['M13 rooms', M13_ROOMS, together36, m13b.kindOf],
    ['M13 tools', M13_TOOLS, each(12), m13c.kindOf],
    ['M12 flagship', M12_FLAGSHIP, each(9), (p) => kindOf(p, SEGMENT_ROOM.m12Flagship)],
    ['M12 dynamics', DYNAMICS, each(10), (p) => kindOf(p, SEGMENT_ROOM.m12Dynamics)],
  ];

  beforeAll(async () => {
    await i18n.changeLanguage('en');
  });

  it.each(FAMILIES)('%s', (_family, fixture, was, now) => {
    const devices = devicesOf(fixture);
    expect(devices.length).toBeGreaterThan(0);
    let seen = 0;
    for (const [device, params] of devices) {
      for (const param of params) {
        if (param.choices.length === 0) continue;
        if (param.choices.length === 2 && param.choices[0] === 'Off') continue;
        seen += 1;
        expect(`${device}.${param.id}: ${now(param)}`).toBe(
          `${device}.${param.id}: ${was(param) ? 'segmented' : 'dropdown'}`,
        );
      }
    }
    expect(seen).toBeGreaterThan(0);
  });

  it('the rest name their rooms: M13’s flagship faces, the Shaper, the Wavetable', () => {
    const wide = panelParam('wide', 0, ['Ten Wide..', 'Short']);
    const wider = panelParam('wider', 0, ['Thirteen Wide', 'Short']);
    expect(flagship.isSegmented(wider)).toBe(true);
    expect(flagship.isSegmented(panelParam('w', 0, ['Fourteen Wide.', 'Short']))).toBe(false);
    expect(kindOf(wide, SEGMENT_ROOM.shaper)).toBe('segmented');
    expect(kindOf(wider, SEGMENT_ROOM.shaper)).toBe('dropdown');
    expect(wavetable.kindOf(panelParam('n', 0, ['Nine Wide', 'Short']))).toBe('segmented');
    expect(wavetable.kindOf(wide)).toBe('dropdown');
  });
});
