/**
 * ⛔⛔ **WHAT A DROPPED SONG MADE** — TASK-361C, TASK-361D.
 *
 * ▶ A Song Mode song dropped out of MIDI Master makes its tracks and sections
 * all at once, and a part that could not keep its sound is one the producer
 * will hear on the wrong instrument. So the drop says both, by name, beside the
 * conversion bar, and goes when it is read.
 *
 * ⚠ **Worded as it draws** (`landedLines`), so a language change re-words it
 * in place. A drop of one loop says nothing: that is noise, not news.
 */

import { useTranslation } from 'react-i18next';

import { dismissLanded, landedLines, useDropLanded } from '../../state/drop';

import { DismissButton, StatusBar } from './StatusBar';

export function DropNotice() {
  const { t, i18n } = useTranslation();
  const landed = useDropLanded((state) => state.landed);
  if (landed === null) return null;
  const lines = landedLines(landed, t, i18n.language);
  if (lines.length === 0) return null;

  return (
    <StatusBar testId="drop-landed">
      {lines.map((line) => (
        <span key={line} className="wavelyne-convert-note">
          {line}
        </span>
      ))}
      <DismissButton onClick={dismissLanded} />
    </StatusBar>
  );
}
