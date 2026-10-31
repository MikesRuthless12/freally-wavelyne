/** A task run [[coalesced]], and the way back to nothing in flight. */
export interface Coalesced {
  /** Runs the task, or owes one more run if one is out. */
  run: () => Promise<void>;
  /**
   * ⛔ **Waits for the run out, and what it owes — and starts nothing.**
   *
   * ▶ TASK-368A: a door that changed the project waits for the read the change
   * already started. `run()` is not a way to wait: called while a run is out it
   * owes one more, so each wait was a second read. ⚠ Settles at once when
   * nothing is out.
   */
  idle: () => Promise<void>;
  /**
   * ⚠ **Tests only**: forgets the run in flight and the one owed after it.
   * ▶ A run one test left pending would otherwise be in flight in the next, and
   * take its call as owed (`/code-review`, 2026-10-28).
   */
  reset: () => void;
}

/**
 * ⛔ **One run of `task` in flight, and at most one more owed after it.**
 *
 * ▶ The shape the clip window's reload and the open editors' follow both need:
 * a peer dragging a fader is an operation per frame, and a read per operation
 * was a read per frame. ⚠ A call that lands while a run is out may have been
 * missed by it, so ONE more run is owed — never one each.
 *
 * ⚠ The promise a call gets settles once a run started after that call has
 * finished, so awaiting it still means the call's change has been seen.
 */
export function coalesced(task: () => Promise<void>): Coalesced {
  // ⛔ **One object per reset, and a run keeps its own.** ▶ A run left pending
  // across a reset still finishes some time later, and its clean-up cleared the
  // shared `running` under the run started after the reset: the next call then
  // started a second run beside it. Its own object is one nothing else reads.
  let state: { running: Promise<void> | null; owed: boolean } = { running: null, owed: false };
  const run = (): Promise<void> => {
    const mine = state;
    if (mine.running !== null) {
      mine.owed = true;
      return mine.running;
    }
    mine.running = (async () => {
      try {
        do {
          mine.owed = false;
          await task();
        } while (mine.owed);
      } finally {
        mine.running = null;
      }
    })();
    return mine.running;
  };
  // ⚠ The run's own promise, which settles only once the loop has worked off
  // what it owes — so waiting on it sees a call that landed while it was out.
  const idle = (): Promise<void> => state.running ?? Promise.resolve();
  const reset = (): void => {
    state = { running: null, owed: false };
  };
  return { run, idle, reset };
}
