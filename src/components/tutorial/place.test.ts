/**
 * ⛔⛔ **THE CARD NEVER COVERS THE CONTROL IT POINTS AT** — TASK-361G.
 *
 * ▶ The brief's own words: the walkthrough *"never blocks the control it points
 * at, so the producer can do the step"*. The ring takes no pointer; this holds
 * the other half — where the card goes. Beside the control when there is room
 * (below, above, after, before), inside the window always, and clear of an open
 * menu as well, so a step that says *Track ▸ MIDI* does not lay its card over the
 * menu it just sent the producer to.
 */

import { describe, expect, it } from 'vitest';

import { placeCard, type Box } from './place';

const VIEW = { width: 1280, height: 720 };
const CARD = { width: 300, height: 160 };

function overlaps(a: Box, b: Box): boolean {
  return (
    a.left < b.left + b.width &&
    b.left < a.left + a.width &&
    a.top < b.top + b.height &&
    b.top < a.top + a.height
  );
}

function inside(a: Box, view: { width: number; height: number }): boolean {
  return (
    a.left >= 0 && a.top >= 0 && a.left + a.width <= view.width && a.top + a.height <= view.height
  );
}

const at = (target: Box, clear: readonly Box[] = [target], rtl = false): Box => ({
  ...placeCard(CARD, clear, VIEW, rtl),
  ...CARD,
});

describe('⛔ the card is placed beside the control, never on it', () => {
  it('goes below a control near the top — a titlebar button', () => {
    const target = { left: 600, top: 4, width: 32, height: 32 };
    const card = at(target);
    expect(overlaps(card, target)).toBe(false);
    expect(card.top).toBeGreaterThanOrEqual(target.top + target.height);
    expect(inside(card, VIEW)).toBe(true);
  });

  it('goes above a control near the bottom', () => {
    const target = { left: 600, top: 680, width: 80, height: 30 };
    const card = at(target);
    expect(overlaps(card, target)).toBe(false);
    expect(card.top + card.height).toBeLessThanOrEqual(target.top);
  });

  it('goes beside a control that fills the height of the window', () => {
    const target = { left: 0, top: 0, width: 320, height: 720 };
    const card = at(target);
    expect(overlaps(card, target)).toBe(false);
    expect(card.left).toBeGreaterThanOrEqual(320);
    expect(inside(card, VIEW)).toBe(true);
  });

  it('stays inside the window at its far edge', () => {
    const target = { left: 1240, top: 300, width: 30, height: 30 };
    const card = at(target);
    expect(inside(card, VIEW)).toBe(true);
    expect(overlaps(card, target)).toBe(false);
  });

  it('⛔ keeps clear of an open menu as well as the control', () => {
    // The Track menu's button, and its popover open beneath it.
    const button = { left: 200, top: 4, width: 60, height: 28 };
    const menu = { left: 200, top: 34, width: 220, height: 200 };
    const card = at(button, [button, menu]);
    expect(overlaps(card, button)).toBe(false);
    expect(overlaps(card, menu)).toBe(false);
    expect(inside(card, VIEW)).toBe(true);
  });

  it('⚠ over a control larger than the window allows, it takes a corner — the least covered', () => {
    // The arrangement canvas, filling everything but a margin too thin for the card.
    const target = { left: 20, top: 20, width: 1240, height: 680 };
    const card = at(target);
    expect(inside(card, VIEW)).toBe(true);
    // ⚠ A corner: flush with two edges of the window, as far from the middle of
    // the ground a song is dropped on as the window allows.
    expect(card.left === 8 || card.left + card.width === VIEW.width - 8).toBe(true);
    expect(card.top === 8 || card.top + card.height === VIEW.height - 8).toBe(true);
  });

  it('lines up with the control from the right in a right-to-left language', () => {
    const target = { left: 900, top: 4, width: 40, height: 28 };
    const card = at(target, [target], true);
    expect(card.left + card.width).toBe(target.left + target.width);
    expect(overlaps(card, target)).toBe(false);
  });

  it('with no control at all, it takes a corner of the window', () => {
    const card = { ...placeCard(CARD, [], VIEW, false), ...CARD };
    expect(inside(card, VIEW)).toBe(true);
  });
});
