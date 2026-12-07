/**
 * ⛔⛔ **THE RIGHT-CLICK MENU ON A FILE IN THE EXPLORER** — TASK-362.
 *
 * ▶ Freally Handscore's intake: a file's melody, chords and bass, brought in as
 * MIDI tracks. In Wavelyne it is asked for here — a plain click still plays the
 * file, a drop still lands it as a clip — so the producer's door is the row's own
 * menu: right-click it, or press the menu key (or Shift+F10) on it, which the
 * webview hands over as the same `contextmenu`.
 *
 * ⚠ **The clip menu's shell** (`menus/ContextMenu.tsx`): focus moves in, it
 * closes on Escape, on a press elsewhere and on choosing, and a right-click on
 * it is its own. ⚠ Drawn on `document.body`, because a panel that slides or
 * pops out is a transformed box.
 */

import { useTranslation } from 'react-i18next';

import type { BrowseEntry } from '../../bindings/BrowseEntry';
import { importBrowsed } from '../../state/intake';
import { ContextMenu, type MenuPoint } from '../menus/ContextMenu';

/** Which row was asked, and where to draw the menu. */
export interface IntakeMenuTarget extends MenuPoint {
  readonly entry: BrowseEntry;
}

interface Props {
  /** The row asked about, or `null` when the menu is closed. */
  readonly target: IntakeMenuTarget | null;
  /** ⚠ Called on Escape, on choosing, and on a press outside. */
  readonly onClose: () => void;
}

export function IntakeMenu({ target, onClose }: Props) {
  const { t } = useTranslation();
  if (target === null) return null;

  return (
    <ContextMenu
      target={target}
      label={t('intake.menu')}
      testId="intake-menu"
      onClose={onClose}
      portal
    >
      <button
        type="button"
        role="menuitem"
        data-testid="intake-menu-parts"
        onClick={() => {
          void importBrowsed(target.entry);
          onClose();
        }}
      >
        {t('intake.action')}
      </button>
    </ContextMenu>
  );
}
