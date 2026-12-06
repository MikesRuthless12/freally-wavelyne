/**
 * The notes heard — Phase M5, TASK-405 (Handscore's PRD FR-159), in the Listen dialog while its
 * input listens for it: the pitch classes of the last strum or chord, by their names, from the bass
 * up — or, until something is heard, what to do. A lesson's listening is the lesson's: nothing
 * shows then.
 *
 * ⛔⛔ **Never a chord's name** (2026-12-05, the owner's word): naming a chord by comparing what was
 * heard with stored chord templates is what Sunhouse's US 10,283,101 B2 claims (in force to
 * 2035-09-25), so the readout says only which notes it heard.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/ChordReadout.tsx` at `7949472`; the
 * keys are named from `keyName` (`stage/pianos/keys.ts`, the stage's own, Handscore's convention).
 */

import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import { useListen } from '../../../score/state/listen';
import { keyName } from '../../../stage/pianos/keys';
import './listen.css';

/** A pitch class's name (0 = C), as the keys are named, without their octave. */
function noteName(pitchClass: number): string {
  return keyName(12 + (((pitchClass % 12) + 12) % 12)).replace(/0$/, '');
}

export function ChordReadout() {
  const { t } = useTranslation('score');
  const title = useId();
  const listening = useListen((s) => s.status.open && s.status.purpose === 'dialog');
  // Each poll's status is a new object: drawn again only when other notes are heard.
  const chord = useListen(useShallow((s) => s.status.chord));
  if (!listening) return null;
  return (
    <section className="wavelyne-listen-chord" aria-labelledby={title}>
      <h3 id={title} className="wavelyne-listen-label">
        {t('listen.chord.title')}
      </h3>
      {chord ? (
        <p className="wavelyne-listen-chord-heard" data-testid="listen-chord">
          {chord.notes.map(noteName).join(' ')}
        </p>
      ) : (
        <p className="wavelyne-listen-chord-waiting" data-testid="listen-chord-waiting">
          {t('listen.chord.waiting')}
        </p>
      )}
    </section>
  );
}
