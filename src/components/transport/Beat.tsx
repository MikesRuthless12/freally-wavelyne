/**
 * ⛔ **The metronome's `M`, with a dot each side that swap on every beat.**
 *
 * ```
 *   ●  M  ○          beat 1 — left filled, right hollow
 *   ○  M  ●          beat 2 — they swap
 * ```
 *
 * **Owner's drawing, 2026-08-26**, corrected from the built app on 2026-08-27:
 * the `M` sits **between** the dots, and the dots are the size of the Record
 * button's and the same purple as the rest of the active state. The pair reads
 * like a conductor's hand rather than a light blinking, which is the whole
 * reason it is two dots and not one.
 *
 * ⛔ **Drawn from the beat the audio thread actually reached**, exactly as the
 * playhead is — never from a `setInterval` at the tempo. A timer drifts against
 * the engine within seconds, and a metronome that disagrees with what a producer
 * hears is worse than none at all.
 *
 * ⚠ **And it needs nothing new on the wire.** The snapshot already carries the
 * playhead, and the playhead **is** what the audio thread reached — so
 * `barBeatAt` gives the beat exactly, for free, with no second source of truth
 * that could disagree with the clicks.
 *
 * ⛔ **A `data-` attribute, not a text node.** Which dot is filled is a *state*
 * that CSS draws; writing the glyphs as text would put the `M` inside the thing
 * that changes, so it would vanish the moment the transport stopped.
 *
 * ⛔ **The `M` toggles, and the toggle is an operation.** `settings.metronome`
 * is a project setting, so undo moves this button like any other edit.
 */

import { useCallback, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { MeterSnapshot } from '../../lib/meterBridge';
import { barBeatAt } from '../../lib/bars';
import { edit, SUBTICKS_PER_TICK } from '../../state/arrangement';
import { useSnapshotData } from '../../state/meters';
import { useArrangement } from '../../state/seam';

export function Beat() {
  const { t } = useTranslation();
  const pair = useRef<HTMLSpanElement>(null);

  // ⛔ From the PROJECT, not a local flag: the metronome is a project setting
  // that undo can move, so a button holding its own copy would disagree with the
  // session the moment Ctrl+Z was pressed.
  const on = useArrangement((store) => store.view?.settings.metronome ?? false);
  const ppq = useArrangement((store) => store.view?.ppq ?? 960);
  const signatures = useArrangement((store) => store.view?.timeSigMap);

  useSnapshotData(
    pair,
    'beat',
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
        return beat % 2 === 1 ? 'left' : 'right';
      },
      [ppq, signatures],
    ),
  );

  return (
    <button
      type="button"
      className="wavelyne-transport-beat"
      data-role="metronome"
      aria-pressed={on}
      aria-label={t('transport.metronome')}
      // ⚠ The kit's tooltip (THE LAYOUT PASS, TASK-437I), never the browser's own.
      data-tip={t('transport.metronome')}
      data-hint={t('hints.metronome')}
      data-testid="transport-metronome"
      onClick={() => {
        void edit({ do: 'setMetronome', on: !on });
      }}
    >
      {/* ⚠ `data-beat` is written by the frame loop and read by CSS, so the swap
          costs no React render at all — see `layout.css`. */}
      <span
        className="wavelyne-beat"
        data-testid="transport-beat"
        data-beat=""
        aria-hidden="true"
        ref={pair}
      >
        <span className="wavelyne-beat-dot" data-side="left" />
        <span className="wavelyne-beat-letter">M</span>
        <span className="wavelyne-beat-dot" data-side="right" />
      </span>
    </button>
  );
}
