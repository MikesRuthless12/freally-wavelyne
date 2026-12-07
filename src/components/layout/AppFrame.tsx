/**
 * The application frame — `product-vision.md` § Layout system, as a grid.
 *
 * ```
 * ┌──────────────────────────────────────────────────────────┐
 * │ Titlebar                                                  │
 * ├────────┬───────────────────────────────────────┬─────────┤
 * │  File  │                                       │         │
 * │Explorer│        Arrangement                    │  Room   │
 * │ ───────├───────────────────────────────────────┤         │
 * │  Gen-  │        Editor                         │         │
 * │erators │                                       │         │
 * ├────────┴───────────────────────────────────────┴─────────┤
 * │ Mixer                                                     │
 * └──────────────────────────────────────────────────────────┘
 * ```
 *
 * ⛔ **A DAW window is a fixed frame with resizable regions, not a scrolling
 * document.** Every region has `min-height: 0` and scrolls inside itself; the
 * page never scrolls, which is what `index.css` already enforces and what the
 * locale sweep's horizontal-overflow assertion checks in eighteen languages.
 *
 * ⚠ **Columns are `<width>px` and the centre is `1fr`.** That is § F-35's
 * point applied to the frame: the space a resize adds goes to the arrangement,
 * which is the thing a producer wants more of, rather than being distributed
 * evenly or — worst — left at the right-hand end as a gutter.
 *
 * ⛔ **This element owns `--ui-scale` and nothing else writes it.** The
 * `ResizeObserver` is here because this is the one element whose width means
 * "how much room the interface has"; the window's own width includes chrome
 * that is not ours.
 */

