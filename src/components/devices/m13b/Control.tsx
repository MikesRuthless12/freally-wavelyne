/**
 * ⛔⛔ **ONE CONTROL OF A FACE, DRAWN AS WHAT IT IS** — TASK-654: the fleet knob, an icon toggle
 * under its engraved name, a segmented switch or a dropdown (`kindOf`, THE LAYOUT PASS's rule 2).
 * ⛔ Every change goes through the one door the panel's knobs use (`onParam`, in the control's
 * own units). Its test id is the panel's: `param-<id>`.
 */

import type { GlyphName } from '../../glyphs/geometry';

import { Cell } from '../look/Cell';

import { kindOf, type Found } from './controls';

/** ⚠ A switch's glyph, where the family has one that says what it does; else the tick. */
const GLYPHS: Readonly<Record<string, GlyphName>> = {
  freeze: 'pause',
  infinite: 'repeat',
  echo: 'repeat',
  low_latency: 'bolt',
  formant_link: 'link',
  auto_gain: 'loudness',
};

export function Control({
  found,
  onParam,
  main = false,
}: {
  readonly found: Found;
  readonly onParam: (index: number, value: number) => void;
  /** One of the face's main controls: drawn larger. */
  readonly main?: boolean;
}) {
  // ⛔ TASK-679C: a cell of the look's grid — its name above, the fleet knob with its value in
  // its window — as what this family's own room says it is.
  return (
    <Cell
      found={found}
      onParam={onParam}
      size={main ? 'main' : 'detail'}
      kind={kindOf(found.param)}
      glyph={GLYPHS[found.param.id]}
    />
  );
}

/** ⛔ **Each of `ids` that the device has**, drawn in order. ⚠ An id it lacks draws nothing. */
export function Controls({
  ids,
  found,
  onParam,
  main = false,
}: {
  readonly ids: readonly string[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly main?: boolean;
}) {
  return (
    <>
      {ids.map((id) => {
        const control = found.get(id);
        return control === undefined ? null : (
          <Control key={id} found={control} onParam={onParam} main={main} />
        );
      })}
    </>
  );
}
