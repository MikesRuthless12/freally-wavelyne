/**
 * ⛔ **Retro Record's LED and its word, by state** — shared by the panel and the indicator: lit (the
 * stop colour) while it captures, warn while it waits or holds, off otherwise. ⚠ Never alone: both
 * draw it with its word (`LedWord`, [`STATE_KEYS`]).
 */

import type { RetroState } from '../../bindings/RetroState';
import type { RetroStatus } from '../../bindings/RetroStatus';
import type { LedState } from '../kit/Panel';

/** ⛔ The state's word, by state. */
export const STATE_KEYS: Readonly<Record<RetroState, string>> = {
  off: 'retro.state.off',
  capturing: 'retro.state.capturing',
  waiting: 'retro.state.waiting',
  holding: 'retro.state.holding',
};

export function ledOf(status: RetroStatus | null): LedState {
  switch (status?.state) {
    case 'capturing':
      return 'stop';
    case 'waiting':
    case 'holding':
      return 'warn';
    default:
      return 'off';
  }
}
