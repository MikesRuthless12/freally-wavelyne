/**
 * ⛔⛔ **WHICH WORDS ARE LIT, IN ONE PLACE** — TASK-118, TASK-119, § F-14.
 *
 * ⛔ **Three surfaces ask this question and there must be one answer.** The
 * Lyric Lane draws the line blocks with `aria-current` on the one being sung;
 * the floating prompter and the detached window both draw the words themselves
 * at prompter size. Build Philosophy § 5: two copies of this arithmetic would be
 * a lane that lit one line while the prompter over it lit another — and the
 * producer looking at both is the one person guaranteed to notice.
 *
 * ⛔ **The tick comes from the meter snapshot and from nowhere else.** § F-14:
 * *"Never let the prompter lag the transport. It is driven by the same tick
 * source as the playhead, never by a timer."* [`useLit`] subscribes to
 * `onSnapshot` in `state/meters.ts` — the binary read the playhead, the ruler
 * and the readout all come from — so there is no `setInterval`, no `setTimeout`,
 * no `Date.now()` and no interpolation in this file or in either of its callers.
 * `lyricsync.test.tsx` and `prompter.modes.test.tsx` both install fake timers
 * and never advance them, so a version that grew one cannot pass either.
 *
 * ⚠ **It computes two numbers and writes them through `setState` only when they
 * change.** `meters.ts:271` records what the alternative cost the arrangement:
 * two hundred `Row` objects rebuilt twelve thousand times a second. A stopped
 * transport costs nothing here; a rolling one costs one render per syllable,
 * which is what a moving highlight is worth.
 */

import { useEffect, useRef, useState } from 'react';

import type { LyricLine } from '../../bindings/LyricLine';
import type { PunchSpan } from '../../bindings/PunchSpan';
import { SUBTICKS_PER_TICK } from '../../state/arrangement';
import { onSnapshot } from '../../state/meters';

/** Which line and which syllable inside it the playhead is on, or `-1` for none. */
export interface Lit {
  readonly line: number;
  readonly syllable: number;
  /**
   * ⛔ **The last line whose start the playhead has passed**, or `-1` before the
   * first. Equal to `line` inside a line; in a gap between two, the one just
   * sung. ⚠ Where the prompter's column SITS, never what it lights — see
   * `PrompterView`'s `anchor`.
   */
  readonly passed: number;
}

/**
 * ⛔ **Which line and which syllable are lit at a tick.**
 *
 * ⛔ **The same arithmetic `wavelyne_project::lyrics` holds**, and it is written
 * out here rather than round-tripped because the answer is needed on the frame
 * the playhead moved — an `invoke` per frame is exactly the shape `prd.md` § 2.4
 * names as the mistake the meter path exists to avoid. ⚠ `lyrics_sync.rs` gates
 * the Rust side against a swept range of ticks, and `lyricsync.test.tsx` gates
 * this one against the rendered highlight; neither re-implements the other's
 * check, they both assert the bracketing property.
 */
export function litAt(lines: readonly LyricLine[], tick: number): Lit {
  let line = -1;
  // ⛔⛔ **The line just sung, for the gaps.** ▶ `line` is `-1` between two lines
  // — correctly, nothing is being sung — and the stage used to position itself
  // at `Math.max(-1, 0)`: every instrumental break threw the prompter back to
  // the FIRST line of the song. ⚠ The seam keeps the sheet sorted by start, so
  // the last line starting at or before the tick is the one just sung; `line`
  // keeps its old rule exactly — the FIRST line containing the tick.
  let passed = -1;
  for (let index = 0; index < lines.length; index += 1) {
    const found = lines[index];
    if (found === undefined || found.startTick > tick) continue;
    passed = index;
    if (line < 0 && tick < found.endTick) line = index;
  }
  if (line < 0) return { line: -1, syllable: -1, passed };
  const syllables = lines[line]?.syllables ?? [];
  let syllable = -1;
  for (let index = 0; index < syllables.length; index += 1) {
    // ⛔ `<=`, not `<`. A syllable is lit from the tick it is sung on, and every
    // boundary a `.lrc` produces is an exact one.
    if ((syllables[index]?.tick ?? 0) <= tick) syllable = index;
    else break;
  }
  return { line, syllable, passed };
}

/**
 * ⛔ **The published playhead, as a line and a syllable.**
 *
 * ⚠ `lines` is read through a ref rather than closed over, so the subscription
 * is taken **once** for the life of the surface. Re-subscribing whenever the
 * sheet changed would drop and retake the poller's reference count on every
 * keystroke in the line editor.
 */
export function useLit(lines: readonly LyricLine[]): Lit {
  const [lit, setLit] = useState<Lit>({ line: -1, syllable: -1, passed: -1 });
  const held = useRef<readonly LyricLine[]>(lines);
  held.current = lines;

  useEffect(() => {
    // ⛔⛔ **THE ONE SUBSCRIPTION, AND IT IS THE PLAYHEAD'S.** `onSnapshot` also
    // holds the poller open for as long as this surface is mounted — it is
    // reference-counted, so the arrangement, the lane and the prompter all
    // asking for it is one loop.
    return onSnapshot((snapshot) => {
      const at = litAt(held.current, snapshot.transport.position / SUBTICKS_PER_TICK);
      // ⚠ **Primitives compared, not the object.** Selecting the reading itself
      // would re-render sixty times a second with the transport stopped, because
      // `decodeSnapshot` builds a fresh `transport` on every read and
      // `Object.is` never matches.
      setLit((was) =>
        was.line === at.line && was.syllable === at.syllable && was.passed === at.passed ? was : at,
      );
    });
  }, []);

  return lit;
}

/**
 * ⛔ **Where the prompter is pointed** — § F-14's punch auto-advance.
 *
 * *"Arming a punch range scrolls the prompter to that range's first line and
 * holds it until the punch begins."* ⚠ It moves the **focus**, never the
 * highlight: the words a producer is about to sing are shown early, and nothing
 * is lit until the playhead is actually on them. A highlight that ran ahead
 * would be the prompter lying about where the song is.
 */
export function focusedLine(
  lines: readonly LyricLine[],
  line: number,
  punch: PunchSpan | null,
): number {
  if (punch === null) return line;
  const current = line >= 0 ? lines[line] : undefined;
  if (current !== undefined && current.startTick >= punch.fromTick) return line;
  return lines.findIndex((entry) => entry.endTick > punch.fromTick);
}
