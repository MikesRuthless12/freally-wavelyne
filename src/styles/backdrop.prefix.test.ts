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
 *
 * ⛔⛔ **AND THE TWIN COMES FIRST** — TASK-868, found on the release build: no
 * dialog blurred the room behind it, the Headphones dialog photographed with
 * the mixer's meters legible straight through it, and Settings the same
 * (`backdrop-filter` computed to `none` on every scrim and every glass).
 *
 * ▶ The release stylesheet is passed through Lightning CSS by Tailwind's
 * build. Given `backdrop-filter: X; -webkit-backdrop-filter: X;` in that order
 * it writes ONLY the prefixed one, and Chromium and WebView2 read only the
 * unprefixed one — the mirror of the bug above, on the other engine. Given the
 * prefixed one first it writes both. ⚠ Nothing failed: the dev server and
 * every vitest run read the source, where both are written.
 */

import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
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

// ── Through the release build ────────────────────────────────────────────────

/** Lightning CSS, as much of it as this file calls. */
interface Minifier {
  transform(options: {
    filename: string;
    code: Uint8Array;
    minify: boolean;
    targets: Record<string, number>;
  }): { code: Uint8Array };
}

/**
 * ⛔ **The minifier the build runs, not a copy of our own choosing**: resolved
 * from Tailwind's package, so a Tailwind that moves to another version of it
 * is the version tested.
 */
function buildMinifier(): Minifier {
  const fromHere = createRequire(join(__dirname, 'backdrop.prefix.test.ts'));
  const fromVite = createRequire(fromHere.resolve('@tailwindcss/vite'));
  const fromNode = createRequire(fromVite.resolve('@tailwindcss/node'));
  return fromNode('lightningcss') as Minifier;
}

/** The targets Tailwind's build passes (`@tailwindcss/node`'s `optimize`). */
const BUILD_TARGETS = {
  safari: (16 << 16) | (4 << 8),
  ios_saf: (16 << 16) | (4 << 8),
  firefox: 128 << 16,
  chrome: 111 << 16,
};

/** One rule as the release stylesheet holds it. */
function built(minifier: Minifier, body: string): string {
  const css = `.probe{${body}}`;
  const out = minifier.transform({
    filename: 'probe.css',
    code: new TextEncoder().encode(css),
    minify: true,
    targets: BUILD_TARGETS,
  });
  return new TextDecoder().decode(out.code);
}

const BUILT_PLAIN = /(?:^|[^-])backdrop-filter:/;
const BUILT_PREFIXED = /-webkit-backdrop-filter:/;

describe('backdrop-filter, through the release build', () => {
  it('the build drops the unprefixed property when it is written first', () => {
    // ⛔ The canary, and the reason for the rule below: the day this stops being
    // true the order no longer matters, and this says so.
    const minifier = buildMinifier();
    const lost = built(minifier, 'backdrop-filter:blur(6px);-webkit-backdrop-filter:blur(6px)');
    const kept = built(minifier, '-webkit-backdrop-filter:blur(6px);backdrop-filter:blur(6px)');
    expect(BUILT_PLAIN.test(lost), lost).toBe(false);
    expect(BUILT_PLAIN.test(kept) && BUILT_PREFIXED.test(kept), kept).toBe(true);
  });

  it.each(
    stylesheets.map((file): [string, string] => [relative(SRC, file).replaceAll('\\', '/'), file]),
  )('%s keeps both properties of every rule in the built stylesheet', (_name, file) => {
    const minifier = buildMinifier();
    const lost: string[] = [];
    for (const rule of rulesOf(file)) {
      if (valuesOf(rule.body, PLAIN).length === 0) continue;
      const out = built(minifier, rule.body);
      if (!BUILT_PLAIN.test(out) || !BUILT_PREFIXED.test(out)) lost.push(rule.selector);
    }
    expect(
      lost,
      'the release build drops backdrop-filter from these rules: write -webkit-backdrop-filter first',
    ).toEqual([]);
  });
});
