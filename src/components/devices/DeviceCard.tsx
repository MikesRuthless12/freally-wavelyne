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
import { Knob } from '../controls/Knob';

import { travelFromValue, valueFromTravel } from './taper';

interface DeviceCardProps {
  readonly card: DeviceCardData;
  /** Where it sits in the chain, so a reorder knows what moved. */
  readonly index: number;
  readonly onBypass: (id: string, enabled: boolean) => void;
  readonly onRemove: (id: string) => void;
  readonly onOpenEditor: (id: string) => void;
  readonly onReload: (id: string) => void;
  readonly onLocate: (id: string) => void;
  /**
   * ⛔ **Moves one of the device's own controls, from the card.**
   *
   * ▶ Owner instruction, 2026-09-02: *"ensure that they have any 'knobs' that
   * they need for the plugin itself on the cards"*.
   *
   * ⚠ **The same index the panel uses** — `device_set_param` addresses a
   * control by its position in the device's own list, so a knob on the card and
   * the same knob on the open panel move one value, not two.
   */
  readonly onParam: (id: string, at: number, value: number) => void;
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
  onParam,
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
      data-hosted={card.badge === 'STOCK' ? 'false' : 'true'}
      /* ⛔⛔ **THE WIDTH THIS DEVICE DECLARED** — TASK-101.
        ▶ Owner, 2026-09-04: *"you cannot have the same type of UI card for
        every Audio Effect/MIDI effect."* An analyser and a note effect are not
        the same size, and this is the half of it a CARD can honour: the picture
        belongs on the panel, where the measurement actually flows.
        ⚠ **Which knobs reach the card is the other half**, and it is decided in
        Rust by `Face::headline` — a Limiter's threshold rather than whatever
        happened to be third in its list. */
      data-width={card.face.width}
      data-dragging={dragging ? 'true' : 'false'}
      {...dragMember(reorder.group, card.id)}
      onPointerDown={(event) => startPointerDrag(event, card.id, reorder)}
    >
      <div className="ronin-device-card-head">
        {/* ⛔⛔ **THE ON/OFF DOT** — owner instruction, 2026-09-04: *"a purple
            dot that is filled in when it is on and if you click it, that it
            turns it off and is a hollow purple circle."*

          ⚠ **It is the same act as Bypass, not a second one.** Two controls that
          both switch a device off would be two answers to one question — this
          calls `onBypass` exactly as the button below does, and both read
          `card.enabled`. ▶ Build Philosophy § 5.

          ⛔ **A real `<button>` with `aria-pressed`, never a styled `<span>`.**
          The state is filled-against-hollow, which is a shape a screen reader
          cannot see; the pressed state and the label are what say it out loud.
          ⚠ And it is drawn for a hosted plugin too — a VST 3 is switched off the
          same way Ronin's own devices are. */}
        <button
          type="button"
          className="ronin-device-power"
          data-testid={`device-power-${card.id}`}
          data-on={card.enabled ? 'true' : 'false'}
          aria-pressed={card.enabled}
          aria-label={card.enabled ? t('devices.switchOff') : t('devices.switchOn')}
          title={card.enabled ? t('devices.switchOff') : t('devices.switchOn')}
          onClick={() => onBypass(card.id, !card.enabled)}
        />
        {/* ⛔ Untranslated: "VST3" and "CLAP" are names of formats, not English
            words. A localised badge would be a different name for one thing in
            eighteen catalogues. */}
        <span className="ronin-device-badge" data-format={card.badge}>
          {card.badge}
        </span>
        <span className="ronin-device-name" title={card.vendor}>
          {card.name}
        </span>
        {/* ⚠ **The maker, quietly.** It is what tells two plugins both called
            "Compressor" apart, and a hosted card has little else of its own. */}
        {card.vendor === '' ? null : <span className="ronin-device-vendor">{card.vendor}</span>}
        {card.presetName !== null && card.presetName !== '' ? (
          <span className="ronin-device-preset">{card.presetName}</span>
        ) : null}
      </div>

      {/* ⛔ **The face.** Everything below the title bar lives in one element so
          the head can be tinted and bordered as a real header — see
          `.ronin-device-card-body`. */}
      <div className="ronin-device-card-body">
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

        {/* ⛔⛔ **THE DEVICE'S OWN KNOBS, ON THE CARD.**

          ▶ Owner instruction, 2026-09-02: *"ensure that they have any 'knobs'
          that they need for the plugin itself on the cards"*.

          ⚠ **A few, not all of them.** A card holding a compressor's twenty
          controls IS the panel, and the panel is one click away — the point of a
          knob here is the tweak a producer makes without stopping to open
          anything. The backend picks which few and says why; see `CARD_KNOBS`.

          ⚠ **Nothing at all for a hosted plugin**, and that is an answer rather
          than a gap: a VST3's parameters and its window are the vendor's, and
          our own knobs drawn over them would be a second opinion about the
          plugin's state — the same reason `Open` sends it to its own window.

          ⛔ **And nothing while the device is missing.** A knob that moves a
          parameter on a plugin that is not on this machine is a control that can
          only fail, which is what this project refuses everywhere. */}
        {/* ⛔⛔ **A HOSTED PLUGIN GETS A FACE, NOT A GAP.**
          ▶ Owner: *"i don't want them to just be text either"*. ⚠ What it does
          NOT get is a drawn spectrum or knobs over the vendor's parameters —
          decoration that looks like data is the same lie as a control that
          cannot move anything. It names the maker and the format, and the way
          into the real interface is the widest thing on the card. */}
        {card.badge !== 'STOCK' && !card.missing ? (
          <div className="ronin-device-plate" data-testid={`device-plate-${card.id}`}>
            {card.vendor === '' ? card.badge : card.vendor}
          </div>
        ) : null}

        {card.knobs.length > 0 && !card.missing ? (
          <div className="ronin-device-card-knobs" data-testid={`device-knobs-${card.id}`}>
            {card.knobs.map(({ at, param }) => (
              <Knob
                key={param.id}
                label={t(`controlLabels.${param.labelKey}`, { defaultValue: param.name })}
                // ⛔⛔ **IN TRAVEL, exactly as `DevicePanel` and the sound rack do
                //     it.** A knob's value is 0..1 and the taper turns it back into
                //     the parameter's own units. ⚠ Any other way would be a second
                //     opinion about what a knob's position means, and the two would
                //     part company the first time a logarithmic control appeared.
                value={param.travel}
                min={0}
                max={1}
                defaultValue={travelFromValue(param, param.default)}
                step={0.01}
                testId={`device-knob-${card.id}-${param.id}`}
                // ⛔ The readouts the BACKEND made, so the card and the panel
                //    cannot format the same number differently.
                format={(_value, fine) => (fine ? param.readoutFine : param.readout)}
                detent={param.detent === null ? undefined : travelFromValue(param, param.detent)}
                onChange={(travel) => {
                  // ⛔⛔ **`at`, WHICH IS THE DEVICE'S OWN INDEX** — not this
                  //     knob's position on the card. The first draft used the map
                  //     index, and on any device whose panel opens with a mode
                  //     selector (`Whetstone` does) every knob moved the parameter
                  //     above the one it was labelled with. The backend carries the
                  //     index for exactly this reason; see `CardKnob`.
                  onParam(card.id, at, valueFromTravel(param, travel));
                }}
              />
            ))}
          </div>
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
      </div>
    </article>
  );
}
