/**
 * Settings → About.
 *
 * ⛔ **The build's own facts, and nothing about the machine.** Charter rule 3,
 * and `wavelyne-app::BuildInfo` already has a test that fails if a field naming
 * the user, the host or a path is ever added to it. This renders what crosses
 * that seam and does not gather anything of its own.
 *
 * ⚠ *View the agreement* opens § F-27's gate in review mode — the same
 * component reading the same file, because a second viewer is a second thing
 * that can be stale.
 */

import { useTranslation } from 'react-i18next';

import { useBuild } from '../../state/build';
import { viewAgreement } from '../../state/eula';

export function AboutSection() {
  const { t } = useTranslation();
  const build = useBuild((state) => state.info);
  return (
    <div className="wavelyne-settings-group">
      <p className="wavelyne-about-name">{t('app.name')}</p>
      <p className="wavelyne-field-description">{t('app.subtitle')}</p>

      <div className="wavelyne-field-row">
        <span className="wavelyne-field-label">{t('settings.version')}</span>
        {/* ⚠ "no backend" is a real state — `vite dev`, Playwright — and it is
            rendered as one rather than as a spinner that never resolves. */}
        <span className="wavelyne-readout" data-testid="about-version">
          {build === null ? t('settings.noBackend') : `${build.version} · ${build.target}`}
        </span>
      </div>

      {/* ⛔ Charter rule 5, in the product rather than only in the README. */}
      <p className="wavelyne-field-description" data-testid="about-no-downloads">
        {t('app.noDownloads')}
      </p>

      {/* ⛔ Charter rule 3, said out loud where a user would look for it. It is
          also a claim the supply-chain gate defends: no HTTP client links
          outside `wavelyne-link`. */}
      <p className="wavelyne-field-description" data-testid="about-privacy">
        {t('settings.privacy')}
      </p>

      {/* ⛔ The owner, 2026-12-04: AGPL-3.0-only, with a closed-source commercial licence on
          request (LICENSE, EULA.md, TRADEMARKS.md). */}
      <p className="wavelyne-field-description" data-testid="about-licence">
        {t('settings.licence')}
      </p>

      {/* ⛔ § F-27: the agreement is reopenable at any time. It renders through
          the same component as the first-run gate, from the same file — a
          separate viewer would be a second place the agreement can be shown,
          and one of them would eventually be the stale one. */}
      {/* ⛔ THE LAYOUT PASS (TASK-437I): a worded text button, not a long key —
          About has no main action of its own. */}
      <div>
        <button
          type="button"
          className="wavelyne-textbutton"
          data-testid="about-view-agreement"
          onClick={viewAgreement}
        >
          {t('settings.viewAgreement')}
        </button>
      </div>
    </div>
  );
}
