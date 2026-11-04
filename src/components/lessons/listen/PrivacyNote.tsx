/**
 * The privacy line — Phase M5, TASK-405 (Handscore's PRD FR-157, FR-165): what is heard is heard
 * on this computer, only while the light is on, and never recorded, kept or sent. And when the
 * open input has been exact zeros for 1.5 s, why it may hear nothing: Windows' microphone privacy
 * setting, macOS's microphone permission, Linux's mixer — the bridge's own reading of the silence.
 *
 * ⛔ **No audio is ever saved** (TASK-405): the sentence is the bridge's promise, and the page
 * keeps it — it only ever reads statuses.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/PrivacyNote.tsx` at `7949472`. ⚠ The
 * sidechain's hint stays for the shape's sake (`devices.sidechain`); Wavelyne's bridge never
 * answers it, being the DAW itself, and its sentence was rewritten for the input a track records
 * from (M2, `listen.silent.sidechain`).
 */

import { useTranslation } from 'react-i18next';

import { SILENT_MS, useListen } from '../../../score/state/listen';
import { SILENT_KEYS, type Silence } from './keys';
import './listen.css';

/** The system the page runs on, as the silence's hint names it. */
function systemOf(userAgent: string): Silence {
  if (/Windows/i.test(userAgent)) return 'windows';
  if (/Mac OS X|Macintosh/i.test(userAgent)) return 'mac';
  return 'linux';
}

export function PrivacyNote() {
  const { t } = useTranslation('score');
  const silent = useListen((s) => s.status.open && s.status.silentMs >= SILENT_MS);
  const sidechain = useListen((s) => s.devices?.sidechain ?? false);
  const why: Silence = sidechain ? 'sidechain' : systemOf(navigator.userAgent);
  return (
    <div className="wavelyne-listen-privacy">
      <p className="wavelyne-listen-privacy-line" data-testid="listen-privacy">
        {t('listen.privacy')}
      </p>
      <p className="wavelyne-listen-privacy-line">{t('listen.headphones')}</p>
      {/* ⚠ Always in the page, empty while sound comes in: a live region must be there before
          it speaks. */}
      <p className="wavelyne-listen-silent" aria-live="polite" data-testid="listen-silent">
        {silent && t(SILENT_KEYS[why])}
      </p>
    </div>
  );
}
