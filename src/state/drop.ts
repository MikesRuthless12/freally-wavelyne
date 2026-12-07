/**
 * ⛔⛔ **A DRAG OF FILES, AS THE PAGE SEES IT** — TASK-049, FR-052.
 *
 * ▶ **The webview never sees the drag at all.** Tauri owns the drop
 * (`dragDropEnabled` defaults on) and hands the paths to Rust, which is why the
 * version of this feature that shipped in Phase 4 was forty lines of
 * `onDragOver`/`onDrop` that could not fire. ⚠ `lib/pointerDrag.ts` is the same
 * door from the other side — HTML5 `draggable` is dead here too.
 *
 * ⛔ **So the drag arrives on the METER SNAPSHOT**, the way every other
 * cross-window fact does. A Tauri event would need `core:event:allow-listen`,
 * this product's first capability grant, and the position has to arrive at frame
 * rate — `invoke` is a queue, so under load the replies land late and in a
 * batch, and the drop target would lag the pointer. See `lib/meterBridge.ts`'s
 * `Signals` and `state/windows.ts`.
 *
 * ⛔ **What crosses, and what does not.** The position crosses every frame; the
 * file NAMES cross once per drag, when the serial moves; the PATHS never cross
 * at all. The page decides which track and which tick — it is the only thing
 * that knows the arrangement's scroll, zoom and row layout — and asks for the
 * import by those two numbers alone. ▶ That is what
 * `no_command_opens_a_path_from_the_page.rs` exists to keep true.
 */

import type { TFunction } from 'i18next';
import { create } from 'zustand';

import { listOf } from '../i18n/list';
import { callBackendResult } from '../lib/backend';
import { DROP_DROPPED, DROP_NONE, type MeterSnapshot } from '../lib/meterBridge';
import { wakeFrameLoops } from '../lib/paintGate';
import { commitSeam, type Refuse } from './commit';
import { onSnapshot } from './meters';

import type { DropCandidate } from '../bindings/DropCandidate';
import type { DropKind } from '../bindings/DropKind';
import type { DropLanded } from '../bindings/DropLanded';
import type { DropOffer } from '../bindings/DropOffer';

export type { DropCandidate, DropKind, DropLanded };

/** Where a drag is and what it is carrying, as the canvas reads it. */
export interface DragNow {
  /** ⛔ Where the pointer is, in CSS pixels from the window's top-left. */
  readonly x: number;
  readonly y: number;
  /** The files under it. ⚠ Empty until the candidate fetch lands. */
  readonly files: readonly DropCandidate[];
}

/**
 * ⛔ **The label of the window this page is drawn in.**
 *
 * ⚠ **It is needed because the ARRANGEMENT IS DETACHABLE.** One snapshot serves
 * every window, so without this a drop over the mixer's own window would be
 * acted on by whichever window is drawing the arrangement — using coordinates
 * measured from a different window's corner. ▶ `window::PANEL_PREFIX`.
 */
export function windowLabel(region: string | undefined): string {
  return region === undefined ? 'main' : `panel-${region}`;
}

/** The live drag, or `null` when there is none over this window. */
let dragging: DragNow | null = null;
/** A drop nobody has taken yet — see [[takeDrop]]. */
let landed: DragNow | null = null;
/**
 * ⛔⛔ **A DROP THAT ARRIVED BEFORE THE ANSWER SAYING WHOSE IT IS.**
 *
 * ⚠ **Found by its own gate, and it is the ordering defect this whole module
 * has to get right.** The release bumps the serial, so at the instant a drop
 * lands the candidate fetch for it is still in flight — and *which window the
 * drag was over* is part of that answer. Acting immediately meant a drop over
 * the detached mixer was landed by the arrangement, using coordinates measured
 * from a different window's corner. So a drop is LATCHED here and published only
 * once the answer agrees it is ours.
 */
let pending: { readonly serial: number; readonly x: number; readonly y: number } | null = null;
/** The serial the candidate list was fetched for. */
let seenSerial = -1;
/** This window's label, set by [[watchDrops]]. */
let mine = 'main';
/**
 * What the last fetch said, so a position frame can be answered without one.
 *
 * ⚠ **An empty `window` means "not answered yet"**, which is different from
 * "somebody else's" — the first is a wait and the second is a refusal.
 */
let offer: DropOffer = { window: '', files: [] };

/**
 * ⛔ **Where the drag is, read INSIDE the frame rather than subscribed to.**
 *
 * ⚠ The same rule the playhead follows: a value that changes sixty times a
 * second must not be a React dependency, or the whole canvas re-renders for a
 * rectangle the frame loop is already redrawing.
 */
