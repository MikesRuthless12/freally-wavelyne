/**
 * ⛔⛔ **ONE CONTROL OF PITCH DELAY, LO-FI OR STUTTER, DRAWN AS WHAT IT IS** — TASK-654 (THE
 * LAYOUT PASS's rule 2): the fleet knob under its engraved name, an icon toggle under its name
 * for on and off, a segmented switch for two to five short choices, a dropdown for more.
 *
 * ⛔ Every change goes through the one door the panel's knobs use (`onParam`, in the control's
 * own units), and its readout is the backend's. Its test id is `<type>-param-<id>`.
 */

import type { GlyphName } from '../../glyphs/geometry';

import { Cell } from '../look/Cell';

import { kindOf, type Found } from './controls';

export function Control({
  found,
  onParam,
  prefix,
  main = false,
  glyph,
  bare = false,
}: {
  readonly found: Found;
  readonly onParam: (index: number, value: number) => void;
  /** The device's type id, for the test id. */
  readonly prefix: string;
  /** One of the face's main controls: drawn larger. */
  readonly main?: boolean;
  /** A toggle's glyph, from the app's own family. */
  readonly glyph?: GlyphName | undefined;
  /** ⚠ A toggle whose group already says its name (a Lo-Fi module's switch): no second caption. */
  readonly bare?: boolean;
}) {
  const kind = kindOf(found.param);
  // ⛔ TASK-679C: a cell of the look's grid — its name above, the fleet knob with its value in
  // its window — as what this family's own room says it is.
  return (
    <Cell
      found={found}
      onParam={onParam}
      size={main ? 'main' : 'detail'}
      testId={`${prefix}-param-${found.param.id}`}
      kind={kind}
      glyph={glyph}
      bare={bare && kind === 'toggle'}
    />
  );
}

/** ⛔ **Each of `ids` the device has**, drawn in order. ⚠ An id it lacks draws nothing. */
export function Controls({
  ids,
  found,
  onParam,
  prefix,
  main = false,
  glyphs,
  bare = false,
}: {
  readonly ids: readonly string[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly prefix: string;
  readonly main?: boolean;
  /** Each toggle's glyph, by id. */
  readonly glyphs?: Readonly<Record<string, GlyphName>> | undefined;
  /** Toggles without their caption — see [[Control]]. */
  readonly bare?: boolean;
}) {
  return (
    <>
      {ids.map((id) => {
        const control = found.get(id);
        return control === undefined ? null : (
          <Control
            key={id}
            found={control}
            onParam={onParam}
            prefix={prefix}
            main={main}
            glyph={glyphs?.[id]}
            bare={bare}
          />
        );
      })}
    </>
  );
}
