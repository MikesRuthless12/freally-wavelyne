/**
 * ⛔⛔ **THE VELOCITY DEVIATION LANE** — B5-3.
 *
 * ▶ Owner, 2026-09-16: per-note velocity range, Ableton 11's other half of
 * per-note randomness. One bar per note: how far that note's velocity may
 * wander from the one drawn in the velocity lane above.
 *
 * ⚠ **A half-width, applied symmetrically** — the played velocity is
 * `velocity ± deviation`, clamped into 1..=127. ▶ Ableton stores the far end of
 * a range instead; a half-width is the same feature with one fewer invariant,
 * because a far end below the near end is a state a file can hold and a
 * producer cannot mean. See `Note::velocity_deviation`.
 *
 * ⛔ **Separate from the velocity lane rather than a second handle on it.** A
 * lane whose bar meant two things depending on where you grabbed it is a lane a
 * producer changes by accident — and the two are genuinely independent: a whole
 * phrase can wander while its shape stays exactly as it was drawn.
 */

import { useTranslation } from 'react-i18next';

import { editNotes } from '../../../state/editor';

import { NoteLane } from './NoteLane';

export function DeviationLane() {
  const { t } = useTranslation();
  return (
    <NoteLane
      read={(note) => note.velocityDeviation}
      // ⛔ Zero is a real setting: a note that does not wander at all.
      min={0}
      // ⚠ 127 rather than 126, because the sum is CLAMPED into 1..=127 at play
      // time — so the widest honest window is the whole range.
      max={127}
      commit={(changed) => {
        void editNotes((source) => ({
          do: 'setVelocityDeviations',
          source,
          deviations: changed.map(([note, deviation]) => ({ note, deviation })),
        }));
      }}
      testId="roll-deviation-lane"
      label={t('editor.deviation')}
      hint={t('hints.deviationLane')}
    />
  );
}
