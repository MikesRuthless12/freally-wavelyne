/**
 * ⛔ **What is selected, and what a click does to it** — TASK-054.
 *
 * ⚠ **Pure functions over arrays, not a store.** Each surface already owns its
 * own selection — the arrangement keeps clip ids in `state/arrangement`, the
 * piano roll will keep note ids — and moving that into a shared store would
 * make selecting a note clear a clip selection. What they share is the RULES,
 * and the rules are what this is.
 *
 * ⚠ Order is preserved and duplicates cannot happen: a selection is a set that
 * a producer sees as a list, and the first thing they selected staying first is
 * what makes "the anchor" mean anything.
 */

/** What a click on an item should do to the selection. */
export type ClickIntent = 'replace' | 'toggle' | 'keep';

/**
 * ⛔ **What a click means**, from its modifiers alone.
 *
 * - **`Shift`+click toggles**, FR-021. It is the one every editor agrees on.
 * - **A plain click on something already selected KEEPS the selection**, and
 *   that is not an oversight: a producer who selects eight clips and then drags
 *   one of them means to drag all eight. Replacing on press would drop seven
 *   of them the instant the drag began, which is the single most reported
 *   selection bug in every DAW that has had it.
 * - **A plain click on anything else replaces.**
 */
export function clickIntent(id: string, selected: readonly string[], shift: boolean): ClickIntent {
  if (shift) return 'toggle';
  return selected.includes(id) ? 'keep' : 'replace';
}

/** Applies a click to a selection. */
export function afterClick(
  id: string,
  selected: readonly string[],
  shift: boolean,
): readonly string[] {
  switch (clickIntent(id, selected, shift)) {
    case 'toggle':
      return toggle(id, selected);
    case 'keep':
      return selected;
    default:
      return [id];
  }
}

/** Adds an id, or removes it if it is already there. */
export function toggle(id: string, selected: readonly string[]): readonly string[] {
  return selected.includes(id) ? selected.filter((held) => held !== id) : [...selected, id];
}

/**
 * What a marquee leaves selected.
 *
 * ⚠ **`Shift` ADDS rather than replaces**, so a producer can sweep twice over
 * two distant groups. Without it the second sweep silently throws the first
 * away and the only way to select both is to zoom out until they share a
 * screen.
 */
export function afterMarquee(
  caught: readonly string[],
  selected: readonly string[],
  shift: boolean,
): readonly string[] {
  if (!shift) return [...caught];
  const merged = [...selected];
  // ⚠ A `Set` beside the list, not `includes` per id: a shift-sweep across the
  // arrangement can catch two thousand clips on top of two thousand selected.
  const held = new Set(selected);
  for (const id of caught) {
    if (held.has(id)) continue;
    held.add(id);
    merged.push(id);
  }
  return merged;
}

/**
 * ⛔ **What a gesture should act on**, which is not always what is selected.
 *
 * Dragging an unselected item drags **that item**, not the selection — the
 * click that began the drag has already replaced the selection with it, but a
 * caller that has not applied that yet would otherwise move the old selection
 * to the new item's destination.
 */
export function targetsOf(id: string, selected: readonly string[]): readonly string[] {
  return selected.includes(id) ? selected : [id];
}
