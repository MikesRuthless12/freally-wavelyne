/**
 * ⛔ **The lesson clocks** — Phase M5, TASK-407 (Handscore's owner instruction 42, its TASK-276):
 * this Day's time, every lesson's together, and the days practised — in days, hours, minutes and
 * seconds, as the bridge keeps them in Wavelyne's data folder (`useLessonClock` counts them on
 * the page). ▶ Carried from Handscore's `src/components/Lessons/Clocks.tsx` at `7949472`.
 */

import { useTranslation } from 'react-i18next';

import { useLessons } from '../../score/state/lessons';
import { Display } from '../kit/Panel';

/** Seconds as days, hours, minutes and seconds. */
function dhms(seconds: number): { d: number; h: number; m: number; s: number } {
  const t = Math.max(0, Math.floor(seconds));
  return {
    d: Math.floor(t / 86_400),
    h: Math.floor(t / 3_600) % 24,
    m: Math.floor(t / 60) % 60,
    s: t % 60,
  };
}

export function Clocks({ day }: { day: number | null }) {
  const { t } = useTranslation();
  const clocks = useLessons((s) => s.course?.clocks ?? null);
  if (!clocks) return null;
  const time = (seconds: number) => t('score:lessons.clock.time', dhms(seconds));
  // ⛔ TASK-437H: the clocks in the kit's display strip — a recessed window, tabular figures.
  // ⛔ C1 (488.2): the strip named for what it holds, never for one of its clocks.
  return (
    <Display
      label={t('score:lessons.clock.label')}
      testId="lesson-clocks"
      readouts={[
        ...(day === null
          ? []
          : [
              {
                label: t('score:lessons.clock.day'),
                value: time(clocks.perDay[day] ?? 0),
                testId: 'clock-day',
              },
            ]),
        { label: t('score:lessons.clock.total'), value: time(clocks.total), testId: 'clock-total' },
        {
          label: t('score:lessons.clock.days'),
          value: String(clocks.daysPractised.length),
          testId: 'clock-days',
        },
      ]}
    />
  );
}
