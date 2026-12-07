/**
 * ⛔⛔ **EVERY FACE, DRAWN LIVE** — TASK-414 (FR-122).
 *
 * Each face is mounted the way `DevicePanel` mounts it — with its device's id,
 * so it is shown to the engine — and fed one poll through `publishFaces`, the
 * path the frame loop drives. ⛔ Each asserts the picture moved with the
 * READING (a resting −4.25 dB needle becomes the 9 dB the engine measured),
 * never that something merely rendered; and reduced motion keeps the readings
 * while dropping what scrolls.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { Face } from '../../bindings/Face';
import type { PanelParam } from '../../bindings/PanelParam';
import type { FaceEntry, FaceReading } from '../../lib/faceBridge';
import { facesWanted, publishFaces, resetFaces } from '../../state/faces';
import { ltr } from '../controls/figure';

import { DeviceFace } from './DeviceFace';
import { columnsOf, loudestBand, spectrumPaths, tailOf } from './liveReadings';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

/** ⚠ Reduced motion, switched by each test. */
const motion = { reduced: false };
vi.mock('../../state/motion', () => ({
  useReducedMotion: () => motion.reduced,
  reducedMotion: () => motion.reduced,
}));

const DEVICE = '00112233-4455-6677-8899-aabbccddeeff';

const EQ: Face = { visual: 'eqCurve', width: 'wide', headline: 4 };
const COMPRESSOR: Face = { visual: 'gainReduction', width: 'normal', headline: 4 };
const SATURATOR: Face = { visual: 'transferCurve', width: 'normal', headline: 3 };
const DOUBLER: Face = { visual: 'stereoField', width: 'normal', headline: 4 };
const ANALYSER: Face = { visual: 'spectrum', width: 'wide', headline: 3 };
const DELAY: Face = { visual: 'scope', width: 'normal', headline: 4 };

function block(levelIn: number, levelOut: number, reductionDb = 0): FaceEntry {
  return { frames: 4_800, levelIn, levelOut, reductionDb };
}

function reading(overrides: Partial<FaceReading> = {}): FaceReading {
  return {
    device: DEVICE,
    cursor: 1,
    entries: [block(0.5, 0.25, 9)],
    bandsIn: null,
    bandsOut: null,
    scope: [],
    sampleRate: 48_000,
    tempo: 120,
    beatsPerBar: 4,
    beatUnit: 4,
    correlation: null,
    lost: 0,
    ...overrides,
  };
}

function poll(overrides: Partial<FaceReading> = {}, full = false): void {
  act(() => {
    publishFaces({ faces: [reading(overrides)], full }, performance.now(), motion.reduced);
  });
}

function threshold(value: number): PanelParam {
  return {
    id: 'threshold',
    name: 'Threshold',
    labelKey: 'threshold',
    unit: 'dB',
    min: -60,
    max: 0,
    default: -18,
    value,
    travel: 0.5,
    readout: `${value}`,
    readoutFine: `${value}`,
    detent: null,
    taper: 'linear',
    decimals: 1,
    choices: [],
    choiceKeys: [],
  };
}

beforeEach(() => {
  motion.reduced = false;
  vi.stubGlobal(
    'requestAnimationFrame',
    vi.fn(() => 1),
  );
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
});

afterEach(() => {
  resetFaces();
  vi.unstubAllGlobals();
});

