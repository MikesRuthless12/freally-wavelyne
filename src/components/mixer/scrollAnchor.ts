/**
 * ⛔ **THE STRIP AT THE ROW'S LEADING EDGE, HELD THERE** — TASK-866: *"switching
 * keeps the scroll"*.
 *
 * ▶ The mixer's two views draw strips of two widths. A row scrolled to its
 * ninth strip in Full, switched to Simple at the same scroll offset, would show
 * its twelfth: the offset is the same number of pixels and a different place.
 * So the place is what is kept — which strip leads the row, and how far past
 * the edge it starts — and the row is scrolled back to it once the new widths
 * are laid out.
 *
 * ⚠ Measured from the boxes the browser drew, never from a width written here:
 * the strip's width is the stylesheet's.
 */

/** A strip, by the id on its `data-strip`, and where it starts against the row's own edge. */
export interface Anchor {
  readonly id: string;
  readonly offset: number;
}

/** The strips of a row, in the order they are drawn. */
function stripsOf(row: HTMLElement): HTMLElement[] {
  return [...row.querySelectorAll<HTMLElement>('[data-strip]')];
}

/**
 * ⛔ The first strip that is not wholly scrolled past the row's leading edge,
 * and how far from that edge it starts (negative when it straddles it). `null`
 * with no strip in sight.
 */
export function leadingStrip(row: HTMLElement): Anchor | null {
  const edge = row.getBoundingClientRect().left;
  for (const strip of stripsOf(row)) {
    const box = strip.getBoundingClientRect();
    if (box.right > edge) return { id: strip.dataset.strip ?? '', offset: box.left - edge };
  }
  return null;
}

/**
 * ⛔ Scrolls `row` so that `anchor`'s strip starts where it started. ⚠ A strip
 * that is no longer in the row moves nothing.
 */
export function holdStrip(row: HTMLElement, anchor: Anchor): void {
  const strip = stripsOf(row).find((each) => each.dataset.strip === anchor.id);
  if (strip === undefined) return;
  const edge = row.getBoundingClientRect().left;
  const now = strip.getBoundingClientRect().left - edge;
  row.scrollLeft += now - anchor.offset;
}
