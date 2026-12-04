/**
 * ⛔⛔ **THE REAL HARDWARE: A PEAK METER'S LEDS** — TASK-679K (the owner, 2026-11-16: *"can you
 * ensure that all my meters and anything else that can use blender to look and feel
 * "ULTRA-REALISTIC" can do so within these apps, across the entire fleet?"*).
 *
 * The fleet's rendered set (`Freally/blender/fader.py`, its `meter` part; `npm run art:fader`)
 * holds one LED in its louvered black mask a tile, unlit and lit, green, yellow and red: a tile
 * one cell and the gap above it tall (the plot kit's ladder, `METER_CELL` and `METER_GAP`), and
 * the same LEDs on their side for a meter that runs across. A page stamps the tiles up the
 * ladder; **the level stays the engine's**: which cells are lit is the page's sum
 * (`meterCells`), never a baked reading, and every meter keeps its figure beside it for a reader
 * who cannot tell tints. The zones (yellow from −12 dBFS, red from −3) are the set's, as
 * `hardware.json` says them.
 */

import { HARDWARE, art } from './art';

export const METER = HARDWARE.meter;

/** A cell's colour, by the level it lights at. */
export type LedZone = 'green' | 'yellow' | 'red';

/** The zone a level is in: red from the set's `redFromDb`, yellow from its `yellowFromDb`. */
export function zoneAt(db: number): LedZone {
  if (db > METER.zones.redFromDb) return 'red';
  if (db > METER.zones.yellowFromDb) return 'yellow';
  return 'green';
}

/**
 * The zone of cell `at` (0 at the foot) of a ladder of `count` cells reading `floor` to `top`
 * dBFS: the level at which it lights (its top edge).
 */
export function zoneOfCell(at: number, count: number, floor: number, top: number): LedZone {
  const share = count <= 0 ? 0 : (at + 1) / count;
  return zoneAt(floor + share * (top - floor));
}

/** A run of cells of one zone: `from` cells up from the foot, `cells` long. */
export interface LedRun {
  readonly zone: LedZone;
  readonly from: number;
  readonly cells: number;
}

/** A ladder of `count` cells as its runs of one zone each, foot first. */
export function ledRuns(count: number, floor: number, top: number): LedRun[] {
  const runs: LedRun[] = [];
  for (let at = 0; at < count; at += 1) {
    const zone = zoneOfCell(at, count, floor, top);
    const last = runs[runs.length - 1];
    if (last !== undefined && last.zone === zone) {
      runs[runs.length - 1] = { ...last, cells: last.cells + 1 };
    } else {
      runs.push({ zone, from: at, cells: 1 });
    }
  }
  return runs;
}

/** The set's file for a cell: lit or not, its zone, up the ladder or `across` it. */
export function ledFile(lit: boolean, zone: LedZone, across = false): string {
  const tiles = across ? METER.cell.across : METER.cell.tiles;
  return (lit ? tiles.on : tiles.off)[zone];
}

/** A cell's tile as a CSS value: the active theme's render (`art`). */
export function ledTile(lit: boolean, zone: LedZone, across = false): string {
  return art(ledFile(lit, zone, across));
}

/**
 * ⚠ A cell's tile as an address, for an SVG `<image>` (which takes no `var()`). The set renders
 * its LEDs in one studio for both variants, so the tiles are the same bytes in both
 * (`led.test.ts` holds it): the dark folder's serves either theme.
 */
export function ledTileUrl(lit: boolean, zone: LedZone, across = false): string {
  return `/ui/fader/dark/${ledFile(lit, zone, across)}`;
}
