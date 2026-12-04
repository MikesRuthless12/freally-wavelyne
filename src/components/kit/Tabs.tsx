/**
 * ⛔ **THE TAB RAIL** — TASK-437B: a recessed rail, the chosen tab a raised cap
 * with a lit LED. `role="tablist"`, each `role="tab"` with `aria-selected` and
 * `aria-controls`; one tab stop; Left and Right move and choose (mirrored right
 * to left), Home and End go to the ends. ⛔ **Down the side too** (TASK-437I's
 * Settings, thirteen sections in eighteen languages): `orientation="vertical"`,
 * `aria-orientation`, and Up and Down instead.
 */

import { useRef, type KeyboardEvent } from 'react';

import { pageIsRtl } from './layer';

export interface TabItem<T extends string> {
  readonly value: T;
  readonly label: string;
  /** The id of the panel this tab shows. */
  readonly panelId: string;
  /** ⚠ Its own id, when several tabs show one panel (`${panelId}-tab` by default). */
  readonly id?: string;
  /** ⛔ A tab with nothing to show yet: skipped by the arrows, takes no press. */
  readonly disabled?: boolean;
  /**
   * ⛔ A dot after its name, and what the dot means said to a screen reader (Settings' panels
   * with unsaved changes, 2026-11-17). Absent, no dot.
   */
  readonly mark?: string;
}

export function Tabs<T extends string>({
  label,
  value,
  tabs,
  onChange,
  testId,
  orientation = 'horizontal',
}: {
  label: string;
  value: T;
  tabs: readonly TabItem<T>[];
  onChange: (value: T) => void;
  testId?: string;
  /** ⚠ Across (Left and Right, mirrored right to left) or down the side (Up and Down). */
  orientation?: 'horizontal' | 'vertical';
}) {
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const go = (index: number, step = 1) => {
    const count = tabs.length;
    let at = ((index % count) + count) % count;
    // ⚠ Past a disabled tab, the way the arrow was going.
    for (let i = 0; i < count && tabs[at]?.disabled === true; i += 1) {
      at = (((at + step) % count) + count) % count;
    }
    const tab = tabs[at];
    if (tab === undefined || tab.disabled === true) return;
    buttons.current[at]?.focus();
    if (tab.value !== value) onChange(tab.value);
  };
  const onKeyDown = (event: KeyboardEvent, index: number) => {
    const rtl = pageIsRtl();
    const vertical = orientation === 'vertical';
    const forward = vertical ? 'ArrowDown' : rtl ? 'ArrowLeft' : 'ArrowRight';
    const back = vertical ? 'ArrowUp' : rtl ? 'ArrowRight' : 'ArrowLeft';
    if (event.key === forward) go(index + 1, 1);
    else if (event.key === back) go(index - 1, -1);
    else if (event.key === 'Home') go(0);
    else if (event.key === 'End') go(tabs.length - 1, -1);
    else return;
    event.preventDefault();
  };
  return (
    <div
      role="tablist"
      aria-label={label}
      aria-orientation={orientation === 'vertical' ? 'vertical' : undefined}
      className="wavelyne-kit-tabs wavelyne-kit-well"
      data-testid={testId}
    >
      {tabs.map((tab, index) => {
        const chosen = tab.value === value;
        return (
          <button
            key={tab.value}
            ref={(element) => {
              buttons.current[index] = element;
            }}
            type="button"
            role="tab"
            id={tab.id ?? `${tab.panelId}-tab`}
            className="wavelyne-kit-tab"
            aria-selected={chosen}
            aria-controls={tab.panelId}
            tabIndex={chosen ? 0 : -1}
            disabled={tab.disabled === true}
            data-testid={testId === undefined ? undefined : `${testId}-${tab.value}`}
            data-marked={tab.mark === undefined ? undefined : 'true'}
            onClick={() => {
              if (!chosen && tab.disabled !== true) onChange(tab.value);
            }}
            onKeyDown={(event) => {
              onKeyDown(event, index);
            }}
          >
            <span className="wavelyne-kit-led" aria-hidden="true" />
            {tab.label}
            {tab.mark === undefined ? null : (
              <span
                className="wavelyne-kit-tab-mark"
                data-testid={`${tab.id ?? `${tab.panelId}-tab`}-mark`}
              >
                <span className="wavelyne-visually-hidden">{tab.mark}</span>
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}
