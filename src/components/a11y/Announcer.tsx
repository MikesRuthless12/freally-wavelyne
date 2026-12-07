/**
 * ⛔⛔ **WHAT CHANGES, SAID ALOUD** — TASK-1343 (2), *Accessibility, really good*: a screen reader
 * hears the transport start, stop, count in and record, and a clip arrive, without anyone having to
 * look. One polite live region for the whole app, visually hidden; what it says is the producer's
 * language. ⚠ Polite, never assertive: it waits for the screen reader to finish what it is saying.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useTransportPhase } from '../../state/meters';
import { useArrangement } from '../../state/seam';

/** The transport phases worth saying. */
const SAID = ['playing', 'stopped', 'recording', 'countingIn'] as const;

export function Announcer() {
  const { t } = useTranslation();
  const phase = useTransportPhase();
  const clips = useArrangement((state) => state.clips.length);
  const [said, setSaid] = useState('');
  const lastPhase = useRef(phase);
  const lastClips = useRef(clips);

  useEffect(() => {
    if (
      phase !== null &&
      phase !== lastPhase.current &&
      (SAID as readonly string[]).includes(phase)
    ) {
      setSaid(t(`announce.${phase}`));
    }
    lastPhase.current = phase;
  }, [phase, t]);

  useEffect(() => {
    if (clips > lastClips.current) setSaid(t('announce.clipAdded'));
    lastClips.current = clips;
  }, [clips, t]);

  return (
    <div
      role="status"
      aria-live="polite"
      className="wavelyne-visually-hidden"
      data-testid="announcer"
    >
      {said}
    </div>
  );
}
