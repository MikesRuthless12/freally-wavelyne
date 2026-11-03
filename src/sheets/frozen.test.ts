/**
 * ⛔⛔ **THE ENGRAVER UNDER THIS APP'S FROZEN PROTOTYPE** — Phase M4, TASK-391 (the stage's own
 * rule, `src/stage/frozen.test.ts`, TASK-371).
 *
 * `src-tauri/tauri.conf.json` sets `app.security.freezePrototype`: before the page's first script
 * Tauri runs `Object.freeze(Object.prototype)`, and from then on an assignment to a property every
 * object inherits — `toString`, `valueOf`, `constructor` — on an ordinary object throws in strict
 * code. Reticle's SDK died exactly so, silently (`CLAUDE.md`); a VexFlow that died so would be a
 * Sheets panel of blank paper and a green suite.
 *
 * ⛔ **So nothing of VexFlow's or the sheets' is imported at the top of this file** — a static
 * import is evaluated before the first line runs, before the freeze. Each is imported inside a
 * test, after it: VexFlow's Bravura entry, every module of the sheets', and then real sheets
 * engraved — a track's staff with words, a guitar over its TAB with diagrams and strums, the drums
 * with their sticking, a full score — on SVG and on the recorded canvas the desk paints from.
 *
 * ⚠ The runner's source-mapped stacks cannot run under the freeze (the stage's note says why), so
 * they are switched off in this file; Vitest runs each file in a process of its own, and the
 * freeze ends with it.
 */

import { describe, expect, it } from 'vitest';

import type { PlayedNote } from '../bindings/score';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';

// ⛔ Tauri's own line, before anything of VexFlow's or the sheets' has been evaluated.
Object.freeze(Object.prototype);
// ⚠ The runner's source-mapped stacks, which cannot run under it.
(Error as { prepareStackTrace?: unknown }).prepareStackTrace = undefined;

/** Every module of the sheets' own — not their tests — each loaded on first ask. */
const MODULES = import.meta.glob(['./**/*.ts', '!./**/*.test.ts', '!./test/**']);

const maps: SongMaps = {
  ppq: 960,
  title: 'Frozen',
  tempos: [{ tick: 0, bpm: 100, curve: 'instant' }],
  metres: [
    { tick: 0, numerator: 4, denominator: 4 },
    { tick: 3840, numerator: 7, denominator: 8 },
  ],
  keys: [{ tick: 0, root: 7, scale: 'major' }],
  markers: [{ tick: 0, name: 'Verse', color: 0 }],
};

const note = (id: number, startTick: number, pitch: number, lenTicks = 480): PlayedNote => ({
  id,
  startTick,
  lenTicks,
  pitch,
  vel: 90,
  slideTo: null,
  slideMs: null,
});

const sheet = (notes: PlayedNote[], more: Partial<TrackSheet> = {}): TrackSheet => ({
  name: 'Track',
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes,
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [],
  lyrics: null,
  ...more,
});

describe('⛔⛔ the engraver under the frozen prototype (TASK-391)', () => {
  it('is frozen as Tauri freezes it — and a write to it throws here (the control)', () => {
    expect(Object.isFrozen(Object.prototype)).toBe(true);
    const planted: Record<string, unknown> = {};
    expect(() => {
      planted.toString = () => 'error';
    }).toThrow(TypeError);
  });

  it(
    'evaluates VexFlow’s Bravura entry and every module of the sheets',
    { timeout: 60_000 },
    async () => {
      const vexflow = await import('vexflow/bravura');
      expect(typeof vexflow.Flow.Stave).toBe('function');
      expect(Object.keys(MODULES)).toContain('./engraver.ts');
      for (const [path, load] of Object.entries(MODULES)) {
        await expect(load(), path).resolves.toBeTruthy();
      }
    },
  );

  it(
    'engraves a staff with words, a TAB, the drums and a score, on SVG and on the recorded canvas',
    { timeout: 60_000 },
    async () => {
      const sheets = await import('./engraver');
      const { engrave } = await import('./engrave');
      const { PAPER: look } = await import('./look');
      const { Flow } = await import('vexflow/bravura');
      const words = {
        pageLabel: (n: number, total: number) => `PAGE ${n}/${total}`,
        detail: () => 'G major',
        untitled: 'Untitled',
        score: 'Full score',
        lead: 'Lead sheet',
      };
      const melody = [0, 480, 960, 1440, 3840, 4320].map((t, i) => note(i, t, 67 + i));
      const sung = {
        trackId: 'm',
        sheet: sheet(melody, {
          name: 'Vox',
          lyrics: {
            id: 'l',
            linkedTrackId: 'm',
            name: 'Words',
            lines: [{ startTick: 0, endTick: 3840, text: 'hel-lo the world', syllables: [] }],
          },
        }),
      };
      const guitar = {
        trackId: 'g',
        sheet: sheet(
          [40, 47, 52, 55].map((p, i) => note(10 + i, 0, p, 1920)),
          {
            name: 'Guitar',
            family: 'guitar',
            plays: 'chords',
            strings: 6,
            frets: [0, 2, 2, 0].map((fret, string) => ({
              noteId: 10 + string,
              startTick: 0,
              lenTicks: 1920,
              string,
              fret,
              finger: fret ? 2 : 0,
              barreTo: null,
              technique: 'pick',
              slideFrom: null,
            })),
            strokes: [{ tick: 0, strings: [0, 1, 2, 3], direction: 'down', by: 'pick', vel: 90 }],
          },
        ),
      };
      const drums = {
        trackId: 'd',
        sheet: sheet([note(20, 0, 36, 60), note(21, 480, 42, 60)], {
          name: 'Kit',
          family: 'drums',
          plays: null,
          kit: {
            events: [
              { noteId: 20, limb: 'rightFoot', layered: [] },
              { noteId: 21, limb: 'rightHand', layered: [] },
            ],
            hats: [],
            implement: 'sticks',
            doublePedal: false,
            notOnKit: [],
            unplayable: [],
          } as never,
        }),
      };
      const inputs = [
        sheets.trackInput(sung, maps, words, look),
        sheets.trackInput(guitar, maps, words, look),
        sheets.trackInput(drums, maps, words, look),
        sheets.scoreInput([sung, guitar, drums], maps, words, look),
        sheets.leadInput(sung, guitar, maps, words, look),
      ];
      for (const input of inputs) {
        const { pages, engraved } = sheets.engraveSvg(input);
        expect(pages.length, input.partName).toBe(engraved.pages);
        expect(pages[0], input.partName).toContain('<svg');
        // And on the recorded canvas the desk and the reader paint from.
        const recorded: InstanceType<typeof sheets.RecordedPage>[] = [];
        engrave(input, (page) => {
          recorded[page] = new sheets.RecordedPage();
          return new Flow.CanvasContext(recorded[page].context);
        });
        expect(recorded.length, input.partName).toBe(engraved.pages);
      }
    },
  );
});
