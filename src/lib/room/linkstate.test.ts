/**
 * ⛔⛔ **THE ROOM CAN SEE A DEAD PEER** — the dead-peer reporting.
 *
 * ▶ **Owner's instruction: build the REPORTING — Open / Wobbling / Down — NOT a
 * re-dial.** The *Freally MIDI Master* session confirmed that fixing the
 * reporting removes the need for the re-dial, and a re-dial built first is a
 * mechanism that fights the one that should have existed.
 *
 * ⛔⛔ **What this is the gate for:** before it, `src/lib/room/peer.ts` added
 * exactly ONE listener — `icegatheringstatechange`, to know when an offer was
 * finished — and nothing anywhere in `src/` listened to
 * `iceconnectionstatechange` or `connectionstatechange`. A producer whose
 * collaborator pulled their network cable went on seeing them in the roster,
 * with a cursor frozen mid-timeline, for the rest of the session.
 *
 * ⚠ **The fake connection reports both state fields the way a real one does**,
 * including the case this project would otherwise get wrong: an engine that
 * exposes `iceConnectionState` and not `connectionState`.
 */

import { describe, expect, it, vi } from 'vitest';

import { linkStateOf, watchLink } from './peer';

/** A connection whose two state fields can be moved independently. */
class FakeConnection extends EventTarget {
  connectionState: RTCPeerConnectionState | undefined = 'new';
  iceConnectionState: RTCIceConnectionState = 'new';

  /** Moves the aggregate state and fires the event a real engine fires. */
  becomes(state: RTCPeerConnectionState) {
    this.connectionState = state;
    this.dispatchEvent(new Event('connectionstatechange'));
  }

  /** Moves only the ICE state — which is all some engines report. */
  iceBecomes(state: RTCIceConnectionState) {
    this.iceConnectionState = state;
    this.dispatchEvent(new Event('iceconnectionstatechange'));
  }
}

function fake(): { connection: RTCPeerConnection; fake: FakeConnection } {
  const it = new FakeConnection();
  return { connection: it as unknown as RTCPeerConnection, fake: it };
}

describe('what a connection says, in three words', () => {
  it('⛔ connected is open', () => {
    const { connection, fake: it } = fake();
    it.connectionState = 'connected';
    expect(linkStateOf(connection)).toBe('open');
  });

  it('⛔⛔ disconnected is WOBBLING, not down', () => {
    // ⚠ ICE has lost its path and has not given up — a Wi-Fi handover, a phone
    // switching to mobile data. A room that evicted somebody on every
    // lift-lobby moment would be unusable, which is why this is its own word.
    const { connection, fake: it } = fake();
    it.connectionState = 'disconnected';
    expect(linkStateOf(connection)).toBe('wobbling');
  });

  it('⛔ failed and closed are both down', () => {
    const { connection, fake: it } = fake();
    it.connectionState = 'failed';
    expect(linkStateOf(connection)).toBe('down');
    it.connectionState = 'closed';
    expect(linkStateOf(connection)).toBe('down');
  });

  it('⚠ new and connecting are not yet, which reads the same as wobbling', () => {
    const { connection, fake: it } = fake();
    it.connectionState = 'new';
    expect(linkStateOf(connection)).toBe('wobbling');
    it.connectionState = 'connecting';
    expect(linkStateOf(connection)).toBe('wobbling');
  });
});

describe('⛔⛔ an engine that has no connectionState at all', () => {
  it('falls back to the ICE state rather than reporting wobbling for ever', () => {
    // ⚠ **Not defensive — this is real.** `connectionState` is the aggregate and
    // is what WebView2 and WebKit both report, but a stripped or older engine
    // exposes only `iceConnectionState`. A reader that trusted the first alone
    // would call every healthy link `wobbling` permanently, which is a silent,
    // total lie about the network.
    const { connection, fake: it } = fake();
    it.connectionState = undefined;
    it.iceConnectionState = 'connected';
    expect(linkStateOf(connection)).toBe('open');
  });

  it('⛔ reads `completed` as OPEN, because it is the most-connected state ICE has', () => {
    const { connection, fake: it } = fake();
    it.connectionState = undefined;
    it.iceConnectionState = 'completed';
    expect(linkStateOf(connection)).toBe('open');
  });

  it('reads failed as down', () => {
    const { connection, fake: it } = fake();
    it.connectionState = undefined;
    it.iceConnectionState = 'failed';
    expect(linkStateOf(connection)).toBe('down');
  });
});

describe('watching one link', () => {
  it('⛔ says what the state ALREADY is, without waiting for an edge', () => {
    // ⚠ A caller that subscribes after a connection settled would otherwise
    // wait for a transition that has already happened — for ever, on a link
    // that is working.
    const { connection, fake: it } = fake();
    it.connectionState = 'connected';
    const seen = vi.fn();
    watchLink(connection, seen);
    expect(seen).toHaveBeenCalledWith('open');
  });

  it('⛔⛔ a cable pulled mid-session is reported', () => {
    const { connection, fake: it } = fake();
    it.connectionState = 'connected';
    const seen = vi.fn();
    watchLink(connection, seen);
    seen.mockClear();

    it.becomes('disconnected');
    expect(seen).toHaveBeenCalledWith('wobbling');

    it.becomes('failed');
    expect(seen).toHaveBeenCalledWith('down');
  });

  it('⛔ and a link that comes BACK is reported too', () => {
    // ⚠ Wobbling is not a one-way door. A roster stuck at "Wobbling" after the
    // network returned would be the same defect in the other direction.
    const { connection, fake: it } = fake();
    it.connectionState = 'connected';
    const seen = vi.fn();
    watchLink(connection, seen);
    it.becomes('disconnected');
    seen.mockClear();

    it.becomes('connected');
    expect(seen).toHaveBeenCalledWith('open');
  });

  it('⚠ does not report the same state twice', () => {
    // ⚠ Both events can fire for one transition, and a roster that re-rendered
    // twice per edge is a roster that flickers.
    const { connection, fake: it } = fake();
    it.connectionState = 'connected';
    const seen = vi.fn();
    watchLink(connection, seen);
    seen.mockClear();

    it.becomes('connected');
    it.iceBecomes('completed');
    expect(seen).not.toHaveBeenCalled();
  });

  it('⛔ listens to the ICE event as well, because they do not fire together', () => {
    // ⚠ On some engines the ICE state moves and the aggregate does not. A
    // watcher on one event alone misses those transitions entirely.
    const { connection, fake: it } = fake();
    it.connectionState = undefined;
    it.iceConnectionState = 'connected';
    const seen = vi.fn();
    watchLink(connection, seen);
    seen.mockClear();

    it.iceBecomes('failed');
    expect(seen).toHaveBeenCalledWith('down');
  });

  it('stops reporting once released', () => {
    const { connection, fake: it } = fake();
    it.connectionState = 'connected';
    const seen = vi.fn();
    const stop = watchLink(connection, seen);
    seen.mockClear();
    stop();

    it.becomes('failed');
    expect(seen).not.toHaveBeenCalled();
  });
});
