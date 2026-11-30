/**
 * The product name and its build, an extruded mark in the titlebar (turning on its Y axis from
 * 2026-09-16; standing still, facing front, since 2026-11-22: see the last section).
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
 * ## ⛔⛔ AND SINCE 2026-11-22 IT STANDS STILL, FACING FRONT
 *
 * ▶ TASK-679O, the fleet's rule (the owner, 2026-11-22, on Freally File Manager: *"if it costs
 * that much of the cpu core plus some gpu, let's ensure we stop that as a global rule on all my
 * apps"*; *"The family's turning wordmark stands still, facing front"*). The turn ran for as long
 * as the app was open: TASK-679D measured it, with the status strip's mark, as most of the idle
 * window's cost, and every other program on the machine paid for it. So the name keeps its
 * extrusion and its build and turns no more: square to the viewer, the pose reduced motion always
 * held. `SpinningWordmark.test.tsx` and `styles/still.test.ts` hold it.
 */

import { tagOf } from '../../lib/version';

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
      <span className="wavelyne-wordmark__spin">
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
