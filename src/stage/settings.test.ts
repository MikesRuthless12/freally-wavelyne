/**
 * ⛔ The stage's own settings (TASK-373, TASK-374): Handscore's key labels and finger numbers, a
 * left-handed player and each neck's fret wire, kept on this machine in Wavelyne's preferences
 * document — every key named, no numbers until asked, right-handed, every neck its own wire
 * (Handscore's defaults: the owner's 2026-10-12 *"every key is named"*, FR-019's aids off, FR-068's
 * built wire) — and a hand-edited document read back as the defaults, never as a stage told
 * nonsense.
 */

import { beforeEach, describe, expect, it } from 'vitest';

import { KEY_LABELS, QUALITY_PREFS } from '../score/state/prefs';
import {
  DEFAULTS,
  parsePreferences,
  resetPreferencesForTest,
  usePreferences,
} from '../state/preferences';
import {
  setFingerNumbers,
  setFretWire,
  setKeyLabels,
  setKitLeftHanded,
  setLeftHanded,
  setQuality,
  setSkinTone,
  wireOf,
} from './settings';

beforeEach(() => {
  resetPreferencesForTest();
});

/** The defaults, with `patch`. */
const kept = (patch: object) => ({ ...DEFAULTS.stage, ...patch });

describe('the stage’s settings, kept on this machine (TASK-373)', () => {
  it('names every key and shows no finger numbers until asked', () => {
    expect(DEFAULTS.stage).toEqual({
      keyLabels: 'all',
      fingerNumbers: false,
      leftHanded: false,
      fretWire: {},
      // ⛔ TASK-376: a right-handed drummer until asked.
      kitLeftHanded: false,
      // ⛔ TASK-377: Auto's probe, and Handscore's middle skin tone.
      quality: 'auto',
      skinTone: 3,
    });
    expect(usePreferences.getState().stage).toEqual(DEFAULTS.stage);
    expect(KEY_LABELS).toEqual(['all', 'white', 'off']);
  });

  it('reads back what was kept, and anything else as its default', () => {
    expect(parsePreferences({ stage: { keyLabels: 'white', fingerNumbers: true } }).stage).toEqual(
      kept({ keyLabels: 'white', fingerNumbers: true }),
    );
    for (const rubbish of [null, 'all', 7, [], { keyLabels: 'some', fingerNumbers: 'yes' }]) {
      expect(parsePreferences({ stage: rubbish }).stage, JSON.stringify(rubbish)).toEqual(
        DEFAULTS.stage,
      );
    }
    // ⚠ Field by field: one good value is kept beside a bad one.
    expect(parsePreferences({ stage: { keyLabels: 'off', fingerNumbers: 1 } }).stage).toEqual(
      kept({ keyLabels: 'off' }),
    );
  });

  it('changes one and keeps the other', () => {
    setKeyLabels('white');
    expect(usePreferences.getState().stage).toEqual(kept({ keyLabels: 'white' }));
    setFingerNumbers(true);
    expect(usePreferences.getState().stage).toEqual(
      kept({ keyLabels: 'white', fingerNumbers: true }),
    );
    setKeyLabels('off');
    expect(usePreferences.getState().stage).toEqual(
      kept({ keyLabels: 'off', fingerNumbers: true }),
    );
  });
});

describe('⛔ the guitars’ settings, kept on this machine (TASK-374)', () => {
  it('holds a guitar left-handed when asked, and right-handed by default', () => {
    setLeftHanded(true);
    expect(usePreferences.getState().stage.leftHanded).toBe(true);
    expect(parsePreferences({ stage: { leftHanded: true } }).stage.leftHanded).toBe(true);
    // ⚠ `=== true`: right-handed is the default, and a `"yes"` is not a yes.
    for (const rubbish of ['yes', 1, null])
      expect(parsePreferences({ stage: { leftHanded: rubbish } }).stage.leftHanded).toBe(false);
  });

  it('keeps each neck’s fret wire apart, the built wire where none was chosen', () => {
    expect(wireOf(usePreferences.getState().stage, 'electric')).toBeNull();
    setFretWire('electric', { profile: 'jumbo', material: 'stainlessSteel' });
    setFretWire('pluckBass5', { profile: 'vintage', material: 'nickelSilver' });
    const stage = usePreferences.getState().stage;
    expect(wireOf(stage, 'electric')).toEqual({ profile: 'jumbo', material: 'stainlessSteel' });
    expect(wireOf(stage, 'pluckBass5')).toEqual({ profile: 'vintage', material: 'nickelSilver' });
    expect(wireOf(stage, 'pluckBass')).toBeNull();
    expect(wireOf(stage, 'rock')).toBeNull();
    // ⚠ A neck that does not offer the choice keeps its own, whatever is kept.
    expect(wireOf(stage, 'guitar')).toBeNull();
  });

  it('reads back only a wire the stage has, on a neck that offers one', () => {
    const read = parsePreferences({
      stage: {
        fretWire: {
          rock: { profile: 'narrowTall', material: 'stainlessSteel' },
          electric: { profile: 'huge', material: 'nickelSilver' },
          pluckBass: { profile: 'jumbo', material: 'gold' },
          guitar: { profile: 'jumbo', material: 'nickelSilver' },
          uprightBass: { profile: 'jumbo', material: 'nickelSilver' },
        },
      },
    }).stage;
    expect(read.fretWire).toEqual({ rock: { profile: 'narrowTall', material: 'stainlessSteel' } });
    for (const rubbish of [null, 'jumbo', [], 3])
      expect(parsePreferences({ stage: { fretWire: rubbish } }).stage.fretWire).toEqual({});
  });
});

describe('⛔ the drummer’s hand, kept on this machine (TASK-376)', () => {
  it('seats a left-handed drummer when asked, right-handed by default, apart from the guitarist', () => {
    expect(DEFAULTS.stage.kitLeftHanded).toBe(false);
    setKitLeftHanded(true);
    expect(usePreferences.getState().stage).toEqual(kept({ kitLeftHanded: true }));
    // ⚠ Its own: a left-handed guitarist may drum right-handed.
    expect(usePreferences.getState().stage.leftHanded).toBe(false);
    expect(parsePreferences({ stage: { kitLeftHanded: true } }).stage.kitLeftHanded).toBe(true);
    for (const rubbish of ['yes', 1, null])
      expect(parsePreferences({ stage: { kitLeftHanded: rubbish } }).stage.kitLeftHanded).toBe(
        false,
      );
  });
});

describe('⛔ the stage’s quality and the hands’ skin, kept on this machine (TASK-377)', () => {
  it('probes on Auto and wears the third tone until asked, then keeps what was chosen', () => {
    expect(QUALITY_PREFS).toEqual(['auto', 'high', 'medium', 'low']);
    setQuality('low');
    setSkinTone(6);
    expect(usePreferences.getState().stage).toEqual(kept({ quality: 'low', skinTone: 6 }));
    const read = parsePreferences({ stage: { quality: 'medium', skinTone: 1 } }).stage;
    expect([read.quality, read.skinTone]).toEqual(['medium', 1]);
  });

  it('reads a quality or a tone the stage has none of as its default', () => {
    for (const quality of ['ultra', 1, null])
      expect(parsePreferences({ stage: { quality } }).stage.quality).toBe('auto');
    for (const skinTone of [0, 7, 2.5, '4', null])
      expect(parsePreferences({ stage: { skinTone } }).stage.skinTone).toBe(3);
  });
});
