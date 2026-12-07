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
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { MidiPads } from '../../bindings/MidiPads';
import type { MidiPlaying } from '../../bindings/MidiPlaying';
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
const { DEFAULT_PADS, DEFAULT_PLAYING, useMidi } = await import('../../state/midi');
const { useSettingsOpen } = await import('../../state/layout');
const { applySettings, draftOf, useSettingsDraft } = await import('../../state/settingsDraft');

/** A status as the backend sends one. */
function status(extra: Partial<MidiStatus> = {}): MidiStatus {
  return {
    chosen: null,
    link: 'off',
    reason: null,
    notes: 0,
    armed: true,
    unsaved: false,
    playing: DEFAULT_PLAYING,
    pads: DEFAULT_PADS,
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
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
});

afterEach(() => {
  vi.useRealTimers();
});

// ⚠ Every change in MIDI is staged and sent by Apply (the owner, 2026-11-17: Settings saves
// nothing until Apply or OK), so each send below follows an Apply.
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
    await act(() => applySettings());
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('midi_input_select', { name: 'Keystation 49' });
    });
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Keystation 49' })).toBeChecked();
    });

    fireEvent.click(screen.getByRole('radio', { name: 'None' }));
    await act(() => applySettings());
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
    await act(() => applySettings());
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

/**
 * ⛔⛔ **HOW THE KEYBOARD PLAYS** — TASK-381: transpose, the bend range, the
 * velocity curve and Chords. Each control sends the WHOLE of it, so the
 * backend never guesses what an absent field meant, and the panel draws what
 * the backend answers — never what was asked for.
 */
describe('Settings ▸ MIDI ▸ how it plays', () => {
  /** A backend that holds the settings, and keeps them inside their ranges. */
  function holding(initial: MidiPlaying = DEFAULT_PLAYING) {
    let current = status({ playing: initial });
    callBackend.mockImplementation((command: string, args?: { playing?: MidiPlaying }) => {
      if (command === 'midi_inputs') return Promise.resolve([]);
      if (command === 'midi_input_status') return Promise.resolve(current);
      if (command === 'midi_input_play_as' && args?.playing !== undefined) {
        const asked = args.playing;
        current = status({
          playing: { ...asked, bendRange: Math.min(48, Math.max(0, asked.bendRange)) },
        });
        return Promise.resolve(current);
      }
      return Promise.resolve(undefined);
    });
  }

  it('draws the backend’s settings', async () => {
    holding({ ...DEFAULT_PLAYING, transpose: -12, bendRange: 7, velocityCurve: 'hard' });
    render(<MidiSection />);
    await waitFor(() => {
      expect(screen.getByTestId<HTMLInputElement>('midi-transpose').value).toBe('-12');
    });
    expect(screen.getByTestId<HTMLInputElement>('midi-bend-range').value).toBe('7');
    expect(screen.getByTestId<HTMLSelectElement>('midi-velocity-curve').value).toBe('hard');
    expect(screen.getByTestId('midi-chords')).toHaveAttribute('aria-checked', 'false');
    // ⚠ Dimmed with Chords off, not hidden.
    expect(screen.getByTestId('midi-chord-size')).toBeDisabled();
  });

  it('sends a typed transpose with the rest of the settings, whole', async () => {
    holding();
    render(<MidiSection />);
    const transpose = await screen.findByTestId<HTMLInputElement>('midi-transpose');
    fireEvent.change(transpose, { target: { value: '5' } });
    fireEvent.blur(transpose);
    await act(() => applySettings());
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('midi_input_play_as', {
        playing: { ...DEFAULT_PLAYING, transpose: 5 },
      });
    });
  });

  it('turns Chords on, and the size then picks a seventh', async () => {
    holding();
    render(<MidiSection />);
    const chords = await screen.findByTestId('midi-chords');
    fireEvent.click(chords);
    await act(() => applySettings());
    await waitFor(() => {
      expect(chords).toHaveAttribute('aria-checked', 'true');
    });
    const size = screen.getByTestId<HTMLSelectElement>('midi-chord-size');
    expect(size).not.toBeDisabled();
    fireEvent.change(size, { target: { value: '4' } });
    await act(() => applySettings());
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('midi_input_play_as', {
        playing: { ...DEFAULT_PLAYING, chords: true, chordSize: 4 },
      });
    });
  });

  it('sends the velocity curve, and the bend range the backend kept', async () => {
    holding();
    render(<MidiSection />);
    const curve = await screen.findByTestId<HTMLSelectElement>('midi-velocity-curve');
    fireEvent.change(curve, { target: { value: 'soft' } });
    await act(() => applySettings());
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('midi_input_play_as', {
        playing: { ...DEFAULT_PLAYING, velocityCurve: 'soft' },
      });
    });
    const range = screen.getByTestId<HTMLInputElement>('midi-bend-range');
    fireEvent.change(range, { target: { value: '12' } });
    fireEvent.blur(range);
    await act(() => applySettings());
    await waitFor(() => {
      expect(range.value).toBe('12');
    });
  });
});

