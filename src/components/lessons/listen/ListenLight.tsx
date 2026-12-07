/**
 * ⛔⛔ **THE LISTEN LIGHT** — Phase M5, TASK-405 (Handscore's PRD FR-165).
 *
 * **On exactly while the bridge's input is open** — read from the bridge's own state
 * (`listen_status`, `score/state/listen.ts`), never from what the page asked for — a microphone and
 * the word *Listening*, never colour alone. A polite live region that is always there, so a screen
 * reader hears it come on and go off.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/ListenLight.tsx` at `7949472`,
 * unchanged but for Wavelyne's tokens (`listen.css`). Mounted by the lesson bar and the Listen
 * dialog.
 */

import { useTranslation } from 'react-i18next';

import { useListen } from '../../../score/state/listen';
import './listen.css';

export function ListenLight({ testId = 'listen-light' }: { testId?: string }) {
  const { t } = useTranslation('score');
  const open = useListen((s) => s.status.open);
  return (
    <span
      className="wavelyne-listen-light"
      role="status"
      aria-live="polite"
      data-open={open}
      data-testid={testId}
    >
      {open && (
        <>
          <svg
            className="wavelyne-listen-light-icon"
            viewBox="0 0 16 16"
            width="14"
            height="14"
            aria-hidden="true"
          >
            <rect x="5.25" y="1.5" width="5.5" height="8.5" rx="2.75" fill="currentColor" />
            <path
              d="M3.25 7.75a4.75 4.75 0 0 0 9.5 0M8 12.5v2M5.75 14.5h4.5"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.4"
              strokeLinecap="round"
            />
          </svg>
          <span>{t('listen.light')}</span>
        </>
      )}
    </span>
  );
}
