/**
 * ⛔⛔ **A LIMITER DOES NOT LOOK LIKE AN EQ** — TASK-101.
 *
 * ▶ **Owner, 2026-09-04:** *"you cannot have the same type of UI card for every
 * Audio Effect/MIDI effect, like the Limiter has to have it's own, the stock EQ
 * has to have it's own, etc., like Ableton's"*.
 *
 * ⛔ **The failure this file exists for is a green one.** A `Face` on every spec
 * and a renderer that ignored it would compile, pass every existing test, and
 * leave every device drawing the same card — which is the sentence the owner
 * ruled out, shipped with a data model on top of it. ▶ So these assert that two
 * different declarations produce two different screens.
 */

import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { Face } from '../../bindings/Face';
import type { PanelParam } from '../../bindings/PanelParam';

import { DeviceFace } from './DeviceFace';
import { DevicePanel } from './DevicePanel';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const EQ: Face = { visual: 'eqCurve', width: 'wide', headline: 4 };
const LIMITER: Face = { visual: 'gainReduction', width: 'normal', headline: 3 };
const NOTE: Face = { visual: 'none', width: 'compact', headline: 3 };
const IMAGER: Face = { visual: 'stereoField', width: 'normal', headline: 3 };

function param(id: string): PanelParam {
  return {
    id,
    name: id,
    labelKey: id,
    unit: 'dB',
    min: 0,
    max: 1,
    default: 0.5,
    value: 0.5,
    travel: 0.5,
    readout: '0.5',
    readoutFine: '0.50',
    detent: null,
    taper: 'linear',
    decimals: 1,
    choices: [],
  };
}

function panelFor(face: Face, curve: { hz: number; db: number }[] = []) {
  return {
    id: 'device-1',
    typeId: 'whetstone',
    name: 'Whetstone',
    whatItIs: 'an equaliser',
    latencySamples: 0,
    latencyMs: 0,
    face,
    params: [param('cutoff')],
    curve,
    reductionDb: -4.25,
    correlation: 0.5,
    movedNotes: null,
    voiceOverflow: null,
  };
}

describe('the face a device declared', () => {
  it('⛔⛔ an EQ draws a curve and a limiter draws what it is taking off', () => {
    const { unmount } = render(
      <DeviceFace
        face={EQ}
        name="Whetstone"
        curve={[
          { hz: 100, db: 3 },
          { hz: 1_000, db: -3 },
        ]}
        reductionDb={-4}
        correlation={null}
      />,
    );
    // ⚠ The curve renderer is `DeviceCurve`, which draws on a calibrated axis
    // shared with the analyser — one curve renderer, not two.
    expect(screen.queryByRole('img', { name: /Whetstone/ })).not.toBeNull();
    expect(screen.queryByTestId('face-gain-reduction')).toBeNull();
    unmount();

    render(
      <DeviceFace face={LIMITER} name="Ceiling" curve={[]} reductionDb={-4} correlation={null} />,
    );
    expect(screen.queryByTestId('face-gain-reduction')).not.toBeNull();
    expect(screen.queryByRole('img', { name: /Ceiling curve|response/ })).toBeNull();
  });

  it('⛔ the reduction is a number as well as a bar', () => {
    // ⚠ § 9 forbids colour-only meaning, and a bar alone is length-only
    // meaning — the same failure. A producer comparing two compressors needs
    // "4.2 dB", not two rectangles.
    render(
      <DeviceFace
        face={LIMITER}
        name="Ceiling"
        curve={[]}
        reductionDb={-4.25}
        correlation={null}
      />,
    );
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('4.3 dB');
  });

  it('⛔ a picture with no measurement behind it draws NOTHING', () => {
    // ▶ § 3.5: *"these are measurements, not decorations."* A device that has
    // not reported a reduction yet must not draw a resting meter — it looks
    // like it is working.
    const { container } = render(
      <DeviceFace face={LIMITER} name="Ceiling" curve={[]} reductionDb={null} correlation={null} />,
    );
    expect(container.firstChild).toBeNull();
  });

  it('a note effect declares no picture and draws none', () => {
    const { container } = render(
      <DeviceFace face={NOTE} name="Runner" curve={[]} reductionDb={-4} correlation={0.2} />,
    );
    expect(container.firstChild).toBeNull();
  });

  it('an imager draws where the sound sits, with its number', () => {
    render(
      <DeviceFace face={IMAGER} name="Shoal" curve={[]} reductionDb={null} correlation={-0.5} />,
    );
    expect(screen.getByTestId('face-stereo-readout').textContent).toBe('-0.50');
    // ⚠ −1 is hard left of the scale and +1 hard right, so −0.5 sits a quarter
    // of the way across.
    expect(screen.getByTestId('face-stereo-needle').style.left).toBe('25%');
  });
});

describe('⛔⛔ the panel honours the declaration', () => {
  it('draws the declared picture and the declared width', () => {
    render(
      <DevicePanel panel={panelFor(LIMITER)} enabled onBypass={() => {}} onParam={() => {}} />,
    );
    expect(screen.getByTestId('device-panel-whetstone').dataset.width).toBe('normal');
    expect(screen.queryByTestId('face-gain-reduction')).not.toBeNull();
  });

  it('⛔ a WIDE device is not drawn at the same size as a compact one', () => {
    const { unmount } = render(
      <DevicePanel panel={panelFor(EQ)} enabled onBypass={() => {}} onParam={() => {}} />,
    );
    expect(screen.getByTestId('device-panel-whetstone').dataset.width).toBe('wide');
    unmount();

    render(<DevicePanel panel={panelFor(NOTE)} enabled onBypass={() => {}} onParam={() => {}} />);
    expect(screen.getByTestId('device-panel-whetstone').dataset.width).toBe('compact');
  });
});
