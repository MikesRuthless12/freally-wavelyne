/**
 * ⛔⛔ **WHICH REAL CONTROL A STEP POINTS AT, NOW** — TASK-361G.
 *
 * A step names its targets in order of preference (`state/tutorial.ts`); this
 * walks them against the page as it is and returns the first one on screen.
 * ⛔ **The control itself, found by its `data-testid`** — never a copy of it,
 * and never a position remembered from an earlier look: a splitter dragged, a
 * panel hidden or a menu opened moves or replaces it, and the walkthrough looks
 * again (`Tutorial.tsx` asks on a short beat while it is open).
 */

import { TUTORIAL_PLUGINS, type TutorialStep, type TutorialTarget } from '../../state/tutorial';

import { union, type Box } from './place';

/** The target a step rings, and the elements it found for it. */
export interface Found {
  readonly target: TutorialTarget;
  /** ⚠ One element, or every match for a target that rings them all. */
  readonly elements: readonly Element[];
}

/** Does this overflow value clip what is inside it? */
const clips = (overflow: string): boolean => overflow !== '' && overflow !== 'visible';

/** ⚠ Found: it has a box. A control in a hidden region has none. */
export function hasBox(element: Element): boolean {
  const box = element.getBoundingClientRect();
  return box.width > 0 && box.height > 0;
}

/**
 * ⛔ **Ringed: some of it shows through every scrolling box it sits in** —
 * review, 2026-10-30 (C-6). A row scrolled past its list's edge keeps its box,
 * so the ring was drawn over whatever lay below the list.
 *
 * ⚠ **Only the ring asks this, never the finding.** The first fix made "found"
 * mean "showing", and then a row below the fold was never found, so never
 * revealed (`reveal`), and the walkthrough sent the producer back to the
 * places list. A control is found by its box, brought into view once, and
 * ringed while it shows; a producer who scrolls it away again sees the ring go
 * until it comes back.
 */
export function inView(element: Element): boolean {
  return shownPart(element) !== null;
}

/** The part of `element` that shows through every box that clips it, or `null`. */
function shownPart(element: Element): Box | null {
  const box = element.getBoundingClientRect();
  if (box.width <= 0 || box.height <= 0) return null;
  let { left, top, right, bottom } = box;
  for (let at = element.parentElement; at !== null; at = at.parentElement) {
    const style = getComputedStyle(at);
    // ⚠ The shorthand too: not every engine expands it (jsdom does not).
    if (!clips(style.overflow) && !clips(style.overflowX) && !clips(style.overflowY)) continue;
    const port = at.getBoundingClientRect();
    left = Math.max(left, port.left);
    top = Math.max(top, port.top);
    right = Math.min(right, port.right);
    bottom = Math.min(bottom, port.bottom);
    if (right <= left || bottom <= top) return null;
  }
  return { left, top, width: right - left, height: bottom - top };
}

/**
 * The nearest list that scrolls on purpose (`overflow-y: auto | scroll`) and
 * can bring `element` into view, or `null`.
 *
 * ⚠ **Not past a region that clips without scrolling** (the M2 probe's second
 * run, 2026-10-30): the device rack (`hidden`) sits in the panel's body
 * (`auto`), and scrolling the body cannot show what the rack cuts off.
 */
function scrollerOf(element: Element): HTMLElement | null {
  for (let at = element.parentElement; at !== null; at = at.parentElement) {
    const style = getComputedStyle(at);
    const overflowY = style.overflowY || style.overflow;
    if (overflowY === 'auto' || overflowY === 'scroll') return at;
    if (clips(overflowY)) return null;
  }
  return null;
}

/**
 * ⛔⛔ **WHAT THE RING GOES ROUND** — the control where it shows; nothing yet
 * where a list can scroll it into view (`reveal` is bringing it); and where it
 * sits cut off in a region that cannot scroll, the visible part of the nearest
 * named element holding it.
 *
 * ▶ The release window, 2026-10-30 (the M2 probe): in a short Editor panel the
 * rack clips its cards — it never scrolls vertically, on purpose, so two
 * scrollbars do not fight over one gesture — and Takelight's *Open* sat below
 * the edge. The walkthrough drew no ring at all; now it rings the card, and
 * the step's words say what to press on it.
 */
