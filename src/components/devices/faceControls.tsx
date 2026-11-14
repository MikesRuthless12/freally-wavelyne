/**
 * ⛔ **A face's controls by id** — TASK-635 (Phase M12's faces): each drawn as what it is by
 * `FaceControl` (`faceParts.tsx`), its test id `<prefix>-<id>`, turned through the one door the
 * panel's knobs use. ⚠ Built once per list of controls, never per render.
 */

import { useMemo, type ReactNode } from 'react';

import type { PanelParam } from '../../bindings/PanelParam';

import { FaceControl, type ControlOptions } from './faceParts';

/** What [[useFaceControls]] gives a face. */
export interface FaceControls {
  /** A control's value by its id, or `fallback` for one the device does not have. */
  readonly value: (id: string, fallback: number) => number;
  /** ⛔ The control drawn as what it is — `null` for one the device does not have. */
  readonly control: (id: string, options?: ControlOptions) => ReactNode;
}

export function useFaceControls(
  params: readonly PanelParam[],
  onParam: (index: number, value: number) => void,
  prefix: string,
): FaceControls {
  return useMemo(() => {
    const byId = new Map(params.map((param, index) => [param.id, { param, index }]));
    return {
      value: (id, fallback) => byId.get(id)?.param.value ?? fallback,
      control: (id, options) => {
        const found = byId.get(id);
        if (found === undefined) return null;
        return (
          <FaceControl
            key={id}
            param={found.param}
            index={found.index}
            onParam={onParam}
            testId={`${prefix}-${id}`}
            options={options}
          />
        );
      },
    };
  }, [params, onParam, prefix]);
}
