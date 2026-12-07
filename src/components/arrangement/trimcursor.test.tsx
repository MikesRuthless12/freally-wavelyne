/**
 * ⛔⛔ **THE TRIM BRACKETS** — owner, 2026-09-16: *"if you go to the left side of
 * a midi/audio clip, can you ensure that mouse cursor is this `[` and when you
 * are on the right side of a midi/audio clip that the mouse cursor is this `]`
 * for resizing"*.
 *
 * ⚠ **jsdom computes no cursor**, so this asserts the two halves separately and
 * says so rather than pretending to check a pixel:
 *
 * 1. the surface carries `data-edge` exactly where a trim would happen, driven
 *    by the SAME `hitTest` the press uses; and
 * 2. the stylesheet turns that attribute into a bracket **with a standard
 *    fallback behind it**.
 *
 * ⛔ **The fallback is the half most worth gating.** ▶ A custom cursor is
 * ignored by a browser that will not load the image, by a platform that refuses
 * the size, and by a high-contrast mode. Without `ew-resize` after the comma the
 * edge would then show the default ARROW — which says the clip cannot be resized
 * at all, strictly worse than before this feature existed.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';

import { resetArrangementForTest, setCanvasWidth, useArrangement } from '../../state/arrangement';
import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

import { EDGE_GRAB } from './layout';
import { Timeline } from './Timeline';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const LEFT = 200;
const TOP = 100;
/** ⚠ The fixture's zoom, so a tick can be turned into an x by hand. */
const PIXELS_PER_TICK = 0.05;

function track(id: string, kind: string): ArrangementTrack {
  return {
    id,
    kind,
    name: id,
    color: 0,
    height: 100,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 1,
    drumKit: false,
    comp: [],
  };
}

function clip(id: string, trackId: string, content: string): ArrangementClip {
  return {
    id,
    trackId,
    startTick: 0,
    // ⚠ Four bars, so the clip is far wider than three grab targets and its
    // three zones genuinely exist — see `hitTest`.
    lengthTicks: FIXTURE_BAR * 4,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content,
    sourceId: `${id}-source`,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

/** Where the four-bar clip's right edge falls, in surface pixels. */
const RIGHT_EDGE = FIXTURE_BAR * 4 * PIXELS_PER_TICK;

function surface(kind: string): HTMLElement {
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [track('t1', kind)] }),
      clips: [clip('c1', 't1', kind)],
      pixelsPerTick: PIXELS_PER_TICK,
    });
  });
  act(() => {
    render(<Timeline />);
  });
  const canvas = screen.getByTestId('arrangement-canvas');
  canvas.getBoundingClientRect = () =>
    ({
      left: LEFT,
      top: TOP,
      width: 800,
      height: 400,
      right: LEFT + 800,
      bottom: TOP + 400,
      x: LEFT,
      y: TOP,
    }) as DOMRect;
  return canvas;
}

/** Moves the pointer to a point on the surface and answers what it became. */
function hoverAt(canvas: HTMLElement, x: number, y: number): string | undefined {
  fireEvent.pointerMove(canvas, { clientX: LEFT + x, clientY: TOP + y });
  return canvas.dataset.edge;
}

/**
 * ⚠ Below the fade corner. `hitTest` gives the top `FADE_GRAB` pixels of a
 * clip's corners to the FADE handles, and a bracket there would promise a trim
 * that grabbing there does not perform.
 */
const BELOW_THE_FADE = 60;

beforeEach(() => {
  resetArrangementForTest();
  setCanvasWidth(800);
});

