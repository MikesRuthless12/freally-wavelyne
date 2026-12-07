/**
 * ⛔⛔ **THE MASTERS YOU SET** — Phase M6, TASK-417 (PRD FR-125), laid out by THE LAYOUT PASS
 * (TASK-437C).
 *
 * ⛔⛔ **Numbers the producer sets, never a platform ticked** (the owner's *"Numbers you set"*,
 * 2026-12-05 night): each master's name, the loudness it lands on, its ceiling, how close it must
 * land and its file are typed here. The platforms' published figures are shown below as text, for
 * reference, and nothing sets a number from them — Landr's US 9,304,988 B2 counts a destination as
 * information about the audio (`docs/legal/decisions-2026-12-05.md` § 16). Once made, each master
 * is measured from its file, with a mark and a word. ⛔ Never that a service will accept the file.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { addTarget, changeTarget, removeTarget, useFinalCheck } from '../../state/finalcheck';
import { figure } from '../../finalcheck/report';
import { NumberField } from '../controls/NumberField';
import { Selector } from '../controls/Selector';

import type { Landing } from '../../bindings/Landing';
import type { LoudnessTarget } from '../../bindings/LoudnessTarget';
import type { MasterRow } from '../../bindings/MasterRow';
import type { MasterTarget } from '../../bindings/MasterTarget';
import type { MixReport } from '../../bindings/MixReport';

const FORMATS = ['wav', 'aiff', 'flac'] as const;
const RATES = ['44100', '48000', '88200', '96000'] as const;
const DEPTHS = ['16', '24', '32'] as const;

/** ⛔ Where *Land the master* landed, every figure measured; ⛔ never colour alone. */
function LandingReport({ landing }: { readonly landing: Landing }) {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  const numbers = {
    name: landing.name,
    lufs: figure(landing.integratedLufs, language, 1),
    peak: figure(landing.truePeakDbtp, language, 1),
    target: figure(landing.targetLufs, language, 1),
    tolerance: figure(landing.toleranceLu, language, 1),
    ceiling: figure(landing.ceilingDbtp, language, 1),
  };
  return (
    <>
      <p data-verdict={landing.lands ? 'pass' : 'fail'} data-testid="finalcheck-mix-lands">
        {landing.lands
          ? `✓ ${t('finalcheck.mixIt.lands', numbers)}`
          : `✗ ${t('finalcheck.mixIt.misses', numbers)}`}
      </p>
      <p className="wavelyne-finalcheck-note">
        {t('finalcheck.mixIt.master', {
          ceiling: figure(landing.ceilingDbtp, language, 1),
          gain: figure(landing.limiterGainDb, language, 1),
          fader: figure(landing.masterGainDb, language, 1),
        })}
      </p>
      {landing.granularOff && (
        <p className="wavelyne-finalcheck-note">{t('finalcheck.mixIt.granularOff')}</p>
      )}
    </>
  );
}

/**
 * ⛔⛔ **WHAT A PRESS DID** — *Mix it for me*'s cards, or *Land the master*'s landing. ⛔ No part's
 * level: each stays the producer's.
 */
function MixItReport({ mix }: { readonly mix: MixReport }) {
  const { t } = useTranslation();
  return (
    <section
      className="wavelyne-finalcheck-mixit"
      aria-labelledby="finalcheck-mixit-title"
      data-testid="finalcheck-mix-report"
    >
      <h4 id="finalcheck-mixit-title" className="wavelyne-kit-eng">
        {mix.landing === null ? t('finalcheck.mixIt.title') : t('finalcheck.mixIt.landButton')}
      </h4>
      {mix.landing === null ? (
        <p className="wavelyne-finalcheck-note">
          {t('finalcheck.mixIt.cards', { number: mix.cards })}
        </p>
      ) : (
        <LandingReport landing={mix.landing} />
      )}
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

/** A master's name, kept as typed and written on leaving the field or on Enter. */
function NameField({ index, name }: { readonly index: number; readonly name: string }) {
  const { t } = useTranslation();
  const [text, setText] = useState(name);
  useEffect(() => {
    setText(name);
  }, [name]);
  const commit = () => {
    if (text.trim() !== name) void changeTarget(index, { name: text });
  };
  return (
    <input
      type="text"
      className="wavelyne-finalcheck-name"
      aria-label={t('finalcheck.targets.name')}
      value={text}
      maxLength={64}
      onChange={(event) => {
        setText(event.target.value);
      }}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === 'Enter') commit();
      }}
      data-testid={`finalcheck-target-name-${String(index)}`}
    />
  );
}

