/**
 * ⛔ **The lessons panel's words, worked out** — the pure helpers its components share and its
 * tests read: a refusal said, a classic's title folded for search, and a named version's diff said.
 */

import type { i18n as I18n, TFunction } from 'i18next';

import type { Named, SectionChange } from '../../bindings/score';
import type { BridgeError } from '../../score/lib/ipc';

/**
 * ⛔⛔ **A refusal a store kept (`problem`), as a sentence** — the Lessons panel's line and the
 * Listen dialog's, alike (Handscore said it in its session's toast, which did not come).
 *
 * The bridge's own sentence when its catalogue has the key (the `score` namespace: `listen.failed`,
 * `bridge.badArgs`, …), else Wavelyne's own (`translation`); a placeholder the refusal does not
 * carry reads as nothing, never as `{{reason}}`. ⛔ **A key neither holds is said as refused**
 * (`score:bridge.refused`, naming the command): the bridge did answer, so *nothing answered* would
 * be untrue — and the key itself is never shown.
 *
 * ▶ 425.2: one helper where there were two (`LessonsPanel`' `useSaid`, `listen/keys.ts`'
 * `problemOf`), whose fallbacks said different things. ⛔ **The values are handed over as values**
 * (`replace`), never as `t`'s options — the rule `lib/refusal.ts` keeps (398.2 T6): no value a
 * refusal carries can switch the language or nest another key. ⚠ Every key fully named, its
 * namespace first: the panel's `t` and the dialog's (`useTranslation('score')`) read alike.
 */
export function problemOf(problem: BridgeError, i18n: Pick<I18n, 't' | 'exists'>): string {
  const replace = { command: '', reason: '', ...problem.args };
  const key =
    [`score:${problem.key}`, `translation:${problem.key}`].find((each) => i18n.exists(each)) ??
    'score:bridge.refused';
  return i18n.t(key, { replace });
}

/** For search: lower case, without accents ("Für" finds "fur"). */
export const folded = (text: string): string =>
  text.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();

/** A section as the diff names it: its own name, else its kind's in the producer's language. */
function nameOf(named: Named, t: TFunction): string {
  return named.name ?? t(`score:song.kind.${named.kind}`);
}

/** A part as the diff names it. */
function partName(part: string, t: TFunction): string {
  return part === 'drums' ? t('score:song.drums') : t(`score:tabs.${part}`);
}

/** A section's change, said. */
export function changeOf(c: SectionChange, t: TFunction): string {
  switch (c.change) {
    case 'added':
      return t('score:songTools.diff.added', { name: nameOf(c.name, t), n: c.index + 1 });
    case 'removed':
      return t('score:songTools.diff.removed', { name: nameOf(c.name, t), n: c.index + 1 });
    case 'moved':
      return t('score:songTools.diff.moved', {
        name: nameOf(c.name, t),
        from: c.from + 1,
        to: c.to + 1,
      });
    case 'renamed':
      return t('score:songTools.diff.renamed', {
        n: c.index + 1,
        before: nameOf(c.before, t),
        now: nameOf(c.now, t),
      });
    case 'resized':
      return t('score:songTools.diff.resized', {
        name: nameOf(c.name, t),
        n: c.index + 1,
        before: c.before,
        now: c.now,
      });
    case 'notes':
      return t('score:songTools.diff.notes', {
        name: nameOf(c.name, t),
        n: c.index + 1,
        part: partName(c.part, t),
        added: c.added,
        removed: c.removed,
      });
  }
}
