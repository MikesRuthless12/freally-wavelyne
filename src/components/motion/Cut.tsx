/**
 * § F-22 — **the cut**, and the only implementation of it in Wavelyne.
 *
 * ⛔ Every panel show and hide and the Settings modal's open and close come
 * through `useCut`, and the theme swap rides `CutSweep` below. A second wipe
 * somewhere else is how an application ends up with two signatures and neither
 * of them recognisable — `motion.cut.test.tsx` fails the build on one.
 *
 * ⚠ **There is deliberately no `<Cut>` wrapper component.** There was, and it
 * caused a real bug: `.wavelyne-cut` sets `mask-image`, which **creates a stacking
 * context**, so a modal wrapped in it had its `z-index: 50` scrim trapped inside
 * that context and the layout's splitters — `position: relative; z-index: 1` —
 * painted straight over the dialog. Found by `settings.spec.ts`, which could not
 * click a tab because a 6 px splitter was in front of it.
 *
 * Every consumer applies the class to **its own** element instead, which is what
 * all three real cases need anyway: a region is a flex child sized by a selector
 * on its parent, and a modal is a positioned overlay. `useCut` is the one
 * implementation; a wrapper was an assumption about shape.
 *
 * ⛔ **Reduced motion is a different tree, not a shorter duration.** Under the
 * setting the wipe layer and the blade are **never mounted**: `useCut` hands its
 * consumer the cross-fade class and `<CutSweep>` renders nothing at all.
 * Shortening the animation would still move a blade across the screen, just
 * briefly — which is exactly what makes somebody with a vestibular disorder ill.
 */

import { useReducedMotion } from './useCut';

/**
 * The full-screen sweep the theme swap rides on.
 *
 * ⛔ Renders **nothing** under reduced motion. The theme still changes; it
 * simply changes without a blade crossing the screen.
 */
export function CutSweep({ direction }: { direction: 'in' | 'out' }) {
  const reduced = useReducedMotion();
  if (reduced) return null;
  return (
    <div className="wavelyne-sweep" aria-hidden="true" data-testid="cut-sweep">
      <div className="wavelyne-blade" data-cut={direction} />
    </div>
  );
}
