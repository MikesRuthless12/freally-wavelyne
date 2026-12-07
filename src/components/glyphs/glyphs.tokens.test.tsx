/**
 * § F-34's other gate — **the glyphs take the theme, and none of them is
 * borrowed.**
 *
 * Three claims, each of which has been a real failure somewhere in this family
 * of projects:
 *
 * 1. ⛔ **`currentColor`, nothing else.** A glyph that names a colour looks
 *    right in the theme it was drawn in and wrong in the other, and § F-34's
 *    lit/dim states stop working entirely — they set the *button's* colour and
 *    expect the glyph to follow.
 * 2. ⛔ **The geometry names no colour at all.** Not "uses the right one" —
 *    has none, so the decision cannot be made in two places.
 * 3. ⛔ **No package reaches this directory.** Lucide is fine everywhere else
 *    in Wavelyne; this row is the app's signature and § F-34 says it is drawn
 *    in-house. An import is how that quietly stops being true when somebody
 *    needs a thirteenth glyph in a hurry.
 *
 * ⚠ Claim 1 is checked by **rendering** and reading the DOM, not by grepping
 * the component. The first version scanned for `fill:` and `stroke:` with a
 * regex, and it found one of the four — a ternary and a JSX double-quoted
 * attribute both slipped past it, so it was asserting almost nothing. jsdom
 * does not rasterise SVG but it builds the elements, and the attributes are the
 * thing being claimed.
 */

import { render } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';

import { stripComments } from '../../styles/tokens.parse';
import { isTestFile, walk } from '../../test/files';

import { Glyph } from './Glyph';
import { GLYPHS, GLYPH_NAMES, type Primitive } from './geometry';

const DIRECTORY = __dirname;
const sources = walk(DIRECTORY).filter((file) => /\.tsx?$/.test(file) && !isTestFile(file));

/**
 * The file with its comments taken out.
 *
 * ⚠ `stripComments` is the one the other token tests use, so a block-comment
 * shape it cannot see fails `tokens.defined.test.ts` rather than quietly
 * letting a commented-out colour through here. `//` is this file's own addition
 * — TSX has line comments and CSS does not.
 */
const withoutComments = (code: string): string => stripComments(code).replace(/\/\/.*$/gm, '');

/** Every shape element one glyph renders. */
function shapesOf(name: (typeof GLYPH_NAMES)[number]): Element[] {
  const { container } = render(<Glyph name={name} />);
  return [...container.querySelectorAll('line, polyline, polygon, rect, circle, path')];
}

describe('the panel glyphs take the theme', () => {
  it('finds the files to check at all', () => {
    // Without this, a rename of the directory makes every assertion below pass
    // over an empty list.
    expect(sources.length).toBeGreaterThan(1);
  });

  it('renders every glyph without a word in the console', () => {
    // ⛔ React 19 warns when a props object carrying `key` is spread into JSX, and `draw` once
    // spread its `key` in with the stroke and fill: every polyline glyph put *"A props object
    // containing a "key" prop is being spread into JSX"* in the dev console. Whatever React has
    // to say about a glyph, it says here first. ⚠ FIRST in the file: React says each warning
    // once per component, so a test that rendered a glyph before this one would have used it up.
    const said = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const warned = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      for (const name of GLYPH_NAMES) shapesOf(name);
      expect([...said.mock.calls, ...warned.mock.calls].map((call) => String(call[0]))).toEqual([]);
    } finally {
      said.mockRestore();
      warned.mockRestore();
    }
  });

  it('draws every primitive of every glyph', () => {
    // ⛔ The canary for the assertions below: if `draw` ever stops handling a
    // primitive kind, that shape silently disappears and every attribute check
    // passes over the shapes that are left.
    for (const name of GLYPH_NAMES) {
      expect(shapesOf(name), `${name} rendered nothing`).toHaveLength(GLYPHS[name].length);
    }
  });

  it('paints every shape with currentColor and nothing else', () => {
    const offenders: string[] = [];
    for (const name of GLYPH_NAMES) {
      for (const shape of shapesOf(name)) {
        const fill = shape.getAttribute('fill');
        const stroke = shape.getAttribute('stroke');
        if (fill !== 'currentColor' && fill !== 'none') {
          offenders.push(`${name} <${shape.tagName}> fill="${fill}"`);
        }
        if (stroke !== 'currentColor') {
          offenders.push(`${name} <${shape.tagName}> stroke="${stroke}"`);
        }
      }
    }
    expect(offenders, `a glyph does not follow the theme:\n${offenders.join('\n')}`).toEqual([]);
  });

  it('draws every glyph at one stroke weight', () => {
    // § F-34: "a glyph that mixes stroke weights reads as a different icon at
    // 16 px". One weight across the whole set, not merely within a glyph.
    const weights = new Set<string>();
    for (const name of GLYPH_NAMES) {
      for (const shape of shapesOf(name)) weights.add(shape.getAttribute('stroke-width') ?? 'none');
    }
    expect([...weights]).toEqual(['2']);
  });

  it('names no colour anywhere in the glyph directory', () => {
    const offenders: string[] = [];
    for (const file of sources) {
      const code = withoutComments(readFileSync(file, 'utf8'));
      for (const pattern of [/#[0-9a-fA-F]{3,8}\b/g, /\brgba?\(/g, /\bhsla?\(/g, /var\(--/g]) {
        for (const match of code.matchAll(pattern)) offenders.push(`${file}: ${match[0]}`);
      }
    }
    expect(offenders, `a glyph names a colour:\n${offenders.join('\n')}`).toEqual([]);
  });

  it('carries no colour in the geometry data', () => {
    // The structural half: a `Primitive` has no colour field at all, so a glyph
    // cannot express one even by accident.
    const allowed = new Set([
      'kind',
      'x',
      'y',
      'x1',
      'y1',
      'x2',
      'y2',
      'cx',
      'cy',
      'r',
      'width',
      'height',
      'radius',
      'points',
      'closed',
      'fill',
    ]);
    for (const name of GLYPH_NAMES) {
      for (const primitive of GLYPHS[name] as readonly Primitive[]) {
        for (const key of Object.keys(primitive)) {
          expect([...allowed], `${name} carries an unexpected field \`${key}\``).toContain(key);
        }
      }
    }
  });

  it('borrows nothing — no package reaches this directory', () => {
    const borrowed: string[] = [];
    for (const file of sources) {
      const code = withoutComments(readFileSync(file, 'utf8'));
      for (const match of code.matchAll(/from\s+'([^']+)'/g)) {
        const module = match[1] ?? '';
        // ⚠ Relative imports are ours. Anything else is a package, and no
        // package has any business drawing this row.
        if (!module.startsWith('.')) borrowed.push(`${file}: ${module}`);
      }
    }
    expect(borrowed, `the glyph row imports a package:\n${borrowed.join('\n')}`).toEqual([]);
  });
});
