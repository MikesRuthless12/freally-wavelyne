/**
 * ⛔⛔ **THE SPEC GATE** — Phase M6, TASK-419 (PRD FR-127; Freally Finalcheck
 * FR-010–FR-015, FR-042).
 *
 * ▶ An exported file — a master made here, or any file the producer picks —
 * measured against a delivery target: each rule PASS, FAIL, WARN or N/A with the
 * measured value, the limit, the margin and the simplest fix; the one gain that
 * fixes every level rule when there is one, and says so when there is none.
 * ⛔ Pass and fail are a mark and a word, never colour alone. The report saves
 * as HTML, JSON or PDF; every one carries the disclaimer.
 *
 * ⚠ **The targets are editable data**: each rule's numbers and whether it fails
 * or warns, saved on this machine and checked whole by the backend (a table
 * with one bad number is refused, never half-taken); *Mark verified today*
 * stamps the day; *Back to the shipped targets* undoes every edit. A target
 * never verified, or more than 180 days ago, says so.
 */

import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { directionOf } from '../../i18n/locales';
import { saveReport, type ReportKind } from '../../finalcheck/api';
import {
  bitsOf,
  bytesOf,
  fixOf,
  gainFixOf,
  limitOf,
  measuredOf,
  reportHtml,
  reportJson,
  reportPdf,
  targetName,
  figure,
} from '../../finalcheck/report';
import { checkSpec, resetTargets, saveTargets, useFinalCheck } from '../../state/finalcheck';
import { NumberField } from '../controls/NumberField';
import { Selector } from '../controls/Selector';
import { HardButton } from '../hardware/HardButton';

import type { Rule } from '../../bindings/Rule';
import type { Severity } from '../../bindings/Severity';
import type { SpecTarget } from '../../bindings/SpecTarget';

/** Today, `YYYY-MM-DD`, as the backend dates a verification. */
function today(): string {
  return new Date().toISOString().slice(0, 10);
}

/** ⛔ One rule's numbers, editable. Sets (rates, depths, channels) are shown, not edited here. */
function RuleEditor({
  rule,
  onChange,
  index,
}: {
  rule: Rule;
  onChange: (rule: Rule) => void;
  index: number;
}) {
  const { t, i18n } = useTranslation();
  const name = t(`finalcheck.rule.${rule.kind}`);
  const severity = (
    <Selector<Severity>
      label={t('finalcheck.spec.severity', { rule: name })}
      value={rule.severity}
      options={[
        { value: 'fail', label: t('finalcheck.status.fail') },
        { value: 'warn', label: t('finalcheck.status.warn') },
      ]}
      onChange={(value) => {
        onChange({ ...rule, severity: value });
      }}
      testId={`finalcheck-rule-severity-${index}`}
    />
  );
  const field = (
    part: 'target' | 'tolerance' | 'max',
    value: number,
    min: number,
    max: number,
    step: number,
    set: (value: number) => Rule,
  ) => (
    <NumberField
      label={t(`finalcheck.spec.${part}`)}
      value={value}
      min={min}
      max={max}
      step={step}
      onChange={(next) => {
        onChange(set(next));
      }}
      testId={`finalcheck-rule-${index}-${part}`}
    />
  );
  let numbers: ReactNode = (
    <p className="wavelyne-finalcheck-note">{limitOf(rule, t, i18n.language)}</p>
  );
  switch (rule.kind) {
    case 'integratedLufs':
      numbers = (
        <>
          {field('target', rule.target, -70, 0, 0.1, (value) => ({ ...rule, target: value }))}
          {field('tolerance', rule.tolerance, 0, 24, 0.1, (value) => ({
            ...rule,
            tolerance: value,
          }))}
        </>
      );
      break;
    case 'shortTermMax':
    case 'momentaryMax':
    case 'truePeakMax':
    case 'samplePeakMax':
      numbers = field('max', rule.max, -70, 24, 0.1, (value) => ({ ...rule, max: value }));
      break;
    case 'rangeMax':
      numbers = field('max', rule.max, 0, 60, 0.5, (value) => ({ ...rule, max: value }));
      break;
    case 'leadingSilenceMax':
    case 'trailingSilenceMax':
      numbers = field('max', rule.max, 0, 600, 0.1, (value) => ({ ...rule, max: value }));
      break;
    case 'clippingRunMax':
      numbers = field('max', rule.max, 0, 10_000, 1, (value) => ({ ...rule, max: value }));
      break;
    default:
      break;
  }
  return (
    <li className="wavelyne-finalcheck-rule" data-testid={`finalcheck-rule-${index}`}>
      <span className="wavelyne-finalcheck-rule-name">{name}</span>
      {numbers}
      {severity}
    </li>
  );
}

