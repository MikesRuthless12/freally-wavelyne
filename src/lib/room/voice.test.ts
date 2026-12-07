/**
 * ⛔⛔ **THE VOICE RULES, AND THE HONEST LIMIT OF WHAT CAN BE GATED** — TASK-109.
 *
 * ⚠ **What is NOT here, said first.** Echo cancellation ships with **no
 * automated evidence that it works** — the canceller is inside the webview where
 * no test in this repository can reach it, and the roadmap's 34.5 / 7.5 / 27.0 dB
 * table is Freally MIDI Master's recorded finding rather than Wavelyne's acceptance
 * criterion. ▶ That is a deliberate reduction in evidence, signed by the owner
 * on 2026-09-09, and pretending otherwise with a test that measured something
 * easier would be worse than the gap.
 *
 * ⛔ What IS gateable is here, and every case has a negative control beside it:
 * the constraints asked for, the codec ceiling actually written into the SDP,
 * the failure mapping, and the budget arithmetic.
 */

import { describe, expect, it } from 'vitest';

import {
  VOICE_BITRATE,
  boundOpus,
  grantedFrom,
  problemFor,
  roomBudget,
  voiceConstraints,
} from './voice';

/** A minimal but REAL-shaped audio section, CRLF as RFC 4566 requires. */
const SDP = [
  'v=0',
  'o=- 1 2 IN IP4 127.0.0.1',
  's=-',
  't=0 0',
  'm=audio 9 UDP/TLS/RTP/SAVPF 111 63 9 0 8',
  'a=rtpmap:111 opus/48000/2',
  'a=fmtp:111 minptime=10;useinbandfec=1',
  'a=rtpmap:63 red/48000/2',
  'a=fmtp:63 111/111',
  'a=rtpmap:9 G722/8000',
].join('\r\n');

describe('what voice asks the webview for', () => {
  it('⛔ asks for the three things that make the aec3 crate unnecessary', () => {
    const audio = voiceConstraints().audio as MediaTrackConstraints;
    // ▶ These are the whole reason no Rust echo canceller is being added.
    expect(audio.echoCancellation).toBe(true);
    expect(audio.noiseSuppression).toBe(true);
    expect(audio.autoGainControl).toBe(true);
  });

  it('⛔⛔ asks for MONO — stereo doubles a budget written for one channel', () => {
    const audio = voiceConstraints().audio as MediaTrackConstraints;
    expect(audio.channelCount).toBe(1);
    expect(audio.sampleRate).toBe(48_000);
  });

  it('⛔ never turns on a camera', () => {
    // ⚠ The microphone button must do one thing. A `video: true` here would be
    // a camera nobody pressed anything to start.
    expect(voiceConstraints().video).toBe(false);
  });

  it('⚠ names a device only when one was chosen', () => {
    expect('deviceId' in (voiceConstraints().audio as MediaTrackConstraints)).toBe(false);
    const picked = voiceConstraints('abc').audio as MediaTrackConstraints;
    expect(picked.deviceId).toEqual({ exact: 'abc' });
  });
});

