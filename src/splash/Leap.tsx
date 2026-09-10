/**
 * The jump — § F-21, as amended by the owner on 2026-08-25.
 *
 * ⛔ **This is a whole separate window and a whole separate bundle.** It imports
 * the artwork, the stylesheet beside it, and nothing else — no i18next, no
 * design tokens, no application. It is the first thing decoded on a cold start
 * and every kilobyte here is a kilobyte before the first frame.
 *
 * ⛔ **It cannot be skipped.** No key listener, no click handler, no button.
 * The window is not focusable and takes no input; it plays and it closes.
 * Whether it plays at all is decided in Rust before this page is ever created.
 *
 * ⚠ **Rust owns the deadline, not this page.** `splash_finished` is called from
 * here when the animation ends, but `main.rs` also force-closes the window on a
 * timer — because a JavaScript error in this file would otherwise leave the
 * application's own window hidden for ever, with no way to reach it.
 */

import { useEffect, useRef, useState } from 'react';

import artwork1x from '../assets/splash/splash-1x.png';
import artwork2x from '../assets/splash/splash-2x.png';
import { callBackend } from '../lib/backend';

/**
 * How long the whole jump takes, in milliseconds — **the hold plus the leap.**
 *
 * ⛔ **It must equal `--leap-hold` + `--leap-duration` in `window.css`.** The
 * stylesheet drives the animation and this drives the hand-off; if they
 * disagree the window either closes mid-jump or sits on its last frame.
 * `splash.window.test.ts` reads all three numbers and fails the build when they
 * drift.
 *
 * ⚠ **It grew by the hold on 2026-08-25 and that is the whole change here.**
 * The figure now stands still for 320 ms before it leaps — owner's call, see
 * `--leap-hold` in `window.css` for what it fixed — and a hand-off still armed
 * for 2200 ms would have closed the window 320 ms into the descent.
 */
const LEAP_MS = 2520;

/** The fade on the way out. ⛔ Must match `--leave-duration`. */
const LEAVE_MS = 420;

/** Reduced motion holds a still frame instead of jumping. */
const STILL_MS = 900;

export function Leap() {
  const reduced =
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  const [leaving, setLeaving] = useState(false);
  // ⛔ **Nothing starts until the artwork has actually decoded.** A CSS
  // animation does not begin until the document produces its first frame, and
  // the first frame waits on this image — measured at about 1.5 s in a cold
  // browser. The timers below started on mount instead, so they were already a
  // second and a half into their countdown before the Wavelyne had moved: the
  // window closed part-way through the jump, every time, and it looked like the
  // animation was stuttering rather than being cut off.
  const [playing, setPlaying] = useState(false);
  const done = useRef(false);
  const figure = useRef<HTMLImageElement>(null);

  useEffect(() => {
    const image = figure.current;
    if (image === null) return;
    let cancelled = false;
    const begin = () => {
      if (!cancelled) setPlaying(true);
    };
    // ⚠ `decode()` rather than `onLoad`: `load` fires when the bytes are in,
    // `decode` resolves when the pixels are ready to paint, which is the thing
    // the first frame is actually waiting for. Either way it must start — a
    // decode that rejects must not leave the splash frozen for ever, so the
    // failure path plays anyway and the figure simply appears when it can.
    if (image.complete) {
      image.decode().then(begin, begin);
    } else {
      image.addEventListener('load', () => void image.decode().then(begin, begin), { once: true });
      image.addEventListener('error', begin, { once: true });
    }
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!playing) return;
    const hold = reduced ? STILL_MS : LEAP_MS;
    const toLeave = setTimeout(() => {
      setLeaving(true);
    }, hold);
    const toClose = setTimeout(() => {
      // ⚠ Guarded: React 18 runs effects twice in development, and asking the
      // backend to close a window that is already closing is an error in the
      // log for no reason.
      if (done.current) return;
      done.current = true;
      void callBackend('splash_finished');
    }, hold + LEAVE_MS);

    return () => {
      clearTimeout(toLeave);
      clearTimeout(toClose);
    };
  }, [playing, reduced]);

  return (
    // ⚠ The fade goes on this layer, not on the figure: a second animation on
    // the figure would replace the jump's and snap it out of its final pose.
    <div
      className="wavelyne-leap-stage"
      data-leaving={leaving}
      data-playing={playing}
      data-reduced={reduced}
    >
      {/* ⚠ The arc and the scale are on separate elements on purpose — see
          `window.css`. One element multiplied them together and the figure
          wobbled its way down. */}
      <div className="wavelyne-leap-arc">
        <img
          ref={figure}
          src={artwork1x}
          srcSet={`${artwork1x} 1x, ${artwork2x} 2x`}
          // ⛔ Decorative, in a window with no interface in it. There is nothing
          // here for a screen reader to announce — the application's own window is
          // what gets announced when it appears.
          alt=""
          draggable={false}
          className="wavelyne-leap"
          data-testid="splash-figure"
          data-reduced={reduced}
          data-playing={playing}
        />
      </div>
    </div>
  );
}
