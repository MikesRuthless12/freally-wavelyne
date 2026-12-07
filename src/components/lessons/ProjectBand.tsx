/**
 * ⛔⛔ **YOUR PROJECT IS SET ASIDE, SAFE** — Phase M5, TASK-401 (TASK-400's answer, owner
 * 2026-11-04: *"The producer's project is parked, and swapped back … leaving the lesson puts the
 * producer's back exactly"*).
 *
 * A clear band across the top of the Lessons panel while a lesson is open: the producer's own
 * project is set aside in memory — its unsaved changes and its undo history untouched — while the
 * lesson's scratch project fills the arrangement, the mixer and the piano roll; and *Back to my
 * project* (`lessons_exit`) puts it back. The privacy light sits here too, so wherever the panel is
 * scrolled, a lesson listening is never unseen.
 */

import { useTranslation } from 'react-i18next';

import { useLessons } from '../../score/state/lessons';
import { HardButton } from '../hardware/HardButton';
import { ListenLight } from './listen/ListenLight';

export function ProjectBand() {
  const { t } = useTranslation();
  const exit = useLessons((s) => s.exit);
  return (
    <div
      className="wavelyne-lessons-band"
      role="region"
      aria-label={t('lessonsPanel.bandLabel')}
      data-testid="lessons-band"
    >
      <p className="wavelyne-lessons-band-words">{t('lessonsPanel.band')}</p>
      <div className="wavelyne-lessons-keys">
        <ListenLight testId="lessons-band-light" />
        <HardButton primary data-testid="lessons-back" onClick={() => void exit()}>
          {t('lessonsPanel.back')}
        </HardButton>
      </div>
    </div>
  );
}
