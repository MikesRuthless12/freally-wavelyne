/**
 * ⛔ **The gap between two cards, and what it says when it will not take
 * something** — TASK-071A, § F-34.
 *
 * ⛔ **A drop target that refuses silently is the complaint § F-34 is about.**
 * § 2.4a's rule — `Note* Instrument? Audio*` — is enforced in Rust, where a
 * refusal produces a *sentence*: "a note device has to come before the
 * instrument". This draws that sentence rather than shrugging.
 *
 * ⚠ **A gap, not a card.** `index` is a position *between* devices: `0` is
 * before everything and `cards.length` is after everything, which is what a
 * drop between two cards means.
 */

import { useTranslation } from 'react-i18next';

import { dragMember } from '../../lib/pointerDrag';

interface ChainDropTargetProps {
  /** Which gap this is. */
  readonly index: number;
  /**
   * ⛔ The drag family this gap belongs to.
   *
   * ⚠ The same one the Plugins tab's rows use, so `startPointerDrag` reports
   * this gap as the drop target — see `PLUGIN_DRAG_GROUP`.
   */
  readonly group: string;
  /** ⚠ True while something is being dragged that could land here. */
  readonly active: boolean;
  /** ⛔ Why this gap will not take what is being dragged, or `undefined`. */
  readonly refusal?: string | undefined;
}

export function ChainDropTarget({ index, group, active, refusal }: ChainDropTargetProps) {
  const { t } = useTranslation();
  const refused = refusal !== undefined && refusal !== '';

  return (
    <div
      className="wavelyne-chain-gap"
      data-testid={`chain-gap-${index}`}
      data-active={active ? 'true' : 'false'}
      data-refused={refused ? 'true' : 'false'}
      // ⛔ A drag MEMBER, so the pointer gesture resolves it as a drop target
      // through the same path the mixer's reorder uses. ⚠ The id carries the
      // gap's position, which is what the rack turns back into an index.
      {...dragMember(group, `gap:${index}`)}
      // ⛔ The refusal IS the label. A target whose only feedback is that
      // nothing happened is one a producer tries three more times.
      aria-label={refused ? refusal : t('devices.dropHere')}
      title={refused ? refusal : t('devices.dropHere')}
      role="presentation"
    >
      {active && refused ? <span className="wavelyne-chain-gap-why">{refusal}</span> : null}
    </div>
  );
}
