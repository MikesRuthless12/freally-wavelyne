/**
 * ⛔⛔ **THE RULER'S OWN MENU** — TASK-437S (FL Studio's playlist ruler, by function): a
 * right-click at a bar offers each stock metre *from bar N*, and *Take the metre change off*
 * where one starts there — ⚠ never the first mark, which is the toolbar's song metre; and, on a
 * marker, the marker's action (what the transport does on reaching it, `MarkerAction`). Every
 * entry ONE edit, so one undo. The shell — focus, Escape, the press outside — is
 * `menus/ContextMenu.tsx`, the clip menu's.
 */

import { useTranslation } from 'react-i18next';

import type { Marker } from '../../bindings/Marker';
import type { MarkerAction } from '../../bindings/MarkerAction';
import { removeMetreAt, setMarkerAction, setMetreAt } from '../../state/arrangement';
import { ContextMenu, type MenuPoint } from '../menus/ContextMenu';

import { STOCK_METRES } from './layout';

/** Where the ruler was right-clicked, and what is there. */
export interface RulerMenuTarget extends MenuPoint {
  /** The bar line at or before the pointer — where a metre change goes. */
  readonly tick: number;
  /** Its number, counted from one. */
  readonly bar: number;
  /** ⚠ Whether a metre change starts there (never true on the first mark). */
  readonly changeHere: boolean;
  /** The marker under the pointer, if any. */
  readonly marker?: Marker | undefined;
}

/** ⛔ The actions a marker may carry, in FL's order by function. */
const MARKER_ACTIONS: readonly MarkerAction[] = ['none', 'start', 'loop', 'skip', 'pause'];

interface Props {
  readonly target: RulerMenuTarget | null;
  readonly onClose: () => void;
}

export function RulerMenu({ target, onClose }: Props) {
  const { t } = useTranslation();
  if (target === null) return null;

  const run = (change: () => Promise<boolean>): void => {
    void change();
    onClose();
  };
  const marker = target.marker;

  return (
    <ContextMenu
      target={target}
      label={t('arrangement.rulerMenu.menu')}
      testId="ruler-menu"
      onClose={onClose}
      portal
    >
      {marker !== undefined &&
        MARKER_ACTIONS.map((action) => (
          <button
            key={`action-${action}`}
            type="button"
            role="menuitemradio"
            className="wavelyne-menu-radio"
            aria-checked={(marker.action ?? 'none') === action}
            data-testid={`ruler-menu-action-${action}`}
            onClick={() => {
              run(() => setMarkerAction(marker.tick, action));
            }}
          >
            {t(`arrangement.rulerMenu.action.${action}`, { marker: marker.name })}
          </button>
        ))}
      {STOCK_METRES.map((metre) => {
        const [top, bottom] = metre.split('/').map(Number);
        return (
          <button
            key={metre}
            type="button"
            role="menuitem"
            data-testid={`ruler-menu-metre-${metre}`}
            onClick={() => {
              run(() => setMetreAt(target.tick, top ?? 4, bottom ?? 4));
            }}
          >
            {t('arrangement.rulerMenu.metreFrom', { metre, bar: target.bar })}
          </button>
        );
      })}
      {target.changeHere && (
        <button
          type="button"
          role="menuitem"
          data-testid="ruler-menu-metre-remove"
          onClick={() => {
            run(() => removeMetreAt(target.tick));
          }}
        >
          {t('arrangement.rulerMenu.metreRemove', { bar: target.bar })}
        </button>
      )}
    </ContextMenu>
  );
}
