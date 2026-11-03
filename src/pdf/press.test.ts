/**
 * ⛔ **An engraved page made a picture's document** (TASK-396): the engraver's real `<svg>` page
 * (`engraveSvg`, VexFlow in jsdom), parsed inert and written back as XML an image decoder takes —
 * its namespace declared, its `viewBox` the page's, its size the print's, no screen size inline.
 *
 * ⚠ jsdom decodes no image and has no canvas: the drawing itself is the release window's
 * (`@export.pdf`).
 */

import { describe, expect, it } from 'vitest';

import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';
import { engraveSvg, sheetWords, trackInput } from '../sheets/engraver';
import i18n from '../i18n';
import { PRINT_LOOK } from './book';
import { PRINT_H, PRINT_W } from './cover';
import { printableSvg } from './press';

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Café & <Bar>',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [],
};
const SHEET: TrackSheet = {
  name: 'Lead & "Hook"',
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes: [0, 960, 1920, 2880].map((tick, id) => ({
    id,
    startTick: tick,
    lenTicks: 960,
    pitch: 60 + id,
    vel: 90,
    slideTo: null,
    slideMs: null,
  })),
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [],
  lyrics: null,
};

describe('⛔ an engraved page as a picture’s document', () => {
  const { pages } = engraveSvg(
    trackInput({ trackId: 't', sheet: SHEET }, MAPS, sheetWords(i18n.t.bind(i18n)), PRINT_LOOK),
  );

  it('is XML an image decoder takes: its namespace, its viewBox, the print’s size', () => {
    expect(pages.length).toBeGreaterThan(0);
    const xml = printableSvg(pages[0]!, PRINT_W, PRINT_H);
    const doc = new DOMParser().parseFromString(xml, 'image/svg+xml');
    expect(doc.querySelector('parsererror')).toBeNull();
    const svg = doc.documentElement;
    expect(svg.namespaceURI).toBe('http://www.w3.org/2000/svg');
    expect(svg.getAttribute('width')).toBe(String(PRINT_W));
    expect(svg.getAttribute('height')).toBe(String(PRINT_H));
    expect(svg.getAttribute('viewBox')).toMatch(/^0 0 /);
    expect(svg.hasAttribute('style')).toBe(false);
    // The words on it survive, escaped as XML wants them.
    expect(svg.textContent).toContain('Lead & "Hook"');
    expect(xml).toContain('Lead &amp;');
  });

  it('gives a page that names no viewBox the engraver’s page', () => {
    const xml = printableSvg('<svg width="600" height="848"><rect/></svg>', 100, 141);
    expect(xml).toContain('viewBox="0 0 600 848"');
    expect(xml).toContain('xmlns="http://www.w3.org/2000/svg"');
  });

  it('refuses markup with no page in it', () => {
    expect(() => printableSvg('<div>no page</div>', 1, 1)).toThrow(/no <svg>/);
  });
});
