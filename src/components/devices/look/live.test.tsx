/**
 * ⛔⛔ **WHAT A DEVICE IS DOING NOW, IN THE LOOK'S PEN** — TASK-679C. The two live pictures under
 * a look face's display (`LivePictures.tsx`, `liveGeometry.ts`): a dynamics device's reduction
 * over the last seconds and a stereo device's field. Held here: each draws only what the engine
 * measured as the device played, on the look's own screen, and says its reading as a figure.
 */
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../../i18n';

import type { FaceEntry } from '../../../lib/faceBridge';
import type { LiveFace } from '../../../state/faces';
import { COLUMNS, TRACE_SECONDS } from '../liveReadings';

import {
  REDUCTION_LEAST_DB,
  REDUCTION_MOST_DB,
  correlationText,
  correlationX,
  fieldDots,
  reductionReach,
  reductionTrace,
} from './liveGeometry';
import { FieldPicture, ReductionPicture } from './LivePictures';

afterEach(cleanup);

/** One block: 100 ms at 48 kHz. */
function block(levelIn: number, reductionDb: number): FaceEntry {
  return { frames: 4_800, levelIn, levelOut: levelIn * 10 ** (-reductionDb / 20), reductionDb };
}

/** A device as the engine measures it, playing `history`. */
function liveOf(overrides: Partial<LiveFace> = {}): LiveFace {
  const history = overrides.history ?? [block(0.5, 2), block(0.6, 6)];
  return {
    device: 'dev-1',
    history,
    latest: history[history.length - 1] ?? null,
    bandsIn: null,
    bandsOut: null,
    scope: [],
    correlation: null,
    sampleRate: 48_000,
    tempo: 120,
    beatsPerBar: 4,
    beatUnit: 4,
    lost: 0,
    at: 0,
    ...overrides,
  };
}

/** The numbers of a path's commands, in order. */
const figures = (d: string) => (d.match(/-?\d+(?:\.\d+)?/g) ?? []).map(Number);

describe('⛔ a reduction’s geometry says only what the engine measured', () => {
  it('the scale reaches the most taken, up to the next six, never under twelve', () => {
    expect(reductionReach(0)).toBe(REDUCTION_LEAST_DB);
    expect(reductionReach(3)).toBe(12);
    expect(reductionReach(12)).toBe(12);
    expect(reductionReach(12.1)).toBe(18);
    expect(reductionReach(23)).toBe(24);
    // ⚠ Past its most it is held: the figure still says how much.
    expect(reductionReach(90)).toBe(REDUCTION_MOST_DB);
    expect(reductionReach(Number.NaN)).toBe(REDUCTION_LEAST_DB);
    expect(reductionReach(-4)).toBe(REDUCTION_LEAST_DB);
  });

  it('⛔ the trace hangs from 0 dB at the top: more taken is lower, newest at the right', () => {
    const history = [block(0.5, 0), block(0.5, 3), block(0.5, 6), block(0.5, 12)];
    const trace = reductionTrace(history, 48_000, 36, 750, 8, 72);
    expect(trace.reach).toBe(12);
    expect(trace.nowDb).toBe(12);
    // ⛔ Its rows: 0 at the top, −12 at the foot, each named.
    expect(trace.rows.map((row) => row.text)).toEqual(['0', '−6', '−12']);
    expect(trace.rows[0]).toMatchObject({ y: 8, zero: true });
    expect(trace.rows[2]?.y).toBe(72);
    // ⛔ The newest point is at the plot's right edge and its foot (all 12 dB of the scale).
    expect(trace.now?.x).toBeCloseTo(36 + 750, 3);
    expect(trace.now?.y).toBeCloseTo(72, 3);
    // ⚠ Every figure of every path is a real place inside the plot.
    for (const d of [trace.line, trace.area, trace.level]) {
      expect(d).not.toBe('');
      for (const figure of figures(d)) expect(Number.isFinite(figure)).toBe(true);
    }
    // ⚠ Only the columns its blocks reached: four blocks are 0.4 s of the trace's seconds.
    const xs = figures(trace.line).filter((_, at) => at % 2 === 0);
    const span = (0.4 / TRACE_SECONDS) * 750;
    expect(Math.min(...xs)).toBeGreaterThan(36 + 750 - span - 750 / COLUMNS - 1);
  });

  it('⛔ one block is a figure, not a trace; none is nothing at all', () => {
    const one = reductionTrace([block(0.5, 4)], 48_000, 36, 750, 8, 72);
    expect(one.nowDb).toBe(4);
    expect(one.line).toBe('');
    expect(one.area).toBe('');
    expect(one.now).toBeNull();
    const none = reductionTrace([], 48_000, 36, 750, 8, 72);
    expect(none.nowDb).toBeNull();
    expect(none.line).toBe('');
    expect(none.level).toBe('');
    // ⚠ A reading that is not a number is left out, never drawn as a place.
    const broken = reductionTrace(
      [block(0.5, 2), { frames: 4_800, levelIn: Number.NaN, levelOut: 0, reductionDb: Number.NaN }],
      48_000,
      36,
      750,
      8,
      72,
    );
    expect(broken.nowDb).toBeNull();
    for (const figure of figures(broken.line + broken.area + broken.level)) {
      expect(Number.isFinite(figure)).toBe(true);
    }
  });
  it('⛔ at rest, silence draws nothing: no line at 0 dB, no dot; a release tail still draws', () => {
    // ⚠ Found by the release pass of 2026-11-17: the engine reads its blocks at rest, and the
    // trace drew a flat line at 0 dB with a dot on it, a sound where there was none.
    const silent = Array.from({ length: 8 }, () => block(0, 0));
    const rest = reductionTrace(silent, 48_000, 36, 750, 8, 72);
    expect(rest.line).toBe('');
    expect(rest.area).toBe('');
    expect(rest.level).toBe('');
    expect(rest.now).toBeNull();
    // ⚠ The sound gone, the device still letting go: what it takes off is still drawn.
    const tail = reductionTrace(
      [block(0.5, 6), block(0.5, 6), block(0, 4), block(0, 2), block(0, 0), block(0, 0)],
      48_000,
      36,
      750,
      8,
      72,
    );
    expect(tail.line).not.toBe('');
    // ⚠ …and stops where it stopped taking off: the same history still taking 1 dB at its end
    // runs further right, to the newest column.
    const holding = reductionTrace(
      [block(0.5, 6), block(0.5, 6), block(0, 4), block(0, 2), block(0, 1), block(0, 1)],
      48_000,
      36,
      750,
      8,
      72,
    );
    const rightmost = (d: string) => Math.max(...figures(d).filter((_, at) => at % 2 === 0));
    expect(rightmost(holding.line)).toBeCloseTo(36 + 750, 3);
    expect(rightmost(tail.line)).toBeLessThan(rightmost(holding.line) - 1);
  });
});

