/**
 * ⛔⛔ **A PANEL THAT ASKS THE BACKEND FOR ITS OWN VIEW, ON A TIMER** — the
 * shape behind the Masking Radar and the master loudness meter.
 *
 * ▶ **There were two of these, character for character.** `state/masking.ts`
 * and `state/loudness.ts` differed in three things — the two command names and
 * the interval — and agreed in every other line, including a module-level
 * `timer`, a `stopWatching`, a test seam nothing called, and two latent
 * defects. ⚠ Two copies of a lifecycle is two places to fix a lifecycle bug,
 * and this project has a recorded defect for the case where only one of them
 * got fixed.
 *
 * # ⛔ What both copies got wrong, and what this does instead
 *
 * 1. **They trusted the argument over the answer.** `enable(true)` stored
 *    `on: true` from what was *asked for*, not from the view that came back. A
 *    backend that refused — no audio device, a wedged lock — left the toggle lit
 *    over a panel that would never move. ▶ The view's own `on` is the fact; the
 *    argument is a request.
 * 2. **A poll in flight could outlive the switch.** `clearInterval` stops the
 *    next tick, not the request already awaiting, so a late answer could write
 *    a view into a store the producer had just turned off — the panel closes and
 *    a stale matrix appears behind it. ▶ Each watch carries a token, and a reply
 *    from a watch that is no longer the current one is dropped.
 *
 * # ⚠ Why polling at all
 *
 * Neither of these rides the meter snapshot. That is read on the frame loop
 * sixty times a second, and neither a smoothed band matrix nor an integrated
 * LUFS figure changes meaningfully inside a second. ⛔ And the poll runs **only
 * while the panel is open**, so a producer who never opens either pays nothing:
 * no interval, no analysers, and the tap bank stays off.
 */

import { create } from 'zustand';

import { callBackend } from '../lib/backend';
import { isPanelAwake } from './panels';

import type { StoreApi, UseBoundStore } from 'zustand';

/** What a polled panel holds. */
export interface PanelStore<View> {
  /** The last answer, or `null` before the first one. */
  readonly view: View | null;
  /** ⛔ Whether the BACKEND says it is running — not what was asked for. */
  readonly on: boolean;
}

/** A polled panel's store and its switch. */
export interface PolledPanel<View> {
  /** The zustand hook a component subscribes to. */
  readonly use: UseBoundStore<StoreApi<PanelStore<View>>>;
  /**
   * ⛔ **Turns the feature on or off, and starts or stops the poll with it.**
   *
   * `extra` is merged into the enable call — the loudness meter passes the
   * master's meter slot, which the mixer is already drawing. ⚠ A backend that
   * picked a channel itself could label a track "master" with total confidence.
   */
  enable(on: boolean, extra?: Record<string, unknown>): Promise<void>;
}

/**
 * Builds one.
 *
 * @param enableCommand The command that switches the feature on and off.
 * @param stateCommand  The command that returns the current view.
 * @param pollMs        How often to ask while it is on.
 */
export function polledPanel<View extends { on: boolean }>(
  enableCommand: string,
  stateCommand: string,
  pollMs: number,
): PolledPanel<View> {
  const use = create<PanelStore<View>>(() => ({ view: null, on: false }));

  let timer: ReturnType<typeof setInterval> | null = null;
  /**
   * ⛔ Which watch is current. Incremented on every switch, so a reply from a
   * previous one can be recognised and dropped — see the module header.
   */
  let generation = 0;

  const stop = () => {
    generation += 1;
    if (timer !== null) {
      clearInterval(timer);
      timer = null;
    }
  };

  return {
    use,
    async enable(on: boolean, extra: Record<string, unknown> = {}): Promise<void> {
      stop();
      const mine = generation;
      const view = await callBackend<View>(enableCommand, { on, ...extra });
      if (generation !== mine) return;
      // ⛔ The answer decides, not the request — **when there is an answer.**
      //
      // ⚠ `callBackend` folds BOTH "the backend refused" and "there is no
      // backend" into `undefined`, and they are opposite cases. A refusal must
      // leave the toggle unlit; a browser-only render — the Vite preview the
      // e2e sweep drives, and jsdom — has nothing to refuse, and treating it as
      // one left both panels permanently inert with a toggle that could never
      // read pressed.
      const running = view === undefined ? on : view.on;
      use.setState({ on: running, view: view ?? null });
      // ⛔⛔ **THE TIMER OBEYS THE ANSWER TOO, AND IT DID NOT.** ▶ This read
      // `if (!on) return`, gating the store on the reply and the interval on the
      // REQUEST — and the two disagree exactly when the backend refuses.
      // `LoudnessRun::new` can fail on a rate the meter will not take. So the
      // store said off, the panel drew nothing, the toggle read unpressed — and
      // the poll ran at 4 Hz for the rest of the process. ⚠ Worse, it was
      // unreachable: the toggle derives its next value from the store's `on`, so
      // it could only ever send `enable(true)` again and never the `false` that
      // stops a timer.
      if (!on || !running) return;
      timer = setInterval(() => {
        // ⛔ TASK-679D (L6): nothing asked while this window is out of sight.
        if (!isPanelAwake()) return;
        void (async () => {
          const next = await callBackend<View>(stateCommand);
          if (generation !== mine) return;
          // ⚠ `undefined` means there is no backend — a browser-only render.
          // Leaving the last answer up beats blanking the panel every tick.
          if (next !== undefined) use.setState({ view: next, on: next.on });
        })();
      }, pollMs);
    },
  };
}