describe('the trim brackets', () => {
  it('⛔ marks the LEFT edge of a MIDI clip', () => {
    const canvas = surface('midi');
    expect(hoverAt(canvas, 1, BELOW_THE_FADE)).toBe('start');
  });

  it('⛔ marks the RIGHT edge of a MIDI clip', () => {
    const canvas = surface('midi');
    expect(hoverAt(canvas, RIGHT_EDGE - 1, BELOW_THE_FADE)).toBe('end');
  });

  it('⛔ marks both edges of an AUDIO clip too', () => {
    // ▶ The owner asked for *"midi/audio"*, and the two take different paths
    // through the drawing — but exactly one through `hitTest`, which is the
    // point. A gate over only one of them would not notice a kind check
    // creeping in.
    const canvas = surface('audio');
    expect(hoverAt(canvas, 1, BELOW_THE_FADE)).toBe('start');
    expect(hoverAt(canvas, RIGHT_EDGE - 1, BELOW_THE_FADE)).toBe('end');
  });

  it('⛔ marks NOTHING over the middle of a clip', () => {
    // The negative control. Without it every assertion above passes on a
    // handler that sets `start` wherever the pointer goes.
    const canvas = surface('midi');
    expect(hoverAt(canvas, RIGHT_EDGE / 2, BELOW_THE_FADE)).toBeUndefined();
  });

  it('⛔ marks nothing over empty track space', () => {
    const canvas = surface('midi');
    expect(hoverAt(canvas, RIGHT_EDGE + 50, BELOW_THE_FADE)).toBeUndefined();
  });

  it('⛔ CLEARS the mark when the pointer moves off the edge', () => {
    // ⚠ A bracket that outlived the edge it was about would tell a producer
    // they can trim in the middle of a clip, where a press MOVES it instead.
    const canvas = surface('midi');
    expect(hoverAt(canvas, 1, BELOW_THE_FADE)).toBe('start');
    expect(hoverAt(canvas, RIGHT_EDGE / 2, BELOW_THE_FADE)).toBeUndefined();
  });

  it('⛔ clears the mark when the pointer LEAVES the surface', () => {
    const canvas = surface('midi');
    expect(hoverAt(canvas, 1, BELOW_THE_FADE)).toBe('start');
    fireEvent.pointerLeave(canvas);
    expect(canvas.dataset.edge).toBeUndefined();
  });

  it('⚠ the grab target is the one `hitTest` uses, not a second opinion', () => {
    // ▶ A bracket shown somewhere the drag does not trim is worse than no
    // bracket: it is a promise the product breaks. ⚠ So the boundary is
    // asserted at `EDGE_GRAB` itself rather than at some pixel that happens to
    // work today.
    const canvas = surface('midi');
    expect(hoverAt(canvas, EDGE_GRAB, BELOW_THE_FADE)).toBe('start');
    expect(hoverAt(canvas, EDGE_GRAB + 1, BELOW_THE_FADE)).toBeUndefined();
  });
});

describe('what the stylesheet does with the mark', () => {
  const css = readFileSync(join(__dirname, '..', '..', 'styles', 'arrangement.css'), 'utf8');

  /** One rule's declaration block, by selector. */
  function ruleFor(selector: string): string {
    const at = css.indexOf(selector);
    expect(at, `${selector} is not in arrangement.css`).toBeGreaterThanOrEqual(0);
    return css.slice(at, css.indexOf('}', at));
  }

  it('⛔ draws a bracket for each edge', () => {
    // ⚠ `M16 5 H9 V19 H16` is a `[` and `M8 5 H15 V19 H8` is a `]` — the stem
    // on the left for one and on the right for the other. A gate that only
    // checked "there is a cursor url" would pass on two identical brackets.
    expect(ruleFor(".wavelyne-arr-canvas[data-edge='start']")).toContain('M16 5 H9 V19 H16');
    expect(ruleFor(".wavelyne-arr-canvas[data-edge='end']")).toContain('M8 5 H15 V19 H8');
  });

  it('⛔⛔ keeps a standard cursor BEHIND each bracket', () => {
    // ▶ The half most worth gating. Without the fallback, a platform that will
    // not load the image shows the default arrow — which says the clip cannot
    // be resized at all.
    for (const edge of ['start', 'end']) {
      const rule = ruleFor(`.wavelyne-arr-canvas[data-edge='${edge}']`);
      expect(rule, `the ${edge} bracket has no fallback cursor`).toMatch(/,\s*ew-resize/);
    }
  });

  it('⛔ puts the hotspot on the bracket’s stem, not its centre', () => {
    // ⚠ 9 px in on `[` and 15 px in on `]`, so the upright sits exactly on the
    // clip edge the drag will move. A centred hotspot points a producer at a
    // tick they are not about to grab.
    expect(ruleFor(".wavelyne-arr-canvas[data-edge='start']")).toMatch(/"\)\s*9 12/);
    expect(ruleFor(".wavelyne-arr-canvas[data-edge='end']")).toMatch(/"\)\s*15 12/);
  });

  it('⛔ lets an ARMED TOOL outrank the edge', () => {
    // ▶ The blade cuts and the pencil draws wherever they are pressed,
    // including on a clip's edge — so a trim bracket there would promise a
    // gesture the press will not make.
    expect(css).toContain("[data-tool='blade'][data-edge]");
    expect(css).toContain("[data-tool='draw'][data-edge]");
    // ⚠ And they must come AFTER the two edge rules: same specificity, later
    // wins, so ordering is the whole mechanism.
    expect(css.indexOf("[data-tool='blade'][data-edge]")).toBeGreaterThan(
      css.indexOf(".wavelyne-arr-canvas[data-edge='start']"),
    );
  });
});
