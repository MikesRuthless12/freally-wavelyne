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

import { followRackAndPanel } from '../components/devices/openPanel';
import { openEditorFor } from '../components/editors/routing';

import { readAttention, type Attention, type OpenedClip } from './across';
import { closeAudioEditor } from './audioEditor';
import { watchConverting } from './convert';
import { watchExporting } from './exporting';
import { closeEditor, refreshOpenEditors } from './editor';
import { onSnapshot, watchMeters } from './meters';
import { useMixer } from './mixer';
import { detachPanel, takePanelMask, usePanels, watchPanelVisibility } from './panels';
import { rereadPreferences, type DetachableId } from './preferences';
import { refreshArrangement } from './arrangement';
import { seamSerial, whenProjectMovesUnder } from './seam';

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

  // ⛔⛔ **WHAT IS OPEN FOLLOWS THE PROJECT** — IT1/CRA1/CRA9, 2026-09-24. The
  // roll, the audio editor and a device's panel were read when opened and after
  // their own gestures, and after nothing else — so a peer's edit, an undo or an
  // arrangement trim left them drawing what was no longer true. ⚠ Registered
  // HERE because every window runs this and the seam cannot import either
  // without a cycle; every path that moves the project under this window lands
  // through `arrangement.ts`'s `projectChanged`, and it — or `absorb`, for a
  // peer's answer — says so through `projectMovedUnder`.
  const stopFollowing = whenProjectMovesUnder(followTheProject);

  // ⚠ What this window last acted on. Module-local to the closure, because
  // every window has its own and nothing renders them.
  let seenAttention = -1;
  // ⚠ The attention this window last read, to tell a lyric ask from a look moved.
  let readBefore: Attention | undefined;
  let seenPanels = -1;
  let seenPrefs = -1;
  // ⚠ The seam counter a re-read is already in flight for, or `-1` for none.
  let refreshingFor = -1;

  const stopSnapshot = onSnapshot((snapshot) => {
    const { seam, attention, panels, prefs } = snapshot.signals;

    // ⛔ **An edit anywhere reaches every window.** Each webview is its own
    // JavaScript context with its own stores; without this a detached mixer
    // shows the faders as they stood when it was opened, for ever, and looks
    // completely normal.
    //
    // ⛔ **The counter counts CHANGES, and so does the serial this window last
    // absorbed** — they are the same number: `with_session` publishes the
    // session's own serial whenever a body moved it (IT1), so an undo, an open
    // or a peer's edit in another window reaches this one too. So the window that made the edit is
    // already equal and does not re-read what it has, and a window that is
    // behind re-reads exactly once.
    //
    // ⛔⛔ **"What it has" is the seam, NOT the clip window** — `/code-review`,
    // 2026-10-28. ▶ The answer carries the tracks and not the clips, so a
    // command that answered within a frame left its own window equal here and
    // drawing the clips from before it. ⚠ That window's half is not this
    // check's: every answer carries a clip revision (TASK-368A), and `absorb`
    // fetches the window when it moves — so neither this check nor any door
    // has to remember the clips, and a fader dragged in another window, which
    // moves the serial and not the revision, reads none here.
    //
    // ⚠ A per-answer counter was the first shape and it is a feedback loop:
    // the re-read bumped the counter that caused it, and every window chased
    // every other at frame rate.
    //
    // ⚠ **One re-read per counter value, not one per frame.** Rust publishes
    // the counter when the change lands, BEFORE it builds the reply — so every snapshot between
    // the bump and the reply landing sees this window behind, the window that
    // made the edit included, and each one used to start another full re-read.
    // ⚠ The guard lifts when the re-read settles, so one that failed is asked
    // again on the next frame exactly as before.
    if (seam > seamSerial() && seam > refreshingFor) {
      const target = seam;
      refreshingFor = target;
      // ⚠ `refreshArrangement` alone reads the whole seam: `arrangement_state`
      // and `mixer_state` are the same `seam_state` in Rust, so a
      // `refreshMixer` beside it was a second copy of the same answer. ⚠ It
      // reads the clips only when their revision moved — see its note.
      void Promise.allSettled([
        refreshArrangement(),
        // ⛔ **And whatever is open** — IT1. Another window's edit is a path
        // this window's editors did not take.
        //
        // ⛔ **The device rack is in it** — Phase 6. It is not part of
        // `SeamState`: a rack is one track's chain and pushing it into every
        // answer would put a device list on every fader move. ⚠ But an edit it
        // does not hear about is a card for a device that is no longer there —
        // press Ctrl+Z after adding a plugin and Bypass would then send a
        // `DeviceId` the project does not have, which the seam refuses and
        // `callBackend` swallows, so the button silently does nothing. ⛔ It was
        // read HERE, beside the open panel's re-read, so the panel asked about a
        // track the same change had taken away (the M12–M14 probe): the follow
        // now reads the rack first and the panel against it.
        followTheProject(),
      ]).then(() => {
        if (refreshingFor === target) refreshingFor = -1;
      });
    }

    // ⛔⛔ **AND ANOTHER WINDOW'S PREFERENCES** — CRS4/CRB3, RC review of
    // 2026-09-24. ▶ Every window read the document once, at startup, so a theme
    // or a language chosen in one never reached a detached one until it was
    // focused. `preferences_write` moves this counter; a window whose copy
    // differs re-reads, and its own unwritten changes still win — see
    // `rereadPreferences`. ⚠ Not on the first frame: `loadPreferences` has
    // just read the same document.
    if (prefs !== seenPrefs) {
      const first = seenPrefs === -1;
      seenPrefs = prefs;
      if (!first) void rereadPreferences();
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
        if (held === undefined) return;
        const before = readBefore;
        readBefore = held;
        // ⛔⛔ **A lesson's ask for the Lyric Lane moves this counter too** (425.2, F2R6:
        // `state/lyricLane.ts`), and is no look moved: applied again, the clip went back through
        // the routing rule and raised a detached editor over the lesson. ⚠ Only a move that
        // carries a new ask and nothing else is passed over — the same clip shared again is the
        // producer bringing the editor forward, as it always was.
        if (before !== undefined && onlyAnAsk(before, held)) return;
        apply(held, region);
      });
    }
  });

  return () => {
    stopFollowing();
    stopVisibility();
    stopSnapshot();
    stopConverting();
    stopExporting();
    stopMeters();
  };
}

