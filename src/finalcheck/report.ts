/**
 * ⛔⛔ **THE SPEC GATE'S REPORT, IN THE PRODUCER'S LANGUAGE** — Phase M6, TASK-419
 * (Freally Finalcheck FR-042): HTML, JSON or PDF.
 *
 * ⚠ **One set of sections for the HTML and the PDF** ([`reportSections`]), so the
 * two say the same thing; the JSON is the backend's own answer, word for word.
 * Every one carries what Finalcheck asks a report to carry: the tool and its
 * version, the standards measured to, the table's version, the target's
 * verification and source, and the disclaimer.
 *
 * ⛔ **The PDF is the sheets' writer's** (`src/pdf/pdf.ts`): its pages drawn by
 * the sheets' own cover painter (`drawCover`) and pressed by its press — no
 * library added (charter rule 4).
 */

import type { TFunction } from 'i18next';

import type { FileFacts } from '../bindings/FileFacts';
import type { Fix } from '../bindings/Fix';
import type { GainFix } from '../bindings/GainFix';
import type { Rule } from '../bindings/Rule';
import type { RuleResult } from '../bindings/RuleResult';
import type { SpecReport } from '../bindings/SpecReport';
import type { SpecTarget } from '../bindings/SpecTarget';
import type { CoverHead, CoverSection } from '../pdf/cover';

/** A number as the report writes it: to two decimals, in the producer's own digits. */
export function figure(value: number | null | undefined, language: string, digits = 2): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return new Intl.NumberFormat(language, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(value);
}

/** A file's bit depth as words: a lossy file has none. */
export function bitsOf(facts: FileFacts, t: TFunction): string {
  return facts.bits === null
    ? t('finalcheck.facts.lossy')
    : t('finalcheck.facts.depth', { bits: facts.bits });
}

/** A target's name: a shipped one in the producer's language until it is edited. */
export function targetName(target: SpecTarget, t: TFunction): string {
  if (target.userEdited) return target.label;
  return t(`finalcheck.targets.${target.id}`, { defaultValue: target.label });
}

/** The unit a rule is measured in, for the figures beside it. */
function unitOf(rule: Rule): string {
  switch (rule.kind) {
    case 'integratedLufs':
    case 'shortTermMax':
    case 'momentaryMax':
      return 'LUFS';
    case 'rangeMax':
      return 'LU';
    case 'truePeakMax':
      return 'dBTP';
    case 'samplePeakMax':
      return 'dBFS';
    case 'sampleRate':
      return 'Hz';
    case 'bitDepth':
      return 'bit';
    case 'channels':
      return '';
    case 'length':
    case 'leadingSilenceMax':
    case 'trailingSilenceMax':
      return 's';
    case 'clippingRunMax':
      return '';
  }
}

/** A rule's limit, as words. */
export function limitOf(rule: Rule, t: TFunction, language: string): string {
  const n = (value: number, digits = 2) => figure(value, language, digits);
  const unit = unitOf(rule);
  switch (rule.kind) {
    case 'integratedLufs':
      return t('finalcheck.limit.within', {
        target: `${n(rule.target)} ${unit}`,
        tolerance: n(rule.tolerance),
      });
    case 'sampleRate':
    case 'bitDepth':
    case 'channels':
      return t('finalcheck.limit.oneOf', {
        values: rule.allowed.map((value) => n(value, 0)).join(', '),
      });
    case 'length': {
      const parts: string[] = [];
      if (rule.min !== null)
        parts.push(t('finalcheck.limit.atLeast', { value: `${n(rule.min, 1)} s` }));
      if (rule.max !== null)
        parts.push(t('finalcheck.limit.atMost', { value: `${n(rule.max, 1)} s` }));
      return parts.join(', ');
    }
    case 'clippingRunMax':
      return t('finalcheck.limit.atMost', { value: n(rule.max, 0) });
    default:
      return t('finalcheck.limit.atMost', { value: `${n(rule.max)} ${unit}`.trim() });
  }
}

