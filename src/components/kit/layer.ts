/**
 * ⛔ **Where a floating layer goes** — a dropdown's list, a menu, a tooltip —
 * TASK-437B. Every one is portalled to `<body>` and placed `fixed` from its
 * anchor's rectangle, so no panel's `overflow` clips it and no region's
 * stacking context traps it (TASK-430A's ClipMenu lesson).
 *
 * ⚠ Below the anchor when it fits, above it when it does not; its start edge on
 * the anchor's start edge (the end edge in a right-to-left page), kept inside
 * the window.
 *
 * ▶ And what the layers share besides: a list's arrow keys past its disabled
 * rows (the dropdowns' and the menu's), and a cap's tooltip text.
 */

/** A rectangle, as `getBoundingClientRect` gives one. */
export interface Rect {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly width: number;
  readonly height: number;
}

/**
 * ⛔ **Whether a scroll moved `anchor` from where it stood when its layer was placed** (`was`) —
 * VC-2's rule, a scroll that moves the anchor closes the layer, read on the anchor itself. ▶ 676's
 * release check: a scroll of the pane holding the field that left it where it stood (the face's
 * `overflow: hidden` panel, 733.9 px before and after) shut every list in it. ⚠ Nothing known of
 * where it stood (`null`): moved, as before.
 */
export function anchorMoved(anchor: Element, was: { top: number; left: number } | null): boolean {
  if (was === null) return true;
  const now = anchor.getBoundingClientRect();
  return Math.abs(now.top - was.top) > 0.5 || Math.abs(now.left - was.left) > 0.5;
}

/** Where a layer of `size` goes beside `anchor`, inside a `view` wide and tall. */
export function place(
  anchor: Rect,
  size: { readonly width: number; readonly height: number },
  view: { readonly width: number; readonly height: number },
  options: { readonly gap?: number; readonly rtl?: boolean } = {},
): { left: number; top: number; above: boolean } {
  const gap = options.gap ?? 4;
  const room = view.height - anchor.bottom - gap;
  const above = room < size.height && anchor.top - gap > room;
  const top = above
    ? Math.max(0, anchor.top - gap - size.height)
    : Math.min(anchor.bottom + gap, Math.max(0, view.height - size.height));
  const wanted = options.rtl === true ? anchor.right - size.width : anchor.left;
  const left = Math.min(Math.max(0, wanted), Math.max(0, view.width - size.width));
  return { left, top, above };
}

/** A list's next enabled row from `from` going `step`, wrapping; `from` if none (`-1` if empty). */
export function nextEnabled(disabled: readonly boolean[], from: number, step: 1 | -1): number {
  const count = disabled.length;
  if (count === 0) return -1;
  for (let i = 1; i <= count; i += 1) {
    const at = (((from + step * i) % count) + count) % count;
    if (disabled[at] !== true) return at;
  }
  return from;
}

/**
 * A list's first enabled row from the start (`1`) or the end (`-1`); `-1` when none is.
 * ⛔ 488.2: never `nextEnabled`'s "`from` if none" — from the end that is `length`, a row that
 * does not exist, which a list then named as its active descendant.
 */
export const edge = (disabled: readonly boolean[], step: 1 | -1): number =>
  disabled.every((off) => off)
    ? -1
    : nextEnabled(disabled, step === 1 ? -1 : disabled.length, step);

/** A cap's tooltip (`data-tip`): its name, and why it is disabled while it is. */
export function tipOf(
  label: string,
  disabled: boolean | undefined,
  reason: string | undefined,
): string {
  return disabled === true && reason !== undefined && reason !== ''
    ? `${label} — ${reason}`
    : label;
}

/** Whether the page reads right to left (Arabic). */
export function pageIsRtl(): boolean {
  return typeof document !== 'undefined' && document.documentElement.dir === 'rtl';
}
