/**
 * ⛔⛔ **THE SPACE BAR AS A STOP BUTTON, AND WHERE THE PLAYHEAD LANDS.**
 *
 * ▶ **Owner's report, 2026-09-05:** *"pressing 'Spacebar' should also be a
 * 'Stop' button as well, not just play, it should pause the playahead where it
 * is, and only continue if you press the 'Spacebar' again."* Then, choosing
 * between the two conventions: *"or you can do it however commercial DAW's do
 * it, if Spacebar goes back to the beginning of where they started, then that
 * is fine too and then pressing spacebar again can start it from where it first
 * started last time."*
 *
 * ⛔ **The second one is what is built** — Ableton's and Logic's behaviour, and
 * the one the owner explicitly approved. `Space` during playback stops and puts
 * the playhead back at the tick the pass started from; `Space` again rolls from
 * that same tick.
 *
 * # ⛔⛔ THE RETURN IS THE SPACE BAR'S. IT IS NOT `stop()`'s.
 *
 * ▶ **Owner's requirement, 2026-08-27**, written into
 * `wavelyne_audio::transport::Transport::press_stop`: *"Stop, as a producer
 * presses it: once stops, twice goes home. The first press leaves the playhead
 * where it stopped, which is what makes 'listen to that again' work."*
 *
 * The first version of this feature put the return inside `state/transport.ts`'s
 * `stop()`, which is what the Stop **button**, `SessionRewind` and
 * Record-as-Stop all call — so it silently reversed that requirement for every
 * one of them. `Controls::stop` maps to `press_stop`, not to `Transport::stop`
 * (`engine.rs`'s `REQUEST_STOP => transport.press_stop()`), so the engine has
 * had a considered position on this since August and the front end had no
 * business overruling it from a report that only ever mentioned the space bar.
 * Two of the cases below exist purely to hold that line: the Stop button and
 * Record-as-Stop must post **no** locate at all.
 *
 * # ⛔ Why the assertions are about COMMANDS and their arguments
 *
 * Nothing here greps for an identifier: `transport_locate` appears in this
 * product in three unrelated places already, and a test that matched the name
 * would have passed over the import line of every one of them. What is asserted
 * is the call the key produced, the order the calls happened in, and the
 * **subticks** the locate carried — expressed as `tick * SUBTICKS_PER_TICK`, so
 * a return that sent ticks instead of subticks (the unit `locateTick` converts
 * for, and 65 536 times too small) fails here rather than in a producer's
 * session.
 */

