/**
 * ⛔⛔ **WHAT THE RELEASE WINDOW FOUND, HELD IN THE STYLESHEETS** — M3's
 * closeout probe (2026-10-31), on the owner's own layout: a 2560 × 1600 screen
 * at 150 %, so a 1707 × 1019 window.
 *
 * ▶ Three panels were squeezed or grown past their room, and every one of them
 * was green in jsdom, which lays nothing out: an element there is as tall as
 * nothing at all and never overflows. ⚠ So these read the rules the layout
 * comes from, the way `browsercard.css.test.ts` and `strip.fits.test.ts` do,
 * and each says which measurement in the shipped window it stands for.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { LANE_HEIGHT } from '../components/editors/drumgrid/layout';
import { ROW_HEIGHT } from '../components/editors/pianoroll/layout';
import { braceBody, stripComments } from './tokens.parse';

const ARRANGEMENT = stripComments(readFileSync(join(__dirname, 'arrangement.css'), 'utf8'));
const PREVIEW = stripComments(readFileSync(join(__dirname, 'preview.css'), 'utf8'));
// ⚠ The editor's rules moved out of `arrangement.css` for THE LAYOUT PASS (TASK-437D).
const EDITOR = stripComments(readFileSync(join(__dirname, 'editor.css'), 'utf8'));
const LAYOUT = stripComments(readFileSync(join(__dirname, 'layout.css'), 'utf8'));

/**
 * Every declaration of the top-level rules naming `selector` (alone or in a
 * list), later ones over earlier — the cascade, for one selector.
 */
function rule(css: string, selector: string): Map<string, string> {
  const out = new Map<string, string>();
  let found = false;
  let index = 0;
  while (index < css.length) {
    const brace = css.indexOf('{', index);
    if (brace === -1) break;
    const head = css.slice(index, brace).trim();
    const body = braceBody(css, brace);
    if (body === null) break;
    if (head.split(',').some((each) => each.trim() === selector)) {
      found = true;
      for (const [, name, value] of body.text.matchAll(/([a-z-]+)\s*:\s*([^;{}]+);/g)) {
        if (name !== undefined && value !== undefined) out.set(name, value.trim());
      }
    }
    index = body.end;
  }
  // ⚠ A gate that cannot find what it measures fails rather than passes.
  expect(found, `no rule for ${selector}`).toBe(true);
  return out;
}

/** The flex-shrink a rule leaves its element with. */
function shrinkOf(declarations: Map<string, string>): string {
  const own = declarations.get('flex-shrink');
  if (own !== undefined) return own;
  const flex = declarations.get('flex');
  if (flex === undefined) return '1';
  if (flex === 'none') return '0';
  const numbers = flex.split(/\s+/).filter((part) => /^\d+(\.\d+)?$/.test(part));
  return numbers.length >= 2 ? (numbers[1] as string) : '1';
}

