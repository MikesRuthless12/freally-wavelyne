/**
 * ⛔⛔ **THE CROSS-SECTION RESTS WHEN NOTHING SOUNDS** — TASK-679D. Its live picture was drawn
 * on every frame for as long as it was open (234 a second on the owner's 240 Hz screen, measured
 * on the release build with the device silent and the song stopped): the glints twinkle with the
 * level coming out of the device, and with no level there is nothing to twinkle. Now a silent
 * column is drawn until it has settled and then not again, until a level comes, a control moves
 * or the column changes.
 */
import { act, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import { pass, startFacesClock, stopFacesClock } from '../../../test/facesClock';
import { CrossSection } from './CrossSection';
import type * as Scene from './scene';
import { REST_AFTER_FRAMES } from './scene';
import type { Section } from './section';

/** How loud the device is, as the face bank would say. */
let levelOut = 0;
const paint = vi.fn();

vi.mock('../../../lib/paints3d', () => ({ paints3d: () => true }));
vi.mock('../../../state/faces', () => ({
  useLiveFace: () => ({ latest: { levelOut } }),
}));
vi.mock('./scene', async (actual) => ({
  ...(await actual<typeof Scene>()),
  // ⚠ jsdom has no WebGL: the painter is stood in for, and counts what it is asked to paint.
  glPainter: () => ({ paint, dispose: () => undefined }),
}));

const SECTION: Section = {
  thickness: [1, 1, 1, 1],
  worn: [0, 0, 0, 0],
  whole: 4,
  total: 4,
  drill: 0.5,
  weights: [0, 1, 0, 0],
};
const LOOK = { fold: 0, foldCount: 1, fault: 0, throw: 0, width: 0.5 };

function Shown({ look = LOOK, section = SECTION }: { look?: typeof LOOK; section?: Section }) {
  return (
    <CrossSection section={section} look={look} device="d1" drill={50} onDrill={() => undefined} />
  );
}

beforeEach(() => {
  levelOut = 0;
  paint.mockClear();
  startFacesClock();
});

afterEach(() => {
  stopFacesClock();
});

describe('⛔ the cross-section at rest', () => {
  it('⛔ a silent column is drawn until it has settled, and then not again', async () => {
    render(<Shown />);
    await pass(2_000);
    // ⚠ Its first frames, and no more: not the hundred and twenty a loop on every frame paints.
    expect(paint.mock.calls.length).toBeGreaterThan(0);
    expect(paint.mock.calls.length).toBeLessThanOrEqual(REST_AFTER_FRAMES + 2);
    paint.mockClear();
    await pass(2_000);
    expect(paint).not.toHaveBeenCalled();
  });

  it('⛔ a level wakes it, and it draws for as long as the level lasts', async () => {
    const view = render(<Shown />);
    await pass(2_000);
    paint.mockClear();
    levelOut = 0.4;
    view.rerender(<Shown />);
    await pass(1_000);
    // ⚠ A frame for every moment while it sounds: about sixty a second.
    expect(paint.mock.calls.length).toBeGreaterThan(40);
    // And silent again, it settles and rests.
    levelOut = 0;
    view.rerender(<Shown />);
    await pass(2_000);
    paint.mockClear();
    await pass(1_000);
    expect(paint).not.toHaveBeenCalled();
  });

  it('⛔ a control that moves is drawn at once, silent or not', async () => {
    const view = render(<Shown />);
    await pass(2_000);
    paint.mockClear();
    act(() => {
      view.rerender(<Shown look={{ ...LOOK, fold: 0.5 }} />);
    });
    await pass(100);
    expect(paint).toHaveBeenCalled();
    // ⚠ With the fold it was just given.
    const seen = paint.mock.calls.at(-1)?.[1] as { fold: number };
    expect(seen.fold).toBe(0.5);
  });

  it('and a column that changes too', async () => {
    const view = render(<Shown />);
    await pass(2_000);
    paint.mockClear();
    act(() => {
      view.rerender(<Shown section={{ ...SECTION, drill: 0.8 }} />);
    });
    await pass(100);
    expect(paint).toHaveBeenCalled();
  });
});
