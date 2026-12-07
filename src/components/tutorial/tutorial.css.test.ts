/**
 * ⛔⛔ **THE WALKTHROUGH'S LOOK: TOKENS ONLY, AND STILL UNDER REDUCED MOTION** —
 * TASK-361G.
 *
 * ▶ The brief: *"both themes, with reduced motion honoured"*.
 *
 * - **Both themes** come from never naming a colour: every colour, shadow and
 *   glow is a token, which `tokens.css` and the Freally UI kit declare for the
 *   dark theme and again for the light one. A hex, an `rgb()` or a named colour
 *   here would be one theme's colour in both (`tokens.defined.test.ts` then
 *   holds every `var()` to a declared token).
 * - **Reduced motion** — the system's `prefers-reduced-motion` and Settings ▸
 *   Appearance ▸ *Reduce* (`html[data-motion='reduce']`) — stops the ring's
 *   glide outright. ⚠ The global floor in `tokens.css` already shortens every
 *   transition to 0.01 ms; this file says `none` itself as well, under both, so
 *   the walkthrough does not lean on a floor somebody may one day move.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { braceBody, stripComments } from '../../styles/tokens.parse';

const css = stripComments(readFileSync(join(__dirname, 'tutorial.css'), 'utf8'));

/** Every rule at the top level, and every rule inside each at-rule, flattened. */
function rules(source: string): { selector: string; body: string; within: string }[] {
  const out: { selector: string; body: string; within: string }[] = [];
  let index = 0;
  while (index < source.length) {
    const brace = source.indexOf('{', index);
    if (brace === -1) break;
    const head = source.slice(index, brace).trim();
    const body = braceBody(source, brace);
    if (body === null) break;
    if (head.startsWith('@')) {
      for (const rule of rules(body.text)) out.push({ ...rule, within: head });
    } else {
      out.push({ selector: head, body: body.text, within: '' });
    }
    index = body.end;
  }
  return out;
}

const all = rules(css);

describe('⛔ the walkthrough wears tokens, so it wears both themes', () => {
  it('has rules to check at all', () => {
    expect(all.length).toBeGreaterThan(5);
  });

  it('names no colour of its own', () => {
    expect(css, 'a hex colour').not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
    expect(css, 'an rgb()/hsl() colour').not.toMatch(/\b(?:rgba?|hsla?|oklch|lab|lch)\(/);
    for (const { selector, body } of all) {
      for (const declaration of body.split(';')) {
        const [property = '', value = ''] = declaration.split(/:(.*)/s).map((part) => part.trim());
        if (!/color|background|border|outline|shadow|fill|stroke/.test(property)) continue;
        // ⚠ What a colour property may say without a token: none of these
        // is a colour of one theme.
        const plain = value
          .replace(/var\(--[\w-]+\)/g, '')
          .replace(/\b(?:none|transparent|currentColor|inherit|solid|\d+(?:\.\d+)?px|0)\b/g, '')
          .trim();
        expect(plain, `${selector} { ${property}: ${value} }`).toBe('');
      }
    }
  });
});

describe('⛔ reduced motion stops the ring, both ways it can be asked for', () => {
  /** ⚠ A rule that moves something — not one that says `none`, which is the stop. */
  const moving = all.filter(
    ({ body, within }) =>
      within === '' &&
      [...body.matchAll(/\b(?:transition|animation)\s*:\s*([^;]+)/g)].some(
        ([, value = '']) => value.trim() !== 'none',
      ),
  );

  it('moves something at all — or there is nothing to stop', () => {
    expect(moving.length).toBeGreaterThan(0);
  });

  it('times every move by a duration token, which both floors zero', () => {
    for (const { selector, body } of moving) {
      for (const [, value = ''] of body.matchAll(/\b(?:transition|animation)\s*:\s*([^;]+)/g)) {
        expect(value, `${selector} moves on a time of its own`).toMatch(/var\(--duration-[\w-]+\)/);
        expect(value, `${selector} moves on a literal time`).not.toMatch(/\b\d+(?:\.\d+)?m?s\b/);
      }
    }
  });

  it.each([
    [
      'Settings ▸ Appearance ▸ Reduce',
      (rule: { selector: string; within: string }) =>
        rule.within === '' && rule.selector.includes("html[data-motion='reduce']"),
    ],
    [
      'the system’s prefers-reduced-motion',
      (rule: { selector: string; within: string }) =>
        /prefers-reduced-motion\s*:\s*reduce/.test(rule.within),
    ],
  ] as const)('%s takes every move away', (_name, isReduced) => {
    const stopped = all.filter(isReduced);
    for (const { selector, body } of moving) {
      const animates = /\banimation\s*:/.test(body);
      const own = selector.split(',').map((part) => part.trim());
      const covered = own.every((part) =>
        stopped.some(
          (rule) =>
            rule.selector.split(',').some((stop) => stop.trim().endsWith(part)) &&
            /\btransition\s*:\s*none\b/.test(rule.body) &&
            (!animates || /\banimation\s*:\s*none\b/.test(rule.body)),
        ),
      );
      expect(covered, `${selector} still moves under ${_name}`).toBe(true);
    }
  });
});
