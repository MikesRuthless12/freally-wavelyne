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
 */

import { useTranslation } from 'react-i18next';

import { PICKER_ORDER } from '../../i18n/locales';
import { usePreferences } from '../../state/preferences';
import { Selector } from '../controls/Selector';

export function LanguageSection() {
  const { t, i18n } = useTranslation();
  const update = usePreferences((state) => state.update);

  return (
    <div className="wavelyne-settings-group">
      <Selector
        label={t('language.label')}
        description={t('settings.languageDescription')}
        value={i18n.language}
        testId="settings-language"
        options={PICKER_ORDER.map((locale) => ({
          value: locale.code,
          label: locale.nativeName,
          lang: locale.code,
        }))}
        onChange={(code) => {
          void i18n.changeLanguage(code);
          // ⚠ Stored per machine, so the choice survives a relaunch. Without
          // this the app falls back to the OS language every time, which is
          // exactly wrong for the user who went looking for this control.
          update({ locale: code });
        }}
      />
    </div>
  );
}
