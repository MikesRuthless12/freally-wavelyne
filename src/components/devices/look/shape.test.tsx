/**
 * ⛔⛔ **EVERY STOCK DEVICE DRAWS ITS PICTURE** — TASK-679C and TASK-990 to 992 (the owner,
 * 2026-11-16: *"now can you have the rest of my stock plugins look that good? and can you create
 * the face and UI cards of all of them"*).
 *
 * The one rule (`pictureRule.ts`) held to the engine's own roster (`roster.json`, written by
 * `wavelyne_app::lookview`'s test from the registry); the three pictures of what a device DOES
 * (`ShapePictures.tsx`: a curve over frequency, a transfer, its levels) drawn from the engine's
 * measurements (`look.fixture.json`) and nothing without them; any effect's answer to a hit
 * (`DevicePicture.tsx`); and a card of each kind asking the engine for exactly its own picture.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { DeviceCard } from '../../../bindings/DeviceCard';
import type { DeviceShapeView } from '../../../bindings/DeviceShapeView';
import type { Face } from '../../../bindings/Face';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { TimeView } from '../../../bindings/TimeView';
import type { Visual } from '../../../bindings/Visual';
import { callBackend } from '../../../lib/backend';
import { PLUGIN_DRAG_GROUP } from '../../../lib/pointerDrag';
import { resetFaces } from '../../../state/faces';
import { usePanels } from '../../../state/panels';
import { resetPluginsForTest, useRack } from '../../../state/plugins';
import { stripComments } from '../../../styles/tokens.parse';
import { DeviceCardView } from '../DeviceCard';

import { HitPicture } from './DevicePicture';
import fixture from './look.fixture.json';
import { forgetLibraries } from './parts';
import { cardIsPictured, pictureAsked } from './pictureRule';
import { forgetPresetRefusals } from './presetMark';
import {
  CURVE_FLOOR_DB,
  HZ_FROM,
  HZ_TO,
  areaBetween,
  areaTo,
  curvePeak,
  curvePoints,
  curveScale,
  hzScale,
  hzText,
  levelDrop,
  levelPoints,
  levelScales,
  lineAt,
  lineThrough,
  signedText,
  transferDeparture,
  transferPoints,
  transferReach,
  transferScales,
} from './shapeGeometry';
import { ShapePicture } from './ShapePictures';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

const TRACK = 'track-1';

/** The engine's own measurements of a device at its defaults (`look.fixture.json`). */
const SHAPES = fixture.shape as unknown as Readonly<Record<string, DeviceShapeView>>;
const HITS = fixture.hit as unknown as Readonly<Record<string, TimeView>>;

function shapeOf(type: string): DeviceShapeView {
  const shape = SHAPES[type];
  if (shape === undefined) throw new Error(`the fixture holds no shape for ${type}`);
  return shape;
}

function hitOf(type: string): TimeView {
  const hit = HITS[type];
  if (hit === undefined) throw new Error(`the fixture holds no hit for ${type}`);
  return hit;
}

/** One device of the engine's roster, as the page's tests meet it. */
interface RosterDevice {
  readonly name: string;
  readonly domain: string;
  readonly face: Face;
  readonly built: boolean;
  /** What its card draws at its defaults: `note`, `shape`, `time` or `none` — the engine's word. */
  readonly picture: string;
  readonly params: readonly PanelParam[];
}

const ROSTER = JSON.parse(readFileSync(join(__dirname, 'roster.json'), 'utf8')) as {
  readonly order: readonly string[];
  readonly devices: Readonly<Record<string, RosterDevice>>;
};

/** ⚠ What the engine answers each command with, per test. */
let answers: Record<string, unknown>;

beforeEach(() => {
  answers = {};
  usePanels.setState({ awake: true });
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(answers[command] as never),
  );
  forgetLibraries();
  forgetPresetRefusals();
  resetPluginsForTest();
  useRack.setState({ panel: undefined, panelFor: undefined });
});

afterEach(() => {
  vi.clearAllMocks();
  resetFaces();
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 12; turn += 1) await Promise.resolve();
  });
}

/** The numbers of a path's commands, in order. */
const figures = (d: string) => (d.match(/-?\d+(?:\.\d+)?/g) ?? []).map(Number);

