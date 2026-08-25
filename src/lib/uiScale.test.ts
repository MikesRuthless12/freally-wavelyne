/**
 * § F-35's scale factor.
 *
 * ⛔ **`resize_scale_single_source`** is the one that matters, and it is the
 * last test in this file: *"One factor, one place. A second scaling mechanism
 * somewhere else is how two controls in the same row end up different
 * heights."* It is not a claim a reviewer can hold in their head across a
 * codebase, so it is a scan.
 */

import { readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

import { walk } from '../test/files';
import { fireResize } from '../test/resize';

import {
  DESIGN_WIDTH,
  MAX_SCALE,
  MIN_SCALE,
  SCALE_PROPERTY,
  TYPE_RATE,
  TYPE_SCALE_PROPERTY,
  applyScale,
  holdReflow,
  releaseReflow,
  scaleFor,
  typeScaleFor,
} from './uiScale';

const SRC = join(__dirname, '..');

afterEach(() => {
  document.body.removeAttribute('data-dragging');
});

describe('the scale factor', () => {
  it('is exactly 1 at the width the interface was drawn at', () => {
    expect(scaleFor(DESIGN_WIDTH)).toBe(1);
  });

  it('clamps rather than running away at either end', () => {
    // ⛔ Unclamped, a 3840 px window would give 2.67 — controls the size of a
    // thumb — and a 640 px one 0.44, which is below the point a knob can be
    // gripped at all. § F-35: below the minimum, reflow rather than shrink.
    expect(scaleFor(3840)).toBe(MAX_SCALE);
    expect(scaleFor(640)).toBe(MIN_SCALE);
    expect(scaleFor(1920)).toBeGreaterThan(1);
    expect(scaleFor(1280)).toBeLessThan(1);
  });

  it('answers 1 for a width that is not a width', () => {
    // A `ResizeObserver` on a display:none element reports 0, and NaN reaches
    // here from a container that has not been laid out yet. Neither is a reason
    // to make every control zero-sized.
    for (const nonsense of [0, -100, Number.NaN, Number.POSITIVE_INFINITY]) {
      expect(scaleFor(nonsense), String(nonsense)).toBe(1);
    }
  });

  it('scales type more slowly than geometry', () => {
    // ⛔ The whole reason there are two numbers. At the same rate, a 4K display
    // gets labels a third bigger than they were drawn and the interface reads
    // as a zoomed screenshot.
    const geometry = MAX_SCALE;
    const type = typeScaleFor(geometry);
    expect(type).toBeLessThan(geometry);
    expect(type).toBeCloseTo(1 + (geometry - 1) * TYPE_RATE, 6);
    // …and it moves in the same direction, or a wide window would shrink text.
    expect(typeScaleFor(MIN_SCALE)).toBeLessThan(1);
    expect(typeScaleFor(1)).toBe(1);
  });
});

describe('publishing the factor', () => {
  it('writes both properties onto the element', () => {
    // ⚠ Three decimal places. `1920 / 1440` is 1.3333… and writing all
    // seventeen digits of it into a custom property makes every resize a new
    // string, which defeats the "has it changed?" check below.
    const round = (value: number) => String(Math.round(value * 1000) / 1000);
    const element = document.createElement('div');
    expect(applyScale(element, 1920)).toBe(true);
    expect(element.style.getPropertyValue(SCALE_PROPERTY)).toBe(round(scaleFor(1920)));
    expect(element.style.getPropertyValue(TYPE_SCALE_PROPERTY)).toBe(
      round(typeScaleFor(Math.round(scaleFor(1920) * 1000) / 1000)),
    );
  });

  it('does nothing when the answer has not changed', () => {
    // ⚠ A `ResizeObserver` fires on every sub-pixel of a drag. Rewriting an
    // identical custom property invalidates style for the whole subtree, sixty
    // times a second, for no change at all.
    const element = document.createElement('div');
    expect(applyScale(element, 1920)).toBe(true);
    expect(applyScale(element, 1920)).toBe(false);
    // A sub-pixel change quantises to the same three decimals and is skipped…
    expect(applyScale(element, 1920.1)).toBe(false);
    // …a real one is not.
    expect(applyScale(element, 1600)).toBe(true);
  });
});

describe('§ F-35: one factor, one place', () => {
  const files = walk(SRC).map((file) => ({
    path: relative(SRC, file),
    code: file.endsWith('.png') ? '' : readFileSync(file, 'utf8'),
  }));

  it('finds files to scan at all', () => {
    expect(files.length).toBeGreaterThan(10);
  });

  it('declares the fallback in exactly one stylesheet', () => {
    // ⛔ A second `--ui-scale: …` in a component stylesheet would win or lose by
    // cascade order, and which one it did would depend on import order — the
    // kind of bug that moves when you look at it.
    const declaring = files
      .filter(({ path, code }) => path.endsWith('.css') && /--ui-scale\s*:/.test(code))
      .map(({ path }) => path.replaceAll('\\', '/'));
    expect(declaring).toEqual(['styles/tokens.css']);
  });

  it('assigns the property from exactly one module', () => {
    const assigning = files
      .filter(
        ({ path, code }) =>
          /\.(ts|tsx)$/.test(path) &&
          !/uiScale\.(test\.)?ts$/.test(path) &&
          code.includes(`'${SCALE_PROPERTY}'`),
      )
      .map(({ path }) => path.replaceAll('\\', '/'));
    expect(
      assigning,
      `only src/lib/uiScale.ts may name ${SCALE_PROPERTY}:\n${assigning.join('\n')}`,
    ).toEqual([]);
  });
});

describe('§ F-35: never reflow mid-drag', () => {
  it('holds the recomputation until the pointer comes up', async () => {
    // ⛔ A knob under the hand that jumps because the window changed shape is a
    // parameter the user did not set — and in a DAW that is a value they may not
    // notice until playback. The splitter sets `data-dragging` for the length of
    // its drag; this is the other end of that contract.
    const { observeScale } = await import('./uiScale');
    const element = document.createElement('div');
    document.body.append(element);
    const stop = observeScale(element);

    fireResize(element, 1200);
    const held = element.style.getPropertyValue(SCALE_PROPERTY);
    expect(held).toBe(String(Math.round(scaleFor(1200) * 1000) / 1000));

    document.body.setAttribute('data-dragging', 'splitter');
    fireResize(element, 1920);
    expect(element.style.getPropertyValue(SCALE_PROPERTY), 'the factor changed during a drag').toBe(
      held,
    );

    // ⚠ …and the deferred width is not lost. Dropping it would leave the
    // interface scaled for the size the window used to be, until the next
    // resize — which on a maximise-then-release is never.
    document.body.removeAttribute('data-dragging');
    window.dispatchEvent(new Event('pointerup'));
    expect(element.style.getPropertyValue(SCALE_PROPERTY)).toBe(
      String(Math.round(scaleFor(1920) * 1000) / 1000),
    );

    stop();
    element.remove();
  });

  it('stops listening when it is disconnected', async () => {
    const { observeScale } = await import('./uiScale');
    const element = document.createElement('div');
    document.body.append(element);
    const stop = observeScale(element);
    fireResize(element, 1200);
    const last = element.style.getPropertyValue(SCALE_PROPERTY);

    stop();
    fireResize(element, 1920);
    expect(element.style.getPropertyValue(SCALE_PROPERTY), 'the observer outlived it').toBe(last);
    element.remove();
  });
});

describe('the reflow lock is counted, not a flag', () => {
  it('⛔ one drag ending does not release a lock another drag still holds', () => {
    // ⛔ THE test. Two pointers can be down at once — a pen and a mouse, or two
    // fingers — and with a bare attribute the first to come up cleared the
    // lock the other still held, so the window reflowed under a hand that was
    // still dragging. That is the exact failure § F-35 forbids, arriving by the
    // mechanism meant to prevent it.
    holdReflow('control');
    holdReflow('splitter');
    releaseReflow();
    expect(document.body.hasAttribute('data-dragging')).toBe(true);
    releaseReflow();
    expect(document.body.hasAttribute('data-dragging')).toBe(false);
  });

  it('does not go negative when something releases twice', () => {
    // A pointercancel followed by a pointerup is a real sequence. Without the
    // floor, the count goes to −1 and the *next* drag never locks at all.
    holdReflow('control');
    releaseReflow();
    releaseReflow();
    holdReflow('splitter');
    expect(document.body.getAttribute('data-dragging')).toBe('splitter');
    releaseReflow();
    expect(document.body.hasAttribute('data-dragging')).toBe(false);
  });

  it('holds the scale recomputation for as long as any drag is up', async () => {
    const { observeScale } = await import('./uiScale');
    const element = document.createElement('div');
    document.body.append(element);
    const stop = observeScale(element);

    fireResize(element, 1200);
    const held = element.style.getPropertyValue(SCALE_PROPERTY);

    holdReflow('control');
    holdReflow('splitter');
    fireResize(element, 2560);

    // ⛔ The knob is still down. The splitter coming up is not the last release.
    releaseReflow();
    window.dispatchEvent(new Event('pointerup'));
    expect(element.style.getPropertyValue(SCALE_PROPERTY), 'reflowed mid-drag').toBe(held);

    releaseReflow();
    window.dispatchEvent(new Event('pointerup'));
    expect(element.style.getPropertyValue(SCALE_PROPERTY)).toBe(
      String(Math.round(scaleFor(2560) * 1000) / 1000),
    );

    stop();
    element.remove();
  });
});