export function dragNow(): DragNow | null {
  return dragging;
}

/**
 * ⛔ **Takes a drop, exactly once.**
 *
 * ⚠ **An edge, not a level.** The frame loop runs sixty times a second and a
 * drop is one event; without this the import would be asked for on every frame
 * until the state changed, and a producer would get sixty copies of their loop.
 */
export function takeDrop(): DragNow | null {
  const held = landed;
  landed = null;
  return held;
}

/**
 * ⛔ **Whether these files may land on this kind of lane.**
 *
 * ⛔⛔ **The same rule `wavelyne_app::drop::accepts` enforces**, and the two are
 * held together by a test on each side driving the same table. ▶ The page draws
 * the refusal *before* the button is released and Rust refuses the import after
 * it; two spellings of one rule is how a cursor that says yes meets an importer
 * that says no.
 *
 * ⚠ `null` for the track kind means empty ground, which accepts anything Wavelyne
 * can read — that is where a drop makes a track of the file's own kind.
 */
export function acceptsDrop(files: readonly DropCandidate[], trackKind: string | null): boolean {
  if (files.length === 0) return false;
  // ⛔ **Every file, not the first.** A drag of three where one is a `.pdf` is
  // refused whole, because a drop that silently landed two of three leaves a
  // producer counting clips to find out what happened.
  return files.every((file) => {
    if (file.kind === 'unknown') return false;
    if (trackKind === null) return true;
    return file.kind === 'audio' ? trackKind === 'audio' : trackKind === 'midi';
  });
}

/**
 * ⛔ **Starts listening for drags, and stops when the returned function runs.**
 *
 * ⚠ It rides the snapshot poller every window already runs, so it costs one
 * comparison per frame and no second loop.
 */
export function watchDrops(region: string | undefined): () => void {
  mine = windowLabel(region);
  return onSnapshot(absorb);
}

/**
 * ⛔ **Publishes a latched drop, once the answer says it is this window's.**
 *
 * ⚠ Called from both sides of the race — the snapshot that carries the release,
 * and the fetch that carries whose it was — because either can be second.
 */
function release(): void {
  if (pending === null) return;
  // ⚠ A drop whose drag has already been superseded is gone, not pending.
  if (pending.serial !== seenSerial) {
    pending = null;
    return;
  }
  // ⚠ Still waiting to hear whose window it was. Not a refusal — a wait.
  if (offer.window === '') return;
  if (offer.window !== mine) {
    pending = null;
    return;
  }
  landed = { x: pending.x, y: pending.y, files: offer.files };
  pending = null;
  // ⛔ TASK-679D (L8): a drop let go late — its answer came after the snapshot
  // that carried the release — wakes the canvas loops that take it
  // (`lib/paintGate.ts`), which may be asleep over a still picture by then.
  wakeFrameLoops();
}

/**
 * ⛔ **One snapshot's worth of drag.**
 *
 * ⚠ Exported so a test can drive the exact path the poller drives. A test that
 * wrote the module's state directly would assert about a subscription that may
 * no longer exist — which is the class of defect this project keeps finding.
 */
export function absorb(snapshot: MeterSnapshot): void {
  const { dropSerial, dropState, dropX, dropY } = snapshot.signals;

  // ⛔ **The candidate list is fetched when the SERIAL moves**, which is when
  // what is being dragged changed — never when it merely moved. A fetch per
  // position would be sixty round trips a second for an answer that cannot have
  // changed.
  if (dropSerial !== seenSerial) {
    seenSerial = dropSerial;
    offer = { window: '', files: [] };
    if (dropState !== DROP_NONE) {
      void callBackendResult<DropOffer>('drop_candidates').then(({ value }) => {
        // ⚠ Only if the drag has not moved on. A slow answer about a drag that
        // has already been released must not resurrect it.
        if (value === undefined || dropSerial !== seenSerial) return;
        offer = value;
        // ⛔ **The other half of the race** — see [[pending]].
        release();
      });
    }
  }

  if (dropState === DROP_NONE) {
    dragging = null;
    pending = null;
    return;
  }

  if (dropState === DROP_DROPPED) {
    // ⚠ The position of the RELEASE, not of the last move — they differ by
    // however far the pointer travelled in the frame before the button came up.
    pending = { serial: dropSerial, x: dropX, y: dropY };
    dragging = null;
    release();
    return;
  }

  // ⛔ **A drag over ANOTHER window is not this window's drag**, and one whose
  // answer has not arrived is not yet drawable — see [[windowLabel]]. ⚠ Waiting
  // costs one frame and removes a flash of a refused target over a drag that
  // was never over this canvas at all.
  dragging = offer.window === mine ? { x: dropX, y: dropY, files: offer.files } : null;
}

