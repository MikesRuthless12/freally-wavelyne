/**
 * The application.
 *
 * ⛔ **The window is borderless from TASK-016**, so everything a user sees —
 * including the titlebar and the − □ ✕ — is drawn here. There is no operating
 * system chrome to fall back on: an exception thrown above this component
 * leaves a window that cannot be closed or moved, which is why `ErrorBoundary`
 * (TASK-024B) sits outside it in `main.tsx` rather than inside.
 *
 * ⚠ The body below the titlebar is still the Phase 0 placeholder. The layout
 * frame replaces it at TASK-018; what it proves in the meantime is unchanged —
 * tokens resolve, both themes swap, 18 catalogs load, and the Rust seam
 * answers.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { LanguagePicker } from './components/LanguagePicker';
import { ThemeToggle } from './components/ThemeToggle';
import { AppFrame } from './components/layout/AppFrame';
import { Eula } from './components/eula/Eula';
import { Settings } from './components/settings/Settings';
import { Splash } from './components/splash/Splash';
import { CutSweep } from './components/motion/Cut';
import { Titlebar } from './components/titlebar/Titlebar';
import { actionFor } from './lib/shortcuts';
import { PANELS, togglePanel, useSettingsOpen } from './state/layout';
import { closeAgreement, useAgreementOpen, useEulaAccepted } from './state/eula';
import { useBuild } from './state/build';
import { usePreferences } from './state/preferences';
import { useThemeSweep } from './state/theme';

export default function App() {
  const { t } = useTranslation();
  const build = useBuild((state) => state.info);
  const sweep = useThemeSweep();
  const [splashDone, setSplashDone] = useState(false);

  // ⚠ **What "ready" means today, and what it will mean.** The splash ends the
  // moment there is nothing left to wait for; right now that is this machine's
  // preferences, which `main.tsx` reads before the first render — so the splash
  // takes its floor and leaves. ⛔ In Phase 2 the audio engine joins this
  // signal, and that is when the flag starts doing visible work. It is wired
  // now rather than remembered later.
  const ready = usePreferences((state) => state.loaded);

  // ⛔ § F-27: **nothing works until the user chooses Agree.** The frame renders
  // behind the gate — there is nothing in it yet and hiding it would only make
  // the first frame after acceptance a flash of layout — but the gate's scrim
  // covers the window and the shortcut dispatcher below refuses to act.
  const accepted = useEulaAccepted();
  const readingAgreement = useAgreementOpen();

  // ⛔ **One dispatcher, reading the one table.** Every shortcut in Ronin
  // arrives here and is looked up in `SHORTCUTS`; nothing else attaches a
  // `keydown` listener of its own. Two listeners that both think they own a
  // chord is how a key starts doing two things, or one thing twice.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // ⛔ Not one shortcut works before acceptance. Without this, `Mod+1`
      // toggles a panel behind the gate and `Mod+,` opens Settings on top of
      // it — "nothing works" has to mean nothing.
      if (!accepted) return;

      const action = actionFor(event);
      if (action === undefined) return;

      if (action === 'app.settings') {
        event.preventDefault();
        useSettingsOpen.getState().toggle();
        return;
      }

      const panel = PANELS.find((entry) => entry.shortcut === action);
      if (panel === undefined) return;
      // ⚠ Only after something has actually claimed the key. Preventing the
      // default for a chord nothing handles takes it away from the webview and
      // from the operating system for no reason.
      event.preventDefault();
      togglePanel(panel.id);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [accepted]);

  return (
    <div className="flex h-full flex-col">
      {/* ⛔ The theme swap rides the cut — § F-22's third use of it. The sweep
          sits above everything and passes input straight through; under
          `prefers-reduced-motion` it renders nothing at all and the theme simply
          changes. */}
      {sweep !== null && <CutSweep direction={sweep} />}

      {/* ⚠ § F-21: on a first run the splash completes and hands off to the
          agreement, not to the arrangement. */}
      {splashDone && !accepted && <Eula />}
      {splashDone && accepted && readingAgreement && <Eula review onClose={closeAgreement} />}

      {!splashDone && (
        <Splash
          ready={ready}
          onDone={() => {
            setSplashDone(true);
          }}
        />
      )}

      <Titlebar />

      <Settings />

      <AppFrame />

      {/* ⚠ The Phase 0 strip, now a footer under the frame rather than the whole
          window. It stays until the surfaces that replace it exist: the theme
          and language controls move into Settings at TASK-019/020, and the
          build line into Settings → About. ⛔ `workspace` is still the region
          the locale sweep compares across languages — translated prose only, no
          control whose label changes with any other state. The sweep learned
          that the hard way: its first version compared a region containing the
          theme toggle, so English-at-system never equalled German-at-dark and
          the assertion could not fail. */}
      <footer className="flex shrink-0 flex-wrap items-center justify-between gap-[var(--space-3)] border-t border-[var(--color-border)] bg-[var(--color-surface)] px-[var(--space-4)] py-[var(--space-2)]">
        <section
          data-testid="workspace"
          className="flex flex-wrap items-baseline gap-[var(--space-3)]"
        >
          <h1
            className="m-0 font-[family-name:var(--font-display)] text-[length:var(--text-h3)] text-[var(--color-text)]"
            data-testid="app-name"
          >
            {t('app.name')}
          </h1>
          <p className="m-0 text-[length:var(--text-small)] text-[var(--color-primary)]">
            {t('app.tagline')}
          </p>
          {/* ⛔ Charter rule 5, in the product rather than only in the README. */}
          <p
            className="m-0 text-[length:var(--text-small)] text-[var(--color-text-2)]"
            data-testid="no-downloads"
          >
            {t('app.noDownloads')}
          </p>
        </section>

        <nav className="flex flex-wrap items-center gap-[var(--space-3)]">
          <ThemeToggle />
          <LanguagePicker />
          {build !== null && (
            <span
              className="font-[family-name:var(--font-mono)] text-[length:var(--text-micro)] text-[var(--color-text-2)]"
              data-testid="build-status"
            >
              {t('app.buildStatus', { version: build.version, target: build.target })}
            </span>
          )}
        </nav>
      </footer>
    </div>
  );
}
