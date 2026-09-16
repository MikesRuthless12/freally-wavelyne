/**
 * ⛔⛔ **THE CHANCE LANE** — B5-2.
 *
 * ▶ Owner, 2026-09-16: per-note chance, which Ableton has had since 11 and FL
 * does not have at all. One bar per note, 0 to 100 — drag it down and the note
 * starts sometimes not playing.
 *
 * ⛔ **A LANE, not a mark on the note.** ▶ `paintNotes` already spends the
 * note's opacity on velocity, so a chance drawn into the note itself would be a
 * second meaning on one channel and a producer could not read either. The
 * velocity lane made the same argument in Phase 5 and it holds for the same
 * reason.
 *
 * ⚠ **It draws what was DECLARED, never what was rolled.** What actually sounds
 * is decided per occurrence by `Note::plays_at`, against the position on the
 * timeline — so a lane that drew the roll would flicker, and would be asking
 * the model a question about a playhead it does not have.
 */

import { useTranslation } from 'react-i18next';

import { editNotes } from '../../../state/editor';

import { NoteLane } from './NoteLane';

export function ChanceLane() {
  const { t } = useTranslation();
  return (
    <NoteLane
      read={(note) => note.chance}
      // ⛔ **Zero is a real setting here**, unlike velocity's floor of one: a
      // note at chance 0 never plays, which is a producer muting one voice of a
      // phrase without deleting it.
      min={0}
      // ⚠ **100, because chance is a PERCENTAGE.** A 0–127 range would be a
      // number nobody can aim: "63" does not read as "half".
      max={100}
      commit={(changed) => {
        void editNotes((source) => ({
          do: 'setChances',
          source,
          chances: changed.map(([note, chance]) => ({ note, chance })),
        }));
      }}
      testId="roll-chance-lane"
      label={t('editor.chance')}
      hint={t('hints.chanceLane')}
    />
  );
}