describe('⛔ one rule for which picture a stock device draws', () => {
  it('an instrument its note, an effect its declared shape or its hit, a note device none', () => {
    expect(pictureAsked('sampler', 'instrument', 'none')).toBe('note');
    // ⚠ An instrument draws its note whatever it declares: its envelopes are its editor's.
    expect(pictureAsked('modelled_synth', 'instrument', 'envelope')).toBe('note');
    expect(pictureAsked('eq', 'audio', 'eqCurve')).toBe('shape');
    expect(pictureAsked('drive', 'audio', 'transferCurve')).toBe('shape');
    expect(pictureAsked('compressor', 'audio', 'gainReduction')).toBe('shape');
    for (const live of ['scope', 'stereoField', 'spectrum', 'none', 'envelope'] as const) {
      expect(pictureAsked('chorus', 'audio', live)).toBe('time');
    }
    expect(pictureAsked('arpeggiator', 'note', 'none')).toBe('none');
    // ⚠ A hosted plugin has no type of ours: its picture is its vendor's window.
    expect(pictureAsked(undefined, 'audio', 'eqCurve')).toBe('none');
    expect(cardIsPictured('eq', 'audio', 'eqCurve')).toBe(true);
    expect(cardIsPictured('scale', 'note', 'none')).toBe(false);
  });

  it('⛔ agrees with the engine about every device on the roster', () => {
    // ▶ `picture` is the engine's word for what each device's card draws at its defaults
    // (`lookview::tests::picture_of`). The page asks first for what the rule says; where the
    // engine says a declared shape has nothing to draw, the page asks for the device's hit.
    expect(ROSTER.order.length).toBeGreaterThan(80);
    const counts: Record<string, number> = {};
    for (const type of ROSTER.order) {
      const device = ROSTER.devices[type];
      if (device === undefined) throw new Error(`${type} is in the order and not in the roster`);
      const asked = pictureAsked(type, device.domain, device.face.visual);
      counts[device.picture] = (counts[device.picture] ?? 0) + 1;
      switch (device.picture) {
        case 'note':
        case 'none':
          expect(asked, type).toBe(device.picture);
          break;
        case 'shape':
          expect(asked, type).toBe('shape');
          break;
        case 'time':
          // ⚠ Asked for its hit at once, or after its declared shape answered with nothing.
          expect(['time', 'shape'], type).toContain(asked);
          break;
        default:
          throw new Error(`${type}: the roster names a picture the page does not know`);
      }
      // ⛔ No stock instrument or audio effect this build makes is left without a picture.
      if (device.domain !== 'note' && device.built) {
        expect(cardIsPictured(type, device.domain, device.face.visual), type).toBe(true);
        expect(device.picture, type).not.toBe('none');
      }
    }
    // ⚠ Every branch of the rule is in use on the real roster.
    for (const kind of ['note', 'shape', 'time', 'none']) {
      expect(counts[kind] ?? 0, kind).toBeGreaterThan(5);
    }
  });
});

