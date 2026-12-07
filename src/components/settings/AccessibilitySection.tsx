/**
 * ⛔⛔ **SETTINGS ▸ ACCESSIBILITY** — TASK-1343 (the owner, 2026-12-04: *"if we don't have it as
 * a part of Wavelyne or any other app in my fleet already, i need to add "REALLY GOOD"
 * Accessibility options to my app as well for the blind, color blind, etc."*; the global rule
 * *Accessibility, really good*).
 *
 * - **Colour vision:** a palette that repaints every meaning-carrying colour (warnings, errors,
 *   the meters' green, yellow and red) for red-green or blue-yellow colour blindness, or one safe
 *   in monochrome. The palettes are the Freally UI kit's (Okabe–Ito), cut once for the fleet.
 * - **Contrast:** as the system says (Windows' high-contrast and increased-contrast settings),
 *   normal, or high.
 * - **Text size:** 100 % to 200 %, the whole interface with it.
 * - **Reduce motion** stays in Appearance, where Wavelyne has always kept it, and is shown here
 *   too: the same choice, staged the same way.
 *
 * ⛔ Staged like every setting (the owner, 2026-11-17): shown on the page while chosen, written
 * only by Apply or OK, and put back by Cancel. `state/accessibility.ts` writes it onto `<html>`.
 */

import { useTranslation } from 'react-i18next';

import { applyAccessibilityPrefs } from '../../state/accessibility';
import { applyMotion } from '../../state/motion';
import {
  COLOR_VISIONS,
  CONTRAST_CHOICES,
  DEFAULTS,
  MOTION_REDUCES,
  TEXT_SCALES,
  usePreferences,
  type AccessibilityPrefs,
  type ColorVision,
  type ContrastChoice,
  type MotionPrefs,
  type MotionReduce,
} from '../../state/preferences';
import { stagePreference, useDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { Selector } from '../controls/Selector';

/** Shows the choice on the page while it is made; Cancel puts back what is in effect. */
function stageAccessibility(next: AccessibilityPrefs, motion: MotionPrefs): void {
  stagePreference('accessibility', 'accessibility', next, {
    preview: () => {
      applyAccessibilityPrefs(next, motion);
    },
    revert: () => {
      const live = usePreferences.getState();
      applyAccessibilityPrefs(live.accessibility, live.motion);
    },
  });
}

function stageMotion(next: MotionPrefs, accessibility: AccessibilityPrefs): void {
  stagePreference('accessibility', 'motion', next, {
    preview: () => {
      applyMotion(next);
      applyAccessibilityPrefs(accessibility, next);
    },
    revert: () => {
      const live = usePreferences.getState();
      applyMotion(live.motion);
      applyAccessibilityPrefs(live.accessibility, live.motion);
    },
  });
}

export function AccessibilitySection() {
  const { t } = useTranslation();
  const accessibility = useDraft(
    'pref.accessibility',
    usePreferences((state) => state.accessibility),
  );
  const motion = useDraft(
    'pref.motion',
    usePreferences((state) => state.motion),
  );
  useRestoreDefaults('accessibility', [], () => {
    stageAccessibility(DEFAULTS.accessibility, DEFAULTS.motion);
    stageMotion(DEFAULTS.motion, DEFAULTS.accessibility);
  });

  return (
    <div className="wavelyne-settings-group">
      <Selector<ColorVision>
        label={t('settings.colorVision')}
        description={t('settings.colorVisionDescription')}
        value={accessibility.colorVision}
        testId="settings-color-vision"
        options={COLOR_VISIONS.map((vision) => ({
          value: vision,
          label: t(`settings.colorVisions.${vision}`),
        }))}
        onChange={(colorVision) => {
          stageAccessibility({ ...accessibility, colorVision }, motion);
        }}
      />

      <Selector<ContrastChoice>
        label={t('settings.contrast')}
        description={t('settings.contrastDescription')}
        value={accessibility.contrast}
        testId="settings-contrast"
        options={CONTRAST_CHOICES.map((contrast) => ({
          value: contrast,
          label: t(`settings.contrasts.${contrast}`),
        }))}
        onChange={(contrast) => {
          stageAccessibility({ ...accessibility, contrast }, motion);
        }}
      />

      <Selector<string>
        label={t('settings.textSize')}
        description={t('settings.textSizeDescription')}
        value={String(accessibility.textScale)}
        testId="settings-text-size"
        options={TEXT_SCALES.map((scale) => ({
          value: String(scale),
          label: `${Math.round(scale * 100)} %`,
        }))}
        onChange={(chosen) => {
          stageAccessibility({ ...accessibility, textScale: Number(chosen) }, motion);
        }}
      />

      <Selector<MotionReduce>
        label={t('settings.reduce')}
        description={t('settings.reduceDescription')}
        value={motion.reduce}
        testId="settings-accessibility-reduce"
        options={MOTION_REDUCES.map((reduce) => ({
          value: reduce,
          label: reduce === 'reduce' ? t('settings.reduceOn') : t('settings.reduceFollow'),
        }))}
        onChange={(reduce) => {
          stageMotion({ ...motion, reduce }, accessibility);
        }}
      />
    </div>
  );
}
