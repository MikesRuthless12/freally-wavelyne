/**
 * ⛔ **The velocity lane** — TASK-055, FR-021.
 *
 * One bar per note, at the note's own x, whose height is how hard it was
 * struck. Drag a bar to change it.
 *
 * ⚠ **The surface is `NoteLane`'s**, authored once for this and for B5-2's
 * chance and B5-3's velocity deviation. What lives here is the three things
 * that are actually velocity's: which number it reads, that its floor is **1**
 * rather than 0, and which operation a sweep becomes.
 */

import { useTranslation } from 'react-i18next';

import { editNotes } from '../../../state/editor';

import { NoteLane } from './NoteLane';

export function VelocityLane() {
  const { t } = useTranslation();
  return (
    <NoteLane
      read={(note) => note.velocity}
      // ⛔ **One, not zero.** A velocity of zero is a note-OFF in MIDI, so a
      // lane that could set it would be a lane that deletes notes by accident.
      min={1}
      max={127}
      commit={(changed) => {
        void editNotes((source) => ({
          do: 'setVelocities',
          source,
          velocities: changed.map(([note, velocity]) => ({ note, velocity })),
        }));
      }}
      testId="roll-velocity-lane"
      label={t('editor.velocity')}
      hint={t('hints.velocityLane')}
    />
  );
}