import { act, fireEvent, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { AudioStatus } from '../bindings/AudioStatus';
import type { RecordStatus } from '../bindings/RecordStatus';
import type { TransportState } from '../bindings/TransportState';
import type { MeterSnapshot, TransportCode } from './meterBridge';
import {
  SUBTICKS_PER_TICK,
  locateTick,
  resetArrangementForTest,
  setFollowPlayhead,
  useArrangement,
  visibleTickSpan,
} from '../state/arrangement';
import { publishSnapshot, resetMetersForTest } from '../state/meters';
import { resetAudioForTest, useAudioStatus } from '../state/audio';
import { play, record, resetTransportForTest, stop } from '../state/transport';

import { useShortcuts } from './useShortcuts';

import { idleSignals } from '../test/snapshot';

/**
 * ⛔ **One ordered log of every command, with the arguments it carried.**
 *
 * ⚠ `reply` is mutable so a test can make one command answer with something
 * specific — several of the defects below are a Rust command answering with the
 * state the engine published *before* the command, which is what Rust really
 * does and what no fixed mock would ever have shown.
 *
 * ⚠ `holds` parks a command mid-flight, so a case can press the space bar again
 * while the first press's round trip is still open. That window is not
 * reachable any other way, and a real defect lives in it.
 */
const { calls, reply, holds, callBackend, callBackendResult, hasBackend } = vi.hoisted(() => {
  // ⚠ `args` is written `| undefined` rather than `?`, because
  // `exactOptionalPropertyTypes` is on: a command posted with no arguments
  // pushes an `args` that IS `undefined`, which an optional property refuses.
  const calls: { name: string; args: Record<string, unknown> | undefined }[] = [];
  const reply: Record<string, unknown> = {};
  const holds = new Map<string, { wait: Promise<void>; open: () => void }>();
  return {
    calls,
    reply,
    holds,
    callBackend: vi.fn(async (name: string, args?: Record<string, unknown>) => {
      calls.push({ name, args });
      const held = holds.get(name);
      if (held !== undefined) await held.wait;
      return reply[name];
    }),
    callBackendResult: vi.fn(async (name: string, args?: Record<string, unknown>) => {
      calls.push({ name, args });
      const held = holds.get(name);
      if (held !== undefined) await held.wait;
      return { value: reply[name] };
    }),
    hasBackend: vi.fn(() => true),
  };
});

vi.mock('./backend', () => ({ callBackend, callBackendResult, hasBackend }));

/** Parks a command until {@link release}. See `holds`. */
function hold(name: string): void {
  let open = (): void => {};
  const wait = new Promise<void>((resolve) => {
    open = () => {
      resolve();
    };
  });
  holds.set(name, { wait, open });
}

/** Lets a parked command answer. */
function release(name: string): void {
  const held = holds.get(name);
  holds.delete(name);
  held?.open();
}

/** One bar of 4/4 at 960 PPQ. */
const PPQ = 960;
const BAR = PPQ * 4;

/** ⚠ Bar 9, so a return to it cannot be confused with a return to zero. */
const START_TICK = BAR * 8;
const START = START_TICK * SUBTICKS_PER_TICK;

/** Three bars later — where the playhead has reached when Space is pressed. */
const REACHED = (START_TICK + BAR * 3) * SUBTICKS_PER_TICK;

/** Bar 40: where a producer scrubs to mid-pass to hear the chorus. */
const CHORUS = BAR * 39 * SUBTICKS_PER_TICK;

/** Bar 50: where they click after the engine stopped underneath them. */
const LATER = BAR * 49 * SUBTICKS_PER_TICK;

const RECORD: RecordStatus = {
  armed: true,
  writing: false,
  lastTake: null,
  lastFrames: 0,
  truncatedBy: null,
  dropped: 0,
  recordFromTick: 0,
  finishing: false,
  placedOn: null,
  placementProblem: null,
};

function status(transport: string, position: number): AudioStatus {
  return {
    running: true,
    failure: null,
    device: 'Scarlett 2i2',
    sampleRate: 48_000,
    position,
    xruns: 0,
    stopped: false,
    inputChannels: 2,
    transport,
  };
}

function answer(transport: string, position: number): TransportState {
  return { audio: status(transport, position), record: RECORD };
}

/** The same answer, with a take open or closed. */
function takeAnswer(transport: string, position: number, writing: boolean): TransportState {
  return { audio: status(transport, position), record: { ...RECORD, writing } };
}

/**
 * Publishes a frame the way the poller does.
 *
 * ⚠ Through `publishSnapshot` rather than by writing `useMeterState`: the store
 * write is not the path the product takes, and a gate that used it would go
 * green the day the decode stopped feeding it.
 */
function frame(state: TransportCode, position: number): void {
  const snapshot: MeterSnapshot = {
    channels: [],
    overflowed: false,
    transport: { position, state, xruns: 0, seconds: 0, countIn: 0 },
    signals: idleSignals(),
  };
  act(() => {
    publishSnapshot(snapshot);
  });
}

/**
 * What the engine is doing and where the playhead is, on **both** channels.
 *
 * ⚠ The frame-rate snapshot and the once-a-second poll, together, because the
 * product has both and a gate that seeded only one would not be describing the
 * running application.
 */
function engineIs(state: TransportCode, position: number): void {
  act(() => {
    useAudioStatus.setState({ status: status(state, position) });
  });
  frame(state, position);
}

/**
 * ⛔ **`fireEvent` on `document.body`, NOT `userEvent`**, for the reason
 * `explorer/removal.test.tsx` sets out at length: `userEvent` dispatches at the
 * element *it* believes is focused, and these gates are about a key reaching a
 * `window` listener. The event bubbles from `<body>` to `window`, which is
 * exactly the path a real keystroke takes.
 *
 * ⚠ **A macrotask, not a microtask.** The handler calls a `void`ed async
 * function that awaits a command and then, on the way out of a stop, a second
 * one. ⚠ When a command is {@link hold}-ed this returns with the chain still
 * parked inside it, which is the point.
 */
async function pressSpace(options: { repeat?: boolean } = {}): Promise<void> {
  await act(async () => {
    fireEvent.keyDown(document.body, { key: ' ', code: 'Space', repeat: options.repeat === true });
    await new Promise((resolve) => {
      setTimeout(resolve, 0);
    });
  });
}

/** Lets a released command's continuation finish. */
async function settle(): Promise<void> {
  await act(async () => {
    await new Promise((resolve) => {
      setTimeout(resolve, 0);
    });
  });
}

/** Every command posted, in the order it actually happened. */
const posted = (): string[] => calls.map((call) => call.name);

/**
 * Only the transport's commands.
 *
 * ⚠ **Because putting the playhead back is allowed to move the VIEW too**, and
 * moving the view asks the arrangement to reload the clips under it. That is a
 * legitimate second effect, not a transport command, and an assertion that
 * counted it would go red for the wrong reason.
 */
const transportPosted = (): string[] => posted().filter((name) => name.startsWith('transport_'));

/** The arguments of the one locate, or `undefined` if none was posted. */
function locatedTo(): number | undefined {
  const locate = calls.find((call) => call.name === 'transport_locate');
  return (locate?.args as { subticks?: number } | undefined)?.subticks;
}

/**
 * The arguments of the LAST locate — the space bar's return — when a case has
 * also located by hand first.
 */
function returnedTo(): number | undefined {
  const locate = calls.filter((call) => call.name === 'transport_locate').at(-1);
  return (locate?.args as { subticks?: number } | undefined)?.subticks;
}

beforeEach(() => {
  calls.length = 0;
  holds.clear();
  for (const key of Object.keys(reply)) delete reply[key];
  // ⚠ Every transport command answers with a whole `TransportState`, as Rust
  // does — `absorb` drops an answer missing either half on the floor.
  reply.transport_play = answer('playing', START);
  reply.transport_stop = answer('stopped', REACHED);
  reply.transport_locate = answer('stopped', START);
  reply.transport_toggle_record = takeAnswer('recording', START, true);
  resetTransportForTest();
  resetAudioForTest();
  resetMetersForTest();
  // ⚠ The view too: the return may scroll it, and a case that scrolled would
  // otherwise leave the next one starting from somewhere it never chose.
  resetArrangementForTest();
});

afterEach(() => {
  act(() => {
    resetTransportForTest();
    resetAudioForTest();
    resetMetersForTest();
    resetArrangementForTest();
  });
});

describe('⛔ Space, the commercial-DAW convention the owner approved', () => {
  it('⛔ stops AND puts the playhead back at the tick the pass started from', async () => {
    renderHook(() => useShortcuts(true));

    // A producer clicked the ruler at bar 9 and pressed the space bar.
    engineIs('stopped', START);
    await pressSpace();
    expect(posted()).toContain('transport_play');

    // Three bars go by.
    engineIs('playing', REACHED);
    await pressSpace();

    // ⛔ **Both halves, and in this order.** A locate sent before the stop moves
    // the playhead and leaves the transport rolling — a jump in the middle of
    // the music instead of a return at the end of it.
    const order = posted();
    expect(order).toContain('transport_stop');
    expect(order).toContain('transport_locate');
    expect(order.indexOf('transport_stop')).toBeLessThan(order.indexOf('transport_locate'));

    // ⛔ **Bar 9, in SUBTICKS.** Not zero — a return that always went to the
    // start of the song would pass a laxer assertion and be a different
    // feature. Not ticks either: `transport_locate` counts in subticks.
    expect(locatedTo()).toBe(START);
    expect(locatedTo()).not.toBe(REACHED);
  });

  it('⛔ plays again from the same tick, and stopping returns there a second time', async () => {
    // ▶ Owner: *"pressing spacebar again can start it from where it first
    // started last time."*
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);
    await pressSpace();

    // The engine is back at bar 9 and the poller says so.
    engineIs('stopped', START);
    calls.length = 0;

    await pressSpace();
    expect(posted()).toContain('transport_play');

    // ⛔ **And the mark was taken again, from the same tick.** This is the half
    // that proves the pass is remembered rather than the playhead merely having
    // been nudged once: roll on, stop, and it comes back to bar 9 again.
    engineIs('playing', REACHED);
    await pressSpace();
    expect(locatedTo()).toBe(START);
  });

  it('⛔ a second Space right after a stop PLAYS, even though the stop answered "playing"', async () => {
    // ⛔⛔ **The half that has nothing to do with the playhead.**
    // `Controls::stop` stores a request into an atomic and the audio callback
    // publishes the new state a block later, so `transport_stop` genuinely
    // replies `playing` when the round trip beats the callback — and that reply
    // is absorbed into `AudioStatus`, where the poll will not correct it for up
    // to a second. A toggle reading only that field stopped a stopped
    // transport instead of rolling it.
    reply.transport_stop = answer('playing', REACHED);
    reply.transport_locate = answer('playing', START);
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);
    await pressSpace();

    // ⚠ The frame after the stop: the engine has published `stopped`, and
    // `AudioStatus` still says `playing` because that is what the press's own
    // answer carried.
    frame('stopped', START);
    expect(useAudioStatus.getState().status?.transport).toBe('playing');

    calls.length = 0;
    await pressSpace();
    expect(posted()).toContain('transport_play');
    expect(posted()).not.toContain('transport_stop');
  });

  it('⛔ does NOTHING at all while a take is being recorded', async () => {
    // ⛔ **Deliberate, and it is about losing a performance.** A producer
    // reaching for pause mid-take must not close the take — Stop and Record are
    // the two gestures that end one, and neither of them is the space bar.
    renderHook(() => useShortcuts(true));

    engineIs('recording', REACHED);
    calls.length = 0;
    await pressSpace();

    expect(posted()).toEqual([]);
    expect(locatedTo()).toBeUndefined();
  });

  it('⚠ does nothing through a count-in either', async () => {
    // ⚠ The take is already committed: Record was pressed, the file is open,
    // and only the metronome is running. Stopping here loses a take that has
    // not started, which is the same loss one beat earlier.
    renderHook(() => useShortcuts(true));

    engineIs('countingIn', START);
    calls.length = 0;
    await pressSpace();

    expect(posted()).toEqual([]);
  });

  it('⛔ Space stands down for a control that legitimately owns it', async () => {
    // ⚠ Both guards, preserved: a text field being typed into, and an ordinary
    // button that every platform activates with the space bar. ⛔ A browser row
    // is NOT such a control and is gated in `explorer/removal.test.tsx` — the
    // stand-down is for buttons that are *not* rows of a composite widget.
    renderHook(() => useShortcuts(true));
    engineIs('playing', REACHED);

    const field = document.createElement('input');
    const button = document.createElement('button');
    document.body.append(field, button);
    calls.length = 0;

    await act(async () => {
      fireEvent.keyDown(field, { key: ' ', code: 'Space' });
      fireEvent.keyDown(button, { key: ' ', code: 'Space' });
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    });

    expect(posted()).toEqual([]);
    field.remove();
    button.remove();
  });
});

