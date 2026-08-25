/**
 * Settings → Credits — § F-30's **verified-free** dependency list.
 *
 * ⛔ *"The in-app credits page is the evidence behind '100 % free forever, no
 * AI', and it will get quoted back at us."* Every line comes from
 * `credits.generated.json`, which `scripts/check-licences.mjs` writes from the
 * actual dependency graph and a CI gate re-checks for drift. ⛔ Never edited by
 * hand: a hand-maintained list is wrong by the second release.
 *
 * ⚠ **Loaded on demand, not imported.** The file is a few hundred kilobytes of
 * JSON and a static import puts every byte of it on the cold-start path — for a
 * page most users open once, if ever. The 3-second startup budget is measured
 * to a usable arrangement, and this is exactly the kind of thing that quietly
 * spends it.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

/** One line of the generated file. ⚠ Its shape is `check-licences.mjs`'s, not ours. */
interface Credit {
  readonly kind: string;
  readonly name: string;
  readonly version: string;
  readonly licence: string;
}

/** The generated document. */
interface CreditsFile {
  readonly counts: { readonly total: number };
  readonly entries: readonly Credit[];
}

export function CreditsSection() {
  const { t } = useTranslation();
  const [credits, setCredits] = useState<readonly Credit[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void import('../../assets/credits.generated.json')
      .then((module) => {
        if (cancelled) return;
        const loaded = module.default as unknown as CreditsFile;
        setCredits([...loaded.entries]);
      })
      .catch(() => {
        // ⛔ A real state, rendered as one. The generated file is committed, so
        // this only happens if the bundle is broken — and a blank panel would
        // read as "Ronin uses nothing", which is the opposite of the claim this
        // page exists to support.
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  if (failed) {
    return (
      <div className="ronin-settings-group">
        <p className="ronin-field-description" role="alert">
          {t('settings.creditsFailed')}
        </p>
      </div>
    );
  }

  if (credits === null) {
    return (
      <div className="ronin-settings-group">
        {/* ⚠ A loading state that says what it is loading. `prd.md` § 8:
            skeletons never lie about content. */}
        <p className="ronin-field-description">{t('settings.creditsLoading')}</p>
      </div>
    );
  }

  return (
    <div className="ronin-settings-group">
      <p className="ronin-field-description" data-testid="credits-count">
        {t('settings.creditsCount', { count: credits.length })}
      </p>
      <ul className="ronin-credits" data-testid="credits-list">
        {credits.map((credit) => (
          <li key={`${credit.name}@${credit.version}`} className="ronin-credit">
            <span className="ronin-credit-name">{credit.name}</span>
            <span className="ronin-credit-version">{credit.version}</span>
            <span className="ronin-credit-licence">{credit.licence}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
