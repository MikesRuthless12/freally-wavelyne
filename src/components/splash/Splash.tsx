/**
 * The splash — § F-21 and `docs/splash-spec.md`.
 *
 * The Ronin leaps toward the viewer, the blade comes down, and **the cut itself
 * wipes the splash away** to reveal the arrangement already rendered behind it.
 * Splash screens are static images everywhere else; this is the first time the
 * user sees the gesture, and every modal afterwards repeats it.
 *
 * ⛔ **The wipe is `useCut`, not a wipe of its own.** § F-21 calls for *"the
 * diagonal wipe (`--duration-cut`, `--ease-blade`)"* — the same one, on the same
 * axis. Writing it again here would be a second implementation of the app's one
 * gesture, which is exactly what `motion.cut.test.tsx` fails the build over, and
 * the two would drift the first time either was tuned. The splash's exit *is*
 * the cut: the element leaves, and it leaves along the blade's line.
 *
 * ## ⛔ It never extends cold start
 *
 * The application loads **behind** it — by the time this mounts, `main.tsx` has
 * already read this machine's preferences and React has already rendered the
 * frame. So the sequence is cut short the moment there is nothing left to wait
 * for: it jumps to the strike rather than playing the full leap. § F-21's
 * three-second budget is measured to a *usable arrangement*, not to the end of
 * an animation.
 *
 * ⚠ There is still a floor (`MINIMUM_LEAP_MS`). Without one the splash would be
 * a single frame of something on a fast machine, which is worse than no splash:
 * it reads as a flash of broken rendering.
 *
 * ## ⛔ Any key or click skips, at any point
 *
 * The skip is a real button in the accessibility tree as well as a
 * document-wide listener — a splash that can only be skipped by a mouse is one
 * a keyboard user waits out on every launch, and one a screen-reader user is
 * never told about.
 *
 * ## ⛔ Reduced motion is a different path
 *
 * A still frame, the wordmark, and a **determinate** progress line. The leap,
 * the rim-light and the strike are never mounted, and the exit is `useCut`'s
 * cross-fade rather than the wipe. Not a faster leap — no leap.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import blurArtwork from '../../assets/splash/splash-blur.png';
import artwork1x from '../../assets/splash/splash-1x.png';
import artwork2x from '../../assets/splash/splash-2x.png';
import { useCut, useReducedMotion } from '../motion/useCut';

/** The leap, from `docs/splash-spec.md`'s timeline. */
const LEAP_MS = 1400;

/** The strike — one blade streak across the frame. */
const STRIKE_MS = 100;

/**
 * The shortest leap worth playing.
 *
 * ⚠ The application is usually ready before this. Cutting straight to the
 * strike would make the splash a flicker, which reads as a rendering fault
 * rather than as an introduction.
 */
const MINIMUM_LEAP_MS = 620;

/** What the splash is doing. `leaving` hands the exit to the cut. */
type Stage = 'leap' | 'strike' | 'leaving';

