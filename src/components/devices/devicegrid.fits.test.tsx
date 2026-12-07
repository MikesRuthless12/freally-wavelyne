/**
 * ⛔⛔ **NO WORDS OVER A CONTROL, AND EVERY KNOB NAMED** — the generic control
 * grid (`DevicePanel`), the face every device without a bespoke one draws.
 *
 * ▶ The owner, 2026-11-14, with two screenshots of the grid (a reverb's and an
 * EQ's): *"there is text over controls and other text for this app"*. A
 * dropdown's name and its box stood side by side in one 4.5 rem column; the
 * pair was wider than its cell, the cell centred it, and it spilled both ways —
 * over the next cell's dropdown or knob, and out past the panel's left edge
 * (*"…ment"*, *"…ay"*). And the knobs had no names at all: each cell showed the
 * value and then its unit again (*"25 %"* over *"%"*), so a producer could not
 * tell one knob from the next without grabbing it.
 *
 * The rules this pins:
 * - a choice (a dropdown, or an Off/On switch) takes two columns, its name
 *   STACKED above its control, the control no wider than the cell;
 * - a knob's cell names the knob under its readout (the readout already
 *   carries the unit, so the unit line, which said it twice, is gone).
 *
 * ⚠ jsdom lays nothing out, so the stylesheet half is read as text below; the
 * geometry itself (no control's box crossing another's, nothing outside its
 * panel) is the release window's check over CDP.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import '../../i18n';
import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { PanelParam } from '../../bindings/PanelParam';
import { stripComments } from '../../styles/tokens.parse';
import { DevicePanel } from './DevicePanel';
import { OWN_CONTROLS } from './ownControls';

function param(id: string, name: string, extra: Partial<PanelParam> = {}): PanelParam {
  return {
    id,
    name,
    labelKey: id,
    unit: '%',
    min: 0,
    max: 100,
    default: 25,
    taper: 'linear',
    decimals: 0,
    choices: [],
    choiceKeys: [],
    value: 25,
    travel: 0.25,
    readout: '25 %',
    readoutFine: '25.0 %',
    detent: null,
    ...extra,
  };
}

/**
 * ⚠ A device the generic grid draws: one with no face of its own. (It was Wavelyne Reverb's
 * controls under `reverb`, until the Reverb's face, TASK-654, took its controls into its own
 * layout and the grid stood aside — the cells this pins were no longer drawn at all.)
 */
const NO_FACE = 'a_device_with_no_face';

function panel(): DevicePanelView {
  return {
    id: 7,
    typeId: NO_FACE,
    name: 'A device with no face of its own',
    whatItIs: 'a device',
    latencySamples: 0,
    latencyMs: 0,
    params: [
      param('mix', 'Mix'),
      param('era', 'Era', { unit: '', choices: ['Grand Hall', 'Modern', 'Vintage'], value: 0 }),
      param('freeze', 'Freeze', { unit: '', choices: ['Off', 'On'], value: 0 }),
      param('early_pattern', 'Early Pattern', {
        unit: '',
        choices: ['Small Room', 'Large Room', 'Hall'],
        value: 0,
      }),
    ],
    face: { visual: 'none', width: 'normal', headline: 3 },
    curve: [],
    reductionDb: null,
    correlation: null,
    transfer: [],
    movedNotes: null,
    voiceOverflow: null,
  } as unknown as DevicePanelView;
}

function cellOf(testId: string): HTMLElement {
  const cell = screen.getByTestId(testId).closest('.wavelyne-device-cell');
  expect(cell, `${testId} sits in a grid cell`).not.toBeNull();
  return cell as HTMLElement;
}

describe('the generic control grid: no words over a control, every knob named', () => {
  it('is drawn for the device these tests use', () => {
    expect(OWN_CONTROLS.has(NO_FACE)).toBe(false);
    render(<DevicePanel panel={panel()} enabled onBypass={() => {}} onParam={() => {}} />);
    expect(screen.getByTestId('param-mix')).toBeTruthy();
  });

  it('names every knob in its cell, once, and drops the unit line that said the unit twice', () => {
    render(<DevicePanel panel={panel()} enabled onBypass={() => {}} onParam={() => {}} />);
    const mix = cellOf('param-mix');
    expect(within(mix).getByText('Mix')).toBeTruthy();
    expect(mix.querySelector('.wavelyne-device-unit')).toBeNull();
  });

  it('gives every choice (a dropdown or a switch) a wide cell', () => {
    render(<DevicePanel panel={panel()} enabled onBypass={() => {}} onParam={() => {}} />);
    for (const id of ['param-era', 'param-early_pattern', 'param-freeze']) {
      expect(cellOf(id).dataset.wide, id).toBe('true');
    }
    expect(cellOf('param-mix').dataset.wide).toBeUndefined();
  });

  it('lays a choice out stacked, two columns wide, its control held inside the cell', () => {
    const css = stripComments(
      readFileSync(join(__dirname, '..', '..', 'styles', 'devices.css'), 'utf8'),
    );
    const block = (selector: string): string => {
      const at = css.indexOf(`${selector} {`);
      expect(at, `${selector} is defined`).toBeGreaterThanOrEqual(0);
      return css.slice(at, css.indexOf('}', at));
    };
    // ⛔ Two columns only where two columns FIT (the release-window probe, 2026-11-15: Wavelyne
    // Width's 110 px panel holds one 4.5 rem column, and an unconditional `span 2` made an
    // implicit second one, so the knobs beside it ran past the panel's edge). The grid is a size
    // container, and the span lives in a query that needs room for two columns and their gap.
    expect(block('.wavelyne-device-grid')).toMatch(/container:\s*device-grid\s*\/\s*inline-size/);
    expect(block(".wavelyne-device-cell[data-wide='true']")).not.toMatch(/span 2/);
    expect(css).toMatch(
      /@container device-grid \(min-width: 10rem\) \{\s*\.wavelyne-device-cell\[data-wide='true'\] \{\s*grid-column: span 2;/,
    );
    const row = block(
      '.wavelyne-device-cell .wavelyne-field-row,\n.wavelyne-device-cell .wavelyne-toggle-row',
    );
    expect(row).toMatch(/flex-direction:\s*column/);
    expect(row).toMatch(/width:\s*100%/);
    expect(block('.wavelyne-device-cell .wavelyne-select')).toMatch(/max-width:\s*100%/);
    expect(block('.wavelyne-device-knob-name')).toMatch(/overflow-wrap:\s*break-word/);
  });
});
