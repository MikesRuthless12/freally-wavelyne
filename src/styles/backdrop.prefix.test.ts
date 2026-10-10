/**
 * ⛔ **Every `backdrop-filter` carries its `-webkit-` twin.**
 *
 * ▶ Tauri draws Wavelyne in WKWebView on macOS, back to 10.15 (`motion.css`),
 * and WebKit before Safari 18 reads only the prefixed property. The menus and
 * the dialogs carried both; the clip menu and the track-colour picker carried
 * only the unprefixed one, so on an older Mac those two popovers were glass
 * with no blur behind them — the room's clips legible straight through the
 * menu (DoD review, 2026-10-09). Nothing failed, because Chromium and
 * WebView2 read the unprefixed property and every test runs in one of them.
 *
 * ⚠ **Per rule, and the same value.** A twin in a different rule, or one that
 * says `none` where the other blurs, is not a twin.
 */

import { readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

import { walk } from '../test/files';
import { stripComments } from './tokens.parse';

const SRC = join(__dirname, '..');
const stylesheets = walk(SRC).filter((file) => file.endsWith('.css'));

/** Every innermost `{ … }` block of a stylesheet, with the text before it. */
function rulesOf(file: string): Array<{ selector: string; body: string }> {
  const css = stripComments(readFileSync(file, 'utf8'));
  return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => ({
    selector: (match[1] ?? '').trim(),
    body: match[2] ?? '',
  }));
}

/** The values a body gives one property, in order. */
function valuesOf(body: string, property: RegExp): string[] {
  return [...body.matchAll(property)].map((match) => (match[1] ?? '').trim());
}

const PLAIN = /(?:^|[^-])backdrop-filter\s*:\s*([^;]+);/g;
const PREFIXED = /-webkit-backdrop-filter\s*:\s*([^;]+);/g;

describe('backdrop-filter, for WebKit', () => {
  it('finds rules that blur at all', () => {
    // ⛔ The canary: a parser that matched nothing would pass everything.
    const blurring = stylesheets.flatMap((file) =>
      rulesOf(file).filter((rule) => valuesOf(rule.body, PLAIN).length > 0),
    );
    expect(blurring.length).toBeGreaterThan(1);
  });

  it.each(
    stylesheets.map((file): [string, string] => [relative(SRC, file).replaceAll('\\', '/'), file]),
  )('%s prefixes every backdrop-filter, with the same value', (_name, file) => {
    const missing: string[] = [];
    for (const rule of rulesOf(file)) {
      const plain = valuesOf(rule.body, PLAIN);
      if (plain.length === 0) continue;
      const prefixed = valuesOf(rule.body, PREFIXED);
      if (JSON.stringify(prefixed) !== JSON.stringify(plain)) missing.push(rule.selector);
    }
    expect(missing, 'these rules blur without -webkit-backdrop-filter').toEqual([]);
  });
});
