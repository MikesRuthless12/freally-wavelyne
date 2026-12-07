/**
 * ⛔ **The drum machine's face styles only its own classes** — S5-1, M3's
 * closeout (2026-10-31).
 *
 * ▶ `.wavelyne-drums-row` was the face's layer row here AND the drum grid's
 * row in `styles/arrangement.css`. Every stylesheet is one document once it
 * loads, so the face's rule gave the grid's rows its gap and the grid's gave
 * the face's row a border and a padding it was never drawn with. ⚠ A class
 * this file styles is a class no other stylesheet may style.
 */

import { readFileSync } from 'node:fs';
import { join, sep } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from '../../../styles/tokens.parse';
import { walk } from '../../../test/files';

const SRC = join(__dirname, '..', '..', '..');
const OWN = join(__dirname, 'drums.css');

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

describe('⛔ S5-1 — the drum machine face’s stylesheet', () => {
  it('styles no class another stylesheet styles', () => {
    const own = classesIn(OWN);
    expect(own.size, 'no classes read from drums.css').toBeGreaterThan(5);
    const others = walk(SRC).filter(
      (file) => file.endsWith('.css') && file !== OWN && !file.includes(`${sep}cursor-kit${sep}`),
    );
    const shared = others.flatMap((file) =>
      [...classesIn(file)].filter((name) => own.has(name)).map((name) => `.${name} (${file})`),
    );
    expect(shared, `styled twice:\n${shared.join('\n')}`).toEqual([]);
  });
});