/**
 * ⛔⛔ **SETTINGS ▸ MIDI ▸ PAD CONTROLLER** — TASK-380C: Learn's sixteen
 * prompts, Esc, a repeated note asked again, and the layout and the fingers,
 * each a whole `midi_input_pads` the backend keeps.
 */
describe('Settings ▸ MIDI ▸ pad controller', () => {
  /** A backend holding the pads, whose controller strikes `notes` in turn. */
  function controller(notes: readonly number[]) {
    let current = status();
    let count = 10;
    let next = 0;
    callBackend.mockImplementation((command: string, args?: { pads?: MidiPads }) => {
      if (command === 'midi_inputs') return Promise.resolve([]);
      if (command === 'midi_input_status') return Promise.resolve(current);
      if (command === 'midi_last_struck') {
        // ⚠ The first read is Learn's start: the counter as it stands.
        if (next > 0 && next <= notes.length) count += 1;
        const note = notes[Math.max(0, next - 1)] ?? 0;
        next += 1;
        return Promise.resolve({ count, note });
      }
      if (command === 'midi_input_pads' && args?.pads !== undefined) {
        current = status({ pads: args.pads });
        return Promise.resolve(current);
      }
      return Promise.resolve(undefined);
    });
  }
  const sent = (): unknown[] =>
    callBackend.mock.calls
      .filter(([command]) => command === 'midi_input_pads')
      .map(([, args]) => (args as { pads: MidiPads }).pads);

  it('⛔ Learn asks sixteen times and keeps the map with the port', async () => {
    const notes = Array.from({ length: 16 }, (_, pad) => 60 + pad);
    controller(notes);
    render(<MidiSection />);
    fireEvent.click(await screen.findByTestId('midi-pads-learn'));
    expect((await screen.findByTestId('midi-pads-ask')).textContent).toContain('1');
    // ⚠ The map Learn finishes is staged, and sent by Apply (2026-11-17).
    await waitFor(() => expect(draftOf('midi.pads')).toBeDefined(), { timeout: 4000 });
    await act(() => applySettings());
    expect(sent()).toHaveLength(1);
    expect(sent()[0]).toEqual({ ...DEFAULT_PADS, learned: notes });
    await waitFor(() => {
      expect(screen.queryByTestId('midi-pads-ask')).toBeNull();
    });
  });

  it('⛔ a note another pad has is asked for again', async () => {
    controller([36, 36]);
    render(<MidiSection />);
    fireEvent.click(await screen.findByTestId('midi-pads-learn'));
    await waitFor(
      () => {
        expect(screen.getByTestId('midi-pads-ask').textContent).toContain('again');
      },
      { timeout: 2000 },
    );
    expect(screen.getByTestId('midi-pads-ask').textContent).toContain('2');
  });

  // ⛔ F2P-6, M3's closeout round two (2026-10-31). ▶ A controller sending two notes per strike
  // was asked for pad 1 again for ever; the third time now keeps the last note, and says why.
  it('⛔ a controller that sends two notes per strike is learned, and told so', async () => {
    const current = status();
    let count = 10;
    let reads = 0;
    callBackend.mockImplementation((command: string) => {
      if (command === 'midi_inputs') return Promise.resolve([]);
      if (command === 'midi_input_status') return Promise.resolve(current);
      if (command === 'midi_last_struck') {
        // ⚠ The first read is Learn's start; each one after it, three strikes of two notes.
        if (reads > 0 && reads <= 3) count += 2;
        reads += 1;
        return Promise.resolve({ count, note: 41 });
      }
      return Promise.resolve(undefined);
    });
    render(<MidiSection />);
    fireEvent.click(await screen.findByTestId('midi-pads-learn'));
    await waitFor(
      () => {
        expect(screen.getByTestId('midi-pads-ask').textContent).toContain('two notes');
      },
      { timeout: 2000 },
    );
    const said = screen.getByTestId('midi-pads-ask').textContent ?? '';
    expect(said, 'the note the pad took was not shown').toContain('41');
    expect(said, 'the next pad was not asked for').toContain('2');
  });

  it('⛔ Esc cancels, and nothing is kept', async () => {
    controller([]);
    render(<MidiSection />);
    fireEvent.click(await screen.findByTestId('midi-pads-learn'));
    await screen.findByTestId('midi-pads-ask');
    fireEvent.keyDown(window, { key: 'Escape' });
    await waitFor(() => {
      expect(screen.queryByTestId('midi-pads-ask')).toBeNull();
    });
    expect(sent()).toEqual([]);
  });

  /**
   * ⛔⛔ **ESC IS HEARD FROM THE FIRST FRAME LEARN ASKS** — M11's closeout, `ci:linux` (2026-11-12).
   * ▶ The Esc listener went up in a passive effect, a task after the commit that showed the ask, so
   * an Esc in between reached nothing and the ask stayed (the test above, red under load). ⛔ It is
   * pressed here the moment the ask is in the page, before any later task runs.
   */
  it('⛔ Esc cancels from the moment the ask shows, not a task later', async () => {
    controller([]);
    render(<MidiSection />);
    const learn = await screen.findByTestId('midi-pads-learn');
    let pressed = false;
    const watch = new MutationObserver(() => {
      if (pressed || screen.queryByTestId('midi-pads-ask') === null) return;
      pressed = true;
      fireEvent.keyDown(window, { key: 'Escape' });
    });
    watch.observe(document.body, { childList: true, subtree: true });
    fireEvent.click(learn);
    await waitFor(() => {
      expect(pressed).toBe(true);
    });
    watch.disconnect();
    await waitFor(() => {
      expect(screen.queryByTestId('midi-pads-ask')).toBeNull();
    });
    expect(sent()).toEqual([]);
  });

  /**
   * ⛔⛔ **ESC STILL CLOSES SETTINGS AFTER LEARN** — M3's closeout probe
   * (2026-10-31). ▶ Learn unmounted the key that held focus, so focus fell to
   * `<body>`: the first Esc cancelled Learn (its own window listener), and the
   * second reached nothing — Settings hears Esc on itself — so it stayed open,
   * and its Tab trap was lost with it.
   */
  it('⛔ Learn keeps focus in Settings: Esc cancels it, and Esc again closes Settings', async () => {
    const user = userEvent.setup();
    controller([]);
    useSettingsOpen.setState({ open: true, section: 'midi' });
    render(<Settings />);
    const dialog = screen.getByTestId('settings');
    await user.click(await screen.findByTestId('midi-pads-learn'));
    await screen.findByTestId('midi-pads-ask');
    expect(
      dialog.contains(document.activeElement),
      `Learn left focus on ${document.activeElement?.tagName ?? 'nothing'}, outside Settings`,
    ).toBe(true);
    // ⚠ On the control that took the key's place, not merely somewhere inside.
    expect(screen.getByTestId('midi-pads-cancel')).toHaveFocus();

    await user.keyboard('{Escape}');
    await waitFor(() => {
      expect(screen.queryByTestId('midi-pads-ask')).toBeNull();
    });
    expect(useSettingsOpen.getState().open, 'the first Esc was Learn’s, not Settings’').toBe(true);
    expect(
      dialog.contains(document.activeElement),
      `cancelling Learn left focus on ${document.activeElement?.tagName ?? 'nothing'}`,
    ).toBe(true);
    expect(screen.getByTestId('midi-pads-learn')).toHaveFocus();

    await user.keyboard('{Escape}');
    expect(useSettingsOpen.getState().open, 'Settings stayed open after the second Esc').toBe(
      false,
    );
    act(() => {
      useSettingsOpen.setState({ open: false, section: 'general' });
    });
  });

  it('the layout and the fingers are each the whole of the pads, sent', async () => {
    controller([]);
    render(<MidiSection />);
    fireEvent.change(await screen.findByTestId('midi-pads-layout'), {
      target: { value: 'performance' },
    });
    await act(() => applySettings());
    await waitFor(() => expect(sent()).toHaveLength(1));
    fireEvent.change(screen.getByTestId('midi-pads-fingers'), { target: { value: 'thumbs' } });
    await act(() => applySettings());
    await waitFor(() => expect(sent()).toHaveLength(2));
    expect(sent()).toEqual([
      { ...DEFAULT_PADS, layout: 'performance' },
      { ...DEFAULT_PADS, layout: 'performance', fingers: 'thumbs' },
    ]);
  });
});
