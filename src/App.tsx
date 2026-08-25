/**
 * The Phase 0 window.
 *
 * ⚠ This is deliberately almost nothing: the shell — the borderless titlebar,
 * the panel system, the splash — is Phase 1. What is here exists to prove the
 * spine works end to end: tokens resolve, both themes swap, all 18 locales
 * load, and the Tauri command seam answers.
 *
 * ⛔ It still meets the UI standard, because "it's only a placeholder" is how a
 * project ends up with a screen nobody ever goes back and fixes: both themes,
 * every string from a catalog, keyboard operable, focus visible, and nothing
 * carrying meaning by colour alone.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { LanguagePicker } from './components/LanguagePicker';
import { ThemeToggle } from './components/ThemeToggle';

/** What the Rust side reports about the build. Mirrors `ronin_app::BuildInfo`. */
interface BuildInfo {
  version: string;
  target: string;
}

/**
 * Asks the Rust side what build this is.
 *
 * ⚠ Returns `null` outside Tauri — in `vite dev` in a browser, and in the
 * Playwright smoke test, there is no backend. That is a real state and it is
 * rendered as one, not as a crash and not as an indefinite spinner.
 */
async function fetchBuildInfo(): Promise<BuildInfo | null> {
  if (!('__TAURI_INTERNALS__' in window)) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return await invoke<BuildInfo>('build_info');
}

export default function App() {
  const { t } = useTranslation();
  const [build, setBuild] = useState<BuildInfo | null>(null);

  useEffect(() => {
    let cancelled = false;
    void fetchBuildInfo()
      .then((info) => {
        if (!cancelled) setBuild(info);
      })
      // ⛔ `invoke` rejects on any IPC error — a command dropped in a refactor,
      // a capability changed in Phase 1. Without this the rejection is
      // unhandled and the build line just never appears, which looks like a
      // styling bug. The "no backend" state is a real state and it is the right
      // one to fall back to.
      .catch(() => {
        if (!cancelled) setBuild(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <main className="flex h-full flex-col items-center justify-center gap-[var(--space-5)] bg-[var(--color-bg)] p-[var(--space-6)] text-center">
      <header className="flex flex-col gap-[var(--space-2)]">
        <h1
          className="m-0 font-[family-name:var(--font-display)] text-[length:var(--text-display)] text-[var(--color-text)]"
          data-testid="app-name"
        >
          {t('app.name')}
        </h1>
        <p className="m-0 text-[length:var(--text-h3)] text-[var(--color-primary)]">
          {t('app.tagline')}
        </p>
        <p className="m-0 text-[var(--color-text-2)]">{t('app.subtitle')}</p>
      </header>

      {/* ⛔ Charter rule 5, in the product rather than only in the README. */}
      <p
        className="m-0 max-w-[52ch] rounded-[var(--radius-float)] border border-[var(--color-border)] bg-[var(--color-surface)] px-[var(--space-4)] py-[var(--space-3)] text-[length:var(--text-small)] text-[var(--color-text-2)]"
        data-testid="no-downloads"
      >
        {t('app.noDownloads')}
      </p>

      <nav className="flex flex-wrap items-center justify-center gap-[var(--space-3)]">
        <ThemeToggle />
        <LanguagePicker />
      </nav>

      {build !== null && (
        <p
          className="m-0 font-[family-name:var(--font-mono)] text-[length:var(--text-micro)] text-[var(--color-text-2)]"
          data-testid="build-status"
        >
          {t('app.buildStatus', { version: build.version, target: build.target })}
        </p>
      )}
    </main>
  );
}
