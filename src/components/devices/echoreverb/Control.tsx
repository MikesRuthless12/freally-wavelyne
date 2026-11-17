/**
 * ⛔⛔ **ONE CONTROL OF WAVELYNE ECHO REVERB, DRAWN AS WHAT IT IS** — TASK-654: the fleet knob,
 * an icon toggle under its engraved name, a segmented switch or a dropdown (`kindOf`, THE LAYOUT
 * PASS's rule 2). ⛔ Every change goes through the one door the panel's knobs use (`onParam`, in
 * the control's own units). Its test id is the panel's: `param-<id>`.
 */

import type { GlyphName } from '../../glyphs/geometry';

import { Cell } from '../look/Cell';

import { kindOf, type Found } from './controls';

/** ⚠ A switch's glyph, from the app's own family: what it does, where the family says it. */
const GLYPHS: Readonly<Record<string, GlyphName>> = {
  freeze: 'pause',
  input_mute: 'silence',
  mono_input: 'collapse',
  dotted: 'stretch',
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
  // ⛔ TASK-679C: a cell of the look's grid — named above and read at a glance (owner,
  // 2026-11-14), its value in its window — as what this family's own room says it is.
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
