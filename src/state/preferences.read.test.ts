/**
 * The READ_KEYS gate — **every stored preference is read by something.**
 *
 * ⛔ TRAP 8, from `HANDOFF.md`: *"a parameter nobody reads is decorative and
 * nobody can tell by looking."* Freally MIDI Master shipped authored-but-unread
 * dataset keys three times, and the fix is this gate rather than vigilance. A
 * preference nothing reads is a control that does nothing — the checkbox moves,
 * the file changes, and the application behaves identically.
 *
 * It also holds the other half: **the document is untrusted input.** A settings
 * file gets hand-edited, half-synced between machines and truncated by a
 * process that died, and every one of those has to come back as defaults rather
 * than as a crash three components away.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it } from 'vitest';

import { isTestFile, walk } from '../test/files';

import { declarationsIn, readTokensCss } from '../styles/tokens.parse';

import {
  DEFAULTS,
  PANEL_IDS,
  SPLIT_IDS,
  parsePreferences,
  resetPreferencesForTest,
  usePreferences,
} from './preferences';

const SRC = join(__dirname, '..');

/** Every line of our own source, excluding this module and the tests. */
const sources = walk(SRC)
  .filter((file) => /\.(ts|tsx)$/.test(file) && !isTestFile(file))
  .filter((file) => !file.endsWith(join('state', 'preferences.ts')))
  .map((file) => ({ file, code: readFileSync(file, 'utf8') }));

beforeEach(() => {
  resetPreferencesForTest();
});

describe('every stored preference is read', () => {
  it('finds source files to scan at all', () => {
    // Without this the assertions below pass over an empty list the moment a
    // path changes.
    expect(sources.length).toBeGreaterThan(5);
  });

  it('has a reader outside the preferences module for every key', () => {
    const unread = Object.keys(DEFAULTS).filter(
      (key) => !sources.some(({ code }) => new RegExp(`\\b${key}\\b`).test(code)),
    );
    expect(
      unread,
      `stored but never read: ${unread.join(', ')}\n` +
        'A preference nothing reads is a control that does nothing. Either wire it\n' +
        'up on the task that needs it, or take it out until then.',
    ).toEqual([]);
  });

  it('has a reader for every region', () => {
    // The same claim one level down: a region id that nothing draws a button or
    // a panel for is a stored flag with no surface.
    const unread = PANEL_IDS.filter(
      (id) => !sources.some(({ code }) => new RegExp(`'${id}'`).test(code)),
    );
    expect(unread, `regions nothing reads: ${unread.join(', ')}`).toEqual([]);
  });
});

describe('the stored document is untrusted', () => {
  it('falls back to defaults for anything that is not an object', () => {
    for (const rubbish of [null, undefined, 42, 'text', [], true]) {
      expect(parsePreferences(rubbish), String(rubbish)).toEqual(DEFAULTS);
    }
  });

  it('keeps the default for a key of the wrong type', () => {
    const parsed = parsePreferences({ panels: { explorer: 'yes', mixer: false } });
    // ⛔ `'yes'` is not `true`. Coercing it would mean a hand-edited file could
    // set a boolean to a string and have it silently mean "on" for ever.
    expect(parsed.panels.explorer).toBe(DEFAULTS.panels.explorer);
    expect(parsed.panels.mixer).toBe(false);
  });

  it('ignores keys it does not know', () => {
    const parsed = parsePreferences({ panels: { explorer: false, nonsense: true } });
    expect(Object.keys(parsed.panels).sort((a, b) => a.localeCompare(b))).toEqual(
      [...PANEL_IDS].sort((a, b) => a.localeCompare(b)),
    );
  });

  it('never returns undefined for a known key', () => {
    // ⛔ The failure this is really about: `undefined` reaching a component that
    // does `panels[id] ? … : …` reads as `false` in one place and throws in
    // another, and the stack points nowhere near the settings file.
    const parsed = parsePreferences({});
    for (const id of PANEL_IDS) {
      expect(typeof parsed.panels[id], id).toBe('boolean');
    }
  });
});

describe('the store', () => {
  it('starts at the defaults and not loaded', () => {
    expect(usePreferences.getState().panels).toEqual(DEFAULTS.panels);
    expect(usePreferences.getState().loaded).toBe(false);
  });

  it('applies a patch without losing the other keys', () => {
    usePreferences.getState().update({ panels: { ...DEFAULTS.panels, room: false } });
    const { panels } = usePreferences.getState();
    expect(panels.room).toBe(false);
    expect(panels.explorer).toBe(DEFAULTS.panels.explorer);
  });
});

describe('the two copies of the opening sizes agree', () => {
  it('matches tokens.css to DEFAULTS.panelSizes', () => {
    // ⛔ The region sizes exist twice — here, and as custom properties in
    // `tokens.css` so the layout is valid before the first render. That is a
    // deliberate duplication (an undefined property inside a `width:` makes the
    // declaration invalid, which removes the size from every region at once)
    // and this is the gate that stops it drifting.
    const declared = declarationsIn(readTokensCss(), ':root');
    const property: Readonly<Record<(typeof SPLIT_IDS)[number], string>> = {
      explorer: '--explorer-width',
      room: '--room-width',
      editor: '--editor-height',
      mixer: '--mixer-height',
    };
    for (const id of SPLIT_IDS) {
      expect(declared.get(property[id]), `${property[id]} is not declared`).toBeDefined();
      expect(declared.get(property[id]), `${property[id]} disagrees with DEFAULTS`).toBe(
        `${DEFAULTS.panelSizes[id]}px`,
      );
    }
  });
});
