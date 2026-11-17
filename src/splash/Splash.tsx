/**
 * ⛔⛔ **THE INTRO: THE HANDS PLAY** (the owner, 2026-11-17: *"for "Freally Wavelyne" using this
 * image instead for it's icon and the hands actually playing the music"*; *"like the hands
 * starting where they are on the exact icon, then starting to play some chords, that it actually
 * plays a trap beat dark chord and melody, and then the hands go back to the original position of
 * the icon"*; *"and you can hear the trap beat with real instruments from my library … like a
 * piano … and a violin in the background"*; *"you can make the intro longer if you need to, no
 * longer than 12 seconds though for like a 4 bar loop"*).
 *
 * ▶ The window is transparent and has nothing else in it, as it always had (*"nothing else around
 * it, no form, no exit button, nothing"*, 2026-09-17). In it, the fleet's intro engine
 * (`src/intro-kit`, synced from `Freally Bugs/intro-kit`, never edited here) plays Wavelyne's
 * scene: the app's icon (the hands at the piano) drawn again every frame by its shader, the hands
 * playing, keys lit, hammers striking; the icon stays the same size (*"do not do a closeup"*).
 * ▶ The sound is a dark trap beat from the owner's own samples (*"make a "a trap
 * producer"-type beat with this 808"*): his melody loop, which the hands play note for note, his
 * 808, a violin, and the hats and snare from his drum kit (`intro.wav`, mixed by the kit's
 * `mix-stems.mjs`); the picture runs on its clock.
 *
 * ⚠ **Nothing starts until the face has decoded and the producer's Reduce is known**, as before:
 * a countdown begun before the picture appears closes the window part-way through.
 * ⛔ **Reduced motion** (the system's or the producer's own *Reduce*): the icon's own pose, still
 * and silent, for `STILL_MS`.
 * ⛔ **No WebGL2**: the still picture, so the window never fails to the desktop.
 */

import { useEffect, useRef, useState } from 'react';

import face from '../assets/splash/intro-face.png';
import still from '../assets/splash/splash-still.png';
import { createIntro, loadImage, type Intro } from '../intro-kit/core/intro.js';
import type { IntroMusic } from '../intro-kit/scene-wavelyne/scene.js';
import music from '../intro-kit/scene-wavelyne/music.json';
import sound from '../intro-kit/scene-wavelyne/intro.wav';
import { wavelyneScene } from '../intro-kit/scene-wavelyne/scene.js';
import { callBackend } from '../lib/backend';

import { producerReduces } from './reduce';

/**
 * ⛔ **How long the intro plays, ms: its scene's own length** (the lead-in, four bars at 135 BPM
 * and the next downbeat's ring). `splash.window.test.ts` holds it to the scene, to the stylesheet
 * and to Rust's `SPLASH_MS`.
 */
const PLAY_MS = 8409;

/** The fade on the way out. ⛔ Must match `--leave-duration` in `window.css`. */
const LEAVE_MS = 420;

/** Reduced motion: the still, this long. */
const STILL_MS = 900;

/** How long the face may take to load before the still is shown instead, ms. */
const FACE_WAIT_MS = 4000;

/** How long a suspended sound may take to start before the intro plays without it, ms. */
const RESUME_WAIT_MS = 400;

/** The window's square, CSS px: the stage the scene is drawn on. */
const STAGE = 560;

export function Splash() {
  const system =
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  // ⛔⛔ The producer's own Reduce (Settings ▸ Appearance), read without the preferences module.
  const [chosen, setChosen] = useState<boolean | null>(null);
  const reduced = system || chosen === true;
  const [leaving, setLeaving] = useState(false);
  const [playing, setPlaying] = useState(false);
  const [fallback, setFallback] = useState(false);
  const done = useRef(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const intro = useRef<Intro | null>(null);
  const loaded = useRef<{ audio: AudioBuffer | null; context: AudioContext | null } | null>(null);
  const [ready, setReady] = useState(false);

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

  // The face and the sound, loaded side by side; the engine made once the face has decoded.
  useEffect(() => {
    let cancelled = false;
    const context = typeof AudioContext === 'function' ? new AudioContext() : null;
    const audio = (async () => {
      if (context === null) return null;
      try {
        const bytes = await (await fetch(sound)).arrayBuffer();
        return await context.decodeAudioData(bytes);
      } catch {
        return null;
      }
    })();
    void (async () => {
      try {
        // ⚠ A face that never arrives must not hold the window for ever: the still, after this.
        const image = await Promise.race([
          loadImage(face),
          new Promise<never>((_, fail) =>
            setTimeout(() => {
              fail(new Error('the intro face took too long'));
            }, FACE_WAIT_MS),
          ),
        ]);
        const element = canvas.current;
        if (cancelled || element === null) return;
        intro.current = createIntro(
          element,
          wavelyneScene(music as IntroMusic, { canvas: STAGE }),
          image,
        );
        intro.current.draw(0);
      } catch {
        if (!cancelled) setFallback(true);
      }
      loaded.current = { audio: await audio, context };
      if (!cancelled) setReady(true);
    })();
    return () => {
      cancelled = true;
      intro.current?.destroy();
      void context?.close();
    };
  }, []);

  useEffect(() => {
    if (!ready || chosen === null) return;
    let cancelled = false;
    const finish = () => {
      if (cancelled) return;
      setLeaving(true);
      setTimeout(() => {
        // ⚠ Guarded: React runs effects twice in development.
        if (done.current) return;
        done.current = true;
        void callBackend('splash_finished');
      }, LEAVE_MS);
    };
    setPlaying(true);
    const engine = intro.current;
    if (reduced || engine === null) {
      engine?.still();
      const hold = setTimeout(finish, reduced || fallback ? STILL_MS : PLAY_MS);
      return () => {
        cancelled = true;
        clearTimeout(hold);
      };
    }
    void (async () => {
      const context = loaded.current?.context ?? null;
      // ⚠ A sound device that will not start must not hold the picture: the intro plays silent
      // once `RESUME_WAIT_MS` has gone by (the engine plays sound only on a running context).
      if (context !== null && context.state === 'suspended')
        await Promise.race([
          context.resume().catch(() => {}),
          new Promise((wait) => setTimeout(wait, RESUME_WAIT_MS)),
        ]);
      await engine.play({ audio: loaded.current?.audio ?? null, context });
      finish();
    })();
    return () => {
      cancelled = true;
    };
  }, [ready, chosen, reduced, fallback]);

  return (
    // ⚠ The fade goes on the stage, so the picture and its glow leave together.
    <div
      className="wavelyne-splash-stage"
      data-leaving={leaving}
      data-playing={playing}
      data-reduced={reduced}
    >
      {fallback ? (
        <img
          src={still}
          alt=""
          draggable={false}
          className="wavelyne-splash-logo"
          data-testid="splash-figure"
        />
      ) : (
        // ⛔ Decorative, in a window with no interface in it: the application's own window is
        // what gets announced when it appears.
        <canvas
          ref={canvas}
          aria-hidden="true"
          className="wavelyne-splash-intro"
          data-testid="splash-figure"
        />
      )}
    </div>
  );
}
