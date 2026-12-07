/**
 * ⛔ **What is inside each region — in ONE place** — TASK-063A, FR-008.
 *
 * ⛔ Build Philosophy §5: there must be exactly one function answering a
 * question two callers ask. Two callers ask this one — `AppFrame`, which draws
 * the regions inside the application window, and `PanelWindow`, which draws one
 * of them in a window of its own. A second copy would be a mixer that is the
 * real mixer in one window and a stale near-copy in the other, which is the
 * worst possible failure for a feature whose entire point is that the detached
 * panel IS the panel.
 *
 * ⚠ **A function, not a component** — a relic of `Region`'s old
 * `children ?? …` placeholder, which a component element (never nullish) would
 * have hidden. That placeholder is gone: `Region` requires its children, and
 * the `never` arm at the bottom of this switch is what guarantees there are
 * some.
 */

import { lazy, Suspense } from 'react';

import { Arrangement } from '../arrangement/Arrangement';
import { Editor } from '../editors/Editor';
import { ExplorerPanel } from '../explorer/ExplorerPanel';
import { MixerRack } from '../mixer/MixerRack';
import { PatternRack } from '../patterns/PatternRack';
import { RoomPanel } from '../room/RoomPanel';
import { SessionRewind } from '../history/SessionRewind';
import { PrompterView } from '../lyrics/PrompterView';
import { StagePanel } from '../../stage/StagePanel';

import type { RegionId } from '../../state/layout';

/**
 * ⛔ **The Sheets panel, loaded when it is first shown** (EFF#18): hidden by default, its tray,
 * desk, reader and stylesheet never ride the cold start (`components/sheets/lazy.test.ts`). ⚠ Its
 * keys' door (`sheets/reader.ts`) stays with the window: the shortcut table calls it.
 */
const SheetsPanel = lazy(() =>
  import('../sheets/SheetsPanel').then((module) => ({ default: module.SheetsPanel })),
);

/**
 * ⛔ **The Lessons panel, loaded when it is first shown** (TASK-401), by the Sheets panel's rule:
 * hidden by default, so its course map, day player and reader never ride the cold start.
 */
const LessonsPanel = lazy(() =>
  import('../lessons/LessonsPanel').then((module) => ({ default: module.LessonsPanel })),
);

/**
 * ⛔ **The Final check window, loaded when it is first shown** (Phase M6), by the Sheets panel's
 * rule: hidden by default, so its tables, chart and report writer never ride the cold start.
 */
const FinalCheckPanel = lazy(() =>
  import('../finalcheck/FinalCheckPanel').then((module) => ({ default: module.FinalCheckPanel })),
);

