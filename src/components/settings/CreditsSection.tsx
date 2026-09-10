/**
 * Settings → Credits — § F-30's **verified-free** dependency list.
 *
 * ⛔ *"The in-app credits page is the evidence behind '100 % free forever, no
 * AI', and it will get quoted back at us."* Every line comes from
 * `credits.generated.json`, which `scripts/check-licences.mjs` writes from the
 * actual dependency graph and a CI gate re-checks for drift. ⛔ Never edited by
 * hand: a hand-maintained list is wrong by the second release.
 *
 * ⛔⛔ **THE HEADLINE COUNTS WHAT SHIPS, NOT WHAT BUILDS.** It used to say
 * *"926 components"*, and 360 of those were Babel, ESLint and Playwright —
 * build tooling that is not inside the installed application at all. On the one
 * page in the product that exists to be quoted back at us, a number that
 * overstates what ships is the worst thing it can carry, so the two numbers are
 * now two sentences. ▶ Found by review at TASK-122; no gate could see it,
 * because the number was right about the array it was counting.
 *
 * ⚠ **Loaded on demand, not imported.** The file is a few hundred kilobytes of
 * JSON and a static import puts every byte of it on the cold-start path — for a
 * page most users open once, if ever. The 3-second startup budget is measured
 * to a usable arrangement, and this is exactly the kind of thing that quietly
 * spends it.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { CREDIT_KINDS, CREDIT_KIND_LABEL, isCreditKind } from './creditKinds';

/** One line of the generated file. ⚠ Its shape is `check-licences.mjs`'s, not ours. */
interface Credit {
  readonly kind: string;
  readonly name: string;
  readonly version: string;
  readonly licence: string;
  readonly authors?: readonly string[];
  readonly dev?: boolean;
}

/** The generated document. */
interface CreditsFile {
  readonly counts: { readonly total: number };
  readonly entries: readonly Credit[];
}

/**
 * The author, without the contact address.
 *
 * ⚠ `cargo metadata` hands back `Micah Johnston <micah@example.com>`, which is
 * the crate's own published string. The name is the attribution § F-30 asks
 * for; putting somebody's email address on a panel in a shipped DAW is not.
 * The address stays in the generated JSON, where it is a faithful copy of the
 * manifest, and is dropped on the way to the screen.
 *
 * ⚠ **npm packages have no author here and that is not an oversight.**
 * `package-lock.json` carries no author field at all — the only offline source
 * is `node_modules`, whose contents differ by platform (optional
 * per-architecture packages) and would make the drift gate fail on Linux for a
 * tree that is correct on Windows. The registry is a network call, and charter
 * rule 3 forbids one. So the row shows no author rather than a guessed one.
 */
function authorOf(credit: Credit): string {
  return (credit.authors?.[0] ?? '').replace(/\s*<[^>]*>\s*/g, ' ').trim();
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
        // read as "Wavelyne uses nothing", which is the opposite of the claim this
        // page exists to support.
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  if (failed) {
    return (
      <div className="wavelyne-settings-group">
        <p className="wavelyne-field-description" role="alert">
          {t('settings.creditsFailed')}
        </p>
      </div>
    );
  }

  if (credits === null) {
    return (
      <div className="wavelyne-settings-group">
        {/* ⚠ A loading state that says what it is loading. `prd.md` § 8:
            skeletons never lie about content. */}
        <p className="wavelyne-field-description">{t('settings.creditsLoading')}</p>
      </div>
    );
  }

  const shipped = credits.filter((credit) => credit.dev !== true).length;

  // ⛔ The six declared categories first, then **any kind this build has never
  // heard of** under its own raw id. Nothing is filtered away: the whole reason
  // the categories were missing for so long is that a list can be wrong by
  // omission and look perfectly healthy.
  const unknown = [...new Set(credits.map((credit) => credit.kind))].filter(
    (kind) => !isCreditKind(kind),
  );

  return (
    <div className="wavelyne-settings-group">
      <p className="wavelyne-field-description" data-testid="credits-count">
        {t('settings.creditsShipped', { count: shipped })}
      </p>
      <p className="wavelyne-field-description" data-testid="credits-build-only">
        {t('settings.creditsBuildOnly', { count: credits.length - shipped })}
      </p>
      <div data-testid="credits-list">
        {[...CREDIT_KINDS, ...unknown].map((kind) => {
          const entries = credits.filter((credit) => credit.kind === kind);
          if (entries.length === 0) return null;
          return (
            <section
              key={kind}
              className="wavelyne-credits-group"
              data-testid={`credits-group-${kind}`}
            >
              <h3 className="wavelyne-credits-group-title">
                {isCreditKind(kind) ? t(CREDIT_KIND_LABEL[kind]) : kind} ({entries.length})
              </h3>
              <ul className="wavelyne-credits">
                {entries.map((credit) => (
                  <li
                    key={`${credit.kind}:${credit.name}@${credit.version}`}
                    className="wavelyne-credit"
                  >
                    <span className="wavelyne-credit-name">{credit.name}</span>
                    <span className="wavelyne-credit-authors">{authorOf(credit)}</span>
                    <span className="wavelyne-credit-version">{credit.version}</span>
                    <span className="wavelyne-credit-licence">{credit.licence}</span>
                  </li>
                ))}
              </ul>
            </section>
          );
        })}
      </div>
    </div>
  );
}
