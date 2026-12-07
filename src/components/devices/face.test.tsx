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
const SATURATOR: Face = { visual: 'transferCurve', width: 'normal', headline: 3 };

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
    choiceKeys: [],
  };
}

function panelFor(face: Face, curve: { hz: number; db: number }[] = []) {
  return {
    id: 'device-1',
    // ⚠ Not one of the flagship faces' devices (`OWN_PICTURE`): those draw their own picture,
    // and this file is about the panel's generic one (TASK-635).
    typeId: 'kick_carve',
    name: 'Wavelyne EQ',
    whatItIs: 'an equaliser',
    latencySamples: 0,
    latencyMs: 0,
    face,
    params: [param('cutoff')],
    curve,
    reductionDb: -4.25,
    correlation: 0.5,
    transfer: [],
    movedNotes: null,
    voiceOverflow: null,
  };
}

describe('the face a device declared', () => {
  it('⛔⛔ an EQ draws a curve and a limiter draws what it is taking off', () => {
    const { unmount } = render(
      <DeviceFace
        face={EQ}
        name="Wavelyne EQ"
        curve={[
          { hz: 100, db: 3 },
          { hz: 1_000, db: -3 },
        ]}
        reductionDb={-4}
        correlation={null}
        transfer={[]}
      />,
    );
    // ⚠ The curve renderer is `DeviceCurve`, which draws on a calibrated axis
    // shared with the analyser — one curve renderer, not two.
    expect(screen.queryByRole('img', { name: /Wavelyne EQ/ })).not.toBeNull();
    expect(screen.queryByTestId('face-gain-reduction')).toBeNull();
    unmount();

    render(
      <DeviceFace
        face={LIMITER}
        name="Wavelyne Limiter"
        curve={[]}
        reductionDb={-4}
        correlation={null}
        transfer={[]}
      />,
    );
    expect(screen.queryByTestId('face-gain-reduction')).not.toBeNull();
    expect(screen.queryByRole('img', { name: /Wavelyne Limiter curve|response/ })).toBeNull();
  });

  it('⛔ the reduction is a number as well as a bar', () => {
    // ⚠ § 9 forbids colour-only meaning, and a bar alone is length-only
    // meaning — the same failure. A producer comparing two compressors needs
    // "4.2 dB", not two rectangles.
    render(
      <DeviceFace
        face={LIMITER}
        name="Wavelyne Limiter"
        curve={[]}
        reductionDb={-4.25}
        correlation={null}
        transfer={[]}
      />,
    );
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('4.3 dB');
  });

  it('⛔ a picture with no measurement behind it draws NOTHING', () => {
    // ▶ § 3.5: *"these are measurements, not decorations."* A device that has
    // not reported a reduction yet must not draw a resting meter — it looks
    // like it is working.
    const { container } = render(
      <DeviceFace
        face={LIMITER}
        name="Wavelyne Limiter"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
      />,
    );
    expect(container.firstChild).toBeNull();
  });

  it('a note effect declares no picture and draws none', () => {
    const { container } = render(
      <DeviceFace
        face={NOTE}
        name="Wavelyne Arpeggiator"
        curve={[]}
        reductionDb={-4}
        correlation={0.2}
        transfer={[]}
      />,
    );
    expect(container.firstChild).toBeNull();
  });

  it('an imager draws where the sound sits, with its number', () => {
    render(
      <DeviceFace
        face={IMAGER}
        name="Wavelyne Chorus"
        curve={[]}
        reductionDb={null}
        correlation={-0.5}
        transfer={[]}
      />,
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
    expect(screen.getByTestId('device-panel-kick_carve').dataset.width).toBe('normal');
    expect(screen.queryByTestId('face-gain-reduction')).not.toBeNull();
  });

  it('⛔ a WIDE device is not drawn at the same size as a compact one', () => {
    const { unmount } = render(
      <DevicePanel panel={panelFor(EQ)} enabled onBypass={() => {}} onParam={() => {}} />,
    );
    expect(screen.getByTestId('device-panel-kick_carve').dataset.width).toBe('wide');
    unmount();

    render(<DevicePanel panel={panelFor(NOTE)} enabled onBypass={() => {}} onParam={() => {}} />);
    expect(screen.getByTestId('device-panel-kick_carve').dataset.width).toBe('compact');
  });
});

describe('⛔⛔ the transfer curve — what the device does to a signal', () => {
  /** A measured curve with a knee in it, as `transfer::measure` answers one. */
  const MEASURED = [
    { input: -1, output: -0.7 },
    { input: -0.5, output: -0.45 },
    { input: 0, output: 0 },
    { input: 0.5, output: 0.45 },
    { input: 1, output: 0.7 },
  ];

  it('draws the curve a saturator was measured to apply', () => {
    // ⛔ **Eight cards declared this picture and drew NOTHING** until
    // `wavelyne_dsp::analysis::transfer` existed — which is what the owner was
    // looking at when they said "not just knobs and that is it".
    render(
      <DeviceFace
        face={SATURATOR}
        name="Wavelyne Wavefolder"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={MEASURED}
      />,
    );
    expect(screen.queryByTestId('face-transfer-curve')).not.toBeNull();
    const path = screen.getByTestId('face-transfer-path').getAttribute('d') ?? '';
    // ⚠ **Asserted as a path with as many points as were measured**, not as an
    // exact string: the arithmetic is the renderer's and pinning it would make
    // every layout change a test change.
    expect(path.split(/[ML]/).filter(Boolean)).toHaveLength(MEASURED.length);
  });

  it('⛔ draws UNITY behind it, because a curve alone is a shape', () => {
    // ▶ *No change* is `out = in`, and how far the curve leaves that line IS the
    // distortion. Without the diagonal a producer cannot tell a gentle saturator
    // from a violent one — the reading has no reference.
    render(
      <DeviceFace
        face={SATURATOR}
        name="Wavelyne Wavefolder"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={MEASURED}
      />,
    );
    expect(screen.queryByTestId('face-transfer-unity')).not.toBeNull();
  });

  it('⛔ says how far it departs, as a NUMBER', () => {
    // § 9 forbids meaning that lives only in a shape — the same rule that puts
    // "4.2 dB" beside the gain-reduction bar.
    render(
      <DeviceFace
        face={SATURATOR}
        name="Wavelyne Wavefolder"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={MEASURED}
      />,
    );
    // The worst departure above is 0.30 at the ends.
    expect(screen.getByTestId('face-transfer-readout').textContent).toBe('0.30');
  });

  it('⛔⛔ draws NOTHING when the measurement is empty', () => {
    // ⚠ **The rule this whole file follows** — a face whose data has not arrived
    // draws nothing at all rather than an empty box, because a picture of
    // nothing looks like it is working. ▶ An empty measurement is also what a
    // device that changed the signal by nothing answers, and a straight line
    // along the diagonal is not information.
    render(
      <DeviceFace
        face={SATURATOR}
        name="Wavelyne Wavefolder"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
      />,
    );
    expect(screen.queryByTestId('face-transfer-curve')).toBeNull();
  });

  it('⚠ and a device that declared a DIFFERENT picture does not get one', () => {
    // ⛔ The rule the whole renderer is built on: the picture a device declared
    // and nothing else. Without this, handing a transfer measurement to any card
    // would draw a curve on it.
    render(
      <DeviceFace
        face={LIMITER}
        name="Wavelyne Limiter"
        curve={[]}
        reductionDb={-4}
        correlation={null}
        transfer={MEASURED}
      />,
    );
    expect(screen.queryByTestId('face-transfer-curve')).toBeNull();
    expect(screen.queryByTestId('face-gain-reduction')).not.toBeNull();
  });
});
