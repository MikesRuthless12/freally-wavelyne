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
import { PluginsTab } from '../explorer/PluginsTab';
import { MixerRack } from '../mixer/MixerRack';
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
    // ⛔ **The File Explorer's Plugins tab** — TASK-070. The explorer will grow
    // more tabs (files, samples, presets) as the phases that own them land;
    // until then the one that exists is the whole panel rather than a lone tab
    // beside four empty ones.
    case 'explorer':
      return <PluginsTab />;
    // ⚠ The generators and the room are still empty shells; the region's own
    // empty state is what they show, and it is honest.
    case 'generators':
    case 'room':
      return null;
    default:
      return null;
  }
}
