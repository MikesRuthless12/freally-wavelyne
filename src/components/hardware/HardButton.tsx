/**
 * ⛔⛔ **THE COMMAND KEY AND THE TOGGLE KEY — FREALLY FLIPCOPY'S, EXACTLY**
 * (owner, 2026-10-06: *"all my apps will have the same exact blender based
 * controls"*). Ported from Flipcopy's `src/components/button/HardButton.tsx`.
 *
 * ▶ Wavelyne differences, each marked where it is: reduced motion is read
 * from the OS (`useReducedMotion`), and **every command key is one width**
 * (owner, 2026-10-06: *"all button widths are wide enough to carry all
 * translations and … all the same width for every single button"*) —
 * `--hard-key-w` in `controls.css`, which `e2e/hardware-keys.spec.ts` holds
 * wide enough for every key's label in all eighteen languages.
 */

import {
  useEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type ReactNode,
  type Ref,
} from 'react';

import { useReducedMotion } from '../motion/useCut';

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
  testId?: string;
  /** The one action a place is for (agree, recover my work): its label in the accent. */
  primary?: boolean;
  ref?: Ref<HTMLButtonElement>;
};

/** The press, played: the frame to show now. */
function usePress(reduced: boolean) {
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
    if (reduced) setFrame(hover.current ? 'hover' : 'rest');
    else play(PRESS_UP, () => (hover.current ? 'hover' : 'rest'));
  };

  return {
    frame,
    held,
    down: () => {
      down.current = true;
      setHeld(true);
      // ⚠ reduced motion keeps the press — the cap down — without the bloom
      if (!reduced) play(PRESS_DOWN, () => PRESS_DOWN[PRESS_DOWN.length - 1] ?? 'rest');
    },
    up,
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
export function HardButton({ children, testId, style, primary, ...rest }: Props) {
  const reduced = useReducedMotion();
  const press = usePress(reduced);
  const row = rowPosition(frameRow(press.frame));
  const image = art(BUTTON.atlas);
  return (
    <button
      type="button"
      {...rest}
      // ⚠ One literal class and no caller's: every key is the same key, and a
      // place that needs to arrange keys styles its own container.
      className="wavelyne-hard-button"
      // ⚠ only when given: a caller's own `data-testid` arrives in `rest`
      {...(testId === undefined ? {} : { 'data-testid': testId })}
      data-primary={primary === true ? true : undefined}
      data-frame={press.frame}
      data-held={press.held}
      style={style}
      onPointerEnter={(e) => {
        press.enter();
        rest.onPointerEnter?.(e);
      }}
      onPointerLeave={(e) => {
        press.leave();
        rest.onPointerLeave?.(e);
      }}
      onPointerDown={(e) => {
        if (e.button === 0) press.down();
        rest.onPointerDown?.(e);
      }}
      onPointerUp={(e) => {
        press.up();
        rest.onPointerUp?.(e);
      }}
      onPointerCancel={(e) => {
        press.up();
        rest.onPointerCancel?.(e);
      }}
      onKeyDown={(e) => {
        if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) press.down();
        rest.onKeyDown?.(e);
      }}
      onKeyUp={(e) => {
        if (e.key === 'Enter' || e.key === ' ') press.up();
        rest.onKeyUp?.(e);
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
  testId,
  ...rest
}: Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'className'> & {
  on: boolean;
  label: string;
  children: ReactNode;
  testId?: string;
}) {
  const [pressed, setPressed] = useState(false);
  const frame = toggleFrame(on, pressed);
  return (
    <button
      type="button"
      {...rest}
      className="wavelyne-hard-toggle"
      aria-pressed={on}
      aria-label={label}
      {...(testId === undefined ? {} : { 'data-testid': testId })}
      data-frame={frame}
      style={{
        backgroundImage: art(TOGGLE.atlas),
        backgroundPosition: `${(frame * 100) / (TOGGLE.cols - 1)}% 0%`,
      }}
      onPointerDown={(e) => {
        setPressed(true);
        rest.onPointerDown?.(e);
      }}
      onPointerUp={(e) => {
        setPressed(false);
        rest.onPointerUp?.(e);
      }}
      onPointerLeave={(e) => {
        setPressed(false);
        rest.onPointerLeave?.(e);
      }}
    >
      <span className="wavelyne-hard-toggle-label">{children}</span>
    </button>
  );
}
