/**
 * ⛔ **WAVELYNE SHAPER'S CONTROLS BY ID** — TASK-654: each control's name in the producer's
 * language, its place on the device, its value, and the control itself drawn as what it is
 * ([[ShaperControl]]). ⚠ Hooks only, apart from the component, so the page's fast refresh holds.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { controlsById } from '../faceControl';
import { ShaperControl } from './ShaperControl';

/** A control's name in the producer's language — its own English as the fallback. */
export function useControlLabel(): (param: PanelParam) => string {
  const { t } = useTranslation();
  return (param) => t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

/** ⛔ The device's controls by id: each control's place in the panel, and its value. */
export function useControls(
  params: readonly PanelParam[],
  onParam: (index: number, value: number) => void,
) {
  return useMemo(() => {
    const byId = controlsById(params);
    const value = (id: string, fallback = 0) => byId.get(id)?.param.value ?? fallback;
    const indexOf = (id: string) => byId.get(id)?.index;
    const set = (id: string, next: number) => {
      const found = byId.get(id);
      if (found !== undefined) onParam(found.index, next);
    };
    const control = (id: string) => {
      const found = byId.get(id);
      return found === undefined ? null : (
        <ShaperControl key={id} param={found.param} index={found.index} onParam={onParam} />
      );
    };
    return { byId, value, indexOf, set, control };
  }, [params, onParam]);
}
