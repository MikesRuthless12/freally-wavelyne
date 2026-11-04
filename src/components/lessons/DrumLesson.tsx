/**
 * ⛔ **A finger-drumming lesson's pads** — Phase M5, TASK-401 (Handscore's PRD FR-143, FR-156): in
 * the finger-drumming course only, the sixteen pads as the stage's controller lays them out, shown
 * — never struck or edited here: the learner plays the controller — and lit by the run's guide
 * (`padsGuide`): Wait mode's next pads glowing ahead, a wrong pad flagged.
 *
 * ▶ Carried from Handscore's `src/components/Lessons/DrumLesson.tsx` at `7949472`. ⚠ **Its step
 * sequencer did not come**: the lesson's pattern is a pattern of the lesson's scratch project, and
 * Wavelyne's own pattern rack shows it — a second sequencer here would be a copy of it. Each pad is
 * named by its piece.
 *
 * ⛔ **The pads are the stage's** (425.2, BR14): the note each plays is the layout the stage stands
 * them in — the controller's, as Settings ▸ MIDI keeps it, which the bridge planned the fingers on
 * (`stage_get`'s `stand.notes`) — so the panel lights the pads the stage lights. It used the common
 * default (General MIDI 36–51 from the bottom-left) whatever the controller: with the *Performance*
 * layout it named and lit pad 1 for the kick, the stage's low tom. ⚠ The default while the stage
 * stands anything else (the stage and this panel share the application window: neither is ever a
 * window of its own).
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import { inDrumLesson, padsGuide, useLessons } from '../../score/state/lessons';
import { useStageFollow } from '../../stage/follow';
import { DEFAULT_PAD_NOTES, PAD_ROWS } from '../../stage/pads/layout';
import { pieceOf } from '../../stage/pads/lights';

export function DrumLesson() {
  return useLessons(inDrumLesson) ? <DrumLessonPads /> : null;
}

function DrumLessonPads() {
  const { t } = useTranslation();
  const take = useLessons((s) => s.take);
  const notes = useStageFollow((s) =>
    s.stand?.kind === 'pads' ? s.stand.notes : DEFAULT_PAD_NOTES,
  );
  const { guiding, wrong } = useMemo(() => padsGuide(take, notes), [take, notes]);
  return (
    <section
      className="wavelyne-lessons-drums"
      aria-label={t('score:tabs.drums')}
      data-testid="drum-lesson"
    >
      <div
        className="wavelyne-lessons-pads"
        role="group"
        aria-label={t('score:pads.grid')}
        data-testid="drum-lesson-pads"
        data-guiding={guiding.mode}
      >
        {PAD_ROWS.flatMap((first) =>
          [0, 1, 2, 3].map((col) => {
            const pad = first + col;
            const note = notes[pad] ?? DEFAULT_PAD_NOTES[pad] ?? 36;
            const piece = t(`score:pads.piece.${pieceOf(note)}`);
            return (
              <span
                key={pad}
                className="wavelyne-lessons-pad"
                role="img"
                aria-label={t('score:pads.pad', { n: pad + 1, piece })}
                data-guide={(guiding.mode === 'wait' && guiding.next.includes(pad)) || undefined}
                data-wrong={wrong.includes(pad) || undefined}
                data-testid={`drum-lesson-pad-${String(pad)}`}
              >
                {piece}
              </span>
            );
          }),
        )}
      </div>
    </section>
  );
}
