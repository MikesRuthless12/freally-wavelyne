/**
 * ⛔⛔ **THE PIANO ROLL GETS THE ROOM** — TASK-437D (the owner, 2026-11-04, on the
 * installed 0.12.0, with two screenshots: *"the editor needs to look a heck of a lot
 * better, it's piano roll is too small, the Automation lanes are great"*).
 *
 * ▶ Before: the editor's toolbar was three rows of long keys (235 px at 1360 wide)
 * and the roll's rows were 14 px — about a third of the editor's height went to the
 * toolbar. After: one compact row of icons (40 px and its rule), the rows taller by
 * default (the zoom kept), and the lanes behind one splitter the producer drags,
 * remembered per machine.
 *
 * ⚠ jsdom lays nothing out, so the share is computed from the stylesheet and the
 * layout's constants — the same inputs `editorwindow.test.ts` holds — and the
 * release-window probe measures the real one.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from '../../../styles/tokens.parse';
import { MAX_ROW_HEIGHT, MIN_ROW_HEIGHT, ROW_HEIGHT } from './layout';

const EDITOR_CSS = stripComments(
  readFileSync(join(__dirname, '..', '..', '..', 'styles', 'editor.css'), 'utf8'),
);

/** A rule's body, by its exact selector. */
function rule(selector: string): string {
  const at = EDITOR_CSS.indexOf(`${selector} {`);
  expect(at, `${selector} is gone from editor.css`).toBeGreaterThanOrEqual(0);
  return EDITOR_CSS.slice(at, EDITOR_CSS.indexOf('}', at));
}

/** The roll's share of an editor `height` px tall, with `toolbar` px of toolbar over it. */
function share(height: number, toolbar: number, lanes: number): number {
  return (height - toolbar - lanes) / height;
}

describe('⛔ TASK-437D: the piano roll gets the room', () => {
  it('⛔ the rows are taller by default, the zoom kept', () => {
    expect(ROW_HEIGHT, 'the rows are still 14 px').toBeGreaterThanOrEqual(18);
    expect(ROW_HEIGHT).toBeGreaterThan(MIN_ROW_HEIGHT);
    expect(ROW_HEIGHT).toBeLessThan(MAX_ROW_HEIGHT);
  });

  it('⛔ the toolbar is one compact row', () => {
    const tools = rule('.wavelyne-roll-tools');
    expect(tools).toMatch(/min-block-size:\s*40px/);
    expect(tools, 'the toolbar must not set its own height above one row').not.toMatch(
      /min-block-size:\s*(?:[5-9]\d|\d{3,})px/,
    );
  });

  it('⛔ at the owner’s editor window, the roll has most of the height', () => {
    // The editor window's own height (`window::EDITOR_WINDOW_HEIGHT`) less its bars.
    const editor = 928 - 28 - 2 - 28 - 36 - 22;
    const lanes = 149 + 29.5 + 2 * 44 + 72;
    const before = share(editor, 235, lanes);
    const after = share(editor, 41, lanes);
    expect(before, 'the measure is wrong: 0.12.0 had about a quarter').toBeLessThan(0.3);
    expect(after).toBeGreaterThan(before + 0.2);
    expect(after).toBeGreaterThan(0.45);
  });

  it('⛔ the lanes sit behind one splitter, and the roll keeps an octave’s floor', () => {
    expect(rule('.wavelyne-roll-lanes')).toMatch(/overflow-y:\s*auto/);
    const editor = readFileSync(join(__dirname, '..', 'Editor.tsx'), 'utf8');
    expect(editor, 'the lanes are behind no splitter').toMatch(/<LanesSplit \/>/);
    expect(rule('.wavelyne-roll-split')).toMatch(/cursor:\s*row-resize/);
    expect(rule('.wavelyne-roll-body > .wavelyne-roll-canvas')).toMatch(
      new RegExp(`min-height:\\s*calc\\(12 \\* ${String(ROW_HEIGHT)}px\\)`),
    );
  });
});
