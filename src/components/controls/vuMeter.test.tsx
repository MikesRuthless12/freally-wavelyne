/**
 * ⛔⛔ **THE VU METER, DRAWN** — TASK-865 (the owner, 2026-11-15: *"i want
 * realistic vu meters … they need to look "Ultra-realistic""*).
 *
 * `vuBallistics.test.ts` holds how the needle moves. These hold what the page
 * does with it: the playbook's rendered layers stacked in order, the needle
 * turned to the mark the level means by the art's own angle law, the reading
 * said as a number, and a loop that asks for no frames once it has arrived
 * (TASK-679D).
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { publishSnapshot, resetMetersForTest } from '../../state/meters';
import { idleSnapshot } from '../../test/snapshot';

import { VU, VU_PEG, vuAngle } from './vuArt';
import { VuMeter } from './VuMeter';

let pending: FrameRequestCallback[] = [];
let clock = 0;

/** Runs every frame asked for, `ms` after the last. */
function frame(ms = 16): void {
  clock += ms;
  const due = pending;
  pending = [];
  act(() => {
    for (const run of due) run(clock);
  });
}

/** The RMS of a sine tone peaking at `db` dBFS. */
const sine = (db: number): number => 10 ** (db / 20) / Math.SQRT2;

/** The engine reporting `rms` on slot 0. */
function level(rms: number): void {
  act(() => {
    publishSnapshot(
      idleSnapshot(
        {},
        { channels: [{ peak: rms * Math.SQRT2, rms, clipped: false, frames: 128 }] },
      ),
    );
  });
}

/** The degrees the needle is turned to. */
function turned(): number {
  const needle = screen.getByTestId('vu').querySelector<HTMLElement>('.wavelyne-vu-needle');
  const match = /rotate\((-?[\d.]+)deg\)/.exec(needle?.style.transform ?? '');
  if (match?.[1] === undefined) throw new Error('the needle is not turned');
  return Number(match[1]);
}

beforeEach(() => {
  resetMetersForTest();
  pending = [];
  clock = 1_000;
  vi.spyOn(performance, 'now').mockImplementation(() => clock);
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => {
    pending.push(run);
    return pending.length;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
  resetMetersForTest();
});

describe('the VU meter', () => {
  it('⛔ stacks the playbook’s layers in order: the face, the shadow, the needle, the cover', () => {
    render(<VuMeter label="Vocal" slot={0} referenceDb={-18} testId="vu" />);
    const layers = [...screen.getByTestId('vu').querySelectorAll('img')].map((image) =>
      image.getAttribute('src'),
    );
    expect(layers).toEqual([
      '/ui/meters/vu_face.webp',
      '/ui/meters/vu_needle_shadow.webp',
      '/ui/meters/vu_needle.webp',
      '/ui/meters/vu_cover.webp',
    ]);
    // ⚠ Decoration, every one: the reading is the meter's own number.
    for (const image of screen.getByTestId('vu').querySelectorAll('img')) {
      expect(image).toHaveAttribute('alt', '');
    }
  });

  it('⛔ is a meter with a number: named for its strip, its range the printed scale', () => {
    render(<VuMeter label="Vocal" slot={0} referenceDb={-18} testId="vu" />);
    const meter = screen.getByRole('meter', { name: 'Vocal VU meter' });
    expect(meter).toHaveAttribute('aria-valuemin', String(VU.lowVu));
    expect(meter).toHaveAttribute('aria-valuemax', String(VU.highVu));
    // At rest the needle is on its peg, under the scale's first mark.
    expect(meter).toHaveAttribute('aria-valuetext', 'Under −20 VU');
    expect(turned()).toBeCloseTo(VU.zeroDeg, 2);
  });

  it('⛔ a tone at the reference swings the needle to the 0 VU mark, and says 0 VU', () => {
    render(<VuMeter label="Vocal" slot={0} referenceDb={-18} testId="vu" />);
    level(sine(-18));
    for (let at = 0; at < 300; at += 1) frame();
    const zero = VU.marks.find((mark) => mark.vu === 0);
    expect(zero).toBeDefined();
    expect(turned()).toBeCloseTo(zero?.deg ?? Number.NaN, 1);
    const meter = screen.getByTestId('vu');
    expect(meter).toHaveAttribute('aria-valuenow', '0.0');
    expect(meter).toHaveAttribute('aria-valuetext', '0.0 VU');
  });

  it('⛔ every printed mark is where the needle points for that level', () => {
    // ⚠ The art and the code share one table: a mark's angle in `meters.json`
    // is the angle the code turns the needle to for that many VU.
    for (const mark of VU.marks) {
      expect(vuAngle(10 ** (mark.vu / 20))).toBeCloseTo(mark.deg, 3);
    }
    expect(vuAngle(0)).toBeCloseTo(VU.zeroDeg, 6);
    expect(vuAngle(VU_PEG)).toBeCloseTo(VU.pegDeg, 6);
    expect(vuAngle(99)).toBe(VU.pegDeg);
  });

  it('⛔ the reference level moves the zero: the same tone reads 4 VU lower against −14', () => {
    render(<VuMeter label="Vocal" slot={0} referenceDb={-14} testId="vu" />);
    level(sine(-18));
    for (let at = 0; at < 300; at += 1) frame();
    expect(screen.getByTestId('vu')).toHaveAttribute('aria-valuetext', '−4.0 VU');
  });

  it('⛔ takes 300 ms to get there: at 100 ms the needle is still on its way', () => {
    render(<VuMeter label="Vocal" slot={0} referenceDb={-18} testId="vu" />);
    level(sine(-18));
    const zero = VU.marks.find((mark) => mark.vu === 0)?.deg ?? Number.NaN;
    for (let at = 0; at < 6; at += 1) frame();
    // ⚠ Six frames, 96 ms: well short of the mark.
    expect(turned()).toBeLessThan(zero - 15);
    for (let at = 0; at < 13; at += 1) frame();
    // 304 ms: within a degree of it.
    expect(Math.abs(turned() - zero)).toBeLessThan(1);
  });

  it('⛔ asks for no frame at rest, none once it has arrived, and wakes when the level moves', () => {
    // ⚠ `data-moving` is written exactly where the meter's loop starts and
    // ends, so `false` is this meter asking for no frames (the snapshot
    // poller, which every meter shares, asks for its own).
    render(<VuMeter label="Vocal" slot={0} referenceDb={-18} testId="vu" />);
    const meter = screen.getByTestId('vu');
    expect(meter).toHaveAttribute('data-moving', 'false');
    level(sine(-18));
    expect(meter).toHaveAttribute('data-moving', 'true');
    for (let at = 0; at < 400; at += 1) frame();
    expect(meter).toHaveAttribute('data-moving', 'false');
    // ⚠ The same level again is no news.
    level(sine(-18));
    expect(meter).toHaveAttribute('data-moving', 'false');
    level(0);
    expect(meter).toHaveAttribute('data-moving', 'true');
    for (let at = 0; at < 400; at += 1) frame();
    expect(meter).toHaveAttribute('data-moving', 'false');
    expect(turned()).toBeCloseTo(VU.zeroDeg, 2);
  });

  it('a strip the engine is not reporting rests on its peg', () => {
    render(<VuMeter label="Vocal" slot={null} referenceDb={-18} testId="vu" />);
    level(sine(-6));
    expect(screen.getByTestId('vu')).toHaveAttribute('data-moving', 'false');
    expect(turned()).toBeCloseTo(VU.zeroDeg, 2);
  });
});