/**
 * ⛔⛔ **THROWS AWAY A DROP THIS PAGE WILL NOT TAKE.**
 *
 * ⚠ **Found by the security review.** A refused drop — a `.mid` on an audio
 * lane — left the operating system's paths resident in the seam with the state
 * still *dropped*, and [[takeDrop]]'s latch re-armed on every frame: a later
 * scroll or track change that put an accepting lane under the same coordinates
 * would land those files with no new gesture. ▶ **Every taken drop is now
 * resolved** — landed or dismissed.
 */
export async function dismissDrop(): Promise<void> {
  await callBackendResult('drop_dismiss');
}

/**
 * ⛔ **Lands the drag Rust is holding, on a track and a tick.**
 *
 * ⚠ **No path crosses.** `arrangement_drop` takes the two numbers this page is
 * the only thing that knows and reads the paths it already holds — see the
 * module note.
 *
 * `track` is `null` for empty ground, which makes a track of the file's kind.
 *
 * ⛔ **Answers whether it landed, and keeps a refusal through `refuse`** —
 * DRIFT, code review 2026-09-24. It THREW the backend's sentence for the caller
 * to catch — the one spelling of *keep the refusal* that could not tell a stale
 * success from a new one. It is `commitSeam` now, whose rule is in
 * `state/commit.ts`. ⚠ `null` — a drag that had already gone — is `false` and
 * clears nothing.
 */
export async function landDrop(
  track: string | null,
  startTick: number,
  refuse: Refuse,
): Promise<boolean> {
  return commitSeam(
    'arrangement_drop',
    { track, startTick: Math.max(0, Math.round(startTick)) },
    refuse,
  );
}

/**
 * ⛔⛔ **WHAT A DROP SAYS IT LANDED** — TASK-361C, TASK-361D.
 *
 * ▶ A whole song out of MIDI Master's Song Mode becomes several tracks and a
 * row of sections at once, and a part that could not keep its sound is one the
 * producer will HEAR on the wrong instrument. So the drop says both — the parts
 * by name — rather than leaving them to audit five tracks by ear.
 *
 * ⚠ **Lines in the producer's language, and none when there is nothing to
 * say.** A drop that made one track and no sections is a loop, and announcing
 * it would be noise; every part that did not keep its sound is named whatever
 * else landed.
 *
 * ⚠ **Handed over by `drop_landed`, not by the drop's own reply.**
 * `arrangement_drop` answers the seam state, `commitSeam`'s one reply shape;
 * what it landed waits in Rust for [[fetchLanded]] to take it, once.
 */
export function landedLines(landed: DropLanded, t: TFunction, locale = 'en'): string[] {
  const list = (parts: readonly string[]): string => listOf(parts, locale);
  const lines: string[] = [];
  if (landed.tracks > 1 || landed.sections > 0) {
    lines.push(t('arrangement.drop.landed', { tracks: landed.tracks, sections: landed.sections }));
  }
  if (landed.signatureSound.length > 0) {
    lines.push(t('arrangement.drop.signatureSound', { parts: list(landed.signatureSound) }));
  }
  if (landed.defaultSound.length > 0) {
    lines.push(t('arrangement.drop.defaultSound', { parts: list(landed.defaultSound) }));
  }
  return lines;
}

/**
 * ⛔ **What the last drop landed, for the arrangement to say** — TASK-361C.
 *
 * ⚠ **The record, never the sentence.** `DropNotice` turns it into lines with
 * [[landedLines]] as it draws, so a language change re-words it in place.
 */
export const useDropLanded = create<{ readonly landed: DropLanded | null }>(() => ({
  landed: null,
}));

/**
 * ⛔ **Takes what the drop that just landed made** — TASK-361C.
 *
 * ⚠ **`drop_landed` hands it over once**, so this is asked right after a drop
 * landed and nowhere else. A drop that made nothing worth saying, or a seam
 * that refused the ask, CLEARS the last one: an old song's tracks announced
 * under a new drop is a notice that lies.
 */
export async function fetchLanded(): Promise<void> {
  const { value } = await callBackendResult<DropLanded | null>('drop_landed');
  useDropLanded.setState({ landed: value ?? null });
}

/** The producer read it. */
export function dismissLanded(): void {
  useDropLanded.setState({ landed: null });
}

/** ⚠ Test seam: forgets the drag, the way a fresh window has none. */
export function resetDropForTest(): void {
  dragging = null;
  landed = null;
  pending = null;
  seenSerial = -1;
  offer = { window: '', files: [] };
  mine = 'main';
}
