/**
 * ⛔ **`choiceWidths.json` is the 18 shipped catalogues' own** — each control choice whose widest
 * string, in any language, is too wide for a segment (`SHORT` columns), with that width.
 *
 * ▶ Why it exists: the catalogues load only when chosen (TASK-679D), and `choiceControlKind` must
 * still decide by every language, so a face is the same whichever one is in use. ⚠ Rewrite it
 * after a catalogue changes: `CHOICE_WIDTHS_WRITE=1 npx vitest run
 * src/components/devices/choiceWidths.test.ts`, and commit it.
 */
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import CHOICE_WIDTHS from './choiceWidths.json';
import { columns, SHORT } from './choices';

const LOCALES = join(__dirname, '..', '..', 'i18n', 'locales');
const TABLE = join(__dirname, 'choiceWidths.json');

/** The table as the catalogues on disk make it now: key → widest columns, past `SHORT` only. */
function widestNow(): Record<string, number> {
  const widest = new Map<string, number>();
  for (const file of readdirSync(LOCALES).filter((name) => name.endsWith('.json'))) {
    const catalogue = JSON.parse(readFileSync(join(LOCALES, file), 'utf8')) as {
      controlChoices?: Record<string, unknown>;
    };
    for (const [key, text] of Object.entries(catalogue.controlChoices ?? {})) {
      if (typeof text === 'string') widest.set(key, Math.max(widest.get(key) ?? 0, columns(text)));
    }
  }
  const wide = [...widest].filter(([, width]) => width > SHORT);
  wide.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  return Object.fromEntries(wide);
}

describe('choiceWidths.json', () => {
  it('⛔ holds every choice too wide for a segment in some shipped language, and only those', () => {
    const now = widestNow();
    if (process.env.CHOICE_WIDTHS_WRITE !== undefined) {
      writeFileSync(TABLE, `${JSON.stringify(now, null, 2)}\n`);
      return;
    }
    expect(CHOICE_WIDTHS).toEqual(now);
  });

  it('⛔ knows Erosion Clock’s Sync is too wide: Синхронизация in Russian', () => {
    expect((CHOICE_WIDTHS as Record<string, number>).sync).toBeGreaterThan(SHORT);
  });
});
