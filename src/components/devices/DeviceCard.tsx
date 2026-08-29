/**
 * ⛔ **One card per device** — TASK-071A, the owner's question of 2026-08-25:
 * *"are you going to have individual cards for the VST3/CLAP plugins … per the
 * lane, like what Ableton has, so you can actually see what plugins you have
 * added and edit them or delete them?"*
 *
 * ## What is on it, and why each part is there
 *
 * - **The name, and what it IS** — a `STOCK`, `CLAP` or `VST3` badge, so a
 *   producer can tell at a glance which of their devices survive moving the
 *   project to a machine that does not have that plugin.
 * - ⛔ **Bypass, which is not remove.** It keeps the device *loaded* and keeps
 *   its latency in the compensation graph, because a bypass that changed the
 *   track's delay would move every other track relative to it. That is the
 *   difference users notice.
 * - ⛔ **Remove, as ONE undo step that restores the device with its state.**
 *   Losing an hour of tweaking to a mis-click is not acceptable, and
 *   `Device.state` was in the model from Phase 0 to make it unnecessary.
 * - ⛔ **The reported latency, in samples AND milliseconds.** A producer
 *   tracking vocals needs to see which device is costing them 40 ms, and no
 *   host shows this well.
 * - ⛔ **The crashed and missing states** (FR-042, § 12): the card greys, keeps
 *   its name and its state, and offers *Reload* or *Locate…*. It never
 *   disappears — a device that vanishes takes its automation's meaning with it.
 */

import { useTranslation } from 'react-i18next';

import type { DeviceCard as DeviceCardData } from '../../bindings/DeviceCard';
import { dragMember, startPointerDrag, type PointerDrag } from '../../lib/pointerDrag';

interface DeviceCardProps {
  readonly card: DeviceCardData;
  /** Where it sits in the chain, so a reorder knows what moved. */
  readonly index: number;
  readonly onBypass: (id: string, enabled: boolean) => void;
  readonly onRemove: (id: string) => void;
  readonly onOpenEditor: (id: string) => void;
  readonly onReload: (id: string) => void;
  readonly onLocate: (id: string) => void;
  /** ⛔ Pointer-event reorder — see `lib/pointerDrag.ts`. */
  readonly reorder: PointerDrag;
  /** True while this card is the one being dragged. */
  readonly dragging: boolean;
}

export function DeviceCardView({
  card,
  index,
  onBypass,
  onRemove,
  onOpenEditor,
  onReload,
  onLocate,
  reorder,
  dragging,
}: DeviceCardProps) {
  const { t } = useTranslation();

  return (
    // ⚠ **An `<article>`, not an `<li>`.** The rack already wraps each card in
    // an `<li className="ronin-chain-slot">` that also holds the card's drop
    // gap — and since Phase 7 its panel — so a card that was itself an `<li>`
    // made an `<li>` inside an `<li>`. That is invalid, React said so on every
    // render, and a screen reader announces the list length wrong because of
    // it. The list item is the SLOT; the card is what is in it.
    <article
      className="ronin-device-card"
      data-testid={`device-card-${card.id}`}
      data-index={index}
      data-enabled={card.enabled ? 'true' : 'false'}
      data-missing={card.missing ? 'true' : 'false'}
      data-dragging={dragging ? 'true' : 'false'}
      {...dragMember(reorder.group, card.id)}
      onPointerDown={(event) => startPointerDrag(event, card.id, reorder)}
    >
      <div className="ronin-device-card-head">
        {/* ⛔ Untranslated: "VST3" and "CLAP" are names of formats, not English
            words. A localised badge would be a different name for one thing in
            eighteen catalogues. */}
        <span className="ronin-device-badge" data-format={card.badge}>
          {card.badge}
        </span>
        <span className="ronin-device-name" title={card.vendor}>
          {card.name}
        </span>
        {card.presetName !== null && card.presetName !== '' ? (
          <span className="ronin-device-preset">{card.presetName}</span>
        ) : null}
      </div>

      {card.missing ? (
        <p className="ronin-device-missing" data-testid={`device-missing-${card.id}`}>
          {t('devices.missing', { name: card.name })}
        </p>
      ) : null}

      {card.foundByName ? (
        <p className="ronin-device-guess" data-testid={`device-guess-${card.id}`}>
          {t('devices.foundByName')}
        </p>
      ) : null}

      {/* ⛔ **The delay this device costs, and nobody else shows it well.**
          Both numbers, because samples is what the graph compensates and
          milliseconds is what a producer feels. */}
      <p className="ronin-device-latency" data-testid={`device-latency-${card.id}`}>
        {t('devices.latency', {
          samples: card.latencySamples,
          ms: card.latencyMs.toFixed(1),
        })}
      </p>

      <div className="ronin-device-card-actions">
        <button
          type="button"
          className="ronin-device-bypass"
          data-testid={`device-bypass-${card.id}`}
          aria-pressed={!card.enabled}
          onClick={() => onBypass(card.id, !card.enabled)}
          title={t('devices.bypassWhy')}
        >
          {t('devices.bypass')}
        </button>

        {card.missing ? (
          <button
            type="button"
            data-testid={`device-locate-${card.id}`}
            onClick={() => onLocate(card.id)}
          >
            {t('devices.locate')}
          </button>
        ) : (
          <>
            <button
              type="button"
              data-testid={`device-open-${card.id}`}
              disabled={!card.hasEditor}
              onClick={() => onOpenEditor(card.id)}
              // ⚠ § F-34: a disabled control explains itself.
              title={card.hasEditor ? t('devices.open') : t('devices.noEditor')}
            >
              {t('devices.open')}
            </button>
            <button
              type="button"
              data-testid={`device-reload-${card.id}`}
              onClick={() => onReload(card.id)}
              title={t('devices.reloadWhy')}
            >
              {t('devices.reload')}
            </button>
          </>
        )}

        <button
          type="button"
          className="ronin-device-remove"
          data-testid={`device-remove-${card.id}`}
          onClick={() => onRemove(card.id)}
          title={t('devices.removeWhy')}
        >
          {t('devices.remove')}
        </button>
      </div>
    </article>
  );
}
