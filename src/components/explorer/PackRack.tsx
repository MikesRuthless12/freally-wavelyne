/**
 * ⛔⛔ **PACK — THE RACK OF ONE-SHOTS, IN THE BROWSER** — TASK-382, FR-102A.
 *
 * ▶ Owner, 2026-10-30: PACK stays, **in the browser** — *"up to 25 one-shots
 * from any of the 1,648 instruments, auditioned, swapped and exported"*. Every
 * instrument row carries a PACK key; this is where what it added lands.
 *
 * ⚠ **Below the browser and above the player**, a sibling of both in
 * `ExplorerPanel`: it is not a place you navigate to (a one-shot is added from
 * whichever shelf the producer is on, and a rack that vanished on Back would
 * lose its place in their work), and auditioning a slot plays through the
 * player under it, which already has the waveform, the playhead, the loop and
 * the reverse.
 *
 * ⚠ **Drawn when there is something to say**: a slot, or an instrument list on
 * screen whose PACK keys could add one. Anywhere else — a folder of samples,
 * the effects — an empty rack is a box about nothing.
 *
 * ⛔ THE LAYOUT PASS (TASK-437I): the kit's panel header (its title and count),
 * *Export* its one main key at the foot, where its action reads last; each slot's
 * *Swap* and *Remove* the kit's small icons — named, their names their tooltips —
 * and the instrument a slot came from on the kit's tooltip, not a native one.
 */

import { useTranslation } from 'react-i18next';

import { exportPack, playSlot, removeSlot, swapSlot, usePack } from '../../state/pack';
import { isFactory, useBrowser, viewOf } from '../../state/browser';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';
import { PanelHeader } from '../kit/Panel';

export function PackRack() {
  const { t, i18n } = useTranslation();
  const view = usePack((store) => store.view);
  const busy = usePack((store) => store.busy);
  const said = usePack((store) => store.said);
  const nearInstruments = useBrowser(
    (store) =>
      viewOf(store).kind === 'place' && store.devices.some((device) => isFactory(device.typeId)),
  );

  if (view.slots.length === 0 && !nearInstruments && said === null) return null;

  /** ⚠ Seconds in the producer's own numerals and unit — `Intl`, not a string. */
  const seconds = new Intl.NumberFormat(i18n.language, {
    style: 'unit',
    unit: 'second',
    unitDisplay: 'narrow',
    maximumFractionDigits: 1,
  });

  return (
    <section className="wavelyne-pack" data-testid="pack" aria-label={t('pack.title')}>
      <PanelHeader title={t('pack.title')}>
        <span className="wavelyne-pack-count" data-testid="pack-count">
          {t('pack.count', { n: view.slots.length, max: view.max })}
        </span>
      </PanelHeader>
      {view.slots.length === 0 ? (
        <p className="wavelyne-browser-note" data-testid="pack-empty">
          {t('pack.empty', { max: view.max })}
        </p>
      ) : (
        <ul className="wavelyne-browser-list" data-composite-rows data-testid="pack-slots">
          {view.slots.map((slot, index) => (
            // ⚠ By position: two slots can hold one preset, and a swap changes
            // the preset while the slot stays where it was — a slot IS its place.
            <li key={index} data-testid={`pack-slot-${index}`}>
              <button
                type="button"
                className="wavelyne-browser-row"
                data-testid={`pack-play-${index}`}
                aria-label={t('pack.play', { name: slot.name })}
                data-tip={slot.instrument}
                onClick={() => void playSlot(index, slot.name)}
              >
                <span className="wavelyne-browser-name">{slot.name}</span>
                <span className="wavelyne-browser-count">{seconds.format(slot.seconds)}</span>
              </button>
              <span className="wavelyne-browser-actions" role="group" aria-label={slot.name}>
                <IconButton
                  glyph="reroll"
                  size="sm"
                  label={t('pack.swap', { name: slot.name })}
                  testId={`pack-swap-${index}`}
                  disabled={busy}
                  disabledReason={t('pack.rendering')}
                  onClick={() => void swapSlot(index)}
                />
                <IconButton
                  glyph="cancel"
                  size="sm"
                  label={t('pack.remove', { name: slot.name })}
                  testId={`pack-remove-${index}`}
                  disabled={busy}
                  disabledReason={t('pack.rendering')}
                  onClick={() => void removeSlot(index)}
                />
              </span>
            </li>
          ))}
        </ul>
      )}
      {busy ? (
        <p className="wavelyne-browser-note" role="status" data-testid="pack-busy">
          {t('pack.rendering')}
        </p>
      ) : null}
      {said?.kind === 'silent' ? (
        <p className="wavelyne-browser-wrong-lane" role="status" data-testid="pack-silent">
          {t('pack.silent')}
        </p>
      ) : null}
      {said?.kind === 'problem' ? (
        <p className="wavelyne-browser-wrong-lane" role="alert" data-testid="pack-problem">
          {said.text}
        </p>
      ) : null}
      {said?.kind === 'exported' ? (
        <p className="wavelyne-browser-note" role="status" data-testid="pack-exported">
          {t('pack.exported', { n: said.files })}
        </p>
      ) : null}
      <HardButton
        primary
        data-testid="pack-export"
        disabled={busy || view.slots.length === 0}
        data-tip={t('pack.exportHint')}
        data-hint={t('pack.exportHint')}
        onClick={() => void exportPack()}
      >
        {t('pack.export')}
      </HardButton>
    </section>
  );
}
