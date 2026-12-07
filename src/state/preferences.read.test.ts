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

import { declarationsIn, readTokensCss, themeDeclarations } from '../styles/tokens.parse';

import {
  DEFAULTS,
  KEY_COLUMN_MIN,
  PANEL_IDS,
  SPLIT_IDS,
  parsePreferences,
  splitMin,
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

describe('the export settings a pre-release install carries', () => {
  /**
   * ⛔⛔ **AN INSTALL THAT PREDATES THE DEFAULT CHANGE STILL EXPORTS STEMS.**
   *
   * ▶ `Writes::default()` was master-only until 2026-09-17, when it became all
   * three — the companion folder is the only export this product has, and stems
   * and MIDI are its whole specification.
   *
   * ⛔ **`update()` persists every key of `DEFAULTS`**, so the first time a
   * producer changed their theme the old triple was written to disk — and a
   * stored value beats a default. Without the migration, an install that
   * predates the change would silently begin writing a companion folder holding
   * one mixed file, which is exactly the stuck § F-29 exists to prevent.
   *
   * ⚠ This is the case that proves the migration runs. Delete it with the
   * migration at v1.0.0.
   */
  it('⛔⛔ migrates the master-only default nobody chose', () => {
    const read = parsePreferences({
      export: {
        ...DEFAULTS.export,
        writes: { master: true, stems: false, midi: false },
      },
    });
    expect(read.export.writes).toEqual({ master: true, stems: true, midi: true });
  });

  /**
   * ⚠ **And it touches nothing else.** A producer who unticked the master, or
   * who has stems on and MIDI off, made a real choice — the migration is keyed
   * on the exact old triple for that reason.
   */
  it('⚠ leaves any other combination exactly as it was', () => {
    for (const writes of [
      { master: false, stems: true, midi: true },
      { master: true, stems: true, midi: false },
      { master: false, stems: false, midi: false },
      { master: true, stems: false, midi: true },
    ]) {
      const read = parsePreferences({ export: { ...DEFAULTS.export, writes } });
      expect(read.export.writes, `${JSON.stringify(writes)} was rewritten`).toEqual(writes);
    }
  });

  /**
   * ⚠ **A document with no `export` block at all is the defaults**, which are
   * all three — so a fresh install and a migrated one agree.
   */
  it('⚠ gives a document with no export block the current defaults', () => {
    const read = parsePreferences({});
    expect(read.export.writes).toEqual(DEFAULTS.export.writes);
  });

  /**
   * ⛔⛔ **A PART OF THE EXPORT BLOCK IS READ AS ITSELF, THE REST AS THE DEFAULTS — the rule
   * `prefs::export_settings_in` reads it by in Rust** (the closeout's release-window probe,
   * 425.5b). ▶ This page writes only the parts that moved (`partsChanged`), so a fresh profile
   * that chose a folder stored `"export": {"folder": "…"}` and nothing else. Read here, its
   * missing `writes` came back master-only — stems and MIDI unticked in Settings ▸ Export —
   * while Rust, reading every missing part as its default, wrote all three.
   */
  it('⛔⛔ reads a partial export block as the defaults with its own parts, as Rust does', () => {
    expect(parsePreferences({ export: { folder: 'x' } }).export).toEqual({
      ...DEFAULTS.export,
      folder: 'x',
    });
    // ⚠ One level further: a `writes` holding one switch keeps the other two at their defaults.
    expect(parsePreferences({ export: { writes: { stems: false } } }).export.writes).toEqual({
      ...DEFAULTS.export.writes,
      stems: false,
    });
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
      stage: '--stage-height',
      patterns: '--patterns-height',
      sheets: '--sheets-height',
      lessons: '--lessons-width',
      finalcheck: '--finalcheck-height',
    };
    for (const id of SPLIT_IDS) {
      expect(declared.get(property[id]), `${property[id]} is not declared`).toBeDefined();
      expect(declared.get(property[id]), `${property[id]} disagrees with DEFAULTS`).toBe(
        `${DEFAULTS.panelSizes[id]}px`,
      );
    }
  });
});

describe('a key column is never narrower than one key', () => {
  it("holds KEY_COLUMN_MIN to the kit's key width and the column's padding", () => {
    // ⛔ One key width in every app (owner, 2026-10-06). A column the splitter
    // could drag narrower than one key would cut its keys off at the edge.
    const kit = themeDeclarations('dark');
    const px = (value: string | undefined) => Number(/^(\d+)px$/.exec(value ?? '')?.[1]);
    const key = px(kit.get('--hard-key-w'));
    const padding = px(kit.get('--space-4'));
    expect(key).toBeGreaterThan(0);
    expect(KEY_COLUMN_MIN).toBe(key + 2 * padding + 2);
    // ⛔ The Lessons column (TASK-401) is a key column too: its course map and
    // day player are command keys.
    for (const id of ['explorer', 'room', 'lessons'] as const) {
      expect(splitMin(id)).toBe(KEY_COLUMN_MIN);
      // and every column opens wide enough for one
      expect(DEFAULTS.panelSizes[id]).toBeGreaterThanOrEqual(KEY_COLUMN_MIN);
    }
  });
});

describe('the mixer’s knob grids', () => {
  // ⛔ Folded away unless a document says exactly `true` (owner, 2026-10-10:
  // the seven knobs on every strip took too much room). A document from before
  // the key existed keeps the room.
  it('are folded away unless the document says exactly true', () => {
    expect(parsePreferences({}).mixerKnobs).toBe(false);
    expect(DEFAULTS.mixerKnobs).toBe(false);
    expect(parsePreferences({ mixerKnobs: true }).mixerKnobs).toBe(true);
    for (const rubbish of ['yes', 1, null, 'true']) {
      expect(parsePreferences({ mixerKnobs: rubbish }).mixerKnobs, String(rubbish)).toBe(false);
    }
  });
});
