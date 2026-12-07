/**
 * ⛔⛔ **WHAT THE CAPTURE PANEL ACTUALLY DOES** — TASK-109, TASK-110, TASK-111.
 *
 * ⚠ **Playwright cannot reach this.** The e2e harness drives the built front end
 * with no Tauri backend, so `inRoom` is never true and `<Voice />` is never
 * mounted — the same limit `e2e/split_sheet.spec.ts` documents. ▶ So the gate for
 * what a producer sees lives here, driven against the real component.
 *
 * ⛔ **Every case asserts on BEHAVIOUR, not on the source.** A test that grepped
 * for `media_consent` would be the vacuous shape recorded in
 * `[[lesson-gates-that-match-their-own-text]]` — green over a panel that imported
 * the name and never called it.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { resetCaptureForTest, useCapture } from '../../state/capture';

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

// ⚠ No transport: capture is a consumer of the halves, and an empty list is a
// legitimate room state — one person, nobody to send to yet.
vi.mock('../../state/room', () => ({ liveHalves: () => [] }));

const { Voice } = await import('./Voice');

afterEach(() => {
  calls.length = 0;
  for (const key of Object.keys(reply)) delete reply[key];
  resetCaptureForTest();
  vi.clearAllMocks();
});

/** Every `media_consent_set` this render made, in order. */
function consents(): boolean[] {
  return calls.filter((c) => c.name === 'media_consent_set').map((c) => c.args?.yes === true);
}

