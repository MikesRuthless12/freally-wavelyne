/**
 * ⛔⛔ **THE MICROPHONE PANEL'S BEHAVIOUR** — TASK-109, FR-C06.
 *
 * ⚠ **Playwright cannot reach this.** The e2e harness drives the built front end
 * with no Tauri backend, so `inRoom` is never true and `<Voice />` is never
 * mounted — the same limit `e2e/split_sheet.spec.ts` documents. ▶ So the gate
 * for what a producer actually sees lives here, driven against the real
 * component with a mocked seam.
 *
 * ⛔ **Every case asserts on BEHAVIOUR, not on the source.** A test that grepped
 * `Voice.tsx` for `media_consent` would be the vacuous shape recorded in
 * `[[ronin-gates-that-match-their-own-text]]` — it would pass over a panel that
 * imported the name and never called it.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { useVoice } from '../../state/voice';

const { calls, reply, callBackend } = vi.hoisted(() => {
  const calls: { name: string; args: Record<string, unknown> | undefined }[] = [];
  const reply: Record<string, unknown> = {};
  return {
    calls,
    reply,
    callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
      calls.push({ name, args });
      return Promise.resolve(reply[name]);
    }),
  };
});

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

// ⚠ No transport in this test: voice is a consumer of the halves and an empty
// list is a legitimate room state — one person, nobody to send to yet.
vi.mock('../../state/room', () => ({ liveHalves: () => [] }));

const { Voice } = await import('./Voice');

afterEach(() => {
  calls.length = 0;
  for (const key of Object.keys(reply)) delete reply[key];
  useVoice.setState({
    on: false,
    problem: null,
    granted: null,
    pushToTalk: false,
    talking: false,
  });
  vi.clearAllMocks();
});

describe('the microphone panel', () => {
  it('⛔⛔ tells RUST the consent BEFORE asking the OS for anything', async () => {
    // ▶ `webview.rs`'s permission handler is gated on this and denies by
    // default, so a build that called `getUserMedia` first would get an
    // immediate NotAllowedError every time. ⚠ Asserting the CALL, not the
    // import.
    render(<Voice peers={1} />);
    fireEvent.click(screen.getByTestId('room-mic'));
    await waitFor(() => {
      expect(calls.some((c) => c.name === 'media_consent_set' && c.args?.yes === true)).toBe(true);
    });
  });

  it('⛔ names WHY a microphone did not open, rather than spinning', async () => {
    // ⚠ jsdom has no `navigator.mediaDevices`, which is exactly the
    // `unavailable` case — the shape an installed macOS build would hit if its
    // custom scheme is not a secure context.
    render(<Voice peers={1} />);
    fireEvent.click(screen.getByTestId('room-mic'));
    const said = await screen.findByTestId('room-voice-problem');
    expect(said.textContent).toContain('room.voiceProblem.unavailable');
  });

  it('⛔ takes the consent back when the ask failed', async () => {
    // ▶ Leaving `wanted` true after a failure would mean the next thing to ask
    // the webview for a device — anything at all — is granted without the
    // producer pressing anything.
    render(<Voice peers={1} />);
    fireEvent.click(screen.getByTestId('room-mic'));
    await waitFor(() => {
      expect(calls.some((c) => c.name === 'media_consent_set' && c.args?.yes === false)).toBe(true);
    });
  });

  it('⛔⛔ says so when the PERMISSION HANDLER never ran', async () => {
    // ▶ The state measured against the shipped binary before `webview.rs`
    // existed. ⚠ Without this line it is indistinguishable from a producer
    // saying no, and this project has recorded seventeen mechanisms whose
    // failure had no symptom.
    reply['media_consent'] = 'handlerNeverRan';
    render(<Voice peers={1} />);
    const shown = await screen.findByTestId('room-consent-broken');
    expect(shown.textContent).toContain('room.consent.handlerNeverRan');
  });

  it('⛔ says NOTHING about the handler when it is behaving', async () => {
    // ⚠ The negative control. A warning beside every normal session trains a
    // producer to stop reading the line, which costs exactly the case it exists
    // for. `denied` is ordinary — it is what a producer choosing no looks like.
    reply['media_consent'] = 'denied';
    render(<Voice peers={1} />);
    await waitFor(() => {
      expect(calls.some((c) => c.name === 'media_consent')).toBe(true);
    });
    expect(screen.queryByTestId('room-consent-broken')).toBeNull();
  });

  it('⛔⛔ warns when the engine did NOT give echo cancellation', () => {
    // ▶ The only honest evidence this product has: the canceller is inside the
    // webview where no test can measure it, so what is checkable is whether it
    // was granted at all.
    useVoice.setState({
      granted: {
        echoCancellation: false,
        noiseSuppression: true,
        autoGainControl: true,
        channelCount: 1,
        sampleRate: 48_000,
      },
    });
    render(<Voice peers={1} />);
    expect(screen.getByTestId('room-no-aec')).toBeTruthy();
  });

  it('⚠ and stays quiet when it did', () => {
    useVoice.setState({
      granted: {
        echoCancellation: true,
        noiseSuppression: true,
        autoGainControl: true,
        channelCount: 1,
        sampleRate: 48_000,
      },
    });
    render(<Voice peers={1} />);
    expect(screen.queryByTestId('room-no-aec')).toBeNull();
  });

  it('⛔ push-to-talk says whether anybody can hear you', () => {
    useVoice.setState({ on: true, pushToTalk: true, talking: false });
    render(<Voice peers={2} />);
    const line = screen.getByTestId('room-talking');
    expect(line.dataset['live']).toBe('false');

    // ⚠ `act` because the store is written from outside React — without it the
    // re-render has not happened when the assertion reads the DOM, and the test
    // would be measuring the previous frame.
    act(() => {
      useVoice.setState({ talking: true });
    });
    expect(screen.getByTestId('room-talking').dataset['live']).toBe('true');
  });

  it('⚠ and says nothing about holding a key while the microphone is shut', () => {
    useVoice.setState({ on: false, pushToTalk: true });
    render(<Voice peers={2} />);
    expect(screen.queryByTestId('room-talking')).toBeNull();
  });

  it('⛔ the button reports its own state to a screen reader', () => {
    render(<Voice peers={1} />);
    expect(screen.getByTestId('room-mic').getAttribute('aria-pressed')).toBe('false');
    act(() => {
      useVoice.setState({ on: true });
    });
    expect(screen.getByTestId('room-mic').getAttribute('aria-pressed')).toBe('true');
  });
});