import { useEffect, useLayoutEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { observeScale } from '../../lib/uiScale';
import { regionMeta, useShownPanels, useViewport, type RegionId } from '../../state/layout';
import { usePanels } from '../../state/panels';
import { SPLIT_IDS, isDetachable, usePreferences, type SplitId } from '../../state/preferences';

import { FloatingPrompter } from '../lyrics/PrompterView';
import { TransportBar } from '../transport/TransportBar';
import { FloatingGrade } from '../../score/components/Grade/GradePanel';

import { Region, type RegionSize } from './Region';
import { contentFor } from './regionContent';
import { Splitter } from './Splitter';

/**
 * ⛔ **One region of the frame, drawn entirely from its id.**
 *
 * ▶ The glyph, the name and the hint come from `regionMeta` and the contents
 * from `contentFor` — the two tables `PanelWindow` draws a detached region
 * from. A second implementation would be a panel that is the real one in one
 * window and a stale near-copy in the other.
 *
 * ⛔ **And it cannot be drawn empty** — see the room's note below for what one
 * `Region` without children cost.
 */
function FrameRegion({
  id,
  ...placement
}: {
  readonly id: RegionId;
  readonly size?: RegionSize | undefined;
  readonly show?: boolean;
}) {
  const { t } = useTranslation();
  const meta = regionMeta(id);
  return (
    <Region
      glyph={meta.glyph}
      title={t(meta.labelKey)}
      hint={t(meta.hintKey)}
      testId={`region-${id}`}
      // ⚠ Every region but the stage, the sheets and the lessons can be a window of
      // its own (`DETACHABLE_IDS`).
      detach={isDetachable(id) ? id : undefined}
      {...placement}
    >
      {contentFor(id)}
    </Region>
  );
}

/** The custom property each stored size is published as. */
const SIZE_PROPERTIES: Readonly<Record<SplitId, string>> = {
  explorer: '--explorer-width',
  room: '--room-width',
  editor: '--editor-height',
  mixer: '--mixer-height',
  stage: '--stage-height',
  patterns: '--patterns-height',
  sheets: '--sheets-height',
  lessons: '--lessons-width',
  finalcheck: '--finalcheck-height',
};

function publishSizes(element: HTMLElement, sizes: Readonly<Record<SplitId, number>>): void {
  for (const id of SPLIT_IDS) element.style.setProperty(SIZE_PROPERTIES[id], `${sizes[id]}px`);
}

export function AppFrame() {
  const { t } = useTranslation();
  const shown = useShownPanels();
  // ⚠ Whether the timeline is out in a window of its own: the rack over it then
  // takes the centre's room rather than holding a band over nothing.
  const arrangementAway = usePanels((state) => state.away.arrangement);
  const frame = useRef<HTMLElement>(null);
  const setWidth = useViewport((state) => state.setWidth);

  /** A region's translated name, for the splitter that resizes it. */
  const nameOf = (id: SplitId): string => t(regionMeta(id).labelKey);

  // ⚠ The five stored sizes reach CSS as custom properties on this element
  // rather than as inline `width`/`height` on each region. One place publishes
  // them, the stylesheet decides what they mean, and a region's sizing rule
  // stays in the stylesheet with every other sizing rule.
  //
  // ⛔ **Written to the element, not rendered.** A splitter drag stores a new
  // size on every pixel, and as a `style` prop each one re-rendered this frame
  // and every region in it. A layout effect publishes them before the first
  // paint, exactly as the render did, and the subscription keeps them current
  // without React.
  useLayoutEffect(() => {
    const element = frame.current;
    if (element === null) return;
    publishSizes(element, usePreferences.getState().panelSizes);
    return usePreferences.subscribe((state, previous) => {
      if (state.panelSizes !== previous.panelSizes) publishSizes(element, state.panelSizes);
    });
  }, []);

  useEffect(() => {
    const element = frame.current;
    if (element === null) return;
    return observeScale(element);
  }, []);

  useEffect(() => {
    const element = frame.current;
    if (element === null) return;
    // ⚠ A second, separate observer for the *width* rather than reusing the
    // scale one. They answer different questions — "how big should a control
    // be" and "what still fits" — and the scale observer defers while a drag is
    // in progress, which the collapse rules must not.
    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (entry !== undefined) setWidth(entry.contentRect.width);
    });
    observer.observe(element);
    setWidth(element.getBoundingClientRect().width);
    return () => {
      observer.disconnect();
    };
  }, [setWidth]);

  // ⛔⛔ **THE LEFT COLUMN IS THE FILE EXPLORER, AND NOTHING ELSE.**
  //
  // ⚠ It held the Pattern Rack too, from OWNER-B3 until the rack moved to the
  // centre on 2026-09-16. ⛔ This line still said `shown.explorer || shown.patterns`
  // afterwards, and `panels.patterns` defaults to **true** — so the column drew
  // itself with no child in it. Below 980 CSS px, where the explorer collapses,
  // or for anybody who simply hid the explorer, that is a **280 px empty gutter
  // beside the arrangement and a splitter that resizes nothing**, for the rest
  // of the session. Which is word for word what the comment that used to be
  // here warned against.
  const leftColumn = shown.explorer;

  return (
    // ⚠ `<main>`, not a `<div>`: this is the application's main landmark, and
    // the one region a screen-reader user jumps to. It also gives the locale
    // sweep something to measure that contains translated prose and no control
    // whose label depends on the theme.
    <main ref={frame} data-testid="app-frame" className="wavelyne-frame">
      <div className="wavelyne-frame-body">
        {leftColumn && (
          <>
            <div className="wavelyne-column">
              <FrameRegion id="explorer" />
            </div>
            <Splitter
              id="explorer"
              orientation="vertical"
              grows="start"
              label={nameOf('explorer')}
            />
          </>
        )}

        {/* ⛔⛔ **THE LESSONS, A COLUMN OF THEIR OWN LEFT OF THE CENTRE** — Phase
            M5, TASK-401 (TASK-400's answer, owner 2026-11-04: *"A Lessons panel
            of its own, like the Stage and Sheets"*), hidden until asked for.
            ⚠ **Why here, and why a column:** a lesson is text read alongside
            the music, and text reads in a measure, not in a band as wide as the
            window — so it stands beside the centre, sized by its width, where
            Freally Handscore's lesson panel stood beside its stage. ⚠ Right of
            the File Explorer's column (that one is where a producer FETCHES
            things, and stays the window's edge) and left of the centre, so the
            stage the lesson drives and the timeline it plays stay in view. */}
        <FrameRegion id="lessons" size="lessons" show={shown.lessons} />
        {shown.lessons && (
          <Splitter id="lessons" orientation="vertical" grows="start" label={nameOf('lessons')} />
        )}

        <div className="wavelyne-centre">
          {/* ⛔ **The transport moved here in Phase 4**, as `AppFrame` said it
              would when it lived above the mixer rack. It belongs to the
              application rather than to any one panel, and it sits over the
              arrangement because that is the surface it drives — and because
              the mixer is a panel a producer can hide, which would have taken
              Play with it. */}
          <TransportBar />

          {/* ⚠ **The arrangement has no SHOW/HIDE button and it does detach**,
              and those are two different things. Hiding it would leave a DAW
              with nowhere to put a clip, so it stays out of the titlebar's row
              — but *"i want the arrangment view to be able to pop out ... i mean
              detach from the app"* (owner, 2026-09-02) is about moving it to
              another display, which is what a producer with two screens wants
              for the timeline before anything else. See `ARRANGEMENT_REGION`. */}
          {/* ⛔⛔ **THE RACK DOCKS ABOVE THE ARRANGEMENT, AS FL STUDIO'S CHANNEL
              RACK SITS** — TASK-398B/C (owner, 2026-10-31: *"the pattern rack
              docks above the arrangement just like FL Studio's"*).

              ▶ From 2026-09-16 the two replaced each other in the centre (a
              switch, `centreView`, retired with this); before that the rack
              was a strip under the File Explorer, too short to read a pattern
              in. Now both show: the rack a compact band of its own height, a
              splitter, and the timeline taking the rest.

              ⚠ **The arrangement still has no HIDE button**, and the comment
              above still holds: the rack's toggle shows and hides the rack and
              nothing else, so no press can leave a producer with nowhere to put
              a clip. ⚠ With the timeline out in its own window, the rack takes
              the room instead of a band over nothing. */}
          <FrameRegion
            id="patterns"
            size={arrangementAway ? undefined : 'patterns'}
            show={shown.patterns}
          />
          {shown.patterns && !arrangementAway && (
            <Splitter
              id="patterns"
              orientation="horizontal"
              grows="start"
              label={nameOf('patterns')}
            />
          )}
          <FrameRegion id="arrangement" />
          {/* ⛔⛔ **THE STAGE, UNDER THE ARRANGEMENT** — Phase M3, TASK-372 (PRD
              § 8.10: *"a view, beside the arrangement and the mixer"*). ⚠ A band
              between the timeline and the editor rather than a column: a grand
              seen from the front is wide, and the timeline stays in view above
              it, so its ruler's hover preview shows the stage at the tick under
              the pointer. Hidden until it is asked for — see `DEFAULTS.panels`. */}
          {shown.stage && (
            <Splitter id="stage" orientation="horizontal" grows="end" label={nameOf('stage')} />
          )}
          <FrameRegion id="stage" size="stage" show={shown.stage} />
          {/* ⛔⛔ **THE SHEETS, UNDER THE STAGE AND OVER THE EDITOR** — Phase M4,
              TASK-390 (owner, 2026-11-02: *"a Sheets panel of its own, like the
              Stage"*), hidden until asked for. ⚠ **Why here:** the stage keeps
              its place right under the timeline, whose ruler's hover preview
              draws it; and a sheet is a read-only view of a track whose notes
              are edited in the piano roll (TASK-390: *"the sheet follows"*), so
              the sheets sit right over the editor that changes them. */}
          {shown.sheets && (
            <Splitter id="sheets" orientation="horizontal" grows="end" label={nameOf('sheets')} />
          )}
          <FrameRegion id="sheets" size="sheets" show={shown.sheets} />
          {/* ⚠ The splitter unmounts at once while the region wipes out. A
              6 px line fading is not a gesture anybody reads, and animating it
              would leave a hairline floating over the space its panel used to
              occupy. */}
          {shown.editor && (
            <Splitter id="editor" orientation="horizontal" grows="end" label={nameOf('editor')} />
          )}
          <FrameRegion id="editor" size="editor" show={shown.editor} />
        </div>

        {shown.room && (
          <Splitter id="room" orientation="vertical" grows="end" label={nameOf('room')} />
        )}
        {/* ⛔⛔ **THE ROOM'S CONTENT — AND IT WAS NOT HERE.**

            ⚠ **`RoomPanel` was written, tested and reachable by nobody.** This
            `Region` reserved the width, drew the title and the detach button,
            and passed **no children** — every other region on this screen hands
            it `contentFor(...)` and this one never did. So the whole of Phase 9
            was unreachable from the interface: no button to press, no code to
            copy, and the region's Phase 4 empty state still showing.

            ⛔ **That is the FIFTEENTH recorded instance in this project of a
            mechanism that is correct with nothing calling it** — and the
            fifteenth was TASK-101's own fix for the fourteenth, whose comment in
            `regionContent.tsx` says *"`RoomPanel` is that caller"*. It was; the
            caller just had no caller. ▶ Found by `room_no_broker.spec.ts`
            looking for `room-panel` in a built page, which is the only kind of
            check that can see this. ⚠ `FrameRegion` is what makes it
            structural: no region on this screen has a `children` to forget. */}
        <FrameRegion id="room" size="room" show={shown.room} />
      </div>

      {shown.mixer && (
        <Splitter id="mixer" orientation="horizontal" grows="end" label={nameOf('mixer')} />
      )}
      <FrameRegion id="mixer" size="mixer" show={shown.mixer} />

      {/* ⛔⛔ **THE FINAL CHECK, DOCKED IN** — Phase M6 (TASK-410's answer: *"like the Mixer"*).
          ⚠ A window of its own by default; docked back in, a band under the Mixer. */}
      {shown.finalcheck && (
        <Splitter
          id="finalcheck"
          orientation="horizontal"
          grows="end"
          label={nameOf('finalcheck')}
        />
      )}
      <FrameRegion id="finalcheck" size="finalcheck" show={shown.finalcheck} />

      {/* ⛔⛔ **§ F-14'S FLOATING PROMPTER, AND ITS ONLY MOUNT POINT** —
          TASK-119.

          ⛔ **Here rather than inside the arrangement**, and that is what makes
          § F-14's ⛔ *"never require the second window"* true: the large prompter
          has to be able to cover the whole frame, and it has to survive the
          arrangement being detached to another display. A layer mounted inside
          the region it covers would leave with it.

          ⚠ It draws nothing at all until the transport bar's button is pressed —
          `FloatingPrompter` reads the flag itself so this frame does not
          re-render its whole layout when a singer raises the words. */}
      <FloatingPrompter />

      {/* ⛔ **The hit-readiness grade's mount point** — TASK-364. A layer
          beside the floating prompter's, for its reasons: it reads the
          arrangement, so it sits over it rather than taking a column from it,
          and it reads its own flag so opening it re-renders nothing here. It
          draws nothing until View ▸ *Hit-readiness grade* is chosen. */}
      <FloatingGrade />
    </main>
  );
}
