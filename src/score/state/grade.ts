/**
 * ⛔⛔ **THE HIT-READINESS GRADE, AS THE PAGE HOLDS IT** — TASK-364.
 *
 * The bridge's `song_craft` grades the arrangement itself — its markers as
 * the sections, its MIDI tracks as the parts, its lyric sheet as the words
 * (`crates/wavelyne-app/src/score/grade.rs`). The project holds the truth;
 * this is the page's copy, asked for only **while the panel is open**: when it
 * opens, and again whenever the meter snapshot's seam serial moves — the
 * project's serial, which moves with every change and never with a read.
 *
 * ⛔⛔ **One ask out, and at most one owed** — M2's `/simplify`, 2026-10-30.
 * ▶ It heard of a change through `transport_get`'s arrangement id, a round
 * trip after the snapshot that already carried the same serial, and asked for
 * every answer — a fader's every frame moves the serial, and grading is three
 * passes over the song — with as many asks out at once as answers came. ⚠ It
 * reads the snapshot itself now, and asks through `lib/coalesced.ts`, the shape
 * the clip window's reload and the open editors' follow already take.
 *
 * ⚠ **Whether the panel is open is this window's, never a preference** — the
 * rule the floating prompter keeps (`state/prompter.ts`): a layer that reopened
 * over the arrangement on the next launch would cover the timeline of a
 * producer who closed it last night.
 */

import { create } from 'zustand';

import { coalesced } from '../../lib/coalesced';
import { onSnapshot, useMeterState } from '../../state/meters';
import type { SongCraft } from '../lib/bridge-types';
import { BridgeRefusal, invoke, UNAVAILABLE, type BridgeError } from '../lib/ipc';

interface GradeState {
  /** The panel is up, in this window. */
  readonly open: boolean;
  /** The last grade the bridge answered, or `null` before the first. */
  readonly craft: SongCraft | null;
  /**
   * ⛔ Why the last ask was not answered — the bridge's own refusal, or
   * `bridge.unavailable` when nothing answered — or `null` when it was.
   */
  readonly refusal: BridgeError | null;
}

/** ⚠ The house shape — `create<T>(() => …)` with no `set`. See `state/seam.ts`. */
export const useGrade = create<GradeState>(() => ({ open: false, craft: null, refusal: null }));

/**
 * ⛔ **Asks `song_craft` and keeps the answer.** A refusal keeps the last grade
 * and says why it could not be read again. ⚠ Coalesced, so an older answer can
 * never land after a newer one: the one ask owed is sent only once the one out
 * has answered, and it is the one kept.
 */
const grading = coalesced(async () => {
  try {
    const craft = await invoke<SongCraft>('song_craft');
    useGrade.setState({ craft, refusal: null });
  } catch (error) {
    useGrade.setState({
      refusal:
        error instanceof BridgeRefusal
          ? error.refusal
          : { key: UNAVAILABLE, args: { command: 'song_craft' } },
    });
  }
});

/** Asks for the grade again — see [`grading`]. */
export function refreshGrade(): Promise<void> {
  return grading.run();
}

/** Opens the grade. */
export function openGrade(): void {
  useGrade.setState({ open: true });
}

/** Closes it — what `Esc` and its ✕ both do. */
export function closeGrade(): void {
  useGrade.setState({ open: false });
}

/** Opens or closes it — the View menu's item. */
export function toggleGrade(): void {
  useGrade.setState({ open: !useGrade.getState().open });
}

/**
 * ⛔ **Keeps the grade in step with the project while the panel is open**,
 * until the returned function is called: asked when it opens, and whenever the
 * snapshot's seam serial moves. ⚠ A closed panel asks nothing and listens to
 * nothing — grading is three passes over the song, and nobody is looking.
 */
export function followGrade(): () => void {
  let stopSerial: (() => void) | null = null;

  const follow = (open: boolean): void => {
    if (!open) {
      stopSerial?.();
      stopSerial = null;
      return;
    }
    if (stopSerial !== null) return;
    // ⚠ From the serial the window holds now: the ask below reads the project
    // at it, and any change after it moves the serial past it.
    let serial = useMeterState.getState().snapshot?.signals.seam ?? null;
    stopSerial = onSnapshot((snapshot) => {
      const was = serial;
      serial = snapshot.signals.seam;
      if (was !== null && serial !== was) void refreshGrade();
    });
    void refreshGrade();
  };

  const stopOpen = useGrade.subscribe((state, before) => {
    if (state.open !== before.open) follow(state.open);
  });
  follow(useGrade.getState().open);
  return () => {
    stopOpen();
    follow(false);
  };
}

/** ⚠ For the tests, which share one module between cases. */
export function resetGradeForTest(): void {
  grading.reset();
  useGrade.setState({ open: false, craft: null, refusal: null });
}
