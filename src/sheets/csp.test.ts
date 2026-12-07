/**
 * ⛔⛔ **WHAT THE ENGRAVER ASKS OF THE SHIPPED CSP: NOTHING** — Phase M4, TASK-391 (the stage's
 * own check, `src/stage/csp.test.ts`, TASK-371).
 *
 * VexFlow 4.2.5's Bravura entry carries its fonts **as data inside the script**: every glyph an
 * outline the context draws as a path, the text fonts' metrics a table. The words on a sheet are
 * the context's own `fillText` in the system's serif and sans-serif. So an engraving fetches
 * nothing, loads no font face, starts no worker and evaluates no string — which is what the
 * shipped CSP allows (`src-tauri/tauri.conf.json`, unchanged by the sheets), and charter rule 3's
 * *no network traffic from the app*.
 *
 * ⚠ VexFlow can fetch web fonts — `Font.loadWebFonts()`, from a CDN — but only when called, and
 * nothing here calls it: this engraves real sheets with every door a fetch could go through
 * watched, and reads the sources for a call.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';

import { engraveSvg, scoreInput, sheetView, trackInput } from './engraver';
import { PAPER } from './look';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';

const ROOT = join(__dirname, '..', '..');
const CONF = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8')) as {
  app: { security: { csp: string } };
};
const CSP = new Map(
  CONF.app.security.csp
    .split(';')
    .map((directive) => directive.trim().split(/\s+/))
    .filter((words) => words[0])
    .map(([name, ...sources]) => [name!, sources]),
);

const fetches = vi.fn();
const faces = vi.fn();
const workers = vi.fn();
beforeAll(() => {
  vi.stubGlobal('fetch', fetches);
  vi.stubGlobal('FontFace', faces);
  vi.stubGlobal('Worker', workers);
});
afterAll(() => vi.unstubAllGlobals());

const maps: SongMaps = {
  ppq: 960,
  title: 'Quiet',
  tempos: [{ tick: 0, bpm: 90, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 3, denominator: 4 }],
  keys: [{ tick: 0, root: 2, scale: 'major' }],
  markers: [{ tick: 0, name: 'A', color: 0 }],
};
const sheet = (pitch: number): TrackSheet => ({
  name: `Line ${pitch}`,
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes: [0, 960, 1920].map((t, i) => ({
    id: i,
    startTick: t,
    lenTicks: 960,
    pitch: pitch + i,
    vel: 90,
    slideTo: null,
    slideMs: null,
  })),
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [[0, 'D']],
  lyrics: null,
});
const words = {
  pageLabel: (n: number, t: number) => `PAGE ${n}/${t}`,
  detail: () => '',
  untitled: '',
  score: 'Score',
  lead: 'Lead',
};

describe('⛔⛔ the engraver and the shipped CSP (TASK-391)', () => {
  it('fetches nothing, loads no font face and starts no worker, on SVG and on canvas', () => {
    const tracks = [
      { trackId: 'a', sheet: sheet(62) },
      { trackId: 'b', sheet: sheet(43) },
    ];
    engraveSvg(trackInput(tracks[0]!, maps, words, PAPER));
    engraveSvg(scoreInput(tracks, maps, words, PAPER));
    sheetView(trackInput(tracks[1]!, maps, words, PAPER), 600, PAPER);
    expect(fetches).not.toHaveBeenCalled();
    expect(faces).not.toHaveBeenCalled();
    expect(workers).not.toHaveBeenCalled();
  });

  it('never calls VexFlow’s web-font loader, and evaluates no string', () => {
    const vexflow = join(ROOT, 'node_modules', 'vexflow', 'build', 'esm', 'src');
    const font = readFileSync(join(vexflow, 'font.js'), 'utf8');
    // The loader is there, and only the loader uses FontFace: nothing of the sheets calls it.
    expect(font).toContain('loadWebFonts');
    for (const file of ['engrave.ts', 'tab.ts', 'engraver.ts', 'highlight.ts', 'ink.ts']) {
      expect(readFileSync(join(__dirname, file), 'utf8'), file).not.toMatch(/loadWebFonts?\(/);
    }
  });

  it('is allowed it all by the shipped CSP as it stands: no eval, no other origin, its own fonts', () => {
    expect(CSP.get('script-src')).not.toContain("'unsafe-eval'");
    expect(CSP.get('font-src')).toEqual(["'self'"]);
    expect(CSP.get('connect-src')).not.toContain('*');
  });
});
