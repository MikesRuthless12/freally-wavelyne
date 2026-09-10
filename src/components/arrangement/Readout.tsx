/**
 * ⛔ **Where the playhead is, where the track ends, and where the ceiling is.**
 *
 * Owner's requirement, 2026-08-26: *"for the time for the arrangement view, it
 * should state where the playhead marker actually is in arrangement view not
 * just 5:00 of 120 min"* — and, asked what else belonged there, *"for the end of
 * the track and the 120 min. total"*. Three numbers, in that order.
 *
 * ⛔ **It does not re-render, and it does not own a frame loop.** It writes its
 * text node from the meter snapshot through `useSnapshotText`, which rides the
 * one poller the whole application shares — see `state/meters.ts`.
 *
 * ⚠ **The seconds come from Rust**, over the same tempo map the engine runs, and
 * are published by the audio thread beside the position itself. A tick is only a
 * time once a tempo map says so, and `lib/bars.ts` formats seconds and
 * deliberately does not derive them.
 */

import { useCallback, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { MeterSnapshot } from '../../lib/meterBridge';
import { barBeatAt, formatSeconds } from '../../lib/bars';
import { useSnapshotText } from '../../state/meters';
import { SUBTICKS_PER_TICK } from '../../state/arrangement';

interface Props {
  readonly view: ArrangementView;
}

export function Readout({ view }: Props) {
  const { t } = useTranslation();
  const text = useRef<HTMLSpanElement>(null);

  // ⚠ Constant for as long as the project is: worked out once per view rather
  // than once per snapshot.
  const end = formatSeconds(view.lengthSeconds);

  useSnapshotText(
    text,
    useCallback(
      (snapshot: MeterSnapshot) => {
        const atTick = Math.round(snapshot.transport.position / SUBTICKS_PER_TICK);
        const { bar, beat } = barBeatAt(atTick, view.ppq, view.timeSigMap);
        return t('arrangement.readout', {
          bar,
          beat,
          at: formatSeconds(snapshot.transport.seconds),
          end,
          limit: view.maxLengthMinutes,
        });
      },
      [t, view, end],
    ),
  );

  return (
    <span
      className="wavelyne-arr-length"
      data-testid="arrangement-length"
      // ⚠ `role="status"` would announce every tenth of a second, which is the
      // opposite of helpful. The ruler carries the accessible playhead value as
      // a slider — this is the sighted producer's readout.
      aria-hidden="true"
      ref={text}
    />
  );
}
