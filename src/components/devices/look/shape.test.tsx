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
import type { PhraseView } from '../../../bindings/PhraseView';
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
  heldIn,
  hzScale,
  hzText,
  levelDb,
  levelDrop,
  levelPoints,
  levelScales,
  lineAt,
  lineThrough,
  signedText,
  spectrumArea,
  transferDeparture,
  transferPoints,
  transferReach,
  transferScales,
} from './shapeGeometry';
import { PhrasePicture } from './PhrasePicture';
import { ShapePicture, type PictureLive } from './ShapePictures';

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
  it('an instrument its note, an effect its declared shape or its hit, a note device its phrase', () => {
    expect(pictureAsked('sampler', 'instrument', 'none')).toBe('note');
    // ⚠ An instrument draws its note whatever it declares: its envelopes are its editor's.
    expect(pictureAsked('modelled_synth', 'instrument', 'envelope')).toBe('note');
    expect(pictureAsked('eq', 'audio', 'eqCurve')).toBe('shape');
    expect(pictureAsked('drive', 'audio', 'transferCurve')).toBe('shape');
    expect(pictureAsked('compressor', 'audio', 'gainReduction')).toBe('shape');
    for (const live of ['scope', 'stereoField', 'spectrum', 'none', 'envelope'] as const) {
      expect(pictureAsked('chorus', 'audio', live)).toBe('time');
    }
    // ⛔ TASK-679L: a note device draws what it does to a played phrase.
    expect(pictureAsked('arpeggiator', 'note', 'none')).toBe('phrase');
    // ⚠ A hosted plugin has no type of ours: its picture is its vendor's window.
    expect(pictureAsked(undefined, 'audio', 'eqCurve')).toBe('none');
    expect(cardIsPictured('eq', 'audio', 'eqCurve')).toBe(true);
    expect(cardIsPictured('scale', 'note', 'none')).toBe(true);
    expect(cardIsPictured(undefined, 'note', 'none')).toBe(false);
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
        case 'phrase':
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
      // ⛔ No stock device this build makes is left without a picture: an instrument, an
      // audio effect and, since TASK-679L, a note device.
      if (device.built) {
        expect(cardIsPictured(type, device.domain, device.face.visual), type).toBe(true);
        expect(device.picture, type).not.toBe('none');
      }
    }
    // ⚠ Every branch of the rule is in use on the real roster.
    for (const kind of ['note', 'shape', 'time', 'phrase']) {
      expect(counts[kind] ?? 0, kind).toBeGreaterThan(5);
    }
    // ⛔ All nineteen note devices draw their phrase.
    expect(counts.phrase).toBe(19);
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

  it('⛔ a note device is asked for its phrase, and for no sound picture', async () => {
    // ▶ TASK-679L: a note device drew no picture and asked for none. It draws its phrase now
    // (`a note device’s picture` below), and is still sent no hit, no shape and no note.
    answers = { factory_presets: [] };
    const card = cardOf('arpeggiator', 'note', 'none');
    showCard(card);
    await settle();
    expect(asked('phrase_view')).toBe(1);
    for (const command of ['shape_view', 'time_view', 'note_view']) expect(asked(command)).toBe(0);
  });
});

