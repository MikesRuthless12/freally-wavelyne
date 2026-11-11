/**
 * ⛔⛔ **THE COMMAND KEY AND THE TOGGLE KEY — FREALLY FLIPCOPY'S, EXACTLY**
 * (owner, 2026-10-06: *"all my apps will have the same exact blender based
 * controls"*). Ported from Flipcopy's `src/components/button/HardButton.tsx`.
 *
 * ▶ Wavelyne differences, each marked where it is:
 *
 * - reduced motion is `reducedMotion()` (the producer's *Reduce* or the OS's,
 *   as Flipcopy's `useMotion` answers it), read **at the press** rather than
 *   subscribed — the look is CSS (`data-held` and the reduced-motion `scale`),
 *   so only the frames a press plays need the answer, and a subscription per
 *   key was a hundred listeners and a hundred re-renders whenever the setting
 *   flipped;
 * - **every command key is one width** (owner, 2026-10-06: *"all button widths
 *   are wide enough to carry all translations and … all the same width for
 *   every single button"*) — `--hard-key-w` in `controls.css`, which
 *   `e2e/hardware-keys.spec.ts` holds wide enough for every key's label in all
 *   eighteen languages;
 * - a press is let go when the key or the window loses focus (`release`);
 * - a test id is the caller's own `data-testid`, as on any other button.
 */

import {
  useEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type ReactNode,
  type Ref,
} from 'react';

import { reducedMotion } from '../../state/motion';

import {
  art,
  BUTTON,
  FRAME_MS,
  PRESS_DOWN,
  PRESS_UP,
  TOGGLE,
  frameRow,
  rowPosition,
  toggleFrame,
} from './art';

type Props = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'className'> & {
  children: ReactNode;
  /** The one action a place is for (agree, recover my work): its label in the accent. */
  primary?: boolean;
  ref?: Ref<HTMLButtonElement>;
};

/** The press, played: the frame to show now. */
function usePress() {
  const [frame, setFrame] = useState('rest');
  /** Held down — what reduced motion shows, as the cap down with no bloom. */
  const [held, setHeld] = useState(false);
  const timers = useRef<number[]>([]);
  const hover = useRef(false);
  const down = useRef(false);

  const clear = () => {
    for (const t of timers.current) window.clearTimeout(t);
    timers.current = [];
  };
  useEffect(() => clear, []);

  const play = (frames: readonly string[], then: () => string) => {
    clear();
    frames.forEach((name, i) => {
      timers.current.push(window.setTimeout(() => setFrame(name), i * FRAME_MS));
    });
    timers.current.push(window.setTimeout(() => setFrame(then()), frames.length * FRAME_MS));
  };

  const up = () => {
    down.current = false;
    setHeld(false);
    if (reducedMotion()) setFrame(hover.current ? 'hover' : 'rest');
    else play(PRESS_UP, () => (hover.current ? 'hover' : 'rest'));
  };

  /**
   * ⛔ **Lets go of a press whose key-up or pointer-up will never come here.**
   *
   * ▶ Enter fires a button's click on key-DOWN, so a click that moves focus —
   * the crash notice's *Open folder* hands it to Explorer, a dialog focuses its
   * first control — sends the key-up somewhere else, and the key stayed drawn
   * pressed until a pointer happened to cross it (DoD review, 2026-10-09). The
   * key losing focus, or the window losing it, is the end of the press.
   */
  const release = () => {
    if (down.current) up();
  };

  // ⚠ The window's blur, only while held: a listener per key for the life of
  // the page is a hundred listeners for a moment that is one key's. ⚠ Through
  // a ref, so the listener always lets go with this render's `up`.
  const releasing = useRef(release);
  releasing.current = release;
  useEffect(() => {
    if (!held) return;
    const onWindowBlur = () => {
      releasing.current();
    };
    window.addEventListener('blur', onWindowBlur);
    return () => {
      window.removeEventListener('blur', onWindowBlur);
    };
  }, [held]);

  /**
   * ⛔ **A key disabled mid-hover or mid-press goes back to rest** (TASK-430A):
   * its timers stopped, the cap up, nothing held.
   */
  const reset = () => {
    clear();
    hover.current = false;
    down.current = false;
    setHeld(false);
    setFrame('rest');
  };

  return {
    frame,
    held,
    reset,
    down: () => {
      down.current = true;
      setHeld(true);
      // ⚠ reduced motion keeps the press — the cap down — without the bloom
      if (!reducedMotion()) play(PRESS_DOWN, () => PRESS_DOWN[PRESS_DOWN.length - 1] ?? 'rest');
    },
    up,
    release,
    enter: () => {
      hover.current = true;
      setFrame((was) => (was === 'rest' ? 'hover' : was));
    },
    leave: () => {
      hover.current = false;
      // ⛔ pressed, slid off and let go elsewhere: the key comes back up
      if (down.current) up();
      else setFrame((was) => (was === 'hover' ? 'rest' : was));
    },
  };
}

/**
 * **A command key**: a real `<button>` — its focus, its keys, its name — drawn
 * with the playbook's rendered key behind its label. Hover lifts the cap's
 * sheen; a press plays the cap down and back with a ring of light blooming
 * round it; ⚠ reduced motion keeps the press (the cap down) without the bloom.
 *
 * ⚠ **Three slices, so the key's rounded ends keep the render's proportions**
 * (`hardware.json`'s `slice`): the ends are drawn at the key's height and the
 * middle stretches to the one width every key shares.
 */
