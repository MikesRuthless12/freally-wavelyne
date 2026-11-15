/**
 * ⛔⛔ **A FACE'S DETAIL, ONE SECTION AT A TIME** — TASK-654: the kit's tab rail down the side
 * (THE LAYOUT PASS's tabs, as Settings wears them: ten sections in eighteen languages wrap down,
 * never across), the chosen section's controls beside it. ⛔ An equaliser's bands one at a time
 * behind a band switch, so six bands are never a wall of thirty-six knobs — and every control is
 * still one press away.
 */

import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';

import { Controls } from './Control';
import type { Found } from './controls';
import { sectionLabel } from './labels';
import { bandIds, type Section, type SectionKey } from './layouts';

export function SectionRail({
  device,
  sections,
  found,
  onParam,
  extra,
  note,
}: {
  /** The device's type id, for the test ids (`<type>-sections`). */
  readonly device: string;
  readonly sections: readonly Section[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  /** ⚠ What a section draws besides its controls (the reverb's impulse match). */
  readonly extra?: Partial<Record<SectionKey, ReactNode>> | undefined;
  /** ⚠ A line a section says above its controls (a room's chamber controls with no chamber). */
  readonly note?: Partial<Record<SectionKey, string>> | undefined;
}) {
  const { t } = useTranslation();
  const base = useId();
  const [open, setOpen] = useState<SectionKey>(sections[0]?.key ?? 'output');
  const [band, setBand] = useState(1);
  const section = sections.find((each) => each.key === open) ?? sections[0];
  if (section === undefined) return null;
  const panelId = `${base}-panel`;
  const tabId = (key: SectionKey) => `${base}-tab-${key}`;
  const bands = section.bands;
  const shown = Math.min(band, bands?.count ?? 1);
  const said = note?.[section.key];

  return (
    <div className="wavelyne-m13b-rail" data-testid={`${device}-sections`}>
      <Tabs
        label={t('m13bFaces.detail')}
        orientation="vertical"
        value={section.key}
        testId={`${device}-tab`}
        tabs={sections.map((each) => ({
          value: each.key,
          label: sectionLabel(t, each.key),
          panelId,
          id: tabId(each.key),
        }))}
        onChange={setOpen}
      />
      <div
        role="tabpanel"
        id={panelId}
        aria-labelledby={tabId(section.key)}
        className="wavelyne-m13b-section"
        data-testid={`${device}-section-${section.key}`}
      >
        {said !== undefined && <p className="wavelyne-m13b-note">{said}</p>}
        {bands !== undefined && (
          <Segmented
            label={t('m13bFaces.band')}
            showLabel
            testId={`${device}-band`}
            value={String(shown)}
            options={Array.from({ length: bands.count }, (_, at) => ({
              value: String(at + 1),
              label: String(at + 1),
            }))}
            onChange={(next) => setBand(Number(next))}
          />
        )}
        <div className="wavelyne-m13b-controls">
          {bands !== undefined && (
            <Controls ids={bandIds(bands, shown)} found={found} onParam={onParam} />
          )}
          <Controls ids={section.ids} found={found} onParam={onParam} />
        </div>
        {extra?.[section.key]}
      </div>
    </div>
  );
}