describe('⛔ a stereo field’s geometry', () => {
  it('mid up, side across, scaled to its own loudest point; a point that is no number left out', () => {
    // ⚠ A mono sound (no side): every dot on the upright through the centre.
    const mono = fieldDots(
      [
        [0.5, 0],
        [-0.25, 0],
      ],
      100,
      50,
      80,
    );
    expect(mono.count).toBe(2);
    const xs = figures(mono.dots).filter((_, at) => at % 3 === 0);
    expect(xs).toEqual([100, 100]);
    // ⛔ One NaN sample does not make every point no number.
    const broken = fieldDots(
      [
        [0.5, 0.1],
        [Number.NaN, 0.2],
        [0.1, Infinity],
      ],
      100,
      50,
      80,
    );
    expect(broken.count).toBe(1);
    for (const figure of figures(broken.dots)) expect(Number.isFinite(figure)).toBe(true);
    // ⚠ Inside its square, however loud.
    const loud = fieldDots([[4, -4]], 100, 50, 80);
    const [x, y] = figures(loud.dots);
    expect(Math.abs((x ?? 0) - 100)).toBeLessThanOrEqual(40);
    expect(Math.abs((y ?? 0) - 50)).toBeLessThanOrEqual(40);
    expect(fieldDots([], 100, 50, 80)).toEqual({ dots: '', count: 0 });
  });

  it('a correlation’s place and its figure: −1 to +1, sign first, held inside', () => {
    expect(correlationX(-1, 100, 300)).toBe(100);
    expect(correlationX(0, 100, 300)).toBe(200);
    expect(correlationX(1, 100, 300)).toBe(300);
    expect(correlationX(7, 100, 300)).toBe(300);
    expect(correlationX(Number.NaN, 100, 300)).toBe(200);
    expect(correlationText(0.62)).toBe('+0.62');
    expect(correlationText(-0.2)).toBe('−0.20');
    expect(correlationText(0)).toBe('0.00');
    expect(correlationText(-0.001)).toBe('0.00');
    expect(correlationText(null)).toBe('—');
    expect(correlationText(Number.NaN)).toBe('—');
  });
});

