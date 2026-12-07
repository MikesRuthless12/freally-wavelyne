/**
 * Gate 3 of 4 — **no orphan classes, and no pixels where a token belongs.**
 *
 * Tailwind 4 generates utilities on demand, so "is this class defined?" cannot
 * mean "does a `.foo {}` rule exist" the way it did in a hand-written
 * stylesheet. It means two things here, and both are Build Philosophy §8:
 *
 *   1. ⛔ **Every arbitrary value in a class is a `var(--token)`.** A
 *      `bg-[#1a1a1a]` or a `p-[13px]` is a hard-coded value wearing a utility's
 *      clothes: it breaks the light theme exactly as a raw hex in a stylesheet
 *      would, and ESLint's hex rule cannot see inside a class string.
 *   2. ⛔ **Our own classes are namespaced `wavelyne-`, and every one of them is
 *      declared in a stylesheet.** Anything not so namespaced is Tailwind's.
 *      Without the namespace there is no way to tell a typo'd utility (silent,
 *      no styles) from a project class (should exist) — which is what makes an
 *      orphan-class check possible at all.
 */

import { readFileSync } from 'node:fs';
import { join, sep } from 'node:path';
import { describe, expect, it } from 'vitest';

import { isTestFile, walk } from '../test/files';
import { stripComments } from './tokens.parse';

const SRC_DIR = join(__dirname, '..');

const files = walk(SRC_DIR);
const componentFiles = files.filter((f) => /\.tsx$/.test(f) && !isTestFile(f));
/**
 * ⛔ **Not the fleet's cursor kit** (TASK-339): `src/cursor-kit/cursor.css` is
 * synced byte for byte from `Freally Bugs/cursor-kit`, and its classes are the
 * fleet's own `freally-cursor` namespace, the same in every Freally app — not
 * Wavelyne's to rename. ⚠ The folder, which `check-cursor-kit.mjs` holds to
 * exactly the kit's files, so nothing of Wavelyne's can hide in it.
 */
/**
 * ⛔ **Nor the fleet's plot kit** (TASK-679I): `src/plot-kit/css/plot.css` is synced byte for
 * byte from `Freally Bugs/plot-kit`, and its classes are the fleet's own `plot-` namespace, the
 * same in every Freally app. ⚠ The folder, which `check-plot-kit.mjs` holds to exactly the
 * kit's files.
 */
const cssFiles = files.filter(
  (f) =>
    f.endsWith('.css') &&
    !f.includes(`${sep}cursor-kit${sep}`) &&
    !f.includes(`${sep}plot-kit${sep}`) &&
    // ⛔ Nor the fleet's EULA kit (TASK-679N): `eula-*` classes, synced byte for byte.
    !f.includes(`${sep}eula-kit${sep}`) &&
    // ⛔ Nor the fleet's intro kit (TASK-1342): `freally-scan*`, synced byte for byte and held to
    // the kit's files by `check-intro-kit.mjs`.
    !f.includes(`${sep}intro-kit${sep}`),
);

/** Every `className="…"` / `class="…"` string literal, with the file it came from. */
function classStrings(): Array<{ file: string; value: string }> {
  const out: Array<{ file: string; value: string }> = [];
  for (const file of componentFiles) {
    const source = readFileSync(file, 'utf8');
    for (const match of source.matchAll(/\bclass(?:Name)?\s*=\s*"([^"]*)"/g)) {
      if (match[1] !== undefined) out.push({ file, value: match[1] });
    }
  }
  return out;
}

/**
 * ⛔ **Every class a script puts on an element itself** — `classList.add('…')`, `.toggle('…', …)`,
 * `.remove('…')` with its name written out. ⚠ Used, so never dead CSS: the stage's canvas wears
 * `wavelyne-stage-canvas--pressable` while the mouse is over a key (TASK-373A) — a class, because
 * the fleet's cursor kit reads the cursor again only when a class or a style changes.
 */
function scriptedClasses(): string[] {
  const out: string[] = [];
  for (const file of files.filter((f) => /\.tsx?$/.test(f) && !isTestFile(f))) {
    const source = readFileSync(file, 'utf8');
    for (const match of source.matchAll(/\.classList\.(?:add|toggle|remove)\(\s*'([^']+)'/g)) {
      if (match[1] !== undefined) out.push(match[1]);
    }
  }
  return out;
}

