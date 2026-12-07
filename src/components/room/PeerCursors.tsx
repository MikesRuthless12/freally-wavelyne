/**
 * ⛔⛔ **LIVE CURSORS OVER THE ARRANGEMENT — TASK-105, and this is the caller.**
 *
 * ▶ **Roadmap TASK-105:** *"Presence, roster, peer colours and live cursors."*
 *
 * ⚠ **`PeerCursor` existed for an hour with nothing rendering it**, which in
 * this project is the single most-recorded defect: a mechanism that is correct,
 * tested, and reachable by nobody — fourteen instances and counting. ▶ This
 * file is the answer to *"what draws it?"*, and it is wired into
 * `Arrangement.tsx` rather than left as a component somebody could import.
 *
 * ## ⛔ Fractions in, pixels out — and only here
 *
 * A cursor crosses the room as two numbers between 0 and 1, because two
 * producers at different zooms on different-sized windows share a *position in
 * the arrangement* and share no pixel whatsoever. ⛔ This component is the one
 * place that turns those back into pixels, against the element they are drawn
 * over — so there is nothing else that could get the conversion different.
 *
 * ## ⚠ It does not participate in the pointer at all
 *
 * `pointer-events: none` on the layer and on every cursor. A collaborator's
 * pointer must never eat this producer's click — the surface underneath is a
 * timeline they are working on.
 *
 * ## ⛔ Nothing here runs when nobody is collaborating
 *
 * ⚠ **The first version kept a parallel `Map` of last-seen times, mutated it
 * during render, rewrote it from an effect, and ran a `setInterval` for the
 * life of the process** — four mechanisms to answer *"when did this peer last
 * move?"*, a render-phase side effect, and a once-a-second re-render for every
 * producer who never opens a room. ▶ The store already knows the answer
 * (`PeerCursorAt.at`), and the timer now exists only while a cursor does.
 */

import { useEffect, useState } from 'react';

import { CURSOR_STALE_MS } from '../../lib/room/cursor';
import { useRoom } from '../../state/room';
import { PeerCursor } from './Roster';

export function PeerCursors({ over }: { readonly over: React.RefObject<HTMLElement | null> }) {
  const cursors = useRoom((state) => state.cursors);
  const members = useRoom((state) => state.members);
  const me = useRoom((state) => state.me);

  // ⚠ Measured rather than assumed: the timeline's size changes with the
  // window, the panel split and the scrollbar, and a cursor placed against a
  // remembered size drifts a little further every resize.
  const [box, setBox] = useState<{ width: number; height: number }>({ width: 0, height: 0 });

  useEffect(() => {
    const element = over.current;
    if (element === null) return;
    const measure = () => {
      setBox({ width: element.clientWidth, height: element.clientHeight });
    };
    measure();
    const watcher = new ResizeObserver(measure);
    watcher.observe(element);
    return () => {
      watcher.disconnect();
    };
  }, [over]);

  // ⛔ **A tick, so a cursor disappears on its own** rather than on the next
  // render somebody else happened to cause. ⚠ It exists only while there is a
  // cursor that could go stale — the dependency is what keeps it off every
  // machine that is not in a room.
  const [, tick] = useState(0);
  const live = cursors.size > 0;
  useEffect(() => {
    if (!live) return;
    const timer = setInterval(() => {
      tick((count) => count + 1);
    }, CURSOR_STALE_MS / 3);
    return () => {
      clearInterval(timer);
    };
  }, [live]);

  if (box.width === 0 || cursors.size === 0) return null;

  const now = Date.now();
  return (
    <div className="wavelyne-peer-cursors" aria-hidden="true" data-testid="peer-cursors">
      {[...cursors.entries()].map(([id, at]) => {
        if (id === me) return null;
        const member = members.find((each) => each.id === id);
        if (member === undefined) return null;
        // ⚠ A peer who alt-tabbed would otherwise leave their pointer frozen on
        // somebody else's timeline for the rest of the session, which reads as
        // presence that is not there.
        if (now - at.at > CURSOR_STALE_MS) return null;
        return <PeerCursor key={id} member={member} x={at.x * box.width} y={at.y * box.height} />;
      })}
    </div>
  );
}
