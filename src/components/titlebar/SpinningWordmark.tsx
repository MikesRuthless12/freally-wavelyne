/**
 * The product name and its build, turning on the Y axis (2026-09-16).
 *
 * Owner, in order: *"is there anyway to have the name 'Freally Wavelyne'
 * flipping on it's Y-Axis in the green color and in 3d so that when it turns
 * around that it looks like it is doing a circle in the same spot and showing it
 * 3d as it turns and flips backwards and keep flipping as the app is being
 * used?"*, *"at the top center of the app"*, *"green and black and white 3d"*,
 * *"no more flames, just the flip"*, *"it needs to have the same exact code as
 * 'Freally MIDI Master''s with the same exact letters that actually look 3d"*,
 * *"the v1.0.0RC needs to be spinning with it"*, and *"mimic 'Freally MIDI
 * Master''s with the smaller text for the version"*.
 *
 * ## ⛔⛔ AN EXTRUSION, NOT A FLIP — AND THE DIFFERENCE IS THE WHOLE ASK
 *
 * A single element with `rotateY` is a sheet of paper: at 90° it vanishes to a
 * hairline, which reads as the name blinking out rather than turning. ▶ That is
 * precisely what the first attempt here did, and why it was rejected. The
 * letters have to have **thickness**: `DEPTH` copies of the mark stacked along Z
 * inside one `preserve-3d` parent, so at 90° there is a solid edge to look at
 * and the mark reads as a carved object doing a full circle in place.
 *
 * ⛔ **This is Freally MIDI Master's `Wordmark`, ported** at the owner's
 * instruction. Its `src/components/layout/Wordmark.tsx` is the original; the
 * flame plumes and smoke drifts there are deliberately not here.
 *
 * ⚠ **`backface-visibility` is left VISIBLE on purpose.** The default would be
 * fine for a card that flips to reveal something else; here *"flips backwards"*
 * means the producer should see the back of the letters go past. Hiding it would
 * leave half of every revolution blank.
 *
 * ## ⛔⛔ ITS COLOURS ARE THE FREALLY UI KIT'S WORDMARK
 *
 * ▶ Owner, 2026-10-06: *"i want all my apps to be done in light and dark mode
 * with the 'Freally green'"*, *"just like Flipcopy"*. The face, the green
 * shoulder, what the extrusion falls into and the glow are the kit's
 * `--wordmark-*` roles, which it answers per theme — in daylight the body falls
 * into the icon's deep green rather than into the pale ground, so the word
 * still reads as one solid green object. ⚠ Freally Flipcopy's
 * `SpinningWordmark` is the reference; Wavelyne keeps its own sizes.
 *
 * ## ⛔ IT MUST STOP FOR ANYONE WHO ASKS IT TO
 *
 * A turning mark runs for as long as the application is open, which is exactly
 * the kind of perpetual motion `prefers-reduced-motion` exists for. The rule
 * lives in `shell.css` beside the keyframes: reduced motion stops the turn and
 * holds the mark flat and square to the viewer, as the family's does.
 *
 * ▶ **Transform only, so it composites on the GPU.** Nothing that forces layout
 * or a repaint is animated, which is what makes it safe to leave running inside
 * somebody's DAW — the spare cycles belong to the audio thread.
 *
 * ## ⛔⛔ AND IT TURNS SIXTY TIMES A SECOND, NOT AT THE DISPLAY'S RATE
 *
 * ▶ TASK-679D, measured on the release build (2026-11-16): on the owner's 240 Hz
 * screen this turn was the idle window's whole cost — the GPU process at 13 % of
 * a core and the page's compositor at 5 %, for as long as the app was open.
 * "Composited on the GPU" is not free when the GPU is asked 240 times a second.
 * So the same turn is said as steps, sixty a second (`wordmarkTurn.ts`, held to
 * the stylesheet's own keyframes), through `Element.animate`: between two steps
 * nothing changes and the display's frames in between draw nothing. A fifth of
 * the cost, and the eye cannot tell.
 *
 * ⚠ The stylesheet's turn still runs where this does not: the frame rate set to
 * the display's own (Settings ▸ Appearance), and a page that cannot animate this
 * way. Reduced motion stops both.
 */

import { useEffect, useRef } from 'react';

import { FRAMES_PER_SECOND } from '../../lib/frameClock';
import { tagOf } from '../../lib/version';
import { useFrameRate, useReducedMotion } from '../../state/motion';
import { usePreferences } from '../../state/preferences';
import { millisecondsOf, turnFrames } from './wordmarkTurn';