/**
 * ⛔ **Re-reads every editor that is open, the selected track's rack, and the
 * device panel open on it** — the editors and the panel no-ops when nothing is.
 * See the note where it is registered.
 *
 * ⛔⛔ **The rack before the panel** (the M12–M14 probe, 2026-11-14): a panel
 * whose track or device went is closed without being asked about —
 * `followRackAndPanel`. ⚠ Exported for its test (`gonetrack.test.tsx`), which
 * registers it as this file does.
 */
export async function followTheProject(): Promise<void> {
  await Promise.allSettled([refreshOpenEditors(), followRackAndPanel()]);
}

/**
 * ⛔ **Whether the attention moved only by a lyric ask or a pick to paint** — a new ask or a new
 * pick, the same selection and the same clip (F2R6; see where it is asked). ⚠ TASK-901: a
 * pattern picked in any window moves this counter too (`state/picker.ts`), and is no look
 * moved either: applied again, the open clip went back through the routing rule and raised a
 * detached editor over the arrangement the producer was about to draw in.
 */
function onlyAnAsk(before: Attention, now: Attention): boolean {
  return (
    (askOf(now) !== askOf(before) || pickOf(now) !== pickOf(before)) &&
    now.selected === before.selected &&
    sameClip(now.clip, before.clip)
  );
}

/** The paint pick's count an attention carries — `undefined` from a Rust that keeps none. */
function pickOf(attention: Attention): number | undefined {
  return (attention as { readonly paint?: { readonly picked?: number } }).paint?.picked;
}

/** The lyric ask's count an attention carries — `undefined` from a Rust that keeps none. */
function askOf(attention: Attention): number | undefined {
  return (attention as { readonly lyricLane?: { readonly asked?: number } }).lyricLane?.asked;
}

function sameClip(a: OpenedClip | null, b: OpenedClip | null): boolean {
  if (a === null || b === null) return a === b;
  return a.id === b.id && a.content === b.content && a.drumKit === b.drumKit && a.track === b.track;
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
  // ⛔ TASK-387B: a Pattern Rack row's part carries its track.
  const { track } = attention.clip;
  void openEditorFor(
    {
      id: attention.clip.id,
      content: attention.clip.content,
      drumKit: attention.clip.drumKit,
      ...(track === undefined ? {} : { track }),
    },
    false,
  );
  // ⛔ **And a detached editor raises itself** — but only while it IS detached.
  // Closing a panel HIDES its window; the webview keeps running and this
  // subscription stays live, so without the check a producer who put the editor
  // back and then double-clicked a clip had it leap out again and steal focus.
  if (region === 'editor' && usePanels.getState().away[region]) void detachPanel(region);
}
