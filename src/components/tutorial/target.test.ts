/**
 * ⛔ **Found by its box; ringed only where it shows** — review, 2026-10-30
 * (C-6, and the review of its fix).
 *
 * ▶ A row scrolled past its list's edge keeps its box, so the ring was drawn
 * over whatever lay below the list (C-6). ⚠ The first fix made "found" mean
 * "showing", and then a row below the fold was never found — so never
 * revealed, and the walkthrough sent the producer back to the places list. A
 * control is FOUND by having a box, revealed in its own list, and RINGED only
 * where some of it shows.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import type { TutorialStep } from '../../state/tutorial';

import { findTarget, hasBox, inView, ringBox } from './target';

function boxed(element: HTMLElement, top: number, height: number): void {
  vi.spyOn(element, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, top, 200, height));
}

/** A list that scrolls, 100 high, with one row at `top`. */
function listWithRowAt(top: number): HTMLElement {
  const list = document.createElement('div');
  list.style.overflow = 'auto';
  const row = document.createElement('button');
  list.append(row);
  document.body.append(list);
  boxed(list, 0, 100);
  boxed(row, top, 20);
  return row;
}

afterEach(() => {
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

describe('⛔ found, then ringed', () => {
  it('a row inside its list’s visible box is found and shows', () => {
    const row = listWithRowAt(50);
    expect(hasBox(row)).toBe(true);
    expect(inView(row)).toBe(true);
  });

  it('⛔ a row below the fold is still found, so it can be revealed', () => {
    expect(hasBox(listWithRowAt(400))).toBe(true);
  });

  it('⛔ but it is not ringed until it shows', () => {
    expect(inView(listWithRowAt(400))).toBe(false);
  });

  it('a box with no size is neither', () => {
    const row = document.createElement('button');
    document.body.append(row);
    boxed(row, 0, 0);
    expect(hasBox(row)).toBe(false);
    expect(inView(row)).toBe(false);
  });
});

describe('⛔ only Wavelyne’s own rows are the three', () => {
  it('rings the row the browser marks bundled, never another claiming its id', () => {
    // ▶ The review of M2's review fixes (2026-10-30, C-9): the walkthrough
    // ringed any row carrying Takelight's id, an impostor's included.
    for (const bundled of [false, true]) {
      const row = document.createElement('li');
      row.setAttribute('data-testid', 'plugin-com.freallyproducts.takelight');
      if (bundled) row.setAttribute('data-bundled', 'true');
      document.body.append(row);
    }
    const step = {
      id: 'find',
      title: '',
      about: '',
      names: [],
      targets: [
        {
          testId: 'plugin-com.freallyproducts.takelight',
          all: true,
          bundled: true,
          say: '',
          drawnBy: '',
        },
      ],
    } as unknown as TutorialStep;
    const found = findTarget(step, document, () => true);
    expect(found?.elements).toHaveLength(1);
    expect(found?.elements[0]?.getAttribute('data-bundled')).toBe('true');
  });
});

describe('⛔ where the ring goes when its control is cut off', () => {
  it('rings the visible part of its card, in a region that cannot scroll', () => {
    // ▶ The release window, 2026-10-30 (the M2 probe): in a short Editor panel
    // the rack clips its cards (it never scrolls vertically, on purpose), so
    // Takelight's Open sat below the edge, and the walkthrough drew no ring at
    // all. Nothing can reveal it, so the card it is on is ringed.
    // ⚠ As the window has it: the rack (`hidden`) inside the panel's body
    // (`auto`). The probe's second run found the body taken for a list that
    // could reveal the control — but it cannot scroll what the rack cuts off.
    const body = document.createElement('div');
    body.style.overflow = 'auto';
    const region = document.createElement('div');
    region.style.overflow = 'hidden';
    const card = document.createElement('div');
    card.setAttribute('data-testid', 'device-card-x');
    const open = document.createElement('button');
    card.append(open);
    region.append(card);
    body.append(region);
    document.body.append(body);
    boxed(body, 0, 400);
    boxed(region, 0, 100);
    boxed(card, 50, 200);
    boxed(open, 200, 20);
    expect(ringBox(open)).toMatchObject({ top: 50, height: 50 });
  });

  it('rings nothing yet where a list can scroll it into view', () => {
    expect(ringBox(listWithRowAt(400))).toBeNull();
  });

  it('rings the control itself where it shows', () => {
    expect(ringBox(listWithRowAt(50))).toMatchObject({ top: 50, height: 20 });
  });
});