describe('⛔ the live pictures, on the look’s screen', () => {
  it('⛔ a reduction: nothing before the engine has a block; then its trace and its figure', () => {
    const { rerender } = render(
      <ReductionPicture live={undefined} family="dynamics" reduced={false} testId="live" />,
    );
    expect(screen.queryByTestId('live')).toBeNull();
    rerender(
      <ReductionPicture
        live={liveOf({ history: [], latest: null })}
        family="dynamics"
        reduced={false}
        testId="live"
      />,
    );
    expect(screen.queryByTestId('live')).toBeNull();
    rerender(<ReductionPicture live={liveOf()} family="dynamics" reduced={false} testId="live" />);
    const picture = screen.getByTestId('live');
    expect(picture).toHaveClass('wavelyne-look-screen');
    expect(picture).toHaveAttribute('data-family', 'dynamics');
    expect(picture.textContent).toContain('Gain reduction');
    expect(screen.getByTestId('live-now').textContent).toBe('−6.0 dB');
    // ⛔ The pen: its inks defined in its own plot, what is taken lit, its edge a lit line, the
    // level out on the look's meter.
    const plot = screen.getByTestId('live-plot');
    expect(plot.querySelectorAll('lineargradient, linearGradient').length).toBeGreaterThan(0);
    const trace = screen.getByTestId('live-trace');
    expect(trace.querySelector('[data-part="taken"]')).not.toBeNull();
    expect(trace.querySelector('[data-part="level"]')).not.toBeNull();
    expect(trace.querySelector('.wavelyne-look-band-line')).not.toBeNull();
    expect(Number(screen.getByTestId('look-meter').getAttribute('data-lit'))).toBeGreaterThan(0);
  });

  it('⛔ reduced motion: the figure and the meter, without the scrolling trace', () => {
    render(<ReductionPicture live={liveOf()} family="dynamics" reduced testId="live" />);
    expect(screen.getByTestId('live-now').textContent).toBe('−6.0 dB');
    expect(screen.queryByTestId('live-trace')).toBeNull();
    cleanup();
    render(
      <FieldPicture
        live={liveOf({ correlation: -0.2, scope: [[0.2, 0.1]] })}
        family="space"
        reduced
        testId="live"
      />,
    );
    expect(screen.getByTestId('live-correlation').textContent).toBe('−0.20');
    expect(screen.queryByTestId('live-points')).toBeNull();
    expect(screen.getByTestId('live-now')).toBeInTheDocument();
  });

  it('⛔ a field: nothing before the engine has measured it; then its dots and its correlation', () => {
    const { rerender } = render(
      <FieldPicture live={undefined} family="space" reduced={false} testId="live" />,
    );
    expect(screen.queryByTestId('live')).toBeNull();
    rerender(<FieldPicture live={liveOf()} family="space" reduced={false} testId="live" />);
    expect(screen.queryByTestId('live')).toBeNull();
    rerender(
      <FieldPicture
        live={liveOf({
          correlation: 0.62,
          scope: [
            [0.2, 0.1],
            [-0.3, 0.25],
          ],
        })}
        family="space"
        reduced={false}
        testId="live"
      />,
    );
    const picture = screen.getByTestId('live');
    expect(picture).toHaveClass('wavelyne-look-screen');
    expect(picture.textContent).toContain('Stereo field');
    expect(screen.getByTestId('live-points')).toHaveAttribute('data-count', '2');
    expect(screen.getByTestId('live-correlation').textContent).toBe('+0.62');
    // ⛔ Lit from 0 to where it is: positive to the right of the scale's middle.
    const reach = screen.getByTestId('live-reach');
    expect(Number(reach.getAttribute('x2'))).toBeGreaterThan(Number(reach.getAttribute('x1')));
    const marks = [...screen.getByTestId('live-scale').querySelectorAll('text')].map(
      (text) => text.textContent,
    );
    expect(marks).toEqual(['−1', '0', '+1']);
    // ⚠ A correlation with no points yet (the scope arrives a poll later) still draws its scale.
    rerender(
      <FieldPicture
        live={liveOf({ correlation: 1 })}
        family="space"
        reduced={false}
        testId="live"
      />,
    );
    expect(screen.queryByTestId('live-points')).toBeNull();
    expect(screen.getByTestId('live-correlation').textContent).toBe('+1.00');
  });
});
