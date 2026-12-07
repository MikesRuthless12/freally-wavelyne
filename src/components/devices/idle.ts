/**
 * ⛔⛔ **Why a device control does nothing as its device stands**, in the producer's language,
 * or `undefined` while it is heard.
 *
 * ▶ The owner's rule for every release: no control may be dead. Wavelyne Guitar Amp on Crunch
 * with its cabinet Paired ignored the microphone and the room while the panel left them live
 * (TASK-653 §5.1). The DEVICE says which of its controls another of its choices has silenced
 * (`StockDevice::idle`, carried as `idleKey`), so no panel, card or face keeps a rule of its own
 * about one device's controls. ⚠ `idle` — the English — is the fallback, as `param.name` is the
 * label's.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';

export function useIdle(param: Pick<PanelParam, 'idleKey' | 'idle'>): string | undefined {
  const { t } = useTranslation();
  if (param.idleKey === undefined) return undefined;
  return t(`controlIdle.${param.idleKey}`, { defaultValue: param.idle ?? '' });
}
