/**
 * Settings → Appearance.
 *
 * Theme, the interface sounds' switch, and the scale factor the interface is
 * running at. ⚠ *Meter style* (§ F-23's blade meter) belongs here too and
 * arrives with the meter it switches — a toggle for a drawing that does not
 * exist yet is a control that does nothing.
 */

import { useTranslation } from 'react-i18next';

import { useViewport } from '../../state/layout';
import { usePreferences } from '../../state/preferences';
import { THEME_CHOICES, setThemeChoice, useThemeChoice, type ThemeChoice } from '../../state/theme';
import { scaleFor, typeScaleFor } from '../../lib/uiScale';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';

export function AppearanceSection() {
  const { t } = useTranslation();
  const theme = useThemeChoice();
  const width = useViewport((state) => state.width);
  const scale = scaleFor(width);
  const skipSplash = usePreferences((state) => state.skipSplash);
  const interfaceSounds = usePreferences((state) => state.interfaceSounds);
  const update = usePreferences((state) => state.update);

  return (
    <div className="wavelyne-settings-group">
      <Selector<ThemeChoice>
        label={t('settings.theme')}
        description={t('settings.themeDescription')}
        value={theme}
        testId="settings-theme"
        options={THEME_CHOICES.map((choice) => ({ value: choice, label: t(`theme.${choice}`) }))}
        onChange={setThemeChoice}
      />

      {/* ⚠ **Always available, and deliberately not disabled on a first run.**
          Owner decision: the splash is mandatory until it has played through
          once, and that is enforced in Rust where the record lives — turning it
          on during the very first launch simply takes effect from the next one.
          A control greyed out for reasons the user cannot see is worse than one
          whose description says when it applies. */}
      <Toggle
        label={t('settings.skipSplash')}
        description={t('settings.skipSplashDescription')}
        checked={skipSplash}
        testId="settings-skip-splash"
        onChange={(next) => {
          update({ skipSplash: next });
        }}
      />

      {/* ⛔⛔ **THE INTERFACE SOUNDS' ON/OFF** — owner, 2026-10-06: *"ensure that
          in the Settings modal you have a toggle for On & Off to turn the sounds
          off for the animations"*. ⚠ It switches the sounds of the moves — a
          dialog, a panel, a pop-out — and nothing else: the metronome and the
          preview are not interface sounds. The engine reads the same key out of
          the stored document (`wavelyne_app::uisfx`), so the switch is honoured
          even by a window that never asks. */}
      <Toggle
        label={t('settings.interfaceSounds')}
        description={t('settings.interfaceSoundsDescription')}
        checked={interfaceSounds}
        testId="settings-sounds-interface"
        onChange={(next) => {
          update({ interfaceSounds: next });
        }}
      />

      {/* ⛔ **Reported, not set.** § F-35's factor is derived from the window's
          width and clamped; a control that let a user override it would be the
          "second scaling mechanism" the whole single-source gate exists to
          prevent. What is useful is being able to *see* it, because "everything
          is too small" and "the window is narrow" look identical otherwise. */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <span className="wavelyne-field-label">{t('settings.scale')}</span>
          <span className="wavelyne-field-description">{t('settings.scaleDescription')}</span>
        </span>
        <span className="wavelyne-readout" data-testid="settings-scale">
          {`${Math.round(scale * 100)}% · ${Math.round(typeScaleFor(scale) * 100)}%`}
        </span>
      </div>
    </div>
  );
}