/**
 * ⛔⛔ **A SECOND STOP IS NOT A NO-OP — IT GOES HOME.**
 *
 * `transport_stop` reaches `Transport::press_stop`, and `press_stop` on an
 * already-stopped transport is `self.locate(0)` — *"once stops, twice goes
 * home"*, owner 2026-08-27. So every duplicate stop this side sends throws the
 * playhead to bar 1, which is exactly the position this whole feature exists to
 * preserve. These are the three ways a duplicate could be produced.
 */
describe('⛔ Space never sends the engine a stop it did not mean', () => {
  it('⛔ drops a repeat while the engine still reports the phase the press acted on', async () => {
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);
    await pressSpace();

    // ⚠ **The snapshot has NOT caught up yet.** The stop is in the atomic and
    // the audio callback has not published the new state, so `playheadNow()`
    // still says `playing` — for one frame with a device open, and for up to a
    // second in a window with no meter poller at all.
    calls.length = 0;
    await pressSpace();

    expect(transportPosted()).toEqual([]);
  });

  it('⛔ ignores the operating system auto-repeating a held space bar', async () => {
    // ⚠ The same guard the piano roll already uses on its own keys —
    // `components/editors/keyboard/Keyboard.tsx` — and for the same reason: a
    // held key is one gesture, not thirty.
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);
    calls.length = 0;

    await pressSpace({ repeat: true });
    expect(transportPosted()).toEqual([]);

    // ⚠ And the press that is not a repeat still works, so the guard is a
    // filter rather than a lock.
    await pressSpace();
    expect(transportPosted()).toContain('transport_stop');
  });

  it('⛔ drops a Space that arrives inside the stop’s own round trip', async () => {
    // ⛔ **The engine answers before the command does.** `Controls::stop` is
    // consumed by the next audio callback — about 10 ms at 512 frames — while
    // the reply must additionally cross Tauri IPC and close the take file. So
    // the snapshot can say `stopped` while `transport_stop` is still in flight,
    // and a second press read that as "not rolling, so play". The return then
    // landed *after* the play and jumped the playhead backwards in the middle
    // of the music.
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);

    hold('transport_stop');
    await pressSpace();
    expect(transportPosted()).toEqual(['transport_play', 'transport_stop']);

    // The engine consumed the request and published it; the reply has not
    // arrived.
    frame('stopped', REACHED);
    calls.length = 0;
    await pressSpace();
    expect(transportPosted()).toEqual([]);

    release('transport_stop');
    await settle();
    // ⚠ And the return still happens once, to the right place.
    expect(locatedTo()).toBe(START);
  });
});

