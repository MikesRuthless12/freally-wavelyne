/**
 * ⛔⛔ **THE PARTS A DEVICE'S OWN FACE IS BUILT FROM** — TASK-635: each control drawn as what it
 * is (MASTER.md rule 2) and turned through the one door; the device's own readings read while the
 * face is shown, and nothing drawn before they arrive; a detector against its threshold; a band
 * map whose gains rise and fall from 0 dB, and whose edges are where the controls put them.
 */
import { act, fireEvent, render, renderHook, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { callBackend } from '../../lib/backend';
import { resetFaceAsks } from '../../state/faceAsk';
import { resetFaces } from '../../state/faces';
import { usePanels } from '../../state/panels';
import { panelParam } from '../../test/devices';
import { pass, startFacesClock, stopFacesClock } from '../../test/facesClock';
import { multibandBands, octavesOf, shaperBands, UP_AND_DOWN_CORNERS } from './bandLayout';
import { BandMap, FaceControl, LevelMeter } from './faceParts';
import { dbText, READINGS_POLL_MS, readingAt, useDeviceReadings } from './faceReadings';
import { KNOB_PX } from './look/parts';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  usePanels.setState({ awake: true });
});

afterEach(() => {
  resetFaceAsks();
  resetFaces();
  vi.clearAllMocks();
  stopFacesClock();
});

