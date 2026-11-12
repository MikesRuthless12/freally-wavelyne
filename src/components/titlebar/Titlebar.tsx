/**
 * The titlebar Wavelyne draws instead of the operating system's.
 *
 * `prd.md` § 8.2 lays out what lives here — mark, panel buttons, transport,
 * master meter, − □ ✕. This bar carries the menus, the wordmark, the
 * performance meter (TASK-638), the panel buttons and − □ ✕; ⚠ the transport
 * lives in `AppFrame` instead, over the arrangement it drives — see the note
 * there.
 *
 * ⛔ **THE DRAG REGION IS THE TITLEBAR MINUS THE INTERACTIVE CONTROLS.** This
 * is the classic bug in every custom titlebar ever written: the drag handler
 * goes on the bar, the buttons are inside the bar, and the OS move loop starts
 * on `mousedown` — so the click never completes and the close button does
 * nothing. It is not subtle once you see it and it is invisible until you try
 * to press something.
 *
 * ⚠ **Double-click maximises**, and `startWindowDrag` checks it before the
 * drag starts — the one rule a detached panel's bar does not share.
 */

import { useTranslation } from 'react-i18next';

import { useBuild } from '../../state/build';

import { MenuBar } from '../menus/MenuBar';

import { PanelButtons } from './PanelButtons';
import { PerfMeter } from './PerfMeter';
import { SpinningWordmark } from './SpinningWordmark';
import { WindowControls } from './WindowControls';
import { startWindowDrag } from './windowDrag';

const onTitlebarMouseDown = (event: React.MouseEvent<HTMLElement>): void => {
  startWindowDrag(event, { maximiseOnDouble: true });
};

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

  return (
    <header
      onMouseDown={onTitlebarMouseDown}
      data-testid="titlebar"
      // ⚠ The hint sits on the **bar**, not on the identity block inside it, so
      // every empty pixel of titlebar answers "what happens if I press here" —
      // which for a borderless window is the one thing a user cannot guess. A
      // control inside the bar carries its own and `closest` prefers it.
      data-hint={t('hints.titlebar')}
      // ⛔ **The bar stands on the ground** (the Freally UI kit, owner,
      // 2026-10-06: *"just like Flipcopy"*): the regions below are the raised
      // chassis, and the chrome round them is the room. ⚠ The kit's wordmark is
      // drawn for the ground too — its extrusion falls away into it.
      className="wavelyne-drag-region flex h-[var(--titlebar-height)] shrink-0 items-center gap-[var(--space-3)] border-b border-[var(--chassis-edge)] bg-[var(--color-bg)] ps-[var(--space-3)]"
    >
      {/* ⛔⛔ **THE MENUS ARE HARD LEFT AND THE IDENTITY IS THE CENTRE.**
          ▶ Owner, 2026-09-16: *"remove the tag line and the 'Freally Wavelyne
          v0.5.5' from the left side and move the menus all the way to the left
          and just have the version number with the title spinning"*.

          ⚠ **The name is not gone, it moved.** It is the turning wordmark in
          the centre, which is why the left-hand copy became a second statement
          of the same fact rather than the identity. The tagline went with it:
          it was the one piece of prose in the chrome and the thing the locale
          sweep had to keep out of a horizontal scrollbar at 1280px in German.

          ⛔ **`app-identity` now names the CENTRE group**, because that is where
          the identity is. `scripts/live-to-do.mjs:177` frames its window figure
          on that selector and would otherwise silently shoot an empty strip. */}
      <MenuBar />

      {/* ⚠ The two spacers are what the performance meter measures: while
          either still has width, nothing in the bar is squeezed (TASK-638). */}
      <span className="flex-1" aria-hidden="true" data-titlebar-spacer />

      <span className="wavelyne-identity" data-testid="app-identity">
        <SpinningWordmark version={version} />
      </span>

      <span className="flex-1" aria-hidden="true" data-titlebar-spacer />

      {/* ⛔⛔ **THE PERFORMANCE METER** — TASK-638 (the owner, 2026-11-12: *"to
          the left of the toggles"*). Between the right-hand spacer and the
          panel row, on the bar's ground; only its ▾ leaves the drag region. */}
      <PerfMeter />

      <PanelButtons />

      <WindowControls />
    </header>
  );
}
