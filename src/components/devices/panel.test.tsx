/**
 * ⛔ **The panel's half of gate 8** — *"the readout equals the DSP value,
 * asserted per control across the full range including both clamps."*
 *
 * ⚠ **The taper is the part that can silently disagree.** Everything else the
 * panel draws is a string the backend made; the mapping from a knob's travel
 * back to a value is the one calculation this side does, and if it does not
 * match `ParamSpec::from_travel` then every logarithmic control puts the DSP
 * somewhere other than where the knob is pointing. So the numbers asserted here
 * are the SAME numbers `device.rs`'s own tests assert, on purpose: two
 * languages, one answer.
 */

import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { PanelParam } from '../../bindings/PanelParam';

import { DevicePanel } from './DevicePanel';
import { travelFromValue, valueFromTravel } from './taper';

/** A control, with sensible defaults for whatever the test does not care about. */
function param(over: Partial<PanelParam>): PanelParam {
  return {
    id: 'gain',
    name: 'Gain',
    // ⚠ The locale key the backend computes from the name. The panel looks up
    // `controlLabels.gain` and falls back to `name` when no catalog has it.
    labelKey: 'gain',
    unit: 'dB',
    min: -60,
    max: 12,
    default: 0,
    taper: 'linear',
    decimals: 1,
    choices: [],
    choiceKeys: [],
    value: 0,
    travel: 0.8333333333333334,
    readout: '0.0 dB',
    readoutFine: '0.00 dB',
    detent: null,
    ...over,
  };
}

/** A panel around `params`. */
function panelOf(params: readonly PanelParam[]): DevicePanelView {
  return {
    id: 'device-1',
    // ⚠ Not one of the flagship faces' devices (`OWN_CONTROLS`): those draw their own controls,
    // and this file is about the panel's generic grid (TASK-635).
    typeId: 'ducker',
    name: 'Wavelyne Compressor',
    whatItIs: 'clean compressor, four modelled circuits',
    latencySamples: 0,
    latencyMs: 0,
    params: [...params],
    // ⚠ A compressor draws no frequency curve — see `DeviceCurve`, which is
    // explicit that an empty curve and a flat one are different claims.
    // ⚠ A plain face — TASK-101. A fixture that declared a picture would be
    // asserting about a device that does not exist.
    face: { visual: 'none', width: 'normal', headline: 3 },
    curve: [],
    reductionDb: 0,
    correlation: null,
    // ⚠ A compressor moves no notes — `Wavelyne Range Avoid` is the one device that does.
    transfer: [],
    movedNotes: null,
    // ⚠ And it refuses none — `Wavelyne MPE Shaper` is the one that can.
    voiceOverflow: null,
  };
}

describe('the taper', () => {
  it('puts the middle of a frequency control at the geometric mean', () => {
    // ⛔ THE SAME NUMBER `device.rs` asserts. 20 Hz to 20 kHz puts 632 Hz at the
    // centre of the travel, not 10 kHz — a linear one is a filter nobody can
    // set, and a panel that disagreed would point at 10 kHz while the DSP was
    // at 632.
    const frequency = param({ min: 20, max: 20_000, taper: 'logarithmic' });
    expect(valueFromTravel(frequency, 0.5)).toBeCloseTo(632.4555320336759, 6);
  });

  it('round trips through every taper', () => {
    const specs = [
      param({ taper: 'linear', min: -60, max: 12 }),
      param({ taper: 'logarithmic', min: 20, max: 20_000 }),
      param({ taper: 'squared', min: 0, max: 100 }),
      param({ taper: 'stepped', min: 0, max: 3 }),
    ];
    for (const spec of specs) {
      for (let step = 0; step <= 100; step += 1) {
        const travel = step / 100;
        const value = valueFromTravel(spec, travel);
        const back = travelFromValue(spec, value);
        // ⚠ A stepped control lands on whole numbers, so its travel is only
        // ever within half a step of where it was asked for.
        const tolerance = spec.taper === 'stepped' ? 0.5 / (spec.max - spec.min) : 1e-9;
        expect(Math.abs(back - travel)).toBeLessThanOrEqual(tolerance);
      }
    }
  });

  it('reaches both ends of the range and neither beyond', () => {
    const spec = param({ min: -60, max: 12 });
    expect(valueFromTravel(spec, 0)).toBe(-60);
    expect(valueFromTravel(spec, 1)).toBe(12);
    // ⚠ A knob dragged past its end is clamped, once, here — and the backend
    // clamps again with the same numbers, so the two cannot disagree.
    expect(valueFromTravel(spec, 5)).toBe(12);
    expect(valueFromTravel(spec, -5)).toBe(-60);
  });

  it('falls back rather than answering a NaN for a logarithmic control through zero', () => {
    // ⚠ The same guard the Rust has, for the same reason. A NaN reaching a
    // filter silences the track for the rest of the session.
    const broken = param({ min: 0, max: 100, taper: 'logarithmic' });
    for (let step = 0; step <= 10; step += 1) {
      expect(Number.isFinite(valueFromTravel(broken, step / 10))).toBe(true);
    }
    expect(Number.isFinite(travelFromValue(broken, 50))).toBe(true);
  });
});

