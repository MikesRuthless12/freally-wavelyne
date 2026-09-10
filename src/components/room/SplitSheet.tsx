/**
 * ⛔⛔ **THE SPLIT SHEET — WHO WROTE WHAT** — TASK-115A, the caller half.
 *
 * ▶ `build-prompts-guide.md` § F-03, FR-C13: a room ends with a document that
 * says who contributed what, derived from the one operation log rather than kept
 * as a second record that could disagree with the first.
 *
 * # ⛔ THIS PANEL EXISTS BEFORE THE DERIVATION DOES, ON PURPOSE
 *
 * `crates/ronin-ledger` was a workspace member from the first commit with an
 * empty `[dependencies]` and **no crate declaring it** — nine phases of a
 * mechanism with no caller, which is the defect this project has recorded more
 * often than any other. ⚠ So the order was inverted: the path from the crate to
 * this screen is built and proven **red then green** first, and TASK-115's
 * derivation lands into a seam already known to reach a producer's eyes.
 *
 * # ⛔⛔ "NOT DERIVED YET" AND "NOBODY CONTRIBUTED" ARE DIFFERENT SENTENCES
 *
 * An empty `contributions` array means both things and a producer cannot tell
 * which. ⚠ **This is a document people sign**, so `derived` is carried in the
 * type and rendered as two distinct messages. Collapsing them into one *"no
 * contributions"* would be a confidently wrong statement about authorship,
 * which is exactly what this project's *arithmetic, not a model* rule exists to
 * prevent.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend } from '../../lib/backend';

import type { SplitSheet as Sheet } from '../../bindings/SplitSheet';

export function SplitSheet() {
  const { t } = useTranslation();
  const [sheet, setSheet] = useState<Sheet | null>(null);

  // ⚠ Read on mount rather than pushed: the ledger derives from a log that only
  // changes when somebody acts, and a panel that re-derived on every operation
  // would walk the whole log inside a room's busiest moment.
  useEffect(() => {
    void (async () => {
      const next = await callBackend<Sheet>('split_sheet');
      if (next) setSheet(next);
    })();
  }, []);

  return (
    <section className="ronin-split-sheet" data-testid="split-sheet">
      <h3 className="ronin-split-sheet-title">{t('room.splitSheet')}</h3>

      {/*
        ⛔⛔ **ONE CHAIN, BECAUSE THE THREE STATES ARE EXCLUSIVE.**

        ▶ They were three independent conditions, and the third did not test
        `derived` at all — so "not derived yet" and "here are the rows" were kept
        apart by an invariant held **by hand** rather than by the expression. ⚠ In
        a document people SIGN, two of those on screen at once is not a layout
        bug, it is a contradiction about who wrote the music.
      */}
      {sheet === null ? null : !sheet.derived ? (
        // ⛔ The not-yet case, said in those words. See the header.
        <p className="ronin-split-sheet-pending" data-testid="split-sheet-pending">
          {t('room.splitSheetPending')}
        </p>
      ) : sheet.contributions.length === 0 ? (
        <p className="ronin-split-sheet-empty" data-testid="split-sheet-empty">
          {t('room.splitSheetEmpty')}
        </p>
      ) : (
        <ul className="ronin-split-sheet-list">
          {sheet.contributions.map((row) => (
            <li key={row.author} className="ronin-split-sheet-row">
              <span className="ronin-split-sheet-author">{row.author}</span>
              {/*
                ⚠ The share is computed here from two integers rather than sent
                as a float, so the number on screen and the number in the log
                cannot drift. A zero denominator reads as 0 %, never as NaN.
              */}
              <span className="ronin-split-sheet-share">
                {sheet.totalOperations > 0
                  ? Math.round((row.operations / sheet.totalOperations) * 100)
                  : 0}
                %
              </span>
              {/*
                ⚠ **Track names, not roles.** § F-03 models Drums/Melody/Chords,
                and no such field exists on a `Track`; inferring one from the
                drum kit would put a confidently wrong word in a signed document.
              */}
              <span className="ronin-split-sheet-parts">{row.parts.join(', ')}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
