/**
 * ⛔ **WHERE A TICK IS ON AN ENGRAVED SHEET** — Phase M4, TASK-391, TASK-397: the measure it falls
 * in, the page it is on, the playhead's x within its measure — pure over the element map
 * (`Engraved`), the one answer the stage's paper, the Sheets reader and the engraver's own words
 * read.
 *
 * ⚠ **Its own module, and no VexFlow in it** (only `engrave.ts`' types, which the build erases):
 * the reader asks it every frame and must not bring the engraver into its chunk (`lazy.test.ts`).
 */

import { lastAtOrBefore } from '../lib/sorted';
import type { Engraved, MeasureBox } from './engrave';

/** What these read of a sheet: its measures, left to right, page after page. */
type Measures = Pick<Engraved, 'measures'>;

/** The measure `tick` falls in (none before the first, nor past the last). */
export function measureAt(engraved: Measures, tick: number): MeasureBox | undefined {
  const { measures } = engraved;
  const at = lastAtOrBefore(measures, tick, (m) => m.start);
  const measure = at < 0 ? undefined : measures[at];
  return measure && tick < measure.end ? measure : undefined;
}

/** ⛔ The measure `tick` falls in — and past the last one, the last: where the reading stops. */
export function measureNear(engraved: Measures, tick: number): MeasureBox | undefined {
  const last = engraved.measures[engraved.measures.length - 1];
  return measureAt(engraved, tick) ?? (last && tick >= last.end ? last : undefined);
}

/** The page a sheet shows at `tick`: its measure's, the last page past its end, 0 before. */
export const pageAt = (engraved: Measures, tick: number): number =>
  measureNear(engraved, tick)?.page ?? 0;

/** The x of `tick` within its measure, from the measure's points. */
export function playheadX(measure: MeasureBox, tick: number): number {
  const pts = measure.points;
  for (let i = 1; i < pts.length; i++) {
    const [t0, x0] = pts[i - 1]!;
    const [t1, x1] = pts[i]!;
    if (tick <= t1) return t1 === t0 ? x1 : x0 + ((tick - t0) / (t1 - t0)) * (x1 - x0);
  }
  return pts[pts.length - 1]![1];
}
