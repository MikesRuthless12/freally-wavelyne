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
 * ⛔ **Its own frame loop, like the arrangement's readout.** A component that
 * re-rendered every frame would re-render the whole transport bar with it, which
 * is the bug Phase Gate 4 found in four places at once.
 */

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { playheadNow } from '../../state/meters';

export function CountIn() {
  const { t } = useTranslation();
  const box = useRef<HTMLOutputElement>(null);
  const shown = useRef<string | null>(null);

  useEffect(() => {
    let handle = 0;
    const tick = (): void => {
      const node = box.current;
      if (node !== null) {
        const now = playheadNow();
        // ⚠ `countIn` is zero unless the transport is actually counting in, so
        // this is one test rather than a state comparison that could disagree
        // with the number beside it.
        const left = now === null ? 0 : now.countIn;
        // ⚠ Rounded UP: at 0.4 s left a producer has not missed the downbeat,
        // and a countdown that shows 0 before the take starts is one that has
        // already lied once.
        const next = left > 0 ? String(Math.max(1, Math.ceil(left))) : '';
        if (next !== shown.current) {
          shown.current = next;
          node.textContent = next;
          node.dataset.counting = next === '' ? 'false' : 'true';
        }
      }
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(handle);
    };
  }, []);

  return (
    <output
      className="ronin-transport-countin"
      data-testid="transport-countin"
      data-counting="false"
      // ⚠ Announced once when it appears rather than on every tick: a screen
      // reader reading "four, three, two" over a producer counting themselves in
      // is worse than silence.
      aria-label={t('transport.countIn')}
      ref={box}
    />
  );
}