describe('the panel', () => {
  it('draws the readout the backend made rather than one of its own', () => {
    // ⛔ GATE 8. The panel never formats a number.
    render(
      <DevicePanel
        panel={panelOf([param({ value: -18, readout: '-18.0 dB', travel: 0.5833 })])}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
      />,
    );
    expect(screen.getByText('-18.0 dB')).toBeInTheDocument();
  });

  it('draws a switch for an Off/On control and a list for a longer one', () => {
    render(
      <DevicePanel
        panel={panelOf([
          param({ id: 'delta', name: 'Delta Listen', choices: ['Off', 'On'], value: 0 }),
          param({
            id: 'cell',
            name: 'Cell',
            choices: ['VCA', 'Opto', 'FET', 'Vari-Mu'],
            value: 1,
          }),
        ])}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
      />,
    );
    // ⚠ A producer flips a bypass; they do not choose from a menu of two.
    expect(screen.getByTestId('param-delta').tagName).toBe('BUTTON');
    expect(screen.getByTestId('param-cell').tagName).toBe('SELECT');
  });

  it('draws a control its device says does nothing disabled, and says why', async () => {
    // ⛔⛔ The owner's rule: no control may be dead. Wavelyne Guitar Amp on Crunch with its
    // cabinet Paired ignored the microphone and the room while the panel left them live
    // (TASK-653 §5.1). The DEVICE says which and why (`idleKey`, its English the fallback);
    // the panel draws each disabled — a knob, a list and a switch alike — says why, and
    // nothing moves it. A control the device hears is drawn as ever.
    const onParam = vi.fn();
    const why = 'Paired on Crunch is its own fixed 4×12; choose a cabinet to place a microphone';
    const idle = { idleKey: 'pairedCabinetFixed', idle: why };
    render(
      <DevicePanel
        panel={panelOf([
          param({ id: 'distance', name: 'Mic Distance', labelKey: 'micDistance', ...idle }),
          param({
            id: 'mic',
            name: 'Mic Type',
            labelKey: 'micType',
            choices: ['Dynamic', 'Condenser', 'Ribbon'],
            choiceKeys: ['dynamic', 'condenser', 'ribbon'],
            min: 0,
            max: 2,
            value: 0,
            taper: 'stepped',
            ...idle,
          }),
          param({
            id: 'solo',
            name: 'Mic Solo',
            labelKey: 'micSolo',
            choices: ['Off', 'On'],
            choiceKeys: ['off', 'on'],
            min: 0,
            max: 1,
            value: 0,
            taper: 'stepped',
            ...idle,
          }),
          param({ id: 'gain', name: 'Gain' }),
        ])}
        enabled
        onBypass={() => {}}
        onParam={onParam}
      />,
    );
    const said = new RegExp(why);
    const knob = screen.getByTestId('param-distance');
    expect(knob).toHaveAttribute('aria-disabled', 'true');
    expect(knob).toHaveAccessibleDescription(said);
    expect(knob.closest('.wavelyne-device-cell')).toHaveAttribute('data-idle', 'true');
    knob.focus();
    await userEvent.keyboard('{ArrowUp}{ArrowUp}');
    expect(screen.getByTestId('param-mic')).toBeDisabled();
    expect(screen.getByTestId('param-mic')).toHaveAccessibleDescription(said);
    expect(screen.getByTestId('param-solo')).toBeDisabled();
    expect(screen.getByTestId('param-solo')).toHaveAccessibleDescription(said);
    await userEvent.click(screen.getByTestId('param-solo'));
    expect(onParam).not.toHaveBeenCalled();
    // ⚠ The presence half: the heard control beside them still turns.
    const gain = screen.getByTestId('param-gain');
    expect(gain).not.toHaveAttribute('aria-disabled');
    expect(gain.closest('.wavelyne-device-cell')).not.toHaveAttribute('data-idle');
    gain.focus();
    await userEvent.keyboard('{ArrowUp}');
    expect(onParam).toHaveBeenCalled();
  });

  it('sends the VALUE and not the travel when a selector moves', async () => {
    const onParam = vi.fn();
    render(
      <DevicePanel
        panel={panelOf([
          param({ id: 'cell', name: 'Cell', choices: ['VCA', 'Opto', 'FET'], value: 0 }),
        ])}
        enabled
        onBypass={() => {}}
        onParam={onParam}
      />,
    );
    await userEvent.selectOptions(screen.getByTestId('param-cell'), '2');
    expect(onParam).toHaveBeenCalledWith(0, 2);
  });

  it('shows a latency and hides a zero one', () => {
    // ⛔ § 3.1: "a device with a latency shows it. Hiding it in a manual is how
    // a producer discovers their drums are late." ⚠ And a footer that said
    // "0 samples" on every device would be noise a producer learns not to read.
    const { rerender } = render(
      <DevicePanel
        panel={{ ...panelOf([param({})]), latencySamples: 96, latencyMs: 2 }}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
      />,
    );
    expect(screen.getByTestId('device-latency')).toBeInTheDocument();

    rerender(
      <DevicePanel panel={panelOf([param({})])} enabled onBypass={() => {}} onParam={() => {}} />,
    );
    expect(screen.queryByTestId('device-latency')).not.toBeInTheDocument();
  });

  it('draws a bypassed device dimmed rather than gone', () => {
    // ⚠ Bypass keeps the device loaded AND keeps its latency compensated; a
    // panel that vanished would say otherwise.
    render(
      <DevicePanel
        panel={panelOf([param({})])}
        enabled={false}
        onBypass={() => {}}
        onParam={() => {}}
      />,
    );
    expect(screen.getByTestId('device-panel-ducker')).toHaveAttribute('data-enabled', 'false');
  });
});
