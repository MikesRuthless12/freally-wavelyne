/**
 * ⛔ **The count-in, as a number a producer can watch.**
 *
 * Owner's requirement, 2026-08-26: *"you should also be able to count-in with a
 * metronome if you want, and it should have the seconds before you start the
 * vocal somewhere so you know exactly when you have to start rapping/singing"*.
 *
 * ⛔ **It reads the engine, not a timer of its own.** A `setInterval` started
 * when Record was pressed would drift against the audio thread and be wrong by
 * exactly the amount that matters — a producer starts singing on the number they
 * can see. The seconds are computed on the audio thread over the project's own
 * tempo map and ride in the meter snapshot; see `meter.rs`'s
 * `Playhead::count_in`.
 *
 * ⚠ **Through `useSnapshotText`, which takes the poller's subscription for it.**
 * Its own frame loop would not have been enough: with the arrangement and the
 * mixer both closed nothing was watching meters, the poller was not running, and
 * the count-in would have counted down to nothing at all.
 */

import { useCallback, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { MeterSnapshot } from '../../lib/meterBridge';
import { useSnapshotText } from '../../state/meters';

export function CountIn() {
  const { t } = useTranslation();
  const box = useRef<HTMLOutputElement>(null);

  useSnapshotText(
    box,
    useCallback((snapshot: MeterSnapshot) => {
      // ⚠ `countIn` is zero unless the transport is actually counting in, so
      // this is one test rather than a state comparison that could disagree
      // with the number beside it.
      const left = snapshot.transport.countIn;
      // ⚠ Rounded UP: at 0.4 s left a producer has not missed the downbeat,
      // and a countdown that shows 0 before the take starts is one that has
      // already lied once.
      return left > 0 ? String(Math.max(1, Math.ceil(left))) : '';
    }, []),
  );

  return (
    <output
      className="wavelyne-transport-countin"
      data-testid="transport-countin"
      data-showing="false"
      // ⚠ Announced once when it appears rather than on every tick: a screen
      // reader reading "four, three, two" over a producer counting themselves in
      // is worse than silence.
      aria-label={t('transport.countIn')}
      ref={box}
    />
  );
}
