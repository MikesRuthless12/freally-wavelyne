/**
 * ⛔ **What a multi-select's closed box says** — TASK-437B: none, one or two
 * by name, or two and the rest counted (*Spotify, CD (Red Book) +2*).
 */
export function summary(
  names: readonly string[],
  none: string,
  more: (rest: number) => string,
): string {
  if (names.length === 0) return none;
  if (names.length <= 2) return names.join(', ');
  return `${names.slice(0, 2).join(', ')} ${more(names.length - 2)}`;
}
