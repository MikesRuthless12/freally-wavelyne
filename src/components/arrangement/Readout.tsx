/**
 * ⛔ **Where the playhead is, where the track ends, and where the ceiling is.**
 *
 * Owner's requirement, 2026-08-26: *"for the time for the arrangement view, it
 * should state where the playhead marker actually is in arrangement view not
 * just 5:00 of 120 min"* — and, asked what else belonged there, *"for the end of
 * the track and the 120 min. total"*. Three numbers, in that order.
 *
 * ⛔ **It has its own frame loop and does not re-render.** Phase Gate 4 found the
 * arrangement, the ruler, the timeline and the transport bar all re-rendering
 * sixty times a second for a value nothing drew, tearing down and re-registering
 * their rAF loops as they went. A readout that changes every frame is the exact
 * shape of that bug, so this writes into its own text node through a ref and
 * React never hears about it.
 *
 * ⚠ **The seconds come from Rust**, over the same tempo map the engine runs —
 * see `meter.rs`'s `Playhead::seconds`. A tick is only a time once a tempo map
 * says so, and `lib/bars.ts` formats seconds and deliberately does not derive
 * them.
 */

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import { SUBTICKS_PER_TICK } from '../../state/arrangement';
import { barBeatAt, formatSeconds } from '../../lib/bars';
import { playheadNow } from '../../state/meters';

interface Props {
  readonly view: ArrangementView;
}

export function Readout({ view }: Props) {
  const { t } = useTranslation();
  const text = useRef<HTMLSpanElement>(null);

  // ⚠ What was last written, so an unchanged frame does not touch the DOM. The
  // playhead moves in subticks and this shows tenths, so most frames are the
  // same string — and a text-node write is a layout invalidation.
  const shown = useRef('');

  useEffect(() => {
    let handle = 0;
    const tick = (): void => {
      const node = text.current;
      if (node !== null) {
        const now = playheadNow();
        const atTick = now === null ? 0 : Math.round(now.position / SUBTICKS_PER_TICK);
        const { bar, beat } = barBeatAt(atTick, view.ppq, view.timeSigMap);
        const next = t('arrangement.readout', {
          bar,
          beat,
          at: formatSeconds(now === null ? 0 : now.seconds),
          end: formatSeconds(view.lengthSeconds),
          limit: view.maxLengthMinutes,
        });
        if (next !== shown.current) {
          shown.current = next;
          node.textContent = next;
        }
      }
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(handle);
    };
  }, [t, view]);

  return (
    <span
      className="ronin-arr-length"
      data-testid="arrangement-length"
      // ⚠ `role="status"` would announce every tenth of a second, which is the
      // opposite of helpful. The ruler carries the accessible playhead value as
      // a slider — this is the sighted producer's readout.
      aria-hidden="true"
      ref={text}
    />
  );
}