describe('⛔ A — the arrangement is held to its region', () => {
  // ▶ `.wavelyne-region-body` is a BLOCK container, so `flex: 1; min-height:
  // 0` on the arrangement meant nothing: the grid grew to every track (12
  // tracks, 1 234 px in a 443 px region), every header rendered, and the region
  // itself scrolled the toolbar and the ruler away under the wheel.
  // ⚠ Run 10: `height: 100%` held it, and was also its MINIMUM — a flex
  // item's automatic minimum is capped by its specified size — so in the
  // region's column it could never give Session Rewind its room, and the
  // tracks' floor could never show. The column sizes it now (`flex: 1`), and
  // its tracks' cells are contained, so the tracks cannot grow it.
  it('fills the region body, rather than growing with its tracks', () => {
    const arrangement = rule(ARRANGEMENT, '.wavelyne-arrangement');
    expect(arrangement.get('flex')).toBe('1');
    expect(
      arrangement.get('height'),
      "a height is the arrangement's minimum too: Session Rewind hangs below the region",
    ).toBeUndefined();
    for (const cell of [
      '.wavelyne-arr-grid > .wavelyne-arr-headers',
      '.wavelyne-arr-grid > .wavelyne-arr-surface',
    ]) {
      expect(
        rule(ARRANGEMENT, cell).get('contain'),
        `${cell} is as tall as every track, so the arrangement grows with them`,
      ).toBe('size');
    }
  });

  // ▶ Run 10: the rule that grew the arrangement's region named the centre's
  // FIRST child, which is the transport now — so the region was as tall as
  // what it held, and with its tracks held it left the centre's foot empty.
  // ▶ And the same in a window of its own: a detached arrangement filled its
  // window only because its tracks grew it.
  it("grows a detached window's region into the whole window", () => {
    const region = rule(LAYOUT, '.wavelyne-panel-window > .wavelyne-region');
    expect(region.get('flex')).toBe('1');
    expect(region.get('min-height')).toBe('0');
  });

  it("grows the centre's own region — the arrangement or the rack — into the room the column has", () => {
    const region = rule(LAYOUT, '.wavelyne-centre > .wavelyne-region:not([data-size])');
    expect(region.get('flex')).toBe('1');
    expect(region.get('min-height')).toBe('0');
  });

  it('gives the grid what is left, and lets it be shorter than its tracks', () => {
    const grid = rule(ARRANGEMENT, '.wavelyne-arr-grid');
    expect(grid.get('flex')).toBe('1');
    expect(grid.get('grid-template-rows')).toContain('minmax(0, 1fr)');
  });

  // ▶ The release window again, the stage open (2026-10-31, run 10): the
  // timeline's canvas was 425 px tall in a 22 px row. `prepareCanvas` sizes
  // the canvas from its holder, and the holder had no height but the canvas's
  // own — so it kept the height it was first drawn at, hung out of its row
  // over the scrollbar, and the region scrolled natively under the wheel.
  it("holds the timeline's canvas to its row, so the canvas measures the row and not itself", () => {
    expect(rule(ARRANGEMENT, '.wavelyne-arr-canvas').get('height')).toBe('100%');
  });

  // ▶ Session Rewind shares the arrangement's region: with the arrangement
  // the region's whole height, it hung 53 px below it, and the region still
  // scrolled the toolbar and the ruler away.
  it('lays the arrangement over Session Rewind in a column, so nothing hangs below the region', () => {
    const body = rule(ARRANGEMENT, '.wavelyne-region-body:has(> .wavelyne-arrangement)');
    expect(body.get('display')).toBe('flex');
    expect(body.get('flex-direction')).toBe('column');
    expect(
      shrinkOf(rule(ARRANGEMENT, '.wavelyne-rewind')),
      'Session Rewind keeps its own height',
    ).toBe('0');
  });

  // ▶ The owner's window with the stage open (2026-10-31): a ~130 px region
  // held the one-track floor by scrolling natively, so the toolbar's first
  // row was cut off under the region's heading. ⛔ Owner: the toolbar and the
  // ruler always stay whole and never scroll; only the tracks give way, down
  // to no row at all, and their own bar takes over.
  it('keeps the toolbar and the ruler whole: only the tracks give way, to nothing', () => {
    expect(rule(ARRANGEMENT, '.wavelyne-arr-grid').get('min-height')).toBe(
      'calc(var(--ruler-height) + var(--scrollbar-size))',
    );
    expect(rule(ARRANGEMENT, ".wavelyne-arr-grid[data-lyrics='true']").get('min-height')).toBe(
      'calc(var(--ruler-height) + var(--lyric-lane-height) + var(--scrollbar-size))',
    );
    expect(
      rule(ARRANGEMENT, '.wavelyne-arrangement').get('min-height'),
      'a zero minimum lets the column squeeze the toolbar and the ruler',
    ).toBe('auto');
    expect(
      rule(ARRANGEMENT, '.wavelyne-region-body:has(> .wavelyne-arrangement)').get('overflow'),
      'a region that scrolls slides the toolbar away under its heading',
    ).toBe('clip');
  });

  // ▶ The probe's window: the toolbar's readout ran past the region's edge
  // ("… of 120" cut off), and the region grew a native scrollbar SIDEWAYS —
  // which slides the whole arrangement, headers and all, under the producer.
  it('wraps its toolbar, so a narrow region never scrolls the arrangement sideways', () => {
    expect(rule(ARRANGEMENT, '.wavelyne-arr-toolbar').get('flex-wrap')).toBe('wrap');
  });

  // ⛔ The owner's screenshot, 2026-10-31: the stage open, the arrangement's region short, the
  // wrapped toolbar's first row cut off under the region's heading. It stays at the top.
  it('keeps its toolbar at the top of a short region, drawn over what scrolls under it', () => {
    const toolbar = rule(ARRANGEMENT, '.wavelyne-arr-toolbar');
    expect(toolbar.get('position'), '⛔⛔ the toolbar scrolls away with the region').toBe('sticky');
    expect(toolbar.get('inset-block-start')).toBe('0');
    expect(toolbar.get('background'), '⛔⛔ what scrolls under it shows through').toBeTruthy();
  });

  // ⚠ `hidden` is still a scroll container: a header control focused from the
  // keyboard scrolled the column natively, out of step with the canvas beside
  // it. `clip` cannot be scrolled at all, so the arrangement's one position
  // (`scrollY`) is the only way a header ever moves.
  it('clips the header column, so nothing but the one position can move it', () => {
    expect(rule(ARRANGEMENT, '.wavelyne-arr-headers').get('overflow')).toBe('clip');
  });
});

describe('⛔ B — PACK is never squeezed below its own heading', () => {
  // ▶ On the Instruments shelf PACK was 19 px tall holding 119 px: its sticky
  // heading alone is 25 px, and Export and ✕ were out of the pointer's reach.
  // ⚠ `overflow-y: auto` makes a flex item's automatic minimum ZERO, so the
  // browser list's long content took the pack down with it as it shrank.
  it('keeps what it holds, up to its own cap, and scrolls inside that', () => {
    const pack = rule(PREVIEW, '.wavelyne-pack');
    expect(pack.get('overflow-y'), 'the premise: the pack scrolls itself').toBe('auto');
    expect(pack.get('max-height'), 'a full pack of 25 is capped, and scrolls').toMatch(/rem$/);
    expect(shrinkOf(pack), 'the pack shrinks with the list beside it').toBe('0');
  });

  it('leaves the shrinking to the browser list, which has a floor of its own', () => {
    const list = rule(PREVIEW, '.wavelyne-plugins-scroll');
    expect(shrinkOf(list)).toBe('1');
    expect(list.get('min-height')).toMatch(/rem$/);
  });
});

