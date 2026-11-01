/**
 * ⛔⛔ **THE STAGE AT THE TICK UNDER THE POINTER** — Phase M3, TASK-372: Handscore's transport
 * preview (its `Transport.tsx`, owner instruction 57), on Wavelyne's arrangement ruler.
 *
 * Hovering the ruler — or dragging it, which scrubs — shows a small window of the stage at the
 * tick under the pointer: `Stage.previewTick`, which draws that moment into this canvas on its
 * next frame and the window's own moment over it, so the stage itself never shows the preview.
 *
 * - ⛔ **Only while the stage panel is open**, and ⛔ **never loading three**: it draws the stage
 *   `StageView` put on screen (`live.ts`), and with none it draws nothing at all.
 * - ⚠ On `document.body`, fixed under the ruler: the ruler's row clips what hangs below it.
 * - ⚠ `aria-hidden`: a picture the pointer summons, beside the ruler's own slider, which a
 *   screen reader already reads as the playhead's place.
 */

import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';

import { useLiveStage } from './live';

/** The preview's width in CSS pixels — Handscore's (owner instruction 103); its height is half. */
export const PREVIEW_W = 280;

export interface StagePreviewProps {
  /** The tick under the pointer. */
  readonly tick: number;
  /** Where the pointer is across the window, CSS px. */
  readonly clientX: number;
  /** The ruler's box: the preview hangs from its bottom, inside its two ends. */
  readonly box: { readonly left: number; readonly right: number; readonly bottom: number };
}

export function StagePreview({ tick, clientX, box }: StagePreviewProps) {
  const stage = useLiveStage((state) => state.stage);
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (stage && canvas.current) stage.previewTick(tick, canvas.current);
  }, [stage, tick]);

  if (stage === null) return null;
  const half = PREVIEW_W / 2;
  const left = Math.min(box.right - half, Math.max(box.left + half, clientX));
  return createPortal(
    <div
      className="wavelyne-stage-preview"
      style={{ left, top: box.bottom }}
      aria-hidden="true"
      data-testid="stage-preview"
      data-tick={Math.round(tick)}
    >
      <canvas ref={canvas} width={PREVIEW_W} height={PREVIEW_W / 2} />
    </div>,
    document.body,
  );
}