describe('⛔ the sound now, on the picture a device declares', () => {
  // ▶ TASK-414's live pictures (the plain panel drew the sound now on its transfer and its
  // level curve, and the spectrum behind its curve): the look's still pictures replaced them,
  // and a device that played showed nothing of it.

  /** Thirty-one bands at `db`, as the engine sends a spectrum. */
  const bands = (db: number): number[] => Array.from({ length: 31 }, () => db);
  /** A block's levels, no spectrum. */
  const levels = (input: number, output: number): PictureLive => ({
    input,
    output,
    bandsIn: null,
    bandsOut: null,
  });

  it('a level as decibels, and a live figure held inside its plot', () => {
    expect(levelDb(1)).toBe(0);
    expect(levelDb(0.5)).toBeCloseTo(-6.02, 2);
    expect(levelDb(0)).toBe(-Infinity);
    expect(levelDb(Number.NaN)).toBe(-Infinity);
    expect(heldIn(50, 10, 100)).toBe(50);
    // ⚠ Past either end it sits on that end; with no place at all (silence), at the foot.
    expect(heldIn(-4, 10, 100)).toBe(10);
    expect(heldIn(140, 10, 100)).toBe(100);
    expect(heldIn(Number.NaN, 10, 100)).toBe(100);
    expect(heldIn(Infinity, 10, 100)).toBe(100);
  });

  it('⛔ a live spectrum is a shape from the foot, louder higher, and nothing when nothing sounds', () => {
    const centre = (band: number) => 1000 * 10 ** ((band - 17) / 10);
    const x = (hz: number) => Math.log10(hz) * 100;
    expect(spectrumArea(bands(-96), centre, x, 0, 96)).toBe('');
    expect(spectrumArea(bands(-140), centre, x, 0, 96)).toBe('');
    expect(spectrumArea([], centre, x, 0, 96)).toBe('');
    const quiet = figures(spectrumArea(bands(-48), centre, x, 0, 96));
    const loud = figures(spectrumArea(bands(-12), centre, x, 0, 96));
    expect(quiet.length).toBeGreaterThan(8);
    // ⚠ Every figure is a real place on the plot.
    for (const figure of [...quiet, ...loud]) expect(Number.isFinite(figure)).toBe(true);
    // ⛔ −48 dBFS is half way up; −12 dBFS an eighth from the top: each band's own level.
    expect(quiet).toContain(48);
    expect(loud).toContain(12);
    expect(quiet).not.toContain(12);
    // ⚠ A band past the picture's frequency scale (under 20 Hz, over 20 kHz) is not drawn on it.
    const low = spectrumArea([-6], () => 5, x, 0, 96);
    expect(low).toBe('');
  });

  it('⛔ a level curve carries the sound now: the level in against the level out', () => {
    const view = shapeOf('compressor');
    const draw = (live: PictureLive | null) => {
      cleanup();
      render(
        <ShapePicture
          view={view}
          declared="gainReduction"
          family="dynamics"
          size="face"
          testId="shape"
          live={live}
        />,
      );
    };
    // ⛔ At rest, and with silence going in: no dot. Nothing is drawn that is not sounding.
    draw(null);
    expect(screen.queryByTestId('shape-now')).toBeNull();
    draw(levels(0.0005, 0.0005));
    expect(screen.queryByTestId('shape-now')).toBeNull();
    // ⛔ Playing: one dot, on the plot, further right for a louder level in and higher for a
    // louder level out.
    draw(levels(0.5, 0.25));
    const at = (id: string) => {
      const dot = screen.getByTestId(id);
      return { x: Number(dot.getAttribute('cx')), y: Number(dot.getAttribute('cy')) };
    };
    const soft = at('shape-now');
    expect(Number.isFinite(soft.x) && Number.isFinite(soft.y)).toBe(true);
    draw(levels(1, 0.5));
    const loud = at('shape-now');
    expect(loud.x).toBeGreaterThan(soft.x);
    expect(loud.y).toBeLessThan(soft.y);
    // ⚠ Sound going in and none coming out (a gate shut): the dot is at the plot's foot, drawn.
    draw(levels(0.5, 0));
    const shut = at('shape-now');
    expect(Number.isFinite(shut.y)).toBe(true);
    expect(shut.y).toBeGreaterThan(soft.y);
    expect(shut.x).toBeCloseTo(soft.x, 3);
  });

  it('⛔ a transfer carries the sound now: this block’s loudest sample in against its loudest out', () => {
    const view = shapeOf('drive');
    const draw = (live: PictureLive | null) => {
      cleanup();
      render(
        <ShapePicture
          view={view}
          declared="transferCurve"
          family="colour"
          size="face"
          testId="shape"
          live={live}
        />,
      );
    };
    draw(null);
    expect(screen.queryByTestId('shape-now')).toBeNull();
    draw(levels(0.25, 0.25));
    const first = screen.getByTestId('shape-now');
    const a = { x: Number(first.getAttribute('cx')), y: Number(first.getAttribute('cy')) };
    draw(levels(0.75, 0.6));
    const second = screen.getByTestId('shape-now');
    const b = { x: Number(second.getAttribute('cx')), y: Number(second.getAttribute('cy')) };
    expect(b.x).toBeGreaterThan(a.x);
    expect(b.y).toBeLessThan(a.y);
    // ⚠ A block louder than the scale reaches is held on the plot, never drawn off it.
    draw(levels(40, 40));
    const far = screen.getByTestId('shape-now');
    const plot = screen.getByTestId('shape-plot');
    const [, , wide, tall] = (plot.getAttribute('viewBox') ?? '').split(' ').map(Number);
    expect(Number(far.getAttribute('cx'))).toBeLessThanOrEqual(Number(wide));
    expect(Number(far.getAttribute('cy'))).toBeGreaterThanOrEqual(0);
    expect(Number(far.getAttribute('cy'))).toBeLessThanOrEqual(Number(tall));
  });

  it('⛔ a curve has what is sounding behind it: in fainter, out over it, on its frequency scale', () => {
    const view = shapeOf('cabinet');
    const draw = (live: PictureLive | null) => {
      cleanup();
      render(
        <ShapePicture
          view={view}
          declared="eqCurve"
          family="tone"
          size="face"
          testId="shape"
          live={live}
        />,
      );
    };
    draw(null);
    expect(screen.queryByTestId('shape-spectrum-out')).toBeNull();
    // ⚠ A face that asked for no spectrum, and one whose spectrum is silence: nothing behind.
    draw(levels(0.5, 0.5));
    expect(screen.queryByTestId('shape-spectrum-out')).toBeNull();
    draw({ input: 0, output: 0, bandsIn: bands(-120), bandsOut: bands(-120) });
    expect(screen.queryByTestId('shape-spectrum-in')).toBeNull();
    expect(screen.queryByTestId('shape-spectrum-out')).toBeNull();
    draw({ input: 0.5, output: 0.4, bandsIn: bands(-30), bandsOut: bands(-36) });
    const sounding = [
      ...screen.getByTestId('shape-plot').querySelectorAll('.wavelyne-look-spectrum'),
    ];
    expect(sounding.map((path) => path.getAttribute('data-side'))).toEqual(['in', 'out']);
    for (const path of sounding) expect(path.getAttribute('d') ?? '').not.toBe('');
    // ⛔ Behind the device's own curve: drawn before it, so the lit line stays on top.
    const curve = screen.getByTestId('shape-curve');
    const out = screen.getByTestId('shape-spectrum-out');
    expect(out.compareDocumentPosition(curve) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
  });

  it('⛔ a face’s picture carries the level coming out now on the look’s meter; a card none', () => {
    const declared = [
      ['cabinet', 'eqCurve', 'tone'],
      ['drive', 'transferCurve', 'colour'],
      ['compressor', 'gainReduction', 'dynamics'],
    ] as const;
    for (const [type, visual, family] of declared) {
      const lit = (live: PictureLive | null, size: 'face' | 'card' = 'face') => {
        cleanup();
        render(
          <ShapePicture
            view={shapeOf(type)}
            declared={visual}
            family={family}
            size={size}
            testId="shape"
            live={live}
          />,
        );
        const meter = screen.queryByTestId('look-meter');
        return meter === null ? null : Number(meter.getAttribute('data-lit'));
      };
      // ⛔ At rest the meter is there and dark; playing, it is lit, more for a louder level out.
      expect(lit(null), type).toBe(0);
      const soft = lit(levels(0.5, 0.05)) ?? 0;
      const loud = lit(levels(0.5, 0.9)) ?? 0;
      expect(soft, type).toBeGreaterThan(0);
      expect(loud, type).toBeGreaterThan(soft);
      expect(lit(levels(0.5, 0.9), 'card'), type).toBeNull();
    }
  });

  it('⛔ both themes: the live dot and the spectrum behind are the display’s own tokens', () => {
    const css = stripComments(readFileSync(join(__dirname, 'look.css'), 'utf8'));
    for (const rule of ['.wavelyne-look-now', '.wavelyne-look-spectrum']) {
      const body = new RegExp(`${rule.replace('.', '\\.')}\\s*\\{([^}]*)\\}`).exec(css)?.[1] ?? '';
      expect(body, rule).not.toBe('');
      expect(body, rule).toContain('var(--color-display-');
      expect(body, rule).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    }
  });
});

describe('⛔ a note device’s picture: what it does to a played phrase', () => {
  // ▶ TASK-679L (the owner, 2026-11-16: "ensure that you do the rest of the fleet's app faces and
  // UI cards, all of them, not just a few of them"). The engine plays the device one phrase and
  // writes down what it sends on (`wavelyne_app::phraseview`); the page draws both.
  const PHRASES = fixture.phrase as unknown as Readonly<Record<string, PhraseView>>;
  const phraseOf = (type: string): PhraseView => {
    const view = PHRASES[type];
    if (view === undefined) throw new Error(`no phrase for ${type} in the fixture`);
    return view;
  };

  /** Every note bar of `part` (`in` or `out`) in the plot. */
  const bars = (part: 'in' | 'out') => [
    ...screen.getByTestId('phrase-plot').querySelectorAll(`[data-part="${part}"] rect`),
  ];

  it('the phrase in, faint, and the notes out, lit: one bar for each note, in time and pitch', () => {
    const view = phraseOf('arpeggiator');
    render(<PhrasePicture view={view} size="face" testId="phrase" />);
    expect(bars('in')).toHaveLength(view.played.length);
    expect(bars('out')).toHaveLength(view.answered.length);
    // ⛔ The run the arpeggiator made of the held chord: its bars start one after another.
    const starts = bars('out').map((bar) => Number(bar.getAttribute('x')));
    expect(new Set(starts.slice(0, 4)).size).toBe(4);
    // ⛔ A higher note is drawn higher; a later note further right.
    const byNote = (note: number) =>
      bars('in').find((bar) => bar.getAttribute('data-note') === String(note)) as Element;
    expect(Number(byNote(67).getAttribute('y'))).toBeLessThan(Number(byNote(60).getAttribute('y')));
    expect(Number(byNote(73).getAttribute('x'))).toBeGreaterThan(
      Number(byNote(62).getAttribute('x')),
    );
    // ⚠ How hard each note out is struck is how strongly it is lit.
    for (const bar of bars('out')) {
      const lit = Number(bar.getAttribute('fill-opacity'));
      expect(lit).toBeGreaterThan(0.2);
      expect(lit).toBeLessThanOrEqual(1);
    }
    // ⛔ Its figures: how many went in, how many came out.
    expect(screen.getByTestId('phrase-in').textContent).toBe(String(view.played.length));
    expect(screen.getByTestId('phrase-out').textContent).toBe(String(view.answered.length));
    expect(screen.getByTestId('phrase').textContent).toContain('Notes in and out');
  });

  it('⛔ a face has its beats and its pitches named; a card its count in the corner, no ruler', () => {
    const view = phraseOf('scale');
    render(<PhrasePicture view={view} size="face" testId="phrase" />);
    const ruler = [...screen.getByTestId('phrase-ruler').querySelectorAll('text')].map(
      (text) => text.textContent,
    );
    // Bars and beats: six beats, the second bar starting at the fifth.
    expect(ruler).toEqual(['1.1', '1.2', '1.3', '1.4', '2.1', '2.2']);
    const pitches = [...screen.getByTestId('phrase-pitches').querySelectorAll('text')].map(
      (text) => text.textContent,
    );
    expect(pitches).toContain('C4');
    // ⛔ The bar line is told from a beat line.
    expect(screen.getByTestId('phrase-plot').querySelectorAll('[data-bar="true"]')).toHaveLength(1);
    cleanup();
    render(<PhrasePicture view={view} size="card" testId="phrase" />);
    expect(screen.queryByTestId('phrase-ruler')).toBeNull();
    expect(screen.queryByTestId('phrase-pitches')).toBeNull();
    expect(screen.getByTestId('phrase-corner').textContent).toBe(
      `${String(view.played.length)} → ${String(view.answered.length)}`,
    );
  });

  it('⛔ a scale moves the off-scale notes onto it: the bars out stand where the device put them', () => {
    const view = phraseOf('scale');
    render(<PhrasePicture view={view} size="face" testId="phrase" />);
    const notes = (part: 'in' | 'out') =>
      bars(part).map((bar) => Number(bar.getAttribute('data-note')));
    expect(notes('in')).toEqual(view.played.map((note) => note.note));
    expect(notes('out')).toEqual(view.answered.map((note) => note.note));
    // F♯ (66) went in; what came out is the engine's, never the F♯ drawn again.
    expect(notes('in')).toContain(66);
    expect(notes('out')).not.toContain(66);
  });

  it('⛔ draws nothing before the engine answers, and says when the device sent nothing on', () => {
    render(<PhrasePicture view={null} size="face" testId="phrase" />);
    expect(screen.queryByTestId('phrase-plot')).toBeNull();
    expect(screen.getByTestId('phrase').textContent).toContain('Waiting for the engine');
    cleanup();
    const view = phraseOf('velocity');
    render(<PhrasePicture view={{ ...view, answered: [] }} size="face" testId="phrase" />);
    // ⚠ The phrase is still drawn: what went in, and that nothing came out.
    expect(bars('in')).toHaveLength(view.played.length);
    expect(bars('out')).toHaveLength(0);
    expect(screen.getByTestId('phrase-out').textContent).toBe('0');
  });

  it('a device that sends expression says how much, and one that sends none says nothing of it', () => {
    const view = phraseOf('velocity');
    render(<PhrasePicture view={{ ...view, expression: 42 }} size="face" testId="phrase" />);
    expect(screen.getByTestId('phrase-expression').textContent).toBe('42');
    cleanup();
    render(<PhrasePicture view={view} size="face" testId="phrase" />);
    expect(screen.queryByTestId('phrase-expression')).toBeNull();
  });

  it('⛔ its card asks the engine for the phrase, and is sent no hit', async () => {
    answers = { phrase_view: phraseOf('arpeggiator'), factory_presets: [] };
    const card = cardOf('arpeggiator', 'note', 'none');
    showCard(card);
    await settle();
    expect(callBackend).toHaveBeenCalledWith('phrase_view', { track: TRACK, device: card.id });
    expect(callBackend).not.toHaveBeenCalledWith('time_view', expect.anything());
    expect(screen.getByTestId(`device-picture-${card.id}-plot`)).toBeInTheDocument();
  });
});