describe('the capture panel', () => {
  it('⛔ names WHY a device did not open, rather than spinning', async () => {
    // ⚠ jsdom has no `navigator.mediaDevices`, which IS the `unavailable` case —
    // the shape an installed macOS build hits if its custom scheme is not a
    // secure context. ▶ "The packaging, not the machine."
    render(<Voice peers={1} />);
    fireEvent.click(screen.getByTestId('room-mic'));
    const said = await screen.findByTestId('room-voice-problem');
    expect(said.textContent).toContain('room.voiceProblem.unavailable');
  });

  it('⛔⛔ never leaves a standing grant behind a failed ask', async () => {
    // ▶ `webview.rs`'s handler is gated on Wavelyne's consent. A `wanted` left true
    // after nothing opened means the next `getUserMedia` from anywhere is granted
    // with the producer pressing nothing.
    render(<Voice peers={1} />);
    fireEvent.click(screen.getByTestId('room-mic'));
    await waitFor(() => {
      expect(consents().length).toBeGreaterThan(0);
    });
    // ⛔ The LAST word to Rust must be `false`, because nothing is capturing.
    expect(consents().at(-1)).toBe(false);
  });

  it('⛔ says nothing about a camera when the webview has no media door', () => {
    // ⚠ jsdom is the no-`mediaDevices` case, so the gap line must be up before
    // anybody presses anything — a camera button over such a build can only fail.
    render(<Voice peers={1} />);
    expect(screen.getByTestId('room-media-gap')).toBeTruthy();
  });

  it('⛔⛔ says so when the PERMISSION HANDLER never ran', async () => {
    // ▶ The state measured against the shipped binary before `webview.rs`
    // existed: the call hung with no dialog and no error. ⚠ Without this line it
    // is indistinguishable from a producer saying no.
    reply['media_consent'] = 'handlerNeverRan';
    render(<Voice peers={1} />);
    const shown = await screen.findByTestId('room-consent-broken');
    expect(shown.textContent).toContain('room.consent.handlerNeverRan');
  });

  it('⛔ says NOTHING about the handler when it is behaving', async () => {
    // ⚠ The negative control. A warning beside every normal session teaches a
    // producer to stop reading the line, which costs the case it exists for.
    // `denied` is ordinary — it is what choosing no looks like.
    reply['media_consent'] = 'denied';
    render(<Voice peers={1} />);
    await waitFor(() => {
      expect(calls.some((c) => c.name === 'media_consent')).toBe(true);
    });
    expect(screen.queryByTestId('room-consent-broken')).toBeNull();
  });

  it('⛔⛔ warns when the engine did NOT give echo cancellation', () => {
    act(() => {
      useCapture.setState({
        granted: {
          echoCancellation: false,
          noiseSuppression: true,
          autoGainControl: true,
          channelCount: 1,
          sampleRate: 48_000,
        },
      });
    });
    render(<Voice peers={1} />);
    expect(screen.getByTestId('room-no-aec')).toBeTruthy();
  });

  it('⚠ and stays quiet when it did', () => {
    act(() => {
      useCapture.setState({
        granted: {
          echoCancellation: true,
          noiseSuppression: true,
          autoGainControl: true,
          channelCount: 1,
          sampleRate: 48_000,
        },
      });
    });
    render(<Voice peers={1} />);
    expect(screen.queryByTestId('room-no-aec')).toBeNull();
  });

  it('⛔⛔ says when VP8 could not be pinned — the patent rule is not enforced', () => {
    // ▶ `setCodecPreferences` is the only enforceable form of "H.264 is out".
    // ⚠ Staying silent would imply the rule held when it did not.
    act(() => {
      useCapture.setState({ vp8: false });
    });
    render(<Voice peers={1} />);
    expect(screen.getByTestId('room-no-vp8')).toBeTruthy();
  });

  it('⚠ and stays quiet when it did pin', () => {
    render(<Voice peers={1} />);
    expect(screen.queryByTestId('room-no-vp8')).toBeNull();
  });

  it('⛔ the noise gate has a control, so gate.ts is reachable at all', () => {
    // ▶ It shipped with no writer in the first draft, which made every line of
    // `lib/room/gate.ts` unreachable — a mechanism with no caller, in the phase
    // whose gates exist to catch them.
    render(<Voice peers={1} />);
    // ⚠ Off before, on after — a state change caused by the click, not a
    // property read that would be true of a control wired to nothing.
    expect(useCapture.getState().noiseGate).toBe(false);
    fireEvent.click(screen.getByTestId('room-noise-gate'));
    expect(useCapture.getState().noiseGate).toBe(true);
  });

  it('⛔ push-to-talk says whether anybody can hear you', () => {
    act(() => {
      useCapture.setState({
        on: { voice: true, camera: false, screen: false },
        pushToTalk: true,
        talking: false,
      });
    });
    render(<Voice peers={2} />);
    expect(screen.getByTestId('room-talking').dataset['live']).toBe('false');
    act(() => {
      useCapture.setState({ talking: true });
    });
    expect(screen.getByTestId('room-talking').dataset['live']).toBe('true');
  });

  it('⚠ and says nothing about holding a key while the microphone is shut', () => {
    act(() => {
      useCapture.setState({ pushToTalk: true });
    });
    render(<Voice peers={2} />);
    expect(screen.queryByTestId('room-talking')).toBeNull();
  });

  it('⛔ a meter is drawn only while the microphone is open', () => {
    render(<Voice peers={1} />);
    expect(screen.queryByTestId('room-mic-level')).toBeNull();
    act(() => {
      useCapture.setState({ on: { voice: true, camera: false, screen: false } });
    });
    expect(screen.getByTestId('room-mic-level')).toBeTruthy();
  });

  it('⛔⛔ push-to-talk ignores its key while somebody is TYPING — privacy', () => {
    // ▶ The backtick is a character. A producer typing one into the chat box, a
    // lyric line or a track name opened the microphone to the whole room,
    // because the listener sat on `window` with no look at where the key went.
    act(() => {
      useCapture.setState({
        on: { voice: true, camera: false, screen: false },
        pushToTalk: true,
        talking: false,
      });
    });
    render(
      <>
        <textarea data-testid="somewhere-to-type" />
        <Voice peers={2} />
      </>,
    );
    const field = screen.getByTestId('somewhere-to-type');
    field.focus();
    fireEvent.keyDown(field, { code: 'Backquote', key: '`' });
    expect(useCapture.getState().talking).toBe(false);
  });

  it('⚠ THE NEGATIVE CONTROL — outside a field the key still opens the mic', () => {
    act(() => {
      useCapture.setState({
        on: { voice: true, camera: false, screen: false },
        pushToTalk: true,
        talking: false,
      });
    });
    render(<Voice peers={2} />);
    fireEvent.keyDown(document.body, { code: 'Backquote', key: '`' });
    expect(useCapture.getState().talking).toBe(true);
  });

  it('⛔⛔ a key held down outside a field is released INSIDE one', () => {
    // ⚠ The guard is on the way down only. A producer who holds the key, clicks
    // into the chat box and lets go must not leave the microphone open.
    act(() => {
      useCapture.setState({
        on: { voice: true, camera: false, screen: false },
        pushToTalk: true,
        talking: false,
      });
    });
    render(
      <>
        <input data-testid="somewhere-to-type" />
        <Voice peers={2} />
      </>,
    );
    fireEvent.keyDown(document.body, { code: 'Backquote', key: '`' });
    expect(useCapture.getState().talking).toBe(true);
    const field = screen.getByTestId('somewhere-to-type');
    field.focus();
    fireEvent.keyUp(field, { code: 'Backquote', key: '`' });
    expect(useCapture.getState().talking).toBe(false);
  });

  it('⛔ a CAMERA that failed is named as the camera, not the microphone', () => {
    // ▶ Every slot drew `room.voiceProblem.*`, so a camera another program held
    // read "Another program is holding the microphone" — which sends a producer
    // to close the wrong thing.
    act(() => {
      useCapture.setState({ problem: { voice: null, camera: 'inUse', screen: null } });
    });
    render(<Voice peers={2} />);
    const said = screen.getByTestId('room-camera-problem').textContent;
    expect(said).toContain('room.cameraProblem.inUse');
    expect(said).not.toContain('voiceProblem');
  });

  it('⛔ and a SCREEN share that failed is named as the screen', () => {
    act(() => {
      useCapture.setState({ problem: { voice: null, camera: null, screen: 'refused' } });
    });
    render(<Voice peers={2} />);
    const said = screen.getByTestId('room-screen-problem').textContent;
    expect(said).toContain('room.screenProblem.refused');
    expect(said).not.toContain('voiceProblem');
  });

  it('⛔ every button reports its own state to a screen reader', () => {
    render(<Voice peers={1} />);
    expect(screen.getByTestId('room-mic').getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByTestId('room-camera').getAttribute('aria-pressed')).toBe('false');
    act(() => {
      useCapture.setState({ on: { voice: true, camera: true, screen: false } });
    });
    expect(screen.getByTestId('room-mic').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('room-camera').getAttribute('aria-pressed')).toBe('true');
  });
});