/**
 * ⛔⛔ **WHAT THE RETURN MUST NOT TOUCH.**
 *
 * ▶ Owner, 2026-08-27, in `Transport::press_stop`: *"The first press leaves the
 * playhead where it stopped, which is what makes 'listen to that again' work."*
 * The 2026-09-05 report is about the space bar and says nothing about the Stop
 * button; a return wired into `stop()` reverses a decided requirement for every
 * caller of it.
 */
describe('⛔ the Stop button still leaves the playhead where it stopped', () => {
  it('⛔ posts no locate at all, even in the middle of a pass', async () => {
    // The pass is real: Play was pressed at bar 9 and the music reached bar 12.
    engineIs('stopped', START);
    await act(async () => {
      await play();
    });
    engineIs('playing', REACHED);
    calls.length = 0;

    await act(async () => {
      await stop();
    });

    // ⛔ One command, and nothing else. `SessionRewind` calls this on every drag
    // of the history scrubber (§ F-10) and the Stop button calls it on every
    // press; a return here is 51 bars of jump neither of them asked for.
    expect(transportPosted()).toEqual(['transport_stop']);
    expect(locatedTo()).toBeUndefined();
  });

  it('⛔ Record-as-Stop leaves it too, which is what its own contract says', async () => {
    // ▶ `record()`'s doc: *"Pressing it while a take is being written stops that
    // take, exactly as Stop does."* Exactly as Stop does — and Stop leaves the
    // playhead.
    engineIs('stopped', START);
    await act(async () => {
      await record();
    });
    engineIs('recording', REACHED);
    reply.transport_toggle_record = takeAnswer('stopped', REACHED, false);
    calls.length = 0;

    await act(async () => {
      await record();
    });

    expect(transportPosted()).toEqual(['transport_toggle_record']);
    expect(locatedTo()).toBeUndefined();
  });
});