describe('⛔ C — the drum grid keeps its room in the editor', () => {
  // ▶ In the default 260 px editor the grid opened 0 px tall: the automation
  // lane (197 px) and the take lanes (98 px) keep `flex: 0 0 auto`, and the
  // grid's `min-height: 0` gave everything up to them — its toolbar and rows
  // then painted over the lanes, and no pad row showed at all.
  it('never shrinks below its toolbar and its first rows: the lanes under it give way', () => {
    const drums = rule(ARRANGEMENT, '.wavelyne-drums');
    expect(shrinkOf(drums), 'the grid is what gives way to the lanes').toBe('0');
    expect(drums.get('flex'), 'and it takes whatever room is left over').toMatch(/^1 /);
  });

  it('clips what it holds, so nothing of it paints over the lanes', () => {
    // ⚠ `clip`, not `hidden`: a hidden box is still a scroll container, which
    // a focused cell could scroll with no scrollbar to bring the toolbar back.
    expect(rule(ARRANGEMENT, '.wavelyne-drums').get('overflow')).toBe('clip');
  });

  it('floors its rows at whole rows, at least three, and scrolls the rest', () => {
    const body = rule(ARRANGEMENT, '.wavelyne-drums-body');
    // ⚠ A zero basis, so the grid's own size counts this floor and not every
    // row of a 33-pad kit — the rows scroll inside the body instead.
    expect(body.get('flex')).toBe('1 1 0px');
    expect(body.get('overflow')).toBe('auto');
    const floor = /^calc\((\d+) \* (\d+)px\)$/.exec(body.get('min-height') ?? '');
    expect(floor, `the floor is not whole rows: ${body.get('min-height')}`).not.toBeNull();
    expect(Number(floor?.[2]), 'a row is `LANE_HEIGHT` tall').toBe(LANE_HEIGHT);
    expect(Number(floor?.[1])).toBeGreaterThanOrEqual(3);
  });
});

describe('⛔ the piano roll keeps its room in the editor, as the drum grid does', () => {
  // ▶ It shares the editor with the same rigid lanes — automation (197 px) and
  // takes (98 px) — and `.wavelyne-roll-body { flex: 1; min-height: 0 }` gave
  // them everything: the notes squeezed to nothing at the default 260 px, and
  // the lanes overflowing the body painted over the keyboard under it.
  it('never shrinks its body below the notes’ floor and its lanes: the editor scrolls to them', () => {
    const body = rule(EDITOR, '.wavelyne-roll-body');
    expect(shrinkOf(body), 'the roll is what gives way to its lanes').toBe('0');
    expect(body.get('flex')).toMatch(/^1 /);
  });

  it('keeps a floor of notes — an octave of rows at the default zoom', () => {
    const canvas = rule(EDITOR, '.wavelyne-roll-body > .wavelyne-roll-canvas');
    // ⚠ A zero basis: the canvas's drawn size must never become its own floor.
    expect(canvas.get('flex')).toBe('1 1 0px');
    const floor = /^calc\((\d+) \* (\d+)px\)$/.exec(canvas.get('min-height') ?? '');
    expect(floor, `the floor is not whole rows: ${canvas.get('min-height')}`).not.toBeNull();
    expect(Number(floor?.[2]), 'a row is the roll’s `ROW_HEIGHT`').toBe(ROW_HEIGHT);
    expect(Number(floor?.[1])).toBeGreaterThanOrEqual(12);
  });

  it('⚠ still clips the notes it draws', () => {
    expect(rule(EDITOR, '.wavelyne-roll-canvas').get('overflow')).toBe('hidden');
  });
});

describe('⛔ D — the Lessons panel is a column, never narrower than one key (TASK-401)', () => {
  // ⚠ Not a release-window finding but the same kind of rule: jsdom lays
  // nothing out, so the column's size is held where it comes from. A lesson's
  // text reads in a column beside the centre (`AppFrame`), and its keys need a
  // key's width, as the room's and the explorer's do.
  it('takes its own stored width and does not shrink: the centre gives way', () => {
    const column = rule(LAYOUT, ".wavelyne-region[data-size='lessons']");
    expect(column.get('width')).toBe('var(--lessons-width)');
    expect(shrinkOf(column)).toBe('0');
  });

  it('is floored at one command key, as the other side columns are', () => {
    const floor = rule(LAYOUT, '.wavelyne-column').get('min-width');
    expect(floor).toBe('calc(var(--hard-key-w) + 2 * var(--space-4) + 2px)');
    expect(rule(LAYOUT, ".wavelyne-region[data-size='lessons']").get('min-width')).toBe(floor);
    expect(rule(LAYOUT, ".wavelyne-region[data-size='room']").get('min-width')).toBe(floor);
  });
});
