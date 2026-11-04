/**
 * ⛔⛔ **A TAKE'S FEEDBACK** — Phase M5, TASK-406 (Handscore's PRD FR-097, its TASK-229): what went
 * well, then at most three things to fix — **each naming the bar and the beat and giving the fix**,
 * as a teacher says it — and the next practice step. The bridge chooses and orders them; the words
 * are the page's, in every language. A take heard (FR-164) says so: judged by ear.
 *
 * ▶ Carried from Handscore's `src/components/Lessons/Feedback.tsx` at `7949472`. ⚠ This is the
 * lessons' grade. The arrangement's hit-readiness grade is M2's (`score/components/Grade`) and is
 * not repeated here.
 */

import { useTranslation } from 'react-i18next';

import type { Summary } from '../../bindings/score';
import { driftText, issueText } from '../../lessons/feedback';

export function Feedback({ summary }: { summary: Summary }) {
  const { t } = useTranslation();
  return (
    <div className="wavelyne-lessons-feedback" data-testid="lesson-feedback">
      {summary.heard && (
        <p className="wavelyne-lessons-feedback-heard" data-testid="feedback-heard">
          {t('score:lessons.listen.byEar')}
        </p>
      )}
      {summary.good.length > 0 && (
        <p className="wavelyne-lessons-feedback-good" data-testid="feedback-good">
          {summary.good.map((g) => t(`score:lessons.fb.${g}`)).join(' ')}
        </p>
      )}
      {summary.issues.length > 0 && (
        <ol className="wavelyne-lessons-feedback-issues" data-testid="feedback-issues">
          {summary.issues.map((issue, i) => (
            <li key={i}>{issueText(t, issue)}</li>
          ))}
        </ol>
      )}
      {summary.drift && (
        <p className="wavelyne-lessons-feedback-drift" data-testid="feedback-drift">
          {driftText(t, summary.drift)}
        </p>
      )}
      {summary.next && (
        <p className="wavelyne-lessons-feedback-next" data-testid="feedback-next">
          {t('score:lessons.fb.next', {
            from: summary.next.fromBar,
            to: summary.next.toBar,
            bpm: summary.next.bpm,
            times: summary.next.times,
          })}
        </p>
      )}
    </div>
  );
}
