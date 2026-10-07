import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { expect, test } from '@playwright/test';

import { openApp } from './support';

/**
 * ⛔⛔ **EVERY COMMAND KEY IS ONE WIDTH, AND EVERY LABEL FITS IT IN EVERY
 * LANGUAGE** (owner, 2026-10-06: *"ensure that all button widths are wide
 * enough to carry all translations and that they are all the same width for
 * every single button"*).
 *
 * The key is Freally Flipcopy's rendered key (`HardButton`), one literal class
 * and no caller's, drawn `--hard-key-w` wide. ⚠ Whether a label fits is a fact
 * about a font in a browser — jsdom lays nothing out — so this renders every
 * key's label, in all eighteen languages, into a real key in the built app and
 * fails on any that would be cut short. A new key, or a translation edited
 * longer, is red here before it ships.
 */

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SRC = join(ROOT, 'src');
const LOCALES = join(SRC, 'i18n', 'locales');

/** Every `.tsx` under `src`, tests aside. */
function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return sources(path);
    return entry.name.endsWith('.tsx') && !entry.name.includes('.test.') ? [path] : [];
  });
}

/** Where the opening tag that starts at `from` ends, skipping `{…}` expressions. */
function headEnd(text: string, from: number): number {
  let depth = 0;
  for (let i = from; i < text.length; i += 1) {
    const c = text[i];
    if (c === '{') depth += 1;
    else if (c === '}') depth -= 1;
    else if (c === '>' && depth === 0) return i;
  }
  return text.length;
}

/** The translation keys every `<HardButton>` shows as its label, with where. */
function keyLabels(): Map<string, string> {
  const keys = new Map<string, string>();
  for (const file of sources(SRC)) {
    const text = readFileSync(file, 'utf8');
    for (const open of text.matchAll(/<HardButton\b/g)) {
      const start = open.index;
      const end = headEnd(text, start);
      const close = text.indexOf('</HardButton>', end);
      if (close === -1) continue;
      const body = text.slice(end + 1, close);
      for (const [, key] of body.matchAll(/\bt\(\s*'([\w.]+)'/g)) {
        if (key !== undefined) keys.set(key, file.slice(ROOT.length + 1));
      }
      // ⚠ A label chosen at run time — `t(\`editor.transforms.${each}\`)` — is
      // every string under that prefix, and each of them is measured.
      for (const [, prefix] of body.matchAll(/\bt\(\s*`([\w.]+)\.\$\{/g)) {
        if (prefix !== undefined) keys.set(`${prefix}.*`, file.slice(ROOT.length + 1));
      }
    }
  }
  return keys;
}

/**
 * A key's strings in one locale: the string itself, or ⚠ every plural form of
 * it (`bounce_one`, `bounce_other`, …), each of which a key can show.
 */
function lookup(table: unknown, key: string): string[] {
  if (key.endsWith('.*')) {
    const branch = key
      .slice(0, -2)
      .split('.')
      .reduce<unknown>((at, part) => (at as Record<string, unknown> | undefined)?.[part], table);
    return Object.values((branch ?? {}) as Record<string, unknown>).filter(
      (value): value is string => typeof value === 'string',
    );
  }
  const path = key.split('.');
  const leaf = path.pop() ?? '';
  const parent = path.reduce<unknown>(
    (at, part) => (at as Record<string, unknown> | undefined)?.[part],
    table,
  ) as Record<string, unknown> | undefined;
  const own = parent?.[leaf];
  if (typeof own === 'string') return [own];
  return Object.entries(parent ?? {})
    .filter(([name, value]) => name.startsWith(`${leaf}_`) && typeof value === 'string')
    .map(([, value]) => value as string);
}

const KEYS = keyLabels();
const LABELS = readdirSync(LOCALES)
  .filter((name) => name.endsWith('.json'))
  .flatMap((name) => {
    const locale = name.replace(/\.json$/, '');
    const table: unknown = JSON.parse(readFileSync(join(LOCALES, name), 'utf8'));
    return [...KEYS.keys()].flatMap((key) => {
      const texts = lookup(table, key);
      return (texts.length > 0 ? texts : ['']).map((text) => ({ locale, key, text }));
    });
  });

test.describe('the command keys', () => {
  test('reads the keys it is about, so a rename fails loudly', () => {
    // ⛔ A gate that finds nothing to measure must fail, not pass.
    expect(KEYS.size).toBeGreaterThan(40);
    expect(new Set(LABELS.map((label) => label.locale)).size).toBe(18);
    const missing = LABELS.filter((label) => label.text === '');
    expect(missing.map((l) => `${l.locale}: ${l.key}`)).toEqual([]);
  });

  test('⛔ fits every label, in every language, inside the one key width', async ({ page }) => {
    await openApp(page);
    const cut = await page.evaluate(async (labels) => {
      await document.fonts.ready;
      const host = document.createElement('div');
      host.style.position = 'absolute';
      host.style.insetBlockStart = '-1000px';
      document.body.append(host);
      const out: string[] = [];
      for (const { locale, key, text } of labels) {
        const button = document.createElement('button');
        button.className = 'wavelyne-hard-button';
        button.lang = locale;
        const label = document.createElement('span');
        label.className = 'wavelyne-hard-button-label';
        // a count is measured at two digits, any other value the page fills as a word
        label.textContent = text
          .replace(/\{\{count\}\}/g, '88')
          .replace(/\{\{\w+\}\}/g, 'MMMMMMMM');
        button.append(label);
        host.append(button);
        const over = label.scrollWidth - label.clientWidth;
        if (over > 0) out.push(`${locale} ${key}: "${text}" is ${over}px too wide`);
        button.remove();
      }
      host.remove();
      return out;
    }, LABELS);
    expect(cut, `labels cut short by the key:\n${cut.join('\n')}`).toEqual([]);
  });

  // ⛔ At a wide window as well: the interface scale is published on the app's
  // frame and a dialog sits outside it, so a key that scaled with it was two
  // widths in one window — found driving the built app, 2026-10-06.
  for (const [width, height] of [
    [1280, 720],
    [2400, 1300],
  ] as const) {
    test(`⛔ draws every key on screen at the one width, ${width} px wide`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await openApp(page);
      const widths = await page
        .locator('.wavelyne-hard-button')
        .evaluateAll((keys) => [
          ...new Set(
            keys
              .filter((key) => key.getClientRects().length > 0)
              .map((key) => Math.round(key.getBoundingClientRect().width * 10) / 10),
          ),
        ]);
      const kitWidth = await page.evaluate(() =>
        Number.parseFloat(
          getComputedStyle(document.documentElement).getPropertyValue('--hard-key-w'),
        ),
      );
      expect(kitWidth).toBeGreaterThan(0);
      // ⛔ every key on screen, and every one exactly the kit's width — never scaled
      expect(widths.length).toBeGreaterThan(0);
      expect(widths, `key widths on screen: ${widths.join(', ')}`).toEqual([kitWidth]);
    });
  }
});