describe('⛔ the shapes’ geometry says only what the engine measured', () => {
  it('the frequency scale is logarithmic, 20 Hz to 20 kHz, its marks named and clear', () => {
    const scale = hzScale(750);
    expect(scale.at(HZ_FROM)).toBeCloseTo(0, 6);
    expect(scale.at(HZ_TO)).toBeCloseTo(750, 6);
    // ⛔ A decade is a third of it, wherever it starts.
    expect(scale.at(200) - scale.at(20)).toBeCloseTo(250, 6);
    expect(scale.at(20_000) - scale.at(2_000)).toBeCloseTo(250, 6);
    // ⚠ A frequency outside what is drawn is held to the plot's edge, never off it.
    expect(scale.at(1)).toBe(0);
    expect(scale.at(96_000)).toBeCloseTo(750, 6);
    expect(scale.marks.map((mark) => mark.value)).toEqual([
      20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000,
    ]);
    const named = scale.marks.filter((mark) => mark.labelled);
    expect(named.length).toBeGreaterThan(6);
    for (let at = 1; at < named.length; at += 1) {
      expect((named[at]?.x ?? 0) - (named[at - 1]?.x ?? 0)).toBeGreaterThanOrEqual(56);
    }
    // ⚠ A narrow plot keeps fewer words, never words that touch.
    const narrow = hzScale(236).marks.filter((mark) => mark.labelled);
    expect(narrow.length).toBeLessThan(named.length);
    expect(hzText(50)).toBe('50 Hz');
    expect(hzText(2_000)).toBe('2 kHz');
    expect(hzText(1_250)).toBe('1.3 kHz');
    expect(hzText(Number.NaN)).toBe('—');
    expect(signedText(6)).toBe('+6');
    expect(signedText(-12)).toBe('−12');
    expect(signedText(0)).toBe('0');
    expect(signedText(-0.04, 1)).toBe('0');
  });

  it('⛔ a curve’s decibel scale comes from the curve, and 0 dB is always on it', () => {
    const flat = curveScale(
      [
        { hz: 20, db: 0 },
        { hz: 20_000, db: 0 },
      ],
      116,
      10,
    );
    // ⚠ A flat curve still has room above and below its line.
    expect([flat.top, flat.foot]).toEqual([6, -12]);
    expect(flat.rows.some((row) => row.zero && row.value === 0)).toBe(true);
    expect(flat.y(6)).toBeCloseTo(10, 6);
    expect(flat.y(-12)).toBeCloseTo(116, 6);

    const boost = curveScale([{ hz: 1_000, db: 14.2 }], 116);
    expect(boost.top).toBe(18);
    // ⛔ A curve never lies ON the scale's last row, where the plot's edge and the ruler hide
    // it (a flat −12 dB answer was drawn as light with no line): the scale keeps room past it.
    const onARow = curveScale(
      [
        { hz: 20, db: -12 },
        { hz: 20_000, db: -12 },
      ],
      116,
      10,
    );
    expect(onARow.foot).toBe(-18);
    expect(onARow.y(-12)).toBeLessThan(116 - 10);
    const atTheTop = curveScale([{ hz: 1_000, db: 6 }], 116, 10);
    expect(atTheTop.top).toBe(12);
    expect(atTheTop.y(6)).toBeGreaterThan(10 + 10);
    // ⛔ A filter's skirt past the floor is the plot's foot, not a scale stretched until the
    // pass band is a hairline at the top.
    const skirt = curveScale([{ hz: 12_000, db: -96 }], 116);
    expect(skirt.foot).toBe(CURVE_FLOOR_DB);
    expect(skirt.y(-96)).toBeCloseTo(116, 6);
    expect(skirt.rows.length).toBeLessThanOrEqual(6);
    for (const scale of [flat, boost, skirt]) {
      expect(scale.rows.filter((row) => row.zero)).toHaveLength(1);
      // Rows are in order, top to foot, each a whole step.
      for (let at = 1; at < scale.rows.length; at += 1) {
        expect(scale.rows[at]?.y ?? 0).toBeGreaterThan(scale.rows[at - 1]?.y ?? 0);
      }
    }
    // ⚠ The engine's own cabinet: it boosts and cuts, so its scale reaches both ways.
    const cabinet = curveScale(shapeOf('cabinet').curve, 116, 10);
    expect(cabinet.top).toBeGreaterThanOrEqual(6);
    expect(cabinet.foot).toBeLessThanOrEqual(-36);
  });

  it('⛔ the curve’s line lands on every measured point and never overshoots between two', () => {
    const view = shapeOf('cabinet');
    const hz = hzScale(750);
    const scale = curveScale(view.curve, 116, 10);
    const points = curvePoints(view.curve, hz.at, scale.y);
    expect(points).toHaveLength(view.curve.length);
    const segments = lineThrough(points)
      .replace(/^M[^C]*/, '')
      .split('C')
      .filter((part) => part.trim() !== '')
      .map(figures);
    expect(segments).toHaveLength(points.length - 1);
    segments.forEach((segment, at) => {
      const from = points[at] as { x: number; y: number };
      const to = points[at + 1] as { x: number; y: number };
      const [, c1y, , c2y, endX, endY] = segment as [
        number,
        number,
        number,
        number,
        number,
        number,
      ];
      expect(endX).toBeCloseTo(to.x, 1);
      expect(endY).toBeCloseTo(to.y, 1);
      for (const y of [c1y, c2y]) {
        expect(y).toBeGreaterThanOrEqual(Math.min(from.y, to.y) - 0.06);
        expect(y).toBeLessThanOrEqual(Math.max(from.y, to.y) + 0.06);
      }
    });
    // ⛔ The light is closed to the level it is given: from it, along the line, back to it.
    const area = areaTo(points, scale.y(0));
    const zero = scale.y(0).toFixed(1);
    expect(area.startsWith(`M${(points[0]?.x ?? 0).toFixed(1)} ${zero} `)).toBe(true);
    expect(area.endsWith(`${zero} Z`)).toBe(true);
    // ⚠ Nothing measured, nothing drawn.
    expect(lineThrough([])).toBe('');
    expect(areaTo([{ x: 1, y: 1 }], 0)).toBe('');
    expect(curvePoints([{ hz: Number.NaN, db: 0 }], hz.at, scale.y)).toEqual([]);
    // ⚠ A point outside what a producer hears is not drawn at the plot's edge as if it were there.
    expect(curvePoints([{ hz: 5, db: 3 }], hz.at, scale.y)).toEqual([]);
  });

  it('⛔ a curve’s peak is its highest point: how much, and where', () => {
    const peak = curvePeak(shapeOf('cabinet').curve);
    expect(peak).not.toBeNull();
    // ⛔ The cabinet's presence lift, never its roll-off: a peak is where a response is HIGHEST
    // (the first photographs named an amp's 20 kHz roll-off its peak).
    expect(peak?.db ?? 0).toBeGreaterThan(3);
    expect(peak?.hz ?? 0).toBeGreaterThan(1_000);
    expect(peak?.hz ?? 0).toBeLessThan(10_000);
    // ⚠ A cut-only curve's peak is its pass band, at or under 0 dB.
    const filter = curvePeak(shapeOf('filter').curve);
    expect(filter?.db ?? 1).toBeLessThanOrEqual(0.5);
    expect(filter?.db ?? -99).toBeGreaterThan(-3);
    expect(
      curvePeak([
        { hz: 100, db: 0 },
        { hz: 1_000, db: 0.01 },
      ]),
    ).toBeNull();
    expect(
      curvePeak([
        { hz: 100, db: -2 },
        { hz: 3_000, db: 6 },
      ]),
    ).toEqual({ db: 6, hz: 3_000 });
  });

  it('⛔ a transfer is never cropped and never magnified past full scale', () => {
    expect(transferReach([{ input: 0.2, output: 0.1 }])).toEqual({ input: 1, output: 1 });
    // ⛔ Each scale its own reach: a device that adds gain is not cropped upwards, and its curve
    // still spans the plot across (it was squeezed into the middle third).
    expect(transferReach([{ input: 1, output: 1.8 }])).toEqual({ input: 1, output: 1.8 });
    const louder = transferScales(
      [
        { input: -1, output: -1.8 },
        { input: 1, output: 1.8 },
      ],
      750,
      116,
      10,
    );
    expect(louder.x(-1)).toBeCloseTo(0, 6);
    expect(louder.x(1)).toBeCloseTo(750, 6);
    expect(louder.out.y(1.8)).toBeCloseTo(10, 6);
    expect(louder.out.y(-1.8)).toBeCloseTo(116, 6);
    const view = shapeOf('drive');
    const scales = transferScales(view.transfer, 750, 116, 10);
    expect(scales.reach).toBe(1);
    expect(scales.x(-1)).toBeCloseTo(0, 6);
    expect(scales.x(1)).toBeCloseTo(750, 6);
    // ⚠ Nothing out at the plot's middle, full scale at its top and foot.
    expect(scales.out.y(0)).toBeCloseTo((10 + 116) / 2, 6);
    expect(scales.out.y(1)).toBeCloseTo(10, 6);
    expect(scales.out.y(-1)).toBeCloseTo(116, 6);
    const points = transferPoints(view.transfer, scales.x, scales.out.y);
    expect(points).toHaveLength(view.transfer.length);
    // ⛔ How far it leaves the line of no change is a figure, from the measurement.
    const departure = transferDeparture(view.transfer);
    expect(departure).toBeGreaterThan(0.3);
    expect(departure).toBeLessThan(1);
    expect(transferDeparture([{ input: 0.5, output: 0.5 }])).toBe(0);
    expect(scales.marks.filter((mark) => mark.labelled).length).toBeGreaterThan(2);
  });

  it('⛔ a level curve is drawn on one scale both ways, so no change is its diagonal', () => {
    const view = shapeOf('compressor');
    const [width, height, pad] = [750, 116, 10];
    const scales = levelScales(view.levels, width, height, pad);
    expect([scales.from, scales.to]).toEqual([-60, 0]);
    for (const level of [-60, -45, -20, 0]) {
      const across = scales.x(level) / width;
      const up = 1 - (scales.out.y(level) - pad) / (height - pad);
      expect(across).toBeCloseTo(up, 9);
    }
    const points = levelPoints(view.levels, scales.x, scales.out.y);
    expect(points).toHaveLength(view.levels.length);
    // ⛔ What it takes off at the most, from the measurement: the engine's compressor at its
    // defaults takes 13 dB off a tone at 0 dBFS.
    const drop = levelDrop(view.levels);
    expect(drop?.atDb).toBe(0);
    expect(drop?.db ?? 0).toBeGreaterThan(10);
    expect(drop?.db ?? 0).toBeLessThan(16);
    // ⛔ The wedge that is lit is closed along the line of no change: it starts and ends ON it,
    // so where the device changes nothing (its quiet tones) the wedge has no height.
    const unity = lineAt(
      { x: scales.x(scales.from), y: scales.out.y(scales.from) },
      { x: scales.x(scales.to), y: scales.out.y(scales.to) },
    );
    expect(unity(scales.x(-30))).toBeCloseTo(scales.out.y(-30), 9);
    const wedge = areaBetween(points, unity);
    const first = points[0] as { x: number; y: number };
    const last = points[points.length - 1] as { x: number; y: number };
    expect(wedge.startsWith(`M${first.x.toFixed(1)} ${unity(first.x).toFixed(1)} `)).toBe(true);
    expect(wedge.endsWith(`L${last.x.toFixed(1)} ${unity(last.x).toFixed(1)} Z`)).toBe(true);
    // ⚠ Quiet tones pass unchanged: the curve starts on the line. Loud ones do not: it ends under.
    expect(first.y).toBeCloseTo(unity(first.x), 1);
    expect(last.y).toBeGreaterThan(unity(last.x) + 5);
    expect(areaBetween([], unity)).toBe('');
    // ⚠ A device that takes nothing off has no figure, rather than a nought.
    expect(levelDrop([{ inputDb: -20, outputDb: -20 }])).toBeNull();
    // ⚠ One that adds gain is not cropped: the scale's top is the loudest level out.
    const louder = levelScales([{ inputDb: 0, outputDb: 7 }], width, height);
    expect(louder.to).toBe(12);
  });
});

