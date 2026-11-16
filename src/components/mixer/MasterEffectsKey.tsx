/**
 * ⛔⛔ **THE MASTER'S EFFECTS KEY** — TASK-869 (the owner, 2026-11-14: *"all
 * effects on off for master"*).
 *
 * ▶ One key on the master strip. Lit, the master's effects play: its chain and
 * its Granular. Pressed, every one of them is held off at once, and pressed
 * again they are back exactly as they were, the device bypassed on purpose
 * still bypassed (`state/masterEffects.ts`).
 *
 * ⛔ **Lit means on**, as every device's own switch and every group's dot do.
 * ⚠ Held off is the state somebody forgets, and it is the mix: an export made
 * then has no master effects. So it is said in words beside the unlit key,
 * never by the key's colour alone.
 *
 * ⚠ Its own component rather than a key in the strip's row, as the Headphones
 * key beside it is: that row's fit is a sum (`strip.fits.test.ts`), and this is
 * the master's alone.
 */

import { useTranslation } from 'react-i18next';

import { setMasterEffects, useMasterEffectsOff } from '../../state/masterEffects';
import { HardToggle } from '../hardware/HardButton';

export function MasterEffectsKey() {
  const { t } = useTranslation();
  const off = useMasterEffectsOff();

  return (
    <div className="wavelyne-strip-effects" data-testid="strip-effects">
      <HardToggle
        data-role="master-effects"
        on={!off}
        label={t('mixer.masterEffects.keyLabel')}
        title={t('mixer.masterEffects.keyLabel')}
        data-testid="master-effects-key"
        onClick={() => {
          // ⚠ `off` is what the project holds now, so this asks for the other.
          void setMasterEffects(off);
        }}
      >
        FX
      </HardToggle>
      {/* ⛔ Words, while it holds them off: an export hears the master this way. */}
      {off && (
        <span
          className="wavelyne-strip-effects-badge"
          role="status"
          title={t('mixer.masterEffects.badgeHint')}
          data-testid="master-effects-badge"
        >
          {t('mixer.masterEffects.badge')}
        </span>
      )}
    </div>
  );
}
