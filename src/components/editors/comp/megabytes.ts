/**
 * ⚠ **Its own module so `ShadowTakes.tsx` exports nothing but a component.**
 *
 * ▶ `react-refresh/only-export-components`: a file that exports both a component
 * and a plain function breaks Fast Refresh — an edit to either one remounts the
 * tree instead of hot-swapping it, and the state a producer had on screen is
 * gone. ⛔ The rule is not cosmetic and the fix is not a disable comment.
 */

/** Bytes in a megabyte, as a producer's file manager counts them. */
const MEGABYTE = 1024 * 1024;

/** What a size reads as. ⚠ One decimal — a shadow strip is not a disk utility. */
export function megabytes(bytes: number): string {
  return (bytes / MEGABYTE).toFixed(1);
}
