import { useRef, type PointerEvent } from 'react';

import type { WaveLayers } from '../../plot-kit/core/plot';
import { Inks, inkUrl, usePlotInks } from '../../plot-kit/react/plot-react';
import { VIEW_H, VIEW_W } from './waveform';

/**
 * ⛔ **How tall one note is drawn**, in the strip's own units.
 *
 * ⚠ **Fixed rather than a share of the range.** A clip spanning three octaves
 * would otherwise draw hairlines, and one spanning a fifth would draw bars so
 * tall they touch — the range already moves the notes apart vertically, and
 * their height should not move with it too.
 */
const NOTE_H = VIEW_H / 16;
import type { MidiShape } from '../../bindings/MidiShape';

/**
 * ⛔⛔ **THE BAND THAT DRAWS WHAT IS SELECTED, WITH THE PLAYHEAD OVER IT.**
 *
 * ▶ **Ported from Freally MIDI Master's `Explorer/PreviewStrip.tsx`.** The owner
 * asked for Wavelyne's browser to be like FMM's, and this is the part that carries
 * the feel: click anywhere to play from there, drag to rub along it, and a
 * played part that sits on a different ground.
 *
 * ⚠ **The progress fill is CSS, not a redraw.** The outline is memoised by the
 * caller and the played part is *the same path* clipped by a custom property, so
 * a playhead moving thirty times a second never rebuilds an 800-point `d`
 * attribute.
 */