/** One master the producer set: its numbers, its file, and its measure once made. */
function TargetRow({
  target,
  index,
  master,
  alone,
}: {
  readonly target: MasterTarget;
  readonly index: number;
  /** ⚠ Its master, once made. */
  readonly master: MasterRow | undefined;
  /** The only master: it cannot be removed. */
  readonly alone: boolean;
}) {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  const id = `master-${String(index + 1)}`;
  return (
    <tr data-testid={`finalcheck-target-${String(index)}`}>
      <th scope="row">
        <NameField index={index} name={target.name} />
      </th>
      <td>
        <NumberField
          label={t('finalcheck.targets.lufs')}
          value={target.lufs}
          min={-40}
          max={0}
          step={0.5}
          onChange={(lufs) => changeTarget(index, { lufs })}
          testId={`finalcheck-target-lufs-${String(index)}`}
        />
      </td>
      <td>
        <NumberField
          label={t('finalcheck.targets.ceiling')}
          value={target.ceilingDbtp}
          min={-12}
          max={0}
          step={0.1}
          onChange={(ceilingDbtp) => changeTarget(index, { ceilingDbtp })}
          testId={`finalcheck-target-ceiling-${String(index)}`}
        />
      </td>
      <td>
        <NumberField
          label={t('finalcheck.targets.tolerance')}
          value={target.toleranceLu}
          min={0.1}
          max={6}
          step={0.1}
          onChange={(toleranceLu) => changeTarget(index, { toleranceLu })}
          testId={`finalcheck-target-tolerance-${String(index)}`}
        />
      </td>
      <td>
        <Selector
          label={t('finalcheck.targets.file')}
          value={target.format.format as (typeof FORMATS)[number]}
          options={FORMATS.map((each) => ({ value: each, label: each.toUpperCase() }))}
          onChange={(format) => {
            void changeTarget(index, { format: { ...target.format, format } });
          }}
          testId={`finalcheck-target-format-${String(index)}`}
        />
        <Selector
          label={t('finalcheck.targets.file')}
          value={String(target.format.sampleRate) as (typeof RATES)[number]}
          options={RATES.map((each) => ({
            value: each,
            label: `${figure(Number(each) / 1000, language, 1)} kHz`,
          }))}
          onChange={(rate) => {
            void changeTarget(index, { format: { ...target.format, sampleRate: Number(rate) } });
          }}
          testId={`finalcheck-target-rate-${String(index)}`}
        />
        <Selector
          label={t('finalcheck.targets.file')}
          value={String(target.format.depth) as (typeof DEPTHS)[number]}
          options={DEPTHS.map((each) => ({ value: each, label: `${each}-bit` }))}
          onChange={(depth) => {
            void changeTarget(index, { format: { ...target.format, depth: Number(depth) } });
          }}
          testId={`finalcheck-target-depth-${String(index)}`}
        />
      </td>
      {master === undefined ? (
        <td className="wavelyne-finalcheck-figure" data-testid={`finalcheck-master-${id}`}>
          —
        </td>
      ) : (
        // ⛔ Never colour alone: a mark and a word.
        <td data-verdict={master.meets ? 'pass' : 'fail'} data-testid={`finalcheck-master-${id}`}>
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
      <td>
        <button
          type="button"
          className="wavelyne-textbutton"
          disabled={alone}
          onClick={() => {
            void removeTarget(index);
          }}
          data-testid={`finalcheck-target-remove-${String(index)}`}
        >
          {t('finalcheck.targets.remove', { name: target.name })}
        </button>
      </td>
    </tr>
  );
}

/** One platform's published figures: ⛔ text, for reference; nothing is set from it. */
function ReferenceRow({ row }: { readonly row: LoudnessTarget }) {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  return (
    <tr data-testid={`finalcheck-row-${row.id}`}>
      <th scope="row">{row.name}</th>
      <td className="wavelyne-finalcheck-figure">{figure(row.lufs, language, 1)} LUFS</td>
      <td className="wavelyne-finalcheck-figure">{figure(row.truePeak, language, 1)} dBTP</td>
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
    </tr>
  );
}

export function Destinations() {
  const { t } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const mix = useFinalCheck((state) => state.mix);
  const mixRefused = useFinalCheck((state) => state.mixRefused);
  if (open === null) return null;
  const targets = open.state.targets;
  const masters = new Map(
    (open.state.masters?.masters ?? []).map((master) => [master.id, master] as const),
  );

  return (
    <section
      className="wavelyne-finalcheck-destinations"
      aria-label={t('finalcheck.targets.title')}
      data-testid="finalcheck-destinations"
    >
      <p className="wavelyne-finalcheck-note">{t('finalcheck.targets.note')}</p>
      <div className="wavelyne-kit-well wavelyne-finalcheck-tablewell">
        <table className="wavelyne-finalcheck-table" data-testid="finalcheck-masters">
          <caption>{t('finalcheck.targets.title')}</caption>
          <thead>
            <tr>
              <th scope="col">{t('finalcheck.targets.name')}</th>
              <th scope="col">{t('finalcheck.layout.colTarget')}</th>
              <th scope="col">{t('finalcheck.layout.colCeiling')}</th>
              <th scope="col">{t('finalcheck.targets.tolerance')}</th>
              <th scope="col">{t('finalcheck.layout.colFile')}</th>
              <th scope="col">{t('finalcheck.layout.colMeasured')}</th>
              <th scope="col">
                <span className="wavelyne-visually-hidden">{t('finalcheck.targets.add')}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {targets.map((target, index) => (
              <TargetRow
                key={String(index)}
                target={target}
                index={index}
                master={masters.get(`master-${String(index + 1)}`)}
                alone={targets.length <= 1}
              />
            ))}
          </tbody>
        </table>
      </div>
      <button
        type="button"
        className="wavelyne-textbutton"
        disabled={targets.length >= 16}
        onClick={() => {
          void addTarget();
        }}
        data-testid="finalcheck-add-target"
      >
        {t('finalcheck.targets.add')}
      </button>
      <p className="wavelyne-finalcheck-note" data-testid="finalcheck-mix-note">
        {t('finalcheck.mixIt.note', { name: targets[0]?.name ?? '' })}
      </p>
      {/* ⛔ G-R7 (425.2): a press that committed nothing says why here, in place of the
          report of an earlier one — above all a project that changed while it listened. */}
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
      <details className="wavelyne-finalcheck-details" data-testid="finalcheck-reference">
        <summary>{t('finalcheck.destinations.title')}</summary>
        <p className="wavelyne-finalcheck-note">
          {t('finalcheck.destinations.note', { date: open.tableUpdated })}
        </p>
        <table className="wavelyne-finalcheck-table">
          <thead>
            <tr>
              <th scope="col">{t('finalcheck.masters.destination')}</th>
              <th scope="col">{t('finalcheck.layout.colTarget')}</th>
              <th scope="col">{t('finalcheck.layout.colCeiling')}</th>
              <th scope="col">{t('finalcheck.layout.colSource')}</th>
            </tr>
          </thead>
          <tbody>
            {open.destinations.map((row) => (
              <ReferenceRow key={row.id} row={row} />
            ))}
          </tbody>
        </table>
      </details>
    </section>
  );
}
