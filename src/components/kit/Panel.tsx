/**
 * ⛔ **A PANEL'S HEADER, ITS GROUPS, ITS LEDS AND ITS READOUTS** — TASK-437B
 * (the owner's pick, direction C; `design-system/freally-wavelyne/MASTER.md`
 * § 3, rules 4 and 5).
 *
 * - **The header**: the title at the start, the panel's tabs or view switch
 *   beside it, its icon actions at the end — on the chassis, a lit edge under it.
 * - **A group**: an engraved label and its controls; a toolbar's groups split
 *   by a vertical rule (`VRule`).
 * - **An LED word**: an LED that is never alone — always a word beside it.
 * - **A display strip**: a recessed window of labelled figures, tabular digits.
 */

import type { ReactNode } from 'react';

export function PanelHeader({
  title,
  children,
  actions,
  testId,
}: {
  title: string;
  /** Beside the title: the panel's tabs or its view switch. */
  children?: ReactNode;
  /** At the end: the panel's icon actions (and its main key, where it reads last). */
  actions?: ReactNode;
  testId?: string;
}) {
  return (
    <header className="wavelyne-kit-panel-head" data-testid={testId}>
      <h2 className="wavelyne-kit-panel-title">{title}</h2>
      {children}
      {actions !== undefined && <div className="wavelyne-kit-panel-actions">{actions}</div>}
    </header>
  );
}

/** ⛔ A labelled group of controls. ⚠ `role="group"`, named by its engraved label. */
export function Group({
  label,
  hideLabel = false,
  children,
  testId,
}: {
  label: string;
  hideLabel?: boolean;
  children: ReactNode;
  testId?: string;
}) {
  return (
    <div role="group" aria-label={label} className="wavelyne-kit-group" data-testid={testId}>
      {!hideLabel && (
        <span className="wavelyne-kit-eng" aria-hidden="true">
          {label}
        </span>
      )}
      {children}
    </div>
  );
}

/** A toolbar's vertical rule between groups. */
export function VRule() {
  return <span className="wavelyne-kit-vrule" aria-hidden="true" />;
}

export type LedState = 'on' | 'off' | 'warn' | 'stop';

/** An LED and its word — ⛔ never the LED alone (colour is never the only signal). */
export function LedWord({
  state,
  children,
  testId,
}: {
  state: LedState;
  children: ReactNode;
  testId?: string;
}) {
  return (
    <span
      className="wavelyne-kit-led-word"
      data-lit={state !== 'off'}
      data-state={state}
      data-testid={testId}
    >
      <span className="wavelyne-kit-led" data-state={state} aria-hidden="true" />
      {children}
    </span>
  );
}

export interface Readout {
  readonly label: string;
  readonly value: string;
  readonly testId?: string;
}

/** ⛔ A display strip: each figure under its label, in a recessed window. */
export function Display({
  readouts,
  label,
  testId,
}: {
  readouts: readonly Readout[];
  /** What the strip shows, said once for all of it. */
  label: string;
  testId?: string;
}) {
  return (
    <div className="wavelyne-kit-display" role="group" aria-label={label} data-testid={testId}>
      {readouts.map((readout) => (
        <div key={readout.label} className="wavelyne-kit-display-cell">
          <span className="wavelyne-kit-display-label">{readout.label}</span>
          <span className="wavelyne-kit-display-value" data-testid={readout.testId}>
            {readout.value}
          </span>
        </div>
      ))}
    </div>
  );
}