describe('the codec ceiling', () => {
  it('⛔⛔ writes maxaveragebitrate onto the OPUS line, and only that line', () => {
    const bound = boundOpus(SDP);
    expect(bound).toContain(`a=fmtp:111 minptime=10;maxaveragebitrate=${VOICE_BITRATE}`);
    // ⛔ **THE NEGATIVE CONTROL.** Payload 63 is `red`, not Opus. A rewrite that
    // matched every `a=fmtp:` would bound somebody else's codec — and 63's line
    // is `111/111`, which would become nonsense.
    expect(bound).toContain('a=fmtp:63 111/111');
    expect(bound).not.toContain('a=fmtp:63 111/111;maxaveragebitrate');
  });

  it('⛔ keeps the parameters the engine already put there', () => {
    // ⚠ `minptime=10` is the engine's, and replacing the line instead of merging
    // it would silently drop it.
    expect(boundOpus(SDP)).toContain('minptime=10');
  });

  it('⛔ replaces its own parameters rather than appending them twice', () => {
    // ▶ The input already has `useinbandfec=1`. Running the rewrite must not
    // produce a line carrying it twice, and running it TWICE must be a no-op.
    const once = boundOpus(SDP);
    const twice = boundOpus(once);
    expect(twice).toEqual(once);
    const line = twice.split('\r\n').find((l) => l.startsWith('a=fmtp:111')) ?? '';
    expect(line.match(/useinbandfec=/g)).toHaveLength(1);
  });

  it('⛔ adds a line for an Opus payload that has none', () => {
    // ⚠ Some engines omit `a=fmtp:` entirely, and a rewrite that only ever
    // edited would do nothing at all there — silently, at full bitrate.
    const bare = ['m=audio 9 UDP/TLS/RTP/SAVPF 111', 'a=rtpmap:111 opus/48000/2'].join('\r\n');
    const bound = boundOpus(bare);
    expect(bound).toContain(`a=fmtp:111 maxaveragebitrate=${VOICE_BITRATE}`);
  });

  it('⛔ reads the payload NUMBER rather than assuming 111', () => {
    // ⚠ The number is negotiated. A build that hard-coded it would rewrite
    // whatever happened to be at 111 on the far side.
    const odd = ['m=audio 9 UDP/TLS/RTP/SAVPF 96', 'a=rtpmap:96 opus/48000/2'].join('\r\n');
    expect(boundOpus(odd)).toContain('a=fmtp:96 maxaveragebitrate=');
  });

  it('⛔ leaves an SDP with no Opus in it completely alone', () => {
    const none = ['m=video 9 UDP/TLS/RTP/SAVPF 96', 'a=rtpmap:96 VP8/90000'].join('\r\n');
    expect(boundOpus(none)).toEqual(none);
  });

  it('⚠ pins mono and DTX in the contract, not only in the constraint', () => {
    const bound = boundOpus(SDP);
    expect(bound).toContain('stereo=0');
    expect(bound).toContain('sprop-stereo=0');
    expect(bound).toContain('usedtx=1');
  });
});

describe('what the engine actually gave', () => {
  it('⛔⛔ reports getSettings, never what was asked for', () => {
    // ▶ **The only honest evidence available about echo cancellation.** A track
    // whose `echoCancellation` comes back false WILL echo, and this is what says
    // so — a smaller claim than "echo is cancelled" and the largest true one.
    const track = {
      getSettings: () => ({ echoCancellation: false, noiseSuppression: true, channelCount: 2 }),
    } as unknown as MediaStreamTrack;
    const granted = grantedFrom(track);
    expect(granted.echoCancellation).toBe(false);
    expect(granted.noiseSuppression).toBe(true);
    expect(granted.channelCount).toBe(2);
    // ⚠ Absent is `null`, not `false`: "the engine did not say" and "the engine
    // said no" are different, and only one of them is a problem to report.
    expect(granted.sampleRate).toBeNull();
  });
});

describe('why a microphone did not start', () => {
  it('⛔ maps every DOMException the spec names', () => {
    expect(problemFor({ name: 'NotAllowedError' })).toBe('refused');
    expect(problemFor({ name: 'NotFoundError' })).toBe('noDevice');
    expect(problemFor({ name: 'NotReadableError' })).toBe('inUse');
    expect(problemFor({ name: 'OverconstrainedError' })).toBe('noDevice');
  });

  it('⛔⛔ a TypeError is UNAVAILABLE — the packaging, not the machine', () => {
    // ▶ What `getUserMedia` on an undefined `mediaDevices` throws, which on an
    // installed macOS or Linux build means the custom scheme is not a secure
    // context. ⚠ Reporting that as "no microphone" would send a producer to buy
    // hardware they already own.
    expect(problemFor({ name: 'TypeError' })).toBe('unavailable');
  });

  it('⚠ anything unnamed is unknown rather than guessed at', () => {
    expect(problemFor({ name: 'SomethingNew' })).toBe('unknown');
    expect(problemFor('a string')).toBe('unknown');
    expect(problemFor(null)).toBe('unknown');
  });
});

describe('what a room costs', () => {
  it('⛔ is arithmetic over the peers, not a number in a table', () => {
    // ▶ Three OTHER people in a four-person mesh. ⚠ One number: a mesh sends one
    // stream to each peer and receives one from each, so up and down are equal
    // by construction.
    expect(roomBudget(3)).toBe(96_000);
    expect(roomBudget(0)).toBe(0);
  });

  it('⚠ a nonsense peer count reads as zero rather than negative', () => {
    expect(roomBudget(-2)).toBe(0);
  });
});
