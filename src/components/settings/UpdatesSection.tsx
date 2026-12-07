/**
 * ⛔⛔ **SETTINGS → UPDATES — TASK-128, § F-32.**
 *
 * ▶ This screen is the **disclosure**, and that is its first job. Wavelyne's own
 * About page says *"no automatic connections of any kind"*, and the updater is
 * the one exception to charter rule 3 — so the only way both sentences stay true
 * is if this panel says, in plain words and in eighteen languages:
 *
 * - **what** would be contacted (the endpoint, read from Rust so it cannot
 *   drift from the one the request actually uses),
 * - **when** it would happen (never, unless the button below is pressed or the
 *   toggle below that is switched on),
 * - **what is sent** (nothing about the machine, the producer or the project —
 *   a GET for a static file),
 * - **when it last happened**, which is the claim a producer can check against
 *   their own firewall log.
 *
 * ⛔ **The toggle is off in a fresh install and nothing here turns it on by
 * itself.** `DEFAULTS.updateCheckAtLaunch` is `false` and Rust refuses a launch
 * check by reading that key out of the document — not by being told.
 *
 * ⛔ **An update is never installed silently.** The version, the date, the
 * changelog and the size are all on screen before *Install and restart* exists
 * to press, which is § F-32's rule and the reason `update_install` refuses
 * unless a check has already offered something.
 *
 * ⚠ **The changelog is rendered as text.** It comes off the network; React
 * escaping it is what stops a release note being able to do anything the page
 * can do, and there is deliberately no markdown renderer here.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { hasBackend } from '../../lib/backend';
import { useBuild } from '../../state/build';
import { usePreferences } from '../../state/preferences';
import { usePreferenceDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { checkForUpdates, loadUpdateEndpoint, useUpdates } from '../../state/updates';
import { Toggle } from '../controls/Toggle';
import { IconButton } from '../kit/IconButton';
import { readableDate } from '../updates/format';
import { OfferAnswers, OfferDate, OfferNotes, OfferSize } from '../updates/UpdateOffer';

export function UpdatesSection() {
  const { t } = useTranslation();
  const build = useBuild((state) => state.info);
  const phase = useUpdates((state) => state.phase);
  const endpoint = useUpdates((state) => state.endpoint);
  // ⛔ Staged, written by Apply or OK (the owner, 2026-11-17).
  const [checkAtLaunch, setCheckAtLaunch] = usePreferenceDraft('updates', 'updateCheckAtLaunch');
  useRestoreDefaults('updates', ['updateCheckAtLaunch']);
  const lastChecked = usePreferences((state) => state.updateLastChecked);

  // ⛔ **Reads the endpoint. It does NOT check for an update.** Opening a
  // settings page must never be a network request — that would be exactly the
  // automatic connection this panel promises does not happen.
  useEffect(() => {
    void loadUpdateEndpoint();
  }, []);

  const busy = phase.kind === 'checking' || phase.kind === 'installing';

  // ⛔ **A failed INSTALL is said as one.** Every `failed` phase read *"The
  // check did not finish"*, so a producer whose installer stopped was told
  // their check had failed and pressed *Check* again for an update they had
  // already found. ⚠ `failed` carries no reason of its own, so the phase just
  // before it decides — adjusted during render, exactly as `UpdatePrompt` does.
  const [previous, setPrevious] = useState(phase);
  const [installFailed, setInstallFailed] = useState(false);
  if (phase !== previous) {
    setPrevious(phase);
    setInstallFailed(phase.kind === 'failed' && previous.kind === 'installing');
  }

  return (
    <div className="wavelyne-settings-group">
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-label">{t('settings.version')}</span>
        <span className="wavelyne-readout" data-testid="updates-version">
          {build === null ? t('settings.noBackend') : build.version}
        </span>
      </div>

      {/* ── The disclosure ─────────────────────────────────────────────── */}
      {/* ⛔ § F-32's privacy contract, on the screen it describes rather than
          only in the EULA. A promise a producer has to go and find is a promise
          most of them never read. */}
      <p className="wavelyne-field-description" data-testid="updates-privacy">
        {t('updates.privacy')}
      </p>
      {/* ⚠ From Rust. A second copy of this URL in TypeScript would be the copy
          that goes stale, on the one screen that must be exact about it. */}
      {endpoint !== null && (
        <p className="wavelyne-field-description" data-testid="updates-endpoint">
          {t('updates.endpoint', { url: endpoint })}
        </p>
      )}

      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <span className="wavelyne-field-label">{t('updates.lastChecked')}</span>
          <span className="wavelyne-field-description">{t('updates.lastCheckedHint')}</span>
        </span>
        <span className="wavelyne-settings-actions">
          <span className="wavelyne-readout" data-testid="updates-last-checked">
            {/* ⚠ "Never" is the honest answer for a fresh install and it is the
                one most producers will see, because the toggle below is off. */}
            {readableDate(lastChecked, 'dateTime') ?? t('updates.never')}
          </span>
          {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): *Check for updates* is a small icon
            beside the date it moves, its name its tooltip (*Checking…* while it
            looks) — not a long key. The page's one rendered key is *Install and
            restart*, and only while there is an update to install. */}
          <IconButton
            glyph="refresh"
            label={phase.kind === 'checking' ? t('updates.checking') : t('updates.check')}
            testId="updates-check"
            disabled={busy || !hasBackend()}
            // ⛔ Disabled says why: no backend to ask, or a check or install under way.
            disabledReason={
              !hasBackend()
                ? t('settings.noBackend')
                : phase.kind === 'installing'
                  ? t('updates.installing')
                  : t('updates.checking')
            }
            onClick={() => {
              void checkForUpdates();
            }}
          />
        </span>
      </div>

      {/* ── The opt-in ─────────────────────────────────────────────────── */}
      {/* ⛔ The rendered switch, as every other on/off setting is (owner,
          2026-10-06). ⛔ The description says what switching it on actually
          changes, rather than describing the switch. */}
      <Toggle
        label={t('updates.atLaunch')}
        description={t('updates.atLaunchHint')}
        checked={checkAtLaunch}
        testId="updates-at-launch"
        onChange={(on) => {
          setCheckAtLaunch(on);
        }}
      />

      {/* ── What came back ─────────────────────────────────────────────── */}
      {/* ⛔⛔ **THERE IS NO REFUSAL LINE, AND ITS ABSENCE IS THE FIX.** A
          refusal is only ever the launch check meeting a toggle that is off, so
          drawing it put a `role="status"` sentence — *"Nothing was contacted."*
          — under a hint that already begins *"Off."*, announcing the result of
          something the producer had not done. `updates.ts` maps it to `idle`;
          nothing here needs to know. */}
      {phase.kind === 'upToDate' && (
        <p className="wavelyne-field-description" role="status" data-testid="updates-current">
          {t('updates.current')}
        </p>
      )}

      {phase.kind === 'failed' && (
        // ⚠ With the reason. A check that failed silently is a button that
        // looks broken, and the reason is usually "no network", which the
        // producer can act on.
        <p className="wavelyne-field-description" role="alert" data-testid="updates-failed">
          {installFailed
            ? t('updates.installFailed', { reason: phase.reason })
            : t('updates.failed', { reason: phase.reason })}
        </p>
      )}

      {/* ⚠ The same pieces the launch prompt draws — see `UpdateOffer`. */}
      {phase.kind === 'found' && (
        <div className="wavelyne-crash-notice" role="status" data-testid="updates-offer">
          <p className="wavelyne-field-label" data-testid="updates-offer-version">
            {t('updates.found', { version: phase.offer.version })}
          </p>
          <OfferDate offer={phase.offer} testId="updates-offer-date" />
          <OfferSize offer={phase.offer} testId="updates-offer-size" />
          <OfferNotes offer={phase.offer} testId="updates-offer-notes" />
          <OfferAnswers testId="updates" />
        </div>
      )}

      {phase.kind === 'installing' && (
        <p className="wavelyne-field-description" role="status" data-testid="updates-installing">
          {t('updates.installing')}
        </p>
      )}

      {!hasBackend() && (
        // ⚠ A real state — `vite dev`, Playwright — and rendering nothing here
        // would make a disabled button look like a bug.
        <p className="wavelyne-field-description" data-testid="updates-no-backend">
          {t('settings.noBackend')}
        </p>
      )}
    </div>
  );
}