export function contentFor(id: RegionId): React.ReactNode {
  // ⚠ A switch rather than a lookup table, so a `DetachableId` added without
  // contents is a compile error at the `default` rather than a silent
  // `undefined` — the same reason the locale gate exists.
  switch (id) {
    // ⛔⛔ **THE ARRANGEMENT, IN A WINDOW OF ITS OWN** — owner instruction,
    // 2026-09-02: *"i want the arrangment view to be able to pop out ... i mean
    // detach from the app"*.
    //
    // ⛔ **`AppFrame` draws this arm too**, because *"this is the same region,
    // not a copy of it"* — a second arrangement would be the real timeline in
    // one window and a stale near-copy in the other, which is the worst failure
    // a detached view can have.
    //
    // ⛔ **`SessionRewind` is a second timeline — of the SESSION, not the
    // song.** It sits under the arrangement it rebuilds, collapsed until it is
    // asked for — TASK-063, FR-024, § F-10.
    case 'arrangement':
      return (
        <>
          <Arrangement />
          <SessionRewind />
        </>
      );
    case 'editor':
      // ⛔ **The piano roll, the drum grid and the audio editor** — whichever
      // the selected clip routes to. See `editors/routing.ts`.
      return <Editor />;
    case 'mixer':
      return <MixerRack />;
    // ⛔⛔ **THE PATTERN RACK** — OWNER-B3. ▶ Here rather than drawn inline by
    // `AppFrame`, for the reason every other region is: a detached rack must be
    // THE rack, not a second one that goes stale.
    case 'patterns':
      return <PatternRack />;
    // ⛔⛔ **THE FILE EXPLORER PANEL — AND IT IS NOT A TAB.**
    //
    // ▶ This read *"the File Explorer's Plugins tab … the explorer will grow
    // more tabs (files, samples, presets)"* until EXP-06. That is exactly the
    // model the owner ruled against on 2026-08-29 and that
    // `build-explorer-prompts.md` § 0 exists to replace: **destinations you
    // navigate to, not views of one thing.** The tabs were never built, so the
    // strip was never there to remove — but the name and the comment went on
    // promising it, which is how a decision quietly comes back.
    //
    // ⚠ **What it holds, in order:** the scan status, the navigable
    // `Browser`, and the `PreviewPlayer` **below and outside it** — § 4A, so
    // Back does not unmount the thing making the sound.
    case 'explorer':
      return <ExplorerPanel />;
    // ⛔⛔ **THE ROOM, AT LAST — TASK-101.**
    //
    // ⚠ This read *"the room is still an empty shell; the region's own empty
    // state is what it shows, and it is honest"* from Phase 4 until 2026-09-05.
    // It was honest and it is no longer true: `room_code_make` has been a
    // registered, gated command since TASK-100 with **nothing on the page
    // calling it**, and `RoomPanel` is that caller.
    //
    // ⛔ `generators` is still gone entirely — see `PANEL_IDS` — rather than
    // drawing a promise.
    case 'room':
      return <RoomPanel />;
    // ⛔⛔ **THE PROMPTER ON THE SINGER'S OWN SCREEN — TASK-119, § F-14.**
    //
    // ▶ § F-14's third display mode: *"a detached window for a second display"*.
    //
    // ⛔ **It needed no new channel, and that is why it was safe to build.**
    // This product grants no Tauri capabilities and `app.emit` reaches nobody —
    // `state/windows.ts` records the event version being written, wired,
    // unit-tested green and doing nothing at all in the shipped binary. What
    // this window gets instead is `connectWindows`, which every window runs and
    // which takes an unconditional `watchMeters()`: the transport tick rides
    // that snapshot and `apply()` hands this window the selected track. ⚠ Had
    // the tick needed an event, the honest answer would have been to ship the
    // two modes that work and say so.
    case 'prompter':
      return <PrompterView mode="window" />;
    // ⛔⛔ **THE STAGE — Phase M3, TASK-372, PRD § 8.10.** Handscore's 3D stage,
    // following one MIDI track on Wavelyne's transport. ⚠ The application
    // window's alone: it is never a window of its own (`DETACHABLE_IDS`), and
    // three loads when it first opens, not before (`stage/open.ts`).
    case 'stage':
      return <StagePanel />;
    // ⛔⛔ **THE SHEETS — Phase M4, TASK-390's answer (owner, 2026-11-02).** A
    // panel of its own like the Stage: the tray its top band, the reader full
    // width inside it (TASK-393/394). ⚠ The application window's alone, for the
    // stage's reason: the pages turn on this window's clock (`DETACHABLE_IDS`).
    case 'sheets':
      return (
        <Suspense fallback={null}>
          <SheetsPanel />
        </Suspense>
      );
    // ⛔⛔ **THE LESSONS — Phase M5, TASK-401 (TASK-400's answer, owner 2026-11-04).** A panel
    // of its own like the Stage and the Sheets: the course map, the day player and the reader
    // bar. ⚠ The application window's alone, for the stage's reason: a lesson listens and
    // grades on this window's clock, and drives the stage this window holds (`DETACHABLE_IDS`).
    case 'lessons':
      return (
        <Suspense fallback={null}>
          <LessonsPanel />
        </Suspense>
      );
    // ⛔⛔ **THE FINAL CHECK — Phase M6, TASK-417–419 (TASK-410's answer, owner 2026-11-04).** A
    // window of its own like the Mixer, docked in as a band under it: the destinations, then the
    // speakers, the Loudness Staircase and the Spec Gate.
    case 'finalcheck':
      return (
        <Suspense fallback={null}>
          <FinalCheckPanel />
        </Suspense>
      );
    default: {
      // ⛔⛔ **A DETACHABLE REGION WITH NO CONTENTS IS NOW ACTUALLY A COMPILE
      // ERROR** — TASK-119.
      //
      // ⚠ **The comment at the head of this switch claimed exactly that for four
      // phases and it was FALSE.** The arm read `default: return null`, and
      // `contentFor`'s return type is `React.ReactNode`, which `null` satisfies —
      // so adding an id to `DETACHABLE_IDS` compiled clean, opened a real window
      // and drew `Region`'s honest empty state, for ever, with nothing anywhere
      // going red. That is one layer down from the defect that made the whole of
      // Phase 9 unreachable, in the very file whose comment records it.
      //
      // ⛔ Binding `id` to `never` is what makes the claim true: once every
      // member of the union has a case, the parameter is `never` here, and a new
      // member that has not got one fails `tsc`. ▶ Watched: deleting the
      // `prompter` arm reports *"Type '"prompter"' is not assignable to type
      // 'never'"*.
      const unreached: never = id;
      return unreached;
    }
  }
}
