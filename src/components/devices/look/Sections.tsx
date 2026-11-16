/**
 * ⛔⛔ **THE DETAIL, BEHIND A TAB RAIL** — TASK-679C: every control a look face does not carry
 * on its main row, in titled sections, never a plain grid.
 *
 * - **A section** is a tab (`look.sections.<key>`); one shows at a time.
 * - **A cluster** is a titled run of controls (`look.clusters.<key>`, engraved), split from the
 *   next by a rule — MASTER § 3, rule 5: groups split by rules, never boxes in boxes.
 * - **A run of alike units** (an EQ's bands, a matrix's LFOs and slots) shows one unit at a time:
 *   which kind (when a section has several), which unit, and that unit's controls.
 *
 * ⛔ Every control stays reachable: each section's controls are its own (`layouts.ts`), and a
 * tab, a kind and a unit are each one press away by pointer and by keyboard.
 */

import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { Dropdown } from '../../kit/Dropdown';
import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';
import type { Found } from '../m13b/controls';

import { Cells } from './Cell';
import { unitIds, type Look, type Pages, type Section } from './layouts';

/** ⚠ A unit picker past this many units is a dropdown rather than a row of caps. */
const MOST_CAPS = 8;

/** ⛔ One titled cluster of controls. */
function Cluster({
  title,
  ids,
  found,
  onParam,
  testId,
}: {
  readonly title: string;
  readonly ids: readonly string[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly testId: string;
}) {
  const present = ids.filter((id) => found.has(id));
  if (present.length === 0) return null;
  return (
    <div className="wavelyne-look-cluster" role="group" aria-label={title} data-testid={testId}>
      <span className="wavelyne-look-cluster-title" aria-hidden="true">
        {title}
      </span>
      <div className="wavelyne-look-cluster-row">
        <Cells ids={present} found={found} onParam={onParam} size="detail" />
      </div>
    </div>
  );
}

/** ⛔ A run of alike units: its kind (when there are several), its unit, the unit's controls. */
function Units({
  device,
  section,
  pages,
  found,
  onParam,
}: {
  readonly device: string;
  readonly section: string;
  readonly pages: readonly Pages[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
}) {
  const { t } = useTranslation();
  const [kind, setKind] = useState(pages[0]?.key ?? '');
  const [units, setUnits] = useState<Readonly<Record<string, number>>>({});
  const shown = pages.find((page) => page.key === kind) ?? pages[0];
  if (shown === undefined) return null;
  const unit = units[shown.key] ?? 1;
  const kindName = t(`look.pages.${shown.key}`);
  const choices = Array.from({ length: shown.count }, (_, at) => ({
    value: String(at + 1),
    label: String(at + 1),
  }));
  const pick = (next: string) => setUnits((held) => ({ ...held, [shown.key]: Number(next) }));
  const unitLabel = t('look.whichUnit', { kind: kindName });
  return (
    <div
      className="wavelyne-look-units"
      data-testid={`${device}-${section}-units`}
      data-count={shown.count}
    >
      <div className="wavelyne-look-units-pick">
        {pages.length > 1 && (
          <Segmented
            label={t('look.whichKind')}
            testId={`${device}-${section}-kind`}
            value={shown.key}
            options={pages.map((page) => ({ value: page.key, label: t(`look.pages.${page.key}`) }))}
            onChange={setKind}
          />
        )}
        <span className="wavelyne-look-units-name" aria-hidden="true">
          {kindName}
        </span>
        {shown.count <= MOST_CAPS ? (
          <Segmented
            label={unitLabel}
            testId={`${device}-${section}-unit`}
            value={String(unit)}
            options={choices}
            onChange={pick}
          />
        ) : (
          <Dropdown
            label={unitLabel}
            hideLabel
            testId={`${device}-${section}-unit`}
            value={String(unit)}
            options={choices}
            onChange={pick}
          />
        )}
      </div>
      <div
        className="wavelyne-look-cluster-row"
        role="group"
        aria-label={`${kindName} ${String(unit)}`}
      >
        <Cells ids={unitIds(shown, unit)} found={found} onParam={onParam} size="detail" />
      </div>
    </div>
  );
}

/** ⛔ One section's body: its clusters, rule-split, then its units, then its extra. */
function SectionBody({
  device,
  section,
  found,
  onParam,
  extra,
}: {
  readonly device: string;
  readonly section: Section;
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly extra: ReactNode;
}) {
  const { t } = useTranslation();
  const clusters = section.clusters ?? [];
  return (
    <div className="wavelyne-look-section-body">
      {clusters.map((cluster, at) => (
        <div key={cluster.key} className="wavelyne-look-cluster-slot">
          {at > 0 && <span className="wavelyne-look-rule" aria-hidden="true" />}
          <Cluster
            title={t(`look.clusters.${cluster.key}`)}
            ids={cluster.ids}
            found={found}
            onParam={onParam}
            testId={`${device}-cluster-${cluster.key}`}
          />
        </div>
      ))}
      {section.pages !== undefined && (
        <div className="wavelyne-look-units-row" data-under={clusters.length > 0}>
          <Units
            device={device}
            section={section.key}
            pages={section.pages}
            found={found}
            onParam={onParam}
          />
        </div>
      )}
      {extra !== null && extra !== undefined && (
        <div className="wavelyne-look-units-row" data-under="true">
          {extra}
        </div>
      )}
    </div>
  );
}

/** ⛔⛔ **The tab rail and the section it shows.** */
export function Sections({
  look,
  found,
  onParam,
  extras = {},
}: {
  readonly look: Look;
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  /** What a section carries beside its controls, by its `extra`. */
  readonly extras?: Partial<Record<NonNullable<Section['extra']>, ReactNode>>;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [chosen, setChosen] = useState(look.sections[0]?.key ?? '');
  const shown = look.sections.find((section) => section.key === chosen) ?? look.sections[0];
  const panelId = `${id}-section`;
  if (shown === undefined) return null;
  // ⚠ One section needs no rail to choose it by: a lone tab is a control that does nothing.
  const railed = look.sections.length > 1;
  return (
    <div className="wavelyne-look-sections" data-testid={`${look.type}-sections`}>
      {railed && (
        <Tabs
          label={t('look.sectionsLabel')}
          value={shown.key}
          tabs={look.sections.map((section) => ({
            value: section.key,
            label: t(`look.sections.${section.key}`),
            panelId,
            id: `${panelId}-${section.key}`,
          }))}
          onChange={setChosen}
          testId={`${look.type}-tabs`}
        />
      )}
      <div
        id={panelId}
        {...(railed
          ? { role: 'tabpanel', 'aria-labelledby': `${panelId}-${shown.key}` }
          : { role: 'group', 'aria-label': t(`look.sections.${shown.key}`) })}
        className="wavelyne-look-section"
        data-section={shown.key}
        data-testid={`${look.type}-section-${shown.key}`}
      >
        <SectionBody
          key={shown.key}
          device={look.type}
          section={shown}
          found={found}
          onParam={onParam}
          extra={shown.extra === undefined ? null : (extras[shown.extra] ?? null)}
        />
      </div>
    </div>
  );
}