export function PreviewStrip({
  clip,
  path,
  wave,
  placeholder,
  label,
  progress,
  reversed = false,
  onPress,
  onDrag,
}: {
  /**
   * ⛔ **A `.mid` draws as a CLIP, not a waveform** — TASK-093.
   *
   * ⚠ **Two bars of block chords and two bars of a busy hi-hat line have nearly
   * the same waveform envelope and completely different clips**, and telling
   * them apart before listening is the whole reason to look.
   */
  clip?: MidiShape | undefined;
  /** The `d` of what is drawn, or `''` while there is nothing yet. */
  path: string;
  /**
   * ⛔ **The waveform in depth** (TASK-679I): the fleet pen's three layers of the same peaks
   * (`waveOf`). Given, they are drawn in place of `path`'s one filled outline; `path` still says
   * whether there is anything to press.
   */
  wave?: WaveLayers | undefined;
  /** What to say in place of the drawing while `path` is empty. */
  placeholder: string;
  label?: string;
  /** How far through, 0–1. */
  progress: number;
  /**
   * ⛔⛔ **WHETHER IT IS PLAYING BACKWARDS**, so the drawing says so.
   *
   * ▶ Owner, 2026-09-05: *"when i hit the 'reverse' enabler for the 'Preview
   * Player' then it should reverse the shown audio clip so that you can see
   * that it is being played backwards."*
   *
   * ⚠ **The SHAPE is mirrored; the playhead and the played tint are not.** In
   * reverse the voice starts at the file's end and walks back, so the sound
   * arriving first is the file's last — mirroring the shape is what puts that
   * sound under the left edge, where the playhead starts. Mirroring the whole
   * strip instead would send the playhead backwards, which is a different
   * (and wrong) claim about what is happening.
   *
   * ⛔ **And it must never touch the file.** Reverse means three different
   * things in this product; the browser's is a direction the read walks, and a
   * drawing that implied otherwise would be the interface lying about it.
   */
  reversed?: boolean;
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
  const inks = usePlotInks();
  const layered = wave !== undefined && wave.peak !== '';

  /**
   * ⛔ **Mirrored inside the viewBox, never with a CSS transform on the `<svg>`.**
   *
   * ⚠ `.wavelyne-preview-svg-played` is clipped with
   * `clip-path: inset(0 calc(100% - var(--preview-progress)) 0 0)`, and a
   * `transform` on the element maps the *result* of that clip — so mirroring
   * the element would fill the played tint from the right and make the two
   * layers disagree about which part had been heard. Transforming the `<path>`
   * leaves the clip in the element's own box, where it belongs.
   */
  const mirror = reversed ? `translate(${VIEW_W},0) scale(-1,1)` : undefined;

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
      className="wavelyne-preview-wave"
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
      data-reversed={reversed ? 'true' : undefined}
      onPointerDown={press}
      onPointerMove={scrub}
      onPointerUp={endScrub}
      onPointerCancel={endScrub}
      // ⚠ A picture of the sound, named (TASK-437I's axe pass): `presentation`
      // with a name is a contradiction axe refuses. The seek is the pointer's;
      // the keyboard has the transport beneath it.
      role="img"
      aria-label={label}
    >
      {clip !== undefined && clip.notes.length > 0 ? (
        <>
          {/* ⛔ The played region and the playhead are the strip's, whatever it
              is drawing — a clip gets the same transport as a waveform. */}
          <span
            className="wavelyne-preview-played-region"
            data-testid="preview-played-region"
            aria-hidden="true"
          />
          <svg
            className="wavelyne-preview-svg"
            viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
            preserveAspectRatio="none"
            data-testid="preview-clip"
            aria-hidden="true"
          >
            {/* ⚠ **A group, so one transform mirrors every note** rather than a
                copy of it per rectangle. */}
            <g transform={mirror}>
              {clip.notes.map((note, at) => (
                <rect
                  key={`${note.at}-${note.row}-${at}`}
                  className="wavelyne-preview-note"
                  x={note.at * VIEW_W}
                  width={note.width * VIEW_W}
                  /* ⛔ **`row` is 0 at the BOTTOM and an SVG's y is 0 at the
                   top**, so it is flipped here — once, at the one place that
                   knows about pixels. The shape stays the way a piano roll
                   reads. */
                  y={(1 - note.row) * (VIEW_H - NOTE_H)}
                  height={NOTE_H}
                  /* ⚠ **Velocity as opacity**, so a performance's dynamics are
                   visible. A clip drawn at one weight hides the thing a
                   producer most often wants to see. */
                  opacity={0.35 + note.velocity * 0.65}
                />
              ))}
            </g>
          </svg>
          <span className="wavelyne-preview-head" data-testid="preview-head" aria-hidden="true" />
        </>
      ) : path === '' ? (
        <span className="wavelyne-preview-empty">{placeholder}</span>
      ) : (
        <>
          {/* ⛔ **The played region, shaded** — TASK-091A. It is drawn FIRST so
              it sits under the wave, and it is an addition to the playhead
              rather than a replacement: § 9 forbids colour-only meaning, so the
              line says *here* and the tint says *how far*. */}
          <span
            className="wavelyne-preview-played-region"
            data-testid="preview-played-region"
            aria-hidden="true"
          />
          <svg
            className="wavelyne-preview-svg"
            viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            {layered ? (
              <WaveParts wave={wave} part="rest" mirror={mirror} />
            ) : (
              <path className="wavelyne-preview-outline" d={path} transform={mirror} />
            )}
          </svg>
          {/* ⛔ **The same path again, clipped.** The part already played sits
              on a different ground, and two layers is what makes that a CSS
              clip rather than a second path rebuilt on every frame. */}
          <svg
            className="wavelyne-preview-svg wavelyne-preview-svg-played"
            viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            {layered ? (
              <>
                {/* ⚠ The loudness lit from the centre line: the kit's `core` ink. */}
                <Inks inks={inks} top={0} foot={VIEW_H} centre={VIEW_H / 2} />
                <WaveParts wave={wave} part="played" mirror={mirror} inks={inks} />
              </>
            ) : (
              <path
                className="wavelyne-preview-outline wavelyne-preview-outline-played"
                d={path}
                transform={mirror}
              />
            )}
          </svg>
          <span className="wavelyne-preview-head" data-testid="preview-head" aria-hidden="true" />
        </>
      )}
    </div>
  );
}

/**
 * ⛔ **The three layers, as the fleet's pen draws a waveform** (`plot.css`'s `plot-wave-*`): the
 * band soft, the loudness inside it bright, a fine lit edge along its top and its foot. The part
 * not yet played wears them matte (`rest`), the part played lit (`played`, its body the `core`
 * ink): told by light, and by the playhead.
 *
 * ⚠ **One group mirrors all four** (`mirror`), never the `<svg>`: the played copy is clipped in
 * the element's own box, and a transform there would clip it from the wrong end.
 */
function WaveParts({
  wave,
  part,
  mirror,
  inks,
}: {
  wave: WaveLayers;
  part: 'rest' | 'played';
  mirror: string | undefined;
  inks?: string;
}) {
  return (
    <g
      className="wavelyne-preview-layers"
      data-part={part}
      data-testid={`preview-wave-${part}`}
      transform={mirror}
    >
      <path className="plot-wave-peak" data-part={part} d={wave.peak} />
      {wave.body !== '' && (
        <path
          className="plot-wave-body"
          data-part={part}
          d={wave.body}
          fill={inks === undefined ? undefined : inkUrl(inks, 'core')}
        />
      )}
      <path className="plot-wave-edge" data-part={part} d={wave.top} />
      <path className="plot-wave-edge" data-part={part} d={wave.foot} />
    </g>
  );
}
