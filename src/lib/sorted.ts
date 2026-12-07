/**
 * ⛔ **The one binary search** over a list sorted by a number: the stage's clocks (`noteIndex.ts`
 * re-exports it to its callers), the sheets' bars and measures, the PDF cover's bars. It imports
 * nothing, so the lightest chunk can take it.
 */

/**
 * The index of the last of `items` (sorted by `at`) at or before `t`, or −1
 * when none is.
 */
export function lastAtOrBefore<T>(items: readonly T[], t: number, at: (item: T) => number): number {
  if (items.length === 0 || at(items[0]!) > t) return -1;
  let lo = 0;
  let hi = items.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (at(items[mid]!) <= t) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}
