/**
 * ⛔⛔ **THE FINAL CHECK WINDOW'S FOOT** — THE LAYOUT PASS (TASK-437C): the export's state as an
 * LED word, *Mix it for me* (TASK-420) as a lesser button, and **EXPORT THE MASTERS (n)** — the
 * window's one rendered key, its count following the ticks, disabled with none and saying why.
 */

import { useTranslation } from 'react-i18next';

import { exportMasters, landMaster, mixItForMe, useFinalCheck } from '../../state/finalcheck';
import { HardButton } from '../hardware/HardButton';
import { LedWord } from '../kit/Panel';

/** ⛔ The foot: what the export did, *Mix it for me*, and the one main key. */
export function FinalCheckFoot() {
  const { t } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const job = useFinalCheck((state) => state.job);
  if (open === null) return null;
  const count = open.state.targets.length;
  const made = open.state.masters?.masters.length ?? 0;
  return (
    <footer className="wavelyne-finalcheck-foot">
      <LedWord state={made > 0 ? 'on' : 'off'} testId="finalcheck-export-state">
        {made > 0 ? t('finalcheck.masters.done') : t('finalcheck.layout.notYet')}
      </LedWord>
      <span className="wavelyne-region-fill" aria-hidden="true" />
      {/* ⛔⛔ TASK-420: **Mix it for me** — the parts' cards; **Land the master** — its own press, on
          the producer's first master (the owner's choices of 2026-12-05 night). Lesser buttons:
          the window's one rendered key is the export (THE LAYOUT PASS). */}
      <button
        type="button"
        className="wavelyne-textbutton"
        disabled={job !== null}
        data-tip={t('finalcheck.mixIt.why')}
        onClick={() => {
          void mixItForMe();
        }}
        data-testid="finalcheck-mix-it"
      >
        {job === 'mixit' ? t('finalcheck.mixIt.making') : t('finalcheck.mixIt.button')}
      </button>
      <button
        type="button"
        className="wavelyne-textbutton"
        disabled={job !== null}
        data-tip={t('finalcheck.mixIt.landWhy')}
        onClick={() => {
          void landMaster();
        }}
        data-testid="finalcheck-land-master"
      >
        {job === 'land' ? t('finalcheck.mixIt.landing') : t('finalcheck.mixIt.landButton')}
      </button>
      <span className="wavelyne-finalcheck-key">
        <HardButton
          primary
          disabled={job !== null}
          onClick={() => {
            void exportMasters();
          }}
          data-testid="finalcheck-export-masters"
        >
          {job === 'masters'
            ? t('finalcheck.masters.making')
            : t('finalcheck.masters.export', { number: count })}
        </HardButton>
      </span>
    </footer>
  );
}
