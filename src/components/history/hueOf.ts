/**
 * ⚠ **Its own module so `SessionRewind.tsx` exports nothing but a component.**
 *
 * ▶ `react-refresh/only-export-components`: a file that exports both a component
 * and a plain function breaks Fast Refresh — an edit to either one remounts the
 * tree instead of hot-swapping it, and the state a producer had on screen is
 * gone. ⛔ The rule is not cosmetic and the fix is not a disable comment.
 */

/**
 * A stable hue for one author.
 *
 * ⚠ **From the id**, so the same person is the same colour in every session and
 * on every machine — with no table to keep in step and no round trip to ask.
 */
export function hueOf(author: string): string {
  let hash = 0;
  for (const character of author) {
    hash = (hash * 31 + character.charCodeAt(0)) % 360;
  }
  return `${hash}`;
}
