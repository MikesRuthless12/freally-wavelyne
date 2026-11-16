/**
 * ⛔ **A flagship face's controls, found by id** — TASK-635. Each drawn by [[FaceControl]] (the
 * fleet knob, an icon toggle with its word, a segmented switch or a dropdown, by THE LAYOUT PASS's
 * rule 2), with a `<prefix>-<control id>` test id, moving its control through the panel's one
 * door (`onParam`).
 *
 * ⚠ Found by the control's id, never its position: a face reads `threshold`, not index 0, so a
 * control appended to the device later cannot move what a face draws.
 */

import { useMemo, type ReactNode } from 'react';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';

import { controlsById } from '../faceControl';

import { FaceControl, type ControlLook } from './FaceControl';

/** The main knobs' size, px — the controls a producer reaches for first, drawn larger. */
export const MAIN_KNOB = 60;

/** ⛔ A device's controls by id, and a drawer for each. */
export interface Controls {
  /** A control and its index, by id, or `undefined` for one the device does not have. */
  readonly get: (id: string) => { readonly param: PanelParam; readonly index: number } | undefined;
  /** A control's value by id, or `fallback`. */
  readonly value: (id: string, fallback?: number) => number;
  /** A control drawn, or nothing for one the device does not have. */
  readonly draw: (id: string, look?: ControlLook) => ReactNode;
  /** Several drawn, in order. */
  readonly drawAll: (ids: readonly string[], look?: ControlLook) => ReactNode[];
  /** Moves a control by id, in its own units. */
  readonly set: (id: string, value: number) => void;
}

/**
 * ⛔ **A face's controls**: found by id, drawn by [[FaceControl]] with `<prefix>-<id>` test ids
 * and each switch's glyph from `glyphs`.
 */
export function useControls(
  params: readonly PanelParam[],
  onParam: (index: number, value: number) => void,
  prefix: string,
  glyphs: Readonly<Record<string, GlyphName>> = {},
): Controls {
  return useMemo(() => {
    const byId = controlsById(params);
    const draw = (id: string, look: ControlLook = {}): ReactNode => {
      const found = byId.get(id);
      if (found === undefined) return null;
      const glyph = look.glyph ?? glyphs[id];
      return (
        <FaceControl
          key={id}
          param={found.param}
          index={found.index}
          onParam={onParam}
          testId={`${prefix}-${id}`}
          look={glyph === undefined ? look : { ...look, glyph }}
        />
      );
    };
    return {
      get: (id) => byId.get(id),
      value: (id, fallback = 0) => byId.get(id)?.param.value ?? fallback,
      draw,
      drawAll: (ids, look) => ids.map((id) => draw(id, look)),
      set: (id, value) => {
        const found = byId.get(id);
        if (found !== undefined) onParam(found.index, value);
      },
    };
  }, [params, onParam, prefix, glyphs]);
}
