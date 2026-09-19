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

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { observeScale } from '../../lib/uiScale';
import {
  PANELS,
  useCentreView,
  usePanelSize,
  useShownPanels,
  useViewport,
} from '../../state/layout';

import { Arrangement } from '../arrangement/Arrangement';
import { SessionRewind } from '../history/SessionRewind';
import { FloatingPrompter } from '../lyrics/PrompterView';
import { TransportBar } from '../transport/TransportBar';

import { Region } from './Region';
import { contentFor } from './regionContent';
import { Splitter } from './Splitter';

/** The translated name of a region, from the one descriptor table. */
function useRegionNames(): Record<string, string> {
  const { t } = useTranslation();
  return Object.fromEntries(PANELS.map((panel) => [panel.id, t(panel.labelKey)]));
}

/**
 * The translated one-line description of a region, from the same table.
 *
 * ⚠ A second `Object.fromEntries` over the same list rather than one pass
 * building `{ name, hint }` pairs. The two are consumed in different places —
 * the name goes to four splitters as well as to the regions — and a single map
 * of objects makes every call site index twice to reach a string.
 */
function useRegionHints(): Record<string, string> {
  const { t } = useTranslation();
  return Object.fromEntries(PANELS.map((panel) => [panel.id, t(panel.hintKey)]));
}

export function AppFrame() {
  const { t } = useTranslation();
  const shown = useShownPanels();
  // ⚠ Which of the two views the centre can actually draw — see
  // `useCentreView`, which is `centreView` with a detached rack folded in.
  const centreView = useCentreView();
  const names = useRegionNames();
  const hints = useRegionHints();
  const frame = useRef<HTMLElement>(null);
  const setWidth = useViewport((state) => state.setWidth);

  // ⚠ The four stored sizes reach CSS as custom properties on this element
  // rather than as inline `width`/`height` on each region. One place publishes
  // them, the stylesheet decides what they mean, and a region's sizing rule
  // stays in the stylesheet with every other sizing rule.
  const sizes = {
    '--explorer-width': `${usePanelSize('explorer')}px`,
    '--room-width': `${usePanelSize('room')}px`,
    '--editor-height': `${usePanelSize('editor')}px`,
    '--mixer-height': `${usePanelSize('mixer')}px`,
  } as React.CSSProperties;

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
    <main ref={frame} style={sizes} data-testid="app-frame" className="wavelyne-frame">
      <div className="wavelyne-frame-body">
        {leftColumn && (
          <>
            <div className="wavelyne-column">
              {shown.explorer && (
                <Region
                  glyph="fileExplorer"
                  title={names.explorer ?? ''}
                  hint={hints.explorer ?? ''}
                  testId="region-explorer"
                  detach="explorer"
                >
                  {/* ⛔ **Through `contentFor`, exactly as the editor and the
                      mixer are** — so a detached File Explorer draws the same
                      Plugins tab as the one inside the window. A second
                      implementation would be a panel that is the real one in
                      one window and a stale near-copy in the other. */}
                  {contentFor('explorer')}
                </Region>
              )}
            </div>
            <Splitter
              id="explorer"
              orientation="vertical"
              grows="start"
              label={names.explorer ?? ''}
            />
          </>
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
          {/* ⛔⛔ **ONE CENTRE, TWO VIEWS, AND EXACTLY ONE OF THEM AT A TIME.**

              ▶ Owner, 2026-09-16: *"ensure that the patterns and the arrangement
              view replace each other"*. The rack used to live under the File
              Explorer in the left column, in a strip too short to read a
              pattern in; the timeline is the surface it belongs beside, not
              beneath.

              ⚠ **The arrangement still has no HIDE button**, and the comment above
              still holds. `centreView` is a switch: pressing *Patterns* puts
              the rack here and pressing *Arrangement* puts the timeline back.
              Neither press can leave a producer with nowhere to put a clip,
              which is the thing that rule protects. */}
          {centreView === 'arrangement' ? (
            <Region
              glyph="arrangement"
              title={t('regions.arrangement')}
              hint={t('regions.arrangementHint')}
              testId="region-arrangement"
              detach="arrangement"
            >
              <Arrangement />
              {/* ⛔ **A second timeline — of the SESSION, not the song.** It sits
                  under the arrangement it rebuilds, collapsed until it is asked
                  for — TASK-063, FR-024, § F-10. */}
              <SessionRewind />
            </Region>
          ) : (
            <Region
              glyph="patterns"
              title={names.patterns ?? ''}
              hint={hints.patterns ?? ''}
              testId="region-patterns"
              detach="patterns"
            >
              {/* ⚠ **`contentFor('patterns')` is the whole point of this line.**
                  `RoomPanel` was written, tested and reachable by nobody because
                  its `Region` passed no children — the FIFTEENTH recorded
                  instance in this project of a mechanism that is correct with
                  nothing calling it. ▶ A panel with no caller looks exactly
                  like a panel that is switched off. */}
              {contentFor('patterns')}
            </Region>
          )}
          {/* ⚠ The splitter unmounts at once while the region wipes out. A
              6 px line fading is not a gesture anybody reads, and animating it
              would leave a hairline floating over the space its panel used to
              occupy. */}
          {shown.editor && (
            <Splitter id="editor" orientation="horizontal" grows="end" label={names.editor ?? ''} />
          )}
          <Region
            glyph="pianoRoll"
            title={names.editor ?? ''}
            hint={hints.editor ?? ''}
            testId="region-editor"
            detach="editor"
            size="editor"
            show={shown.editor}
          >
            {/* ⛔ **The piano roll** — TASK-055. The region was an empty shell
                through four phases; this is what fills it. ⚠ Through
                `contentFor`, so a detached editor window draws the same thing
                from the same place — TASK-063A. */}
            {contentFor('editor')}
          </Region>
        </div>

        {shown.room && (
          <Splitter id="room" orientation="vertical" grows="end" label={names.room ?? ''} />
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
            check that can see this. */}
        <Region
          glyph="room"
          title={names.room ?? ''}
          hint={hints.room ?? ''}
          testId="region-room"
          detach="room"
          size="room"
          show={shown.room}
        >
          {contentFor('room')}
        </Region>
      </div>

      {shown.mixer && (
        <Splitter id="mixer" orientation="horizontal" grows="end" label={names.mixer ?? ''} />
      )}
      {/* ⚠ The first region with something in it. Every other one still
          renders its honest empty state until the phase that fills it. */}
      <Region
        glyph="mixer"
        title={names.mixer ?? ''}
        hint={hints.mixer ?? ''}
        testId="region-mixer"
        detach="mixer"
        size="mixer"
        show={shown.mixer}
      >
        {contentFor('mixer')}
      </Region>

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
    </main>
  );
}
