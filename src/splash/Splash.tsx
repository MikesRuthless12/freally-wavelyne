/**
 * ⛔⛔ **THE SPLASH: THE OWNER'S LOGO ANIMATION, CENTRED, AND NOTHING ELSE.**
 *
 * ▶ Owner, 2026-09-17: *"just play this gif here for like 3.5-4 seconds"*,
 * *"have it center screen"*, and *"nothing else around it, no form, no exit
 * button, nothing"*.
 *
 * ## ⛔ THIS REPLACED A HAND-AUTHORED ANIMATION, AND THE DELETION IS THE POINT
 *
 * What was here was a leap: a figure carried along `arc(u) = 51 − 17u −
 * 78·sin(πu)` and scaled by `0.1333 × 15^u`, sampled every 5 % into twenty-one
 * CSS keyframes, with a time remap of `t^1.3137` to put the apex at 59 %. ⚠ And
 * a **second implementation of the same two curves in Core Animation** for
 * macOS, with a test sampling both to prove they had not drifted.
 *
 * ▶ A GIF animates itself. All of that — both curve implementations, the
 * twenty-one keyframes, the sampling gate, the arc element that existed only so
 * the scale would not multiply with the translate — is **gone**, not ported.
 * That is the whole reason this is the better answer.
 *
 * ## ⚠ WHY THE WINDOW OUTLIVES THE COLD START, DELIBERATELY
 *
 * TASK-145's cold-start budget is **under three seconds** and this holds for
 * 3.9. ⛔ So on a warm machine the application is ready before the splash
 * finishes, and that is a choice rather than an oversight: the owner asked for
 * the logo to play, and a logo cut off half way is worse than a moment's wait.
 * ⚠ It is the one place in this product where something is slower than it has
 * to be, and it is written down here so nobody later reads it as a regression.
 */

import { useEffect, useRef, useState } from 'react';

import artwork from '../assets/splash/splash.gif';
import { callBackend } from '../lib/backend';

import { producerReduces } from './reduce';

/**
 * ⛔ **How long the logo plays — two whole loops.**
 *
 * ▶ The GIF is 39 frames totalling **1.95 s** and its Netscape block says loop
 * forever, so two passes is 3.9 s — inside the *"3.5-4 seconds"* asked for, and
 * a whole number of loops rather than a cut in the middle of one.
 *
 * ⚠ **Measured out of the file, not guessed.** If the artwork is ever replaced
 * with one of a different length this number is wrong, and the splash will
 * either cut early or hold on a still frame at the end.
 */
const PLAY_MS = 3900;

/** The fade on the way out. ⛔ Must match `--leave-duration` in `window.css`. */
const LEAVE_MS = 420;

/**
 * ⛔ **Reduced motion gets one still frame and a shorter wait** — the system's
 * `prefers-reduced-motion` or the producer's own *Reduce*, either one.
 *
 * ⚠ A looping animation is exactly what reduced motion is for, and it cannot
 * be paused from CSS — a GIF plays regardless. So the stylesheet swaps the
 * moving image for the still poster under either switch, and the hold shortens
 * to the length of a splash rather than the length of an animation nobody is
 * being shown.
 */
const STILL_MS = 900;

export function Splash() {
  const system =
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  // ⛔⛔ **The producer's own Reduce** (Settings ▸ Appearance, TASK-F01) —
  // `null` until the stored preferences have answered. This window never loads
  // them, so it played the looping logo at a producer who had asked the whole
  // application to stop moving (DoD review, 2026-10-09); `reduce.ts` reads the
  // one field without the preferences module.
  const [chosen, setChosen] = useState<boolean | null>(null);
  const reduced = system || chosen === true;
  const [leaving, setLeaving] = useState(false);
  // ⛔ **Nothing starts until the artwork has actually decoded.** The first
  // frame waits on this image — measured at about 1.5 s in a cold browser — and
  // timers started on mount were already that far into their countdown before
  // anything had appeared, so the window closed part-way through.
  const [playing, setPlaying] = useState(false);
  // ⚠ **And not until the choice is known**, or the logo would show moving
  // for as long as the read took and then turn into the still. The read is one
  // small file from disk and runs beside the decode, which is the slower.
  const ready = playing && chosen !== null;
  const done = useRef(false);
  const logo = useRef<HTMLImageElement>(null);

  useEffect(() => {
    let cancelled = false;
    void producerReduces().then((reduce) => {
      if (cancelled) return;
      // ⚠ On `<html>`, as `state/motion.ts` writes it in the application's
      // windows, so `window.css` answers it as it answers the system's query.
      if (reduce) document.documentElement.dataset.motion = 'reduce';
      setChosen(reduce);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const image = logo.current;
    if (image === null) return;
    let cancelled = false;
    const begin = () => {
      if (!cancelled) setPlaying(true);
    };
    // ⚠ `decode()` rather than `onLoad`: `load` fires when the bytes are in,
    // `decode` resolves when the pixels are ready to paint, which is the thing
    // the first frame is actually waiting for. Either way it must start — a
    // decode that rejects must not leave the splash frozen for ever, so the
    // failure path plays anyway and the logo simply appears when it can.
    //
    // ⚠ For an animated GIF `decode()` resolves on the FIRST frame, which is
    // what "ready to paint" means here; the rest arrive as it plays.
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
    if (!ready) return;
    const hold = reduced ? STILL_MS : PLAY_MS;
    const toLeave = setTimeout(() => {
      setLeaving(true);
    }, hold);
    const toClose = setTimeout(() => {
      // ⚠ Guarded: React runs effects twice in development, and asking the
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
  }, [ready, reduced]);

  return (
    // ⚠ The fade goes on this layer rather than on the image: the GIF is
    // playing, and an opacity animation on it would composite against its own
    // frames rather than against the desktop.
    <div
      className="wavelyne-splash-stage"
      data-leaving={leaving}
      data-playing={ready}
      data-reduced={reduced}
    >
      <img
        ref={logo}
        src={artwork}
        // ⛔ Decorative, in a window with no interface in it. There is nothing
        // here for a screen reader to announce — the application's own window is
        // what gets announced when it appears.
        alt=""
        draggable={false}
        className="wavelyne-splash-logo"
        data-testid="splash-figure"
      />
    </div>
  );
}
