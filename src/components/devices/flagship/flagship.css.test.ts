/**
 * ⛔ **Phase M13's faces' stylesheet keeps the fleet's rules** — TASK-654:
 *
 * - **both themes' tokens only**: no colour written as a literal, so the light theme is never a
 *   dark colour on a light panel;
 * - **nothing moves for show**: no transition and no animation (reduced motion has nothing to
 *   stop, and WebKit nothing to turn), no 3D;
 * - **the fleet cursor**: a cursor here is only one that means something — a step's ↕, the
 *   drawing's crosshair, a point's grab — never the arrow or the hand, which the kit stands in for;
 * - **its own classes**: a class this file styles is a class no other stylesheet styles (the drum
 *   machine's S5-1).
 *
 * ⚠ The toggles' four looks of its pattern cells and random switches are held by
 * `styles/toggles.test.ts`, which reads every stylesheet, this one with them.
 */

import { readFileSync } from 'node:fs';
import { join, sep } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from '../../../styles/tokens.parse';
import { walk } from '../../../test/files';

const SRC = join(__dirname, '..', '..', '..');
const OWN = join(__dirname, 'flagship.css');
const CSS = stripComments(readFileSync(OWN, 'utf8'));

/** Every declaration, as `property: value`. */
const DECLARATIONS = [...CSS.matchAll(/([a-z-]+)\s*:\s*([^;{}]+);/g)].map(
  (match) => [match[1] ?? '', (match[2] ?? '').trim()] as const,
);

/** Every class a stylesheet's selectors name. */
function classesIn(file: string): Set<string> {
  const source = stripComments(readFileSync(file, 'utf8')).replace(
    /url\((?:[^()'"]|'[^']*'|"[^"]*")*\)/g,
    'url()',
  );
  const out = new Set<string>();
  for (const match of source.matchAll(/\.([a-zA-Z_][\w-]*)\s*(?=[,{:.[>+~\s)])/g)) {
    if (match[1] !== undefined) out.add(match[1]);
  }
  return out;
}

describe('⛔ the six faces’ stylesheet', () => {
  it('reads real declarations', () => {
    expect(DECLARATIONS.length).toBeGreaterThan(60);
  });

  it('writes no colour but a token', () => {
    const literal = DECLARATIONS.filter(([, value]) =>
      /#[0-9a-f]{3,8}\b|\b(?:rgb|rgba|hsl|hsla|oklch|lab)\(|\b(?:white|black|red|green|blue|gray|grey)\b/i.test(
        value,
      ),
    );
    expect(literal).toEqual([]);
  });

  it('moves nothing for show, and nothing in 3D', () => {
    const moving = DECLARATIONS.filter(
      ([property, value]) =>
        /^(?:transition|animation|perspective)/.test(property) ||
        (property === 'transform' && /3d|rotate[XY]|perspective/.test(value)),
    );
    expect(moving).toEqual([]);
  });

  it('asks only for the cursors that mean something', () => {
    const cursors = DECLARATIONS.filter(([property]) => property === 'cursor').map(
      ([, value]) => value,
    );
    expect(cursors.sort()).toEqual(['crosshair', 'grab', 'ns-resize']);
  });

  it('styles no class another stylesheet styles', () => {
    const own = classesIn(OWN);
    expect(own.size, 'no classes read from flagship.css').toBeGreaterThan(20);
    const others = walk(SRC).filter(
      (file) => file.endsWith('.css') && file !== OWN && !file.includes(`${sep}cursor-kit${sep}`),
    );
    const shared = others.flatMap((file) =>
      [...classesIn(file)].filter((name) => own.has(name)).map((name) => `.${name} (${file})`),
    );
    expect(shared, `styled twice:\n${shared.join('\n')}`).toEqual([]);
  });
});
