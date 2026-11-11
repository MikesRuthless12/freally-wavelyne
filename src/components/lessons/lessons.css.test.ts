/**
 * ⛔⛔ **THE LESSONS PANEL'S STYLESHEET** — Phase M5.
 *
 * - ⛔ **The lessons' switches — the *Monitor* switch among them (TASK-400's answer) — are the
 *   hardware set's rendered switch** (`controls/Toggle`), never a flat toggle of the panel's own
 *   (425.2: the owner's rule, the controls are the hardware set's). Its on and off are the
 *   playbook's renders; `styles/toggles.test.ts` holds every other toggle to gray, white and green.
 * - The fleet cursor: the hand asked for in the stylesheet, never inline.
 * - ⛔ **Both themes readable**: every colour this sheet draws words in, on every ground it sits
 *   on, at 4.5:1 or better — in the dark theme and in the light (the stage's own check, `stage/
 *   a11y.test.tsx`).
 * - RTL: logical properties only — no physical left or right a mirrored panel would keep.
 */

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import {
  contrastRatio,
  resolveColour,
  stripComments,
  themeDeclarations,
} from '../../styles/tokens.parse';

const CSS = stripComments(
  readFileSync(join(__dirname, '..', '..', 'styles', 'lessons.css'), 'utf8'),
);

/** Every rule: its selectors and declarations. */
const RULES = [...CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => {
  const decls = new Map<string, string>();
  for (const line of (match[2] ?? '').split(';')) {
    const [property = '', value = ''] = line.split(/:(.*)/s).map((s) => s.trim());
    if (property) decls.set(property, value);
  }
  return { selectors: (match[1] ?? '').split(',').map((s) => s.trim()), decls };
});

/** The declarations of the rule whose selector list is exactly `selectors`. */
function rule(...selectors: string[]): Map<string, string> {
  const found = RULES.find(
    (r) =>
      r.selectors.length === selectors.length && selectors.every((s) => r.selectors.includes(s)),
  );
  if (found === undefined) throw new Error(`no rule for ${selectors.join(', ')}`);
  return found.decls;
}

/** The panel's own sources, tests left out. */
const SOURCES = readdirSync(__dirname, { recursive: true, encoding: 'utf8' })
  .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file))
  .map((file) => ({ file, text: readFileSync(join(__dirname, file), 'utf8') }));

describe('⛔⛔ the lessons’ switches are the hardware set’s (TASK-400, TASK-405; 425.2)', () => {
  // ▶ Read Aloud, Listen, *Monitor* and Show me's Loop were a flat toggle key of the panel's own
  // (`LessonToggle`, a bordered button with a CSS LED), beside the hardware set's rendered switch
  // the stage and the editors use. The owner's rule: the controls are the hardware set's — so each
  // is `controls/Toggle` (`role="switch"`), whose on and off are the playbook's renders, held to
  // gray, white and green by `styles/toggles.test.ts` as the hardware set's own art.
  it('draws no toggle of its own: no flat toggle rule, no LED, in the panel’s stylesheet', () => {
    expect(CSS).not.toMatch(/\.wavelyne-lessons-toggle\b/);
    expect(CSS).not.toMatch(/aria-pressed/);
  });

  it('has no toggle component of its own: each switch is `controls/Toggle`', () => {
    expect(SOURCES.length, 'no sources read — the walk is broken').toBeGreaterThan(20);
    const own = SOURCES.filter(({ text }) => /LessonToggle|wavelyne-lessons-toggle/.test(text));
    expect(own.map(({ file }) => file)).toEqual([]);
    const switching = SOURCES.filter(({ text }) => text.includes("from '../controls/Toggle'"));
    expect(switching.map(({ file }) => file).sort()).toEqual([
      'LessonDay.tsx',
      'MakeStep.tsx',
      'ReadAloud.tsx',
      'ShowMe.tsx',
    ]);
  });

  it('asks for the hand in the stylesheet', () => {
    // ⚠ TASK-437H: the tabs are the kit's rail (`kit.css` asks for its hand); the course
    // cartridges and the Days' nodes are the panel's own press targets.
    expect(rule('.wavelyne-lessons-cartridge-key').get('cursor')).toBe('pointer');
    expect(rule('.wavelyne-lessons-node').get('cursor')).toBe('pointer');
    expect(rule('.wavelyne-lessons-row').get('cursor')).toBe('pointer');
  });
});

describe('RTL: the panel mirrors', () => {
  it('names no physical side a right-to-left panel would keep', () => {
    expect(CSS).not.toMatch(
      /(?:margin|padding|border)-(?:left|right)\b|(?<![-\w])(?:left|right)\s*:/,
    );
    expect(CSS).not.toMatch(/text-align:\s*(?:left|right)/);
  });
});

describe.each(['dark', 'light'] as const)('⛔ both themes: the lessons readable — %s', (theme) => {
  const dark = themeDeclarations('dark');
  const mapping = theme === 'dark' ? new Map<string, string>() : themeDeclarations('light');
  const ratio = (fg: string, bg: string) => {
    const a = resolveColour(fg, dark, mapping);
    const b = resolveColour(bg, dark, mapping);
    if (a === null || b === null) throw new Error(`${fg} on ${bg} does not resolve`);
    return contrastRatio(a, b);
  };
  const GROUNDS = ['--color-bg', '--color-surface', '--color-surface-2'];
  const coloured = RULES.flatMap((r) => {
    const colour = /^var\((--[\w-]+)\)$/.exec(r.decls.get('color') ?? '')?.[1];
    const ground = /^var\((--[\w-]+)\)$/.exec(r.decls.get('background') ?? '')?.[1] ?? null;
    return colour === undefined ? [] : [{ selector: r.selectors.join(', '), colour, ground }];
  });

  it('draws its words at 4.5:1 or better on every ground it sits on', () => {
    expect(coloured.length, 'no text colour found — the parser is broken').toBeGreaterThan(8);
    for (const { selector, colour, ground } of coloured) {
      for (const on of ground === null || !GROUNDS.includes(ground) ? GROUNDS : [ground]) {
        if (ground !== null && !GROUNDS.includes(ground)) continue;
        expect(ratio(colour, on), `${selector}: ${colour} on ${on}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it('lights the word being read in the kit’s ink on its green, at 4.5:1 or better', () => {
    const lit = rule('.wavelyne-lessons-lit');
    expect(lit.get('background')).toBe('var(--color-primary)');
    expect(lit.get('color')).toBe('var(--color-on-primary)');
    expect(ratio('--color-on-primary', '--color-primary')).toBeGreaterThanOrEqual(4.5);
  });

  it('rings a focused control at 3:1 or better', () => {
    for (const on of GROUNDS) expect(ratio('--color-focus', on)).toBeGreaterThanOrEqual(3);
  });
});
