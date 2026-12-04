/**
 * ⛔⛔ **AN ANSWER IS HANDED BACK BEFORE ITS CHANNEL OPENS** — Gemini's review (2026-12-01), B-1.
 *
 * ▶ `answerFor` waited for the `datachannel` event before it returned the answer. A browser
 * raises that event only once the SCTP association is up, which needs the offerer to have
 * the answer first: every real join waited for ever, and the relayed-offer queue behind it.
 * The room tests' fake fired the event on its own, which is how it hid. ⚠ So this fake never
 * fires it, as a real browser does not before the answer has travelled.
 *
 * The fix: both halves make the same **negotiated** channel (`negotiated: true, id: 0`), so
 * the answerer has it at once and nothing waits for an event that cannot come yet.
 */

import { describe, expect, it } from 'vitest';

import { answerFor, offerTo, type IceConfig, type MakeConnection } from './peer';

const CONFIG: IceConfig = { stun: ['stun:stun.example.org:3478'], turn: null };

/** What a connection was asked to make. */
interface Made {
  channels: { label: string; init: RTCDataChannelInit | undefined }[];
  listened: string[];
}

/** A connection that gathers at once and never raises `datachannel`. */
function realistic(made: Made): MakeConnection {
  return () => {
    const transceivers = ['audio', 'video', 'video'].map((kind) => ({
      direction: 'recvonly',
      receiver: { track: { kind } },
      sender: { replaceTrack: () => Promise.resolve(), getParameters: () => ({ encodings: [{}] }) },
      setCodecPreferences: () => {},
    }));
    const connection = {
      iceGatheringState: 'complete',
      localDescription: null as { sdp: string } | null,
      createDataChannel(label: string, init?: RTCDataChannelInit) {
        made.channels.push({ label, init });
        return { label, readyState: 'connecting', addEventListener: () => {} };
      },
      addTransceiver: () => transceivers[0],
      getTransceivers: () => transceivers,
      setRemoteDescription: () => Promise.resolve(),
      createOffer: () => Promise.resolve({ type: 'offer', sdp: 'v=0 offer' }),
      createAnswer: () => Promise.resolve({ type: 'answer', sdp: 'v=0 answer' }),
      setLocalDescription(description: { sdp: string }) {
        connection.localDescription = { sdp: description.sdp };
        return Promise.resolve();
      },
      addEventListener(name: string) {
        made.listened.push(name);
      },
      removeEventListener: () => {},
      close: () => {},
    };
    return connection as unknown as RTCPeerConnection;
  };
}

describe('⛔⛔ B-1 — an answer goes back before its channel opens', () => {
  it('answers at once, with its channel, though no datachannel event has come', async () => {
    const made: Made = { channels: [], listened: [] };
    const answered = await Promise.race([
      answerFor('v=0 offer', CONFIG, realistic(made)),
      new Promise<'waited'>((resolve) => setTimeout(() => resolve('waited'), 1000)),
    ]);
    expect(answered, 'the answer waited for a channel that cannot open yet').not.toBe('waited');
    if (answered === 'waited' || !('half' in answered)) throw new Error(JSON.stringify(answered));
    expect(answered.half.sdp).toContain('v=0 answer');
    expect(answered.half.channel).toBeDefined();
    expect(made.listened).not.toContain('datachannel');
  });

  it('makes the same negotiated channel on both halves', async () => {
    const offered: Made = { channels: [], listened: [] };
    const answered: Made = { channels: [], listened: [] };
    await offerTo(CONFIG, realistic(offered));
    await answerFor('v=0 offer', CONFIG, realistic(answered));
    expect(offered.channels).toEqual([{ label: 'wavelyne', init: { negotiated: true, id: 0 } }]);
    expect(answered.channels).toEqual(offered.channels);
  });
});

/**
 * ⛔ Gemini's review (2026-12-01), B-4: with "Contact no servers" on, the address list is
 * empty, and `iceServers` still made `{ urls: [] }`, which a browser refuses with a
 * SyntaxError: rooms between computers on one network, the very case the switch is for,
 * could not start. No servers is no entry.
 */
describe('⛔ B-4 — no address servers is no ICE entry', () => {
  it('leaves the list empty when there is nobody to ask', async () => {
    const { iceServers } = await import('./peer');
    expect(iceServers({ stun: [], turn: null })).toEqual([]);
    expect(iceServers(CONFIG)).toEqual([{ urls: ['stun:stun.example.org:3478'] }]);
  });
});
