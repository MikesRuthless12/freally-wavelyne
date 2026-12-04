/**
 * ⛔⛔ **THE MASTER'S HEADPHONES KEY** — TASK-868 (the owner, 2026-11-14: *"on
 * master - headphones toggle for picking your headphones that you own and it
 * tuning the master to your headphones type so mixes sound good everywhere"*).
 *
 * ▶ One key on the master strip. Lit, what the producer HEARS is corrected for
 * the headphones they chose; the mix itself is not touched, so no render, no
 * bounce and no export ever carries it. The badge beside the lit key says so
 * in words, because a correction somebody forgot was on is a mix judged
 * through it.
 *
 * - Pressed with nothing chosen yet, it opens the dialog to choose.
 * - Pressed with a curve, it switches the correction on or off, at once.
 * - The name under it opens the dialog to change the model, the phase or the
 *   file.
 *
 * ⚠ Its own component rather than a key in the strip's row: that row is the
 * strip's solo, mute, arm and monitor, whose fit is a sum
 * (`strip.fits.test.ts`), and this is the master's alone.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { loadHeadphones, setHeadphonesOn, useHeadphones } from '../../state/headphones';
import { HardToggle } from '../hardware/HardButton';
import { HeadphonesDialog } from './HeadphonesDialog';

export function HeadphonesKey() {
  const { t } = useTranslation();
  const view = useHeadphones((state) => state.view);
  const [open, setOpen] = useState(false);

  // ⚠ Asked once it is on screen: the mixer may be a window of its own, and
  // each window asks the backend how the correction stands.
  useEffect(() => {
    void loadHeadphones();
  }, []);

  const on = view?.on === true;
  const hasCurve = view?.hasCurve === true;
  const name = view?.name ?? null;

  return (
    <div className="wavelyne-strip-headphones" data-testid="strip-headphones">
      <HardToggle
        data-role="headphones"
        on={on}
        label={t('mixer.headphones.keyLabel')}
        title={t('mixer.headphones.keyLabel')}
        data-testid="headphones-key"
        onClick={() => {
          if (hasCurve) void setHeadphonesOn(!on);
          else setOpen(true);
        }}
      >
        H
      </HardToggle>
      <button
        type="button"
        className="wavelyne-strip-headphones-name"
        title={name ?? t('mixer.headphones.choose')}
        aria-label={
          name === null ? t('mixer.headphones.choose') : t('mixer.headphones.changeFor', { name })
        }
        data-testid="headphones-choose"
        onClick={() => {
          setOpen(true);
        }}
      >
        {name ?? t('mixer.headphones.choose')}
      </button>
      {/* ⛔ Words, while it is on: the correction is on what is heard only. */}
      {on && (
        <span
          className="wavelyne-strip-headphones-badge"
          role="status"
          title={t('mixer.headphones.badgeHint')}
          data-testid="headphones-badge"
        >
          {t('mixer.headphones.badge')}
        </span>
      )}
      {open && (
        <HeadphonesDialog
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </div>
  );
}