export function ringBox(element: Element): Box | null {
  const shown = shownPart(element);
  if (shown !== null) return shown;
  if (scrollerOf(element) !== null) return null;
  for (let at = element.parentElement; at !== null; at = at.parentElement) {
    if (!at.hasAttribute('data-testid')) continue;
    const part = shownPart(at);
    if (part !== null) return part;
  }
  return null;
}

/** Every element carrying `id` — or an id starting with it. */
function carrying(root: ParentNode, id: string, prefix: boolean): Element[] {
  return [...root.querySelectorAll(`[data-testid${prefix ? '^' : ''}="${id}"]`)];
}

/**
 * ⛔ **Is this on the rack card of that plugin?** A card carries no plugin id
 * (`bindings/DeviceCard.ts`), so it is known by the name it shows — the
 * plugin's own, and a hosted card's (`data-hosted`), so a stock device that
 * happened to share a word is never taken for it.
 */
function onCardOf(element: Element, plugin: keyof typeof TUTORIAL_PLUGINS): boolean {
  const card = element.closest('[data-testid^="device-card-"]');
  if (card?.getAttribute('data-hosted') !== 'true') return false;
  const name = card.querySelector('.wavelyne-device-name')?.textContent ?? '';
  return name.toLowerCase().includes(TUTORIAL_PLUGINS[plugin].name.toLowerCase());
}

/** Is `element` in the state the target asks for? */
function inState(element: Element, state: TutorialTarget['state']): boolean {
  const disabled = element instanceof HTMLButtonElement && element.disabled;
  if (state === 'enabled') return !disabled;
  if (state === 'disabled') return disabled;
  if (state === 'unselected') return element.getAttribute('aria-selected') !== 'true';
  return true;
}

/**
 * ⛔ **The first of a step's targets that is on screen, or `null`.**
 *
 * ⚠ `shown` is the test of "on screen" — a box, in the window; the tests pass
 * their own, because jsdom lays nothing out.
 */
export function findTarget(
  step: TutorialStep,
  root: ParentNode = document,
  shown: (element: Element) => boolean = hasBox,
): Found | null {
  for (const target of step.targets) {
    const ids = typeof target.testId === 'string' ? [target.testId] : target.testId;
    if (target.whileShown !== undefined) {
      const company = target.whileShown.some((id) => carrying(root, id, false).some(shown));
      if (!company) continue;
    }
    const elements = ids
      .flatMap((id) => carrying(root, id, target.prefix === true))
      .filter(
        (element) =>
          shown(element) &&
          inState(element, target.state) &&
          (target.bundled !== true || element.closest('[data-bundled="true"]') !== null) &&
          (target.onCard === undefined || onCardOf(element, target.onCard)),
      );
    const first = elements[0];
    if (first === undefined) continue;
    return { target, elements: target.all === true ? elements : [first] };
  }
  return null;
}

/** The box round all of `elements`, in client pixels — `place.ts`'s [`union`]. */
export function boxAround(elements: readonly Element[]): Box | null {
  if (elements.length === 0) return null;
  return union(elements.map((element) => element.getBoundingClientRect()));
}

/**
 * ⛔⛔ **BRINGS A CONTROL INTO VIEW IN ITS OWN LIST, AND NOWHERE ELSE.**
 *
 * ▶ The three rows can sit below the fold of a long plugin list. ⚠ **Not
 * `scrollIntoView`**: that scrolls every scrolling ancestor, and the frame's
 * `overflow: hidden` regions count — a region nudged off its edge is a layout
 * the producer cannot put back. So only the nearest list that scrolls on
 * purpose (`overflow-y: auto | scroll`) is moved, and only by what it takes.
 *
 * ⛔ **Reduced motion — the system's or Settings ▸ Appearance ▸ Reduce — jumps
 * rather than glides.**
 */
export function reveal(element: Element, reduced: boolean): void {
  const scroller = scrollerOf(element);
  if (scroller === null || typeof scroller.scrollBy !== 'function') return;
  const box = element.getBoundingClientRect();
  const view = scroller.getBoundingClientRect();
  const by =
    box.top < view.top
      ? box.top - view.top
      : box.bottom > view.bottom
        ? Math.min(box.top - view.top, box.bottom - view.bottom)
        : 0;
  if (by !== 0) scroller.scrollBy({ top: by, behavior: reduced ? 'auto' : 'smooth' });
}
