/**
 * ⛔⛔ **WAVELYNE ECHO REVERB'S DETAIL, ONE SECTION AT A TIME** — TASK-654: the kit's tab rail
 * down the side (THE LAYOUT PASS's tabs, as Settings wears them: seven sections in eighteen
 * languages wrap down, never across), the chosen section's controls beside it — and, where a
 * section has something the device measured to say about itself, that too.
 */

import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { Tabs } from '../../kit/Tabs';

import { Controls } from './Control';
import type { Found } from './controls';
import { sectionLabel } from './labels';
import { SECTIONS, type SectionKey } from './layout';

export function SectionRail({
  found,
  onParam,
  extra,
}: {
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  /** ⚠ What a section draws besides its controls (Swell and Freeze's live state). */
  readonly extra?: Partial<Record<SectionKey, ReactNode>> | undefined;
}) {
  const { t } = useTranslation();
  const base = useId();
  const [open, setOpen] = useState<SectionKey>('space');
  const section = SECTIONS.find((each) => each.key === open) ?? SECTIONS[0];
  if (section === undefined) return null;
  const panelId = `${base}-panel`;
  const tabId = (key: SectionKey) => `${base}-tab-${key}`;

  return (
    <div className="wavelyne-echoreverb-rail" data-testid="echo-reverb-sections">
      <Tabs
        label={t('echoReverbFace.detail')}
        orientation="vertical"
        value={section.key}
        testId="echo-reverb-tab"
        tabs={SECTIONS.map((each) => ({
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
        className="wavelyne-echoreverb-section"
        data-testid={`echo-reverb-section-${section.key}`}
      >
        <div className="wavelyne-echoreverb-controls">
          <Controls ids={section.ids} found={found} onParam={onParam} />
        </div>
        {extra?.[section.key]}
      </div>
    </div>
  );
}
