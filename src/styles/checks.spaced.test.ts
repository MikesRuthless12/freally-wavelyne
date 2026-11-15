/**
 * ⛔ **A checkbox or a radio button never touches its words** (the owner,
 * 2026-11-14: *"can you ensure that all checkboxes and radio buttons have a
 * space before their text … i think this app does it wrong, it doesn't leave a
 * space"*).
 *
 * The cause: JSX keeps no whitespace between `<input … />` and the text on the
 * next line, so the only air was the engine's own default margin (3 px in
 * WebView2, and different again in WebKit) or a 4 px gap. Every native
 * checkbox and radio with visible words now sits in one class,
 * `.wavelyne-field-inline`, which spaces the box from its words by
 * `--space-2` (8 px) and zeroes the box's own margin, so every engine draws
 * the same space.
 *
 * ⚠ A box with no visible words (labelled only by `aria-label`, such as the
 * device rack's group pick) has nothing to be spaced from and is listed in
 * `WORDLESS` by its label's class, so a new one is a decision, not an accident.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { isTestFile, walk } from '../test/files';
import { stripComments } from './tokens.parse';

const SRC = join(__dirname, '..');
const SOURCES = walk(SRC).filter(
  (file) => /\.tsx$/.test(file) && !isTestFile(file) && !/[\\/](cursor-kit|ui-kit)[\\/]/.test(file),
);

/** Labels whose box carries no visible words (an `aria-label` names it). */
const WORDLESS = new Set(['wavelyne-device-pick']);

/** Every `<input type="checkbox|radio">` and the class of the `<label>` it sits in. */
function boxes(): { file: string; line: number; labelClass: string | null }[] {
  const found: { file: string; line: number; labelClass: string | null }[] = [];
  for (const file of SOURCES) {
    const text = readFileSync(file, 'utf8');
    const input = /type=["'](checkbox|radio)["']/g;
    for (let m = input.exec(text); m !== null; m = input.exec(text)) {
      const before = text.slice(0, m.index);
      const open = before.lastIndexOf('<label');
      const close = before.lastIndexOf('</label>');
      const inLabel = open > close;
      const tag = inLabel ? before.slice(open, before.indexOf('>', open) + 1) : '';
      const cls = /className=["'{`]+([^"'`}]+)/.exec(tag)?.[1] ?? null;
      found.push({
        file,
        line: before.split('\n').length,
        labelClass: inLabel ? (cls ?? '') : null,
      });
    }
  }
  return found;
}

function rule(css: string, selector: string): string {
  const at = css.indexOf(`${selector} {`);
  expect(at, `${selector} is defined`).toBeGreaterThanOrEqual(0);
  return css.slice(at, css.indexOf('}', at));
}

describe('a checkbox or a radio button never touches its words', () => {
  it('finds the boxes it checks (a scan that finds nothing proves nothing)', () => {
    expect(boxes().length).toBeGreaterThanOrEqual(5);
  });

  it('every box with words sits in .wavelyne-field-inline', () => {
    const wrong = boxes()
      .filter((box) => {
        const classes = (box.labelClass ?? '').split(/\s+/);
        if (classes.some((c) => WORDLESS.has(c))) return false;
        return !classes.includes('wavelyne-field-inline');
      })
      .map(
        (box) =>
          `${box.file.slice(SRC.length + 1)}:${String(box.line)} (label: ${box.labelClass ?? 'none'})`,
      );
    expect(wrong).toEqual([]);
  });

  it('the class spaces the box from its words by --space-2, with the box margin zeroed', () => {
    const css = stripComments(readFileSync(join(SRC, 'styles', 'controls.css'), 'utf8'));
    const field = rule(css, '.wavelyne-field-inline');
    expect(field).toMatch(/display:\s*inline-flex/);
    expect(field).toMatch(/gap:\s*var\(--space-2\b/);
    const box = rule(
      css,
      ".wavelyne-field-inline > input[type='checkbox'],\n.wavelyne-field-inline > input[type='radio']",
    );
    expect(box).toMatch(/margin:\s*0\b/);
  });
});
