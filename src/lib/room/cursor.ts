/**
 * ⛔⛔ **A PEER'S COLOUR, AND A PEER'S POINTER — TASK-105.**
 *
 * ▶ **Roadmap TASK-105:** *"⛔ A peer's colour (`--peer-1..4`) is **identical in
 * every surface** — cursor, camera ring, chat, Split Sheet row, Kumite
 * indicator."*
 *
 * ⚠ **These two live outside the components that use them for a small reason
 * and a large one.** The small one is `react-refresh/only-export-components`,
 * which is a warning and this tree keeps at zero. ▶ The large one is that
 * *"identical in every surface"* is a claim about a function every surface
 * calls — and a function exported from one component's file is one another
 * component will quietly reimplement rather than import.
 */

import { cursorIsDue, sendCursor } from '../../state/room';

/** ⛔ 1–4, matching the `--peer-1..4` tokens. Assigned once, by arrival order. */
export type PeerColour = 1 | 2 | 3 | 4;

/**
 * ⛔ **What to call a peer who has not typed a name.**
 *
 * ⚠ **One function, for the same reason `peerColour` is one.** The rule was
 * written three times — twice in `Roster` and once in `Chat`, and Chat's was a
 * different expression for the same thing — so a room could show the same
 * silent peer under two different labels in two surfaces.
 *
 * ⚠ The fallback is the peer's own short id rather than a word like
 * "Anonymous", which would read as an account somebody chose not to make.
 */
export function displayName(member: { readonly id: string; readonly handle: string }): string {
  return member.handle.trim() === '' ? member.id.slice(0, 4) : member.handle;
}

/**
 * ⛔⛔ **A PEER'S COLOUR, AS A CSS VALUE.** ⚠ The single mapping — see this
 * file's header for why there must not be a second one.
 *
 * ⛔ **Written out, not built as `` `var(--peer-${colour})` ``**, and the reason
 * is a gate rather than taste. `tokens.defined.test.ts` reads every `var()` in
 * `src/` and checks it against `tokens.css`; an interpolated one appears to it
 * as the token `--peer-`, which does not exist — so the first draft of this
 * function turned a real gate red *and* would have hidden a genuine typo behind
 * the same failure. ▶ Spelled out, all four are checked, and a fifth colour is a
 * type error instead of an undefined custom property that renders as nothing.
 */
const PEER_COLOURS: Readonly<Record<PeerColour, string>> = {
  1: 'var(--peer-1)',
  2: 'var(--peer-2)',
  3: 'var(--peer-3)',
  4: 'var(--peer-4)',
};

/** ⛔ A peer's colour, as a CSS value. See [`PEER_COLOURS`]. */
export function peerColour(colour: PeerColour): string {
  return PEER_COLOURS[colour];
}

/**
 * ⛔ **How long a cursor stays after its peer stops moving.**
 *
 * ⚠ **Without this a peer who alt-tabs leaves their pointer frozen on somebody
 * else's timeline for the rest of the session**, which reads as presence that is
 * not there. ▶ Three seconds survives a pause in movement at
 * `CURSOR_INTERVAL_MS` and is short enough that a stale cursor is not a lie.
 */
export const CURSOR_STALE_MS = 3_000;

/**
 * ⛔ **Report this producer's pointer, as a fraction of `element`.**
 *
 * ⚠ **Fractions, never pixels.** Two producers at different zooms on
 * different-sized windows share a position in the arrangement and share no pixel
 * at all — see `relay.rs`'s `Kind::Cursor`.
 *
 * ⚠ `sendCursor` throttles and does nothing when nobody is in the room, so this
 * is safe on every pointer move. See `CURSOR_INTERVAL_MS` for why that guard is
 * not optional: a send per frame is the shape of a bug this project has had.
 */
export function reportCursor(element: HTMLElement | null, clientX: number, clientY: number): void {
  // ⛔⛔ **THE GUARD COMES BEFORE THE MEASUREMENT, AND THAT IS THE POINT OF IT.**
  //
  // ⚠ `getBoundingClientRect` forces a synchronous layout of the largest element
  // in the application. This runs on `pointermove` over the arrangement, which
  // is mounted always — so the first version made **every producer**, including
  // the overwhelming majority who never open a room, pay a forced reflow at
  // pointer rate, during clip drags, while layout is already dirty.
  // ▶ `sendCursor`'s own throttle protected the IPC and not the measurement,
  // which is the half that costs.
  if (element === null || !cursorIsDue()) return;
  const box = element.getBoundingClientRect();
  if (box.width === 0 || box.height === 0) return;
  const x = (clientX - box.left) / box.width;
  const y = (clientY - box.top) / box.height;
  // ⚠ Outside the surface is not a position in the arrangement, and clamping
  // would pin somebody's cursor to an edge they are nowhere near.
  if (x < 0 || x > 1 || y < 0 || y > 1) return;
  sendCursor(x, y);
}
