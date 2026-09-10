/**
 * − □/❐ ✕ — the window controls Wavelyne draws for itself.
 *
 * ⚠ **Order and side follow the operating system, not the locale.** Minimise,
 * maximise, close, on the trailing edge, on all three platforms: Windows and
 * Linux put them there natively, and on macOS the native traffic lights are
 * gone entirely (`decorations: false`), so there is nothing on the left to
 * collide with.
 *
 * ⚠ **"Trailing", not "right".** In an RTL locale the whole titlebar mirrors,
 * which is what the operating system's own chrome does in RTL too — so the
 * controls land on the left there, deliberately, and the glyph shapes are
 * direction-neutral.
 *
 * ⛔ The glyphs are drawn here rather than taken from lucide. These are three
 * rectangles and two lines at 10 px; an icon set drawn for 24 px renders them
 * fuzzy and off-centre, and every desktop application in the world draws its
 * own for exactly that reason.
 */

import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend, hasBackend } from '../../lib/backend';

/** The stroke every control glyph shares, so they read as one set. */
const GLYPH = {
  width: 10,
  height: 10,
  viewBox: '0 0 10 10',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1,
  'aria-hidden': true,
} as const;

function MinimiseGlyph() {
  return (
    <svg {...GLYPH}>
      <line x1="0.5" y1="5" x2="9.5" y2="5" />
    </svg>
  );
}

function MaximiseGlyph() {
  return (
    <svg {...GLYPH}>
      <rect x="0.5" y="0.5" width="9" height="9" />
    </svg>
  );
}

/** ❐ — two overlapped rectangles, the shape every desktop uses for "restore". */
function RestoreGlyph() {
  return (
    <svg {...GLYPH}>
      <rect x="0.5" y="2.5" width="7" height="7" />
      <polyline points="2.5,2.5 2.5,0.5 9.5,0.5 9.5,7.5 7.5,7.5" />
    </svg>
  );
}

function CloseGlyph() {
  return (
    <svg {...GLYPH}>
      <line x1="0.7" y1="0.7" x2="9.3" y2="9.3" />
      <line x1="9.3" y1="0.7" x2="0.7" y2="9.3" />
    </svg>
  );
}

/**
 * Tracks whether the window is maximised.
 *
 * ⚠ Asked on mount and again on every `resize`, rather than polled. Maximising,
 * restoring, aero-snapping and dragging to the top of the screen all resize the
 * window, so the DOM event is a complete signal — and it costs one IPC call per
 * resize instead of one every animation frame forever.
 *
 * ⚠ Outside Tauri it stays `false`, which is honest: a browser tab is not
 * maximised, and the button correctly offers to maximise.
 */
function useMaximized(): [boolean, (next: boolean) => void] {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!hasBackend()) return;
    let cancelled = false;
    let settle: ReturnType<typeof setTimeout> | undefined;
    const ask = () => {
      void callBackend<boolean>('window_is_maximized').then((value) => {
        if (!cancelled && value !== undefined) setMaximized(value);
      });
    };
    // ⛔ **Trailing, not per event.** `resize` fires once per frame for the whole
    // of a window drag, and this was asking Rust across the IPC channel about a
    // flag that can only change when the gesture ends — sixty round trips a
    // second, all but the last of them answering the same thing.
    const onResize = () => {
      clearTimeout(settle);
      settle = setTimeout(ask, 150);
    };
    ask();
    window.addEventListener('resize', onResize);
    return () => {
      cancelled = true;
      clearTimeout(settle);
      window.removeEventListener('resize', onResize);
    };
  }, []);

  return [maximized, setMaximized];
}

/** One control button. */
function ControlButton({
  onClick,
  label,
  hint,
  testId,
  danger = false,
  children,
}: {
  onClick: () => void;
  /** The short name, for the accessibility tree. "Close". */
  label: string;
  /**
   * The sentence, for the status bar and the tooltip. "Close the window and
   * quit Freally Wavelyne."
   *
   * ⚠ **Two strings, not one, and they are not redundant.** `aria-label` is
   * the control's *identity* and a screen reader says it on every focus move,
   * so it has to stay short. The hint is its *description* and is read once,
   * on demand — which is where the room for a sentence is. Collapsing them
   * either makes the status bar useless or makes a screen reader recite a
   * paragraph three times while a user tabs across the corner of the window.
   */
  hint: string;
  testId: string;
  danger?: boolean;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={label}
      // ⚠ The tooltip carries the **sentence**, so a mouse user who waits for
      // one gets the same text the status bar showed them instantly, and a
      // screen reader gets it as the control's description.
      title={hint}
      data-hint={hint}
      data-testid={testId}
      // ⚠ The close button's variant is a data attribute rather than a second
      // class, and that is not a style preference: `classes.defined.test.ts`
      // reads double-quoted `className` literals, so a class assembled in a
      // template string is invisible to it — it would report the class as
      // declared-but-unused and the gate would be turned off to shut it up.
      data-danger={danger}
      className="wavelyne-window-button"
    >
      {children}
    </button>
  );
}

export function WindowControls() {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useMaximized();

  const minimise = useCallback(() => {
    void callBackend('window_minimize');
  }, []);

  const toggleMaximise = useCallback(() => {
    void callBackend<boolean>('window_toggle_maximize').then((next) => {
      // ⚠ The command answers with the state it reached. Guessing `!maximized`
      // here would be a second opinion about a fact the window already knows,
      // and it goes wrong the first time the OS refuses (a fixed-size window, a
      // tiling window manager that maximises everything).
      if (next !== undefined) setMaximized(next);
    });
  }, [setMaximized]);

  const close = useCallback(() => {
    void callBackend('window_close');
  }, []);

  return (
    <div className="flex items-center" data-testid="window-controls">
      <ControlButton
        onClick={minimise}
        label={t('window.minimize')}
        hint={t('hints.windowMinimize')}
        testId="window-minimize"
      >
        <MinimiseGlyph />
      </ControlButton>
      {/* ⚠ The hint follows the state, exactly as the label and the glyph do.
          A button whose picture says "restore" while the strip below says
          "make the window fill the screen" is worse than no strip. */}
      <ControlButton
        onClick={toggleMaximise}
        label={maximized ? t('window.restore') : t('window.maximize')}
        hint={maximized ? t('hints.windowRestore') : t('hints.windowMaximize')}
        testId="window-maximize"
      >
        {maximized ? <RestoreGlyph /> : <MaximiseGlyph />}
      </ControlButton>
      <ControlButton
        onClick={close}
        label={t('window.close')}
        hint={t('hints.windowClose')}
        testId="window-close"
        danger
      >
        <CloseGlyph />
      </ControlButton>
    </div>
  );
}
