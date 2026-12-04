/**
 * ⛔ **A fixed-width strip must be able to contain its own controls.**
 *
 * The channel strip is one of the few things in Wavelyne with a hard pixel width,
 * and its button row is the only place where a fixed width meets § F-35's hard
 * hit-target floor. Those two constraints can contradict each other, and when
 * they did, the mute button rendered **outside its own strip** — over the
 * neighbouring one, and off the left edge of the panel entirely for the first
 * track. It shipped in `v0.1.0`.
 *
 * # ⚠ Why nothing caught it
 *
 * The resize sweep (§ F-35) checks `documentElement.scrollWidth` against
 * `clientWidth` — **page-level** overflow. The strips live inside a scrollable
 * mixer region, so a strip overflowing its own box never widened the page and
 * the sweep stayed green at all eight widths.
 *
 * ⛔ And the mixer is **empty in every automated environment**: strips come from
 * the engine, `hasBackend()` is false under Playwright and jsdom, so there was
 * no strip to measure even in principle. A layout test cannot see this. Only the
 * arithmetic can.
 *
 * ⚠ So this reads the numbers out of the stylesheet and the button count out of
 * the component, and does the sum — the same shape as the token gates beside it,
 * which read `tokens.css` as text for their own reason.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { braceBody, declarationsIn, readTokensCss, stripComments } from './tokens.parse';

const LAYOUT_CSS = stripComments(readFileSync(join(__dirname, 'layout.css'), 'utf8'));
const STRIP_TSX = readFileSync(
  join(__dirname, '..', 'components', 'mixer', 'ChannelStrip.tsx'),
  'utf8',
);

/** A `12px`-style value as a number, or `null` when it is not one. */
function pixels(value: string | undefined): number | null {
  if (value === undefined) return null;
  const match = /^(-?\d+(?:\.\d+)?)px$/.exec(value.trim());
  return match?.[1] === undefined ? null : Number(match[1]);
}

/** The value of a `--token`, resolved from `tokens.css`. */
function token(name: string): number {
  const declared = declarationsIn(readTokensCss(), ':root').get(name);
  const value = pixels(declared);
  expect(value, `${name} is not a pixel token: ${declared}`).not.toBeNull();
  return value as number;
}

/**
 * Every ordinary declaration in a rule.
 *
 * ⚠ `declarationsIn` reads **custom properties only** — it is built for the
 * token file, where that is the whole content. This needs `width` and
 * `flex-wrap`, so it reuses the shared `braceBody` scanner rather than adding a
 * second brace matcher outside the canary that guards the first.
 */
function propertiesIn(selector: string): Map<string, string> {
  const out = new Map<string, string>();
  let index = 0;
  while (index < LAYOUT_CSS.length) {
    const brace = LAYOUT_CSS.indexOf('{', index);
    if (brace === -1) break;
    const head = LAYOUT_CSS.slice(index, brace).trim();
    const body = braceBody(LAYOUT_CSS, brace);
    if (body === null) break;
    if (head === selector) {
      for (const [, name, value] of body.text.matchAll(/([a-z-]+)\s*:\s*([^;{}]+);/g)) {
        if (name !== undefined && value !== undefined) out.set(name, value.trim());
      }
    }
    index = body.end;
  }
  return out;
}

/** One declaration from a rule in `layout.css`. */
function rule(selector: string, property: string): string {
  const value = propertiesIn(selector).get(property);
  expect(value, `${selector} has no ${property}`).toBeDefined();
  return value as string;
}

/** `var(--x)` resolved, or a literal `12px`, as a number. */
function resolve(value: string): number {
  const variable = /^var\((--[\w-]+)\)$/.exec(value.trim());
  if (variable?.[1] !== undefined) return token(variable[1]);
  const literal = pixels(value);
  expect(literal, `cannot resolve ${value} to pixels`).not.toBeNull();
  return literal as number;
}

/**
 * How wide one M/S/R/I key is drawn: the rendered toggle key at the strip's
 * size, ⛔ and never under the hit-target floor.
 */
function key(): number {
  return Math.max(
    resolve(rule('.wavelyne-strip-buttons .wavelyne-hard-toggle', '--hard-toggle-size')),
    token('--hit-target-min'),
  );
}

