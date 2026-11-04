/**
 * The Listen dialog (TASK-405; Handscore's PRD FR-157, FR-165) against the test's mocked bridge:
 * opening it opens the input for the dialog and loads the inputs; its views each open what they
 * listen for; a lesson's listening is only shown; `Esc`, its ✕ and a press on the ground close it,
 * and closing it closes the input it opened; a refusal is said; the silence explained.
 *
 * ⚠ New in Wavelyne: Handscore had no test of its dialog, and its keyboard contract is
 * Wavelyne's (`motion/useModal.ts`).
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';
import type * as IpcModule from '../../../score/lib/ipc';
import { refreshListen, resetListen, SILENT_MS, useListen } from '../../../score/state/listen';
import { MOCK_DEVICES, mockListen, type ListenBridge } from '../../../score/test/ipc-mock-listen';
import { ListenDialog } from './ListenDialog';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

let bridge: ListenBridge;
const settle = () => new Promise((r) => setTimeout(r, 0));
const matches = (have: object | undefined, want: object) =>
  JSON.stringify(have) === JSON.stringify(want);
/** How many times `command` was asked (with exactly `args`, when given). */
const asked = (command: string, args?: object) =>
  bridge.calls.filter((c) => c.command === command && (args === undefined || matches(c.args, args)))
    .length;

/** The dialog opened, as the lesson bar opens it, its first asks answered. */
async function open(onClose = vi.fn()) {
  let view!: ReturnType<typeof render>;
  await act(async () => {
    view = render(<ListenDialog onClose={onClose} />);
    await settle();
    await settle();
  });
  return { onClose, ...view };
}

beforeEach(() => {
  bridge = mockListen();
  invoke.mockImplementation(bridge.invoke);
});
afterEach(() => {
  cleanup();
  resetListen();
  invoke.mockReset();
  vi.restoreAllMocks();
});

