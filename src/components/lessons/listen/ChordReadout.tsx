/**
 * The chord heard — Phase M5, TASK-405 (Handscore's PRD FR-159), in the Listen dialog while its
 * input listens for it: the last chord the bridge named — its symbol and, beside it, its name in
 * words — or, until one is heard clearly, what to do. A lesson's listening is the lesson's: nothing
 * shows then.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/ChordReadout.tsx` at `7949472`; the
 * keys are named from `keyName` (`stage/pianos/keys.ts`, the stage's own, Handscore's convention)
 * and each quality's words from a written-out table (`keys.ts`).
 */

import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import type { ChordHeard } from '../../../score/lib/bridge-types';
import { useListen } from '../../../score/state/listen';
import { keyName } from '../../../stage/pianos/keys';
import { QUALITY_KEYS } from './keys';
import './listen.css';

/** What follows the root in a chord's symbol. */
const SUFFIX: Record<ChordHeard['quality'], string> = {
  maj: '',
  min: 'm',
  '7': '7',
  maj7: 'maj7',
  m7: 'm7',
  dim: '°',
  aug: '+',
  sus2: 'sus2',
  sus4: 'sus4',
  '5': '5',
};

/** A pitch class's name (0 = C), as the keys are named, without their octave. */
function rootName(root: number): string {
  return keyName(12 + (((root % 12) + 12) % 12)).replace(/0$/, '');
}

/** A chord's symbol: `C♯m`, `G7`, `F`. */
function chordSymbol(chord: ChordHeard): string {
  return rootName(chord.root) + SUFFIX[chord.quality];
}

export function ChordReadout() {
  const { t } = useTranslation('score');
  const title = useId();
  const listening = useListen((s) => s.status.open && s.status.purpose === 'dialog');
  // Each poll's status is a new object: drawn again only when another chord is heard.
  const chord = useListen(useShallow((s) => s.status.chord));
  if (!listening) return null;
  return (
    <section className="wavelyne-listen-chord" aria-labelledby={title}>
      <h3 id={title} className="wavelyne-listen-label">
        {t('listen.chord.title')}
      </h3>
      {chord ? (
        <p className="wavelyne-listen-chord-heard" data-testid="listen-chord">
          <span className="wavelyne-listen-chord-symbol" aria-hidden="true">
            {chordSymbol(chord)}
          </span>
          <span className="wavelyne-listen-chord-words">
            {t('listen.chord.named', {
              root: rootName(chord.root),
              quality: t(QUALITY_KEYS[chord.quality]),
            })}
          </span>
        </p>
      ) : (
        <p className="wavelyne-listen-chord-waiting" data-testid="listen-chord-waiting">
          {t('listen.chord.waiting')}
        </p>
      )}
    </section>
  );
}