describe('the channel strip fits its own controls', () => {
  it('reads the numbers it is about, so a restructure fails loudly', () => {
    // ⛔ HANDOFF trap 15: a gate that cannot find what it measures must fail,
    // not pass. If the strip stops being fixed-width, or the buttons move, this
    // goes red and somebody re-derives the sum rather than deleting the test.
    expect(rule('.wavelyne-strip', 'width')).toMatch(/^\d+px$/);
    expect(rule('.wavelyne-strip-buttons .wavelyne-hard-toggle', '--hard-toggle-size')).toBe(
      'var(--strip-key-size)',
    );
    expect(rule('.wavelyne-strip-buttons', 'gap')).toBe('var(--space-1)');
  });

  it('has room for a hit target at the floor, inside the padding and the border', () => {
    // ⛔ The invariant. Below this, a control CANNOT be drawn inside the strip
    // at all and something has to give — the width, or the floor, and the floor
    // does not move.
    const width = resolve(rule('.wavelyne-strip', 'width'));
    const [, horizontal] = rule('.wavelyne-strip', 'padding').split(/\s+/);
    const padding = resolve(horizontal ?? '0px');
    const border = 1; // ⚠ `.wavelyne-strip` declares `1px solid`, both sides.
    const content = width - padding * 2 - border * 2;

    const floor = token('--hit-target-min');

    expect(
      content,
      `a ${width}px strip leaves ${content}px of content width, and a hit ` +
        `target at the floor is ${floor}px — no control can fit inside it`,
    ).toBeGreaterThanOrEqual(floor);
  });

  it('⛔ the simple view’s strip is narrower, and still holds its three keys in one row', () => {
    // ⛔ TASK-866 (the owner, 2026-11-14: *"just faders and regular meters"*). The simple
    // view draws solo, mute and arm, three keys, on a narrower strip: narrower than the
    // full one, and never so narrow that a key is pushed onto a second row or out of it.
    const simple = resolve(rule(".wavelyne-mixer[data-view='simple'] .wavelyne-strip", 'width'));
    const full = resolve(rule('.wavelyne-strip', 'width'));
    expect(simple, 'the simple strip is not narrower than the full one').toBeLessThan(full);

    const [, horizontal] = rule('.wavelyne-strip', 'padding').split(/\s+/);
    const content = simple - resolve(horizontal ?? '0px') * 2 - 2;
    const gap = resolve(rule('.wavelyne-strip-buttons', 'gap'));
    const keys = 3;
    expect(
      keys * key() + (keys - 1) * gap,
      `solo, mute and arm need more than the ${content}px a ${simple}px strip has`,
    ).toBeLessThanOrEqual(content);
  });

  it('wraps the button row, because the buttons do not fit on one line', () => {
    // ⛔ **The actual bug.** Four buttons at the floor need 108px and the strip
    // has 62px. Without `flex-wrap`, a flex row does not shrink past its items'
    // `min-width` — it overflows, and `.wavelyne-strip`'s `align-items: center`
    // sends half of that overflow out each side. The mute button landed over the
    // neighbouring strip, and off the panel entirely for the first track.
    const width = resolve(rule('.wavelyne-strip', 'width'));
    const [, horizontal] = rule('.wavelyne-strip', 'padding').split(/\s+/);
    const content = width - resolve(horizontal ?? '0px') * 2 - 2;

    const buttons = [...STRIP_TSX.matchAll(/<HardToggle\b/g)].length;
    expect(buttons, 'no strip keys found — has the class been renamed?').toBeGreaterThan(0);

    const floor = key();
    const gap = resolve(rule('.wavelyne-strip-buttons', 'gap'));
    const onOneLine = buttons * floor + (buttons - 1) * gap;

    if (onOneLine > content) {
      expect(
        rule('.wavelyne-strip-buttons', 'flex-wrap'),
        `${buttons} buttons need ${onOneLine}px on one line and the strip has ` +
          `${content}px, so the row MUST wrap or it will overflow by ` +
          `${onOneLine - content}px — half of it out of each side of the strip`,
      ).toBe('wrap');

      // ⚠ And it needs a width to wrap against. `.wavelyne-strip` centres its
      // children, so without this the row sizes to `max-content` and wrapping
      // is a no-op — which looks like a fix and is not one.
      expect(
        rule('.wavelyne-strip-buttons', 'align-self'),
        'a wrapping row inside a centring column must stretch, or it sizes to ' +
          'its content and never wraps',
      ).toBe('stretch');
    }
  });

  it('fits every wrapped row inside the strip', () => {
    // ⚠ Wrapping is only a fix while at least one button fits per row, and the
    // report says how the row actually breaks — so adding a fifth button shows
    // up as a number here rather than as a surprise on somebody's screen.
    const width = resolve(rule('.wavelyne-strip', 'width'));
    const [, horizontal] = rule('.wavelyne-strip', 'padding').split(/\s+/);
    const content = width - resolve(horizontal ?? '0px') * 2 - 2;

    const buttons = [...STRIP_TSX.matchAll(/<HardToggle\b/g)].length;
    const floor = key();
    const gap = resolve(rule('.wavelyne-strip-buttons', 'gap'));

    const perRow = Math.max(1, Math.floor((content + gap) / (floor + gap)));
    const rows = Math.ceil(buttons / perRow);
    const widest = perRow * floor + (perRow - 1) * gap;

    expect(
      widest,
      `${perRow} buttons per row is ${widest}px in a ${content}px strip`,
    ).toBeLessThanOrEqual(content);

    // ⚠ Not an assertion about the number — a report, so the shape of the row is
    // visible in the run rather than only on a screenshot.
    expect(rows).toBeGreaterThanOrEqual(1);
    console.info(
      `channel strip: ${buttons} buttons, ${perRow} per row, ${rows} row(s), ` +
        `${widest}px of ${content}px used`,
    );
  });

  it('⛔ sits the compressor’s Source picker as the strip’s other pickers sit: in the middle, at its own width (TASK-867)', () => {
    // ⚠ The strip centres what it holds, which is how Heat's character and the
    // input picker sit. The compressor's block stretches what it holds, so a
    // picker in it was as wide as the strip while the two beside it were not
    // (seen in the release window, build 9).
    expect(rule('.wavelyne-strip', 'align-items')).toBe('center');
    expect(rule('.wavelyne-strip-comp > .wavelyne-strip-input', 'align-self')).toBe('center');
  });
});