function TargetEditor({ target }: { target: SpecTarget }) {
  const { t } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const job = useFinalCheck((state) => state.job);
  const [draft, setDraft] = useState<SpecTarget>(target);
  if (open === null) return null;
  const save = (edited: SpecTarget) => {
    const table = open.targets.table;
    void saveTargets({
      ...table,
      targets: table.targets.map((each) =>
        each.id === edited.id ? { ...edited, userEdited: true } : each,
      ),
    });
  };
  return (
    <details className="wavelyne-finalcheck-details" data-testid="finalcheck-editor">
      <summary>{t('finalcheck.spec.edit')}</summary>
      <ul className="wavelyne-finalcheck-rules">
        {draft.rules.map((rule, index) => (
          <RuleEditor
            // ⚠ A rule has no id of its own: its place in the target is its key.
            key={index}
            index={index}
            rule={rule}
            onChange={(next) => {
              setDraft({
                ...draft,
                rules: draft.rules.map((each, at) => (at === index ? next : each)),
              });
            }}
          />
        ))}
      </ul>
      <div className="wavelyne-finalcheck-actions">
        <HardButton
          disabled={job !== null}
          onClick={() => {
            save(draft);
          }}
          data-testid="finalcheck-targets-save"
        >
          {t('finalcheck.spec.save')}
        </HardButton>
        <HardButton
          disabled={job !== null}
          onClick={() => {
            const stamped = { ...draft, lastVerified: today() };
            setDraft(stamped);
            save(stamped);
          }}
          data-testid="finalcheck-targets-verified"
          title={t('finalcheck.spec.verifiedHint')}
        >
          {t('finalcheck.spec.verified')}
        </HardButton>
        <HardButton
          disabled={job !== null || !open.targets.edited}
          onClick={() => {
            void resetTargets();
          }}
          data-testid="finalcheck-targets-reset"
        >
          {t('finalcheck.spec.reset')}
        </HardButton>
      </div>
    </details>
  );
}