export function HardButton({ children, primary, ...rest }: Props) {
  const press = usePress();
  const disabled = rest.disabled === true;
  // ⛔ Disabled while hovered or held: back to rest, at once (TASK-430A).
  const resetting = useRef(press.reset);
  resetting.current = press.reset;
  useEffect(() => {
    if (disabled) resetting.current();
  }, [disabled]);
  // ⛔ A disabled key is drawn at rest whatever its press state says.
  const shown = disabled ? 'rest' : press.frame;
  const row = rowPosition(frameRow(shown));
  const image = art(BUTTON.atlas);
  return (
    <button
      type="button"
      // ⚠ A caller's `data-testid`, `style` and every other attribute arrive
      // here; only the handlers below are wrapped, and each still calls theirs.
      {...rest}
      // ⚠ One literal class and no caller's: every key is the same key, and a
      // place that needs to arrange keys styles its own container.
      className="wavelyne-hard-button"
      data-primary={primary === true ? true : undefined}
      data-frame={shown}
      data-held={disabled ? false : press.held}
      // ⛔⛔ **DISABLED MEANS DISABLED** (owner, 2026-11-04: *"when a button is
      // disabled, you should not be able to click it whatsoever"*). Chromium
      // and WebView2 hand a disabled button its pointer events (only `click`
      // is withheld), so every handler here asks first: no lift, no press, no
      // bloom, and none of the caller's handlers reached.
      onPointerEnter={(e) => {
        if (disabled) return;
        press.enter();
        rest.onPointerEnter?.(e);
      }}
      onPointerLeave={(e) => {
        if (disabled) return;
        press.leave();
        rest.onPointerLeave?.(e);
      }}
      onPointerDown={(e) => {
        if (disabled) return;
        if (e.button === 0) press.down();
        rest.onPointerDown?.(e);
      }}
      onPointerUp={(e) => {
        if (disabled) return;
        press.up();
        rest.onPointerUp?.(e);
      }}
      onPointerCancel={(e) => {
        if (disabled) return;
        press.up();
        rest.onPointerCancel?.(e);
      }}
      onClick={(e) => {
        if (disabled) return;
        rest.onClick?.(e);
      }}
      onKeyDown={(e) => {
        if (disabled) return;
        if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) press.down();
        rest.onKeyDown?.(e);
      }}
      onKeyUp={(e) => {
        if (disabled) return;
        if (e.key === 'Enter' || e.key === ' ') press.up();
        rest.onKeyUp?.(e);
      }}
      onBlur={(e) => {
        // ⛔ Focus gone mid-press: its key-up goes elsewhere — see `release`.
        press.release();
        rest.onBlur?.(e);
      }}
    >
      <span className="wavelyne-hard-button-face" aria-hidden="true">
        <span
          className="wavelyne-hard-button-end"
          style={{ backgroundImage: image, backgroundPosition: `0 ${row}` }}
        />
        <span
          className="wavelyne-hard-button-middle"
          style={{ backgroundImage: image, backgroundPosition: `50% ${row}` }}
        />
        <span
          className="wavelyne-hard-button-end"
          style={{ backgroundImage: image, backgroundPosition: `100% ${row}` }}
        />
      </span>
      <span className="wavelyne-hard-button-label">{children}</span>
    </button>
  );
}

/**
 * **A toggle key** (M, S, R, I): the playbook's square key with an LED window
 * — off, on, and each pressed — a real `<button aria-pressed>`.
 */
export function HardToggle({
  on,
  label,
  children,
  ...rest
}: Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'className'> & {
  on: boolean;
  label: string;
  /**
   * The legend on the key — a letter or a glyph. ⚠ Optional: a power key's LED
   * is its whole face (the device card, the group bar, the shell).
   */
  children?: ReactNode;
}) {
  const [pressed, setPressed] = useState(false);
  const disabled = rest.disabled === true;
  // ⛔ A disabled toggle is drawn unpressed, whatever a press began (TASK-430A).
  const frame = toggleFrame(on, pressed && !disabled);
  return (
    <button
      type="button"
      // ⚠ A caller's `data-testid` and every other attribute arrive here.
      {...rest}
      className="wavelyne-hard-toggle"
      aria-pressed={on}
      aria-label={label}
      data-frame={frame}
      style={{
        backgroundImage: art(TOGGLE.atlas),
        backgroundPosition: `${(frame * 100) / (TOGGLE.cols - 1)}% 0%`,
      }}
      // ⛔⛔ DISABLED MEANS DISABLED — see `HardButton`: a disabled button
      // still receives pointer events in Chromium, so each handler asks first.
      onPointerDown={(e) => {
        if (disabled) return;
        setPressed(true);
        rest.onPointerDown?.(e);
      }}
      onPointerUp={(e) => {
        if (disabled) return;
        setPressed(false);
        rest.onPointerUp?.(e);
      }}
      onPointerLeave={(e) => {
        setPressed(false);
        if (disabled) return;
        rest.onPointerLeave?.(e);
      }}
      onClick={(e) => {
        if (disabled) return;
        rest.onClick?.(e);
      }}
    >
      <span className="wavelyne-hard-toggle-label">{children}</span>
    </button>
  );
}