describe('⛔ the picture a device declares, on the look’s display', () => {
  /** A plot's filled shapes each name an ink that same plot defines. */
  function inksAreOwn(testId: string) {
    const plot = screen.getByTestId(`${testId}-plot`);
    const fills = [...plot.querySelectorAll('.wavelyne-look-band-fill')];
    expect(fills.length).toBeGreaterThan(0);
    for (const fill of fills) {
      const named = /^url\(#(.+)\)$/.exec(fill.getAttribute('fill') ?? '')?.[1];
      expect(named, `${testId}: a fill with no ink`).toBeDefined();
      const ink = plot.querySelector(`[id="${String(named)}"]`);
      expect(ink?.tagName.toLowerCase()).toBe('lineargradient');
      expect(ink?.querySelectorAll('stop.wavelyne-look-fade')).toHaveLength(3);
    }
    return plot;
  }

  it('a curve, large: the light from 0 dB, the lit line, the grid, the ruler, its figures', () => {
    render(
      <ShapePicture
        view={shapeOf('cabinet')}
        declared="eqCurve"
        family="colour"
        size="face"
        testId="shape"
      />,
    );
    const picture = screen.getByTestId('shape');
    expect(picture).toHaveAttribute('data-family', 'colour');
    expect(picture).toHaveAttribute('data-size', 'face');
    expect(picture.getAttribute('aria-label')).toContain('20 Hz');
    expect(picture.textContent).toContain('Frequency response');
    const plot = inksAreOwn('shape');
    const curve = screen.getByTestId('shape-curve');
    expect(curve.querySelectorAll('path')).toHaveLength(2);
    expect(curve.querySelector('.wavelyne-look-band-line')?.getAttribute('d')).toMatch(/^M[\d.]+/);
    // ⛔ The grid is calibrated: a row a step with its figure, 0 dB among them, and a time…
    // a frequency line up from each mark the ruler names.
    const rows = screen.getByTestId('look-rows');
    expect(rows.querySelectorAll('line').length).toBeGreaterThan(2);
    expect([...rows.querySelectorAll('text')].map((text) => text.textContent)).toContain('0');
    expect(rows.querySelectorAll('line[data-zero="true"]')).toHaveLength(1);
    const ruler = screen.getByTestId('look-ruler');
    const words = [...ruler.querySelectorAll('text')].map((text) => text.textContent);
    expect(words).toContain('20 Hz');
    expect(words).toContain('1 kHz');
    expect(words).toContain('20 kHz');
    expect(screen.getByTestId('look-uprights').querySelectorAll('line').length).toBeGreaterThan(4);
    // ⛔ Its figures are the measurement's: its highest point, and where.
    expect(screen.getByTestId('shape-peak').textContent).toMatch(/^\+\d+\.\d dB$/);
    expect(screen.getByTestId('shape-at').textContent).toMatch(/Hz$/);
    expect(plot.querySelector('.wavelyne-look-unity')).toBeNull();
  });

  it('a curve, small: the shape alone, no grid, no ruler and no figure', () => {
    render(
      <ShapePicture
        view={shapeOf('filter')}
        declared="eqCurve"
        family="tone"
        size="card"
        testId="shape"
      />,
    );
    inksAreOwn('shape');
    expect(screen.queryByTestId('look-rows')).toBeNull();
    expect(screen.queryByTestId('look-ruler')).toBeNull();
    expect(screen.queryByTestId('look-uprights')).toBeNull();
    // ⚠ The line of no change is still there to read the shape against.
    expect(screen.getByTestId('shape-zero')).toBeInTheDocument();
    // ⛔ And no corner figure: a curve fills its plot from edge to edge, and a figure stood on
    // it (the first photographs: "−38.3 dB" struck through by the amp's own line).
    expect(screen.getByTestId('shape').querySelector('.wavelyne-look-span-text')).toBeNull();
  });

  it('⛔ a transfer is drawn against the line of no change, and says how far it leaves it', () => {
    render(
      <ShapePicture
        view={shapeOf('drive')}
        declared="transferCurve"
        family="colour"
        size="face"
        testId="shape"
      />,
    );
    inksAreOwn('shape');
    const unity = screen.getByTestId('shape-unity');
    // ⛔ The diagonal: from the plot's foot at its start to its top at its end.
    expect(Number(unity.getAttribute('x1'))).toBeLessThan(Number(unity.getAttribute('x2')));
    expect(Number(unity.getAttribute('y1'))).toBeGreaterThan(Number(unity.getAttribute('y2')));
    // ⛔ Three parts: the wave's own mass (soft), the light of what the device bends (between
    // its line and the line of no change), and its lit line over both.
    const transfer = screen.getByTestId('shape-transfer');
    expect(transfer.querySelectorAll('path')).toHaveLength(3);
    expect(transfer.querySelector('[data-part="mass"]')?.getAttribute('fill')).toMatch(/-sway\)$/);
    expect(transfer.querySelector('[data-part="change"]')?.getAttribute('fill')).toMatch(
      /-swing\)$/,
    );
    expect(screen.getByTestId('shape-change').textContent).toMatch(/^\d+ %$/);
    expect(screen.getByTestId('shape').textContent).toContain('Transfer curve');
    // The two scales are named: what goes in across, what comes out up.
    const zones = [...screen.getByTestId('shape').querySelectorAll('.wavelyne-look-zone-text')];
    expect(zones.map((zone) => zone.textContent)).toEqual(['Out', 'In']);
  });

  it('⛔ a level curve is drawn against the line of no change, and says what it takes off', () => {
    render(
      <ShapePicture
        view={shapeOf('compressor')}
        declared="gainReduction"
        family="dynamics"
        size="face"
        testId="shape"
      />,
    );
    inksAreOwn('shape');
    expect(screen.getByTestId('shape-unity')).toBeInTheDocument();
    // ⛔ What is lit is what the device takes off: the wedge between its line and no change.
    const levels = screen.getByTestId('shape-levels');
    expect(levels.querySelectorAll('path')).toHaveLength(3);
    expect(levels.querySelector('[data-part="mass"]')?.getAttribute('fill')).toMatch(/-soft\)$/);
    expect(levels.querySelector('[data-part="change"]')?.getAttribute('fill')).toMatch(/-body\)$/);
    expect(screen.getByTestId('shape-reduction').textContent).toMatch(/^−1\d\.\d dB$/);
    expect(screen.getByTestId('shape-in').textContent).toBe('0 dB');
    const ruler = [...screen.getByTestId('look-ruler').querySelectorAll('text')].map(
      (text) => text.textContent,
    );
    expect(ruler).toContain('0 dB');
    expect(ruler.some((word) => word?.startsWith('−'))).toBe(true);
    cleanup();
    render(
      <ShapePicture
        view={shapeOf('compressor')}
        declared="gainReduction"
        family="dynamics"
        size="card"
        testId="shape"
      />,
    );
    inksAreOwn('shape');
    expect(screen.queryByTestId('look-ruler')).toBeNull();
    expect(screen.getByTestId('shape-unity')).toBeInTheDocument();
  });

  it('⛔ draws nothing before the engine answers, and says it waits under the picture’s own title', () => {
    for (const [declared, title] of [
      ['eqCurve', 'Frequency response'],
      ['transferCurve', 'Transfer curve'],
      ['gainReduction', 'Level in against level out'],
    ] as const) {
      render(
        <ShapePicture view={null} declared={declared} family="tone" size="face" testId="shape" />,
      );
      const picture = screen.getByTestId('shape');
      expect(picture.textContent).toContain(title);
      expect(picture.textContent).toContain('Waiting for the engine');
      expect(picture.querySelectorAll('path')).toHaveLength(0);
      cleanup();
    }
  });

  it('⛔ a declared picture with nothing to draw is no picture at all', () => {
    // ⚠ The engine's own ducker: it declares its levels, and a steady tone moves nothing in it.
    const ducker = shapeOf('ducker');
    expect(ducker.drawn).toBe(false);
    const { container } = render(
      <ShapePicture view={ducker} declared="gainReduction" family="dynamics" size="card" />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it('⛔ both themes: the stylesheet gives the new ink and the line of no change tokens only', () => {
    const css = stripComments(readFileSync(join(__dirname, 'look.css'), 'utf8'));
    const rule = (selector: string) => {
      const at = css.indexOf(`${selector} {`);
      expect(at, selector).toBeGreaterThanOrEqual(0);
      return css.slice(at, css.indexOf('}', at));
    };
    expect(rule(".wavelyne-look-fade[data-kind='swing'][data-at='top']")).toContain(
      'stop-opacity',
    );
    expect(rule(".wavelyne-look-fade[data-kind='swing'][data-at='zero']")).toContain(
      'stop-opacity',
    );
    expect(rule(".wavelyne-look-fade[data-kind='sway'][data-at='top']")).toContain('stop-opacity');
    expect(rule(".wavelyne-look-fade[data-kind='sway'][data-at='zero']")).toContain(
      'stop-opacity',
    );
    const unity = rule('.wavelyne-look-unity');
    expect(unity).toContain('var(--color-display-label)');
    expect(unity).toContain('stroke-dasharray');
    expect(unity).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    // ⛔ The display's styles never set a cursor and never style a toggle.
    expect(unity).not.toContain('cursor');
  });
});

describe('⛔ any effect’s answer to a hit', () => {
  const found = new Map();

  it('one that repeats is drawn on the time line, echo by echo', () => {
    const view = hitOf('tape_echo');
    expect(view.kind).toBe('echoes');
    expect(view.echoes.length).toBeGreaterThan(4);
    render(
      <HitPicture
        typeId="tape_echo"
        view={view}
        readings={null}
        found={found}
        family="time"
        size="face"
        testId="hit"
      />,
    );
    const picture = screen.getByTestId('hit');
    expect(picture).toHaveAttribute('data-family', 'time');
    // ⚠ Echoes are echoes whichever device repeats them: titled as the delay's are.
    expect(picture.textContent).toContain('Echoes');
    expect(picture.textContent).not.toContain('Impulse response');
    expect(screen.getByTestId('hit-echoes').querySelectorAll('.wavelyne-look-echo')).toHaveLength(
      view.echoes.length,
    );
  });

  it('one that rings on is drawn as its energy over time, in its family’s accent', () => {
    const view = hitOf('spring');
    expect(view.kind).toBe('tail');
    expect(view.echoes).toHaveLength(0);
    expect(view.response).toHaveLength(0);
    render(
      <HitPicture
        typeId="spring"
        view={view}
        readings={null}
        found={found}
        family="space"
        outLevel={0.5}
        size="face"
        testId="hit"
      />,
    );
    const picture = screen.getByTestId('hit');
    expect(picture).toHaveAttribute('data-family', 'space');
    expect(picture.textContent).toContain('Impulse response');
    expect(screen.getByTestId('hit-tail').querySelectorAll('path').length).toBeGreaterThan(0);
    // ⛔ The level coming out now, the engine's measure: the meter lit and the figure said.
    expect(Number(screen.getByTestId('look-meter').getAttribute('data-lit'))).toBeGreaterThan(0);
    expect(screen.getByTestId('hit-out').textContent).toBe('−6.0 dB');
    // ⚠ A device that is no reverb claims no RT60.
    expect(screen.queryByTestId('hit-rt60')).toBeNull();
  });

  it('⛔ one over in a blink is drawn by what it does at each frequency: its spectrum', () => {
    // ▶ The first photographs: twenty effects with no tail each drew ONE SPIKE at the left of a
    // time line, the same spike. What such a device does is in the answer's spectrum.
    for (const type of ['phaser', 'flanger'] as const) {
      const view = hitOf(type);
      expect(view.kind, type).toBe('response');
      // ⚠ Under the engine's line between a short answer and a tail (`SHORT_S`, 0.25 s).
      expect(view.ringsS, type).toBeLessThan(0.25);
      expect(view.response.length, type).toBeGreaterThan(200);
      render(
        <HitPicture
          typeId={type}
          view={view}
          readings={null}
          found={found}
          family="motion"
          size="face"
          testId="hit"
        />,
      );
      const picture = screen.getByTestId('hit');
      expect(picture).toHaveAttribute('data-family', 'motion');
      expect(picture.textContent).toContain('Frequency response');
      expect(picture.getAttribute('aria-label')).toContain('20 Hz');
      // ⛔ On the frequency ruler, never a time line: no tail, no echo, no meter of seconds.
      expect(screen.getByTestId('hit-curve').querySelectorAll('path')).toHaveLength(2);
      expect(screen.queryByTestId('hit-tail')).toBeNull();
      expect(screen.queryByTestId('hit-echoes')).toBeNull();
      const words = [...screen.getByTestId('look-ruler').querySelectorAll('text')].map(
        (text) => text.textContent,
      );
      expect(words).toContain('1 kHz');
      // ⛔ And it is not a flat line: a phaser's notches and a flanger's comb are in it.
      const levels = view.response.map((point) => point.db);
      expect(Math.max(...levels) - Math.min(...levels), type).toBeGreaterThan(3);
      cleanup();
    }
    // ⚠ A device that changes nothing to a hit (a ducker with no key) is a flat line at 0 dB:
    // true, and said as a curve with no peak to name.
    const ducker = hitOf('ducker');
    expect(ducker.kind).toBe('response');
    render(
      <HitPicture
        typeId="ducker"
        view={ducker}
        readings={null}
        found={found}
        family="dynamics"
        size="face"
        testId="hit"
      />,
    );
    expect(screen.getByTestId('hit-peak').textContent).toBe('—');
  });

  it('⛔ draws nothing before the engine answers', () => {
    render(
      <HitPicture
        typeId="ducker"
        view={null}
        readings={null}
        found={found}
        family="dynamics"
        size="card"
        testId="hit"
      />,
    );
    const picture = screen.getByTestId('hit');
    expect(picture.textContent).toContain('Waiting for the engine');
    expect(picture.querySelectorAll('path, rect')).toHaveLength(0);
  });
});

/** A stock card of `typeId`, as the rack answers one. */
function cardOf(typeId: string, domain: string, visual: Visual): DeviceCard {
  return {
    id: '44444444-4444-4444-8444-444444444444',
    name: typeId,
    vendor: '',
    badge: 'STOCK',
    domain,
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    group: null,
    face: { visual, width: 'normal', headline: 3 },
    knobs: [],
    typeId,
  };
}

function showCard(card: DeviceCard) {
  render(
    <DeviceCardView
      card={card}
      index={0}
      reorder={{ group: PLUGIN_DRAG_GROUP }}
      dragging={false}
      onBypass={vi.fn()}
      onRemove={vi.fn()}
      onOpenEditor={vi.fn()}
      onReload={vi.fn()}
      onLocate={vi.fn()}
      onParam={vi.fn()}
      track={TRACK}
    />,
  );
}

describe('⛔ every stock effect’s card draws its picture, asked of the engine', () => {
  const asked = (command: string) =>
    vi.mocked(callBackend).mock.calls.filter(([name]) => name === command).length;

  it('an effect that declares a shape asks for it and draws it, and is sent no hit', async () => {
    answers = { shape_view: shapeOf('cabinet'), factory_presets: [] };
    const card = cardOf('cabinet', 'audio', 'eqCurve');
    showCard(card);
    await settle();
    expect(callBackend).toHaveBeenCalledWith('shape_view', { track: TRACK, device: card.id });
    expect(asked('time_view')).toBe(0);
    expect(asked('note_view')).toBe(0);
    const picture = screen.getByTestId(`device-picture-${card.id}`);
    expect(picture).toHaveAttribute('data-family', 'colour');
    expect(picture).toHaveAttribute('data-size', 'card');
    expect(
      screen.getByTestId(`device-picture-${card.id}-curve`).querySelectorAll('path'),
    ).toHaveLength(2);
  });

  it('⛔ one whose declared shape has nothing to draw is asked for its hit, and draws that', async () => {
    answers = { shape_view: shapeOf('ducker'), time_view: hitOf('ducker'), factory_presets: [] };
    const card = cardOf('ducker', 'audio', 'gainReduction');
    showCard(card);
    await settle();
    expect(asked('shape_view')).toBe(1);
    expect(callBackend).toHaveBeenCalledWith('time_view', { track: TRACK, device: card.id });
    const picture = screen.getByTestId(`device-picture-${card.id}`);
    expect(picture).toHaveAttribute('data-family', 'dynamics');
    // ⚠ The ducker's answer to a hit is over in a blink: drawn by its spectrum.
    expect(picture.getAttribute('aria-label')).toContain('20 Hz');
    expect(
      screen.getByTestId(`device-picture-${card.id}-curve`).querySelectorAll('path').length,
    ).toBe(2);
    expect(screen.queryByTestId(`device-picture-${card.id}-levels`)).toBeNull();
  });

  it('one whose declared picture is live, or none, is asked for its hit at once', async () => {
    for (const visual of ['stereoField', 'none'] as const) {
      answers = { time_view: hitOf('spring'), factory_presets: [] };
      const card = cardOf('utility', 'audio', visual);
      showCard(card);
      await settle();
      expect(asked('shape_view')).toBe(0);
      expect(asked('time_view')).toBe(1);
      expect(screen.getByTestId(`device-picture-${card.id}`)).toHaveAttribute(
        'data-family',
        'utility',
      );
      expect(screen.getByTestId(`device-picture-${card.id}-tail`)).toBeInTheDocument();
      cleanup();
      vi.clearAllMocks();
    }
  });

  it('⛔ an effect the engine has no picture for draws none, rather than wait for ever', async () => {
    // ⚠ Answered, with nothing: a device this build declares and does not make.
    answers = { time_view: null, factory_presets: [] };
    const card = cardOf('chorus', 'audio', 'stereoField');
    showCard(card);
    await settle();
    expect(asked('time_view')).toBe(1);
    expect(screen.queryByTestId(`device-picture-${card.id}`)).toBeNull();
  });

  it('says it waits, under its declared picture’s title, until the engine answers', async () => {
    answers = { factory_presets: [] };
    const card = cardOf('compressor', 'audio', 'gainReduction');
    showCard(card);
    await settle();
    const picture = screen.getByTestId(`device-picture-${card.id}`);
    expect(picture.textContent).toContain('Waiting for the engine');
    expect(picture.querySelectorAll('path')).toHaveLength(0);
    // ⚠ No answer yet is no reason to ask for a second picture.
    expect(asked('time_view')).toBe(0);
  });

  it('a note device draws no picture yet, and asks the engine for none', async () => {
    answers = { factory_presets: [] };
    const card = cardOf('arpeggiator', 'note', 'none');
    showCard(card);
    await settle();
    expect(screen.queryByTestId(`device-picture-${card.id}`)).toBeNull();
    for (const command of ['shape_view', 'time_view', 'note_view']) expect(asked(command)).toBe(0);
  });
});
