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

import { mountCursor } from './cursor-kit/cursor.js';
import './cursor-kit/cursor.css';
import './styles/index.css';
import i18n, { initialLocale } from './i18n';
import App from './App';
import { PanelWindow } from './components/layout/PanelWindow';
import { ErrorBoundary } from './components/report/ErrorBoundary';
import { loadBuildInfo } from './state/build';
import { countInFor } from './state/countIn';
import { panelRegion } from './state/panels';
import { loadPreferences, usePreferences } from './state/preferences';
import { rememberOpenWindows } from './state/reopen';
import { checkAtLaunch } from './state/updates';
import { applyTheme } from './state/theme';
import { applyFrameRate, applyMotion, reducedMotion } from './state/motion';
import { applyAccessibilityPrefs, watchAccessibility } from './state/accessibility';
import { guardDisabled } from './state/disabled';
import { TooltipLayer } from './components/kit/Tooltip';
// ⛔ Imported for its registration: another window's language reaches this one.
import './state/language';
import { setCountIn } from './state/transport';
import { watchDrops } from './state/drop';
import { connectWindows } from './state/windows';
import { mountScore } from './score/mount';

const container = document.getElementById('root');
if (container === null) {
  throw new Error('index.html has no #root — the front end has nowhere to mount');
}

const root = createRoot(container);

// ⛔⛔ **THE FLEET'S CURSOR, A RING AND ITS DOT — TASK-339** (owner, 2026-10-23:
// *"you can see the actual regular mouse cursor for a brief second"*).
// `src/cursor-kit`, synced from `Freally Bugs/cursor-kit` and never edited here.
//
// ⚠ **Here, before the preferences are even asked for**, not after the read
// with the theme: the system's arrow is what shows until the mount, and the
// read can be a long frame on a slow disk. The mount takes over every rule in
// the stylesheets that asks for the arrow or the hand, so the first frame the
// pointer sees is already the ring's. ⚠ `reducedMotion` is asked every frame,
// so a stored *Reduce* that arrives with the read still drops the trail.
//
// ⚠ On `<body>`, outside `#root`: the overlay is `position: fixed`, and the
// window's scale (`--ui-scale`) never touches it. A detached panel is this
// same entry, so it gets the same cursor.
mountCursor({ reducedMotion });

// ⛔⛔ **DISABLED MEANS DISABLED** — TASK-430A (owner, 2026-11-04): a press on
// a disabled control reaches no handler, in the capture phase before React's
// own. Before the first render, so no frame of the app answers one.
guardDisabled(window);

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

