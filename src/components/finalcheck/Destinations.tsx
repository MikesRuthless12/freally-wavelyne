/**
 * ⛔⛔ **A MASTER FOR EACH DESTINATION** — Phase M6, TASK-417 (PRD FR-125).
 *
 * ▶ *"Tick destinations from the platform table (each row's loudness, ceiling
 * and file, its source and date); one master each from the same mix, exported
 * together."* Each row says its numbers, whether they are the service's own or
 * a working default (the service publishes none), where they were read and on
 * what day — ⛔ and never that a service will accept the file.
 */

import { useTranslation } from 'react-i18next';

import { exportMasters, mixItForMe, tickDestination, useFinalCheck } from '../../state/finalcheck';
import { Toggle } from '../controls/Toggle';
import { HardButton } from '../hardware/HardButton';
import { figure } from '../../finalcheck/report';

import type { LoudnessTarget } from '../../bindings/LoudnessTarget';
import type { MixReport } from '../../bindings/MixReport';

/**
 * ⛔⛔ **WHAT *MIX IT FOR ME* DID** — TASK-420: where the master landed against
 * the destination it was landed on (measured, a mark and a word), what sits on
 * the master, and each part's level by its role.
 */
function MixItReport({ mix }: { readonly mix: MixReport }) {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  const numbers = {
    name: mix.name,
    lufs: figure(mix.integratedLufs, language, 1),
    peak: figure(mix.truePeakDbtp, language, 1),
    target: figure(mix.targetLufs, language, 1),
    tolerance: figure(mix.toleranceLu, language, 1),
    ceiling: figure(mix.ceilingDbtp, language, 1),
  };
  return (
    <section
      className="wavelyne-finalcheck-mixit"
      aria-labelledby="finalcheck-mixit-title"
      data-testid="finalcheck-mix-report"
    >
      <h4 id="finalcheck-mixit-title" className="wavelyne-finalcheck-heading">
        {t('finalcheck.mixIt.title')}
      </h4>
      {/* ⛔ Never colour alone: a mark and a word. */}
      <p data-verdict={mix.lands ? 'pass' : 'fail'} data-testid="finalcheck-mix-lands">
        {mix.lands
          ? `✓ ${t('finalcheck.mixIt.lands', numbers)}`
          : `✗ ${t('finalcheck.mixIt.misses', numbers)}`}
      </p>
      <p className="wavelyne-finalcheck-note">
        {t('finalcheck.mixIt.master', {
          ceiling: figure(mix.ceilingDbtp, language, 1),
          gain: figure(mix.limiterGainDb, language, 1),
          fader: figure(mix.masterGainDb, language, 1),
        })}
      </p>
      {mix.granularOff && (
        <p className="wavelyne-finalcheck-note">{t('finalcheck.mixIt.granularOff')}</p>
      )}
      <p className="wavelyne-finalcheck-note">
        {t('finalcheck.mixIt.cards', { number: mix.cards })}
      </p>
      <table className="wavelyne-finalcheck-table" data-testid="finalcheck-mix-parts">
        <caption>{t('finalcheck.mixIt.levels')}</caption>
        <thead>
          <tr>
            <th scope="col">{t('finalcheck.mixIt.part')}</th>
            <th scope="col">{t('finalcheck.mixIt.role')}</th>
            <th scope="col">{t('finalcheck.mixIt.fader')}</th>
          </tr>
        </thead>
        <tbody>
          {mix.parts.map((part) => (
            <tr key={part.track} data-testid={`finalcheck-mix-part-${part.track}`}>
              <th scope="row">{part.name}</th>
              <td>{t(`suggest.role.${part.role}`)}</td>
              <td>
                {figure(part.fromDb, language, 1)}{' '}
                <span aria-hidden="true" className="wavelyne-suggestion-arrow">
                  →
                </span>{' '}
                {figure(part.toDb, language, 1)} dB
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {mix.leftAlone.length > 0 && (
        <p className="wavelyne-finalcheck-note">
          {t('finalcheck.mixIt.leftAlone', { names: mix.leftAlone.join(', ') })}
        </p>
      )}
    </section>
  );
}

/** A source page's site, which is what a producer recognises. */
function siteOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
}

export function Destinations() {
  const { t, i18n } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const job = useFinalCheck((state) => state.job);
  const mix = useFinalCheck((state) => state.mix);
  const mixRefused = useFinalCheck((state) => state.mixRefused);
  if (open === null) return null;
  const language = i18n.language;
  const ticked = open.state.destinations;
  const masters = open.state.masters?.masters ?? [];
  // ⛔ TASK-420: the master lands on the first ticked row, in the table's order.
  const first = open.destinations.find((row) => ticked.includes(row.id));

  const summary = (row: LoudnessTarget) => {
    const master = row.master;
    return t('finalcheck.destinations.summary', {
      lufs: figure(row.lufs, language, 1),
      ceiling: figure(row.truePeak, language, 1),
      format: master?.format.toUpperCase() ?? '—',
      depth: master?.depth ?? '—',
      rate: master === null ? '—' : figure(master.sampleRate / 1000, language, 1),
    });
  };

  return (
    <section
      className="wavelyne-finalcheck-destinations"
      aria-labelledby="finalcheck-destinations-title"
      data-testid="finalcheck-destinations"
    >
      <h3 id="finalcheck-destinations-title" className="wavelyne-finalcheck-heading">
        {t('finalcheck.destinations.title')}
      </h3>
      <p className="wavelyne-finalcheck-note">
        {t('finalcheck.destinations.note', { date: open.tableUpdated })}
      </p>
      <ul className="wavelyne-finalcheck-rows">
        {open.destinations.map((row) => (
          <li key={row.id} className="wavelyne-finalcheck-row">
            <Toggle
              label={row.name}
              description={summary(row)}
              checked={ticked.includes(row.id)}
              onChange={(on) => {
                void tickDestination(row.id, on);
              }}
              testId={`finalcheck-destination-${row.id}`}
            />
            <p className="wavelyne-finalcheck-meta">
              <span
                className="wavelyne-finalcheck-badge"
                data-published={row.published}
                data-testid={`finalcheck-published-${row.id}`}
              >
                {row.published
                  ? t('finalcheck.destinations.published')
                  : t('finalcheck.destinations.default')}
              </span>{' '}
              {t('finalcheck.destinations.checked', {
                date: row.checked ?? '—',
                sources: row.sources.map(siteOf).join(', '),
              })}
            </p>
            <details className="wavelyne-finalcheck-details">
              <summary>{t('finalcheck.destinations.why')}</summary>
              {/* ⚠ The table's own words, as published data: written in English. */}
              <p lang="en">{row.note}</p>
              <ul>
                {row.sources.map((source) => (
                  <li key={source} className="wavelyne-finalcheck-source">
                    {source}
                  </li>
                ))}
              </ul>
            </details>
          </li>
        ))}
      </ul>
      <div className="wavelyne-finalcheck-actions">
        <HardButton
          primary
          disabled={ticked.length === 0 || job !== null}
          onClick={() => {
            void exportMasters();
          }}
          data-testid="finalcheck-export-masters"
        >
          {job === 'masters'
            ? t('finalcheck.masters.making')
            : t('finalcheck.masters.export', { number: ticked.length })}
        </HardButton>
        {/* ⛔⛔ TASK-420: **Mix it for me** — every unlocked part's cards and
            level, the master landed on the first ticked row; one undo. */}
        <HardButton
          disabled={first === undefined || job !== null}
          onClick={() => {
            void mixItForMe();
          }}
          title={t('finalcheck.mixIt.why')}
          data-testid="finalcheck-mix-it"
        >
          {job === 'mixit' ? t('finalcheck.mixIt.making') : t('finalcheck.mixIt.button')}
        </HardButton>
      </div>
      <p className="wavelyne-finalcheck-note" data-testid="finalcheck-mix-note">
        {first === undefined
          ? t('finalcheck.mixIt.noTick')
          : t('finalcheck.mixIt.note', { name: first.name })}
      </p>
      {/* ⛔ G-R7 (425.2): a press that committed nothing says why here, in place of the
          report of an earlier mix — above all a project that changed while it listened. */}
      {mixRefused !== null ? (
        <p
          role="alert"
          className="wavelyne-finalcheck-problem"
          data-testid="finalcheck-mix-refused"
        >
          {mixRefused}
        </p>
      ) : (
        mix !== null && <MixItReport mix={mix} />
      )}
      {masters.length > 0 && (
        <table className="wavelyne-finalcheck-table" data-testid="finalcheck-masters">
          <caption>{t('finalcheck.masters.caption')}</caption>
          <thead>
            <tr>
              <th scope="col">{t('finalcheck.masters.destination')}</th>
              <th scope="col">{t('finalcheck.masters.loudness')}</th>
              <th scope="col">{t('finalcheck.masters.peak')}</th>
              <th scope="col">{t('finalcheck.masters.verdict')}</th>
            </tr>
          </thead>
          <tbody>
            {masters.map((master) => (
              <tr key={master.id} data-testid={`finalcheck-master-${master.id}`}>
                <th scope="row">{master.name}</th>
                <td>
                  {t('finalcheck.masters.against', {
                    measured: figure(master.integratedLufs, language),
                    target: figure(master.targetLufs, language, 1),
                  })}
                </td>
                <td>
                  {t('finalcheck.masters.under', {
                    measured: figure(master.truePeakDbtp, language),
                    ceiling: figure(master.ceilingDbtp, language, 1),
                  })}
                </td>
                {/* ⛔ Never colour alone: a mark and a word. */}
                <td data-verdict={master.meets ? 'pass' : 'fail'}>
                  {master.meets
                    ? `✓ ${t('finalcheck.masters.meets')}`
                    : `✗ ${t('finalcheck.masters.misses')}`}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
