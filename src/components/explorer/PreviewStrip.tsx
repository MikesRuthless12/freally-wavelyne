import { useRef, type PointerEvent } from 'react';

import { VIEW_H, VIEW_W } from './waveform';

/**
 * ⛔⛔ **THE BAND THAT DRAWS WHAT IS SELECTED, WITH THE PLAYHEAD OVER IT.**
 *
 * ▶ **Ported from Freally MIDI Master's `Explorer/PreviewStrip.tsx`.** The owner
 * asked for Ronin's browser to be like FMM's, and this is the part that carries
 * the feel: click anywhere to play from there, drag to rub along it, and a
 * played part that sits on a different ground.
 *
 * ⚠ **The progress fill is CSS, not a redraw.** The outline is memoised by the
 * caller and the played part is *the same path* clipped by a custom property, so
 * a playhead moving thirty times a second never rebuilds an 800-point `d`
 * attribute.
 */
export function PreviewStrip({
  path,
  placeholder,
  label,
  progress,
  onPress,
  onDrag,
}: {
  /** The `d` of what is drawn, or `''` while there is nothing yet. */
  path: string;
  /** What to say in place of the drawing while `path` is empty. */
  placeholder: string;
  label?: string;
  /** How far through, 0–1. */
  progress: number;
  /** Pressed at this fraction of the width. `undefined` disables the gesture. */
  onPress?: (fraction: number) => void;
  /** Dragged to this fraction, while still held. */
  onDrag?: (fraction: number) => void;
}) {
  /**
   * The scrub in flight: the strip's box, measured once, and the last x it
   * acted on. `null` between drags.
   *
   * ⛔ **A ref, not state.** It changes on every pointermove and nothing renders
   * from it — the playhead is already driven by the polled position, and a
   * second copy could only disagree with the thing actually making the sound.
   */
  const scrubbing = useRef<{ box: DOMRect; x: number } | null>(null);

  const fractionAt = (clientX: number, box: DOMRect): number | null => {
    if (box.width <= 0) return null;
    return Math.min(1, Math.max(0, (clientX - box.left) / box.width));
  };

  const press = (event: PointerEvent<HTMLDivElement>) => {
    // ⚠ Nothing drawn is nothing to press.
    if (!onPress || path === '') return;
    // ⚠ **The box is measured ONCE, here, not per pointermove.** Pointer
    // capture is set below so it cannot move under the drag, and this element
    // carries an inline `--preview-progress` that React rewrites on every
    // position poll — so measuring in the move handler would be a layout read
    // after a style write, every frame.
    const box = event.currentTarget.getBoundingClientRect();
    const at = fractionAt(event.clientX, box);
    if (at === null) return;
    scrubbing.current = { box, x: event.clientX };
    onPress(at);
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  /**
   * ⛔ **It seeks without re-playing.** The press already started playback, and
   * calling play again on every pointermove would retrigger the voice sixty
   * times a second — a stutter rather than the tape-rub this gesture is for.
   *
   * ⚠ **Throttled in PIXELS, not seconds.** A hundredth of a second reads like
   * a fine threshold and is not one: its pixel size depends on the file's
   * length, so it is no throttle at all on exactly the long files where a drag
   * produces the most moves.
   */
  const scrub = (event: PointerEvent<HTMLDivElement>) => {
    const live = scrubbing.current;
    if (!live || !onDrag || Math.abs(event.clientX - live.x) < 1) return;
    const at = fractionAt(event.clientX, live.box);
    if (at === null) return;
    live.x = event.clientX;
    onDrag(at);
  };

  const endScrub = (event: PointerEvent<HTMLDivElement>) => {
    scrubbing.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  return (
    <div
      className="ronin-preview-wave"
      data-testid="preview-wave"
      style={
        {
          '--preview-progress': `${(Math.min(1, Math.max(0, progress)) * 100).toFixed(3)}%`,
        } as React.CSSProperties
      }
      // ⚠ **The crosshair says the strip is clickable, so it goes when there is
      // nothing under it.** A cursor promising a gesture that can only fail is
      // worse than no cursor.
      data-seekable={path !== '' && onPress !== undefined}
      onPointerDown={press}
      onPointerMove={scrub}
      onPointerUp={endScrub}
      onPointerCancel={endScrub}
      role="presentation"
      aria-label={label}
    >
      {path === '' ? (
        <span className="ronin-preview-empty">{placeholder}</span>
      ) : (
        <>
          <svg
            className="ronin-preview-svg"
            viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path className="ronin-preview-outline" d={path} />
          </svg>
          {/* ⛔ **The same path again, clipped.** The part already played sits
              on a different ground, and two layers is what makes that a CSS
              clip rather than a second path rebuilt on every frame. */}
          <svg
            className="ronin-preview-svg ronin-preview-svg-played"
            viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path className="ronin-preview-outline ronin-preview-outline-played" d={path} />
          </svg>
          <span className="ronin-preview-head" data-testid="preview-head" aria-hidden="true" />
        </>
      )}
    </div>
  );
}