describe('⛔ FaceControl: each control drawn as what it is', () => {
  it('a continuous control is a cell of the look: the fleet knob under its name, turned in its own units', () => {
    const onParam = vi.fn();
    render(
      <FaceControl
        param={panelParam('threshold', -40, [], { min: -80, max: 0, travel: 0.5 })}
        index={3}
        onParam={onParam}
        testId="x-threshold"
        options={{ label: 'Threshold', size: 'lg' }}
      />,
    );
    const knob = screen.getByRole('slider', { name: 'Threshold' });
    expect(knob.getAttribute('data-testid')).toBe('x-threshold');
    // ⚠ The large cap: the face's main control is one of the look's main cells (TASK-679C).
    expect(knob.style.width).toBe(`${String(KNOB_PX.main)}px`);
    const cell = knob.closest('.wavelyne-look-cell');
    expect(cell?.getAttribute('data-size')).toBe('main');
    expect(cell?.getAttribute('data-kind')).toBe('knob');
    // ⛔ Named above its cap, by the shorter name the face gave it.
    const name = cell?.querySelector('.wavelyne-look-name');
    expect(name?.textContent).toBe('Threshold');
    expect(name?.compareDocumentPosition(knob)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    fireEvent.keyDown(knob, { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalledTimes(1);
    expect(onParam.mock.calls[0]?.[0]).toBe(3);
    expect(onParam.mock.calls[0]?.[1]).toBeCloseTo(-39.2, 6);
  });

  it('on and off is an icon toggle (the kit’s cap, its pip, `aria-pressed`)', () => {
    const onParam = vi.fn();
    render(
      <FaceControl
        param={panelParam('delta', 0, ['Off', 'On'])}
        index={7}
        onParam={onParam}
        testId="x-delta"
        options={{ glyph: 'compare' }}
      />,
    );
    const toggle = screen.getByTestId('x-delta');
    expect(toggle.className).toBe('wavelyne-kit-cap');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    expect(toggle.querySelector('.wavelyne-kit-pip')).not.toBeNull();
    fireEvent.click(toggle);
    expect(onParam).toHaveBeenCalledWith(7, 1);
  });

  it('two to five short choices are a segmented switch; more, or long ones, a dropdown', () => {
    const onParam = vi.fn();
    render(
      <>
        <FaceControl
          param={panelParam('mode', 0, ['Split', 'Wide', 'Highs'])}
          index={4}
          onParam={onParam}
          testId="x-mode"
        />
        <FaceControl
          param={panelParam('style', 0, ['Gate', 'Smooth', 'Voice', 'Expander', 'Lift', 'Duck'])}
          index={13}
          onParam={onParam}
          testId="x-style"
        />
        <FaceControl
          param={panelParam('guard_mode', 0, ['Before Output', 'Clip', 'Limit'])}
          index={16}
          onParam={onParam}
          testId="x-guard"
        />
      </>,
    );
    expect(screen.getByTestId('x-mode').getAttribute('role')).toBe('radiogroup');
    fireEvent.click(screen.getByTestId('x-mode-2'));
    expect(onParam).toHaveBeenCalledWith(4, 2);
    expect(screen.getByTestId('x-style').getAttribute('aria-haspopup')).toBe('listbox');
    expect(screen.getByTestId('x-guard').getAttribute('aria-haspopup')).toBe('listbox');
  });

  it('a short count can be drawn as a choice of its numbers, and the number is what is sent', () => {
    const onParam = vi.fn();
    render(
      <FaceControl
        param={panelParam('bands', 2, [], { min: 1, max: 4 })}
        index={18}
        onParam={onParam}
        testId="x-bands"
        options={{ as: 'segmented' }}
      />,
    );
    expect(screen.getAllByRole('radio').map((radio) => radio.textContent)).toEqual([
      '1',
      '2',
      '3',
      '4',
    ]);
    fireEvent.click(screen.getByTestId('x-bands-4'));
    expect(onParam).toHaveBeenCalledWith(18, 4);
  });

  it('a number to type is the kit’s number field, committed in the control’s own units', () => {
    const onParam = vi.fn();
    render(
      <FaceControl
        param={panelParam('note_trigger', 0, [], { min: 0, max: 64 })}
        index={21}
        onParam={onParam}
        testId="x-note"
        options={{ as: 'number', label: 'Note Trigger' }}
      />,
    );
    const field = screen.getByRole('spinbutton', { name: 'Note Trigger' });
    fireEvent.keyDown(field, { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalledWith(21, 1);
  });
});

describe('⛔ the device’s own readings', () => {
  it('reads `device_readings` while shown, again every poll, and is nothing until answered', async () => {
    // ⚠ The readings ride the faces' one loop (`state/faceAsk.ts`, TASK-679D), so the clock a
    // poll waits on is the loop's.
    startFacesClock();
    let answer: unknown = undefined;
    vi.mocked(callBackend).mockImplementation(() => Promise.resolve(answer as never));
    const { result } = renderHook(() => useDeviceReadings('dev1'));
    await settle();
    expect(callBackend).toHaveBeenCalledWith('device_readings', { device: 'dev1' });
    expect(result.current).toBeNull();
    const asked = vi.mocked(callBackend).mock.calls.length;
    answer = [-3, null, 1];
    // ⚠ One poll and the frame it rides.
    await pass(READINGS_POLL_MS + 34);
    expect(vi.mocked(callBackend).mock.calls.length).toBeGreaterThan(asked);
    expect(result.current?.[0]).toBe(-3);
    // ⚠ A value the engine could not make a number of is nothing, never a zero.
    expect(Number.isNaN(result.current?.[1])).toBe(true);
    expect(readingAt(result.current, 1)).toBeNull();
    expect(readingAt(result.current, 2)).toBe(1);
  });

  it('a hidden window asks for nothing', async () => {
    usePanels.setState({ awake: false });
    renderHook(() => useDeviceReadings('dev1'));
    await settle();
    expect(callBackend).not.toHaveBeenCalled();
  });

  it('writes a level the one way: a true minus, one decimal, a plus on a lift, −∞ for silence', () => {
    expect(dbText(-3.04)).toBe('−3.0 dB');
    expect(dbText(2.46, true)).toBe('+2.5 dB');
    expect(dbText(0, true)).toBe('0.0 dB');
    expect(dbText(-150)).toBe('−∞');
    expect(dbText(Number.NaN)).toBeNull();
    expect(dbText(null)).toBeNull();
  });
});

describe('⛔ LevelMeter: a detector against its threshold', () => {
  it('draws nothing until a level arrives', () => {
    const { container } = render(
      <LevelMeter levelDb={null} thresholdDb={-40} label="Detector" testId="m" />,
    );
    expect(container.firstChild).toBeNull();
  });

  it('draws the level, the threshold it opens at and the one it closes at, and the number', () => {
    render(
      <LevelMeter levelDb={-20} thresholdDb={-40} closeDb={-46} label="Detector" testId="m" />,
    );
    expect(screen.getByTestId('m-fill').getAttribute('data-share')).toBe('0.750');
    expect(screen.getByTestId('m-threshold').style.insetInlineStart).toBe('50%');
    expect(screen.getByTestId('m-close').style.insetInlineStart).toBe('42.5%');
    expect(screen.getByTestId('m-readout').textContent).toBe('−20.0 dB');
    expect(screen.getByRole('img', { name: 'Detector −20.0 dB' })).toBeTruthy();
  });
});

describe('⛔ BandMap: each band’s gain, live, from the 0 dB line', () => {
  const bands = [
    { label: 'Band 1', low: 20, high: 120, gainDb: -6 },
    { label: 'Band 2', low: 120, high: 2_000, gainDb: 3 },
    { label: 'Band 3', low: 2_000, high: 20_000, gainDb: null },
  ];

  it('draws a cut down and a lift up, and nothing for a band not yet measured', () => {
    const onChoose = vi.fn();
    render(
      <BandMap
        bands={bands}
        spectrum={null}
        chosen={1}
        onChoose={onChoose}
        label="Bands"
        testId="map"
      />,
    );
    const cut = screen.getByTestId('map-gain-0');
    const lift = screen.getByTestId('map-gain-1');
    expect(cut.getAttribute('data-way')).toBe('cut');
    expect(Number(cut.getAttribute('y'))).toBe(60);
    expect(lift.getAttribute('data-way')).toBe('lift');
    expect(Number(lift.getAttribute('y'))).toBeLessThan(60);
    expect(screen.queryByTestId('map-gain-2')).toBeNull();
    // ⚠ The crossovers are the CONTROLS: one between each pair of split bands.
    expect(screen.getAllByTestId('map-crossover')).toHaveLength(2);
    expect(screen.getByTestId('map-band-1').getAttribute('data-chosen')).toBe('true');
    expect(screen.queryByTestId('map-spectrum-out')).toBeNull();
    fireEvent.click(screen.getByTestId('map-band-2'));
    expect(onChoose).toHaveBeenCalledWith(2);
  });

  it('draws the live spectrum under the bands only when it has one', () => {
    const spectrum = {
      in: Array.from({ length: 61 }, () => -40),
      out: Array.from({ length: 61 }, () => -30),
    };
    render(<BandMap bands={bands} spectrum={spectrum} chosen={0} label="Bands" testId="map" />);
    expect(screen.getByTestId('map-spectrum-out').getAttribute('d')).not.toBe('');
    expect(screen.getByTestId('map-band-0').getAttribute('data-pressable')).toBe('false');
  });
});

describe('⛔ where the bands lie, from the controls', () => {
  /** A control reader over `values`, every other control at its fallback. */
  const reader =
    (values: Record<string, number>) =>
    (id: string, fallback: number): number =>
      values[id] ?? fallback;
  const name = (band: number) => `Band ${String(band + 1)}`;

  it('the Multiband’s split bands run between their crossovers, low to high', () => {
    const bands = multibandBands(
      reader({ bands: 3, crossover_1: 120, crossover_2: 800 }),
      [-2, 0, 1.5, 0, 0, 0],
      name,
    );
    expect(bands.map(({ low, high }) => [low, high])).toEqual([
      [20, 120],
      [120, 800],
      [800, 20_000],
    ]);
    expect(bands.map((band) => band.gainDb)).toEqual([-2, 0, 1.5]);
  });

  it('a floating band is a bell over its own width and leaves its corner to the bands around it', () => {
    const bands = multibandBands(
      reader({
        bands: 3,
        crossover_1: 120,
        crossover_2: 800,
        band2_floating: 1,
        band2_frequency: 3_000,
        band2_q: Math.SQRT2,
      }),
      null,
      name,
    );
    expect(bands[1]?.floating).toBe(true);
    expect(bands[1]?.low).toBeCloseTo(3_000 / Math.SQRT2, 0);
    expect(bands[1]?.high).toBeCloseTo(3_000 * Math.SQRT2, 0);
    // ⚠ The engine's rule: band 3's corner is the one just under it, crossover 2.
    expect([bands[0]?.high, bands[2]?.low]).toEqual([800, 800]);
    expect(bands.every((band) => band.gainDb === null)).toBe(true);
  });

  it('Up and Down is three split bands at its own corners, whatever the controls say', () => {
    const bands = multibandBands(
      reader({ mode: 1, bands: 6, crossover_1: 300, band1_floating: 1 }),
      null,
      name,
    );
    expect(bands.map(({ low, high }) => [low, high])).toEqual([
      [20, UP_AND_DOWN_CORNERS[0]],
      [UP_AND_DOWN_CORNERS[0], UP_AND_DOWN_CORNERS[1]],
      [UP_AND_DOWN_CORNERS[1], 20_000],
    ]);
    expect(bands.some((band) => band.floating === true)).toBe(false);
  });

  it('a band’s state is its selector’s word', () => {
    const bands = multibandBands(reader({ bands: 2, band2_state: 2 }), null, name);
    expect(bands.map((band) => band.state)).toEqual(['normal', 'solo']);
  });

  it('the Transient Shaper’s bands, each on or off by its own switch', () => {
    const bands = shaperBands(
      reader({ bands: 3, crossover_1: 150, crossover_2: 1_500, band2_active: 0 }),
      name,
    );
    expect(bands.map(({ low, high }) => [low, high])).toEqual([
      [20, 150],
      [150, 1_500],
      [1_500, 20_000],
    ]);
    expect(bands.map((band) => band.state)).toEqual(['normal', 'off', 'normal']);
  });

  it('a bell of Q √2 is an octave wide', () => {
    expect(octavesOf(Math.SQRT2)).toBeCloseTo(1, 6);
  });
});
