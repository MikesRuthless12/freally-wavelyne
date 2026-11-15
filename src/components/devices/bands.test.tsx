/**
 * ⛔⛔ **THE BAND HANDLES — ONE GRAB MOVES FREQUENCY AND GAIN** — OWNER-B2.
 *
 * ▶ Owner instruction, 2026-09-15, with an Ableton EQ Eight screenshot: *"an
 * actual UI for the UI cards, not just knobs only"*. ⚠ EQ Eight's whole gesture
 * is dragging a numbered handle on the curve — the picture is not a readout, it
 * is the control.
 *
 * ## ⛔ WHAT THESE ASSERT, AND WHY IT IS NOT THE ARITHMETIC
 *
 * A test pinning the exact hertz a drag lands on would be asserting about the
 * axis's logarithm, and every layout change would be a test change. ▶ What
 * matters to a producer is the **direction and the door**: right is higher,
 * up is louder, and a handle writes through `onParam` — the same path the knobs
 * use, so undo, coalescing and the engine all see one kind of edit.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { PanelParam } from '../../bindings/PanelParam';
import { DeviceCurve } from './DeviceCurve';
import { bandsOf } from './bands';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

function param(id: string, value: number, min: number, max: number): PanelParam {
  return {
    id,
    name: id,
    labelKey: id,
    unit: 'hertz',
    min,
    max,
    default: value,
    taper: 'linear',
    decimals: 0,
    choices: [],
    choiceKeys: [],
    value,
    travel: 0.5,
    readout: `${value}`,
    readoutFine: `${value}`,
    detent: null,
  };
}

/** Three controls per band, as the roster names them. */
const EQ_PARAMS: PanelParam[] = [
  param('shape1', 0, 0, 3),
  param('freq1', 200, 20, 20_000),
  param('gain1', 3, -18, 18),
  param('q1', 0.7, 0.1, 10),
  param('shape2', 0, 0, 3),
  param('freq2', 4_000, 20, 20_000),
  param('gain2', -6, -18, 18),
  param('q2', 0.7, 0.1, 10),
];

const CURVE = [
  { hz: 20, db: 0 },
  { hz: 1_000, db: 3 },
  { hz: 20_000, db: 0 },
];

describe('⛔ bandsOf — which controls are a band', () => {
  it('pairs a numbered frequency with its numbered gain', () => {
    const bands = bandsOf(EQ_PARAMS);
    expect(bands.map((band) => band.number)).toEqual([1, 2]);
    expect(bands[0]?.hz).toBe(200);
    expect(bands[0]?.db).toBe(3);
    expect(bands[1]?.hz).toBe(4_000);
    expect(bands[1]?.db).toBe(-6);
  });

  it('carries the INDEX of each control, because that is what writes it', () => {
    const bands = bandsOf(EQ_PARAMS);
    expect(bands[0]?.freqIndex).toBe(1);
    expect(bands[0]?.gainIndex).toBe(2);
    expect(bands[1]?.freqIndex).toBe(5);
    expect(bands[1]?.gainIndex).toBe(6);
  });

  it('⛔ a frequency with NO gain is not a handle', () => {
    // ▶ A high-pass has a frequency and no gain. Its handle would have one axis
    // and a second that does nothing, which is worse than a knob.
    expect(bandsOf([param('freq1', 80, 20, 500)])).toEqual([]);
  });

  it('⛔ a control that merely STARTS with `freq` is not band 0', () => {
    // ⚠ `freqShift` starts with `freq`. A looser match would put a handle on a
    // control that has nothing to do with a band, and dragging it would move
    // something the producer never touched.
    expect(bandsOf([param('freqShift', 1, 0, 2), param('gainShift', 1, 0, 2)])).toEqual([]);
  });

  it('⚠ a device with no numbered controls has no bands at all', () => {
    expect(bandsOf([param('drive', 0.5, 0, 1), param('mix', 1, 0, 1)])).toEqual([]);
  });
});

