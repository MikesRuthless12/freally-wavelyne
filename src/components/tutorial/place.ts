/**
 * ⛔⛔ **WHERE THE WALKTHROUGH'S CARD GOES** — TASK-361G.
 *
 * ▶ The walkthrough *"never blocks the control it points at, so the producer
 * can do the step"*. The ring round the control takes no pointer at all; the
 * card is the part that could cover something, so it is placed **off** the
 * control and off any menu that is open: below it, else above, else after it,
 * else before it — the first of those that fits inside the window.
 *
 * ⚠ **When none fits** — the arrangement's canvas, which is most of the window
 * and is exactly the ground a song is dropped on — the card takes the corner of
 * the window it covers least of. A corner, because that is where the least of a
 * drop's empty ground is.
 *
 * ⛔ **Physical `left`/`top`, never logical insets** — `IntakeMenu`'s rule: a
 * client rectangle is physical, and an inset that flips under `dir="rtl"` would
 * put the card on the wrong side of the control in Arabic. ⚠ Right-to-left
 * changes only which edge the card lines up with and which side is *after*.
 */

/** A rectangle in client pixels. */
export interface Box {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

/** A size in client pixels. */
export interface Size {
  readonly width: number;
  readonly height: number;
}

/** Where the card's top-left corner goes. */
export interface Point {
  readonly left: number;
  readonly top: number;
}

/** Between the control and the card. */
const GAP = 12;
/** Between the card and the window's edge. */
const EDGE = 8;

/** How much of `b` that `a` covers, in square pixels. */
function covered(a: Box, b: Box): number {
  const width = Math.min(a.left + a.width, b.left + b.width) - Math.max(a.left, b.left);
  const height = Math.min(a.top + a.height, b.top + b.height) - Math.max(a.top, b.top);
  return width > 0 && height > 0 ? width * height : 0;
}

/**
 * The smallest box holding all of `boxes` — ⚠ a `DOMRect` is one, so it is
 * also the box round a set of elements (`target.ts`'s `boxAround`).
 */
export function union(boxes: readonly Box[]): Box {
  const left = Math.min(...boxes.map((box) => box.left));
  const top = Math.min(...boxes.map((box) => box.top));
  const right = Math.max(...boxes.map((box) => box.left + box.width));
  const bottom = Math.max(...boxes.map((box) => box.top + box.height));
  return { left, top, width: right - left, height: bottom - top };
}

/** Below, above, after and before `box`, lined up with its leading edge. */
function besides(box: Box, card: Size, rtl: boolean): readonly Point[] {
  const lined = rtl ? box.left + box.width - card.width : box.left;
  const after = rtl ? box.left - GAP - card.width : box.left + box.width + GAP;
  const before = rtl ? box.left + box.width + GAP : box.left - GAP - card.width;
  return [
    { left: lined, top: box.top + box.height + GAP },
    { left: lined, top: box.top - GAP - card.height },
    { left: after, top: box.top },
    { left: before, top: box.top },
  ];
}

/** A position pulled inside the window, as far as the card's size allows. */
function within(at: Point, card: Size, view: Size): Point {
  const clamp = (value: number, room: number) => Math.max(EDGE, Math.min(value, room - EDGE));
  return {
    left: clamp(at.left, view.width - card.width),
    top: clamp(at.top, view.height - card.height),
  };
}

/**
 * ⛔ **The card's place: beside `clear[0]`, covering none of `clear`.**
 *
 * `clear` is the control first, then anything else that must stay uncovered — a
 * menu the step has the producer open. An empty `clear` is a step with nothing
 * on screen to point at, and the card takes the bottom corner.
 */
export function placeCard(card: Size, clear: readonly Box[], view: Size, rtl: boolean): Point {
  const total = (at: Point) =>
    clear.reduce((sum, box) => sum + covered({ ...at, ...card }, box), 0);

  // ⚠ Beside the control first; then beside the control AND the menu it opens
  // taken together, so a card that cannot sit under a menu button without
  // covering its popover sits under the popover instead.
  const target = clear[0];
  const around = target === undefined ? [] : [target, union(clear)];
  for (const box of around) {
    for (const wanted of besides(box, card, rtl)) {
      const at = within(wanted, card, view);
      if (total(at) === 0) return at;
    }
  }

  // ⚠ No side fits: the corner that covers the least, the bottom-end first.
  const start = EDGE;
  const end = view.width - card.width - EDGE;
  const corners: readonly Point[] = [
    { left: rtl ? start : end, top: view.height - card.height - EDGE },
    { left: rtl ? start : end, top: EDGE },
    { left: rtl ? end : start, top: view.height - card.height - EDGE },
    { left: rtl ? end : start, top: EDGE },
  ].map((corner) => within(corner, card, view));
  let best = corners[0] ?? { left: EDGE, top: EDGE };
  for (const corner of corners) {
    if (total(corner) < total(best)) best = corner;
  }
  return best;
}