void loadPreferences().then(async () => {
  // ⚠ **After the read, before the render.** Applying the default first and
  // correcting once the file arrives is a visible flash of the wrong theme on
  // every launch — and on a light machine whose user chose dark, it is a white
  // flash in a dark room, which is the worst version of it.
  const { theme, locale, motion, frameRate, accessibility } = usePreferences.getState();
  applyTheme(theme);
  // ⛔ TASK-1343: Settings ▸ Accessibility before the first paint, for the theme's reason (a
  // producer who needs a palette or a larger text must never see the first frames without
  // it), and *System* followed live.
  applyAccessibilityPrefs(accessibility, motion);
  watchAccessibility();
  // ⚠ The motion pair rides with the theme, for the same reason: a producer
  // who chose Reduce must never see the title turn for the first frames.
  applyMotion(motion);
  // ⛔ TASK-679D: and the frame rate, before the first loop asks for a frame.
  applyFrameRate(frameRate);
  // ⚠ Same reason as the theme: correcting the language after the first paint
  // is a visible flash of English on every launch for anybody who is not
  // reading it.
  //
  // ⛔ **`initialLocale` decides, not this line.** "The stored choice wins over
  // the machine's" is that function's rule and it is stated there; re-deciding
  // it here made the parameter unreachable and meant a corrupted `locale` — a
  // language Wavelyne does not ship — was handed straight to i18next instead of
  // falling back to English.
  //
  // ⛔ TASK-679D: **awaited**, because a language other than English is a chunk
  // of its own now (`i18n/index.ts`) — loaded here, before the first render, so
  // the first frame is already in it. It is the bundle's own file: no request
  // leaves the machine.
  const chosen = initialLocale(locale);
  if (chosen !== i18n.language || !i18n.hasResourceBundle(chosen, 'translation')) {
    await i18n.changeLanguage(chosen);
  }

  // ⛔ **The count-in preference reaches the engine at startup, not when
  // Settings happens to be opened.** It was pushed by a `useEffect` inside the
  // Recording panel, which mounts only when a producer navigates to it — so on
  // every launch the engine counted in by nothing while the stored preference
  // said four bars, until the one screen that could tell it was visited. ⚠ The
  // picker there sends a *change*; this is the other half, and it belongs
  // beside the theme and the language, which are applied here for exactly the
  // same reason.
  const { countIn } = usePreferences.getState();
  const count = countInFor(countIn);
  void setCountIn(count.mode, count.amount);

  // ⛔ **WHICH WINDOW IS THIS?** — TASK-063A, FR-008. A detached panel is the
  // same bundle showing one region, with none of the application's chrome.
  // ⚠ It asks the backend rather than reading its own URL: the label is
  // Tauri's and a query string does not survive `WebviewUrl::App`. See
  // `state/panels.ts`.
  const region = await panelRegion();

  // ⛔ **Everything this window has to do to agree with the others** — the
  // seam broadcast, which regions are out, where the producer is looking, and
  // the frame-rate guard for a window that is hidden. One function, because the
  // application window and a detached panel connect exactly the same way.
  connectWindows(region);

  // ⛔⛔ **A DRAG OF FILES IS INVISIBLE TO THE WEBVIEW** — TASK-049. Tauri owns
  // the drop and publishes it on the meter snapshot; this is what reads it. ⚠ It
  // takes the region because the arrangement is detachable and one snapshot
  // serves every window — see `state/drop.ts`.
  watchDrops(region);

  // ⛔⛔ **HANDSCORE'S STORES, STARTED ONCE, IN THE APPLICATION WINDOW** —
  // TASK-352, TASK-364. The score page's feeds (`score/mount.ts`): the build's
  // facts, the transport from the meter snapshot every window already reads,
  // the song, and the hit-readiness grade while its panel is open. ⚠ Only the
  // application window: no detached region draws a score view, and a second
  // feed would ask the bridge twice for every change. They run for the
  // window's life, so nothing stops them.
  if (region === undefined) mountScore();

  // ⛔⛔ **THE PANEL WINDOWS OPEN AT QUIT, REOPENED AS LEFT** — TASK-408A
  // (owner, 2026-11-04). The application window keeps the record of which are
  // open and, once per launch, asks Rust to bring them back — which waits for
  // the main window to be up, so none opens under the splash. ⚠ Only here: a
  // panel's own window hears the same mask and must not write it twice.
  if (region === undefined) rememberOpenWindows();

  root.render(
    <StrictMode>
      {/* ⛔ **The LAST resort, not the only boundary** — CRB17. `App` and
          `PanelWindow` each wrap everything below their own titlebar in a
          boundary, so a panel that throws leaves ✕ mounted; this one only
          catches a throw in a titlebar itself, where there is nothing left to
          keep. It used to be the only one, and a blank panel took the window's
          close button with it. */}
      <ErrorBoundary>
        {region === undefined ? <App /> : <PanelWindow region={region} />}
        {/* ⛔ TASK-437B: one tooltip layer per window — every icon-only control
            names itself on hover and on keyboard focus (`kit/Tooltip.tsx`). */}
        <TooltipLayer />
      </ErrorBoundary>
    </StrictMode>,
  );

  // ⛔⛔ **THE LAUNCH UPDATE CHECK — TASK-128, § F-32, AND IT USUALLY DOES
  // NOTHING.**
  //
  // ⛔ **It asks; Rust decides.** `update_check('launch')` returns `refused`
  // without opening a socket unless `updateCheckAtLaunch` is `true` in the
  // stored document — which it is not in a fresh install and is not unless
  // somebody switched it on. Deciding here instead would put charter rule 3's
  // one exception inside the page, where a bug or a tampered bundle could get
  // it wrong; see `wavelyne_app::update::may_check`.
  //
  // ⛔ **Only the application window**, never a detached panel. Four panels out
  // would otherwise be four requests for one launch — and the producer opted in
  // to *a* check, not to one per window.
  //
  // ⚠ **After `root.render`, and the first version of this was above it** with
  // a comment claiming otherwise. Nothing about an update may sit between a
  // producer and their first frame.
  if (region === undefined) void checkAtLaunch();
});
