/**
 * ⛔⛔ **A DRAG THAT CHANGES DIRECTION MUST NOT COMMIT ITS VALUES BACKWARDS.**
 *
 * ▶ Found by review on 2026-09-17. `mixer_set_gain`, `mixer_set_pan` and
 * `device_set_param` are all `#[tauri::command(async)]` — each invocation is its
 * own task — and `ChannelStrip` calls them straight out of `onpointermove`
 * without awaiting. ⛔ `commit_and_reproject` takes the session lock to commit
 * and takes it again to read back, so sixty to a hundred and twenty tasks a
 * second contended for it and **the order they won it in was the operating
 * system's business.**
 *
 * ⚠ The fader draws from `strip.gainDb` and holds no position of its own, so an
 * inverted pair left it sitting at a value the hand had passed through, with the
 * mix to match, until the producer moved it again.
 */

import { beforeEach, describe, expect, it } from 'vitest';

import { resetSendLatestForTest, sendLatest } from './sendLatest';

/** A send that settles only when the test says so. */
function deferred(): { promise: Promise<void>; settle: () => void } {
  let settle = (): void => {};
  const promise = new Promise<void>((resolve) => {
    settle = () => {
      resolve();
    };
  });
  return { promise, settle };
}

beforeEach(() => {
  resetSendLatestForTest();
});

describe('one write in flight per control', () => {
  it('⚠ sends the first value straight away', async () => {
    const sent: number[] = [];
    await sendLatest('gain:a', async () => {
      sent.push(1);
      return Promise.resolve();
    });
    expect(sent).toEqual([1]);
  });

  /**
   * ⛔⛔ **THE WHOLE POINT.** Everything the hand passed through while one
   * request was in flight collapses to the newest value.
   */
  it('⛔⛔ collapses a burst to the newest value, and sends nothing in between', async () => {
    const sent: number[] = [];
    const first = deferred();

    void sendLatest('gain:a', () => {
      sent.push(1);
      return first.promise;
    });
    // ⚠ Four more pointer moves while the first is still in flight.
    for (const value of [2, 3, 4, 5]) {
      void sendLatest('gain:a', async () => {
        sent.push(value);
        return Promise.resolve();
      });
    }

    expect(sent, 'a second request went out while the first was in flight').toEqual([1]);

    first.settle();
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();

    // ⛔ **5, and never 2, 3 or 4.** Those are positions the hand has already
    // left; replaying them is the animation this exists to prevent.
    expect(sent).toEqual([1, 5]);
  });

  /**
   * ⛔ **This is the defect, stated as the producer meets it.** Two writes for
   * one control can no longer be in flight at once, so there is no pair left to
   * commit out of order.
   */
  it('⛔ never has two writes for one control outstanding at the same time', async () => {
    let outstanding = 0;
    let most = 0;
    const gates = [deferred(), deferred(), deferred()];

    const runs = gates.map((gate, at) =>
      sendLatest('gain:a', () => {
        outstanding += 1;
        most = Math.max(most, outstanding);
        return gate.promise.then(() => {
          outstanding -= 1;
        });
      }).then(() => at),
    );

    for (const gate of gates) {
      gate.settle();
      await Promise.resolve();
      await Promise.resolve();
    }
    await Promise.all(runs);

    expect(most, 'two writes for one control were in flight together').toBe(1);
  });

  /**
   * ⛔ **Two faders dragged at once do not wait for each other.**
   *
   * ⚠ The key is the CONTROL, not the command — one queue for every fader would
   * make a two-handed drag feel like one hand.
   */
  it('⛔ keeps separate controls independent', async () => {
    const sent: string[] = [];
    const held = deferred();

    void sendLatest('gain:a', () => {
      sent.push('a');
      return held.promise;
    });
    await sendLatest('gain:b', async () => {
      sent.push('b');
      return Promise.resolve();
    });

    expect(sent, 'the second fader waited for the first').toEqual(['a', 'b']);
    held.settle();
  });

  /**
   * ⛔⛔ **A REFUSED WRITE MUST NOT STRAND THE CONTROL.**
   *
   * ⚠ If a rejection escaped, the drain would end without clearing its key —
   * and every later pointer move would be queued behind a request that had
   * already given up. The fader would stop responding for the rest of the
   * session, which is worse than the wrong value it was fixing.
   */
  it('⛔⛔ carries on after a send that throws', async () => {
    const sent: number[] = [];
    const first = deferred();

    void sendLatest('gain:a', () =>
      first.promise.then(() => {
        sent.push(1);
        throw new Error('refused');
      }),
    );
    void sendLatest('gain:a', async () => {
      sent.push(2);
      return Promise.resolve();
    });

    first.settle();
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    expect(sent, 'the queued value never went out after the failure').toEqual([1, 2]);

    // ⚠ And the control is free again, rather than queued behind a dead drain.
    await sendLatest('gain:a', async () => {
      sent.push(3);
      return Promise.resolve();
    });
    expect(sent).toEqual([1, 2, 3]);
  });

  /**
   * ⚠ **Awaiting means "the control has caught up"**, which is the only
   * contract a coalescing send can honestly offer — the value awaited may have
   * been replaced by a newer one, and that is the point.
   */
  it('⚠ resolves a superseded send once the newest one has landed', async () => {
    const sent: number[] = [];
    const first = deferred();

    const early = sendLatest('gain:a', () =>
      first.promise.then(() => {
        sent.push(1);
      }),
    );
    const late = sendLatest('gain:a', async () => {
      sent.push(2);
      return Promise.resolve();
    });

    first.settle();
    await Promise.all([early, late]);
    expect(sent).toEqual([1, 2]);
  });
});