/** How many stacked copies make the extruded edge. */
const DEPTH = 10;

/** The product name. ⚠ A brand, so it is not translated. */
const NAME = 'Freally Wavelyne';

/**
 * What the layer at `depth` is painted in.
 *
 * ⚠ **Mixed toward the depth colour rather than faded with `opacity`.** Ten
 * translucent copies stacked in Z show through one another and the whole mark
 * turns milky; mixing toward `--wordmark-depth` keeps every layer opaque, so the
 * back of the extrusion goes genuinely dark instead of going see-through.
 */
function layerColour(depth: number): string {
  // The lit face.
  if (depth === 0) return 'var(--wordmark-face)';
  // The shoulder immediately behind it, at full brand green.
  if (depth === 1) return 'var(--wordmark-shoulder)';
  // The body, falling away — into the ground in the dark, into the icon's
  // deep green in daylight (the Freally UI kit's `--wordmark-depth`).
  const lit = Math.round(100 - ((depth - 1) / DEPTH) * 82);
  return `color-mix(in srgb, var(--wordmark-shoulder) ${lit}%, var(--wordmark-depth))`;
}

export function SpinningWordmark({ version }: { readonly version: string }) {
  const spin = useRef<HTMLSpanElement>(null);
  const reduced = useReducedMotion();
  const frameRate = useFrameRate();
  // ⚠ Read so the turn is said again when Quick halves its length (`--duration-wordmark`).
  const speed = usePreferences((state) => state.motion.speed);

  // ⛔⛔ TASK-679D: the turn, sixty steps a second (see the header).
  useEffect(() => {
    const element = spin.current;
    if (
      element === null ||
      reduced ||
      frameRate === 'display' ||
      typeof element.animate !== 'function'
    ) {
      return undefined;
    }
    // ⚠ The turn's length is the stylesheet's token, so Quick and the tokens stay in charge.
    const duration = millisecondsOf(
      getComputedStyle(element).getPropertyValue('--duration-wordmark'),
    );
    const frames = turnFrames(FRAMES_PER_SECOND, duration);
    if (frames.length === 0) return undefined;
    const turning = element.animate(frames, { duration, iterations: Infinity });
    // ⚠ Said to the stylesheet, which stands its own turn down (`shell.css`).
    element.dataset.turn = 'stepped';
    return () => {
      turning.cancel();
      delete element.dataset.turn;
    };
  }, [reduced, frameRate, speed]);

  /**
   * ⛔ **The tag, as the release is cut under it** (`v1.0.0-rc.2`). Since the
   * merge the ladder's tag is the version with a `v` in front (the shelved
   * `v1.0.0RC` spelling is refused). ⚠ `src/lib/version.test.ts` drives `tagOf`
   * against `scripts/lib/version.mjs`, so the titlebar and the tag a release is
   * cut under cannot drift apart.
   */
  const tag = tagOf(version);

  return (
    <div
      className="wavelyne-wordmark"
      // ⚠ The accessible name carries the version too, so a screen reader gets
      // the build without the ten decorative copies being read out.
      aria-label={`${NAME} ${tag}`}
      role="img"
      // ⚠ A brand and a build read left to right in every language — in
      // Arabic the version would otherwise land on the far side of the name.
      dir="ltr"
      data-testid="spinning-wordmark"
    >
      <span className="wavelyne-wordmark__spin" ref={spin}>
        {/* ⛔ **Back to front**, so the painter's order matches the depth order.
            Emitted face-first, the nearest layer is drawn first and every layer
            behind it paints over the top — an extrusion pointing the wrong way. */}
        {Array.from({ length: DEPTH }, (_, index) => DEPTH - 1 - index).map((depth) => (
          <span
            key={depth}
            className="wavelyne-wordmark__layer"
            // ⚠ **The stack is built here rather than in CSS** because there is
            // one declaration per layer and it is arithmetic, not design: a
            // `:nth-child` rule per layer would be ten near-identical blocks to
            // keep in step with `DEPTH`.
            // ⚠ The front two are styled separately in CSS — they carry the glow
            // — and this is how they say which they are.
            data-depth={depth}
            style={{ transform: `translateZ(${-depth}px)`, color: layerColour(depth) }}
            aria-hidden="true"
          >
            {NAME}
            {/* ⚠ **Inside every layer, so it is part of the same solid.** One
                copy laid over the top would sit flat while the name turned
                behind it — a label stuck to the screen in front of a rotating
                object, which is worse than not showing it at all. */}
            <span className="wavelyne-wordmark__version">{tag}</span>
          </span>
        ))}
      </span>
    </div>
  );
}
