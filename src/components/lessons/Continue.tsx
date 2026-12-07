/**
 * ⛔ **Continue where you left off** — Phase M5, TASK-401 (*Continue resumes exactly*; Handscore's
 * owner instruction 43, its TASK-277): the course's exact place — the Day, its step, the word Read
 * Aloud had reached — shown with where it will land and one press away. Any Day can still be
 * opened from the map. ▶ Carried from Handscore's `src/components/Lessons/Continue.tsx` at
 * `7949472`, on Wavelyne's command key.
 */

import { useTranslation } from 'react-i18next';

import { useLessons } from '../../score/state/lessons';
import { HardButton } from '../hardware/HardButton';

/** A few words of the text from the place's word, for the key's line under it. */
function snippet(text: string, at: number, words = 6): string {
  const rest = text
    .slice(Math.max(0, Math.min(text.length, at)))
    .trim()
    .split(/\s+/);
  const shown = rest.slice(0, words).join(' ');
  return rest.length > words ? `${shown}…` : shown;
}

export function Continue() {
  const { t } = useTranslation();
  const place = useLessons((s) => s.course?.place ?? null);
  const text = useLessons((s) => s.course?.placeText ?? '');
  const resume = useLessons((s) => s.resume);
  if (!place) return null;
  return (
    <div className="wavelyne-lessons-continue">
      <HardButton primary data-testid="lesson-continue" onClick={() => void resume()}>
        {t('score:lessons.continue', { day: place.day, step: place.step + 1 })}
      </HardButton>
      {text && <em className="wavelyne-lessons-continue-words">{snippet(text, place.word)}</em>}
    </div>
  );
}
