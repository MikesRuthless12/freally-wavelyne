/**
 * The titlebar Ronin draws instead of the operating system's.
 *
 * `prd.md` § 8.2 lays out what eventually lives here — mark, panel buttons,
 * transport, master meter, − □ ✕. Phase 1 builds the frame and the two ends of
 * it; the transport and the meter arrive with the engine that can fill them,
 * because a transport that cannot play is a picture of a transport.
 *
 * ⛔ **THE DRAG REGION IS THE TITLEBAR MINUS THE INTERACTIVE CONTROLS.** This
 * is the classic bug in every custom titlebar ever written: the drag handler
 * goes on the bar, the buttons are inside the bar, and the OS move loop starts
 * on `mousedown` — so the click never completes and the close button does
 * nothing. It is not subtle once you see it and it is invisible until you try
 * to press something.
 *
 * ⚠ **Double-click maximises, and it has to be checked before the drag starts**
 * — once `start_dragging` hands the window to the OS, no second `mousedown`
 * ever reaches us. `MouseEvent.detail` is the click count and it is already
 * there on the first event of the pair.
 */

import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend } from '../../lib/backend';
import { useBuild } from '../../state/build';

import { FileMenu } from '../menus/FileMenu';

import { PanelButtons } from './PanelButtons';
import { WindowControls } from './WindowControls';

/**
 * Ronin's mark: a dark ground with one blade of light through it.
 *
 * ⛔ Drawn here, from the tokens, like `scripts/generate-icon.mjs` draws the
 * application icon from the same idea. Nothing traced, nothing borrowed
 * (Build Philosophy §12).
 */
/**
 * The wordmark's glyph — the same mark as the application icon.
 *
 * ⛔ **It is the icon, drawn again in SVG, and that is deliberate.** What was
 * here before was a different design entirely: a filled tile with a straight
 * stroke and a dot on it, left over from before the icon existed. Two marks for
 * one product is how a product ends up with no mark at all — and the old one
 * also drew its own tile, which in the light theme put a pale box inside a pale
 * titlebar with a broken-looking ring on it.
 *
 * ⚠ **No tile here, unlike the icon.** The icon needs a ground because it sits
 * on a taskbar next to other icons; this sits on the titlebar's own surface and
 * a second surface behind it is just a smudge at 16 px. The `12 panel glyphs`
 * are drawn the same way, and for the same reason.
 *
 * ⚠ **Every colour is a token**, so it follows the theme. The blade takes
 * `--color-text` rather than `--blade`: on the titlebar's surface that is the
 * one value guaranteed to be legible in both themes, which is exactly what a
 * hard-coded near-white was not.
 */
function Mark() {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
      focusable="false"
    >
      {/* The ring — the session — in two arcs, severed where the sword crosses.
          ⚠ Two arcs rather than one circle with a dash pattern: a dashed stroke
          puts its gaps wherever the renderer starts the path, which is not
          reliably where the blade is. */}
      <path
        d="M 12.79 8.33 A 4.8 4.8 0 0 1 4.79 11.57"
        stroke="var(--color-primary)"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
      <path
        d="M 3.21 7.67 A 4.8 4.8 0 0 1 11.21 4.43"
        stroke="var(--color-primary)"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
      {/* The guard, and the blade on the app's shared −22° axis. */}
      <path
        d="M 5.97 6.99 L 7.25 10.14"
        stroke="var(--color-primary)"
        strokeWidth="1.4"
        strokeLinecap="round"
      />
      <path
        d="M 2.34 10.29 L 13.93 5.60"
        stroke="var(--color-text)"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
    </svg>
  );
}

/**
 * Did this press land on something that handles its own clicks?
 *
 * ⛔ The list is by role, not by tag name: a `<div role="slider">` in the
 * transport is as interactive as a `<button>`, and the drag region swallowing
 * it would be the same bug wearing different markup.
 */
