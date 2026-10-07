/**
 * A tiny CSS reader for the four token tests.
 *
 * ⛔ It reads `tokens.css` as **text**, not through a browser. jsdom does not
 * evaluate `@media (prefers-color-scheme: …)`, so asking a rendered document
 * what `--color-bg` resolves to in the light theme gives you the dark value and
 * a green test — which is exactly the failure this file exists to prevent.
 *
 * ⚠ This is deliberately not a CSS parser. It handles the shapes `tokens.css`
 * actually uses and `tokens.defined.test.ts` fails if the file grows a shape it
 * cannot see, rather than skipping it quietly.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

/** The token file, as text. */
export function readTokensCss(): string {
  return readFileSync(join(__dirname, 'tokens.css'), 'utf8');
}

/**
 * ⛔ **The Freally UI kit** (`src/ui-kit/theme.css`), which `tokens.css`
 * imports first: the palette, the chassis, the glass. Synced, never edited.
 */
export function readKitCss(): string {
  return readFileSync(join(__dirname, '..', 'ui-kit', 'theme.css'), 'utf8').replaceAll(
    '\r\n',
    '\n',
  );
}

/** The kit's dark block's head and its light block's. */
export const KIT_DARK = ":root,\n:root[data-theme='dark']";
export const KIT_LIGHT = ":root[data-theme='light']";

/**
 * Every declaration one theme makes, the kit's and Wavelyne's together: the
 * base `:root` for dark, and for light only what the light blocks change —
 * the shape `resolveColour` takes.
 */
export function themeDeclarations(theme: 'dark' | 'light'): Map<string, string> {
  const kit = readKitCss();
  const own = readTokensCss();
  return theme === 'dark'
    ? new Map([...declarationsIn(kit, KIT_DARK), ...declarationsIn(own, ':root')])
    : new Map([...declarationsIn(kit, KIT_LIGHT), ...declarationsIn(own, KIT_LIGHT)]);
}

/** Strips `/* … *␘/` comments so a commented-out declaration is not read as one. */
export function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, '');
}

/**
 * Every `--name: value` declaration inside the blocks matching `selector`.
 *
 * `selector` is matched literally against the text before the `{`, trimmed —
 * e.g. `':root'`, `":root[data-theme='light']"`, `':root:not([data-theme])'`.
 *
 * ⛔ `insideAtRules` defaults to **true**, because the light theme lives inside
 * `@media (prefers-color-scheme: light)` and would otherwise be invisible. Pass
 * `false` when you want the base `:root` **only** — asking for `:root` with the
 * default also returns the `prefers-reduced-motion` overrides, which makes
 * every `--duration-*` read as `0ms` and quietly breaks any test about them.
 */
export function declarationsIn(
  css: string,
  selector: string,
  insideAtRules = true,
): Map<string, string> {
  const out = new Map<string, string>();
  const source = stripComments(css);

  let index = 0;
  while (index < source.length) {
    const brace = source.indexOf('{', index);
    if (brace === -1) break;

    // ⚠ After any statement that ends in `;` rather than a block — the kit's
    // `@import` heads this file, and was read as part of the first selector.
    const head = source
      .slice(index, brace)
      .replace(/^[^{}]*;/, '')
      .trim();
    const body = braceBody(source, brace);
    if (body === null) break;

    if (head === selector) {
      for (const [, name, value] of body.text.matchAll(/(--[\w-]+)\s*:\s*([^;{}]+);/g)) {
        if (name !== undefined && value !== undefined) out.set(name, value.trim());
      }
    } else if (insideAtRules && head.startsWith('@media')) {
      // Recurse into at-rules — the light theme lives inside one.
      for (const [k, v] of declarationsIn(body.text, selector)) out.set(k, v);
    }

    index = body.end;
  }
  return out;
}

/**
 * The text between the `{` at `open` and its matching `}`, plus the index after
 * it.
 *
 * Exported because `motion.reduced.test.ts` needs a whole block as raw text
 * rather than as declarations — and re-implementing brace matching there put a
 * second scanner outside the reach of `tokens.defined`'s "can the parser still
 * read this file?" canary.
 */
export function braceBody(source: string, open: number): { text: string; end: number } | null {
  const start = open;
  let depth = 0;
  for (let i = start; i < source.length; i += 1) {
    if (source[i] === '{') depth += 1;
    else if (source[i] === '}') {
      depth -= 1;
      if (depth === 0) return { text: source.slice(start + 1, i), end: i + 1 };
    }
  }
  return null;
}

/** Every `--name` declared anywhere in the file. */
export function declaredTokens(css: string): Set<string> {
  const out = new Set<string>();
  for (const [, name] of stripComments(css).matchAll(/(--[\w-]+)\s*:/g)) {
    if (name !== undefined) out.add(name);
  }
  return out;
}

/** Every `var(--name)` referenced anywhere in a body of text. */
export function referencedTokens(text: string): Set<string> {
  const out = new Set<string>();
  for (const [, name] of text.matchAll(/var\(\s*(--[\w-]+)/g)) {
    if (name !== undefined) out.add(name);
  }
  return out;
}

/**
 * Resolves a colour token in one theme, following one level of `var()`
 * indirection — which is all the light blocks use, by design.
 *
 * @param dark declarations from the base `:root`
 * @param theme declarations from the theme's block (empty for dark)
 */
export function resolveColour(
  name: string,
  dark: Map<string, string>,
  theme: Map<string, string>,
): string | null {
  const raw = theme.get(name) ?? dark.get(name);
  if (raw === undefined) return null;
  const indirect = /^var\(\s*(--[\w-]+)\s*\)$/.exec(raw);
  if (indirect === null) return raw;
  const target = indirect[1];
  if (target === undefined) return null;
  // ⚠ The theme's own value first: a kit token (`--wordmark-face:
  // var(--color-text)`) points at a name the light block redeclares, while a
  // `--light-*` name lives only in the base block and falls through to it.
  return theme.get(target) ?? dark.get(target) ?? null;
}

/** `#rrggbb` or `#rgb` → `[r, g, b]`, or `null` if it is not a hex colour. */
export function parseHex(value: string): [number, number, number] | null {
  const match = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(value.trim());
  if (match === null) return null;
  let hex = match[1] ?? '';
  if (hex.length === 3) hex = [...hex].map((c) => c + c).join('');
  return [
    Number.parseInt(hex.slice(0, 2), 16),
    Number.parseInt(hex.slice(2, 4), 16),
    Number.parseInt(hex.slice(4, 6), 16),
  ];
}

/** WCAG 2.1 relative luminance. */
export function luminance([r, g, b]: [number, number, number]): number {
  const channel = (value: number): number => {
    const c = value / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

/** WCAG 2.1 contrast ratio between two hex colours, 1–21. */
export function contrastRatio(foreground: string, background: string): number {
  const fg = parseHex(foreground);
  const bg = parseHex(background);
  if (fg === null || bg === null) return Number.NaN;
  const light = Math.max(luminance(fg), luminance(bg));
  const dark = Math.min(luminance(fg), luminance(bg));
  return (light + 0.05) / (dark + 0.05);
}
