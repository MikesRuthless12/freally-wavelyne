/**
 * Settings → Language — **the canonical picker.**
 *
 * ⛔ Charter rule 6: English first, the other seventeen alphabetically, always.
 * The order comes from `PICKER_ORDER`, which derives it — this component never
 * sorts, so a rewrite of it cannot lose the guarantee.
 *
 * ⚠ Each language is named **in itself** (`Deutsch`, not `German`), and the
 * option's `lang` tells a screen reader which voice to use for it. A picker
 * that reads `German` only helps people who already read English, who are the
 * people least likely to need the picker.
 *
 * ⛔ **Shown at once, remembered by Apply** (the owner, 2026-11-17: Settings saves nothing until
 * Apply or OK). The window speaks the language chosen while it is chosen, so it can be judged;
 * Apply stores it per machine; Cancel puts back the language in effect.
 */

import { useTranslation } from 'react-i18next';

import { initialLocale } from '../../i18n';
import { PICKER_ORDER } from '../../i18n/locales';
import { DEFAULTS, usePreferences } from '../../state/preferences';
import { stagePreference, useDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { Selector } from '../controls/Selector';

/** Stages `locale` (`null`: the machine's own), heard on the page at once. */
function stageLocale(locale: string | null, change: (code: string) => unknown): void {
  stagePreference('language', 'locale', locale, {
    preview: () => {
      void change(initialLocale(locale));
    },
    revert: () => {
      void change(initialLocale(usePreferences.getState().locale));
    },
  });
}

export function LanguageSection() {
  const { t, i18n } = useTranslation();
  const change = (code: string) => i18n.changeLanguage(code);
  // ⚠ What is staged, else what the window speaks.
  const staged = useDraft<string | null | undefined>('pref.locale', undefined);
  const value = staged === undefined ? i18n.language : initialLocale(staged);
  useRestoreDefaults('language', [], () => {
    stageLocale(DEFAULTS.locale, change);
  });

  return (
    <div className="wavelyne-settings-group">
      <Selector
        label={t('language.label')}
        description={t('settings.languageDescription')}
        value={value}
        testId="settings-language"
        options={PICKER_ORDER.map((locale) => ({
          value: locale.code,
          label: locale.nativeName,
          lang: locale.code,
        }))}
        onChange={(code) => {
          // ⚠ Stored per machine by Apply, so the choice survives a relaunch.
          stageLocale(code, change);
        }}
      />
    </div>
  );
}