export function Splash({
  ready,
  onDone,
}: {
  /** Is there anything left to wait for? */
  ready: boolean;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const reduced = useReducedMotion();
  const [stage, setStage] = useState<Stage>('leap');
  const [progress, setProgress] = useState(0);
  const startedAt = useRef(Date.now());
  const timers = useRef<ReturnType<typeof setTimeout>[]>([]);
  const finished = useRef(false);

  // ⛔ The exit is the cut. `useCut` keeps the element alive for the wipe and
  // tells us when it is finally gone.
  const cut = useCut(stage !== 'leaving');

  const clearTimers = useCallback(() => {
    for (const timer of timers.current) clearTimeout(timer);
    timers.current = [];
  }, []);

  /** Starts the exit from wherever the sequence is. */
  const leave = useCallback(() => {
    clearTimers();
    setStage('leaving');
  }, [clearTimers]);

  /** Runs the strike, then hands over to the cut. */
  const strikeThenCut = useCallback(() => {
    clearTimers();
    setStage('strike');
    timers.current.push(setTimeout(leave, STRIKE_MS));
  }, [clearTimers, leave]);

  // ── The sequence ──────────────────────────────────────────────────────────
  useEffect(() => {
    if (stage !== 'leap') return;
    const elapsed = Date.now() - startedAt.current;

    // ⛔ Under reduced motion there is no leap and no strike — the still frame
    // holds until there is nothing to wait for, then it cross-fades out.
    if (reduced) {
      if (ready) timers.current.push(setTimeout(leave, Math.max(0, MINIMUM_LEAP_MS - elapsed)));
      return;
    }

    // Ready: jump to the strike as soon as the floor has passed.
    // Not ready: play the whole leap and strike at the end of it.
    const wait = ready ? Math.max(0, MINIMUM_LEAP_MS - elapsed) : Math.max(0, LEAP_MS - elapsed);
    timers.current.push(setTimeout(strikeThenCut, wait));

    // ⛔ **No cleanup here, deliberately.** This effect depends on `stage`, and
    // React runs the previous cleanup *before* the next effect — so returning
    // `clearTimers` cancelled the timer `strikeThenCut` had just scheduled, the
    // moment it set the stage to `strike`. The splash reached the strike and
    // stopped there for ever, on every launch, and the only reason it was not
    // shipped that way is that three e2e tests waited for it to leave on its
    // own. Unmount is handled once, at the bottom of this component.
  }, [leave, ready, reduced, stage, strikeThenCut]);

  // ── The determinate progress line, for the reduced-motion path ────────────
  useEffect(() => {
    if (!reduced) return;
    let frame = 0;
    const tick = () => {
      // ⛔ Determinate: a real fraction of a real wait. An indeterminate spinner
      // says "something is happening" and nothing else — which is what
      // `prd.md` § 8.6 forbids for the explorer's indexing bar for the same
      // reason.
      const value = Math.min(1, (Date.now() - startedAt.current) / MINIMUM_LEAP_MS);
      setProgress(value);
      // ⚠ Stops at full. `Math.min` pins the number, so React stops
      // re-rendering — but without this the callback keeps rescheduling itself
      // sixty times a second, doing nothing, for as long as the splash is up.
      if (value < 1) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [reduced]);

  // ── Any key, any click ────────────────────────────────────────────────────
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // ⚠ A bare modifier is not somebody asking to skip — it is somebody on
      // their way to a chord, and skipping on it makes the splash feel like it
      // is dodging the pointer.
      if (['Shift', 'Control', 'Alt', 'Meta'].includes(event.key)) return;
      leave();
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('pointerdown', leave);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('pointerdown', leave);
    };
  }, [leave]);

  // ⚠ Told once, after the element has actually gone. Calling `onDone` when the
  // *stage* changes would hand over while the wipe was still on screen, and the
  // arrangement would take focus behind a full-screen overlay.
  useEffect(() => {
    if (cut.rendered || finished.current) return;
    finished.current = true;
    onDone();
  }, [cut.rendered, onDone]);

  useEffect(() => clearTimers, [clearTimers]);

  if (!cut.rendered) return null;

  const figure = (
    <img
      src={artwork1x}
      srcSet={`${artwork1x} 1x, ${artwork2x} 2x`}
      alt=""
      // ⛔ Decorative: the wordmark beside it carries the name, and a screen
      // reader announcing "a man with a sword" during startup helps nobody.
      aria-hidden="true"
      className="ronin-splash-figure"
      // ⚠ A 3 kB placeholder behind the real one, so the frame is never empty
      // for the moment the browser takes to decode a 220 kB PNG from disk.
      style={{ backgroundImage: `url(${blurArtwork})` }}
    />
  );

  const wordmark = (
    <p className="ronin-splash-wordmark" data-testid="splash-wordmark">
      {t('app.name')}
    </p>
  );

  const skip = (
    <button type="button" className="ronin-splash-skip" data-testid="splash-skip" onClick={leave}>
      {t('splash.skip')}
    </button>
  );

  // ⚠ Two branches rather than a computed class, so `classes.defined.test.ts`
  // sees both motion classes as literals and § F-22's reduced-motion path is a
  // genuinely different tree.
  if (reduced) {
    return (
      <div
        className="ronin-splash ronin-fade"
        data-cut={cut.direction}
        data-testid="splash"
        data-reduced="true"
        role="status"
        aria-label={t('splash.loading')}
      >
        {figure}
        {wordmark}
        <div
          className="ronin-splash-progress"
          data-testid="splash-progress"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(progress * 100)}
        >
          <span style={{ width: `${progress * 100}%` }} />
        </div>
        {skip}
      </div>
    );
  }

  return (
    <div
      className="ronin-splash ronin-cut"
      data-cut={cut.direction}
      data-testid="splash"
      data-stage={stage}
      role="status"
      aria-label={t('splash.loading')}
    >
      {figure}
      {wordmark}

      {/* The warm rim-light, strengthening behind the figure. ⚠ A radial
          gradient rather than part of the artwork, so it costs no bytes and can
          follow the theme. */}
      <div className="ronin-splash-light" aria-hidden="true" />

      {/* ⛔ The strike: one `--blade` streak on the app's shared −22° axis. It is
          mounted only for its own 100 ms — a full-screen layer that is merely
          invisible is still a layer the compositor pays for every frame. */}
      {stage === 'strike' && <div className="ronin-splash-strike" aria-hidden="true" />}

      {skip}
    </div>
  );
}
