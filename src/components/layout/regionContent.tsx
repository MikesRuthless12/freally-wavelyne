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
 * ⚠ **A function, not a component.** `Region` falls back to its honest empty
 * state on `children ?? …`, and a component element is never nullish — so a
 * `<RegionContent id="room" />` would render an empty fragment and take the
 * empty state away from every region that has not been built yet.
 */

import { Arrangement } from '../arrangement/Arrangement';
import { Editor } from '../editors/Editor';
import { ExplorerPanel } from '../explorer/ExplorerPanel';
import { MixerRack } from '../mixer/MixerRack';
import { RoomPanel } from '../room/RoomPanel';
import { SessionRewind } from '../history/SessionRewind';

import type { DetachableId } from '../../state/preferences';

export function contentFor(id: DetachableId): React.ReactNode {
  // ⚠ A switch rather than a lookup table, so a `DetachableId` added without
  // contents is a compile error at the `default` rather than a silent
  // `undefined` — the same reason the locale gate exists.
  switch (id) {
    // ⛔⛔ **THE ARRANGEMENT, IN A WINDOW OF ITS OWN** — owner instruction,
    // 2026-09-02: *"i want the arrangment view to be able to pop out ... i mean
    // detach from the app"*.
    //
    // ⛔ **The same two components `AppFrame` puts in the region**, in the same
    // order, because *"this is the same region, not a copy of it"* — a second
    // arrangement would be the real timeline in one window and a stale near-copy
    // in the other, which is the worst failure a detached view can have.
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
    default:
      return null;
  }
}
