/**
 * ⛔ **WHAT THE THREE FACES SHARE** — TASK-654: a meter that says its number, and a section's tab
 * rail.
 *
 * ⛔ Every picture here is a MEASUREMENT: a meter with no reading draws nothing.
 */

import type { ReactNode } from 'react';

import { ltr } from '../../controls/figure';
import { Tabs, type TabItem } from '../../kit/Tabs';

/**
 * ⛔ **A meter that says its number** — a bar from the centre (`bipolar`, `-1 … 1`) or from the
 * start (`0 … 1`), with the figure beside it. ⚠ Nothing at all without a reading.
 */
export function Meter({
  value,
  label,
  text,
  bipolar = false,
  testId,
}: {
  readonly value: number | null;
  /** What it measures, said with its figure. */
  readonly label: string;
  /** The figure, as the face writes it. */
  readonly text: string;
  readonly bipolar?: boolean;
  readonly testId?: string;
}) {
  if (value === null) return null;
  const clamped = Math.min(Math.max(value, bipolar ? -1 : 0), 1);
  const start = bipolar ? Math.min(0, clamped) * 50 + 50 : 0;
  const size = bipolar ? Math.abs(clamped) * 50 : clamped * 100;
  return (
    <span className="wavelyne-m13c-meter" data-testid={testId}>
      <span
        className="wavelyne-m13c-meter-track"
        role="img"
        aria-label={`${label}: ${ltr(text)}`}
        data-bipolar={bipolar}
      >
        <span
          className="wavelyne-m13c-meter-fill"
          data-testid={testId === undefined ? undefined : `${testId}-fill`}
          style={{ insetInlineStart: `${start.toFixed(2)}%`, inlineSize: `${size.toFixed(2)}%` }}
        />
      </span>
      <span
        className="wavelyne-m13c-meter-text wavelyne-face-figure"
        dir="ltr"
        aria-hidden="true"
      >
        {text}
      </span>
    </span>
  );
}

/**
 * ⛔ **A face's sections, one shown at a time** — the kit's tab rail and its panel. ⚠ Each tab its
 * own id (`<panel>-<value>`), so a reader's tab names the panel it shows.
 */
export function Sections<T extends string>({
  label,
  value,
  onChange,
  sections,
  panelId,
  testId,
  children,
}: {
  readonly label: string;
  readonly value: T;
  readonly onChange: (value: T) => void;
  readonly sections: readonly { readonly value: T; readonly label: string }[];
  readonly panelId: string;
  readonly testId: string;
  readonly children: ReactNode;
}) {
  const tabs: TabItem<T>[] = sections.map((section) => ({
    value: section.value,
    label: section.label,
    panelId,
    id: `${panelId}-${section.value}`,
  }));
  return (
    <div className="wavelyne-m13c-sections">
      <Tabs label={label} value={value} tabs={tabs} onChange={onChange} testId={testId} />
      <div
        id={panelId}
        role="tabpanel"
        aria-labelledby={`${panelId}-${value}`}
        className="wavelyne-m13c-panel"
        data-testid={`${testId}-panel`}
      >
        {children}
      </div>
    </div>
  );
}
