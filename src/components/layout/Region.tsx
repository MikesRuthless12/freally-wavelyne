/**
 * A region's shell: a header with its glyph and name, and its contents below.
 *
 * ⚠ **The empty state belongs to the contents, not to the shell.** `prd.md` § 8
 * requires one per screen, and every region's contents draw their own — the
 * mixer's, the editor's, the rack's. `children` is required: `contentFor` is
 * total over `DetachableId`, so a region with nothing to put in it is a compile
 * error rather than a shell with a placeholder in it.
 *
 * ⛔ **Every region scrolls inside itself and the window never does.** A DAW
 * window is a fixed frame with resizable regions. `min-height: 0` is what stops
 * a flex child refusing to shrink below its content and pushing the frame open
 * instead — the single most common reason a "fixed" layout starts scrolling.
 *
 * ⚠ **The region decides its own mount**, from `show`, rather than the frame
 * doing it with a `&&`. § F-22 says panels show and hide with the cut, and an
 * exit animation needs the element to outlive the decision to remove it — which
 * a conditional in the parent cannot give it.
 */

import { useTranslation } from 'react-i18next';

import { Glyph } from '../glyphs/Glyph';
import type { GlyphName } from '../glyphs/geometry';
import { useCut } from '../motion/useCut';
import { popOutPanel } from '../../state/layout';
import type { DetachableId, SplitId } from '../../state/preferences';

/**
 * Which stored dimension sizes a region — see `SPLIT_IDS`: every split but the explorer's, which
 * the frame's left column takes (`--explorer-width`).
 */
export type RegionSize = Exclude<SplitId, 'explorer'>;

export function Region({
  glyph,
  title,
  hint,
  testId,
  size,
  show = true,
  detach,
  children,
}: {
  glyph: GlyphName;
  title: string;
  /**
   * ⛔ **Which region this is, so it can be detached** — TASK-063A, FR-008.
   *
   * ⚠ `undefined` inside a window that is already detached — see
   * `PanelWindow`. Every region in the application window can be sent to one,
   * the arrangement included — ⚠ all but the stage, the sheets and the lessons
   * (TASK-372, TASK-390, TASK-401: `DETACHABLE_IDS`).
   */
  detach?: DetachableId | undefined;
  /**
   * One sentence saying what this panel is **for**.
   *
   * ⛔ What it is for, never what is in it. A hint describing the contents goes
   * stale the moment they change; "The timeline — every track, clip and
   * automation lane in the project" is as true of an empty project as of a full
   * one.
   */
  hint: string;
  testId: string;
  /** Which stored dimension sizes this region. Regions without one take what is left. */
  size?: RegionSize | undefined;
  /** Is this region showing? */
  show?: boolean;
  children: React.ReactNode;
}) {
  const { t } = useTranslation();
  // ⛔ **A panel cuts in its own time, not a moment's** — owner, 2026-09-06:
  // *"the mixer needs to hide and show faster."* ⚠ Since 2026-10-06 that time
  // is the Freally timing table's `panel.show` / `panel.hide`, which its
  // interface sound lasts exactly as long as. See `--duration-panel-show`.
  const cut = useCut(show, 'panel');

  if (!cut.rendered) return null;

  const contents = (
    <>
      {/* ⛔ `data-fluid-row` marks a row that must meet its container's edge.
          `resize.spec.ts` sweeps every element carrying it at eight widths, so
          a new toolbar joins the no-gutter gate by existing rather than by
          somebody remembering to add it to a list. */}
      {/* ⛔ **No `data-hint` here.** It is on the `<section>` below, so the
          whole region answers with it — see the note there. */}
      <header data-fluid-row className="wavelyne-region-header">
        <Glyph name={glyph} size={14} />
        <h2 className="wavelyne-region-title" title={title}>
          {title}
        </h2>
        {/* ⛔ **Detach this region into its own window** — TASK-063A, FR-008.
            ⚠ In the header rather than the titlebar, because it belongs to the
            region it moves — and a producer looking for "get this out of my
            way" looks at the thing that is in the way. ⛔ Since TASK-398B a
            panel's window becomes its remembered home (`popOutPanel`). */}
        {detach !== undefined && (
          <button
            type="button"
            className="wavelyne-region-detach"
            data-testid={`detach-${detach}`}
            title={t('panels.detach')}
            aria-label={t('panels.detach')}
            onClick={() => {
              popOutPanel(detach);
            }}
          >
            ⇱
          </button>
        )}

        {/* ⛔ The stretch that takes the leftover width. § F-35: no fixed pixel
            width on anything that can be the last item in a row — the gutter,
            every time. */}
        <span className="wavelyne-region-fill" aria-hidden="true" />
      </header>

      <div className="wavelyne-region-body">{children}</div>
    </>
  );

  // ⚠ Two branches rather than one element with a computed class. § F-22's
  // reduced-motion path is a *different tree*, and this is what that looks like
  // in code — there is no `.wavelyne-cut` in the reduced branch at all, so the mask
  // layer cannot be mounted-but-not-animated. It is also what
  // `classes.defined.test.ts` can see: a class assembled in a ternary is
  // invisible to it and both would be reported as unused.
  if (cut.className === 'wavelyne-fade') {
    return (
      <section
        aria-label={title}
        data-testid={testId}
        data-size={size}
        data-cut={cut.direction}
        // ⛔ **The whole region carries its name, not just the header.** The
        // status bar was silent everywhere except directly over a region's
        // titlebar, so a producer inside the mixer had no idea what they were
        // inside of. `closest` finds this from anywhere in the body.
        data-region={title}
        // ⛔ **And its hint, for the same reason and it was the same bug.**
        // Owner's report, 2026-08-26, with two screenshots: over the title the
        // bar read "The timeline — every track, clip and automation lane in the
        // project", and one pixel below it read "Ready. Point at anything to
        // find out what it does." ⚠ `hintFrom` uses `closest`, so a control
        // inside the region with a hint of its own still wins — this is the
        // fallback for the region's whole body, not a new answer over the top
        // of one.
        data-hint={hint}
        className="wavelyne-region wavelyne-fade"
      >
        {contents}
      </section>
    );
  }

  return (
    <section
      aria-label={title}
      data-testid={testId}
      data-size={size}
      data-cut={cut.direction}
      // ⛔⛔ **A panel's wipe runs on the timing table's `panel.show` /
      // `panel.hide`**, which `motion.css` selects by this attribute — the same
      // way Settings writes `data-modal-cut`. ⚠ On THIS branch, the wipe's: it
      // sat on the fade's for a whole release, where every duration is zero, so
      // no panel ever matched and each one wiped on `--duration-cut` while its
      // sound ran longer (`region.cut.test.tsx`).
      data-panel-cut="true"
      // ⛔ See the other branch: the region names itself, and says what it is
      // for, so the status bar can answer both from anywhere within it.
      data-region={title}
      data-hint={hint}
      className="wavelyne-region wavelyne-cut"
    >
      {contents}
    </section>
  );
}
