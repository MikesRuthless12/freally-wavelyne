/**
 * ⛔ **What to call a controller** — the lane's own header and the picker that
 * opens one both ask here, so the two cannot name the same controller twice.
 *
 * ⚠ **Its own module, not an export of `CcLane.tsx`.** A component file that
 * also exports a function is one Fast Refresh cannot hot-swap, and the picker in
 * `Editor.tsx` had inlined a copy of this rather than import it from there.
 */

import type { useTranslation } from 'react-i18next';

/**
 * ⚠ **Two names and a number, not a table of 128.** Naming every controller
 * would be 128 strings in eighteen catalogues for a list most of which nobody
 * reads — and the two a producer actually asks for by name are the modwheel and
 * expression. The rest are their number, which is what a manual calls them.
 */
export function ccName(t: ReturnType<typeof useTranslation>['t'], controller: number): string {
  if (controller === 1) return t('editor.cc.modWheel');
  if (controller === 11) return t('editor.cc.expression');
  return t('editor.ccNumbered', { controller });
}