/**
 * ⛔⛔ **THE PASS MARK IS THE ENGINE'S FACT, NOT A MODULE FLAG.**
 *
 * ▶ `state/transport.ts`'s own header: *"Every field here is what the engine
 * reported, never what was asked for."* The first version kept the mark as its
 * own in-flight flag and refused to re-take it while that flag was set — so any
 * `play()` that never became a stoppable pass, and every stop the engine
 * performed on its own, froze the mark and aimed the next return at a tick from
 * minutes earlier.
 */
describe('⛔ where the mark comes from', () => {
  it('⛔ a play the engine never acted on does not poison the next pass', async () => {
    // ⚠ **This needs no hardware fault.** At launch the device is still opening
    // — `running:false`, the state the Resume button exists for — and `Space`
    // is not gated on it. `transport_play` posts a request no callback ever
    // takes, and the transport never rolls.
    renderHook(() => useShortcuts(true));

    engineIs('stopped', 0);
    await pressSpace();
    expect(posted()).toContain('transport_play');

    // The device comes up. The producer clicks the ruler at bar 9 and presses
    // the space bar, and this time it really rolls.
    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);
    await pressSpace();

    // ⛔ Bar 9 — the tick this pass began at. Not 0, which is where the press
    // that never became a pass happened to be standing.
    expect(locatedTo()).toBe(START);
    expect(locatedTo()).not.toBe(0);
  });

  it('⛔ an engine-side stop — a device dropping out — does not freeze the mark', async () => {
    // ▶ `Transport::press_stop`: *"A device that fails mid-session stops the
    // transport too, and it must never move the playhead: a producer whose
    // interface dropped out would come back to find their position thrown
    // away."* Rust went to the trouble of a separate `device_stop` word to
    // honour that. The front end must not re-introduce the thrown-away position
    // one press later.
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();

    // The interface drops out at bar 12. No `stop()` ran here at all.
    engineIs('playing', REACHED);
    engineIs('stopped', REACHED);

    // They resume, click the ruler at bar 50, and press the space bar.
    engineIs('stopped', LATER);
    await pressSpace();
    engineIs('playing', LATER + BAR * SUBTICKS_PER_TICK);
    await pressSpace();

    expect(locatedTo()).toBe(LATER);
    expect(locatedTo()).not.toBe(START);
  });

  it('⛔ a locate issued while it rolls moves the mark with it', async () => {
    // ⛔⛔ **The convention this feature claims to implement.** In Ableton and
    // Logic a timeline click during playback becomes the new return point.
    // `arrangement.ts`'s `locateTick` is the one function every shipped gesture
    // that moves a rolling playhead goes through, and it must tell the
    // transport where it moved it to.
    //
    // ⛔⛔ **Driven through `locateTick`, NOT `markPass`** — SS5, 2026-09-24.
    // This case used to call `markPass` itself, so it was green over a
    // `markPass` that NOTHING in the product called: every ruler scrub during
    // playback was undone by the next `Space`, and the one gate for it could
    // not see that.
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);

    // At bar 12 the producer clicks the ruler at bar 40 to hear the chorus.
    await act(async () => {
      await locateTick(CHORUS / SUBTICKS_PER_TICK);
    });
    engineIs('playing', CHORUS + BAR * SUBTICKS_PER_TICK);
    await pressSpace();

    // ⛔ The chorus they were auditioning, not the bar 9 they left half a minute
    // ago. ⚠ The LAST locate: the ruler's own is the first.
    expect(returnedTo()).toBe(CHORUS);
    expect(returnedTo()).not.toBe(START);
  });

  it('⛔ a ruler click while STOPPED is where the next pass begins, before the engine publishes it', async () => {
    // ⛔⛔ **The hand beats the poll.** A locate is in the atomic the instant it
    // is posted, but the position only changes once the audio callback has
    // consumed it and published — one frame with a device open, and up to a
    // whole second in a window running on the `audio_status` poll alone. A
    // producer who clicks the ruler at bar 50 and reaches for the space bar is
    // well inside that second, and a mark re-taken from the published playhead
    // would begin the pass at the bar they had just left.
    renderHook(() => useShortcuts(true));

    engineIs('stopped', 0);
    // ⚠ Through the ruler's own door, for the reason the case above gives.
    await act(async () => {
      await locateTick(LATER / SUBTICKS_PER_TICK);
    });

    await pressSpace();
    engineIs('playing', LATER + BAR * SUBTICKS_PER_TICK);
    await pressSpace();

    expect(returnedTo()).toBe(LATER);
    expect(returnedTo()).not.toBe(0);
  });

  it('⚠ the locate’s own answer is NOT written into the status', async () => {
    // ⛔ **`transport_locate` replies with the position from BEFORE the
    // locate.** `Controls::locate` stores into an atomic and `audio_status_of`
    // reads `controls.position()`, which the audio callback publishes only
    // after it has consumed that atomic. Absorbing the reply therefore wrote a
    // stale position into `AudioStatus.position` — the one field
    // `playheadSubticks` falls back to when no meter snapshot has been decoded
    // — and the next pass anchored itself to a tick the producer never started
    // from, drifting further forward every cycle.
    //
    // ⚠ The sentinel stands for *whatever the callback last published*, which
    // is precisely not where the locate asked to go.
    const STALE = BAR * 99 * SUBTICKS_PER_TICK;
    reply.transport_locate = answer('playing', STALE);
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();
    engineIs('playing', REACHED);
    await pressSpace();

    expect(locatedTo()).toBe(START);
    expect(useAudioStatus.getState().status?.position).not.toBe(STALE);
  });
});

