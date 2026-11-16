/**
 * ⛔⛔ **THE WORDMARK'S TURN, SAID AT THE FRAME CLOCK'S PACE** — TASK-679D (the owner,
 * 2026-11-16: *"60 fps everywhere"*).
 *
 * ▶ **Measured on the release build:** the titlebar's turning name was the idle window's whole
 * cost. A CSS animation runs at the display's rate, and on his 240 Hz screen the turn kept the
 * GPU process at 13 % of a core and the page's compositor at 5 %, for as long as the app was
 * open; stepped sixty times a second it is a fifth of that, and nobody can tell the two apart.
 *
 * So the same turn — the family's (`shell.css` › `wavelyne-wordmark-turn`: hold square, turn to
 * the back, hold, come round, slow through each face and quick through each edge) — is said
 * here as keyframes, one each sixtieth of a second, each held until the next. Between two of
 * them nothing changes, so the display's frames in between draw nothing.
 *
 * ⚠ **The stylesheet's turn is still the turn.** With the frame rate set to the display's own
 * (Settings ▸ Appearance), with reduced motion, and wherever the page cannot animate this way,
 * the CSS runs as it always did. `wordmarkTurn.test.ts` holds these numbers to the stylesheet's.
 */

/** ⛔ The turn's shape, as `shell.css` writes it: its stops (shares of the turn) and its easing. */
export const TURN = {
  /** Square to the viewer until here. */
  holdFront: 0.14,
  /** Showing its back from here… */
  back: 0.5,
  /** …until here. */
  holdBack: 0.64,
  /** `cubic-bezier(x1, y1, x2, y2)`: slow through each face, quick through each edge. */
  easing: [0.62, 0, 0.38, 1],
} as const;

/** A cubic Bézier easing's progress at `x`, both 0 → 1 (CSS's `cubic-bezier`). */
function eased(x: number): number {
  const [x1, y1, x2, y2] = TURN.easing;
  const along = (t: number, a: number, b: number): number =>
    3 * (1 - t) * (1 - t) * t * a + 3 * (1 - t) * t * t * b + t * t * t;
  // ⚠ The curve gives x for t; t for x is found by halving (x rises with t, so it always lands).
  let low = 0;
  let high = 1;
  for (let turn = 0; turn < 40; turn += 1) {
    const middle = (low + high) / 2;
    if (along(middle, x1, x2) < x) low = middle;
    else high = middle;
  }
  return along((low + high) / 2, y1, y2);
}

/** ⛔ Where the turn is at `share` of its length (0 → 1): degrees about the Y axis, 0 → 360. */
export function turnAngle(share: number): number {
  const at = Math.min(1, Math.max(0, share));
  if (at <= TURN.holdFront) return 0;
  if (at <= TURN.back) return 180 * eased((at - TURN.holdFront) / (TURN.back - TURN.holdFront));
  if (at <= TURN.holdBack) return 180;
  return 180 + 180 * eased((at - TURN.holdBack) / (1 - TURN.holdBack));
}

/**
 * One step of the turn: where it is, when, and that it holds until the next. ⚠ A type alias, so
 * it is a `Keyframe` as `Element.animate` takes one.
 */
export type TurnFrame = {
  offset: number;
  transform: string;
  easing: 'steps(1, end)';
};

/**
 * ⛔ **The turn as keyframes**, `perSecond` of them a second over `durationMs`, for
 * `Element.animate`. ⚠ A frame that says the angle already said is left out (the holds are one
 * frame each), and a turn that takes no time (reduced motion) is no frames at all.
 */
export function turnFrames(perSecond: number, durationMs: number): TurnFrame[] {
  const total = Math.round((durationMs / 1_000) * perSecond);
  if (!(total > 0)) return [];
  const frames: TurnFrame[] = [];
  let said: number | null = null;
  for (let at = 0; at <= total; at += 1) {
    const angle = Math.round(turnAngle(at / total) * 100) / 100;
    if (angle === said && at !== total) continue;
    said = angle;
    frames.push({ offset: at / total, transform: `rotateY(${angle}deg)`, easing: 'steps(1, end)' });
  }
  return frames;
}

/** A CSS time (`7000ms`, `3.5s`) in milliseconds; 0 for anything else. */
export function millisecondsOf(time: string): number {
  const text = time.trim();
  const value = Number.parseFloat(text);
  if (!Number.isFinite(value)) return 0;
  return text.endsWith('ms') ? value : text.endsWith('s') ? value * 1_000 : 0;
}
