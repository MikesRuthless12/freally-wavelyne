/**
 * ⛔ **The lesson clocks** — Phase M5, TASK-407 (Handscore's owner instruction 42, its TASK-276):
 * this Day's time, every lesson's together, and the days practised — in days, hours, minutes and
 * seconds, as the bridge keeps them in Wavelyne's data folder (`useLessonClock` counts them on
 * the page). ▶ Carried from Handscore's `src/components/Lessons/Clocks.tsx` at `7949472`.
 */

import { useTranslation } from 'react-i18next';

import { useLessons } from '../../score/state/lessons';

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
  const perDay = day === null ? null : (clocks.perDay[day] ?? 0);
  const row = (label: string, seconds: number, id: string) => (
    <div className="wavelyne-lessons-clock" data-testid={id}>
      <span>{label}</span>
      <span className="wavelyne-lessons-clock-time">
        {t('score:lessons.clock.time', dhms(seconds))}
      </span>
    </div>
  );
  return (
    <div className="wavelyne-lessons-clocks" data-testid="lesson-clocks">
      {perDay !== null && row(t('score:lessons.clock.day'), perDay, 'clock-day')}
      {row(t('score:lessons.clock.total'), clocks.total, 'clock-total')}
      <div className="wavelyne-lessons-clock" data-testid="clock-days">
        <span>{t('score:lessons.clock.days')}</span>
        <span className="wavelyne-lessons-clock-time">{clocks.daysPractised.length}</span>
      </div>
    </div>
  );
}
