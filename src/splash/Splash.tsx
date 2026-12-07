/**
 * ⛔⛔ **THE FREALLY INTRO: THE WEBSITE'S SCANNER OVER THE ICON, TWICE, SILENT, FIRST RUN ONLY**
 * (the owner, 2026-12-04, for every Freally desktop app: *"the same thing as the website does on
 * the freallyproducts.com main page with the logo …, where that scanner type of bar goes down
 * it"*; *"2 times … 2 seconds for each one, that would be 4 seconds"*; *"no music, nothing
 * else"*; *"it can just be literally a first run splash screen and literally never show
 * again"*). The intro kit draws it (`../intro-kit/scan/`, synced from Freally Bugs, never edited
 * here): the app's icon, still, at 470 px, and the band sweeping down over it twice. Then the
 * window fades and the application opens.
 *
 * ▶ **Its length is the kit's** (`scanLength`: `SCAN_MS`, 4 s, or `STILL_MS` under Reduce, then
 * `LEAVE_MS`), never a number of Wavelyne's own; `main.rs`' `SPLASH_MS` is the same sum and
 * `splash.window.test.ts` holds the two together. Until 2026-12-04 the icon held for the old
 * intro's 8,409 ms.
 *
 * ▶ **First run only is Rust's decision** (`open_splash` opens this window only while the
 * `splashSeen` record is absent): this page never asks.
 *
 * ▶ The window is transparent and has nothing else in it, as it always had (*"nothing else around
 * it, no form, no exit button, nothing"*, 2026-09-17).
 *
 * ⚠ **Nothing starts until the producer's Reduce is known**: under it (or the system's), the band
 * does not sweep and the stage does not fade (`html[data-motion='reduce']`, which the kit's
 * stylesheet reads too).
 */

import { useEffect, useRef, useState } from 'react';

import logo from '../assets/splash/logo.png';
import { LEAVE_MS, mountScan, scanLength } from '../intro-kit/scan/scan.js';
import '../intro-kit/scan/scan.css';
import { callBackend } from '../lib/backend';

import { producerReduces } from './reduce';

export function Splash() {
  const system =
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  const [chosen, setChosen] = useState<boolean | null>(null);
  const reduced = system || chosen === true;
  const [leaving, setLeaving] = useState(false);
  const [playing, setPlaying] = useState(false);
  const stage = useRef<HTMLDivElement>(null);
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
    const root = stage.current;
    // ⛔ Mounted once the Reduce is known, so a band that must stay still never starts.
    // Decorative, in a window with no interface in it: the application's own window is what
    // gets announced when it appears.
    const scan = root === null ? null : mountScan(root, { logo });
    let cancelled = false;
    setPlaying(true);
    const hold = setTimeout(
      () => {
        if (cancelled) return;
        setLeaving(true);
        setTimeout(() => {
          if (done.current) return;
          done.current = true;
          void callBackend('splash_finished');
        }, LEAVE_MS);
      },
      scanLength({ reducedMotion: reduced }),
    );
    return () => {
      cancelled = true;
      clearTimeout(hold);
      scan?.remove();
    };
  }, [chosen, reduced]);

  return (
    <div
      ref={stage}
      className="wavelyne-splash-stage"
      data-leaving={leaving}
      data-playing={playing}
      data-reduced={reduced}
      data-testid="splash-figure"
    />
  );
}