export function SpecGateTab() {
  const { t, i18n } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const report = useFinalCheck((state) => state.report);
  const job = useFinalCheck((state) => state.job);
  const [saved, setSaved] = useState<string | null>(null);
  if (open === null) return null;
  const language = i18n.language;
  const table = open.targets.table;
  const chosen =
    table.targets.find((target) => target.id === open.state.specTarget) ?? table.targets[0];
  if (chosen === undefined) return null;
  const unverified = open.targets.unverified.includes(chosen.id);
  const masters = open.state.masters?.masters ?? [];

  const save = async (kind: ReportKind) => {
    if (report === null) return;
    const rtl = directionOf(language) === 'rtl';
    const bytes =
      kind === 'json'
        ? bytesOf(reportJson(report))
        : kind === 'html'
          ? bytesOf(reportHtml(report, t, language, rtl))
          : await reportPdf(
              report,
              t,
              language,
              rtl,
              getComputedStyle(document.body).fontFamily || 'sans-serif',
            );
    const name = `${report.measurement.facts.name} — ${targetName(report.target, t)}`;
    const { value, error } = await saveReport(kind, bytes, name);
    if (error !== undefined) useFinalCheck.setState({ error });
    else if (value !== undefined && value !== null) setSaved(value);
  };

  return (
    <div className="wavelyne-finalcheck-specgate" data-testid="finalcheck-specgate">
      {open.targets.refused !== null && (
        <p
          role="alert"
          className="wavelyne-finalcheck-problem"
          data-testid="finalcheck-targets-refused"
        >
          {t('finalcheck.spec.refused', { why: open.targets.refused })}
        </p>
      )}
      <Selector<string>
        label={t('finalcheck.spec.targetLabel')}
        value={chosen.id}
        options={table.targets.map((target) => ({
          value: target.id,
          label: targetName(target, t),
        }))}
        onChange={(id) => {
          useFinalCheck.setState((state) =>
            state.open === null
              ? {}
              : { open: { ...state.open, state: { ...state.open.state, specTarget: id } } },
          );
        }}
        testId="finalcheck-target"
      />
      <p className="wavelyne-finalcheck-meta" data-testid="finalcheck-verified">
        {unverified && (
          <span className="wavelyne-finalcheck-badge" data-published="false">
            {t('finalcheck.spec.unverified')}
          </span>
        )}{' '}
        {chosen.lastVerified === null
          ? t('finalcheck.spec.neverVerified')
          : t('finalcheck.spec.lastVerified', { date: chosen.lastVerified })}
      </p>
      <p className="wavelyne-finalcheck-note" lang={chosen.userEdited ? undefined : 'en'}>
        {chosen.sourceNote}
      </p>
      <TargetEditor key={`${chosen.id}-${JSON.stringify(chosen.rules)}`} target={chosen} />

      <div className="wavelyne-finalcheck-actions">
        <HardButton
          primary
          disabled={job !== null}
          onClick={() => {
            void checkSpec({ from: 'pick' }, chosen.id);
          }}
          data-testid="finalcheck-check-file"
        >
          {job === 'spec' ? t('finalcheck.spec.checking') : t('finalcheck.spec.checkFile')}
        </HardButton>
        {masters.map((master) => (
          <HardButton
            key={master.id}
            disabled={job !== null}
            onClick={() => {
              void checkSpec({ from: 'master', id: master.id }, chosen.id);
            }}
            data-testid={`finalcheck-check-master-${master.id}`}
          >
            {t('finalcheck.spec.checkMaster', { name: master.name })}
          </HardButton>
        ))}
      </div>

      {report !== null && (
        <section
          className="wavelyne-finalcheck-report"
          data-testid="finalcheck-report"
          aria-live="polite"
        >
          <h3 className="wavelyne-finalcheck-heading">
            {report.measurement.facts.name} — {targetName(report.target, t)}:{' '}
            <span data-verdict={report.passed ? 'pass' : 'fail'} data-testid="finalcheck-verdict">
              {report.passed
                ? `✓ ${t('finalcheck.status.passed')}`
                : `✗ ${t('finalcheck.status.failed')}`}
            </span>
          </h3>
          <p className="wavelyne-finalcheck-meta">
            {t('finalcheck.facts.summary', {
              container: report.measurement.facts.container,
              rate: figure(report.measurement.facts.sampleRate, language, 0),
              bits: bitsOf(report.measurement.facts, t),
              channels: report.measurement.facts.channels,
              seconds: figure(report.measurement.facts.seconds, language, 1),
            })}
          </p>
          <table className="wavelyne-finalcheck-table" data-testid="finalcheck-results">
            <caption>{t('finalcheck.spec.caption')}</caption>
            <thead>
              <tr>
                <th scope="col">{t('finalcheck.spec.rule')}</th>
                <th scope="col">{t('finalcheck.spec.measured')}</th>
                <th scope="col">{t('finalcheck.spec.limit')}</th>
                <th scope="col">{t('finalcheck.spec.margin')}</th>
                <th scope="col">{t('finalcheck.spec.status')}</th>
                <th scope="col">{t('finalcheck.spec.fix')}</th>
              </tr>
            </thead>
            <tbody>
              {report.results.map((result, index) => (
                <tr key={index} data-testid={`finalcheck-result-${result.rule.kind}`}>
                  <th scope="row">{t(`finalcheck.rule.${result.rule.kind}`)}</th>
                  <td>{measuredOf(result, language)}</td>
                  <td>{limitOf(result.rule, t, language)}</td>
                  <td>{figure(result.margin, language)}</td>
                  <td data-status={result.status}>
                    {result.status === 'pass'
                      ? '✓ '
                      : result.status === 'notAvailable'
                        ? '— '
                        : '✗ '}
                    {t(`finalcheck.status.${result.status}`)}
                  </td>
                  <td>{fixOf(result.fix, t, language)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="wavelyne-finalcheck-banner" data-testid="finalcheck-gain-fix">
            {gainFixOf(report.gainFix, t, language)}
          </p>
          <div className="wavelyne-finalcheck-actions">
            {(['html', 'json', 'pdf'] as const).map((kind) => (
              <HardButton
                key={kind}
                onClick={() => {
                  void save(kind);
                }}
                data-testid={`finalcheck-report-${kind}`}
              >
                {t(`finalcheck.report.save.${kind}`)}
              </HardButton>
            ))}
          </div>
          {saved !== null && (
            <p role="status" className="wavelyne-finalcheck-done">
              {t('finalcheck.report.saved', { path: saved })}
            </p>
          )}
        </section>
      )}
      <p className="wavelyne-finalcheck-disclaimer" data-testid="finalcheck-disclaimer">
        {t('finalcheck.disclaimer')}
      </p>
    </div>
  );
}
