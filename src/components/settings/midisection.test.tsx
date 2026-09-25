/**
 * ⛔⛔ **SETTINGS ▸ MIDI IS A REAL PANEL, AND IT SAYS WHAT BECAME OF THE PORT.**
 *
 * TASK-034. ▶ The section used to render `PendingSection` — *"nothing to set
 * here yet"* — because nothing in the product ever opened a MIDI port, while
 * the README promised *"MIDI keyboard input on Windows, macOS and Linux"*.
 *
 * ⚠ The port logic itself (open, close-first, hot-plug, stuck-note release,
 * the take) is gated in Rust, in `wavelyne_app::midiin`. What is gated here is
 * the page's half: the list is a named radio group, a choice reaches the
 * backend, and every state the backend can report is said in words.
 */

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { MidiStatus } from '../../bindings/MidiStatus';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn(),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  hasBackend: () => true,
}));

const { MidiSection } = await import('./MidiSection');
const { Settings } = await import('./Settings');
const { useMidi } = await import('../../state/midi');
const { useSettingsOpen } = await import('../../state/layout');

/** A status as the backend sends one. */
function status(extra: Partial<MidiStatus> = {}): MidiStatus {
  return {
    chosen: null,
    link: 'off',
    reason: null,
    notes: 0,
    armed: true,
    unsaved: false,
    ...extra,
  } satisfies MidiStatus;
}

/**
 * ⛔ **A backend with state**, like the real one: a choice changes what the
 * status poll answers. A mock answering every poll with one fixed status would
 * overwrite the choice five times a second and test nothing.
 */
function backend(ports: string[], initial: MidiStatus = status()) {
  let current = initial;
  callBackend.mockImplementation((command: string, args?: { name?: string | null }) => {
    if (command === 'midi_inputs') return Promise.resolve(ports.map((name) => ({ name })));
    if (command === 'midi_input_status') return Promise.resolve(current);
    if (command === 'midi_input_select') {
      const name = args?.name ?? null;
      current = status({ chosen: name, link: name === null ? 'off' : 'connected' });
      return Promise.resolve(current);
    }
    return Promise.resolve(undefined);
  });
}

beforeEach(() => {
  callBackend.mockReset();
  useMidi.setState({ ports: null, status: null, busy: false });
});

afterEach(() => {
  vi.useRealTimers();
});

