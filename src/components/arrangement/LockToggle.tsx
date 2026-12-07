/**
 * ⛔⛔ **A TRACK'S LOCK, AS A TOGGLE** — TASK-393A (owner, 2026-11-02: the sheet
 * tray chip's *Lock* "locks the track"; *"the tray's chip, the track's header
 * and the mixer show the same lock"*).
 *
 * ⚠ **One component for the header and the mixer strip**, and the same padlock
 * the tray's chip draws, so the three read as one control. Pressed is locked:
 * the model then refuses every change to the track's notes and clips, and says
 * so; the name, the fader, the pan, mute and solo stay free.
 *
 * ⛔ **A strip button with `aria-pressed`** — gray off, white under the pointer,
 * Freally green on, with or without it (`layout.css`'s `.wavelyne-strip-button`
 * rule, pinned by `styles/toggles.test.ts`). ⚠ Not a hardware key: the
 * header's and the strip's rows of keys are full, and a lock is a small,
 * always-visible state beside the name, as every DAW draws it.
 */

import { useTranslation } from 'react-i18next';

import { setTrackLocked } from '../../state/arrangement';

/** ⚠ The tray chip's padlock, drawn in the button's own ink. */
export const PADLOCK = (
  <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true">
    <rect x="3" y="7" width="10" height="7" rx="1.5" fill="currentColor" />
    <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" fill="none" stroke="currentColor" strokeWidth="1.6" />
  </svg>
);

export function LockToggle({
  track,
  name,
  locked,
  testId,
}: {
  /** The track's id. */
  track: string;
  /** What the producer calls it, for the label. */
  name: string;
  /** Whether its notes and clips are locked — the track row's `locked`. */
  locked: boolean;
  testId: string;
}) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      className="wavelyne-strip-button"
      data-role="lock"
      aria-pressed={locked}
      aria-label={t('trackLock.lock', { track: name })}
      title={t('trackLock.lock', { track: name })}
      data-hint={t('trackLock.hint')}
      data-testid={testId}
      onClick={() => {
        void setTrackLocked(track, !locked);
      }}
    >
      {PADLOCK}
    </button>
  );
}
