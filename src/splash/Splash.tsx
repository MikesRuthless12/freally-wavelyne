/**
 * ⛔⛔ **THE INTRO: THE ICON ALONE** (the owner, 2026-11-30: *"i just want the icon for the intro of
 * the app, and i want it the same size as the intro picture/blender render is even now, just remove
 * everything accept for the image"*). The scene and its beat are gone: the beat was made from
 * purchased sample packs and the hands played the notes of a purchased melody loop, and a sample
 * pack's licence never allows its sounds inside an app (the global rule *No purchased sample,
 * ever*). The icon shows still and silent, at the size the scene drew it (`window.css`'
 * `.wavelyne-splash-icon`), then fades. A new intro comes later, made only from Wavelyne's own
 * instruments.
 *
 * ⛔ **It stays as long as the old intro played** (the owner, 2026-12-01: *"stay there … as long as
 * the intro was before … and then go to the app"*): the intro-kit's `HOLD_MS.wavelyne`, 8,409 ms,
 * never a number of Wavelyne's own. Under Reduce, the kit's short still (`STILL_MS`).
 *
 * ▶ The window is transparent and has nothing else in it, as it always had (*"nothing else around
 * it, no form, no exit button, nothing"*, 2026-09-17).
 *
 * ⚠ **Nothing starts until the producer's Reduce is known**: under it (or the system's), the stage
 * does not fade (`html[data-motion='reduce']`).
 */

import { useEffect, useRef, useState } from 'react';

import face from '../assets/splash/intro-face.png';
import { HOLD_MS, STILL_MS } from '../intro-kit/core/intro.js';
import { callBackend } from '../lib/backend';

import { producerReduces } from './reduce';

/**
 * ⛔ **Rust's watchdog**: `SPLASH_MS` in `main.rs` is this plus `LEAVE_MS`, the longest the window
 * waits for the page to say it is done. `splash.window.test.ts` holds it to the stylesheet and Rust.
 */
const PLAY_MS = HOLD_MS.wavelyne;

/** The fade on the way out. ⛔ Must match `--leave-duration` in `window.css`. */
const LEAVE_MS = 420;

export function Splash() {
  const system =
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  // ⛔⛔ The producer's own Reduce (Settings ▸ Appearance), read without the preferences module.
  const [chosen, setChosen] = useState<boolean | null>(null);
  const reduced = system || chosen === true;
  const [leaving, setLeaving] = useState(false);
  const [playing, setPlaying] = useState(false);
  const done = useRef(false);

  useEffect(() => {
    let cancelled = false;
    void producerReduces().then((reduce) => {
      if (cancelled) return;
      if (reduce) document.documentElement.dataset.motion = 'reduce';
      setChosen(reduce);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (chosen === null) return;
    // ⛔ The kit's hold; under Reduce, its still.
    const stay = reduced ? STILL_MS : PLAY_MS;
    let cancelled = false;
    setPlaying(true);
    const hold = setTimeout(() => {
      if (cancelled) return;
      setLeaving(true);
      setTimeout(() => {
        // ⚠ Guarded: React runs effects twice in development.
        if (done.current) return;
        done.current = true;
        void callBackend('splash_finished');
      }, LEAVE_MS);
    }, stay);
    return () => {
      cancelled = true;
      clearTimeout(hold);
    };
  }, [chosen, reduced]);

  return (
    // ⚠ The fade goes on the stage.
    <div
      className="wavelyne-splash-stage"
      data-leaving={leaving}
      data-playing={playing}
      data-reduced={reduced}
    >
      {/* ⛔ Decorative, in a window with no interface in it: the application's own window is
          what gets announced when it appears. */}
      <img
        src={face}
        alt=""
        draggable={false}
        className="wavelyne-splash-icon"
        data-testid="splash-figure"
      />
    </div>
  );
}
