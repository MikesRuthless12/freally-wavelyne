/**
 * ⛔⛔ **THE FINAL CHECK WINDOW'S FOOT** — THE LAYOUT PASS (TASK-437C): the export's state as an
 * LED word, *Mix it for me* (TASK-420) as a lesser button, and **EXPORT THE MASTERS (n)** — the
 * window's one rendered key, its count following the ticks, disabled with none and saying why.
 */

import { useTranslation } from 'react-i18next';

import { exportMasters, mixItForMe, useFinalCheck } from '../../state/finalcheck';
import { HardButton } from '../hardware/HardButton';
import { LedWord } from '../kit/Panel';

/** ⛔ The foot: what the export did, *Mix it for me*, and the one main key. */
export function FinalCheckFoot() {
  const { t } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const job = useFinalCheck((state) => state.job);
  if (open === null) return null;
  const ticked = open.state.destinations;
  const made = open.state.masters?.masters.length ?? 0;
  // ⚠ *Mix it for me* lands the master on the first ticked row of the table, so it needs one.
  const noRow = !open.destinations.some((row) => ticked.includes(row.id));
  return (
    <footer className="wavelyne-finalcheck-foot">
      <LedWord state={made > 0 ? 'on' : 'off'} testId="finalcheck-export-state">
        {made > 0 ? t('finalcheck.masters.done') : t('finalcheck.layout.notYet')}
      </LedWord>
      <span className="wavelyne-region-fill" aria-hidden="true" />
      {/* ⛔⛔ TASK-420: **Mix it for me** — every unlocked part's cards and level,
          the master landed on the first ticked row; one undo. ⚠ A lesser button:
          the window's one rendered key is the export (THE LAYOUT PASS). */}
      <button
        type="button"
        className="wavelyne-textbutton"
        disabled={noRow || job !== null}
        data-tip={noRow ? t('finalcheck.mixIt.noTick') : t('finalcheck.mixIt.why')}
        onClick={() => {
          void mixItForMe();
        }}
        data-testid="finalcheck-mix-it"
      >
        {job === 'mixit' ? t('finalcheck.mixIt.making') : t('finalcheck.mixIt.button')}
      </button>
      <span className="wavelyne-finalcheck-key">
        <HardButton
          primary
          disabled={ticked.length === 0 || job !== null}
          aria-describedby={ticked.length === 0 ? 'finalcheck-export-why' : undefined}
          onClick={() => {
            void exportMasters();
          }}
          data-testid="finalcheck-export-masters"
        >
          {job === 'masters'
            ? t('finalcheck.masters.making')
            : t('finalcheck.masters.export', { number: ticked.length })}
        </HardButton>
        {ticked.length === 0 && (
          <span
            id="finalcheck-export-why"
            className="wavelyne-finalcheck-why"
            data-testid="finalcheck-export-why"
          >
            {t('finalcheck.layout.noTick')}
          </span>
        )}
      </span>
    </footer>
  );
}