/**
 * ⛔ **A playhead that came back off-screen is a playhead a producer cannot
 * find.**
 *
 * ▶ *"THE VIEW FOLLOWS THE PLAYHEAD"* — owner's report, 2026-09-05, the same
 * day as this one. `keepPlayheadInView` declines whenever the transport is not
 * rolling, and both surfaces draw the playhead with an unclamped `tickToX`, so a
 * playhead behind `scrollTicks` is simply painted off the canvas. Before the
 * return existed a stop always left the playhead inside the view that had been
 * following it; now it can land a screen or more behind.
 */
describe('⛔ the view comes back with the playhead', () => {
  it('⛔ scrolls the returned tick into view when the follow had paged away', async () => {
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();

    // The follow paged the view three screens past where the pass began.
    const span = visibleTickSpan();
    expect(span).toBeGreaterThan(0);
    act(() => {
      useArrangement.setState({ scrollTicks: START_TICK + span * 3 });
    });

    engineIs('playing', REACHED);
    await pressSpace();

    // ⛔ Asserted as a fact about the view, not as a scroll number: bar 9 is on
    // screen. A magic pixel offset here would be a second opinion about what
    // "visible" means.
    const from = useArrangement.getState().scrollTicks;
    expect(START_TICK).toBeGreaterThanOrEqual(from);
    expect(START_TICK).toBeLessThan(from + visibleTickSpan());
  });

  it('⚠ leaves the view alone when the producer turned the follow off', async () => {
    // ⚠ **Their choice wins.** With the follow off the view never moved during
    // the pass either, so the playhead was already wherever they had parked it;
    // jumping the view now would be the change this gate exists to prevent,
    // pointing the other way.
    renderHook(() => useShortcuts(true));

    engineIs('stopped', START);
    await pressSpace();

    const parked = START_TICK + visibleTickSpan() * 3;
    act(() => {
      setFollowPlayhead(false);
      useArrangement.setState({ scrollTicks: parked });
    });

    engineIs('playing', REACHED);
    await pressSpace();

    expect(locatedTo()).toBe(START);
    expect(useArrangement.getState().scrollTicks).toBe(parked);
  });
});