/** What was measured for a rule, as words. */
export function measuredOf(result: RuleResult, language: string): string {
  if (result.measured === null) return '—';
  const whole = ['sampleRate', 'bitDepth', 'channels', 'clippingRunMax'].includes(result.rule.kind);
  return `${figure(result.measured, language, whole ? 0 : 2)} ${unitOf(result.rule)}`.trim();
}

/** A rule's simplest fix, as words. */
export function fixOf(fix: Fix | null, t: TFunction, language: string): string {
  if (fix === null) return '';
  const n = (value: number, digits = 1) => figure(value, language, digits);
  switch (fix.do) {
    case 'gain':
      return t('finalcheck.fix.gain', { db: n(fix.db) });
    case 'resample':
      return t('finalcheck.fix.resample', { rate: n(fix.to, 0) });
    case 'requantise':
      return t('finalcheck.fix.requantise', { bits: fix.to });
    case 'rechannel':
      return t('finalcheck.fix.rechannel', { channels: fix.to });
    case 'trimStart':
      return t('finalcheck.fix.trimStart', { seconds: n(fix.seconds) });
    case 'trimEnd':
      return t('finalcheck.fix.trimEnd', { seconds: n(fix.seconds) });
    case 'lengthen':
      return t('finalcheck.fix.lengthen', { seconds: n(fix.seconds) });
    case 'shorten':
      return t('finalcheck.fix.shorten', { seconds: n(fix.seconds) });
    case 'compress':
      return t('finalcheck.fix.compress', { lu: n(fix.lu) });
    case 'reExport':
      return t('finalcheck.fix.reExport');
  }
}

/** The one-gain answer, as words. */
export function gainFixOf(fix: GainFix, t: TFunction, language: string): string {
  switch (fix.is) {
    case 'gain':
      return t('finalcheck.gainFix.gain', { db: figure(fix.db, language, 1) });
    case 'impossible':
      return t('finalcheck.gainFix.impossible');
    case 'notNeeded':
      return t('finalcheck.gainFix.notNeeded');
  }
}

/** ⛔ **The report as sections**: what the HTML and the PDF both say. */
export function reportSections(
  report: SpecReport,
  t: TFunction,
  language: string,
): { head: CoverHead; sections: CoverSection[] } {
  const m = report.measurement;
  const facts = m.facts;
  const verdict = report.passed ? t('finalcheck.status.passed') : t('finalcheck.status.failed');
  const head: CoverHead = {
    title: t('finalcheck.report.title'),
    origin: `${facts.name} — ${targetName(report.target, t)}: ${verdict}`,
    made: t('finalcheck.report.made', { tool: report.tool, date: report.measuredOn }),
  };
  const sections: CoverSection[] = [
    {
      heading: t('finalcheck.report.file'),
      rows: [
        [t('finalcheck.facts.container'), facts.container],
        [t('finalcheck.facts.rate'), `${figure(facts.sampleRate, language, 0)} Hz`],
        [t('finalcheck.facts.bits'), bitsOf(facts, t)],
        [t('finalcheck.facts.channels'), String(facts.channels)],
        [t('finalcheck.facts.length'), `${figure(facts.seconds, language, 2)} s`],
      ],
    },
    {
      heading: t('finalcheck.report.rules'),
      rows: report.results.map((result): [string, string] => [
        t(`finalcheck.rule.${result.rule.kind}`),
        [
          `${t(`finalcheck.status.${result.status}`)} — ${measuredOf(result, language)}`,
          `(${limitOf(result.rule, t, language)})`,
          fixOf(result.fix, t, language),
        ]
          .filter(Boolean)
          .join(' '),
      ]),
    },
    {
      heading: t('finalcheck.report.fix'),
      rows: [['', gainFixOf(report.gainFix, t, language)]],
    },
    {
      heading: t('finalcheck.report.about'),
      rows: [
        [t('finalcheck.report.target'), targetName(report.target, t)],
        [
          t('finalcheck.report.verified'),
          report.target.lastVerified === null
            ? t('finalcheck.spec.neverVerified')
            : `${report.target.lastVerified}${report.unverified ? ` — ${t('finalcheck.spec.unverified')}` : ''}`,
        ],
        [t('finalcheck.report.source'), report.target.sourceNote],
        [t('finalcheck.report.table'), report.tableVersion],
        [t('finalcheck.report.standards'), report.standards],
        [t('finalcheck.report.tool'), report.tool],
        ['', t('finalcheck.disclaimer')],
      ],
    },
  ];
  return { head, sections };
}