describe('Settings ▸ MIDI', () => {
  /**
   * ⛔⛔ **THE SECTION HAS A PANEL.** It rendered "nothing to set here yet".
   */
  it('is a real panel in the Settings modal, not the pending placeholder', async () => {
    backend(['Keystation 49']);
    useSettingsOpen.setState({ open: true, section: 'midi' });
    render(<Settings />);
    expect(await screen.findByTestId('midi-ports')).toBeInTheDocument();
    expect(screen.queryByTestId('settings-pending')).not.toBeInTheDocument();
    act(() => {
      useSettingsOpen.setState({ open: false, section: 'general' });
    });
  });

  /**
   * ⛔ **A named radio group** — one choice out of a list, with "None" in it,
   * so a producer can always go back to no keyboard.
   */
  it('lists every port as a named radio group, with None, and the choice checked', async () => {
    backend(
      ['Keystation 49', 'Launchkey 25'],
      status({ chosen: 'Launchkey 25', link: 'connected' }),
    );
    render(<MidiSection />);
    const group = await screen.findByRole('group', { name: 'MIDI input' });
    await within(group).findByRole('radio', { name: 'Keystation 49' });
    const radios = within(group).getAllByRole('radio');
    expect(radios.map((radio) => radio.getAttribute('value'))).toEqual([
      '',
      'Keystation 49',
      'Launchkey 25',
    ]);
    // ⚠ One group, so the arrow keys move between them.
    expect(new Set(radios.map((radio) => radio.getAttribute('name')))).toEqual(
      new Set(['midi-input']),
    );
    await waitFor(() => {
      expect(within(group).getByRole('radio', { name: 'Launchkey 25' })).toBeChecked();
    });
    expect(within(group).getByRole('radio', { name: 'None' })).not.toBeChecked();
    expect(screen.getByTestId('midi-link').textContent).toBe('Launchkey 25 is connected.');
  });

  it('chooses a port through the backend, and None as no port', async () => {
    backend(['Keystation 49']);
    render(<MidiSection />);
    fireEvent.click(await screen.findByRole('radio', { name: 'Keystation 49' }));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('midi_input_select', { name: 'Keystation 49' });
    });
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Keystation 49' })).toBeChecked();
    });

    fireEvent.click(screen.getByRole('radio', { name: 'None' }));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('midi_input_select', { name: null });
    });
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'None' })).toBeChecked();
    });
  });

  /**
   * ⛔⛔ **A KEYBOARD THAT IS NOT PLUGGED IN IS STILL LISTED, AS CHOSEN**, and
   * the section says it comes back by itself — rather than a list where the
   * producer's choice has silently vanished.
   */
  it('keeps a chosen keyboard that is not plugged in, and says it will come back', async () => {
    backend([], status({ chosen: 'Keystation 49', link: 'disconnected' }));
    render(<MidiSection />);
    const missing = await screen.findByRole('radio', { name: 'Keystation 49 (not plugged in)' });
    expect(missing).toBeChecked();
    expect(screen.getByTestId('midi-link').textContent).toBe(
      'Keystation 49 is not plugged in. It reconnects by itself when it comes back.',
    );
    expect(await screen.findByTestId('midi-no-ports')).toBeInTheDocument();
  });

  it('says why a port would not open', async () => {
    backend(
      ['Keystation 49'],
      status({ chosen: 'Keystation 49', link: 'failed', reason: 'MMSYSERR_ALLOCATED' }),
    );
    render(<MidiSection />);
    await waitFor(() => {
      expect(screen.getByTestId('midi-link').textContent).toBe(
        'Keystation 49 could not be opened. Another application may be using it.',
      );
    });
    expect(screen.getByTestId('midi-reason').textContent).toBe('MMSYSERR_ALLOCATED');
  });

  /** ⛔ Heard and going nowhere is said, or a working keyboard looks broken. */
  it('says so when nothing is armed for the keyboard to play', async () => {
    backend(['Keys'], status({ chosen: 'Keys', link: 'connected', armed: false }));
    render(<MidiSection />);
    expect(await screen.findByTestId('midi-nothing-armed')).toBeInTheDocument();
  });

  it('says when the choice could not be saved', async () => {
    backend(['Keys'], status({ chosen: 'Keys', link: 'connected', unsaved: true }));
    render(<MidiSection />);
    expect(await screen.findByRole('alert')).toHaveTextContent('could not be saved');
  });

  /**
   * ⛔⛔ **THE ACTIVITY DOT LIGHTS ON A NOTE** — and not for notes heard before
   * the section was opened, which are not a keyboard being played now.
   */
  it('lights the activity dot when a note arrives, and lets it go dark again', () => {
    vi.useFakeTimers();
    // ⚠ Never answers, so the poll cannot overwrite what this test sets.
    callBackend.mockImplementation(() => new Promise(() => undefined));
    useMidi.setState({
      ports: [{ name: 'Keys' }],
      status: status({ chosen: 'Keys', link: 'connected', notes: 3 }),
    });
    render(<MidiSection />);
    const activity = screen.getByTestId('midi-activity');
    expect(activity.dataset.lit).toBe('false');

    act(() => {
      useMidi.setState({ status: status({ chosen: 'Keys', link: 'connected', notes: 4 }) });
    });
    expect(activity.dataset.lit).toBe('true');

    act(() => {
      vi.advanceTimersByTime(300);
    });
    expect(activity.dataset.lit).toBe('false');
  });

  /** ⚠ No backend is an answer, not a wait: the panel still renders. */
  it('renders with no backend at all', async () => {
    callBackend.mockResolvedValue(undefined);
    render(<MidiSection />);
    expect(await screen.findByTestId('midi-no-ports')).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: 'None' })).toBeChecked();
  });

  /**
   * ⛔⛔ **A SLOW BACKEND IS NOT ASKED AGAIN WHILE IT IS STILL ANSWERING.**
   *
   * ▶ H2 item 18. The status is read five times a second, and the Rust side
   * answers it under the lock the hot-plug watcher holds while it asks the
   * MIDI stack — so a slow driver stacked one call behind another, five a
   * second, for as long as it stayed slow.
   */
  it('does not stack status or port reads behind one that has not answered', () => {
    vi.useFakeTimers();
    // ⚠ Never answers: every read is still in flight.
    callBackend.mockImplementation(() => new Promise(() => undefined));
    const { unmount } = render(<MidiSection />);
    act(() => {
      vi.advanceTimersByTime(4_100);
    });
    const count = (name: string) =>
      callBackend.mock.calls.filter(([command]) => command === name).length;
    expect(count('midi_input_status'), '⛔ a status read was stacked behind one in flight').toBe(1);
    expect(count('midi_inputs'), '⛔ a port read was stacked behind one in flight').toBe(1);
    unmount();
  });

  /**
   * ⛔ **Closing the section stops the poll** — and opening it again starts a
   * fresh one, even though a read from the first was never answered. H2 weak
   * test: nothing covered the unmount.
   */
  it('stops polling when the section closes, and starts clean when it reopens', () => {
    vi.useFakeTimers();
    callBackend.mockImplementation(() => new Promise(() => undefined));
    const count = () => callBackend.mock.calls.length;
    const first = render(<MidiSection />);
    first.unmount();
    const afterClose = count();
    act(() => {
      vi.advanceTimersByTime(5_000);
    });
    expect(count(), '⛔ the poll outlived the section').toBe(afterClose);

    const second = render(<MidiSection />);
    expect(
      callBackend.mock.calls.slice(afterClose).map(([command]) => command as string),
      '⛔ a reopened section waited on a read from the last one',
    ).toEqual(expect.arrayContaining(['midi_input_status', 'midi_inputs']));
    second.unmount();
  });

  /**
   * ⛔ **Two ports with one name both render, each under its own key.** The
   * Rust side numbers them (`midi::distinct_names`), and the panel does not
   * depend on it: a duplicate React key drops or reuses a radio.
   */
  it('renders two ports that share a name, without a duplicate key', async () => {
    const errors = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    backend(['MPK mini 3', 'MPK mini 3']);
    render(<MidiSection />);
    await waitFor(() => {
      expect(screen.getAllByRole('radio', { name: 'MPK mini 3' })).toHaveLength(2);
    });
    const duplicate = errors.mock.calls.some((call) =>
      call.some((part) => typeof part === 'string' && part.includes('same key')),
    );
    errors.mockRestore();
    expect(duplicate, '⛔ React saw two children with the same key').toBe(false);
  });

  /** ⛔ The second of two identical keyboards, as the backend numbers it, can be chosen. */
  it('chooses the second of two identical keyboards by the name the backend gave it', async () => {
    backend(['MPK mini 3', 'MPK mini 3 (2)']);
    render(<MidiSection />);
    fireEvent.click(await screen.findByRole('radio', { name: 'MPK mini 3 (2)' }));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('midi_input_select', { name: 'MPK mini 3 (2)' });
    });
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'MPK mini 3 (2)' })).toBeChecked();
    });
    expect(screen.getByRole('radio', { name: 'MPK mini 3' })).not.toBeChecked();
  });

  it('refreshes the list on demand, which is how a new keyboard is found', async () => {
    backend(['Keys']);
    render(<MidiSection />);
    await screen.findByRole('radio', { name: 'Keys' });
    const before = callBackend.mock.calls.filter(([command]) => command === 'midi_inputs').length;
    fireEvent.click(screen.getByTestId('midi-refresh'));
    await waitFor(() => {
      expect(
        callBackend.mock.calls.filter(([command]) => command === 'midi_inputs').length,
      ).toBeGreaterThan(before);
    });
  });
});
