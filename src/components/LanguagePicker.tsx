/**
 * The language picker.
 *
 * ⛔ English first, the other 17 alphabetically. The order comes from
 * `PICKER_ORDER`, which derives it — the component never sorts, so a component
 * rewrite cannot lose the guarantee.
 *
 * Each language is named **in itself** (`Deutsch`, not `German`), and the
 * option's `lang` attribute tells a screen reader which voice to use for it.
 */

import { useTranslation } from 'react-i18next';

import { PICKER_ORDER } from '../i18n/locales';
import { usePreferences } from '../state/preferences';

export function LanguagePicker() {
  const { t, i18n } = useTranslation();

  return (
    <label className="inline-flex items-center gap-[var(--space-2)]">
      <span className="text-[length:var(--text-small)] text-[var(--color-text-2)]">
        {t('language.label')}
      </span>
      <select
        value={i18n.language}
        onChange={(event) => {
          const code = event.target.value;
          void i18n.changeLanguage(code);
          // ⛔ **Persisted, the same as Settings → Language.** Two pickers on
          // one screen where one silently forgets the choice on relaunch is
          // worse than one picker: whichever the user happens to reach decides
          // whether their language survives quitting.
          usePreferences.getState().update({ locale: code });
        }}
        data-testid="language-picker"
        className="rounded-[var(--radius-control)] border border-[var(--color-border)] bg-[var(--color-surface-2)] px-[var(--space-2)] py-[var(--space-1)] text-[length:var(--text-small)] text-[var(--color-text)]"
      >
        {PICKER_ORDER.map((locale) => (
          <option key={locale.code} value={locale.code} lang={locale.code}>
            {locale.nativeName}
          </option>
        ))}
      </select>
    </label>
  );
}
