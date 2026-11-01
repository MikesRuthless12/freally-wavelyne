/**
 * ⛔ **The instrument browser's four small marks** — the star, PACK's plus, the
 * swap and the cross — TASK-382.
 *
 * ⚠ **Inline SVG in `currentColor`, never a text glyph**, for the reason
 * `PitchModMark` gives in `Browser.tsx`: `∿` drew an empty box because the
 * font had no such character, and `★`, `⟳` and `✕` are the same gamble on the
 * OS UI stack this product draws in. `currentColor`, so each follows its
 * button's own colour through both themes and the toggle states.
 *
 * ⚠ Decorative: the button around each carries the name a screen reader reads.
 */

import type { ReactNode } from 'react';

/** ⚠ The frame every mark is drawn in: one size, hidden from a reader. */
function Mark({ children }: { children: ReactNode }) {
  return (
    <svg
      className="wavelyne-browser-mark"
      viewBox="0 0 16 16"
      aria-hidden="true"
      focusable="false"
    >
      {children}
    </svg>
  );
}

/** The star: hollow when off, filled when on. */
export function StarMark({ on }: { on: boolean }) {
  return (
    <Mark>
      <path
        d="M8 1.6l1.9 4.1 4.5.5-3.3 3.1.9 4.4L8 11.5l-3.9 2.2.9-4.4-3.3-3.1 4.5-.5z"
        fill={on ? 'currentColor' : 'none'}
        stroke="currentColor"
        strokeWidth="1.3"
        strokeLinejoin="round"
      />
    </Mark>
  );
}

/** PACK's plus: a one-shot of this instrument into the rack. */
export function PackMark() {
  return (
    <Mark>
      <rect
        x="2"
        y="4"
        width="12"
        height="9"
        rx="1.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.3"
      />
      <path
        d="M8 6.2v4.6M5.7 8.5h4.6"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
      />
    </Mark>
  );
}

/** The swap: two arrows chasing each other — another take. */
export function SwapMark() {
  return (
    <Mark>
      <path
        d="M3 6.5a5 5 0 0 1 9-1.8M13 9.5a5 5 0 0 1-9 1.8M12.2 1.9v3h-3M3.8 14.1v-3h3"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </Mark>
  );
}

/** The cross: take it out. */
export function CrossMark() {
  return (
    <Mark>
      <path d="M4 4l8 8M12 4l-8 8" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </Mark>
  );
}
