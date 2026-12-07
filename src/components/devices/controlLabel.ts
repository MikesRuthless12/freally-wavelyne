import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';

/**
 * ⛔ **What a control is called, in the producer's own language** — the one copy the panel and
 * every face read (review of M12–M14, slice 16: it was written out in seven places).
 *
 * ▶ The key comes from the BACKEND (`ParamSpec::label_key`), not from slugging
 * `param.name` here — so a renamed control produces a key the locale gate
 * reports as missing rather than a panel that quietly reverts to English.
 *
 * ⚠ **`param.name` is the fallback and it is the right one.** A control whose
 * translation has not been written yet reads in English, which a producer can
 * still use; rendering the key would put `controlLabels.lowMidRatioUp` in the middle
 * of a panel.
 */
export function useControlLabel(param: Pick<PanelParam, 'labelKey' | 'name'>): string {
  const { t } = useTranslation();
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}
