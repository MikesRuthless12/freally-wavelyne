/**
 * ⛔⛔ **THE VU METER** — TASK-865 (the owner, 2026-11-14: *"view meters for built
 * in"*; 2026-11-15: *"i want realistic vu meters, i don't care if you need to do
 * them in blender or whatever, they need to look "Ultra-realistic""*).
 *
 * A real meter, in layers the Freally playbook renders once in Blender
 * (`blender/vu_meter.py` → `public/ui/meters/`, held byte for byte by
 * `sync-meter-art.mjs`): the housing with its lit dial card and printed scale,
 * the needle's shadow, the needle, and in front of them the mask that hides the
 * pivot and the glass's reflections. This turns the needle and nothing else.
 *
 * ⛔ **How it moves is the standard's**, in `vuBallistics.ts`: 99 % of the
 * reading in 300 ms, a little swing past it, the same on the way down — stepped
 * exactly, by a clock it is handed.
 *
 * ⛔ **Where the needle points is the art's own law** (`vuArt.ts`): the scale
 * was printed by it, and the same numbers turn the needle, so it lands on the
 * mark it means.
 *
 * ⛔ **It exposes a number, not just a picture** (the meter's rule, `Meter.tsx`):
 * a `meter` with its reading in VU, said to a screen reader.
 *
 * ⛔⛔ **AND IT RE-RENDERS NOTHING WHILE IT MOVES** — TASK-679D. The level comes
 * straight from the meter snapshot to a loop that writes one `transform` on two
 * images; React is not asked for a frame. The loop STOPS when the needle has
 * arrived and starts again when the level moves, so a mixer of forty strips in
 * silence asks for no frames at all.
 */

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { onSnapshot } from '../../state/meters';
import { useReducedMotion } from '../motion/useCut';

import { VU, VU_NEEDLE, VU_PEG, VU_SHADOW, VU_SHAPE, vuAngle, vuLayer } from './vuArt';
import {
  VU_REST,
  advanceVu,
  settleVu,
  vuAmplitude,
  vuArrived,
  vuReading,
  type VuState,
} from './vuBallistics';
import { cancelFrame, requestFrame } from '../../lib/frameClock';

/** The reading as it is said: a tenth of a VU, with its sign. */
function said(vu: number): string {
  const rounded = Math.round(vu * 10) / 10;
  return `${rounded > 0 ? '+' : rounded < 0 ? '−' : ''}${Math.abs(rounded).toFixed(1)}`;
}

export function VuMeter({
  label,
  slot,
  referenceDb,
  testId,
}: {
  /** What it meters: the strip's name. */
  label: string;
  /** Which meter slot the engine reports this strip on, or `null`. */
  slot: number | null;
  /** The level 0 VU stands for, in dBFS (a sine tone peaking there reads 0 VU). */
  referenceDb: number;
  testId?: string;
}) {
  const { t } = useTranslation();
  const reduced = useReducedMotion();
  const root = useRef<HTMLDivElement>(null);
  const needle = useRef<HTMLImageElement>(null);
  const shadow = useRef<HTMLImageElement>(null);

  useEffect(() => {
    let state: VuState = VU_REST;
    let input = 0;
    let frame = 0;
    let before = 0;
    /** ⚠ What was last said, so an attribute is written when the reading moves a tenth. */
    let spoken = '';

    const draw = (): void => {
      const turn = `rotate(${vuAngle(state.at).toFixed(3)}deg)`;
      if (needle.current !== null) needle.current.style.transform = turn;
      if (shadow.current !== null) shadow.current.style.transform = turn;
      const vu = vuReading(state.at);
      const text = vu < VU.lowVu ? t('mixer.vuUnder') : t('mixer.vuReading', { value: said(vu) });
      if (text === spoken || root.current === null) return;
      spoken = text;
      const now = Math.min(VU.highVu, Math.max(VU.lowVu, vu));
      root.current.setAttribute('aria-valuenow', (Math.round(now * 10) / 10).toFixed(1));
      root.current.setAttribute('aria-valuetext', text);
    };

    const tick = (now: number): void => {
      const elapsed = now - before;
      before = now;
      const next = reduced
        ? settleVu(state, input, VU_PEG)
        : advanceVu(state, input, elapsed, VU_PEG);
      if (next !== state) {
        state = next;
        draw();
      }
      // ⛔ Arrived: the loop ends here, and the next level that moves wakes it.
      if (vuArrived(state, input, VU_PEG)) {
        frame = 0;
        root.current?.setAttribute('data-moving', 'false');
        return;
      }
      frame = requestFrame(tick);
    };

    const wake = (): void => {
      if (frame !== 0) return;
      before = performance.now();
      // ⚠ Said on the element, written exactly where the loop starts and ends:
      // `false` is this meter asking for no frames at all.
      root.current?.setAttribute('data-moving', 'true');
      frame = requestFrame(tick);
    };

    draw();
    const release = onSnapshot((snapshot) => {
      const rms = slot === null ? 0 : (snapshot.channels[slot]?.rms ?? 0);
      const next = vuAmplitude(rms, referenceDb);
      if (next === input) return;
      input = next;
      wake();
    });
    return () => {
      release();
      if (frame !== 0) cancelFrame(frame);
    };
    // ⚠ `t` is one function per language, so a language change says the reading again.
  }, [slot, referenceDb, reduced, t]);

  return (
    <div
      ref={root}
      className="wavelyne-vu"
      role="meter"
      aria-label={t('mixer.vuFor', { channel: label })}
      aria-valuemin={VU.lowVu}
      aria-valuemax={VU.highVu}
      aria-valuenow={VU.lowVu}
      aria-valuetext={t('mixer.vuUnder')}
      data-moving="false"
      data-testid={testId}
      // ⚠ The face's own shape, from the art's anchors: the layers are placed in shares of it.
      style={{ aspectRatio: VU_SHAPE }}
    >
      <img className="wavelyne-vu-layer" src={vuLayer(VU.face.file)} alt="" draggable={false} />
      <img
        ref={shadow}
        className="wavelyne-vu-shadow"
        src={vuLayer(VU.shadow.file)}
        alt=""
        draggable={false}
        style={VU_SHADOW}
      />
      <img
        ref={needle}
        className="wavelyne-vu-needle"
        src={vuLayer(VU.needle.file)}
        alt=""
        draggable={false}
        style={VU_NEEDLE}
      />
      <img className="wavelyne-vu-layer" src={vuLayer(VU.cover.file)} alt="" draggable={false} />
    </div>
  );
}
