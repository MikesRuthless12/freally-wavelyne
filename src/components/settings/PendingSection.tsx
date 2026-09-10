/**
 * A settings section whose subsystem does not exist yet.
 *
 * ⛔ **It says so rather than drawing controls that change nothing.** Audio,
 * MIDI, Plugins, Recording and Collaboration are all in `prd.md` § 8.8's
 * section list and none of them has anything behind it in Phase 1 — a sample
 * rate picker for a device Wavelyne cannot open is worse than an empty panel,
 * because the empty panel is at least honest and the picker looks like a bug
 * the first time somebody changes it and nothing happens.
 *
 * ⚠ This is `prd.md` § 8's *empty* state, designed like any other, not a
 * placeholder somebody forgot to replace.
 */

import { useTranslation } from 'react-i18next';

export function PendingSection({ section }: { section: string }) {
  const { t } = useTranslation();
  return (
    <div className="wavelyne-settings-group">
      <p className="wavelyne-field-description" data-testid="settings-pending">
        {t('settings.notYet', { section })}
      </p>
    </div>
  );
}