describe('a face is shown while it is mounted, and only then', () => {
  it('asks the engine for what its picture needs, and lets go on unmount', () => {
    const { unmount } = render(
      <DeviceFace
        face={EQ}
        name="Wavelyne EQ"
        curve={[{ hz: 1_000, db: 3 }]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    expect(facesWanted()).toEqual([{ device: DEVICE, since: 0, needs: 1 }]);
    unmount();
    expect(facesWanted()).toEqual([]);
  });

  it('a face with no device, or one never live, shows nothing to the engine', () => {
    render(
      <DeviceFace
        face={{ visual: 'none', width: 'compact', headline: 3 }}
        name="Wavelyne Arpeggiator"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    render(
      <DeviceFace
        face={EQ}
        name="Wavelyne EQ"
        curve={[{ hz: 1_000, db: 3 }]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
      />,
    );
    expect(facesWanted()).toEqual([]);
  });
});

describe('⛔ every face, live', () => {
  it('an EQ draws its curve over the sound it is shaping', () => {
    render(
      <DeviceFace
        face={EQ}
        name="Wavelyne EQ"
        curve={[
          { hz: 100, db: 0 },
          { hz: 1_000, db: 9 },
        ]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    expect(screen.queryByTestId('curve-spectrum')).toBeNull();
    const bands = Array.from({ length: 61 }, (_, band) => (band === 34 ? -11 : -90));
    poll({ bandsIn: bands.map((db) => db - 9), bandsOut: bands });
    const out = screen.getByTestId('curve-spectrum-out').getAttribute('d') ?? '';
    // ⛔ TASK-679I: the display's pen, a smooth curve through every band: 60 segments for 61.
    expect(out.match(/ C/g) ?? []).toHaveLength(61 - 1);
    expect(screen.getByTestId('curve-spectrum-in').getAttribute('d')).not.toBe('');
    expect(screen.getByTestId('curve-spectrum-range').textContent).toBe('Spectrum 0 to -96 dBFS');
  });

  it('⛔ a compressor’s needle reads what the engine measured, not its resting value', () => {
    render(
      <DeviceFace
        face={COMPRESSOR}
        name="Wavelyne Compressor"
        curve={[]}
        reductionDb={-4.25}
        correlation={null}
        transfer={[]}
        device={DEVICE}
        levels={[
          { inputDb: -60, outputDb: -60 },
          { inputDb: -30, outputDb: -30 },
          { inputDb: 0, outputDb: -22.5 },
        ]}
        params={[threshold(-30)]}
      />,
    );
    // At rest: the resting value and the measured curve, no dot, no trace.
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('4.3 dB');
    expect(screen.getByTestId('face-level-curve')).not.toBeNull();
    expect(screen.queryByTestId('face-level-dot')).toBeNull();
    expect(screen.queryByTestId('face-gain-trace')).toBeNull();
    poll({ entries: [block(0.5, 0.18, 6), block(0.5, 0.17, 9)] });
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('9.0 dB');
    // ⛔ The dot rides the curve where −6 dBFS in met −15.4 dBFS out.
    const dot = screen.getByTestId('face-level-dot');
    expect(Number(dot.getAttribute('cx'))).toBeCloseTo(((-6.02 + 60) / 60) * 100, 0);
    expect(screen.getByTestId('face-gain-trace')).not.toBeNull();
    expect(screen.getByTestId('face-trace-gain').getAttribute('d')).not.toBe('');
    // ⛔ The threshold, against the level it is compared to.
    expect(screen.getByTestId('face-threshold')).not.toBeNull();
  });

  it('a gate or a ducker that reports at rest no reduction draws the engine’s', () => {
    render(
      <DeviceFace
        face={COMPRESSOR}
        name="Wavelyne Ducker"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    expect(screen.queryByTestId('face-dynamics')).toBeNull();
    poll({ entries: [block(0.5, 0.125, 12)] });
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('12.0 dB');
  });

  it('⛔ a closed gate’s number says what it took, past the needle’s reach (425.2, F2R2)', () => {
    // ⚠ A gate reports no reduction, so the engine reads its level gap — 40 dB
    // here, far past the 24 dB the needle reaches. The BAR stops at its reach;
    // the NUMBER is the measurement (§ 9: *"4.2 dB"*, not a rectangle), and a
    // number held to the bar's reach would say 24 dB of a gate taking 40.
    render(
      <DeviceFace
        face={COMPRESSOR}
        name="Gate"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    poll({ entries: [block(0.5, 0.005, 40)] });
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('40.0 dB');
    expect(parseFloat(screen.getByTestId('face-reduction-fill').style.height)).toBe(100);
  });

  it('⛔ a de-esser draws its band over the sound, and what it takes', () => {
    const frequency: PanelParam = { ...threshold(7_000), id: 'frequency', value: 7_000 };
    const width: PanelParam = { ...threshold(2), id: 'width', value: 2 };
    render(
      <DeviceFace
        face={COMPRESSOR}
        name="Wavelyne De-Esser"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
        params={[threshold(-24), frequency, width]}
      />,
    );
    // ⛔ It asks for the spectrum its band is drawn over.
    expect(facesWanted()[0]?.needs).toBe(1);
    const hiss = Array.from({ length: 61 }, (_, band) => (band >= 48 ? -12 : -60));
    poll({ bandsIn: hiss, bandsOut: hiss.map((db) => (db > -20 ? db - 8 : db)) });
    const band = screen.getByTestId('face-band');
    // 7 kHz, an octave either side: 3.5 to 14 kHz on the 20 Hz – 20 kHz axis.
    const x = (hz: number) => (Math.log(hz / 20) / Math.log(1000)) * 240;
    expect(Number(band.getAttribute('x'))).toBeCloseTo(x(3_500), 0);
    expect(Number(band.getAttribute('width'))).toBeCloseTo(x(14_000) - x(3_500), 0);
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('9.0 dB');
  });

  it('⛔ with reduced motion the reading updates and nothing scrolls', () => {
    motion.reduced = true;
    render(
      <DeviceFace
        face={COMPRESSOR}
        name="Wavelyne Compressor"
        curve={[]}
        reductionDb={0}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    poll({ entries: [block(0.5, 0.2, 7.5)] });
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('7.5 dB');
    expect(screen.queryByTestId('face-gain-trace')).toBeNull();
  });

  it('a saturator’s sound rides its transfer curve', () => {
    render(
      <DeviceFace
        face={SATURATOR}
        name="Wavelyne Tube Saturator"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[
          { input: -1, output: -0.8 },
          { input: 0, output: 0 },
          { input: 1, output: 0.8 },
        ]}
        device={DEVICE}
      />,
    );
    expect(screen.queryByTestId('face-transfer-dot')).toBeNull();
    poll({ entries: [block(0.5, 0.45)] });
    const dot = screen.getByTestId('face-transfer-dot');
    expect(Number(dot.getAttribute('cx'))).toBeCloseTo(75, 1);
    expect(Number(dot.getAttribute('cy'))).toBeCloseTo(100 - 72.5, 1);
    // ⚠ Nothing going in, no dot.
    poll({ entries: [block(0, 0)] });
    expect(screen.queryByTestId('face-transfer-dot')).toBeNull();
  });

  it('⛔ the doubler’s field and correlation are the engine’s, not its resting 0', () => {
    render(
      <DeviceFace
        face={DOUBLER}
        name="Wavelyne Doubler"
        curve={[]}
        reductionDb={null}
        correlation={0}
        transfer={[]}
        device={DEVICE}
      />,
    );
    expect(facesWanted()[0]?.needs).toBe(2);
    expect(screen.getByTestId('face-stereo-readout').textContent).toBe('0.00');
    poll({
      correlation: 0.62,
      scope: [
        [0.5, 0.1],
        [-0.4, -0.2],
      ],
    });
    expect(screen.getByTestId('face-stereo-readout').textContent).toBe('0.62');
    const points = screen.getByTestId('face-vector-points').getAttribute('d') ?? '';
    expect(points.match(/M/g)).toHaveLength(2);
  });

  it('an analyser draws nothing until it has heard something, then its spectrum', () => {
    const { container } = render(
      <DeviceFace
        face={ANALYSER}
        name="Wavelyne Noise Reduction"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    expect(container.firstChild).toBeNull();
    const bands = Array.from({ length: 61 }, (_, band) => (band === 34 ? -20 : -80));
    poll({ bandsIn: bands, bandsOut: bands });
    // ⛔ Each figure isolated left to right (`figure.ts`), so Arabic reads −20 as −20.
    expect(screen.getByTestId('face-spectrum-readout').textContent).toBe(
      `Loudest at ${ltr(1000)} Hz: ${ltr('-20.0')} dBFS`,
    );
  });

  it('⛔ a delay draws its level over the bar, and a reverb’s tail its measured fall', () => {
    render(
      <DeviceFace
        face={DELAY}
        name="Wavelyne Reverb"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    expect(screen.queryByTestId('face-scope')).toBeNull();
    // Half a second of a hit, then a tail falling 30 dB a second.
    const tail = Array.from({ length: 20 }, (_, at) => block(0, 10 ** ((-6 - 3 * at) / 20)));
    poll({ entries: [block(0.8, 0.5), ...tail] });
    expect(screen.getByTestId('face-scope-plot')).not.toBeNull();
    expect(screen.getAllByTestId('face-scope-out')).toHaveLength(1);
    expect(screen.getByTestId('face-scope-readout').textContent).toBe(
      `Tail falls ${ltr('30.0')} dB/s · RT60 ${ltr('2.0')} s`,
    );
  });

  it('⛔ with reduced motion the bar is still: the two levels and the number', () => {
    motion.reduced = true;
    render(
      <DeviceFace
        face={DELAY}
        name="Wavelyne Delay"
        curve={[]}
        reductionDb={null}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    poll({ entries: [block(0.5, 0.25)] });
    expect(screen.queryByTestId('face-scope-plot')).toBeNull();
    expect(screen.getByTestId('face-scope-still')).not.toBeNull();
    expect(screen.getByTestId('face-scope-readout').textContent).toBe(
      `In ${ltr('-6.0')} · Out ${ltr('-12.0')} dBFS`,
    );
  });

  it('a face the engine had no room for says so under its resting picture', () => {
    render(
      <DeviceFace
        face={COMPRESSOR}
        name="Wavelyne Compressor"
        curve={[]}
        reductionDb={-2}
        correlation={null}
        transfer={[]}
        device={DEVICE}
      />,
    );
    act(() => {
      publishFaces({ faces: [], full: true }, 0, false);
    });
    expect(screen.getByTestId('face-full')).not.toBeNull();
    expect(screen.getByTestId('face-reduction-readout').textContent).toBe('2.0 dB');
  });
});

describe('the readings behind the pictures', () => {
  it('a trace keeps the loudest of every block a column covers', () => {
    const columns = columnsOf(
      [block(0.1, 0.1, 1), block(0.2, 0.1, 5), block(0.1, 0.1, 2)],
      48_000,
      0.3,
      3,
    );
    // Three blocks of 0.1 s each, one a column, newest last.
    expect(columns.map((column) => column?.reductionDb)).toEqual([1, 5, 2]);
    const squeezed = columnsOf([block(0.1, 0.1, 1), block(0.2, 0.1, 5)], 48_000, 0.3, 1);
    expect(squeezed[0]?.reductionDb).toBe(5);
  });

  it('⛔ a NaN reading never reaches a path, nor names the loudest band (425.2, F2R3)', () => {
    // ⚠ Chrome refuses a path with `NaN` in it — the picture vanishes and the
    // console logs an error — and the engine sends what the device put out.
    const bands = Array.from({ length: 61 }, (_, band) => (band === 34 ? -20 : -80));
    const broken = bands.map((db, band) => (band === 0 || band === 10 ? Number.NaN : db));
    const paths = spectrumPaths(broken, 240, 80);
    expect(paths.line).not.toMatch(/NaN/);
    expect(paths.area).not.toMatch(/NaN/);
    expect(loudestBand(broken)?.db).toBe(-20);
    expect(loudestBand([Number.NaN, Number.NaN])).toBeNull();
  });

  it('⛔ a vectorscope draws the points it has, and none that are NaN (425.2, F2R3)', () => {
    render(
      <DeviceFace
        face={DOUBLER}
        name="Wavelyne Doubler"
        curve={[]}
        reductionDb={null}
        correlation={0}
        transfer={[]}
        device={DEVICE}
      />,
    );
    poll({
      scope: [
        [0.5, 0.1],
        [Number.NaN, Number.NaN],
        [-0.4, -0.2],
      ],
    });
    const points = screen.getByTestId('face-vector-points').getAttribute('d') ?? '';
    expect(points).not.toMatch(/NaN/);
    expect(points.match(/M/g)).toHaveLength(2);
  });

  it('a tail is read only when there is one to fit', () => {
    expect(tailOf([block(0.5, 0.5)], 48_000)).toBeNull();
    // ⚠ Something still going in: not a tail.
    const fed = Array.from({ length: 20 }, (_, at) => block(0.5, 10 ** ((-6 - 3 * at) / 20)));
    expect(tailOf(fed, 48_000)).toBeNull();
    const fell = Array.from({ length: 20 }, (_, at) => block(0, 10 ** ((-6 - 3 * at) / 20)));
    expect(tailOf(fell, 48_000)?.rate).toBeCloseTo(30, 3);
  });
});