/** Text safe inside HTML. */
function escapeHtml(text: string): string {
  return text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

/**
 * ⛔ **The HTML report**: one self-contained page — no script, no stylesheet or
 * font from anywhere, nothing that loads.
 */
export function reportHtml(
  report: SpecReport,
  t: TFunction,
  language: string,
  rtl: boolean,
): string {
  const { head, sections } = reportSections(report, t, language);
  const body = sections
    .map((section) => {
      const rows = section.rows
        .map(([label, value]) =>
          label
            ? `<tr><th scope="row">${escapeHtml(label)}</th><td>${escapeHtml(value)}</td></tr>`
            : `<tr><td colspan="2">${escapeHtml(value)}</td></tr>`,
        )
        .join('');
      return `<section><h2>${escapeHtml(section.heading)}</h2><table>${rows}</table></section>`;
    })
    .join('');
  const style = `body{font-family:system-ui,sans-serif;color:#111;background:#fff;max-width:52rem;margin:2rem auto;padding:0 1rem;line-height:1.45}h1{font-size:1.6rem;margin:0}h2{font-size:1.1rem;border-bottom:2px solid #111;padding-bottom:.2rem;margin-top:1.6rem}table{border-collapse:collapse;width:100%}th,td{text-align:start;vertical-align:top;padding:.25rem .5rem .25rem 0}th{width:16rem;font-weight:600}footer{margin-top:2rem;color:#444;font-size:.9rem}`;
  return (
    `<!DOCTYPE html><html lang="${escapeHtml(language)}" dir="${rtl ? 'rtl' : 'ltr'}">` +
    `<head><meta charset="utf-8"><title>${escapeHtml(head.title)}</title>` +
    `<style>${style}</style></head><body>` +
    `<h1>${escapeHtml(head.title)}</h1><p>${escapeHtml(head.origin)}</p>${body}` +
    `<footer>${escapeHtml(head.made)}</footer></body></html>`
  );
}

/** ⛔ **The JSON report**: the backend's answer, with nothing added or taken away. */
export function reportJson(report: SpecReport): string {
  return `${JSON.stringify(report, null, 2)}\n`;
}

/** UTF-8 bytes of `text`. */
export function bytesOf(text: string): Uint8Array {
  return new TextEncoder().encode(text);
}

/**
 * ⛔ **The PDF report**: the sections drawn on A4 pages by the sheets' cover
 * painter, pressed and written by the sheets' writer.
 */
export async function reportPdf(
  report: SpecReport,
  t: TFunction,
  language: string,
  rtl: boolean,
  font: string,
): Promise<Uint8Array> {
  const [{ drawCover }, { canvasPress }, { writePdf }] = await Promise.all([
    import('../pdf/cover'),
    import('../pdf/press'),
    import('../pdf/pdf'),
  ]);
  const { head, sections } = reportSections(report, t, language);
  const pages = drawCover(canvasPress.blank, head, sections, font, rtl);
  const pictures = await Promise.all(pages.map((page) => canvasPress.picture(page)));
  return writePdf(pictures, {
    Title: head.title,
    Subject: head.origin,
    Creator: report.tool,
  });
}
