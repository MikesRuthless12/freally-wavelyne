/**
 * ⛔⛔ **ONE WRITE IN FLIGHT PER CONTROL, AND IT IS ALWAYS THE NEWEST VALUE.**
 *
 * # ▶ What goes wrong without it
 *
 * A fader drag calls `setGain` straight out of `onpointermove` — 60 to 120 times
 * a second, unawaited. ⛔ `mixer_set_gain` and `mixer_set_pan` are
 * `#[tauri::command(async)]`, so **each one of those becomes its own task**, and
 * `commit_and_reproject` is not atomic: it takes the session lock to commit and
 * takes it again to read the seam back. Two tasks contend for that lock, and the
 * order they win it in is the operating system's business, not the order the
 * producer's hand moved.
 *
 * ⚠ So a drag could commit **-6 dB and then 0 dB** when the hand went the other
 * way. The project keeps the stale value, the answer that carries it is newer by
 * `serial` so `absorb` accepts it, and the fader — which draws from
 * `strip.gainDb` and holds no position of its own — jumps back. Nothing recovers
 * from it but moving the fader again.
 *
 * # ⛔ Why this rather than a lock in Rust
 *
 * ⚠ **A mutex would order them; it would not order them CORRECTLY.** Serialising
 * the commit still applies whichever task wins the race, so the stale value can
 * still land last. The only thing that knows which value is newest is the side
 * that produced them.
 *
 * ▶ And that side knows something better: **every value but the last is
 * discardable**. A drag is a stream of guesses at one number. Sending one at a
 * time and keeping only the newest of whatever piled up behind it is both the
 * correct answer and roughly a hundredfold less IPC than the loop it replaces.
 *
 * ⚠ **Keyed**, so two faders dragged at once do not wait for each other. The key
 * is the control, not the command.
 */

/** The drain running for a key, which resolves once its queue is empty. */
const running = new Map<string, Promise<void>>();

/**
 * The one send waiting behind the drain, per key.
 *
 * ⚠ **One, not a queue.** A list would replay every intermediate position of the
 * drag after the hand had stopped, which is the thing this exists to stop.
 */
const waiting = new Map<string, () => Promise<unknown>>();

/**
 * ⛔ **Sends `post`, or holds it as the newest value if this key is busy.**
 *
 * Returns a promise that settles once this value — **or a newer one that
 * replaced it** — has been through. ⚠ That is the honest contract for a
 * coalescing send: a caller who awaits it is asking *"has the control caught
 * up?"*, and it has.
 *
 * ⚠ **Never rejects.** Every caller here posts through `callBackend` or
 * `callBackendResult`, both of which fold a failure into a value rather than
 * throwing; a rejection would be a bug in the sender, and letting it escape an
 * unawaited `void` call would be an unhandled rejection in a pointer handler.
 */
export function sendLatest(key: string, post: () => Promise<unknown>): Promise<void> {
  const inFlight = running.get(key);
  if (inFlight !== undefined) {
    // ⛔ Replaces whatever was waiting. The value it displaces was a position
    // the hand has already passed through.
    waiting.set(key, post);
    return inFlight;
  }

  const drain = (async () => {
    let next: (() => Promise<unknown>) | undefined = post;
    while (next !== undefined) {
      try {
        await next();
      } catch {
        // ⚠ Swallowed deliberately, and the queue carries on. One refused write
        // must not strand the control: the next pointer move would find `running`
        // still set and wait for a drain that had already given up.
      }
      // ⚠ Read and cleared with no `await` between them, so a `sendLatest` that
      // arrives while the request above was in flight cannot be dropped here.
      next = waiting.get(key);
      waiting.delete(key);
    }
    running.delete(key);
  })();

  running.set(key, drain);
  return drain;
}

/**
 * ⚠ Test seam — the same shape every store here carries.
 *
 * ⛔ Module-level state outlives a test file, so without this one case's
 * half-drained control decides whether the next one sends at all.
 */
export function resetSendLatestForTest(): void {
  running.clear();
  waiting.clear();
}
