/**
 * ⛔⛔ **A DEVICE KNOB'S TYPED VALUE IS IN THE PARAMETER'S OWN UNITS** — CRB6.
 *
 * ▶ `ParamKnob` draws every device parameter as a knob whose value is TRAVEL,
 * 0…1. The typed editor committed what was typed straight into that travel — so
 * a producer typing `6` into a −24…+12 dB gain got the top of the range, the
 * loudest the device goes, every time. ⚠ The control layer learned to convert
 * (`TypedUnits`); this is the device knob actually handing it the conversion.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PanelParam } from '../../bindings/PanelParam';

import { ParamKnob } from './ParamKnob';

/** A linear −24…+12 dB gain, sitting at −6 dB. */
const GAIN: PanelParam = {
  id: 'gain',
  name: 'Gain',
  labelKey: 'gain',
  unit: 'dB',
  min: -24,
  max: 12,
  default: 0,
  taper: 'linear',
  decimals: 1,
  choices: [],
  choiceKeys: [],
  value: -6,
  travel: 0.5,
  readout: '-6.0 dB',
  readoutFine: '-6.00 dB',
  detent: null,
};

describe('a device knob, typed into', () => {
  it("⛔ opens on the parameter's value, not on the travel", () => {
    render(<ParamKnob param={GAIN} onChange={vi.fn()} testId="gain" />);
    fireEvent.contextMenu(screen.getByTestId('gain'));
    expect(screen.getByRole('textbox')).toHaveValue('-6');
  });

  it('⛔ reads a typed 6 as +6 dB, not as the top of the range', () => {
    const onChange = vi.fn();
    render(<ParamKnob param={GAIN} onChange={onChange} testId="gain" />);
    fireEvent.contextMenu(screen.getByTestId('gain'));
    const field = screen.getByRole('textbox');
    fireEvent.change(field, { target: { value: '6' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(onChange.mock.calls[0]?.[0]).toBeCloseTo(6, 6);
  });
});
