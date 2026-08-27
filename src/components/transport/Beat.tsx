/**
 * ⛔ **The metronome's `M`, with a dot each side that swap on every beat.**
 *
 * ```
 *   ●  M  ○          beat 1 — left filled, right hollow
 *   ○  M  ●          beat 2 — they swap
 * ```
 *
 * **Owner's drawing, 2026-08-26.** The pair reads like a conductor's hand rather
 * than a light blinking, which is the whole reason it is two dots and not one.
 *
 * ⛔ **Drawn from the beat the audio thread actually reached**, exactly as the
 * playhead is — never from a `setInterval` at the tempo. A timer drifts against
 * the engine within seconds, and a metronome that disagrees with what a producer
 * hears is worse than none at all.
 *
 * ⚠ **And it needs nothing new on the wire.** The snapshot already carries the
 * playhead, and the playhead **is** what the audio thread reached — so
 * `barBeatAt` gives the beat exactly, for free, with no second source of truth
 * that could disagree with the clicks. HANDOFF predicted this would cost a
 * layout version; it does not.
 *
 * ⛔ **The `M` toggles, and the toggle is an operation.** `settings.metronome`
 * is a project setting, so undo moves this button like any other edit.
 */

import { useCallback, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { MeterSnapshot } from '../../lib/meterBridge';
import { barBeatAt } from '../../lib/bars';
import { edit } from '../../state/arrangement';
import { useSnapshotText } from '../../state/meters';
import { useArrangement } from '../../state/seam';
import { SUBTICKS_PER_TICK } from '../../state/arrangement';

/**
 * The two dots, filled on the left.
 *
 * ⚠ **The glyphs are the drawing.** Writing `left`/`right` into the node and
 * turning it into dots with CSS would put half the picture in a stylesheet and
 * half in a callback; this way the frame loop writes exactly what a producer
 * reads, and there is no state in between to disagree.
 *
 * ⚠ A thin space between them, so the pair reads as one control at 11 px.
 */
const LEFT = '● ○';

/** The same two, filled on the right. */
const RIGHT = '○ ●';

export function Beat() {
  const { t } = useTranslation();
  const dots = useRef<HTMLSpanElement>(null);

  // ⛔ From the PROJECT, not a local flag: the metronome is a project setting
  // that undo can move, so a button holding its own copy would disagree with the
  // session the moment Ctrl+Z was pressed.
  const on = useArrangement((store) => store.view?.settings.metronome ?? false);
  const ppq = useArrangement((store) => store.view?.ppq ?? 960);
  const signatures = useArrangement((store) => store.view?.timeSigMap);

  useSnapshotText(
    dots,
    useCallback(
      (snapshot: MeterSnapshot) => {
        // ⚠ Still, the dots rest: a swap with nothing playing is a metronome
        // claiming to be running.
        const rolling =
          snapshot.transport.state === 'playing' ||
          snapshot.transport.state === 'recording' ||
          snapshot.transport.state === 'countingIn';
        if (!rolling) return '';

        const tick = Math.round(snapshot.transport.position / SUBTICKS_PER_TICK);
        const { beat } = barBeatAt(tick, ppq, signatures ?? []);
        // ⚠ Odd beats fill the left, even beats the right. `beat` counts from
        // one, so beat 1 — the downbeat — is always the left.
        return beat % 2 === 1 ? LEFT : RIGHT;
      },
      [ppq, signatures],
    ),
  );

  return (
    <button
      type="button"
      className="ronin-transport-beat"
      data-role="metronome"
      aria-pressed={on}
      aria-label={t('transport.metronome')}
      title={t('transport.metronome')}
      data-hint={t('hints.metronome')}
      data-testid="transport-metronome"
      onClick={() => {
        void edit({ do: 'setMetronome', on: !on });
      }}
    >
      {/* ⚠ The dots are one text node written by the frame loop, so the swap
          costs no React render at all. CSS turns `left`/`right` into which one
          is filled — see `layout.css`. */}
      <span
        className="ronin-beat-dots"
        data-testid="transport-beat"
        aria-hidden="true"
        ref={dots}
      />
      <span className="ronin-beat-letter" aria-hidden="true">
        M
      </span>
    </button>
  );
}
