/**
 * ⛔⛔ **A MASTER FOR EACH DESTINATION** — Phase M6, TASK-417 (PRD FR-125), laid
 * out anew by THE LAYOUT PASS (TASK-437C; the owner, 2026-11-04: *"a dropdown
 * for the different selections for "Spotify", "Phone", etc. not buttons for
 * each one"*).
 *
 * ▶ *"Tick destinations from the platform table (each row's loudness, ceiling
 * and file, its source and date); one master each from the same mix, exported
 * together."* The destinations are ONE multi-select (*All* on top, the closed
 * box saying what is ticked); below it, a table of only the ticked rows — each
 * one's target, ceiling and file, whether its numbers are the service's own or
 * a working default, where and when they were read, and once made, its master
 * measured from the file with a mark and a word. ⛔ Never that a service will
 * accept the file.
 */

import { useTranslation } from 'react-i18next';

import { tickDestination, useFinalCheck } from '../../state/finalcheck';
import { MultiDropdown } from '../kit/Dropdown';
import { figure } from '../../finalcheck/report';

import type { LoudnessTarget } from '../../bindings/LoudnessTarget';
import type { MasterRow } from '../../bindings/MasterRow';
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
      <h4 id="finalcheck-mixit-title" className="wavelyne-kit-eng">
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
      <div className="wavelyne-kit-well wavelyne-finalcheck-tablewell">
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
      </div>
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

/** One ticked destination's row: its figures, its source, and its master once made. */
function Row({
  row,
  master,
}: {
  readonly row: LoudnessTarget;
  /** ⚠ Its master, once made. */
  readonly master: MasterRow | undefined;
}) {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  const file =
    row.master === null
      ? '—'
      : `${row.master.format.toUpperCase()} ${String(row.master.depth)}-bit · ${figure(
          row.master.sampleRate / 1000,
          language,
          1,
        )} kHz`;
  return (
    <tr data-testid={`finalcheck-row-${row.id}`}>
      <th scope="row">{row.name}</th>
      <td className="wavelyne-finalcheck-figure">{figure(row.lufs, language, 1)} LUFS</td>
      <td className="wavelyne-finalcheck-figure">{figure(row.truePeak, language, 1)} dBTP</td>
      <td>{file}</td>
      <td>
        <span
          className="wavelyne-finalcheck-badge"
          data-published={row.published}
          data-testid={`finalcheck-published-${row.id}`}
        >
          {row.published
            ? t('finalcheck.destinations.published')
            : t('finalcheck.destinations.default')}
        </span>
        <details className="wavelyne-finalcheck-details">
          <summary>
            {t('finalcheck.destinations.checked', {
              date: row.checked ?? '—',
              sources: row.sources.map(siteOf).join(', '),
            })}
          </summary>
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
      </td>
      {master === undefined ? (
        <td className="wavelyne-finalcheck-figure" data-testid={`finalcheck-master-${row.id}`}>
          —
        </td>
      ) : (
        // ⛔ Never colour alone: a mark and a word.
        <td
          data-verdict={master.meets ? 'pass' : 'fail'}
          data-testid={`finalcheck-master-${row.id}`}
        >
          <span className="wavelyne-finalcheck-verdict">
            {master.meets
              ? `✓ ${t('finalcheck.masters.meets')}`
              : `✗ ${t('finalcheck.masters.misses')}`}
          </span>
          <span className="wavelyne-finalcheck-readings">
            {t('finalcheck.masters.against', {
              measured: figure(master.integratedLufs, language),
              target: figure(master.targetLufs, language, 1),
            })}
            {' · '}
            {t('finalcheck.masters.under', {
              measured: figure(master.truePeakDbtp, language),
              ceiling: figure(master.ceilingDbtp, language, 1),
            })}
          </span>
        </td>
      )}
    </tr>
  );
}

export function Destinations() {
  const { t, i18n } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const mix = useFinalCheck((state) => state.mix);
  const mixRefused = useFinalCheck((state) => state.mixRefused);
  if (open === null) return null;
  const language = i18n.language;
  const ticked = open.state.destinations;
  const masters = new Map(
    (open.state.masters?.masters ?? []).map((master) => [master.id, master] as const),
  );
  const shown = open.destinations.filter((row) => ticked.includes(row.id));
  // ⛔ TASK-420: the master lands on the first ticked row, in the table's order.
  const first = shown[0];

  return (
    <section
      className="wavelyne-finalcheck-destinations"
      aria-label={t('finalcheck.destinations.title')}
      data-testid="finalcheck-destinations"
    >
      <div className="wavelyne-finalcheck-pickrow">
        <MultiDropdown
          label={t('finalcheck.destinations.title')}
          value={ticked}
          testId="finalcheck-destinations-pick"
          width="min(420px, 100%)"
          options={open.destinations.map((row) => ({
            value: row.id,
            label: row.name,
            detail: `${figure(row.lufs, language, 1)} LUFS · ${figure(row.truePeak, language, 1)} dBTP`,
          }))}
          onChange={(next) => {
            // ⚠ Each tick changed is told, in the table's order — the store keeps
            // the backend's list one call at a time (TASK-417's rule).
            const now = new Set(next);
            for (const row of open.destinations) {
              const was = ticked.includes(row.id);
              if (was !== now.has(row.id)) void tickDestination(row.id, now.has(row.id));
            }
          }}
        />
      </div>
      <p className="wavelyne-finalcheck-note">
        {t('finalcheck.destinations.note', { date: open.tableUpdated })}
      </p>
      {shown.length > 0 && (
        <div className="wavelyne-kit-well wavelyne-finalcheck-tablewell">
          <table className="wavelyne-finalcheck-table" data-testid="finalcheck-masters">
            <caption>{t('finalcheck.masters.caption')}</caption>
            <thead>
              <tr>
                <th scope="col">{t('finalcheck.masters.destination')}</th>
                <th scope="col">{t('finalcheck.layout.colTarget')}</th>
                <th scope="col">{t('finalcheck.layout.colCeiling')}</th>
                <th scope="col">{t('finalcheck.layout.colFile')}</th>
                <th scope="col">{t('finalcheck.layout.colSource')}</th>
                <th scope="col">{t('finalcheck.layout.colMeasured')}</th>
              </tr>
            </thead>
            <tbody>
              {shown.map((row) => (
                <Row key={row.id} row={row} master={masters.get(row.id)} />
              ))}
            </tbody>
          </table>
        </div>
      )}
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
    </section>
  );
}
