/**
 * ⛔⛔ **A TAKE'S FEEDBACK IN WORDS** — Phase M5, TASK-406 (Handscore's PRD FR-097, its TASK-229):
 * each issue the bridge chose (`wavelyne_score`'s follow feedback) as a teacher says it — **the
 * bar and the beat, and the fix** — from the page's own catalogs, in every language.
 *
 * ▶ Carried from Freally Handscore's `src/lessons/feedback.ts` at `7949472`; its sentences are
 * Handscore's (the `score` namespace's `lessons.fb.*`, all eighteen languages since M2).
 */

import type { TFunction } from 'i18next';

import type { Issue } from '../bindings/score';

/** One issue in words. */
export function issueText(t: TFunction, issue: Issue): string {
  switch (issue.kind) {
    case 'note':
      return t('score:lessons.fb.note', {
        bar: issue.bar,
        beat: issue.beat,
        from: issue.from,
        to: issue.to,
      });
    case 'time':
      return t(issue.late ? 'score:lessons.fb.late' : 'score:lessons.fb.early', {
        bar: issue.bar,
        beat: issue.beat,
        ms: issue.ms,
      });
    case 'stops':
      return t('score:lessons.fb.stops', { count: issue.count });
    case 'touch':
      return t(issue.staccato ? 'score:lessons.fb.staccato' : 'score:lessons.fb.legato', {
        bar: issue.bar,
      });
    case 'loudness':
      return t(issue.soft ? 'score:lessons.fb.soft' : 'score:lessons.fb.loud');
    case 'balance':
      return t(issue.tuneInBass ? 'score:lessons.fb.bassTune' : 'score:lessons.fb.balance');
    case 'top':
      return t('score:lessons.fb.top', { bar: issue.bar });
    case 'held':
      return t('score:lessons.fb.held', { bar: issue.bar });
    case 'together':
      return t('score:lessons.fb.together', { bar: issue.bar });
    case 'pedal':
      return t(issue.legato ? 'score:lessons.fb.pedalLegato' : 'score:lessons.fb.pedal', {
        bar: issue.bar,
      });
    case 'shape':
      return t(`score:lessons.fb.${issue.shape}`);
    case 'pulse':
      return t('score:lessons.fb.pulse', { bar: issue.bar });
    case 'weight':
      return t(issue.ghost ? 'score:lessons.fb.ghost' : 'score:lessons.fb.accent', {
        bar: issue.bar,
      });
  }
}

/** A drum take's place against the grid (FR-143), in words: late, early or on it, and its spread. */
export function driftText(t: TFunction, drift: { meanMs: number; spreadMs: number }): string {
  const ms = Math.round(Math.abs(drift.meanMs));
  const spread = Math.round(drift.spreadMs);
  if (ms < 3) return t('score:lessons.fb.driftOn', { spread });
  return t(drift.meanMs > 0 ? 'score:lessons.fb.driftLate' : 'score:lessons.fb.driftEarly', {
    ms,
    spread,
  });
}