describe('⛔⛔ dragging a handle', () => {
  /** Renders the curve with handles and a spy on the write path. */
  function withHandles() {
    const onParam = vi.fn<(index: number, value: number) => void>();
    render(
      <DeviceCurve
        curve={CURVE}
        name="Wavelyne EQ"
        bands={bandsOf(EQ_PARAMS)}
        onParam={onParam}
      />,
    );
    const handle = screen.getByTestId('curve-band-1').querySelector('circle');
    if (handle === null) throw new Error('band 1 has no handle');
    // ⚠ jsdom has no layout, so the box is zero and `inBox` would refuse. This
    // is the SVG's size, stated once.
    const svg = handle.ownerSVGElement;
    if (svg !== null) {
      const box: DOMRect = {
        left: 0,
        top: 0,
        right: 480,
        bottom: 160,
        width: 480,
        height: 160,
        x: 0,
        y: 0,
        toJSON: () => ({}),
      };
      svg.getBoundingClientRect = () => box;
    }
    // ⚠ jsdom implements neither, and without them the drag is dropped at the
    // capture check rather than measured.
    handle.setPointerCapture = () => {};
    handle.hasPointerCapture = () => true;
    handle.releasePointerCapture = () => {};
    return { handle, onParam };
  }

  it('draws one numbered handle per band', () => {
    render(
      <DeviceCurve
        curve={CURVE}
        name="Wavelyne EQ"
        bands={bandsOf(EQ_PARAMS)}
        onParam={vi.fn()}
      />,
    );
    expect(screen.getByTestId('curve-band-1').textContent).toBe('1');
    expect(screen.getByTestId('curve-band-2').textContent).toBe('2');
  });

  it('⛔⛔ moves the frequency AND the gain in ONE gesture', () => {
    // ▶ That pairing is the whole reason the handle exists. Two separate writes
    // would be two undo presses for one drag.
    const { handle, onParam } = withHandles();
    fireEvent.pointerDown(handle, { pointerId: 1, clientX: 100, clientY: 80 });
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 300, clientY: 40 });

    const touched = onParam.mock.calls.map(([index]) => index);
    expect(touched, 'the drag did not write both controls').toContain(1);
    expect(touched).toContain(2);
  });

  it('⛔ right is HIGHER and up is LOUDER', () => {
    // ⚠ Direction rather than the exact value: pinning the hertz would be
    // asserting about the axis's logarithm.
    const { handle, onParam } = withHandles();
    fireEvent.pointerDown(handle, { pointerId: 1, clientX: 100, clientY: 80 });
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 400, clientY: 20 });

    const hz = onParam.mock.calls.find(([index]) => index === 1)?.[1];
    const db = onParam.mock.calls.find(([index]) => index === 2)?.[1];
    expect(hz, 'dragging right did not raise the frequency').toBeGreaterThan(200);
    expect(db, 'dragging up did not raise the gain').toBeGreaterThan(3);
  });

  it('⛔ and left is LOWER, down is QUIETER — the negative control', () => {
    // ⛔ Without this the case above passes on a handle that always writes the
    // maximum, which is trap 15.
    const { handle, onParam } = withHandles();
    fireEvent.pointerDown(handle, { pointerId: 1, clientX: 400, clientY: 20 });
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 20, clientY: 150 });

    const hz = onParam.mock.calls.find(([index]) => index === 1)?.[1];
    const db = onParam.mock.calls.find(([index]) => index === 2)?.[1];
    expect(hz).toBeLessThan(200);
    expect(db).toBeLessThan(3);
  });

  it("⛔ never writes outside the CONTROL's own range", () => {
    // ⚠ The box reaches ±24 dB and this gain reaches ±18. A drag to the top of
    // the picture must not ask for a value the parameter cannot hold.
    const { handle, onParam } = withHandles();
    fireEvent.pointerDown(handle, { pointerId: 1, clientX: 100, clientY: 80 });
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 479, clientY: -500 });

    const db = onParam.mock.calls.find(([index]) => index === 2)?.[1];
    const hz = onParam.mock.calls.find(([index]) => index === 1)?.[1];
    expect(db).toBeLessThanOrEqual(18);
    expect(db).toBeGreaterThanOrEqual(-18);
    expect(hz).toBeLessThanOrEqual(20_000);
    expect(hz).toBeGreaterThanOrEqual(20);
  });

  it('⛔⛔ draws NO handles where nothing can be written', () => {
    // ▶ `DeviceCurve` is rendered in places with no write path. A handle that
    // looks draggable and is not is worse than no handle at all.
    render(<DeviceCurve curve={CURVE} name="Wavelyne EQ" bands={bandsOf(EQ_PARAMS)} />);
    expect(screen.queryByTestId('curve-band-1')).toBeNull();
  });

  it('⚠ and none for a device with no bands', () => {
    render(<DeviceCurve curve={CURVE} name="Wavelyne Compressor" bands={[]} onParam={vi.fn()} />);
    expect(screen.queryByTestId('curve-band-1')).toBeNull();
  });
});
