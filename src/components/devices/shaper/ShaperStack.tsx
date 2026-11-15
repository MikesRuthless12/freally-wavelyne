/**
 * ⛔ **WAVELYNE SHAPER'S STACK** — TASK-654: the eleven shapers in the chain's order, first to
 * last. Each is switched on and off (its `<kind>_on` control, an icon toggle), chosen for the
 * editor, and moved earlier or later in the chain (the block's order, one undo step each). ⚠ The
 * shaper the playhead is read from — the first one on — wears an LED and a word, never colour alone.
 */

import { useTranslation } from 'react-i18next';

import { IconButton, IconToggle } from '../../kit/IconButton';
import { LedWord } from '../../kit/Panel';
import type { KindId } from './controls';
import { ShaperIcon } from './icons';

interface Props {
  /** The chain, first to last, as kind ids. */
  readonly order: readonly string[];
  /** The kind chosen for the editor. */
  readonly chosen: string;
  /** The first kind on in the chain — where the playhead is read from. */
  readonly leading: string | null;
  /** Whether a kind is on. */
  readonly isOn: (kind: string) => boolean;
  /** Its on control's name, in the producer's language. */
  readonly onLabel: (kind: string) => string;
  readonly onChoose: (kind: string) => void;
  readonly onSwitch: (kind: string, on: boolean) => void;
  readonly onMove: (kind: string, step: -1 | 1) => void;
}

export function ShaperStack({
  order,
  chosen,
  leading,
  isOn,
  onLabel,
  onChoose,
  onSwitch,
  onMove,
}: Props) {
  const { t } = useTranslation();
  return (
    <ol
      className="wavelyne-shaper-stack"
      aria-label={t('shaperFace.stack')}
      data-testid="shaper-stack"
    >
      {order.map((kind, at) => {
        const name = t(`shaperFace.kinds.${kind as KindId}`);
        const on = isOn(kind);
        return (
          <li
            key={kind}
            className="wavelyne-shaper-row"
            data-in-chain={on}
            data-chosen={kind === chosen}
            data-testid={`shaper-row-${kind}`}
          >
            <IconToggle
              icon={<ShaperIcon name="power" size={16} />}
              size="sm"
              label={onLabel(kind)}
              on={on}
              onChange={(next) => {
                onSwitch(kind, next);
              }}
              testId={`shaper-on-${kind}`}
            />
            <button
              type="button"
              className="wavelyne-shaper-pick"
              aria-current={kind === chosen ? 'true' : undefined}
              aria-label={t('shaperFace.edit', { name })}
              onClick={() => {
                onChoose(kind);
              }}
              data-testid={`shaper-pick-${kind}`}
            >
              <span className="wavelyne-shaper-place" aria-hidden="true">
                {at + 1}
              </span>
              <span className="wavelyne-shaper-name">{name}</span>
              {kind === leading ? (
                <LedWord state="on" testId={`shaper-leading-${kind}`}>
                  {t('shaperFace.leading')}
                </LedWord>
              ) : null}
            </button>
            <IconButton
              icon={<ShaperIcon name="earlier" size={16} />}
              size="sm"
              label={t('shaperFace.earlier', { name })}
              disabled={at === 0}
              disabledReason={t('shaperFace.first')}
              onClick={() => {
                onMove(kind, -1);
              }}
              testId={`shaper-earlier-${kind}`}
            />
            <IconButton
              icon={<ShaperIcon name="later" size={16} />}
              size="sm"
              label={t('shaperFace.later', { name })}
              disabled={at === order.length - 1}
              disabledReason={t('shaperFace.last')}
              onClick={() => {
                onMove(kind, 1);
              }}
              testId={`shaper-later-${kind}`}
            />
          </li>
        );
      })}
    </ol>
  );
}