describe('the Listen dialog', () => {
  it('opens the input for itself, loads the inputs, and lights the light the bridge lit', async () => {
    await open();
    const dialog = screen.getByRole('dialog', { name: 'Listen' });
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    expect(asked('listen_open', { purpose: 'dialog' })).toBe(1);
    expect(asked('listen_devices')).toBe(1);
    expect(bridge.state.open).toBe(true);
    expect(screen.getByTestId('listen-dialog-light').textContent).toBe('Listening');
    expect(screen.getByTestId('listen-device')).toBeTruthy();
    expect(screen.getByTestId('listen-meter').getAttribute('aria-label')).toBe('Input');
    expect(screen.getByTestId('listen-privacy').textContent).toBe(
      'Heard on this computer only, and only while the light is on: nothing is recorded, kept or sent.',
    );
    // ⛔ The view shown is the pressed key; the others are not.
    expect(screen.getByTestId('listen-view-input').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('listen-view-tuner').getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByRole('group', { name: 'Show' })).toBe(screen.getByTestId('listen-view'));
    // Focus taken in, on its first control.
    expect(dialog.contains(document.activeElement)).toBe(true);
  });

  it('opens what each view listens for: the tuner its own, the calibration the dialog’s', async () => {
    await open();
    await act(async () => {
      fireEvent.click(screen.getByTestId('listen-view-tuner'));
      await settle();
    });
    expect(screen.getByTestId('listen-tuner')).toBeTruthy();
    expect(bridge.state.purpose).toBe('tuner');
    expect(screen.getByTestId('listen-view-tuner').getAttribute('aria-pressed')).toBe('true');
    await act(async () => {
      fireEvent.click(screen.getByTestId('listen-view-calibrate'));
      await settle();
    });
    expect(screen.getByTestId('listen-calibrate')).toBeTruthy();
    expect(bridge.state.purpose).toBe('dialog');
    expect(screen.queryByTestId('listen-tuner')).toBeNull();
  });

  it('closes on Esc, and closing it closes the input it opened', async () => {
    const { onClose, unmount } = await open();
    fireEvent.keyDown(screen.getByTestId('listen-dialog'), { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
    await act(async () => {
      unmount();
      await settle();
    });
    expect(asked('listen_close', { purpose: 'dialog' })).toBe(1);
    expect(bridge.state.open).toBe(false);
    expect(useListen.getState().status.open).toBe(false);
  });

  it('closes on its ✕ and on a press on the ground, never on a press inside', async () => {
    const { onClose } = await open();
    fireEvent.mouseDown(screen.getByTestId('listen-dialog'));
    fireEvent.mouseDown(screen.getByTestId('listen-device'));
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.mouseDown(screen.getByTestId('listen-scrim'));
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('keeps the window’s shortcuts out while it is open', async () => {
    await open();
    const heard = vi.fn();
    window.addEventListener('keydown', heard);
    fireEvent.keyDown(screen.getByTestId('listen-device'), { key: ' ' });
    window.removeEventListener('keydown', heard);
    expect(heard).not.toHaveBeenCalled();
  });

  it('only shows a lesson’s listening: no view pressed, and the tuner waits for it', async () => {
    await act(async () => {
      await bridge.invoke('listen_open', { purpose: 'lesson', kind: 'notes' });
      await refreshListen();
    });
    await open();
    expect(screen.getByText(/A lesson is listening/)).toBeTruthy();
    for (const view of ['input', 'tuner', 'calibrate'])
      expect(screen.getByTestId(`listen-view-${view}`).getAttribute('aria-pressed')).toBe('false');
    await act(async () => {
      fireEvent.click(screen.getByTestId('listen-view-tuner'));
      await settle();
    });
    expect(screen.queryByTestId('listen-tuner')).toBeNull();
    expect(bridge.state.purpose).toBe('lesson');
    // ⛔ Its closing leaves the lesson's input open.
    cleanup();
    await act(settle);
    expect(bridge.state.open).toBe(true);
    expect(bridge.state.purpose).toBe('lesson');
  });

  it('says a refusal in words, and lets it go when the next ask is answered', async () => {
    await open();
    expect(screen.getByTestId('listen-problem').textContent).toBe('');
    // The road to the bridge gone as an input is chosen.
    invoke.mockImplementation((command: string, args?: IpcModule.InvokeArgs) =>
      command === 'listen_set'
        ? Promise.reject(new Error('the road went'))
        : bridge.invoke(command, args),
    );
    await act(async () => {
      fireEvent.change(screen.getByTestId('listen-device'), {
        target: { value: MOCK_DEVICES[1]?.name },
      });
      await settle();
    });
    const problem = screen.getByTestId('listen-problem');
    expect(problem.textContent).toBe(
      'Freally Wavelyne could not be asked to do listen_set: nothing answered.',
    );
    expect(problem.getAttribute('aria-live')).toBe('polite');
    invoke.mockImplementation(bridge.invoke);
    await act(async () => {
      fireEvent.click(screen.getByTestId('listen-view-tuner'));
      await settle();
    });
    expect(screen.getByTestId('listen-problem').textContent).toBe('');
  });

  it('⛔ lets a refusal go by its dismiss key, as the Lessons panel does', async () => {
    // ▶ 425.2: `clearListenProblem` was exported and tested, and no control called it — the
    // dialog's line stayed until the next answer. The same dismiss key as the Lessons panel's.
    await open();
    expect(screen.queryByTestId('listen-problem-dismiss')).toBeNull();
    act(() => {
      useListen.setState({
        problem: { key: 'bridge.unavailable', args: { command: 'listen_set' } },
      });
    });
    const dismiss = screen.getByTestId('listen-problem-dismiss');
    expect(dismiss).toHaveAccessibleName('Dismiss');
    fireEvent.click(dismiss);
    expect(useListen.getState().problem).toBeNull();
    expect(screen.getByTestId('listen-problem').textContent).toBe('');
    expect(screen.queryByTestId('listen-problem-dismiss')).toBeNull();
    // ⚠ A press inside the dialog: it stays open.
    expect(screen.getByTestId('listen-dialog')).toBeTruthy();
  });

  it('⛔ says the bridge refused a key it has no sentence for — never that nothing answered', async () => {
    // ▶ 425.2: the dialog said `bridge.unavailable` here, the Lessons panel `bridge.refused` —
    // one helper now (`lessons/said.ts`), and a refusal is an answer the bridge did send.
    await open();
    act(() => {
      useListen.setState({
        problem: { key: 'listen.somethingNew', args: { command: 'listen_set' } },
      });
    });
    expect(screen.getByTestId('listen-problem').textContent).toBe(
      'Freally Wavelyne could not do listen_set: ',
    );
  });

  it('says why it may hear nothing once the input has been silent a while', async () => {
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Windows NT 10.0)');
    await open();
    expect(screen.getByTestId('listen-silent').textContent).toBe('');
    // Exact zeros for longer than the page waits before saying why.
    bridge.state.silentSince = performance.now() - SILENT_MS - 100;
    await act(refreshListen);
    expect(useListen.getState().status.silentMs).toBeGreaterThanOrEqual(SILENT_MS);
    expect(screen.getByTestId('listen-silent').textContent).toMatch(
      /^Nothing is coming in\. If Windows blocks the microphone/,
    );
  });
});
