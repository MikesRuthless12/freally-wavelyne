/**
 * The meter.
 *
 * ⛔ **It exposes a number, not just a picture.** `product-vision.md`
 * § Accessibility commitments: *"Meters expose a numeric value, not just a
 * picture."* A meter a screen reader cannot read is a meter half the point of
 * which is missing.
 *
 * ⛔ **Clipping latches a marker as well as turning red.** No colour-only
 * meaning — the latch is a shape at the top of the ladder, and it stays until
 * it is clicked.
 *
 * ⚠ **The ballistics live in `ballistics.ts` and are stepped by an explicit
 * clock.**
 * A readout that can lie will, and ballistics inside an animation callback can
 * only be checked by looking at them.
 *
 * ⚠ **This takes a `level` prop and does not read anything.** From Phase 2 the
 * value comes from a shared-memory ring, never from the JSON IPC channel — a
 * meter through JSON lies under load, which is `prd.md`'s reason for the ring.
 * Where the number comes from is the caller's business; the ballistics are
 * this component's.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useReducedMotion } from '../motion/useCut';

import {
  CLIP_DB,
  FLOOR_DB,
  LED_COUNT,
  LED_STEP_DB,
  SILENT,
  advance,
  atRest,
  bandOf,
  clearClip,
  ledsLit,
  peakLed,
  settle,
  type MeterState,
} from './ballistics';
import { cancelFrame, requestFrame } from '../../lib/frameClock';

/**
 * ⛔⛔ **Freally Flipcopy's LED meter** (owner, 2026-10-06: *"i want the same led
 * meters"*): 24 LEDs up the strip, bottom to top, each the dBFS it lights at —
 * green below −12, yellow to −3, red above (`bandOf`, the owner's colours) —
 * the peak's LED held lit, and the clip light at the top. Wavelyne's own
 * ballistics drive it, unchanged; which LEDs are lit is `ledsLit` and
 * `peakLed`, beside them.
 */
const LEDS: readonly number[] = Array.from(
  { length: LED_COUNT },
  (_, i) => FLOOR_DB + (i + 1) * LED_STEP_DB,
);

export function Meter({
  label,
  level,
  testId,
  clipped,
  onClearClip,
}: {
  label: string;
  /** The true level this instant, in dBFS. */
  level: number;
  testId?: string;
  /**
   * The **engine's** clip latch, where there is one.
   *
   * ⛔ When this is given it overrides the latch `ballistics` derives, and
   * that is the point: from Phase 2 the engine latches on the sample, having
   * seen every one of them, while this component sees sixty snapshots a second.
   * Two latches that can disagree is the "two copies drift" problem with a red
   * light on it — so where the engine has an answer, it is the answer.
   *
   * ⚠ Left undefined by callers with no engine behind them, which is every
   * control gallery and every test of the ballistics themselves.
   */
  clipped?: boolean;
  /** Clears the engine's latch. ⚠ Required whenever `clipped` is given. */
  onClearClip?: () => void;
}) {
  const { t } = useTranslation();
  const reduced = useReducedMotion();
  const [state, setState] = useState(SILENT);
  const latest = useRef(level);
  latest.current = level;
  /**
   * ⚠ **What the meter shows, held where the loop can read it at once** — the
   * state is its mirror for rendering. Every change goes through [[show]], so
   * the two cannot disagree.
   */
  const shown = useRef(SILENT);
  const show = (next: MeterState): void => {
    if (next === shown.current) return;
    shown.current = next;
    setState(next);
  };
  /** ⛔ Starts the loop if it has stopped — see the loop below. */
  const wake = useRef<() => void>(() => undefined);

  // ⚠ **Reduced motion stops the ballistics smoothing**, which is
  // `product-vision.md`'s own wording — the meter shows the value rather than
  // easing toward it. It does not stop the meter. The rules it applies are
  // `ballistics.settle`'s, not this component's.
  useEffect(() => {
    if (!reduced) return;
    show(settle(shown.current, level, performance.now()));
  }, [reduced, level]);

  // ⛔ **`level` is deliberately not a dependency here.** It is meant to change
  // at audio rate, and `latest` already carries it into the callback — listing
  // it would tear the whole loop down and build it again on every frame, paying
  // a `cancelAnimationFrame` and an effect teardown per sample.
  //
  // ⛔⛔ **AND THE LOOP STOPS AT REST** — TASK-679D. ▶ It ran from mount to
  // unmount: a mixer of forty strips in silence asked for forty frames a frame,
  // stepping ballistics that had nothing to step, and the page could never idle.
  // ⚠ At rest means silence in AND nothing lit — a peak still held must be let
  // fall, or its marker stays lit for ever. The level moving wakes it (below).
  useEffect(() => {
    if (reduced) return;
    let frame = 0;
    let previous = performance.now();
    const tick = (now: number) => {
      const elapsed = now - previous;
      previous = now;
      const before = shown.current;
      const next = advance(before, latest.current, now, elapsed);
      show(next);
      if (next === before && atRest(next) && !(latest.current > FLOOR_DB)) {
        frame = 0;
        return;
      }
      frame = requestFrame(tick);
    };
    wake.current = () => {
      if (frame !== 0) return;
      previous = performance.now();
      frame = requestFrame(tick);
    };
    wake.current();
    return () => {
      cancelFrame(frame);
      frame = 0;
      wake.current = () => undefined;
    };
  }, [reduced]);

  // ⛔ A level that moved wakes a loop that had stopped at rest.
  useEffect(() => {
    wake.current();
  }, [level]);

  const readout = state.level <= FLOOR_DB ? '−∞' : state.level.toFixed(1);
  // ⚠ `??`, not `||`: `false` from the engine is an answer, and `||` would
  // discard it in favour of whatever the ballistics happened to derive.
  const latched = clipped ?? state.clipped;

  const lit = ledsLit(state.level);
  const peak = peakLed(state.peak);
  // ⛔ **The column is rebuilt only when what it shows changes.** The loop
  // above re-renders every meter every frame, and 24 spans reconciled per strip
  // per frame is thousands of diffs a frame on a large session for a picture
  // that changes a few times a second. The same elements hand React nothing to
  // diff.
  const leds = useMemo(
    () =>
      LEDS.map((at, i) => (
        <span
          key={at}
          className="wavelyne-meter-led"
          aria-hidden="true"
          data-band={bandOf(at)}
          data-lit={i < lit || i === peak}
        />
      )),
    [lit, peak],
  );
  return (
    <div className="wavelyne-meter-wrap">
      {/* ⛔ The latch is a button, because clearing it is an action and because
          a button is reachable from the keyboard. A marker that can only be
          cleared with a mouse is a marker that stays lit for some users for
          ever. ⚠ At the top, as Flipcopy's clip light is. */}
      <button
        type="button"
        className="wavelyne-meter-clip"
        data-clipped={latched}
        aria-pressed={latched}
        aria-label={t('controls.clearClip', { channel: label })}
        title={t('controls.clearClip', { channel: label })}
        onClick={() => {
          onClearClip?.();
          show(clearClip(shown.current));
        }}
      />
      <div
        role="meter"
        aria-label={label}
        aria-valuemin={FLOOR_DB}
        aria-valuemax={CLIP_DB}
        aria-valuenow={Math.round(state.level * 10) / 10}
        aria-valuetext={`${readout} dBFS`}
        data-testid={testId}
        data-lit={lit}
        className="wavelyne-meter"
      >
        {leds}
      </div>
    </div>
  );
}
