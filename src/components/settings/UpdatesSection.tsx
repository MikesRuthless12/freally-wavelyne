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

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { hasBackend } from '../../lib/backend';
import { useBuild } from '../../state/build';
import { usePreferences } from '../../state/preferences';
import {
  checkForUpdates,
  installUpdate,
  loadUpdateEndpoint,
  useUpdates,
} from '../../state/updates';

/**
 * A date as something a person reads, or `null` if the string is not one.
 *
 * ⛔⛔ **`new Date('yesterday').toLocaleDateString()` is the literal text
 * "Invalid Date", and it reaches the screen.** Two strings arrive here that
 * nothing validates: `pub_date` out of `latest.json`, which `declared_date`
 * passes through exactly as the manifest spelled it, and `updateLastChecked`
 * out of `preferences.json`, which `parsePreferences` accepts as any non-empty
 * string. A release published with a typo in one field would print
 * "Invalid Date" under the version number on every producer's machine.
 *
 * ⚠ `null` rather than a placeholder, so each caller decides: the last-checked
 * readout falls back to "Never" — an unreadable stamp is not a record of a
 * check — and the offer simply drops the line.
 */
function readableDate(value: string | null, how: 'date' | 'dateTime'): string | null {
  if (value === null || value === '') return null;
  const when = new Date(value);
  if (Number.isNaN(when.getTime())) return null;
  return how === 'date' ? when.toLocaleDateString() : when.toLocaleString();
}

/**
 * Bytes as something a person reads.
 *
 * ⚠ **Powers of 1024, labelled MB**, which is what every installer and every
 * operating system's file listing says. Being pedantically correct with "MiB"
 * here would make Wavelyne the only thing on the machine that disagrees with
 * the number beside the download.
 */
function readableBytes(bytes: number): string {
  const mb = bytes / (1024 * 1024);
  return mb >= 10 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}

export function UpdatesSection() {
  const { t } = useTranslation();
  const build = useBuild((state) => state.info);
  const phase = useUpdates((state) => state.phase);
  const endpoint = useUpdates((state) => state.endpoint);
  const checkAtLaunch = usePreferences((state) => state.updateCheckAtLaunch);
  const lastChecked = usePreferences((state) => state.updateLastChecked);
  const update = usePreferences((state) => state.update);

  // ⛔ **Reads the endpoint. It does NOT check for an update.** Opening a
  // settings page must never be a network request — that would be exactly the
  // automatic connection this panel promises does not happen.
  useEffect(() => {
    void loadUpdateEndpoint();
  }, []);

  const busy = phase.kind === 'checking' || phase.kind === 'installing';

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
        <span className="wavelyne-readout" data-testid="updates-last-checked">
          {/* ⚠ "Never" is the honest answer for a fresh install and it is the
              one most producers will see, because the toggle below is off. */}
          {readableDate(lastChecked, 'dateTime') ?? t('updates.never')}
        </span>
      </div>

      <button
        type="button"
        className="wavelyne-shortcut-chord"
        data-testid="updates-check"
        disabled={busy || !hasBackend()}
        onClick={() => {
          void checkForUpdates();
        }}
      >
        {phase.kind === 'checking' ? t('updates.checking') : t('updates.check')}
      </button>

      {/* ── The opt-in ─────────────────────────────────────────────────── */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="updates-at-launch">
            {t('updates.atLaunch')}
          </label>
          {/* ⛔ The description says what switching it on actually changes,
              rather than describing the switch. */}
          <span className="wavelyne-field-description">{t('updates.atLaunchHint')}</span>
        </span>
        <input
          id="updates-at-launch"
          type="checkbox"
          data-testid="updates-at-launch"
          checked={checkAtLaunch}
          onChange={(event) => {
            update({ updateCheckAtLaunch: event.target.checked });
          }}
        />
      </div>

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
          {t('updates.failed', { reason: phase.reason })}
        </p>
      )}

      {phase.kind === 'found' && (
        <div className="wavelyne-crash-notice" role="status" data-testid="updates-offer">
          <p className="wavelyne-field-label" data-testid="updates-offer-version">
            {t('updates.found', { version: phase.offer.version })}
          </p>
          {/* ⚠ Dropped entirely when it will not parse — see `readableDate`.
              The date is decoration beside the version; a line reading
              "Invalid Date" is worse than no line. */}
          {readableDate(phase.offer.date, 'date') !== null && (
            <p className="wavelyne-field-description" data-testid="updates-offer-date">
              {readableDate(phase.offer.date, 'date')}
            </p>
          )}
          <p className="wavelyne-field-description" data-testid="updates-offer-size">
            {/* ⚠ "The manifest says" rather than "it is". `latest.json` is not
                signed — only the artifact it points at is — so the size is a
                claim, and it is shown as one. */}
            {phase.offer.declaredBytes === null
              ? t('updates.sizeUnknown')
              : t('updates.size', { size: readableBytes(phase.offer.declaredBytes) })}
          </p>
          {/* ⛔ Text, never markup. See the module header. */}
          <p className="wavelyne-update-notes" data-testid="updates-offer-notes">
            {phase.offer.notes === '' ? t('updates.noNotes') : phase.offer.notes}
          </p>
          <div className="wavelyne-crash-actions">
            <button
              type="button"
              className="wavelyne-shortcut-chord"
              data-testid="updates-install"
              disabled={busy}
              onClick={() => {
                void installUpdate();
              }}
            >
              {t('updates.install')}
            </button>
            {/* ⚠ *Not now* is a real answer and it costs nothing: it puts the
                panel back where it was without contacting anything. */}
            <button
              type="button"
              className="wavelyne-shortcut-chord"
              data-testid="updates-not-now"
              disabled={busy}
              onClick={() => {
                useUpdates.setState({ phase: { kind: 'idle' } });
              }}
            >
              {t('updates.notNow')}
            </button>
          </div>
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
