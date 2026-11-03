/**
 * ⛔ **An engraving a step at a time, and measured once for its music** (Phase M4's `/simplify`,
 * EFF#5 and EFF#6): `engraving` stops after setting the systems out, after measuring their ink and
 * after each page, and ends on exactly what `engrave` makes at once; the same music, keyed
 * (`SheetInput.musicKey`), is measured once whatever its colours.
 */
import { Flow } from 'vexflow/bravura';
import { describe, expect, it, vi } from 'vitest';

import type * as InkModule from './ink';
import { engrave, engraving, type SheetInput } from './engrave';
import { PAGE_H, PAGE_W } from './page';
import { COLOURS, keysSheet, mapsOf, WORDS } from './test/tracks';
import { trackInput } from './track';

/** Every measuring pass: the ink context it measures on. */
const inks = vi.hoisted(() => ({ made: 0 }));
vi.mock('./ink', async (importOriginal) => {
  const real = await importOriginal<typeof InkModule>();
  return {
    ...real,
    inkContext: (reach: (y: number) => void) => {
      inks.made += 1;
      return real.inkContext(reach);
    },
  };
});

/** Sixteen bars of quarters: two pages of a track's sheet. */
const long = (): SheetInput => {
  const notes = Array.from({ length: 64 * 4 }, (_, i) => ({
    id: i,
    startTick: i * 960,
    lenTicks: 960,
    pitch: 60 + (i % 12),
    vel: 90,
    slideTo: null,
    slideMs: null,
  }));
  return trackInput({ trackId: 't', sheet: keysSheet(notes) }, mapsOf(), WORDS, COLOURS);
};

/** A page's markup, VexFlow's running element ids aside (they count every element ever made). */
const page = (holder: HTMLDivElement) => holder.innerHTML.replace(/vf-auto\d+/g, '');

/** SVG pages to draw on, and their holders. */
function svg() {
  const holders: HTMLDivElement[] = [];
  const context = (page: number) => {
    const div = document.createElement('div');
    holders[page] = div;
    const renderer = new Flow.Renderer(div, Flow.Renderer.Backends.SVG);
    renderer.resize(PAGE_W, PAGE_H);
    return renderer.getContext();
  };
  return { holders, context };
}

describe('⛔ an engraving a step at a time (EFF#6)', () => {
  it('stops after setting out, after measuring and after each page — and ends on engrave()’s pages', () => {
    const input = long();
    const whole = svg();
    const map = engrave(input, whole.context);
    expect(map.pages).toBeGreaterThan(1);
    const stepped = svg();
    const steps = engraving(input, stepped.context);
    let stops = 0;
    let result = steps.next();
    while (!result.done) {
      stops += 1;
      result = steps.next();
    }
    // Setting out, measuring, then a stop between each page and the next.
    expect(stops).toBe(2 + map.pages - 1);
    expect(result.value.pages).toBe(map.pages);
    expect(stepped.holders.map(page)).toEqual(whole.holders.map(page));
  });
});

describe('⛔ measured once for its music (EFF#5)', () => {
  it('measures keyed music once, whatever its colours, and sets it the same', () => {
    const input = long();
    const plain = svg();
    engrave(input, plain.context);
    inks.made = 0;
    const first = svg();
    engrave({ ...input, musicKey: 'song-1' }, first.context);
    const dark = svg();
    engrave(
      { ...input, musicKey: 'song-1', colours: { paper: '#20201e', ink: '#f4efe3' } },
      dark.context,
    );
    expect(inks.made).toBe(1);
    expect(first.holders.map(page)).toEqual(plain.holders.map(page));
    expect(dark.holders[0]!.innerHTML).toContain('#20201e');
    // Other music, or none keyed: measured again.
    engrave({ ...input, musicKey: 'song-2' }, svg().context);
    engrave(input, svg().context);
    expect(inks.made).toBe(3);
  });
});
