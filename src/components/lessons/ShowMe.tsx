/**
 * ⛔⛔ **SHOW ME** — Phase M5, TASK-403 (Handscore's owner instructions 131–132, its TASK-376):
 * under a step's Start while its exercise is shown before it is played — **the stage plays it,
 * grading nothing**: the speed (0.5×, 0.75×, 1×), a stretch looped (its first and last bars), and
 * the way back to the step. Wavelyne's own transport plays and pauses it.
 *
 * ▶ Carried from Handscore's `src/components/Lessons/ShowMe.tsx` at `7949472`: its `Segmented`
 * speeds are the hardware set's keys as a radio group, its `Switch` the hardware set's rendered
 * switch (`controls/Toggle`).
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { SPEEDS } from '../../lessons/showMe';
import { useLessons, type Preview } from '../../score/state/lessons';
import { Toggle } from '../controls/Toggle';
import { HardButton } from '../hardware/HardButton';

export function ShowMe({ preview }: { preview: Preview }) {
  const { t } = useTranslation();
  const previewSet = useLessons((s) => s.previewSet);
  const leave = useLessons((s) => s.leavePreview);
  const first = preview.firstBar;
  const last = first + preview.barTicks.length - 1;
  // The stretch a Loop plays: the one looping, else the first two bars after an upbeat.
  const [stretch, setStretch] = useState<[number, number]>(
    () => preview.loop ?? [Math.max(1, first), Math.min(last, Math.max(1, first) + 1)],
  );
  const within = (bar: number) => Math.min(last, Math.max(first, Math.round(bar) || first));
  const change = (next: [number, number]) => {
    setStretch(next);
    // Looping already: the new stretch at once.
    if (preview.loop) void previewSet({ loop: next });
  };

  return (
    <div
      className="wavelyne-lessons-showme"
      role="group"
      aria-label={t('score:lessons.showMe.title')}
      data-testid="show-me"
    >
      <div
        className="wavelyne-lessons-keys"
        role="radiogroup"
        aria-label={t('score:lessons.showMe.speed')}
      >
        {SPEEDS.map((speed) => (
          <HardButton
            key={speed}
            role="radio"
            aria-checked={preview.speed === speed}
            data-testid={`show-me-speed-${String(speed)}`}
            onClick={() => void previewSet({ speed })}
          >
            {`${String(speed)}×`}
          </HardButton>
        ))}
      </div>
      <Toggle
        label={t('score:lessons.showMe.loop')}
        checked={preview.loop !== null}
        onChange={(on) => void previewSet({ loop: on ? stretch : null })}
        testId="show-me-loop"
      />
      <label className="wavelyne-lessons-bars">
        {t('score:chips.bars')}
        <input
          type="number"
          className="wavelyne-lessons-number"
          min={first}
          max={last}
          value={stretch[0]}
          data-testid="show-me-from"
          onChange={(e) => {
            const from = within(Number(e.target.value));
            change([from, Math.max(from, stretch[1])]);
          }}
        />
        –
        <input
          type="number"
          className="wavelyne-lessons-number"
          min={first}
          max={last}
          value={stretch[1]}
          data-testid="show-me-to"
          onChange={(e) => {
            const to = within(Number(e.target.value));
            change([Math.min(stretch[0], to), to]);
          }}
        />
      </label>
      <HardButton data-testid="show-me-back" onClick={() => void leave()}>
        {t('score:lessons.showMe.back')}
      </HardButton>
    </div>
  );
}
