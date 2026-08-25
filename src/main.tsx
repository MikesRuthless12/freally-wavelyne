/**
 * The front end's entry point.
 *
 * Order matters: the stylesheet and i18next both have to be in place before the
 * first render, or the first paint is unstyled and in the wrong language — and
 * ⚠ **this machine's preferences have to be read before it too**, or every
 * launch shows a frame of the default layout before correcting itself. On a
 * slow disk that frame is a long one.
 */

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import './styles/index.css';
import i18n, { initialLocale } from './i18n';
import App from './App';
import { ErrorBoundary } from './components/report/ErrorBoundary';
import { loadBuildInfo } from './state/build';
import { loadPreferences, usePreferences } from './state/preferences';
import { applyTheme } from './state/theme';

const container = document.getElementById('root');
if (container === null) {
  throw new Error('index.html has no #root — the front end has nowhere to mount');
}

const root = createRoot(container);

// ⚠ The read is awaited, the render is not deferred behind anything else. If
// the preferences cannot be read at all — no backend, a locked file, a browser
// with storage disabled — `loadPreferences` resolves at the defaults rather
// than rejecting, so there is no failure path here to handle: the application
// opens either way, and only its memory of last time is at stake.
// ⚠ **Started together, awaited on the preferences only.** The build line is
// not worth a frame of delay, but the two commands are independent — kicking
// the second off here means it overlaps the read the first paint waits on
// instead of queueing behind the first render.
void loadBuildInfo();

void loadPreferences().then(() => {
  // ⚠ **After the read, before the render.** Applying the default first and
  // correcting once the file arrives is a visible flash of the wrong theme on
  // every launch — and on a light machine whose user chose dark, it is a white
  // flash in a dark room, which is the worst version of it.
  const { theme, locale } = usePreferences.getState();
  applyTheme(theme);
  // ⚠ Same reason as the theme: correcting the language after the first paint
  // is a visible flash of English on every launch for anybody who is not
  // reading it.
  //
  // ⛔ **`initialLocale` decides, not this line.** "The stored choice wins over
  // the machine's" is that function's rule and it is stated there; re-deciding
  // it here made the parameter unreachable and meant a corrupted `locale` — a
  // language Ronin does not ship — was handed straight to i18next instead of
  // falling back to English.
  const chosen = initialLocale(locale);
  if (chosen !== i18n.language) void i18n.changeLanguage(chosen);

  root.render(
    <StrictMode>
      {/* ⛔ Outside `App`, not inside it. The window is borderless, so
          everything a user can press — including the close button — is drawn by
          `App`; a boundary within it would leave a window that cannot be closed
          or moved. */}
      <ErrorBoundary>
        <App />
      </ErrorBoundary>
    </StrictMode>,
  );
});