function isInteractive(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return (
    target.closest(
      'button, a, input, select, textarea, [role="button"], [role="slider"], [role="menuitem"], [contenteditable="true"]',
    ) !== null
  );
}

export function Titlebar() {
  const { t } = useTranslation();
  // ⛔ **One version, and the pre-flight is what makes that true.** Prefer what
  // Rust reported, fall back to the constant Vite injected from `package.json`.
  // They cannot disagree: `ci-local.mjs` refuses to run at all unless
  // `package.json` and `Cargo.toml` carry the same string, and Rust's copy is
  // `CARGO_PKG_VERSION`. See `src/vite-env.d.ts`.
  //
  // ⚠ The fallback is not a nicety — without it the titlebar has a hole in it
  // in `vite dev` and in every Playwright screenshot, which are two of the
  // three places this application is ever looked at.
  const version = useBuild((state) => state.info)?.version ?? __APP_VERSION__;

  const onPointerDown = useCallback((event: React.MouseEvent<HTMLElement>) => {
    // ⛔ Left button only. Starting the OS move loop on a right-click swallows
    // the system menu that Windows and most Linux window managers put there.
    if (event.button !== 0) return;
    if (isInteractive(event.target)) return;

    if (event.detail === 2) {
      // ⚠ Before the drag, never after — see the module comment.
      event.preventDefault();
      void callBackend('window_toggle_maximize');
      return;
    }
    void callBackend('window_start_drag');
  }, []);

  return (
    <header
      onMouseDown={onPointerDown}
      data-testid="titlebar"
      // ⚠ The hint sits on the **bar**, not on the identity block inside it, so
      // every empty pixel of titlebar answers "what happens if I press here" —
      // which for a borderless window is the one thing a user cannot guess. A
      // control inside the bar carries its own and `closest` prefers it.
      data-hint={t('hints.titlebar')}
      className="ronin-drag-region flex h-[var(--titlebar-height)] shrink-0 items-center gap-[var(--space-3)] border-b border-[var(--color-border)] bg-[var(--color-surface)] ps-[var(--space-3)]"
    >
      {/* ⛔ **The application's identity, and the only place it appears.** It
          was in the footer until 2026-08-25, as an extruded wordmark with a
          hover gleam, beside a tagline, a build string and two controls. A
          window's name belongs on its titlebar — that is where every other
          desktop application puts it and where a user looks for it — and moving
          it here is what let the bottom of the window become a status strip
          instead of a second banner. */}
      <span className="ronin-identity" data-testid="app-identity">
        <Mark />
        {/* ⚠ **The `v` is not a translated string, deliberately.** It is the
            universal marker in front of a version number, like `Hz` in front of
            a sample rate — prose around it is translated, this is notation. A
            catalogue key for it would be seventeen copies of the letter `v` and
            a locale gate that had to be told to ignore them. */}
        <span className="ronin-app-name" data-testid="app-name">
          {`${t('app.name')} v${version}`}
        </span>
        {/* ⚠ **It shrinks and ellipses rather than pushing the bar wider.** The
            tagline is the one piece of prose in the chrome, it is longest in
            German, and the window's floor is 1280 px — so the failure it must
            not have is a horizontal scrollbar, which is exactly what the locale
            sweep looks for. */}
        <span className="ronin-tagline" data-testid="app-tagline">
          {t('app.tagline')}
        </span>
      </span>

      {/* ⛔ **The File menu, beside the identity rather than under it.** Ronin
          draws its own titlebar, so there is no OS menu bar to hang this on —
          and a producer looks for *File* at the top left of the window on every
          platform, which is exactly where this is. */}
      <FileMenu />

      {/* ⛔ `flex-1` and nothing else. This is the stretch that makes the bar
          meet the window's edge at every width — § F-35's "no fixed pixel width
          on anything that can be the last item in a row", applied to the gap
          rather than to an item. */}
      <span className="flex-1" aria-hidden="true" />

      <PanelButtons />

      <WindowControls />
    </header>
  );
}
