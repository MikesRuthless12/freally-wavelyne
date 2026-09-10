/**
 * § F-35's scale factor — **one number, computed in one place.**
 *
 * ⛔ *"One factor, one place. A second scaling mechanism somewhere else is how
 * two controls in the same row end up different heights."* Nothing else in
 * Wavelyne may write `--ui-scale`, and `uiScale.test.ts` fails the build if
 * anything does.
 *
 * ## The two rates, and why there are two
 *
 * Geometry scales at the raw factor. **Type scales at a lower rate** —
 * `1 + (scale − 1) × 0.6` — because a knob that is 35 % bigger on a 4K display
 * looks right and a label that is 35 % bigger looks comical. Getting this wrong
 * is the thing that makes a scaled interface look like a zoomed screenshot.
 *
 * ## ⚠ The clamp is against the container, not the display
 *
 * OS scaling is already baked into the CSS pixel: a 150 % display reports a
 * narrower CSS width, so the factor comes out smaller on its own. Multiplying
 * by a device-pixel-ratio here would apply the OS's scaling twice and produce
 * controls nobody can use — § F-35's last "never".
 */

/** The width the interface was drawn at. At exactly this width the factor is 1. */
export const DESIGN_WIDTH = 1440;

/** Below this the layout reflows instead of shrinking further. */
export const MIN_SCALE = 0.85;

/** Above this a control stops growing — a 4K display does not want a 3 cm knob. */
export const MAX_SCALE = 1.35;

/**
 * How much of the geometry's growth type takes.
 *
 * ⚠ 0.6, from § F-35. At 1.0 the labels grow with the knobs and look absurd; at
 * 0 they stay put and look lost in the space around them.
 */
export const TYPE_RATE = 0.6;

/** The custom property everything derives from. ⛔ Written from here and nowhere else. */
export const SCALE_PROPERTY = '--ui-scale';

/** The type factor, published beside it so no component recomputes the 0.6. */
export const TYPE_SCALE_PROPERTY = '--ui-type-scale';

/** The scale factor for a container of this width. */
export function scaleFor(width: number): number {
  if (!Number.isFinite(width) || width <= 0) return 1;
  return Math.min(MAX_SCALE, Math.max(MIN_SCALE, width / DESIGN_WIDTH));
}

/** The type factor for a given geometry factor. */
export function typeScaleFor(scale: number): number {
  return 1 + (scale - 1) * TYPE_RATE;
}

/** Rounds to three places, so a resize does not rewrite the property on every sub-pixel. */
const quantise = (value: number): number => Math.round(value * 1000) / 1000;

/**
 * Publishes the factor for `width` onto `element`.
 *
 * ⚠ Returns whether anything changed, so the caller can skip the work a
 * `ResizeObserver` would otherwise do sixty times a second while the value is
 * identical.
 */
export function applyScale(element: HTMLElement, width: number): boolean {
  const scale = quantise(scaleFor(width));
  if (element.style.getPropertyValue(SCALE_PROPERTY) === String(scale)) return false;
  element.style.setProperty(SCALE_PROPERTY, String(scale));
  element.style.setProperty(TYPE_SCALE_PROPERTY, String(quantise(typeScaleFor(scale))));
  return true;
}

/**
 * How many drags are in progress.
 *
 * ⛔ **Counted, not a flag.** Two pointers can be down at once — a touch
 * screen, a pen and a mouse — and with a bare attribute the first to come up
 * cleared a lock the other one still held, so the window reflowed under a hand
 * that was still dragging. That is exactly the failure § F-35 forbids, arriving
 * by the mechanism meant to prevent it.
 */
let drags = 0;

/**
 * Holds the reflow for the length of a drag. ⚠ Pair every call with
 * `releaseReflow`.
 *
 * ⛔ **The attribute's name lives here and nowhere else.** `observeScale` below
 * is its only reader, so a drag surface that typed the string itself — the
 * transport scrub, the arrangement — could silently disable the guard by
 * getting a character wrong, and nothing would say so.
 *
 * @param kind what is being dragged, for `controls.css` to style against
 */
export function holdReflow(kind: 'control' | 'splitter'): void {
  drags += 1;
  document.body.setAttribute('data-dragging', kind);
}

/** Releases one drag's hold, and reflows once the last one is up. */
export function releaseReflow(): void {
  drags = Math.max(0, drags - 1);
  if (drags === 0) document.body.removeAttribute('data-dragging');
}

/** ⚠ Tests only — a case that ends mid-drag must not leak into the next. */
export function resetReflowForTest(): void {
  drags = 0;
  document.body.removeAttribute('data-dragging');
}

/**
 * Keeps `--ui-scale` in step with an element's width, and returns the
 * unsubscribe.
 *
 * ⚠ **Deferred while a pointer is down.** § F-35: *"never reflow mid-drag"*. A
 * knob under the hand that jumps because the window was resized behind it is a
 * value the user did not set, and in a DAW that is a parameter change they may
 * not notice until playback.
 */
export function observeScale(element: HTMLElement): () => void {
  let pending: number | undefined;

  const publish = (width: number) => {
    if (document.body.hasAttribute('data-dragging')) {
      pending = width;
      return;
    }
    pending = undefined;
    applyScale(element, width);
  };

  const observer = new ResizeObserver((entries) => {
    const entry = entries[0];
    if (entry !== undefined) publish(entry.contentRect.width);
  });
  observer.observe(element);

  const onPointerUp = () => {
    if (pending !== undefined) publish(pending);
  };
  window.addEventListener('pointerup', onPointerUp);

  applyScale(element, element.getBoundingClientRect().width);

  return () => {
    observer.disconnect();
    window.removeEventListener('pointerup', onPointerUp);
  };
}
