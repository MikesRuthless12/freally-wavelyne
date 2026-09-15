/**
 * ⛔ **What every window does when it opens** — TASK-063A, FR-008.
 *
 * ⛔ **One function, because there are now two kinds of window and they connect
 * the same way.** The application window and a detached panel are the same
 * bundle; the only difference is which region its Tauri label names. Two startup
 * sequences would be two places for a subscription to be forgotten, and a
 * forgotten one is a window that quietly stops agreeing with the others.
 *
 * ⛔ **EVERYTHING CROSSES ON THE METER SNAPSHOT, AND THAT IS THE DECISION WORTH
 * KNOWING.** A Tauri event needs `core:event:allow-listen` — this product's
 * first capability grant — and `src-tauri/src/main.rs`'s header explains why
 * there are none: the window controls are wrapped as commands precisely so the
 * permission surface stays at nothing. ⚠ The event version of this file was
 * written, wired, unit-tested and green, and did **nothing at all** in the built
 * application. Found by driving the shipped binary at Phase Gate 5, which is the
 * only thing that could have seen it — the same shape as the drag-and-drop trap.
 *
 * ⚠ **So three counters ride the snapshot** — see `lib/meterBridge.ts`'s
 * `Signals` — and a window whose copy of one differs asks the seam for the
 * detail. Four bytes at frame rate; the detail once per change.
 */

import { openEditorFor } from '../components/editors/routing';

import { readAttention, type Attention } from './across';
import { closeAudioEditor } from './audioEditor';
import { watchConverting } from './convert';
import { watchExporting } from './exporting';
import { closeEditor } from './editor';
import { onSnapshot, watchMeters } from './meters';
import { useMixer } from './mixer';
import { refreshMixer } from './mixer';
import { refreshRack } from './plugins';
import { detachPanel, takePanelMask, usePanels, watchPanelVisibility } from './panels';
import type { DetachableId } from './preferences';
import { refreshArrangement } from './arrangement';
import { seamSerial } from './seam';

/**
 * ⛔ **Connects this window to the others.**
 *
 * `region` is which panel this window is, or `undefined` for the application
 * window. Returns a function that disconnects everything it started.
 */
export function connectWindows(region: DetachableId | undefined): () => void {
  // ⛔ **A hidden window must stop doing frame-rate work.** A hidden webview is
  // not an idle one — see `state/panels.ts`, where the trap is written out.
  const stopVisibility = watchPanelVisibility();

  // ⛔ **The snapshot is the channel, so every window rides it** — not only the
  // ones drawing meters. A detached Room panel draws no meter and still has to
  // hear about an edit. ⚠ Reference-counted, so this costs nothing beyond the
  // one poller the application already runs.
  const stopMeters = watchMeters();

  // ⛔⛔ **THE CONVERSION BAR IS ON THE SAME CHANNEL** — TASK-099A. It is
  // subscribed HERE, with everything else that crosses the snapshot, because a
  // watcher started by the component that draws the bar would stop existing the
  // moment the arrangement was hidden — and a conversion outlives a panel
  // switch. ⚠ Reference-counted like the rest, so it costs no extra poller.
  const stopConverting = watchConverting();

  // ⛔⛔ **AND SO IS THE EXPORT BAR** — TASK-097A, here for the same reason and
  // with more of it: a companion export outlives every panel switch a producer
  // can make while it runs, and it is the longest thing this application does.
  const stopExporting = watchExporting();

  // ⚠ What this window last acted on. Module-local to the closure, because
  // every window has its own and nothing renders them.
  let seenAttention = -1;
  let seenPanels = -1;

  const stopSnapshot = onSnapshot((snapshot) => {
    const { seam, attention, panels } = snapshot.signals;

    // ⛔ **An edit anywhere reaches every window.** Each webview is its own
    // JavaScript context with its own stores; without this a detached mixer
    // shows the faders as they stood when it was opened, for ever, and looks
    // completely normal.
    //
    // ⛔ **The counter counts EDITS, and so does the serial this window last
    // absorbed** — they are the same number. So the window that made the edit is
    // already equal and does not re-read what it has, and a window that is
    // behind re-reads exactly once. ⚠ A per-answer counter was the first
    // shape and it is a feedback loop: the re-read bumped the counter that
    // caused it, and every window chased every other at frame rate.
    if (seam > seamSerial()) {
      void refreshArrangement();
      void refreshMixer();
      // ⛔ **And the device rack** — Phase 6. It is not part of `SeamState`: a
      // rack is one track's chain and pushing it into every answer would put a
      // device list on every fader move. ⚠ But an edit it does not hear about
      // is a card for a device that is no longer there — press Ctrl+Z after
      // adding a plugin and Bypass would then send a `DeviceId` the project
      // does not have, which the seam refuses and `callBackend` swallows, so
      // the button silently does nothing.
      void refreshRack(useMixer.getState().selected);
    }

    // ⛔ **Which regions are out.** The frame must not draw a second copy of a
    // panel that is already on the other display.
    if (panels !== seenPanels) {
      seenPanels = panels;
      takePanelMask(panels);
    }

    // ⛔ **And where the producer is looking** — the two facts the project does
    // not carry. See `state/across.ts`.
    if (attention !== seenAttention) {
      seenAttention = attention;
      void readAttention().then((held) => {
        if (held !== undefined) apply(held, region);
      });
    }
  });

  return () => {
    stopVisibility();
    stopSnapshot();
    stopConverting();
    stopExporting();
    stopMeters();
  };
}

/**
 * ⛔ **Takes another window's attention, without telling anybody back.**
 *
 * ⚠ Nothing here may write the attention again: this window learned it from the
 * counter, and re-sharing it would put two windows in a round with no end.
 */
function apply(attention: Attention, region: DetachableId | undefined): void {
  // ⚠ The store directly, never `selectStrip` — that shares, and a listener
  // that shared would be the loop above.
  useMixer.setState({ selected: attention.selected });

  if (attention.clip === null) {
    closeEditor();
    closeAudioEditor();
    return;
  }
  // ⚠ Through the ONE routing rule, with `share: false` so this window does not
  // tell everybody what it was just told.
  void openEditorFor(
    { id: attention.clip.id, content: attention.clip.content, drumKit: attention.clip.drumKit },
    false,
  );
  // ⛔ **And a detached editor raises itself** — but only while it IS detached.
  // Closing a panel HIDES its window; the webview keeps running and this
  // subscription stays live, so without the check a producer who put the editor
  // back and then double-clicked a clip had it leap out again and steal focus.
  if (region === 'editor' && usePanels.getState().away[region]) void detachPanel(region);
}