/** Splits a class attribute into individual class names. */
function classNames(value: string): string[] {
  return value.split(/\s+/).filter((c) => c !== '');
}

/**
 * Every `.class-name` declared in our own stylesheets.
 *
 * ⛔ **`url(...)` contents are stripped first, and that is not an optimisation.**
 * ▶ The trim brackets (owner, 2026-09-16) are inline SVG in a `cursor:
 * url("data:image/svg+xml,…")`, and that SVG carries
 * `xmlns='http://www.w3.org/2000/svg'` — in which `.w3` matches the selector
 * pattern below exactly. ⚠ The gate then reported a class called `w3` that no
 * stylesheet declares and no component uses: a gate matching its own data
 * rather than the product, which is the failure mode
 * `[[lesson-gates-that-match-their-own-text]]` records. A URL is not a selector,
 * so it is removed before anything looks for one.
 */
function declaredClasses(): Set<string> {
  const out = new Set<string>();
  for (const file of cssFiles) {
    const source = stripComments(readFileSync(file, 'utf8')).replace(
      /url\((?:[^()'"]|'[^']*'|"[^"]*")*\)/g,
      'url()',
    );
    for (const match of source.matchAll(/\.([a-zA-Z_][\w-]*)\s*(?=[,{:.[>+~\s])/g)) {
      if (match[1] !== undefined) out.add(match[1]);
    }
  }
  return out;
}

const strings = classStrings();

describe('classes.defined', () => {
  it('finds class attributes to check at all', () => {
    // Without this, a rename of the attribute — or a move to `clsx()` — would
    // make every assertion below pass over an empty list.
    expect(strings.length).toBeGreaterThan(0);
  });

  it('uses a token for every arbitrary value', () => {
    const offenders: string[] = [];
    for (const { file, value } of strings) {
      for (const name of classNames(value)) {
        const arbitrary = /\[([^\]]+)\]/.exec(name);
        if (arbitrary === null) continue;
        const inner = arbitrary[1] ?? '';
        // `length:var(--x)`, `family-name:var(--x)`, `color:var(--x)` and plain
        // `var(--x)` are all Tailwind's ways of saying "this token".
        const isToken = /^(?:[a-z-]+:)?var\(--[\w-]+\)$/.test(inner);
        // A ch/ratio constraint is a layout decision with no theme dimension —
        // `max-w-[52ch]` cannot be wrong in the light theme.
        const isTypographicMeasure = /^\d+(?:\.\d+)?(?:ch|%|fr)$/.test(inner);
        if (!isToken && !isTypographicMeasure) {
          offenders.push(`${file}: ${name}`);
        }
      }
    }
    expect(offenders, `hard-coded values in class names:\n${offenders.join('\n')}`).toEqual([]);
  });

  it('declares every wavelyne- class it uses', () => {
    const declared = declaredClasses();
    const orphans: string[] = [];
    for (const { file, value } of strings) {
      for (const name of classNames(value)) {
        if (!name.startsWith('wavelyne-')) continue;
        if (!declared.has(name)) orphans.push(`${file}: .${name}`);
      }
    }
    expect(orphans, `undeclared project classes:\n${orphans.join('\n')}`).toEqual([]);
  });

  it('namespaces every class it declares', () => {
    // ⛔ The direction that makes the mechanism self-enforcing. Both checks
    // below are conditioned on `wavelyne-`, so a class declared as `.transport-bar`
    // is silently assumed to be Tailwind's and neither check ever sees it —
    // and once two or three unnamespaced classes exist, the orphan check can
    // never be turned on retroactively.
    const unnamespaced = [...declaredClasses()].filter((name) => !name.startsWith('wavelyne-'));
    expect(
      unnamespaced,
      `project classes must be namespaced \`wavelyne-\`: ${unnamespaced.join(', ')}`,
    ).toEqual([]);
  });

  it('declares no wavelyne- class that nothing uses', () => {
    // The other direction. A rule left behind by a deleted component is dead
    // CSS that the next person has to decide about.
    const used = new Set<string>();
    for (const { value } of strings) {
      for (const name of classNames(value)) {
        if (name.startsWith('wavelyne-')) used.add(name);
      }
    }
    for (const name of scriptedClasses()) if (name.startsWith('wavelyne-')) used.add(name);
    const unused = [...declaredClasses()].filter((c) => c.startsWith('wavelyne-') && !used.has(c));
    expect(unused, `declared but unused: ${unused.join(', ')}`).toEqual([]);
  });
});
